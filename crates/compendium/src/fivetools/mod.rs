//! Importer for the 5etools JSON data folder (docs/TODO.md §1, "5etools JSON format").
//!
//! Phase 1 reads monsters (with `_copy` and templates), spells (with class lists) and
//! conditions, diseases and statuses. Files are found through the folder's own indexes
//! (`bestiary/index.json`, `spells/index.json`), so homebrew listed there imports too.

mod copy;
mod details;
mod json;
mod variables;

use std::collections::{BTreeMap, HashSet};

use serde_json::Value;

use crate::{
    Catalog, DataFiles, Details, Entry, EntryKind, FilesError, SourceMeta, Warning, strip_tags,
};

/// The folder can't be imported at all.
#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("not a 5etools data folder: {0} is missing")]
    NotFiveTools(&'static str),
    #[error(transparent)]
    Files(#[from] FilesError),
}

/// Properties whose strings make up an entry's search text.
const TEXT_PROPS: &[&str] = &[
    "entries",
    "entriesHigherLevel",
    "trait",
    "action",
    "bonus",
    "reaction",
    "legendary",
    "mythic",
    "spellcasting",
    "variant",
];

struct Loader<'f> {
    files: &'f dyn DataFiles,
    warnings: Vec<Warning>,
}

impl Loader<'_> {
    fn warn(&mut self, file: &str, entry: Option<String>, message: impl Into<String>) {
        self.warnings.push(Warning {
            file: file.to_owned(),
            entry,
            message: message.into(),
        });
    }

    /// Reads and parses a JSON file. Missing or invalid files become warnings.
    fn json(&mut self, path: &str) -> Result<Option<Value>, FilesError> {
        let Some(bytes) = self.files.read(path)? else {
            return Ok(None);
        };
        match serde_json::from_slice(&bytes) {
            Ok(value) => Ok(Some(value)),
            Err(error) => {
                self.warn(path, None, format!("invalid JSON: {error}"));
                Ok(None)
            }
        }
    }

    /// Files listed in a folder's `index.json` (`{ "MM": "bestiary-mm.json", … }`).
    fn indexed_files(&mut self, folder: &str) -> Result<Vec<String>, FilesError> {
        let index_path = format!("{folder}/index.json");
        let Some(Value::Object(index)) = self.json(&index_path)? else {
            self.warn(
                &index_path,
                None,
                "missing; nothing imported from this folder",
            );
            return Ok(Vec::new());
        };
        let mut seen = HashSet::new();
        Ok(index
            .values()
            .filter_map(Value::as_str)
            .filter(|name| seen.insert(name.to_string()))
            .map(|name| format!("{folder}/{name}"))
            .collect())
    }

    /// Every item of `prop` in `paths`, paired with the file it came from.
    fn collect(
        &mut self,
        paths: &[String],
        prop: &str,
    ) -> Result<Vec<(String, Value)>, FilesError> {
        let mut out = Vec::new();
        for path in paths {
            match self.json(path)? {
                Some(file) => {
                    if let Some(items) = file.get(prop).and_then(Value::as_array) {
                        out.extend(items.iter().cloned().map(|item| (path.clone(), item)));
                    }
                }
                None => self.warn(path, None, "listed in index.json but missing"),
            }
        }
        Ok(out)
    }
}

