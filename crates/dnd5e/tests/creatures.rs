//! NPC sheets from monster entries.
//!
//! `lich_like` is a made-up stat block with the same structure and numbers as the 2024
//! Lich (the reference NPC sheet), written for this test: no 5etools content ships in the
//! repo. `real_bestiary` checks the real data when `LEIQVTT_5ETOOLS_DATA` points to a
//! 5etools `data/` folder.

use std::path::PathBuf;

use leiqvtt_compendium::{DataFiles, EntryKind, FilesError};
use leiqvtt_dnd5e::creature::{Section, SpellFrequency};
use leiqvtt_dnd5e::rollable::{AttackKind, Rollable, Uses};
use leiqvtt_dnd5e::{Ability, DamageType, Overrides, Proficiency, Skill, derive, fivetools};
use serde_json::{Value, json};

fn lich_like() -> Value {
    json!({
        "name": "Bone Sage", "source": "TEST", "page": 7,
        "size": ["M"], "type": {"type": "undead", "tags": ["wizard"]}, "alignment": ["N", "E"],
        "ac": [20], "hp": {"average": 315, "formula": "42d8 + 126"}, "speed": {"walk": 30},
        "initiative": {"proficiency": 2},
        "str": 11, "dex": 16, "con": 16, "int": 21, "wis": 14, "cha": 16,
        "save": {"dex": "+10", "con": "+10", "int": "+12", "wis": "+9"},
        "skill": {"arcana": "+19", "history": "+12", "insight": "+9", "perception": "+9"},
        "senses": ["Truesight 120 ft."], "passive": 19,
        "resist": ["cold", "lightning"], "immune": ["necrotic", "poison"],
        "vulnerable": [{"vulnerable": ["radiant"], "note": "from holy relics", "cond": true}],
        "conditionImmune": ["charmed", "exhaustion", "frightened", "paralyzed", "poisoned"],
        "languages": ["all"], "gear": ["component pouch|xphb"],
        "cr": {"cr": "21", "xpLair": 41000},
        "spellcasting": [{
            "name": "Spellcasting", "type": "spellcasting", "ability": "int", "displayAs": "action",
            "headerEntries": ["It casts one of these spells (spell save {@dc 20}):"],
            "will": ["{@spell Detect Magic|XPHB}", "{@spell Fireball|XPHB} (level 5 version)"],
            "daily": {"2e": ["{@spell Dimension Door|XPHB}"], "1e": ["{@spell Power Word Kill|XPHB}"]}
        }],
        "trait": [
            {"name": "Legendary Resistance (4/Day, or 5/Day in Lair)", "entries": ["It can succeed instead."]},
            {"name": "Phylactery", "entries": ["It reforms in {@dice 1d10} days."]}
        ],
        "action": [
            {"name": "Multiattack", "entries": ["It makes three attacks."]},
            {"name": "Grave Bolt", "entries": ["{@atkr m,r} {@hit 12}, reach 5 ft. or range 120 ft. {@h}31 ({@damage 4d12 + 5}) Force damage."]},
            {"name": "Chill Grasp", "entries": ["{@atkr m} {@hit 12}, reach 5 ft. {@h}15 ({@damage 3d6 + 5}) Cold damage."]}
        ],
        "legendaryActionsLair": 4,
        "legendary": [
            {"name": "Blink", "entries": ["It teleports, and each creature nearby takes 11 ({@damage 2d10}) Necrotic damage."]},
            {"name": "Drain", "entries": ["{@actSave con} {@dc 20}, each creature nearby. {@actSaveFail} 31 ({@damage 9d6}) Necrotic damage. {@actSaveSuccess} Half damage."]}
        ]
    })
}

