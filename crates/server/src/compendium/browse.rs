//! Browsing the compendium from inside a game (docs/TODO.md §1, "Compendium visibility").
//!
//! What a viewer sees is decided here, on the server: the game's rules edition (unless
//! the GM or the viewer asks for every edition), the GM's switches for playtest and
//! other-franchise content, and whether players may see monsters. Hidden entries are
//! neither listed nor readable.

use std::collections::{HashMap, HashSet, VecDeque};

use leiqvtt_compendium::references::{self, Reference};
use leiqvtt_compendium::visibility::{Edition, Filter, SourceCategory, source_category};
use leiqvtt_dnd5e::races::{RaceEntry, RaceGroup};
use leiqvtt_protocol::{
    Campaign, ClassLevel, CompendiumEntry, CompendiumEntrySummary, RulesEdition,
};
use serde_json::Value;
use sqlx::{Row, SqlitePool};

use super::store::fts_query;

/// Kinds only the GM sees unless the game lets players browse monsters.
pub const MONSTER_KINDS: &[&str] = &["monster", "legendary_group"];

/// Kinds an item link may mean besides `item`: 5etools' `{@item holy symbol|phb}` names a
/// group of items, and `{@item +1 weapon|dmg}` a generic magic item.
const ITEM_LIKE_KINDS: &[&str] = &["item_group", "magic_variant"];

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
    /// Every source, in the order choices show their books ([`Filter::book_order`]).
    book_order: Vec<String>,
}

impl Rules {
    /// Hides nothing. For the features of an entry the viewer may already see: a class's
    /// own features belong to it even when they're stored in another book (Tasha's
    /// Artificer gains the PHB's shared ASI, also in a 2024 game).
    fn none() -> Rules {
        Rules {
            hidden_sources: "[]".into(),
            edition: None,
            other_edition_sources: "[]".into(),
            hidden_kinds: "[]".into(),
            any_edition_sources: "[]".into(),
            book_order: Vec::new(),
        }
    }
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
    let mut books = Vec::new();
    for row in &sources {
        let id: String = row.try_get("id")?;
        let published: Option<String> = row.try_get("published")?;
        books.push((id.clone(), published.clone()));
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
        book_order: filter.book_order(books),
    })
}

/// The visibility condition on `e` (a `compendium_entry`), using numbered parameters:
/// ?1 hidden sources, ?2 the shown edition (`'2014'`, `'2024'` or NULL for all), ?3 the
/// other edition's sources, ?4 hidden kinds, ?5 sources shown in every edition (playtest
/// and other franchises the GM switched on) — all JSON arrays. An entry's own `edition`
/// wins over its source's.
/// A feature's level, for lists; `NULL` for other kinds.
macro_rules! level_column {
    () => {
        "CASE WHEN e.kind IN ('class_feature', 'subclass_feature')
              THEN json_extract(e.data, '$.level') END AS level"
    };
}

fn summary_level(row: &sqlx::sqlite::SqliteRow) -> Result<Option<i32>, sqlx::Error> {
    Ok(row
        .try_get::<Option<i64>, _>("level")?
        .and_then(|l| i32::try_from(l).ok()))
}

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
    "SELECT e.kind, e.key, e.name, e.source_id, ",
    level_column!(),
    " FROM compendium_entry e WHERE ",
    visible!(),
    " AND (?6 = '[]' OR e.kind IN (SELECT value FROM json_each(?6)))
     ORDER BY e.name COLLATE NOCASE, e.source_id LIMIT ?7 OFFSET ?8"
);

/// Sorts entries book by book, then by name. The parameter is the books' order, a JSON
/// array of source ids.
macro_rules! by_book {
    ($order:literal) => {
        concat!(
            " ORDER BY (SELECT b.key FROM json_each(",
            $order,
            ") b WHERE b.value = e.source_id COLLATE NOCASE),
              e.name COLLATE NOCASE, e.key"
        )
    };
}

