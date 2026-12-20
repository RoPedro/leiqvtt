//! Compendium data for leiqvtt (docs/TODO.md §1).
//!
//! Importers read an external data format into one format-independent list of
//! [`Entry`] values. The first importer reads the 5etools JSON data folder
//! ([`fivetools::load`]); the server stores the result in SQLite.
//!
//! This crate is pure (AGENTS.md rule 6): it never touches the filesystem. Files are read
//! through the [`DataFiles`] trait, which the server implements for a folder or a ZIP.

pub mod fivetools;
pub mod references;
mod tags;
pub mod visibility;

pub use tags::{Token, strip_tags, tokenize};

use serde_json::Value;

/// Read access to an import's files, by path relative to the data root
/// (for 5etools: the `data/` folder), with `/` separators.
pub trait DataFiles {
    /// The file's bytes, or `Ok(None)` when it doesn't exist.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError>;

    /// Every file under the data root, as paths `read` accepts. Used to report which files
    /// an import did not use, so a partial import never looks complete.
    fn list(&self) -> Result<Vec<String>, FilesError>;
}

/// A file could not be read (I/O error, size limit, bad archive…).
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct FilesError(pub String);

/// What kind of thing an entry is. Stored as its `as_str()` code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntryKind {
    Monster,
    Spell,
    Condition,
    Disease,
    Status,
    Item,
    MagicVariant,
    ItemGroup,
    ItemProperty,
    ItemType,
    ItemMastery,
    Class,
    Subclass,
    ClassFeature,
    SubclassFeature,
    Race,
    Background,
    Feat,
    OptionalFeature,
    CharOption,
    Action,
    Skill,
    Sense,
    Language,
    LanguageScript,
    VariantRule,
    Deity,
    Cult,
    Boon,
    Reward,
    Psionic,
    Object,
    Trap,
    Hazard,
    Vehicle,
    VehicleUpgrade,
    Recipe,
    Deck,
    Card,
    Table,
    Facility,
    LegendaryGroup,
    EncounterTable,
    NameTable,
    CraftPattern,
}

impl EntryKind {
    pub const ALL: &[EntryKind] = &[
        EntryKind::Monster,
        EntryKind::Spell,
        EntryKind::Condition,
        EntryKind::Disease,
        EntryKind::Status,
        EntryKind::Item,
        EntryKind::MagicVariant,
        EntryKind::ItemGroup,
        EntryKind::ItemProperty,
        EntryKind::ItemType,
        EntryKind::ItemMastery,
        EntryKind::Class,
        EntryKind::Subclass,
        EntryKind::ClassFeature,
        EntryKind::SubclassFeature,
        EntryKind::Race,
        EntryKind::Background,
        EntryKind::Feat,
        EntryKind::OptionalFeature,
        EntryKind::CharOption,
        EntryKind::Action,
        EntryKind::Skill,
        EntryKind::Sense,
        EntryKind::Language,
        EntryKind::LanguageScript,
        EntryKind::VariantRule,
        EntryKind::Deity,
        EntryKind::Cult,
        EntryKind::Boon,
        EntryKind::Reward,
        EntryKind::Psionic,
        EntryKind::Object,
        EntryKind::Trap,
        EntryKind::Hazard,
        EntryKind::Vehicle,
        EntryKind::VehicleUpgrade,
        EntryKind::Recipe,
        EntryKind::Deck,
        EntryKind::Card,
        EntryKind::Table,
        EntryKind::Facility,
        EntryKind::LegendaryGroup,
        EntryKind::EncounterTable,
        EntryKind::NameTable,
        EntryKind::CraftPattern,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            EntryKind::Monster => "monster",
            EntryKind::Spell => "spell",
            EntryKind::Condition => "condition",
            EntryKind::Disease => "disease",
            EntryKind::Status => "status",
            EntryKind::Item => "item",
            EntryKind::MagicVariant => "magic_variant",
            EntryKind::ItemGroup => "item_group",
            EntryKind::ItemProperty => "item_property",
            EntryKind::ItemType => "item_type",
            EntryKind::ItemMastery => "item_mastery",
            EntryKind::Class => "class",
            EntryKind::Subclass => "subclass",
            EntryKind::ClassFeature => "class_feature",
            EntryKind::SubclassFeature => "subclass_feature",
            EntryKind::Race => "race",
            EntryKind::Background => "background",
            EntryKind::Feat => "feat",
            EntryKind::OptionalFeature => "optional_feature",
            EntryKind::CharOption => "char_option",
            EntryKind::Action => "action",
            EntryKind::Skill => "skill",
            EntryKind::Sense => "sense",
            EntryKind::Language => "language",
            EntryKind::LanguageScript => "language_script",
            EntryKind::VariantRule => "variant_rule",
            EntryKind::Deity => "deity",
            EntryKind::Cult => "cult",
            EntryKind::Boon => "boon",
            EntryKind::Reward => "reward",
            EntryKind::Psionic => "psionic",
            EntryKind::Object => "object",
            EntryKind::Trap => "trap",
            EntryKind::Hazard => "hazard",
            EntryKind::Vehicle => "vehicle",
            EntryKind::VehicleUpgrade => "vehicle_upgrade",
            EntryKind::Recipe => "recipe",
            EntryKind::Deck => "deck",
            EntryKind::Card => "card",
            EntryKind::Table => "table",
            EntryKind::Facility => "facility",
            EntryKind::LegendaryGroup => "legendary_group",
            EntryKind::EncounterTable => "encounter_table",
            EntryKind::NameTable => "name_table",
            EntryKind::CraftPattern => "craft_pattern",
        }
    }
}