#[test]
fn npc_sheet_matches_the_printed_stat_block() {
    let conversion = fivetools::monster(&lich_like()).unwrap();
    assert!(conversion.warnings.is_empty(), "{:?}", conversion.warnings);
    let lich = conversion.creature;
    let d = derive(&lich, &Overrides::default());

    // Header line and defenses.
    assert_eq!(
        lich.origin.as_ref().map(|o| o.key.as_str()),
        Some("bone sage|test")
    );
    assert_eq!(lich.creature_type.tags, ["wizard"]);
    assert_eq!(d.armor_class.map(|s| s.value), Some(20));
    assert_eq!(d.hit_points_max.map(|s| s.value), Some(315));
    assert_eq!((d.initiative.bonus.value, d.initiative.score), (17, 27)); // +17 (27)
    assert_eq!(d.proficiency_bonus.value, 7);
    assert_eq!((d.xp, d.xp_lair), (Some(33_000), Some(41_000)));
    assert_eq!(d.passive_perception.value, 19);
    assert_eq!(
        lich.resistances[0].types,
        [DamageType::Cold, DamageType::Lightning]
    );
    assert_eq!(lich.vulnerabilities[0].types, [DamageType::Radiant]);
    assert!(lich.vulnerabilities[0].conditional);
    assert_eq!(lich.condition_immunities[0].conditions.len(), 5);

    // MOD and SAVE for every ability, as printed (CHA has no listed save: +3 = modifier).
    let printed = [
        (Ability::Str, 0, 0),
        (Ability::Dex, 3, 10),
        (Ability::Con, 3, 10),
        (Ability::Int, 5, 12),
        (Ability::Wis, 2, 9),
        (Ability::Cha, 3, 3),
    ];
    for (ability, modifier, save) in printed {
        assert_eq!(d.abilities[&ability].modifier, modifier, "{ability:?} mod");
        assert_eq!(d.saves[&ability].bonus.value, save, "{ability:?} save");
    }
    assert_eq!(
        d.saves[&Ability::Int].proficiency,
        Some(Proficiency::Proficient)
    );
    assert_eq!(d.skills[&Skill::Arcana].bonus.value, 19);
    assert_eq!(
        d.skills[&Skill::Arcana].proficiency,
        Some(Proficiency::Expertise)
    );
    assert_eq!(d.skills[&Skill::Stealth].bonus.value, 3); // not listed: DEX modifier

    // Spellcasting: declared DC 20, which also matches 8 + PB 7 + INT 5.
    assert_eq!(d.spellcasting[0].save_dc, Some(20));
    assert_eq!(d.spellcasting[0].attack_bonus, Some(12));
    let spells = &lich.spellcasting[0];
    assert_eq!(spells.section, Section::Action);
    assert_eq!(spells.groups[0].frequency, SpellFrequency::AtWill);
    assert_eq!(
        spells.groups[0].spells[1].note.as_deref(),
        Some("(level 5 version)")
    );
    assert_eq!(
        spells.groups[1].frequency,
        SpellFrequency::Daily {
            times: 2,
            each: true
        }
    );

    // Features, uses and roll buttons.
    let feature = |name: &str| {
        lich.features
            .iter()
            .find(|f| f.name.starts_with(name))
            .unwrap()
    };
    assert_eq!(
        feature("Legendary Resistance").uses,
        Some(Uses::Daily {
            max: 4,
            max_lair: Some(5),
            each: false
        })
    );
    assert_eq!(
        feature("Phylactery").rollables,
        [Rollable::Dice {
            formula: "1d10".into()
        }]
    );
    assert_eq!(
        feature("Grave Bolt").rollables,
        [
            Rollable::Attack {
                bonus: 12,
                kinds: vec![AttackKind::Melee, AttackKind::Ranged]
            },
            Rollable::Damage {
                formula: "4d12 + 5".into(),
                average: Some(31),
                damage_type: Some(DamageType::Force)
            },
        ]
    );
    assert_eq!(feature("Drain").section, Section::Legendary);
    assert_eq!(
        feature("Drain").rollables[0],
        Rollable::Save {
            ability: Some(Ability::Con),
            dc: 20
        }
    );
    let legendary = lich.legendary.as_ref().unwrap();
    assert_eq!((legendary.uses, legendary.uses_lair), (3, Some(4)));

    // Every printed damage average matches the dice average, rounded down.
    for rollable in lich.features.iter().flat_map(|f| &f.rollables) {
        if let Rollable::Damage {
            formula,
            average: Some(average),
            ..
        } = rollable
        {
            let expr = leiqvtt_model::dice::parse(formula).unwrap();
            assert_eq!(expr.average_floor(), Some(i64::from(*average)), "{formula}");
        }
    }
}

