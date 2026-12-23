//! Importer for the 5etools JSON data folder (docs/TODO.md §1, "5etools JSON format").
//!
//! Reads every kind of game content in the folder: monsters (with `_copy` and templates),
//! spells (with class lists), items (with generated magic variants), classes, subclasses
//! and their features, races (with subraces merged in), backgrounds, feats, optional
//! features, rules glossaries and the rest (see [`SIMPLE_FILES`]). Files are found
//! through the folder's own indexes (`bestiary/index.json`, `spells/index.json`,
//! `class/index.json`), so homebrew listed there imports too.
//!
//! Every file the import doesn't use is listed in [`Catalog::skipped`] with a reason, so
//! content a newer 5etools version adds can't go missing without a word.

mod classes;
mod copy;
mod details;
mod items;
mod json;
mod races;
mod shared;
mod table_links;
mod variables;
mod versions;

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::Value;

use crate::{
    Catalog, DataFiles, Details, Entry, EntryKind, FilesError, SkipReason, Skipped, SourceMeta,
    Warning, strip_tags,
};
use copy::{KeyFn, name_source_key};

/// One list in a file: (list property, kind, identity).
type SimpleList = (&'static str, EntryKind, KeyFn);

/// Files holding plain lists of entries. Entries are keyed by name + source unless their
/// names repeat within the kind.
const SIMPLE_FILES: &[(&str, &[SimpleList])] = &[
    (
        "actions.json",
        &[("action", EntryKind::Action, name_source_key)],
    ),
    (
        "backgrounds.json",
        &[("background", EntryKind::Background, name_source_key)],
    ),
    (
        "bastions.json",
        &[("facility", EntryKind::Facility, name_source_key)],
    ),
    (
        "charcreationoptions.json",
        &[("charoption", EntryKind::CharOption, name_source_key)],
    ),
    (
        "cultsboons.json",
        &[
            ("cult", EntryKind::Cult, name_source_key),
            ("boon", EntryKind::Boon, name_source_key),
        ],
    ),
    (
        "decks.json",
        &[
            ("deck", EntryKind::Deck, name_source_key),
            ("card", EntryKind::Card, card_key),
        ],
    ),
    ("deities.json", &[("deity", EntryKind::Deity, deity_key)]),
    (
        "encounters.json",
        &[("encounter", EntryKind::EncounterTable, name_source_key)],
    ),
    ("feats.json", &[("feat", EntryKind::Feat, name_source_key)]),
    (
        "homecrafts.json",
        &[("crochetPattern", EntryKind::CraftPattern, name_source_key)],
    ),
    (
        "languages.json",
        &[
            ("language", EntryKind::Language, name_source_key),
            ("languageScript", EntryKind::LanguageScript, name_source_key),
        ],
    ),
    (
        "names.json",
        &[("name", EntryKind::NameTable, name_source_key)],
    ),
    (
        "objects.json",
        &[("object", EntryKind::Object, name_source_key)],
    ),
    (
        "optionalfeatures.json",
        &[(
            "optionalfeature",
            EntryKind::OptionalFeature,
            name_source_key,
        )],
    ),
    (
        "psionics.json",
        &[("psionic", EntryKind::Psionic, name_source_key)],
    ),
    (
        "recipes.json",
        &[("recipe", EntryKind::Recipe, name_source_key)],
    ),
    (
        "rewards.json",
        &[("reward", EntryKind::Reward, name_source_key)],
    ),
    (
        "senses.json",
        &[("sense", EntryKind::Sense, name_source_key)],
    ),
    (
        "skills.json",
        &[("skill", EntryKind::Skill, name_source_key)],
    ),
    (
        "tables.json",
        &[("table", EntryKind::Table, name_source_key)],
    ),
    // Variant rules printed in books, extracted by 5etools ({@variantrule} links).
    (
        "generated/gendata-variantrules.json",
        &[("variantrule", EntryKind::VariantRule, name_source_key)],
    ),
    // Tables printed in books and adventures, extracted by 5etools ({@table} links).
    (
        "generated/gendata-tables.json",
        &[
            ("table", EntryKind::Table, name_source_key),
            ("tableGroup", EntryKind::Table, name_source_key),
        ],
    ),
    (
        "trapshazards.json",
        &[
            ("trap", EntryKind::Trap, name_source_key),
            ("hazard", EntryKind::Hazard, name_source_key),
        ],
    ),
    (
        "variantrules.json",
        &[("variantrule", EntryKind::VariantRule, name_source_key)],
    ),
    (
        "vehicles.json",
        &[
            ("vehicle", EntryKind::Vehicle, name_source_key),
            ("vehicleUpgrade", EntryKind::VehicleUpgrade, name_source_key),
        ],
    ),
    (
        "bestiary/legendarygroups.json",
        &[("legendaryGroup", EntryKind::LegendaryGroup, name_source_key)],
    ),
];

/// Top-level files of 5etools' own site tools: generators, converters, the changelog.
const SITE_TOOL_FILES: &[&str] = &[
    "changelog.json",
    "converter.json",
    "encounterbuilder.json",
    "life.json",
    "loot.json",
    "makebrew-creature.json",
    "makecards.json",
    "monsterfeatures.json",
    "msbcr.json",
    "renderdemo.json",
];

fn field<'v>(value: &'v Value, key: &str) -> Option<&'v str> {
    value.get(key).and_then(Value::as_str)
}

