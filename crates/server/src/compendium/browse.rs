//! Browsing the compendium from inside a game (docs/TODO.md §1, "Compendium visibility").
//!
//! What a viewer sees is decided here, on the server: the game's rules edition (unless
//! the GM or the viewer asks for every edition), the GM's switches for playtest and
//! other-franchise content, and whether players may see monsters. Hidden entries are
//! neither listed nor readable.

use leiqvtt_compendium::visibility::{Edition, Filter, SourceCategory, source_category};
use leiqvtt_protocol::{Campaign, CompendiumEntry, CompendiumEntrySummary, RulesEdition};
use serde_json::Value;
use sqlx::{Row, SqlitePool};

use super::store::fts_query;

/// Kinds only the GM sees unless the game lets players browse monsters.
pub const MONSTER_KINDS: &[&str] = &["monster", "legendary_group"];

/// Who is looking, and what they asked to see.
#[derive(Debug, Clone, Copy)]
pub struct Viewer {
    pub is_gm: bool,
    /// The viewer's own "show all editions" choice.
    pub all_editions: bool,
}

/// The rules a game applies to one viewer, ready to bind into SQL.
struct Rules {
    /// Sources hidden whatever their entries say (playtest, other franchises), as JSON.
    hidden_sources: String,
    /// The edition shown (`"2014"` or `"2024"`), or `None` for all.
    edition: Option<&'static str>,
    /// Sources written only for the other edition, as JSON: their entries are hidden
    /// unless the entry itself says it's for the shown edition.
    other_edition_sources: String,
    /// Kinds hidden from this viewer, as JSON.
    hidden_kinds: String,
    /// Optional sources the GM switched on, shown in every edition, as JSON.
    any_edition_sources: String,
}

fn filter_for(campaign: &Campaign, viewer: Viewer) -> Filter {
    let all = campaign.compendium_all_editions || viewer.all_editions;
    Filter {
        edition: (!all).then_some(match campaign.rules_edition {
            RulesEdition::Dnd5e2014 => Edition::Dnd2014,
            RulesEdition::Dnd5e2024 => Edition::Dnd2024,
        }),
        show_playtest: campaign.compendium_show_playtest,
        show_universes_beyond: campaign.compendium_show_universes_beyond,
    }
}

async fn rules(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
) -> Result<Rules, sqlx::Error> {
    let filter = filter_for(campaign, viewer);
    let sources = sqlx::query("SELECT id, published FROM compendium_source")
        .fetch_all(pool)
        .await?;
    let mut hidden = Vec::new();
    let mut other_edition = Vec::new();
    let mut any_edition = Vec::new();
    for row in &sources {
        let id: String = row.try_get("id")?;
        let published: Option<String> = row.try_get("published")?;
        if !filter.shows_source_category(&id) {
            hidden.push(id);
        } else if source_category(&id) != SourceCategory::Standard {
            any_edition.push(id);
        } else if !filter.shows_source_edition(&id, published.as_deref()) {
            other_edition.push(id);
        }
    }
    let hidden_kinds: Vec<&str> = if viewer.is_gm || campaign.players_can_see_monsters {
        Vec::new()
    } else {
        MONSTER_KINDS.to_vec()
    };
    Ok(Rules {
        hidden_sources: Value::from(hidden).to_string(),
        edition: filter.edition.map(|e| match e {
            Edition::Dnd2014 => "2014",
            Edition::Dnd2024 => "2024",
        }),
        other_edition_sources: Value::from(other_edition).to_string(),
        hidden_kinds: Value::from(hidden_kinds).to_string(),
        any_edition_sources: Value::from(any_edition).to_string(),
    })
}

/// The visibility condition on `e` (a `compendium_entry`), using numbered parameters:
/// ?1 hidden sources, ?2 the shown edition (`'2014'`, `'2024'` or NULL for all), ?3 the
/// other edition's sources, ?4 hidden kinds, ?5 sources shown in every edition (playtest
/// and other franchises the GM switched on) — all JSON arrays. An entry's own `edition`
/// wins over its source's.
macro_rules! visible {
    () => {
        "e.source_id NOT IN (SELECT value FROM json_each(?1))
         AND (?2 IS NULL OR e.source_id IN (SELECT value FROM json_each(?5))
              OR CASE json_extract(e.data, '$.edition')
                WHEN 'classic' THEN ?2 = '2014'
                WHEN 'one' THEN ?2 = '2024'
                ELSE e.source_id NOT IN (SELECT value FROM json_each(?3))
              END)
         AND e.kind NOT IN (SELECT value FROM json_each(?4))"
    };
}

