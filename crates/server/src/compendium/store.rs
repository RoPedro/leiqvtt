//! Writes an imported [`Catalog`] to SQLite and reads it back.

use leiqvtt_compendium::{Catalog, Details, Entry, SourceMeta};
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};

/// What one import stored.
#[derive(Debug, Default)]
pub struct StoreSummary {
    /// Source id and number of entries stored for it.
    pub sources: Vec<(String, usize)>,
    /// Sources left as they were because their content hadn't changed.
    pub unchanged: Vec<String>,
}

impl StoreSummary {
    pub fn entries(&self) -> usize {
        self.sources.iter().map(|(_, count)| count).sum()
    }
}

/// Progress of [`store`], reported before and after each source.
#[derive(Debug, Clone, Copy)]
pub enum StoreProgress<'a> {
    Started {
        source: &'a str,
    },
    Finished {
        source: &'a str,
        entries: usize,
    },
    /// Already stored with the same content: nothing written.
    Unchanged {
        source: &'a str,
    },
}

/// The sources of `catalog` that [`store`] writes for this `only` filter.
pub fn selected_sources<'c>(catalog: &'c Catalog, only: &[String]) -> Vec<&'c SourceMeta> {
    catalog
        .sources
        .iter()
        .filter(|source| {
            only.is_empty() || only.iter().any(|id| id.eq_ignore_ascii_case(&source.id))
        })
        .collect()
}

/// Stores the catalog's sources: all of them, or only those in `only` (case-insensitive).
/// Each source is written in its own transaction and replaces what was imported for it
/// before; a failure leaves earlier sources stored and that source unchanged.
pub async fn store(
    pool: &SqlitePool,
    catalog: &Catalog,
    only: &[String],
    mut progress: impl FnMut(StoreProgress<'_>),
) -> Result<StoreSummary, sqlx::Error> {
    let mut summary = StoreSummary::default();
    for source in selected_sources(catalog, only) {
        let entries: Vec<&Entry> = catalog
            .entries
            .iter()
            .filter(|entry| entry.source.eq_ignore_ascii_case(&source.id))
            .collect();
        let hash = content_hash(source, &entries);
        let stored: Option<Option<String>> =
            sqlx::query_scalar("SELECT content_hash FROM compendium_source WHERE id = ?")
                .bind(&source.id)
                .fetch_optional(pool)
                .await?;
        if stored.flatten().as_deref() == Some(hash.as_str()) {
            progress(StoreProgress::Unchanged { source: &source.id });
            summary.unchanged.push(source.id.clone());
            continue;
        }
        progress(StoreProgress::Started { source: &source.id });
        store_source(pool, source, &entries, &hash).await?;
        progress(StoreProgress::Finished {
            source: &source.id,
            entries: entries.len(),
        });
        summary.sources.push((source.id.clone(), entries.len()));
    }
    Ok(summary)
}

/// SHA-256 over the source's metadata and every entry as it would be stored. Any change
/// to the data, or to how this server version converts it, changes the hash.
fn content_hash(source: &SourceMeta, entries: &[&Entry]) -> String {
    let mut hasher = Sha256::new();
    let mut field = |text: &str| {
        hasher.update((text.len() as u64).to_le_bytes());
        hasher.update(text.as_bytes());
    };
    field(&source.name);
    field(source.group.as_deref().unwrap_or(""));
    field(source.published.as_deref().unwrap_or(""));
    for entry in entries {
        field(entry.kind.as_str());
        field(&entry.key);
        field(&entry.name);
        field(&entry.data.to_string());
        field(
            &entry
                .original
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
        );
        field(&entry.search_text);
        field(&format!("{:?}", entry.details));
        field(&entry.aliases.join("\n"));
    }
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

async fn store_source(
    pool: &SqlitePool,
    source: &SourceMeta,
    entries: &[&Entry],
    hash: &str,
) -> Result<(), sqlx::Error> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO compendium_source (id, name, group_name, published, format, imported_at, content_hash)
         VALUES (?, ?, ?, ?, '5etools', strftime('%Y-%m-%dT%H:%M:%SZ', 'now'), ?)
         ON CONFLICT (id) DO UPDATE SET
             id = excluded.id, name = excluded.name, group_name = excluded.group_name,
             published = excluded.published, format = excluded.format, imported_at = excluded.imported_at,
             content_hash = excluded.content_hash",
    )
    .bind(&source.id)
    .bind(&source.name)
    .bind(&source.group)
    .bind(&source.published)
    .bind(hash)
    .execute(&mut *tx)
    .await?;
    sqlx::query("DELETE FROM compendium_entry WHERE source_id = ?")
        .bind(&source.id)
        .execute(&mut *tx)
        .await?;

    for entry in entries {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO compendium_entry (kind, source_id, name, key, page, data, original)
             VALUES (?, ?, ?, ?, ?, jsonb(?), jsonb(?)) RETURNING id",
        )
        .bind(entry.kind.as_str())
        .bind(&source.id)
        .bind(&entry.name)
        .bind(&entry.key)
        .bind(entry.page)
        .bind(entry.data.to_string())
        .bind(entry.original.as_ref().map(ToString::to_string))
        .fetch_one(&mut *tx)
        .await?;

        match &entry.details {
            Details::Monster(m) => {
                sqlx::query(
                    "INSERT INTO compendium_monster (entry_id, cr, cr_text, size, creature_type, ac, hp_average,
                         hp_formula, speed_walk, passive_perception, darkvision, blindsight, tremorsense,
                         truesight, is_npc)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(id)
                .bind(m.cr)
                .bind(&m.cr_text)
                .bind(&m.size)
                .bind(&m.creature_type)
                .bind(m.ac)
                .bind(m.hp_average)
                .bind(&m.hp_formula)
                .bind(m.speed_walk)
                .bind(m.passive_perception)
                .bind(m.darkvision)
                .bind(m.blindsight)
                .bind(m.tremorsense)
                .bind(m.truesight)
                .bind(m.is_npc)
                .execute(&mut *tx)
                .await?;
            }
            Details::Spell(s) => {
                sqlx::query(
                    "INSERT INTO compendium_spell (entry_id, level, school, ritual, concentration) VALUES (?, ?, ?, ?, ?)",
                )
                .bind(id)
                .bind(s.level)
                .bind(&s.school)
                .bind(s.ritual)
                .bind(s.concentration)
                .execute(&mut *tx)
                .await?;
                for class in &s.classes {
                    sqlx::query(
                        "INSERT OR IGNORE INTO compendium_spell_class (entry_id, class_name, class_source) VALUES (?, ?, ?)",
                    )
                    .bind(id)
                    .bind(&class.name)
                    .bind(&class.source)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            Details::Item(d) => {
                sqlx::query(
                    "INSERT INTO compendium_item (entry_id, item_type, rarity, value_cp, weight, attunement,
                         weapon, armor, base_item, generic_variant)
                     VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                )
                .bind(id)
                .bind(&d.item_type)
                .bind(&d.rarity)
                .bind(d.value_cp)
                .bind(d.weight)
                .bind(d.attunement)
                .bind(d.weapon)
                .bind(d.armor)
                .bind(&d.base_item)
                .bind(&d.generic_variant)
                .execute(&mut *tx)
                .await?;
            }
            Details::ClassRefs(refs) => {
                for r in refs {
                    sqlx::query(
                        "INSERT INTO compendium_class_ref (entry_id, class_name, class_source,
                             subclass_short_name, subclass_source, level)
                         VALUES (?, ?, ?, ?, ?, ?)",
                    )
                    .bind(id)
                    .bind(&r.class_name)
                    .bind(&r.class_source)
                    .bind(&r.subclass_short_name)
                    .bind(&r.subclass_source)
                    .bind(r.level)
                    .execute(&mut *tx)
                    .await?;
                }
            }
            Details::None => {}
        }

        for alias in &entry.aliases {
            // OR REPLACE: the import being stored wins. A shared feature can move to
            // another source's entry between imports (Tasha's Artificer joining the PHB's
            // ASIs), and that source may be written before the old one is cleared.
            sqlx::query(
                "INSERT OR REPLACE INTO compendium_entry_alias (kind, key, entry_id) VALUES (?, ?, ?)",
            )
            .bind(entry.kind.as_str())
            .bind(alias)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }

        sqlx::query("INSERT INTO compendium_entry_fts (rowid, name, body) VALUES (?, ?, ?)")
            .bind(id)
            .bind(&entry.name)
            .bind(&entry.search_text)
            .execute(&mut *tx)
            .await?;
    }
    tx.commit().await
}