/// Cards repeat names across decks ("The Fool"), so the deck is part of the key.
fn card_key(value: &Value) -> Option<String> {
    Some(format!(
        "{}|{}",
        field(value, "set").unwrap_or("").to_lowercase(),
        name_source_key(value)?
    ))
}

/// Deities repeat names across pantheons, so the pantheon is part of the key.
fn deity_key(value: &Value) -> Option<String> {
    Some(format!(
        "{}|{}",
        field(value, "pantheon").unwrap_or("").to_lowercase(),
        name_source_key(value)?
    ))
}

fn subrace_key(value: &Value) -> Option<String> {
    Some(format!(
        "{}|{}|{}",
        name_source_key(value)?,
        field(value, "raceName")?.to_lowercase(),
        field(value, "raceSource")?.to_lowercase()
    ))
}

/// Item properties are named in their first entry or by their abbreviation (`V`).
fn item_property_key(value: &Value) -> Option<String> {
    Some(crate::entry_key(
        field(value, "abbreviation")?,
        field(value, "source")?,
    ))
}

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
    "additionalEntries",
];

struct Loader<'f> {
    files: &'f dyn DataFiles,
    warnings: Vec<Warning>,
    /// Every file read, for the skipped-files report.
    read: HashSet<String>,
    /// Monster templates, which monster versions may apply.
    monster_templates: Vec<Value>,
    /// Legendary group templates ("Shadow Dragon"), which legendary group versions apply.
    legendary_templates: Vec<Value>,
    /// Shared item text (`itemEntry`, by key) that items include with `{#itemEntry …}`.
    item_templates: HashMap<String, Value>,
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
        self.read.insert(path.to_owned());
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
        read: HashSet::new(),
        monster_templates: Vec::new(),
        legendary_templates: Vec::new(),
        item_templates: HashMap::new(),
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
    let template_file = loader.json("bestiary/template.json")?;
    let template_list = |prop: &str| -> Vec<Value> {
        template_file
            .as_ref()
            .and_then(|file| file.get(prop))
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let raw_templates = template_list("monsterTemplate");
    loader.legendary_templates = template_list("legendaryGroupTemplate");
    let mut template_resolver = copy::Resolver::new(&raw_templates, &[], &[]);
    let templates: Vec<Value> = (0..raw_templates.len())
        .filter_map(|i| template_resolver.resolve(i).ok())
        .collect();
    loader.monster_templates = templates.clone();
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
            name_source_key,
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
            name_source_key,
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
                    name_source_key,
                    |_| Details::None,
                );
            }
        }
    }

    load_simple(&mut loader, &mut entries)?;
    load_items(&mut loader, &mut entries)?;
    load_classes(&mut loader, &mut entries)?;
    load_races(&mut loader, &mut entries)?;

    // Each kind + name + source once (the first wins), and a source for every entry.
    let mut seen = HashSet::new();
    let mut unique = Vec::with_capacity(entries.len());
    for entry in entries {
        if seen.insert((entry.kind, entry.key.clone())) {
            unique.push(entry);
        } else {
            loader.warn(
                "",
                Some(format!("{}|{}", entry.name, entry.source)),
                format!("duplicate {}, skipped", entry.kind.as_str()),
            );
        }
    }
    // Shared class features never mix rules editions (see `shared`).
    let published: HashMap<String, Option<String>> = sources
        .iter()
        .map(|(id, meta)| (id.clone(), meta.published.clone()))
        .collect();
    shared::merge_repeated_features(&mut unique, |entry| {
        let published = published
            .get(&entry.source.to_lowercase())
            .and_then(Option::as_deref);
        crate::visibility::entry_edition(&entry.data)
            .or_else(|| crate::visibility::source_edition(&entry.source, published))
            == Some(crate::visibility::Edition::Dnd2024)
    });
    table_links::link_items(&mut unique, |entry| {
        let published = published
            .get(&entry.source.to_lowercase())
            .and_then(Option::as_deref);
        crate::visibility::entry_edition(&entry.data)
            .or_else(|| crate::visibility::source_edition(&entry.source, published))
            == Some(crate::visibility::Edition::Dnd2024)
    });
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
    let skipped = skipped_files(&mut loader)?;

    Ok(Catalog {
        sources: sources
            .into_iter()
            .filter(|(key, _)| used.contains(key))
            .map(|(_, meta)| meta)
            .collect(),
        entries: unique,
        warnings: loader.warnings,
        skipped,
    })
}

