//! Links item names in tables that list them as plain text.
//!
//! Most books link their equipment tables (`{@item Longsword|PHB}`), but some, like the
//! Rick and Morty basic rules' weapon tables, name items in plain text. A table row whose
//! first cell is exactly an item's name gets a link to that item, chosen from the table's
//! own book, then its rules edition, then the core books.

use std::collections::HashMap;

use serde_json::Value;

use crate::{Entry, EntryKind};

const CORE: &[&str] = &["PHB", "XPHB", "DMG", "XDMG"];

struct Item {
    name: String,
    source: String,
    is_2024: bool,
}

/// Rewrites plain item names in the first column of `table` entries into `{@item}` links.
pub(crate) fn link_items(entries: &mut [Entry], is_2024: impl Fn(&Entry) -> bool) {
    let mut items: HashMap<String, Vec<Item>> = HashMap::new();
    for entry in entries.iter().filter(|e| e.kind == EntryKind::Item) {
        items
            .entry(entry.name.to_lowercase())
            .or_default()
            .push(Item {
                name: entry.name.clone(),
                source: entry.source.clone(),
                is_2024: is_2024(entry),
            });
    }
    for list in items.values_mut() {
        list.sort_by(|a, b| a.source.cmp(&b.source));
    }
    for entry in entries.iter_mut().filter(|e| e.kind == EntryKind::Table) {
        let edition = is_2024(entry);
        let source = entry.source.clone();
        let Some(rows) = entry.data.get_mut("rows").and_then(Value::as_array_mut) else {
            continue;
        };
        for row in rows {
            let cells = match row {
                Value::Object(o) => o.get_mut("row").and_then(Value::as_array_mut),
                Value::Array(a) => Some(a),
                _ => None,
            };
            let Some(cell) = cells.and_then(|c| c.first_mut()) else {
                continue;
            };
            let Some(text) = cell.as_str() else { continue };
            if text.contains("{@") {
                continue;
            }
            let Some(item) = spellings(text)
                .iter()
                .find_map(|name| items.get(name))
                .and_then(|list| pick(list, &source, edition))
            else {
                continue;
            };
            *cell = Value::String(format!("{{@item {}|{}|{}}}", item.name, item.source, text));
        }
    }
}

/// The names a table may use for an item: as written, "Crossbow, light" as "light
/// crossbow", and "Hide" (in an armor table) as "hide armor".
fn spellings(text: &str) -> Vec<String> {
    let text = text.trim().to_lowercase();
    let mut out = vec![text.clone()];
    if let Some((noun, adjective)) = text.split_once(", ") {
        out.push(format!("{adjective} {noun}"));
    }
    out.push(format!("{text} armor"));
    out
}

fn pick<'a>(list: &'a [Item], source: &str, is_2024: bool) -> Option<&'a Item> {
    list.iter()
        .find(|i| i.source.eq_ignore_ascii_case(source))
        .or_else(|| {
            let same: Vec<&Item> = list.iter().filter(|i| i.is_2024 == is_2024).collect();
            same.iter()
                .find(|i| CORE.iter().any(|c| i.source.eq_ignore_ascii_case(c)))
                .or_else(|| same.first())
                .copied()
        })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn entry(kind: EntryKind, name: &str, source: &str, data: Value) -> Entry {
        Entry {
            kind,
            key: format!("{}|{}", name.to_lowercase(), source.to_lowercase()),
            name: name.into(),
            source: source.into(),
            page: None,
            data,
            original: None,
            search_text: String::new(),
            details: crate::Details::None,
            aliases: Vec::new(),
        }
    }

    #[test]
    fn links_plain_item_names_from_the_tables_edition() {
        let mut entries = vec![
            entry(EntryKind::Item, "Longsword", "PHB", json!({})),
            entry(
                EntryKind::Item,
                "Longsword",
                "XPHB",
                json!({"edition": "one"}),
            ),
            entry(EntryKind::Item, "Club", "PHB", json!({})),
            entry(EntryKind::Item, "Light Crossbow", "PHB", json!({})),
            entry(EntryKind::Item, "Hide Armor", "PHB", json!({})),
            entry(
                EntryKind::Table,
                "Martial Melee Weapons",
                "RMR",
                json!({"rows": [
                    ["Longsword", "15 gp"],
                    {"type": "row", "row": ["Club", "1 sp"]},
                    ["Not An Item", "1 gp"],
                    ["{@item Club|PHB}", "1 sp"],
                    ["Crossbow, light", "25 gp"],
                    ["Hide", "10 gp"],
                ]}),
            ),
        ];
        link_items(&mut entries, |e| {
            e.data.get("edition") == Some(&json!("one"))
        });
        let rows = &entries[5].data["rows"];
        assert_eq!(rows[0][0], "{@item Longsword|PHB|Longsword}");
        assert_eq!(rows[1]["row"][0], "{@item Club|PHB|Club}");
        assert_eq!(rows[2][0], "Not An Item");
        assert_eq!(rows[3][0], "{@item Club|PHB}");
        assert_eq!(rows[4][0], "{@item Light Crossbow|PHB|Crossbow, light}");
        assert_eq!(rows[5][0], "{@item Hide Armor|PHB|Hide}");
    }
}