/// ?6 kinds wanted (JSON, `[]` for all), ?7 limit, ?8 offset.
const LIST_SQL: &str = concat!(
    "SELECT e.kind, e.key, e.name, e.source_id FROM compendium_entry e WHERE ",
    visible!(),
    " AND (?6 = '[]' OR e.kind IN (SELECT value FROM json_each(?6)))
     ORDER BY e.name COLLATE NOCASE, e.source_id LIMIT ?7 OFFSET ?8"
);

/// As [`LIST_SQL`], plus ?9 the full-text query and ?10 the text as typed: exact name
/// matches come first, then names starting with it, then by relevance.
const SEARCH_SQL: &str = concat!(
    "SELECT e.kind, e.key, e.name, e.source_id
     FROM compendium_entry_fts f JOIN compendium_entry e ON e.id = f.rowid
     WHERE compendium_entry_fts MATCH ?9 AND ",
    visible!(),
    " AND (?6 = '[]' OR e.kind IN (SELECT value FROM json_each(?6)))
     ORDER BY e.name = ?10 COLLATE NOCASE DESC,
              e.name LIKE replace(replace(replace(?10, '\\', '\\\\'), '%', '\\%'), '_', '\\_') || '%' ESCAPE '\\' DESC,
              bm25(compendium_entry_fts, 10.0, 1.0), e.name COLLATE NOCASE
     LIMIT ?7 OFFSET ?8"
);

/// ?6 kind, ?7 key.
const READ_SQL: &str = concat!(
    "SELECT e.kind, e.key, e.name, e.source_id, s.name AS source_name, e.page,
            json(e.data) AS data
     FROM compendium_entry e JOIN compendium_source s ON s.id = e.source_id
     WHERE e.kind = ?6 AND e.key = ?7 AND ",
    visible!()
);

pub struct Page {
    pub entries: Vec<CompendiumEntrySummary>,
    pub more: bool,
}

/// Searches (`text`) or lists by name, `kinds` empty meaning all kinds.
pub async fn search(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
    text: Option<&str>,
    kinds: &[String],
    offset: u32,
    limit: u32,
) -> Result<Page, sqlx::Error> {
    let rules = rules(pool, campaign, viewer).await?;
    let kinds_json = Value::from(kinds.to_vec()).to_string();
    let fts = text.and_then(fts_query);
    let mut query = sqlx::query(if fts.is_some() { SEARCH_SQL } else { LIST_SQL })
        .bind(&rules.hidden_sources)
        .bind(rules.edition)
        .bind(&rules.other_edition_sources)
        .bind(&rules.hidden_kinds)
        .bind(&rules.any_edition_sources)
        .bind(&kinds_json)
        .bind(i64::from(limit) + 1)
        .bind(i64::from(offset));
    if let Some(fts) = fts {
        query = query.bind(fts).bind(text.unwrap_or("").to_owned());
    }
    let rows = query.fetch_all(pool).await?;
    let more = rows.len() > limit as usize;
    let entries = rows
        .iter()
        .take(limit as usize)
        .map(|row| {
            Ok(CompendiumEntrySummary {
                kind: row.try_get("kind")?,
                key: row.try_get("key")?,
                name: row.try_get("name")?,
                source: row.try_get("source_id")?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    Ok(Page { entries, more })
}

/// One entry, or `None` if it doesn't exist or this viewer may not see it.
pub async fn read(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
    kind: &str,
    key: &str,
) -> Result<Option<CompendiumEntry>, sqlx::Error> {
    let rules = rules(pool, campaign, viewer).await?;
    let row = sqlx::query(READ_SQL)
        .bind(&rules.hidden_sources)
        .bind(rules.edition)
        .bind(&rules.other_edition_sources)
        .bind(&rules.hidden_kinds)
        .bind(&rules.any_edition_sources)
        .bind(kind)
        .bind(key.to_lowercase())
        .fetch_optional(pool)
        .await?;
    let Some(row) = row else {
        return Ok(None);
    };
    let data: String = row.try_get("data")?;
    Ok(Some(CompendiumEntry {
        kind: row.try_get("kind")?,
        key: row.try_get("key")?,
        name: row.try_get("name")?,
        source: row.try_get("source_id")?,
        source_name: row.try_get("source_name")?,
        page: row
            .try_get::<Option<i64>, _>("page")?
            .and_then(|p| i32::try_from(p).ok()),
        data: serde_json::from_str(&data).unwrap_or(Value::Null),
    }))
}