/// Every entry of a list of (file, raw) pairs, with `_copy` resolved by `key`.
/// `extra` raws can be copied from but aren't entries themselves.
#[allow(clippy::too_many_arguments)]
fn push_list(
    loader: &mut Loader<'_>,
    entries: &mut Vec<Entry>,
    kind: EntryKind,
    list: &[(String, Value)],
    extra: &[Value],
    key: KeyFn,
    details: impl Fn(&Value) -> Details + Copy,
) {
    let mut raws: Vec<Value> = list.iter().map(|(_, value)| value.clone()).collect();
    raws.extend(extra.iter().cloned());
    let mut resolver = copy::Resolver::with_key(&raws, &[], &[], key);
    for (index, (file, raw)) in list.iter().enumerate() {
        let resolved = resolver.resolve(index);
        push_entry(loader, entries, kind, file, raw, resolved, key, details);
    }
}

fn load_simple(loader: &mut Loader<'_>, entries: &mut Vec<Entry>) -> Result<(), FilesError> {
    for (path, lists) in SIMPLE_FILES {
        let Some(file) = loader.json(path)? else {
            continue;
        };
        for (prop, kind, key) in *lists {
            let list: Vec<(String, Value)> = file
                .get(*prop)
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|raw| (path.to_string(), raw.clone()))
                .collect();
            push_list(loader, entries, *kind, &list, &[], *key, |_| Details::None);
        }
    }
    Ok(())
}

fn list_of(file: Option<&Value>, path: &str, prop: &str) -> Vec<(String, Value)> {
    file.and_then(|f| f.get(prop))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|raw| (path.to_owned(), raw.clone()))
        .collect()
}