/// Reads a 5etools data folder into a [`Catalog`]. Problems with single files or entries
/// are reported as warnings; only a folder that isn't 5etools data is an error.
pub fn load(files: &dyn DataFiles) -> Result<Catalog, LoadError> {
    let mut loader = Loader {
        files,
        warnings: Vec::new(),
    };
    let books = loader
        .json("books.json")?
        .ok_or(LoadError::NotFiveTools("books.json"))?;
    let adventures = loader.json("adventures.json")?;

    let mut sources: BTreeMap<String, SourceMeta> = BTreeMap::new();
    for (list, prop, fixed_group) in [
        (Some(&books), "book", None),
        (adventures.as_ref(), "adventure", Some("adventure")),
    ] {
        for item in list
            .and_then(|l| l.get(prop))
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(id) = item
                .get("source")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            sources
                .entry(id.to_lowercase())
                .or_insert_with(|| SourceMeta {
                    id: id.to_owned(),
                    name: item
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or(id)
                        .to_owned(),
                    group: fixed_group
                        .map(str::to_owned)
                        .or_else(|| item.get("group").and_then(Value::as_str).map(str::to_owned)),
                    published: item
                        .get("published")
                        .and_then(Value::as_str)
                        .map(str::to_owned),
                });
        }
    }

    let mut entries = Vec::new();

    // Monsters: resolve templates (which may copy each other), then every monster.
    let bestiary_files = loader.indexed_files("bestiary")?;
    let monsters = loader.collect(&bestiary_files, "monster")?;
    let raw_templates: Vec<Value> = loader
        .json("bestiary/template.json")?
        .and_then(|file| file.get("monsterTemplate").cloned())
        .and_then(|list| list.as_array().cloned())
        .unwrap_or_default();
    let mut template_resolver = copy::Resolver::new(&raw_templates, &[], &[]);
    let templates: Vec<Value> = (0..raw_templates.len())
        .filter_map(|i| template_resolver.resolve(i).ok())
        .collect();
    let raw_monsters: Vec<Value> = monsters.iter().map(|(_, value)| value.clone()).collect();
    let mut resolver = copy::Resolver::new(&raw_monsters, &templates, copy::PRESERVE_MONSTER);
    for (index, (file, raw)) in monsters.iter().enumerate() {
        let resolved = resolver.resolve(index);
        push_entry(
            &mut loader,
            &mut entries,
            EntryKind::Monster,
            file,
            raw,
            resolved,
            |data| Details::Monster(details::monster(data)),
        );
    }
    drop(resolver);

    // Spells, with class lists from the generated lookup.
    let spell_files = loader.indexed_files("spells")?;
    let spells = loader.collect(&spell_files, "spell")?;
    let lookup = loader.json("generated/gendata-spell-source-lookup.json")?;
    let raw_spells: Vec<Value> = spells.iter().map(|(_, value)| value.clone()).collect();
    let mut resolver = copy::Resolver::new(&raw_spells, &[], &[]);
    for (index, (file, raw)) in spells.iter().enumerate() {
        let resolved = resolver.resolve(index);
        push_entry(
            &mut loader,
            &mut entries,
            EntryKind::Spell,
            file,
            raw,
            resolved,
            |data| {
                let name = data.get("name").and_then(Value::as_str).unwrap_or("");
                let source = data.get("source").and_then(Value::as_str).unwrap_or("");
                Details::Spell(details::spell(
                    data,
                    details::spell_classes(lookup.as_ref(), name, source),
                ))
            },
        );
    }
    drop(resolver);

    // Conditions, diseases and statuses share one file and have no inheritance.
    let rules_file = "conditionsdiseases.json".to_owned();
    if let Some(file) = loader.json(&rules_file)? {
        for (prop, kind) in [
            ("condition", EntryKind::Condition),
            ("disease", EntryKind::Disease),
            ("status", EntryKind::Status),
        ] {
            for raw in file
                .get(prop)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                push_entry(
                    &mut loader,
                    &mut entries,
                    kind,
                    &rules_file,
                    raw,
                    Ok(raw.clone()),
                    |_| Details::None,
                );
            }
        }
    }

    // Each kind + name + source once (the first wins), and a source for every entry.
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(entries.len());
    for entry in entries {
        if seen.insert((entry.kind, entry.key())) {
            unique.push(entry);
        } else {
            loader.warn(
                "",
                Some(format!("{}|{}", entry.name, entry.source)),
                format!("duplicate {}, skipped", entry.kind.as_str()),
            );
        }
    }
    for entry in &unique {
        sources
            .entry(entry.source.to_lowercase())
            .or_insert_with(|| SourceMeta {
                id: entry.source.clone(),
                name: entry.source.clone(),
                group: None,
                published: None,
            });
    }
    let used: HashSet<String> = unique.iter().map(|e| e.source.to_lowercase()).collect();

    Ok(Catalog {
        sources: sources
            .into_iter()
            .filter(|(key, _)| used.contains(key))
            .map(|(_, meta)| meta)
            .collect(),
        entries: unique,
        warnings: loader.warnings,
    })
}