/// As [`LIST_SQL`], but book by book: ?9 the books' order.
const LIST_BY_BOOK_SQL: &str = concat!(
    "SELECT e.kind, e.key, e.name, e.source_id, ",
    level_column!(),
    " FROM compendium_entry e WHERE ",
    visible!(),
    " AND (?6 = '[]' OR e.kind IN (SELECT value FROM json_each(?6)))",
    by_book!("?9"),
    " LIMIT ?7 OFFSET ?8"
);

/// As [`LIST_SQL`], plus ?9 the full-text query and ?10 the text as typed: exact name
/// matches come first, then names starting with it, then by relevance.
const SEARCH_SQL: &str = concat!(
    "SELECT e.kind, e.key, e.name, e.source_id, ", level_column!(), "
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
    "SELECT e.id, e.kind, e.key, e.name, e.source_id, s.name AS source_name, e.page,
            json(e.data) AS data
     FROM compendium_entry e JOIN compendium_source s ON s.id = e.source_id
     WHERE e.kind = ?6
       AND (e.key = ?7 OR e.id IN
            (SELECT entry_id FROM compendium_entry_alias WHERE kind = ?6 AND key = ?7))
       AND ",
    visible!()
);

/// A class's subclasses (matched on the class's name and source: ?6 and ?7), book by
/// book: ?8 the books' order.
const SUBCLASSES_SQL: &str = concat!(
    "SELECT e.kind, e.key, e.name, e.source_id, ",
    level_column!(),
    "
     FROM compendium_entry e JOIN compendium_source s ON s.id = e.source_id
     JOIN compendium_class_ref r ON r.entry_id = e.id
     WHERE e.kind = 'subclass' AND lower(r.class_name) = lower(?6)
       AND lower(r.class_source) = lower(?7) AND ",
    visible!(),
    by_book!("?8")
);

/// The races, with only what links a subrace to its race.
const RACES_SQL: &str = concat!(
    "SELECT e.key, e.name, e.source_id,
            json_object('baseName', json_extract(e.data, '$.baseName'),
                        'baseSource', json_extract(e.data, '$.baseSource'),
                        'subraceName', json_extract(e.data, '$.subraceName'),
                        'versionOf', json_object(
                            'name', json_extract(e.data, '$.versionOf.name'),
                            'source', json_extract(e.data, '$.versionOf.source'))) AS links
     FROM compendium_entry e WHERE e.kind = 'race' AND ",
    visible!()
);

/// Who gains a feature, and at which levels.
const CLASS_LEVELS_SQL: &str = "SELECT class_name, class_source, subclass_short_name, level
     FROM compendium_class_ref WHERE entry_id = ? AND level IS NOT NULL
     ORDER BY class_name COLLATE NOCASE, class_source, subclass_short_name, level";

/// The most entries one read pulls in (a class has about 30 features, a subclass 5–15).
const INCLUDED_MAX: usize = 300;

pub struct Page {
    pub entries: Vec<CompendiumEntrySummary>,
    pub more: bool,
}

/// What to search or list.
pub struct Search<'a> {
    /// Searches this text; `None` lists.
    pub text: Option<&'a str>,
    /// Empty for all kinds.
    pub kinds: &'a [String],
    /// Lists book by book instead of by name. A text search stays by relevance.
    pub by_book: bool,
    pub offset: u32,
    pub limit: u32,
}

/// One page of the entries this viewer may see.
pub async fn search(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
    search: Search<'_>,
) -> Result<Page, sqlx::Error> {
    let Search {
        text,
        kinds,
        by_book,
        offset,
        limit,
    } = search;
    let rules = rules(pool, campaign, viewer).await?;
    let kinds_json = Value::from(kinds.to_vec()).to_string();
    let fts = text.and_then(fts_query);
    let sql = match (&fts, by_book) {
        (Some(_), _) => SEARCH_SQL,
        (None, true) => LIST_BY_BOOK_SQL,
        (None, false) => LIST_SQL,
    };
    let mut query = sqlx::query(sql)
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
    } else if by_book {
        query = query.bind(Value::from(rules.book_order).to_string());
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
                level: summary_level(row)?,
            })
        })
        .collect::<Result<_, sqlx::Error>>()?;
    Ok(Page { entries, more })
}