fn load_items(loader: &mut Loader<'_>, entries: &mut Vec<Entry>) -> Result<(), FilesError> {
    let base_path = "items-base.json";
    let base_file = loader.json(base_path)?;
    let items_path = "items.json";
    let items_file = loader.json(items_path)?;
    let variants_path = "magicvariants.json";
    let variants_file = loader.json(variants_path)?;

    for (_, template) in list_of(base_file.as_ref(), base_path, "itemEntry") {
        if let Some(key) = name_source_key(&template) {
            loader.item_templates.insert(key, template);
        }
    }
    let bases = list_of(base_file.as_ref(), base_path, "baseitem");
    let items = list_of(items_file.as_ref(), items_path, "item");
    let base_raws: Vec<Value> = bases.iter().map(|(_, v)| v.clone()).collect();
    let item_details = |data: &Value| Details::Item(items::details(data));

    // Named items first, so a hand-written "+1 Longsword" wins over a generated one.
    push_list(
        loader,
        entries,
        EntryKind::Item,
        &items,
        &base_raws,
        name_source_key,
        item_details,
    );
    push_list(
        loader,
        entries,
        EntryKind::Item,
        &bases,
        &[],
        name_source_key,
        item_details,
    );
    let groups = list_of(items_file.as_ref(), items_path, "itemGroup");
    push_list(
        loader,
        entries,
        EntryKind::ItemGroup,
        &groups,
        &[],
        name_source_key,
        item_details,
    );

    // Glossaries: properties (Versatile), types (Martial Weapon), weapon masteries (Sap).
    let mut properties = list_of(base_file.as_ref(), base_path, "itemProperty");
    for (_, raw) in &mut properties {
        if raw.get("name").is_none() {
            let name = raw
                .pointer("/entries/0/name")
                .or_else(|| raw.get("abbreviation"))
                .cloned();
            if let (Some(name), Some(object)) = (name, raw.as_object_mut()) {
                object.insert("name".into(), name);
            }
        }
    }
    push_list(
        loader,
        entries,
        EntryKind::ItemProperty,
        &properties,
        &[],
        item_property_key,
        |_| Details::None,
    );
    let types = list_of(base_file.as_ref(), base_path, "itemType");
    push_list(
        loader,
        entries,
        EntryKind::ItemType,
        &types,
        &[],
        item_property_key,
        |_| Details::None,
    );
    let masteries = list_of(base_file.as_ref(), base_path, "itemMastery");
    push_list(
        loader,
        entries,
        EntryKind::ItemMastery,
        &masteries,
        &[],
        name_source_key,
        |_| Details::None,
    );

    // Generic magic variants keep their source in `inherits`; resolve their `_copy`s,
    // fill them in, then build every specific item from the mundane base items.
    let mut variants = list_of(variants_file.as_ref(), variants_path, "magicvariant");
    for (_, raw) in &mut variants {
        if raw.get("source").is_none()
            && let Some(source) = raw.pointer("/inherits/source").cloned()
            && let Some(object) = raw.as_object_mut()
        {
            object.insert("source".into(), source);
        }
    }
    let raws: Vec<Value> = variants.iter().map(|(_, v)| v.clone()).collect();
    let mut resolver = copy::Resolver::with_key(&raws, &[], &[], items::variant_key);
    let mut finished = Vec::new();
    for (index, (file, raw)) in variants.iter().enumerate() {
        let resolved = resolver.resolve(index).map(|mut v| {
            items::finish_generic_variant(&mut v);
            v
        });
        if let Ok(v) = &resolved {
            finished.push(v.clone());
        }
        push_entry(
            loader,
            entries,
            EntryKind::MagicVariant,
            file,
            raw,
            resolved,
            name_source_key,
            item_details,
        );
    }
    drop(resolver);
    let base_resolved: Vec<Value> = entries
        .iter()
        .filter(|e| e.kind == EntryKind::Item)
        .filter(|e| {
            bases
                .iter()
                .any(|(_, b)| name_source_key(b).as_deref() == Some(e.key.as_str()))
        })
        .map(|e| e.data.clone())
        .collect();
    let existing: HashSet<String> = entries
        .iter()
        .filter(|e| e.kind == EntryKind::Item)
        .map(|e| e.key.clone())
        .collect();
    for item in items::specific_variants(&base_resolved, &finished) {
        if name_source_key(&item).is_some_and(|k| existing.contains(&k)) {
            continue;
        }
        push_entry(
            loader,
            entries,
            EntryKind::Item,
            variants_path,
            &item,
            Ok(item.clone()),
            name_source_key,
            item_details,
        );
    }
    Ok(())
}

fn load_classes(loader: &mut Loader<'_>, entries: &mut Vec<Entry>) -> Result<(), FilesError> {
    let files = loader.indexed_files("class")?;
    let mut lists: [Vec<(String, Value)>; 4] = Default::default();
    for path in &files {
        let Some(file) = loader.json(path)? else {
            loader.warn(path, None, "listed in index.json but missing");
            continue;
        };
        for (list, prop) in
            lists
                .iter_mut()
                .zip(["class", "subclass", "classFeature", "subclassFeature"])
        {
            list.extend(list_of(Some(&file), path, prop));
        }
    }
    let [class_list, subclasses, mut features, mut subclass_features] = lists;
    // The one fact taken from the Foundry automation data: which kind of action a feature
    // takes. Its text doesn't always say so in words.
    let foundry_path = "class/foundry.json";
    let foundry = loader.json(foundry_path)?;
    for (list, prop, key) in [
        (
            &mut features,
            "classFeature",
            classes::class_feature_key as KeyFn,
        ),
        (
            &mut subclass_features,
            "subclassFeature",
            classes::subclass_feature_key as KeyFn,
        ),
    ] {
        let activations: HashMap<String, &'static str> =
            list_of(foundry.as_ref(), foundry_path, prop)
                .iter()
                .filter_map(|(_, value)| Some((key(value)?, classes::activation(value)?)))
                .collect();
        for (_, feature) in list {
            if let Some(activation) = key(feature).and_then(|k| activations.get(&k))
                && let Some(object) = feature.as_object_mut()
            {
                object.insert("activationType".into(), Value::from(*activation));
            }
        }
    }
    push_list(
        loader,
        entries,
        EntryKind::Class,
        &class_list,
        &[],
        name_source_key,
        |_| Details::None,
    );
    push_list(
        loader,
        entries,
        EntryKind::Subclass,
        &subclasses,
        &[],
        classes::subclass_key,
        |d| Details::ClassRefs(vec![classes::class_ref(d, true)]),
    );
    push_list(
        loader,
        entries,
        EntryKind::ClassFeature,
        &features,
        &[],
        classes::class_feature_key,
        |d| Details::ClassRefs(vec![classes::class_ref(d, false)]),
    );
    push_list(
        loader,
        entries,
        EntryKind::SubclassFeature,
        &subclass_features,
        &[],
        classes::subclass_feature_key,
        |d| Details::ClassRefs(vec![classes::class_ref(d, false)]),
    );
    Ok(())
}