fn push_entry(
    loader: &mut Loader<'_>,
    entries: &mut Vec<Entry>,
    kind: EntryKind,
    file: &str,
    raw: &Value,
    resolved: Result<Value, String>,
    details: impl FnOnce(&Value) -> Details,
) {
    let name = raw.get("name").and_then(Value::as_str);
    let source = raw.get("source").and_then(Value::as_str);
    let (Some(name), Some(source)) = (name, source) else {
        loader.warn(
            file,
            None,
            format!("{} without name or source, skipped", kind.as_str()),
        );
        return;
    };
    let label = format!("{name}|{source}");
    let data = match resolved {
        Ok(data) => data,
        Err(why) => {
            loader.warn(file, Some(label), why);
            return;
        }
    };
    let mut texts = Vec::new();
    for prop in TEXT_PROPS {
        if let Some(value) = data.get(*prop) {
            json::collect_strings(value, &mut texts);
        }
    }
    let search_text = texts
        .into_iter()
        .map(strip_tags)
        .collect::<Vec<_>>()
        .join(" ");
    entries.push(Entry {
        kind,
        name: name.to_owned(),
        source: source.to_owned(),
        page: data.get("page").and_then(Value::as_i64),
        original: (raw != &data).then(|| raw.clone()),
        details: details(&data),
        search_text,
        data,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// An in-memory data folder.
    struct Files(HashMap<&'static str, String>);

    impl DataFiles for Files {
        fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
            Ok(self.0.get(path).map(|text| text.clone().into_bytes()))
        }
    }

    fn sample() -> Files {
        let mut files = HashMap::new();
        files.insert("books.json", r#"{"book": [{"id": "TST", "source": "TST", "name": "Test Book", "group": "core", "published": "2026-01-01"}]}"#.into());
        files.insert(
            "bestiary/index.json",
            r#"{"TST": "bestiary-tst.json", "HB": "bestiary-hb.json"}"#.into(),
        );
        files.insert("bestiary/bestiary-tst.json", r#"{"monster": [
            {"name": "Test Brute", "source": "TST", "page": 3, "size": ["M"], "cr": "1", "str": 14,
             "senses": ["darkvision 60 ft."], "action": [{"name": "Club", "entries": ["{@atk mw} {@hit 4} to hit."]}]},
            {"name": "No Source"}
        ]}"#.into());
        files.insert("bestiary/bestiary-hb.json", r#"{"monster": [
            {"name": "Brute Boss", "source": "HB", "_copy": {"name": "Test Brute", "source": "TST", "_mod": {"_": {"mode": "setProp", "prop": "cr", "value": "3"}}}},
            {"name": "Broken", "source": "HB", "_copy": {"name": "Missing", "source": "TST"}}
        ]}"#.into());
        files.insert("spells/index.json", r#"{"TST": "spells-tst.json"}"#.into());
        files.insert("spells/spells-tst.json", r#"{"spell": [{"name": "Test Bolt", "source": "TST", "level": 1, "school": "V", "entries": ["Deals {@damage 2d8} damage."]}]}"#.into());
        files.insert(
            "generated/gendata-spell-source-lookup.json",
            r#"{"tst": {"test bolt": {"class": {"TST": {"Wizard": true}}}}}"#.into(),
        );
        files.insert(
            "conditionsdiseases.json",
            r#"{"condition": [{"name": "Dazed", "source": "TST", "entries": ["You are dazed."]}]}"#
                .into(),
        );
        Files(files)
    }

    #[test]
    fn loads_a_small_folder() {
        let catalog = load(&sample()).unwrap();
        let names: Vec<(&str, &str)> = catalog
            .entries
            .iter()
            .map(|e| (e.kind.as_str(), e.name.as_str()))
            .collect();
        assert_eq!(
            names,
            [
                ("monster", "Test Brute"),
                ("monster", "Brute Boss"),
                ("spell", "Test Bolt"),
                ("condition", "Dazed")
            ]
        );

        let boss = &catalog.entries[1];
        assert_eq!(boss.key(), "brute boss|hb");
        assert!(boss.original.is_some(), "copies keep their original");
        assert!(catalog.entries[0].original.is_none(), "plain entries don't");
        match &boss.details {
            Details::Monster(d) => assert_eq!((d.cr, d.darkvision), (Some(3.0), Some(60))),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            catalog.entries[0].search_text,
            "Club Melee Weapon Attack: +4 to hit."
        );
        match &catalog.entries[2].details {
            Details::Spell(d) => assert_eq!(d.classes[0].name, "Wizard"),
            other => panic!("{other:?}"),
        }

        let source_ids: Vec<(&str, &str)> = catalog
            .sources
            .iter()
            .map(|s| (s.id.as_str(), s.name.as_str()))
            .collect();
        assert_eq!(source_ids, [("HB", "HB"), ("TST", "Test Book")]);
        assert_eq!(catalog.warnings.len(), 2, "{:?}", catalog.warnings); // no source; broken copy
    }

    #[test]
    fn rejects_other_folders() {
        assert!(matches!(
            load(&Files(HashMap::new())),
            Err(LoadError::NotFiveTools("books.json"))
        ));
    }
}