/// The races this viewer may see, each with the subraces they may see, book by book.
pub async fn races(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
) -> Result<Vec<RaceGroup>, sqlx::Error> {
    let rules = rules(pool, campaign, viewer).await?;
    let entries = sqlx::query(RACES_SQL)
        .bind(&rules.hidden_sources)
        .bind(rules.edition)
        .bind(&rules.other_edition_sources)
        .bind(&rules.hidden_kinds)
        .bind(&rules.any_edition_sources)
        .fetch_all(pool)
        .await?
        .iter()
        .map(|row| {
            let links: String = row.try_get("links")?;
            Ok(RaceEntry::new(
                row.try_get("key")?,
                row.try_get("name")?,
                row.try_get("source_id")?,
                &serde_json::from_str(&links).unwrap_or(Value::Null),
            ))
        })
        .collect::<Result<_, sqlx::Error>>()?;
    let places: HashMap<String, usize> = rules
        .book_order
        .iter()
        .enumerate()
        .map(|(place, id)| (id.to_lowercase(), place))
        .collect();
    Ok(leiqvtt_dnd5e::races::group(entries, |source| {
        places
            .get(&source.to_lowercase())
            .copied()
            .unwrap_or(usize::MAX)
    }))
}

async fn read_one(
    pool: &SqlitePool,
    rules: &Rules,
    kind: &str,
    key: &str,
) -> Result<Option<CompendiumEntry>, sqlx::Error> {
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
    // Read through an alias (a shared feature under one class's per-level key), it keeps
    // that key, so whoever asked for it finds it under the name they used.
    Ok(Some(CompendiumEntry {
        kind: row.try_get("kind")?,
        key: key.to_lowercase(),
        name: row.try_get("name")?,
        source: row.try_get("source_id")?,
        source_name: row.try_get("source_name")?,
        page: row
            .try_get::<Option<i64>, _>("page")?
            .and_then(|p| i32::try_from(p).ok()),
        data: serde_json::from_str(&data).unwrap_or(Value::Null),
        included: None,
        class_levels: None,
        subclasses: None,
    }))
}

async fn entry_id(pool: &SqlitePool, kind: &str, key: &str) -> Result<Option<i64>, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT id FROM compendium_entry WHERE kind = ?1 AND key = ?2
         UNION ALL SELECT entry_id FROM compendium_entry_alias WHERE kind = ?1 AND key = ?2
         LIMIT 1",
    )
    .bind(kind)
    .bind(key.to_lowercase())
    .fetch_optional(pool)
    .await
}

/// Adds the entries `entry` is made of, recursively, as its `included`.
async fn include_referenced(
    pool: &SqlitePool,
    entry: &mut CompendiumEntry,
) -> Result<(), sqlx::Error> {
    let mut queue: VecDeque<Reference> = references::referenced(&entry.kind, &entry.data).into();
    let mut seen: HashSet<Reference> = queue.iter().cloned().collect();
    seen.insert((kind_code(&entry.kind), entry.key.clone()));
    let mut included = Vec::new();
    let all = Rules::none();
    while let Some((ref_kind, ref_key)) = queue.pop_front() {
        if included.len() >= INCLUDED_MAX {
            break;
        }
        let Some(found) = read_one(pool, &all, ref_kind, &ref_key).await? else {
            continue;
        };
        for next in references::referenced(&found.kind, &found.data) {
            if seen.insert(next.clone()) {
                queue.push_back(next);
            }
        }
        included.push(found);
    }
    if !included.is_empty() {
        entry.included = Some(included);
    }
    Ok(())
}