/// A book, adventure or homebrew collection that entries come from.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceMeta {
    /// Source code as used by entries, for example `MM` or `XPHB`.
    pub id: String,
    /// Full name; the code itself when the data doesn't name it (often homebrew).
    pub name: String,
    /// 5etools group (`core`, `supplement`, `setting`, …) or `adventure`.
    pub group: Option<String>,
    /// Publication date (`YYYY-MM-DD`) when known.
    pub published: Option<String>,
}

/// One compendium entry, ready to store.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub kind: EntryKind,
    /// Stable identity within the kind, in lower case: `name|source` for most kinds,
    /// longer for those whose names repeat (class features: `name|class|class
    /// source|level|source`). Tokens and links refer to entries by kind + key, so
    /// re-importing a newer version of the data keeps them working.
    pub key: String,
    pub name: String,
    pub source: String,
    pub page: Option<i64>,
    /// The entry after inheritance (`_copy`) is resolved: what clients render.
    pub data: Value,
    /// The entry exactly as in the file, when it differs from `data` (it used `_copy`).
    /// Kept so entries can be re-processed later without the original files.
    pub original: Option<Value>,
    /// Plain text (tags stripped) for full-text search.
    pub search_text: String,
    pub details: Details,
    /// Other keys this entry answers to: for a shared class feature, the per-class,
    /// per-level keys of the features it replaced (see `fivetools::shared`).
    pub aliases: Vec<String>,
}

pub fn entry_key(name: &str, source: &str) -> String {
    format!(
        "{}|{}",
        name.trim().to_lowercase(),
        source.trim().to_lowercase()
    )
}