#[test]
fn overrides_win_and_are_reported() {
    let lich = fivetools::monster(&lich_like()).unwrap().creature;
    let mut overrides = Overrides {
        armor_class: Some(22),
        ..Overrides::default()
    };
    overrides.saves.insert(Ability::Cha, 5);
    let d = derive(&lich, &overrides);
    assert_eq!(
        (
            d.armor_class.unwrap().value,
            d.armor_class.unwrap().overridden
        ),
        (22, true)
    );
    assert!(d.saves[&Ability::Cha].bonus.overridden);
    assert!(!d.saves[&Ability::Dex].bonus.overridden);
}

#[test]
fn sheet_round_trips_as_json() {
    let lich = fivetools::monster(&lich_like()).unwrap().creature;
    let json = serde_json::to_value(&lich).unwrap();
    assert_eq!(json["saves"]["dex"]["bonus"], 10);
    assert_eq!(json["features"][3]["rollables"][0]["type"], "attack");
    let back: leiqvtt_dnd5e::Creature = serde_json::from_value(json).unwrap();
    assert_eq!(back, lich);
    let derived = serde_json::to_value(derive(&lich, &Overrides::default())).unwrap();
    assert_eq!(
        derived["initiative"],
        json!({"bonus": {"value": 17}, "score": 27, "advantage": false})
    );
}

struct Dir(PathBuf);

impl DataFiles for Dir {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        match std::fs::read(self.0.join(path)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(FilesError(e.to_string())),
        }
    }

    /// Only monsters matter here, so no skipped-files report.
    fn list(&self) -> Result<Vec<String>, FilesError> {
        Ok(Vec::new())
    }
}

/// `LEIQVTT_5ETOOLS_DATA=/path/to/5etools/data cargo test -p leiqvtt-dnd5e -- --nocapture`
#[test]
fn real_bestiary() {
    let Some(dir) = std::env::var_os("LEIQVTT_5ETOOLS_DATA") else {
        eprintln!("skipped: set LEIQVTT_5ETOOLS_DATA to a 5etools data/ folder");
        return;
    };
    let catalog = leiqvtt_compendium::fivetools::load(&Dir(PathBuf::from(dir))).unwrap();
    let monsters: Vec<_> = catalog
        .entries
        .iter()
        .filter(|e| e.kind == EntryKind::Monster)
        .collect();
    let (mut warned, mut warnings, mut actions, mut actions_with_rolls) = (0, Vec::new(), 0, 0);
    for entry in &monsters {
        let conversion = fivetools::monster(&entry.data).unwrap();
        if !conversion.warnings.is_empty() {
            warned += 1;
            warnings.extend(
                conversion
                    .warnings
                    .iter()
                    .map(|w| format!("{}: {w}", entry.key)),
            );
        }
        derive(&conversion.creature, &Overrides::default());
        for f in conversion
            .creature
            .features
            .iter()
            .filter(|f| f.section == Section::Action)
        {
            actions += 1;
            actions_with_rolls += usize::from(!f.rollables.is_empty());
        }
    }
    eprintln!(
        "{} monsters, {warned} with warnings; {actions_with_rolls}/{actions} actions have roll buttons",
        monsters.len()
    );
    for w in warnings.iter().take(15) {
        eprintln!("  {w}");
    }

    // The reference NPC sheet: the 2024 Lich.
    let entry = monsters.iter().find(|e| e.key == "lich|xmm").unwrap();
    let lich = fivetools::monster(&entry.data).unwrap().creature;
    let d = derive(&lich, &Overrides::default());
    assert_eq!(d.armor_class.unwrap().value, 20);
    assert_eq!(d.hit_points_max.unwrap().value, 315);
    assert_eq!((d.initiative.bonus.value, d.initiative.score), (17, 27));
    assert_eq!(
        (d.passive_perception.value, d.proficiency_bonus.value),
        (19, 7)
    );
    assert_eq!((d.xp, d.xp_lair), (Some(33_000), Some(41_000)));
    let saves: Vec<i32> = Ability::ALL
        .iter()
        .map(|a| d.saves[a].bonus.value)
        .collect();
    assert_eq!(saves, [0, 10, 10, 12, 9, 3]);
    assert_eq!(d.skills[&Skill::Arcana].bonus.value, 19);
    assert_eq!(d.spellcasting[0].save_dc, Some(20));
    let burst = lich
        .features
        .iter()
        .find(|f| f.name == "Eldritch Burst")
        .unwrap();
    assert_eq!(
        burst.rollables[0],
        Rollable::Attack {
            bonus: 12,
            kinds: vec![AttackKind::Melee, AttackKind::Ranged]
        }
    );
}