fn load_races(loader: &mut Loader<'_>, entries: &mut Vec<Entry>) -> Result<(), FilesError> {
    let path = "races.json";
    let Some(file) = loader.json(path)? else {
        return Ok(());
    };
    let race_list = list_of(Some(&file), path, "race");
    let subrace_list = list_of(Some(&file), path, "subrace");

    let resolve_all = |list: &[(String, Value)], key: KeyFn| -> Vec<Result<Value, String>> {
        let raws: Vec<Value> = list.iter().map(|(_, v)| v.clone()).collect();
        let mut resolver = copy::Resolver::with_key(&raws, &[], &[], key);
        (0..raws.len()).map(|i| resolver.resolve(i)).collect()
    };
    let races = resolve_all(&race_list, name_source_key);
    let subraces = resolve_all(&subrace_list, subrace_key);

    for ((_, raw), race) in race_list.iter().zip(races) {
        let race = match race {
            Ok(race) => race,
            Err(why) => {
                push_entry(
                    loader,
                    entries,
                    EntryKind::Race,
                    path,
                    raw,
                    Err(why),
                    name_source_key,
                    |_| Details::None,
                );
                continue;
            }
        };
        let (Some(name), Some(source)) = (field(&race, "name"), field(&race, "source")) else {
            push_entry(
                loader,
                entries,
                EntryKind::Race,
                path,
                raw,
                Ok(race.clone()),
                name_source_key,
                |_| Details::None,
            );
            continue;
        };
        // A subrace's parent can come from its own `_copy` (Amonkhet copies the Variant
        // Human), so match on the resolved subrace.
        let mine: Vec<&Value> = subraces
            .iter()
            .filter_map(|sub| sub.as_ref().ok())
            .filter(|sub| is_child(sub, name, source))
            .collect();
        if mine.is_empty() {
            push_entry(
                loader,
                entries,
                EntryKind::Race,
                path,
                raw,
                Ok(race.clone()),
                name_source_key,
                |_| Details::None,
            );
            continue;
        }
        // The parent race itself, listing its subraces; "(Base)" when an unnamed subrace
        // takes the plain name.
        let mut base = race.clone();
        if let Some(object) = base.as_object_mut() {
            if mine.iter().any(|s| s.get("name").is_none()) {
                object.insert("name".into(), Value::String(format!("{name} (Base)")));
            }
            let names: Vec<Value> = mine
                .iter()
                .map(|s| Value::String(races::subrace_name(name, field(s, "name"))))
                .collect();
            object.insert("subraceNames".into(), Value::Array(names));
        }
        push_entry(
            loader,
            entries,
            EntryKind::Race,
            path,
            &base,
            Ok(base.clone()),
            name_source_key,
            |_| Details::None,
        );
        for sub in mine {
            let merged = races::merge_subrace(&race, sub).map_err(|why| {
                format!(
                    "subrace {}: {why}",
                    field(sub, "name").unwrap_or("(unnamed)")
                )
            });
            let label = match &merged {
                Ok(m) => m.clone(),
                Err(_) => race.clone(),
            };
            push_entry(
                loader,
                entries,
                EntryKind::Race,
                path,
                &label,
                merged,
                name_source_key,
                |_| Details::None,
            );
        }
    }
    // Subraces that failed, or whose parent race isn't in the data.
    for ((_, sub_raw), sub) in subrace_list.iter().zip(&subraces) {
        let why = match sub {
            Err(why) => why.clone(),
            Ok(sub) => {
                let has_parent = race_list.iter().any(|(_, r)| {
                    field(r, "name")
                        .zip(field(r, "source"))
                        .is_some_and(|(n, s)| is_child(sub, n, s))
                });
                if has_parent {
                    continue;
                }
                "parent race not found".to_owned()
            }
        };
        loader.warn(
            path,
            Some(format!(
                "{}|{}",
                field(sub_raw, "name").unwrap_or("(unnamed)"),
                field(sub_raw, "raceName").unwrap_or("?")
            )),
            format!("subrace skipped: {why}"),
        );
    }
    Ok(())
}