/// An entry alone, whatever the game hides. For what [`read_whole`] is for, when the
/// features it lists aren't needed.
pub(crate) async fn read_entry(
    pool: &SqlitePool,
    kind: &str,
    key: &str,
) -> Result<Option<CompendiumEntry>, sqlx::Error> {
    read_one(pool, &Rules::none(), kind, key).await
}

/// An entry with what it's made of, whatever the game hides. Only for entries something
/// this viewer may see already points at: a sheet's own class and features.
pub(crate) async fn read_whole(
    pool: &SqlitePool,
    kind: &str,
    key: &str,
) -> Result<Option<CompendiumEntry>, sqlx::Error> {
    let Some(mut entry) = read_entry(pool, kind, key).await? else {
        return Ok(None);
    };
    include_referenced(pool, &mut entry).await?;
    Ok(Some(entry))
}

/// Whether this viewer's compendium shows an entry.
pub(crate) async fn may_read(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
    kind: &str,
    key: &str,
) -> Result<bool, sqlx::Error> {
    let rules = rules(pool, campaign, viewer).await?;
    Ok(read_one(pool, &rules, kind, key).await?.is_some())
}

/// One entry, or `None` if it doesn't exist or this viewer may not see it. A class or
/// subclass comes with the features it lists, and any entry with the features its text
/// points at (`refClassFeature`, `refSubclassFeature`), recursively, so it can be shown
/// whole. A class also lists its subclasses. Asked for an `item` that is really a group or a
/// generic magic item, it answers that entry, with its own `kind`.
pub async fn read(
    pool: &SqlitePool,
    campaign: &Campaign,
    viewer: Viewer,
    kind: &str,
    key: &str,
) -> Result<Option<CompendiumEntry>, sqlx::Error> {
    let rules = rules(pool, campaign, viewer).await?;
    let mut found = read_one(pool, &rules, kind, key).await?;
    if kind == "item" {
        for other in ITEM_LIKE_KINDS {
            if found.is_some() {
                break;
            }
            found = read_one(pool, &rules, other, key).await?;
        }
    }
    let Some(mut entry) = found else {
        return Ok(None);
    };

    include_referenced(pool, &mut entry).await?;

    if matches!(entry.kind.as_str(), "class_feature" | "subclass_feature")
        && let Some(id) = entry_id(pool, &entry.kind, &entry.key).await?
    {
        let levels = sqlx::query(CLASS_LEVELS_SQL)
            .bind(id)
            .fetch_all(pool)
            .await?
            .iter()
            .map(|row| {
                Ok(ClassLevel {
                    class_name: row.try_get("class_name")?,
                    class_source: row.try_get("class_source")?,
                    subclass: row.try_get("subclass_short_name")?,
                    level: row
                        .try_get::<i64, _>("level")
                        .map(|l| i32::try_from(l).unwrap_or(i32::MAX))?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        if levels.len() > 1 {
            entry.class_levels = Some(levels);
        }
    }

    if entry.kind == "class" {
        let rows = sqlx::query(SUBCLASSES_SQL)
            .bind(&rules.hidden_sources)
            .bind(rules.edition)
            .bind(&rules.other_edition_sources)
            .bind(&rules.hidden_kinds)
            .bind(&rules.any_edition_sources)
            .bind(&entry.name)
            .bind(&entry.source)
            .bind(Value::from(rules.book_order).to_string())
            .fetch_all(pool)
            .await?;
        let subclasses = rows
            .iter()
            .map(|row| {
                Ok(CompendiumEntrySummary {
                    kind: row.try_get("kind")?,
                    key: row.try_get("key")?,
                    name: row.try_get("name")?,
                    source: row.try_get("source_id")?,
                    level: summary_level(row)?,
                })
            })
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
        entry.subclasses = Some(subclasses);
    }
    Ok(Some(entry))
}

/// The `&'static str` form of a kind code that references use, for the seen-set.
fn kind_code(kind: &str) -> &'static str {
    match kind {
        "class" => "class",
        "subclass" => "subclass",
        "class_feature" => "class_feature",
        "subclass_feature" => "subclass_feature",
        _ => "other",
    }
}