/// Searchable, filterable fields per kind (stored in their own SQLite tables).
#[derive(Debug, Clone, PartialEq)]
pub enum Details {
    Monster(MonsterDetails),
    Spell(SpellDetails),
    Item(ItemDetails),
    /// Subclasses, class features and subclass features: which class (and subclass, and
    /// level) they belong to. A shared feature belongs to several.
    ClassRefs(Vec<ClassRef>),
    None,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ItemDetails {
    /// 5etools type code without its source (`M` melee weapon, `HA` heavy armor, `P` potion…).
    pub item_type: Option<String>,
    /// `none` for mundane gear, `common` … `artifact`, `varies`, `unknown`.
    pub rarity: Option<String>,
    /// Price in copper pieces, when the data gives one.
    pub value_cp: Option<i64>,
    /// Pounds.
    pub weight: Option<f64>,
    pub attunement: bool,
    pub weapon: bool,
    pub armor: bool,
    /// Key of the mundane item a generated magic item is built on (`longsword|phb`).
    pub base_item: Option<String>,
    /// Key of the generic magic variant it was generated from (`+1 weapon|dmg`).
    pub generic_variant: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClassRef {
    pub class_name: String,
    pub class_source: String,
    pub subclass_short_name: Option<String>,
    pub subclass_source: Option<String>,
    /// The level a feature is gained at; `None` for subclasses themselves.
    pub level: Option<i64>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MonsterDetails {
    /// Challenge rating as a number (1/4 = 0.25); `None` when unknown or custom.
    pub cr: Option<f64>,
    pub cr_text: Option<String>,
    /// Size letter: T, S, M, L, H or G (the first one when several are listed).
    pub size: Option<String>,
    pub creature_type: Option<String>,
    pub ac: Option<i64>,
    pub hp_average: Option<i64>,
    pub hp_formula: Option<String>,
    pub speed_walk: Option<i64>,
    pub passive_perception: Option<i64>,
    /// Vision ranges in feet, for token vision (docs/TODO.md §3.2).
    pub darkvision: Option<i64>,
    pub blindsight: Option<i64>,
    pub tremorsense: Option<i64>,
    pub truesight: Option<i64>,
    pub is_npc: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpellDetails {
    /// 0 for cantrips.
    pub level: i64,
    /// School letter (A, C, D, E, V, I, N, T…).
    pub school: Option<String>,
    pub ritual: bool,
    pub concentration: bool,
    /// Classes whose spell list includes the spell.
    pub classes: Vec<SpellClass>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpellClass {
    pub name: String,
    pub source: String,
}

/// Something the importer skipped or could not fully understand. The rest still imports.
#[derive(Debug, Clone, PartialEq)]
pub struct Warning {
    pub file: String,
    /// `name|source` of the entry, when the warning is about one entry.
    pub entry: Option<String>,
    pub message: String,
}

/// Why an import did not use a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SkipReason {
    /// `fluff-*.json`: lore text and image credits, not rules (imported later).
    Lore,
    /// `foundry*.json`: automation data for another VTT (a later source for automation).
    Automation,
    /// `book/` and `adventure/`: full book and adventure text (read in the VTT later).
    BookText,
    /// Data for 5etools' own site tools (generators, converters, changelog, images…).
    SiteTool,
    /// A file this importer doesn't recognize. Reported as a warning: it may be content
    /// that a newer 5etools version added.
    Unknown,
}

impl SkipReason {
    pub fn as_str(self) -> &'static str {
        match self {
            SkipReason::Lore => "lore",
            SkipReason::Automation => "automation",
            SkipReason::BookText => "book_text",
            SkipReason::SiteTool => "site_tool",
            SkipReason::Unknown => "unknown",
        }
    }
}

/// A file in the import that no entry came from.
#[derive(Debug, Clone, PartialEq)]
pub struct Skipped {
    pub path: String,
    pub reason: SkipReason,
}

/// Everything read from one import.
#[derive(Debug, Default)]
pub struct Catalog {
    pub sources: Vec<SourceMeta>,
    pub entries: Vec<Entry>,
    pub warnings: Vec<Warning>,
    /// Files present but not used, with why. Sorted by path.
    pub skipped: Vec<Skipped>,
}

impl Catalog {
    /// How many entries of each kind were read, in [`EntryKind::ALL`] order, without zeros.
    pub fn kind_counts(&self) -> Vec<(EntryKind, usize)> {
        EntryKind::ALL
            .iter()
            .map(|kind| {
                (
                    *kind,
                    self.entries.iter().filter(|e| e.kind == *kind).count(),
                )
            })
            .filter(|(_, count)| *count > 0)
            .collect()
    }

    /// How many files were skipped for each reason, without zeros.
    pub fn skipped_counts(&self) -> Vec<(SkipReason, usize)> {
        let mut counts: std::collections::BTreeMap<SkipReason, usize> = Default::default();
        for skipped in &self.skipped {
            *counts.entry(skipped.reason).or_default() += 1;
        }
        counts.into_iter().collect()
    }

    /// One line for logs: `4692 monster, 1038 spell, …`.
    pub fn kind_summary(&self) -> String {
        join_counts(self.kind_counts().into_iter().map(|(k, n)| (k.as_str(), n)))
    }

    /// One line for logs: `120 lore, 31 automation, …`, or `none`.
    pub fn skipped_summary(&self) -> String {
        let line = join_counts(
            self.skipped_counts()
                .into_iter()
                .map(|(r, n)| (r.as_str(), n)),
        );
        if line.is_empty() {
            "none".to_owned()
        } else {
            line
        }
    }
}

fn join_counts<'a>(counts: impl Iterator<Item = (&'a str, usize)>) -> String {
    counts
        .map(|(name, count)| format!("{count} {name}"))
        .collect::<Vec<_>>()
        .join(", ")
}