fn is_child(subrace: &Value, race_name: &str, race_source: &str) -> bool {
    field(subrace, "raceName").is_some_and(|n| n.eq_ignore_ascii_case(race_name))
        && field(subrace, "raceSource").is_some_and(|s| s.eq_ignore_ascii_case(race_source))
}

/// Why a file nobody read was skipped.
fn skip_reason(path: &str) -> SkipReason {
    let file = path.rsplit('/').next().unwrap_or(path);
    if file.starts_with("fluff-") {
        SkipReason::Lore
    } else if file.starts_with("foundry") {
        SkipReason::Automation
    } else if path.starts_with("book/") || path.starts_with("adventure/") {
        SkipReason::BookText
    } else if SITE_TOOL_FILES.contains(&path)
        || path.starts_with("generated/")
        || !file.ends_with(".json")
        || file == "sources.json"
    {
        SkipReason::SiteTool
    } else {
        SkipReason::Unknown
    }
}

fn skipped_files(loader: &mut Loader<'_>) -> Result<Vec<Skipped>, FilesError> {
    let mut all = loader.files.list()?;
    all.sort();
    let mut skipped = Vec::new();
    for path in all {
        if loader.read.contains(&path) {
            continue;
        }
        let reason = skip_reason(&path);
        if reason == SkipReason::Unknown {
            loader.warn(&path, None, "file not recognized; nothing imported from it");
        }
        skipped.push(Skipped { path, reason });
    }
    Ok(skipped)
}