/// Removes a source and all its entries. Returns whether it existed.
pub async fn remove_source(pool: &SqlitePool, id: &str) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM compendium_source WHERE id = ?")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// An imported source with its entry count.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceRow {
    pub id: String,
    pub name: String,
    pub group: Option<String>,
    pub entries: i64,
    pub imported_at: String,
}

pub async fn list_sources(pool: &SqlitePool) -> Result<Vec<SourceRow>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT s.id, s.name, s.group_name, s.imported_at, count(e.id) AS entries
         FROM compendium_source s LEFT JOIN compendium_entry e ON e.source_id = s.id
         GROUP BY s.id ORDER BY s.name COLLATE NOCASE",
    )
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(SourceRow {
                id: row.try_get("id")?,
                name: row.try_get("name")?,
                group: row.try_get("group_name")?,
                entries: row.try_get("entries")?,
                imported_at: row.try_get("imported_at")?,
            })
        })
        .collect()
}

/// A search result.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    pub kind: String,
    pub name: String,
    pub source: String,
}

/// Full-text search over names and text; name matches rank first. Every word must match,
/// and the last one may be a prefix ("fire bol" finds "Fire Bolt").
pub async fn search(pool: &SqlitePool, text: &str, limit: i64) -> Result<Vec<Hit>, sqlx::Error> {
    let Some(query) = fts_query(text) else {
        return Ok(Vec::new());
    };
    let rows = sqlx::query(
        "SELECT e.kind, e.name, e.source_id
         FROM compendium_entry_fts f JOIN compendium_entry e ON e.id = f.rowid
         WHERE compendium_entry_fts MATCH ?
         ORDER BY bm25(compendium_entry_fts, 10.0, 1.0) LIMIT ?",
    )
    .bind(query)
    .bind(limit)
    .fetch_all(pool)
    .await?;
    rows.iter()
        .map(|row| {
            Ok(Hit {
                kind: row.try_get("kind")?,
                name: row.try_get("name")?,
                source: row.try_get("source_id")?,
            })
        })
        .collect()
}

/// Turns user text into a safe FTS5 query: each word quoted, the last one a prefix.
pub(crate) fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split_whitespace()
        .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
        .collect();
    let last = words.len().checked_sub(1)?;
    Some(
        words
            .iter()
            .enumerate()
            .map(|(i, word)| {
                if i == last {
                    format!("{word}*")
                } else {
                    word.clone()
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    )
}

#[cfg(test)]
mod tests {
    use super::fts_query;

    #[test]
    fn quotes_search_words() {
        assert_eq!(fts_query("fire bol").as_deref(), Some("\"fire\" \"bol\"*"));
        assert_eq!(
            fts_query("say \"hi\" OR"),
            Some("\"say\" \"\"\"hi\"\"\" \"OR\"*".to_owned())
        );
        assert_eq!(fts_query("   "), None);
    }
}