#[allow(clippy::too_many_arguments)]
fn push_entry(
    loader: &mut Loader<'_>,
    entries: &mut Vec<Entry>,
    kind: EntryKind,
    file: &str,
    raw: &Value,
    resolved: Result<Value, String>,
    key: KeyFn,
    details: impl Fn(&Value) -> Details + Copy,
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
    let Some(entry_key) = key(&data) else {
        loader.warn(
            file,
            Some(label.clone()),
            format!("{} without its identifying fields, skipped", kind.as_str()),
        );
        return;
    };
    let mut data = data;
    if matches!(kind, EntryKind::Item | EntryKind::MagicVariant)
        && !loader.item_templates.is_empty()
    {
        items::apply_item_templates(&mut data, &loader.item_templates);
    }

    // Versions become entries of their own; the parent lists their names.
    let is_monster = kind == EntryKind::Monster;
    let preserve: &[&str] = if is_monster {
        copy::PRESERVE_MONSTER
    } else {
        &[]
    };
    let templates: &[Value] = match kind {
        EntryKind::Monster => &loader.monster_templates,
        EntryKind::LegendaryGroup => &loader.legendary_templates,
        _ => &[],
    };
    let versions = versions::expand(&data, templates, preserve, is_monster);
    if !versions.is_empty()
        && let Some(object) = data.as_object_mut()
    {
        object.shift_remove("_versions");
        let names: Vec<Value> = versions
            .iter()
            .filter_map(|v| v.as_ref().ok()?.get("name").cloned())
            .collect();
        object.insert("versionNames".into(), Value::Array(names));
    }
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
        key: entry_key,
        name: data
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or(name)
            .to_owned(),
        source: source.to_owned(),
        page: data.get("page").and_then(Value::as_i64),
        original: (raw != &data).then(|| raw.clone()),
        details: details(&data),
        search_text,
        data,
        aliases: Vec::new(),
    });
    for version in versions {
        match version {
            Ok(v) => push_entry(loader, entries, kind, file, &v, Ok(v.clone()), key, details),
            Err(why) => loader.warn(file, Some(label.clone()), why),
        }
    }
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

        fn list(&self) -> Result<Vec<String>, FilesError> {
            Ok(self.0.keys().map(|k| k.to_string()).collect())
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

    /// The sample plus one of each newer kind, and files that should be skipped.
    fn full_sample() -> Files {
        let mut files = sample().0;
        files.insert(
            "class/foundry.json",
            r#"{"classFeature": [{"name": "Jack of All Trades", "source": "TST", "className": "Bard",
                "classSource": "TST", "level": 2, "activities": [{"activation": {"type": "bonus"}}]}]}"#
                .into(),
        );
        files.insert("class/index.json", r#"{"bard": "class-bard.json"}"#.into());
        files.insert("class/class-bard.json", r#"{
            "class": [{"name": "Bard", "source": "TST", "hd": {"number": 1, "faces": 8}}],
            "subclass": [{"name": "College of Tests", "shortName": "Tests", "source": "TST", "className": "Bard", "classSource": "TST"}],
            "classFeature": [
                {"name": "Jack of All Trades", "source": "TST", "className": "Bard", "classSource": "TST", "level": 2, "entries": ["Add half your proficiency bonus."]},
                {"name": "Ability Score Improvement", "source": "TST", "className": "Bard", "classSource": "TST", "level": 4, "entries": ["+2"]},
                {"name": "Ability Score Improvement", "source": "TST", "className": "Bard", "classSource": "TST", "level": 8, "entries": ["+2"]}
            ],
            "subclassFeature": [{"name": "Testing Words", "source": "TST", "className": "Bard", "classSource": "TST",
                "subclassShortName": "Tests", "subclassSource": "TST", "level": 3, "entries": ["Words."]}]
        }"#.into());
        files.insert("items-base.json", r#"{
            "baseitem": [{"name": "Test Sword", "source": "TST", "edition": "classic", "type": "M", "rarity": "none",
                "weight": 3, "value": 1500, "dmg1": "1d8", "dmgType": "S", "weapon": true}],
            "itemProperty": [{"abbreviation": "V", "source": "TST", "entries": [{"name": "Versatile", "entries": ["Two hands."]}]}]
        }"#.into());
        files.insert("items.json", r#"{"item": [{"name": "Cloak of Testing", "source": "TST", "rarity": "uncommon",
            "reqAttune": true, "wondrous": true, "bonusAc": "+1", "entries": ["+1 to AC."]}], "itemGroup": []}"#.into());
        files.insert("magicvariants.json", r#"{"magicvariant": [{"name": "+1 Weapon", "edition": "classic", "type": "GV|TST",
            "requires": [{"weapon": true}], "inherits": {"namePrefix": "+1 ", "source": "TST", "rarity": "uncommon",
            "bonusWeapon": "+1", "entries": ["A {=bonusWeapon} {=baseName/l}."]}}]}"#.into());
        files.insert("races.json", r#"{
            "race": [{"name": "Testfolk", "source": "TST", "ability": [{"dex": 2}], "entries": [{"name": "Speed", "entries": ["30 ft."]}]},
                     {"name": "Loner", "source": "TST", "entries": ["Alone."]}],
            "subrace": [{"name": "Tall", "source": "TST", "raceName": "Testfolk", "raceSource": "TST", "ability": [{"str": 1}]}]
        }"#.into());
        files.insert("feats.json", r#"{"feat": [
            {"name": "Test Caster", "source": "TST", "ability": [{"con": 1}], "entries": ["Concentration."]},
            {"name": "Test Initiate", "source": "TST", "entries": [{"name": "Cantrips", "entries": ["Any list."]}],
             "_versions": [{"name": "Test Initiate; Cleric", "source": "TST",
                "_mod": {"entries": {"mode": "replaceArr", "replace": "Cantrips", "items": {"name": "Cantrips", "entries": ["Cleric list."]}}}}]}
        ]}"#.into());
        files.insert("generated/gendata-tables.json", r#"{"table": [{"name": "Test Loot", "source": "TST", "rows": [["1", "A coin"]]}], "tableGroup": []}"#.into());
        files.insert("fluff-feats.json", "{}".into());
        files.insert("foundry-feats.json", "{}".into());
        files.insert("book/book-tst.json", "{}".into());
        files.insert("changelog.json", "[]".into());
        files.insert("brand-new-content.json", "{}".into());
        Files(files)
    }

    fn find<'c>(catalog: &'c Catalog, kind: EntryKind, name: &str) -> Vec<&'c Entry> {
        catalog
            .entries
            .iter()
            .filter(|e| e.kind == kind && e.name == name)
            .collect()
    }

    #[test]
    fn loads_classes_items_races_and_feats() {
        let catalog = load(&full_sample()).unwrap();

        // One class's feature at two levels: nothing to share, both keep their keys.
        let asi = find(
            &catalog,
            EntryKind::ClassFeature,
            "Ability Score Improvement",
        );
        assert_eq!(asi.len(), 2);
        let jack = find(&catalog, EntryKind::ClassFeature, "Jack of All Trades");
        assert_eq!(jack[0].key, "jack of all trades|bard|tst|2|tst");
        assert_eq!(jack[0].data["activationType"], "bonus", "from foundry.json");
        match &jack[0].details {
            Details::ClassRefs(r) => {
                assert_eq!((r[0].class_name.as_str(), r[0].level), ("Bard", Some(2)))
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            find(&catalog, EntryKind::Subclass, "College of Tests")[0].key,
            "tests|bard|tst|tst"
        );
        assert_eq!(
            find(&catalog, EntryKind::SubclassFeature, "Testing Words").len(),
            1
        );
        assert_eq!(find(&catalog, EntryKind::Class, "Bard").len(), 1);

        // Items: mundane, named magic, and the generated "+1 Test Sword".
        let plus_one = find(&catalog, EntryKind::Item, "+1 Test Sword");
        assert_eq!(plus_one.len(), 1, "generated from the magic variant");
        assert_eq!(plus_one[0].data["dmg1"], "1d8");
        assert_eq!(plus_one[0].data["entries"][0], "A +1 test sword.");
        match &find(&catalog, EntryKind::Item, "Test Sword")[0].details {
            Details::Item(d) => assert_eq!((d.value_cp, d.weapon), (Some(1500), true)),
            other => panic!("{other:?}"),
        }
        assert_eq!(find(&catalog, EntryKind::Item, "Cloak of Testing").len(), 1);
        assert_eq!(
            find(&catalog, EntryKind::MagicVariant, "+1 Weapon").len(),
            1
        );
        assert_eq!(
            find(&catalog, EntryKind::ItemProperty, "Versatile").len(),
            1
        );

        // Races: the parent, its merged subrace, and a race without subraces.
        let tall = find(&catalog, EntryKind::Race, "Testfolk (Tall)");
        assert_eq!(
            tall[0].data["ability"],
            serde_json::json!([{"dex": 2, "str": 1}])
        );
        assert_eq!(find(&catalog, EntryKind::Race, "Testfolk").len(), 1);
        assert_eq!(find(&catalog, EntryKind::Race, "Loner").len(), 1);

        assert_eq!(
            find(&catalog, EntryKind::Feat, "Test Caster")[0].data["ability"][0]["con"],
            1
        );

        // Versions are entries of their own; the parent lists them.
        let cleric = find(&catalog, EntryKind::Feat, "Test Initiate; Cleric");
        assert_eq!(cleric[0].data["entries"][0]["entries"][0], "Cleric list.");
        let parent = find(&catalog, EntryKind::Feat, "Test Initiate");
        assert_eq!(
            parent[0].data["versionNames"],
            serde_json::json!(["Test Initiate; Cleric"])
        );
        assert!(parent[0].data.get("_versions").is_none());

        // Tables from book text.
        assert_eq!(find(&catalog, EntryKind::Table, "Test Loot").len(), 1);

        // Unused files are reported, each with why; unknown ones also warn.
        let reasons: Vec<(&str, SkipReason)> = catalog
            .skipped
            .iter()
            .map(|s| (s.path.as_str(), s.reason))
            .collect();
        assert_eq!(
            reasons,
            [
                ("book/book-tst.json", SkipReason::BookText),
                ("brand-new-content.json", SkipReason::Unknown),
                ("changelog.json", SkipReason::SiteTool),
                ("fluff-feats.json", SkipReason::Lore),
                ("foundry-feats.json", SkipReason::Automation),
            ]
        );
        assert!(
            catalog
                .warnings
                .iter()
                .any(|w| w.file == "brand-new-content.json"),
            "{:?}",
            catalog.warnings
        );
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
        assert_eq!(boss.key, "brute boss|hb");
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
        // No source; broken copy; no class folder in this small sample.
        assert_eq!(catalog.warnings.len(), 3, "{:?}", catalog.warnings);
    }

    #[test]
    fn rejects_other_folders() {
        assert!(matches!(
            load(&Files(HashMap::new())),
            Err(LoadError::NotFiveTools("books.json"))
        ));
    }
}
