//! NPC sheets from monster entries.
//!
//! `lich_like` is a made-up stat block with the same structure and numbers as the 2024
//! Lich (the reference NPC sheet), written for this test: no 5etools content ships in the
//! repo. `classic_lich_like` does the same for the 2014 Lich (MM p.202): 2014 tags
//! (`{@atk ms}`, "{@dc 18} Constitution saving throw"), spell slots by level, legendary
//! actions with costs, and immunities that only apply to nonmagical attacks. `real_bestiary` checks the real data when `LEIQVTT_5ETOOLS_DATA` points to a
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

/// The 2014 Lich's structure and numbers, with made-up names and text.
fn classic_lich_like() -> Value {
    json!({
        "name": "Grave Scholar", "source": "TEST14", "page": 3,
        "size": ["M"], "type": "undead", "alignment": ["L", "NX", "C", "E"],
        "ac": [{"ac": 17, "from": ["natural armor"]}],
        "hp": {"average": 135, "formula": "18d8 + 54"}, "speed": {"walk": 30},
        "str": 11, "dex": 16, "con": 16, "int": 20, "wis": 14, "cha": 16,
        "save": {"con": "+10", "int": "+12", "wis": "+9"},
        "skill": {"arcana": "+19", "history": "+12", "insight": "+9", "perception": "+9"},
        "senses": ["truesight 120 ft."], "passive": 19,
        "resist": ["cold", "lightning", "necrotic"],
        "immune": ["poison", {"immune": ["bludgeoning", "piercing", "slashing"],
                              "note": "from nonmagical attacks", "cond": true}],
        "conditionImmune": ["charmed", "exhaustion", "frightened", "paralyzed", "poisoned"],
        "languages": ["Common and five others"],
        "cr": {"cr": "21", "lair": "22"},
        "spellcasting": [{
            "name": "Spellcasting", "type": "spellcasting",
            "headerEntries": ["It casts with Intelligence (spell save {@dc 20}, {@hit 12} to hit with spell attacks):"],
            "spells": {
                "0": {"spells": ["{@spell mage hand}", "{@spell ray of frost}"]},
                "1": {"slots": 4, "spells": ["{@spell magic missile}", "{@spell shield}"]},
                "3": {"slots": 3, "spells": ["{@spell counterspell}"]},
                "9": {"slots": 1, "spells": ["{@spell power word kill}"]}
            }
        }],
        "trait": [
            {"name": "Legendary Resistance (3/Day)", "entries": ["It can turn a failed save into a success."]},
            {"name": "Rejuvenation", "entries": ["It returns in {@dice 1d10} days."]}
        ],
        "action": [
            {"name": "Paralyzing Touch", "entries": ["{@atk ms} {@hit 12} to hit, reach 5 ft., one creature. {@h}10 ({@damage 3d6}) cold damage. The target makes a {@dc 18} Constitution saving throw or is paralyzed."]}
        ],
        "legendary": [
            {"name": "Cantrip", "entries": ["It casts a cantrip."]},
            {"name": "Paralyzing Touch (Costs 2 Actions)", "entries": ["It uses Paralyzing Touch."]},
            {"name": "Disrupt Life (Costs 3 Actions)", "entries": ["Each living creature nearby makes a {@dc 18} Constitution saving throw, taking 21 ({@damage 6d6}) necrotic damage on a failure, or half on a success."]}
        ]
    })
}

#[test]
fn classic_npc_sheet_matches_the_printed_stat_block() {
    let conversion = fivetools::monster(&classic_lich_like()).unwrap();
    assert!(conversion.warnings.is_empty(), "{:?}", conversion.warnings);
    let lich = conversion.creature;
    let d = derive(&lich, &Overrides::default());

    assert_eq!(d.armor_class.map(|s| s.value), Some(17));
    assert_eq!(lich.armor_class[0].from, ["natural armor"]);
    assert_eq!(d.hit_points_max.map(|s| s.value), Some(135));
    // 2014 has no initiative line: the Dexterity modifier.
    assert_eq!(d.initiative.bonus.value, 3);
    assert_eq!(d.proficiency_bonus.value, 7);
    assert_eq!((d.xp, d.xp_lair), (Some(33_000), Some(41_000)));
    assert_eq!(d.passive_perception.value, 19);
    assert_eq!(lich.resistances[0].types.len(), 3);
    let nonmagical = &lich.immunities[1];
    assert_eq!(
        nonmagical.types,
        [
            DamageType::Bludgeoning,
            DamageType::Piercing,
            DamageType::Slashing
        ]
    );
    assert!(nonmagical.conditional);
    assert_eq!(nonmagical.note.as_deref(), Some("from nonmagical attacks"));
    assert!(lich.vulnerabilities.is_empty());

    let printed = [
        (Ability::Str, 0, 0),
        (Ability::Dex, 3, 3),
        (Ability::Con, 3, 10),
        (Ability::Int, 5, 12),
        (Ability::Wis, 2, 9),
        (Ability::Cha, 3, 3),
    ];
    for (ability, modifier, save) in printed {
        assert_eq!(d.abilities[&ability].modifier, modifier, "{ability:?} mod");
        assert_eq!(d.saves[&ability].bonus.value, save, "{ability:?} save");
    }
    assert_eq!(d.skills[&Skill::Arcana].bonus.value, 19);
    assert_eq!(
        d.skills[&Skill::Arcana].proficiency,
        Some(Proficiency::Expertise)
    );
    assert_eq!(
        d.skills[&Skill::History].proficiency,
        Some(Proficiency::Proficient)
    );

    // Spell slots by level, cantrips without slots.
    assert_eq!(d.spellcasting[0].save_dc, Some(20));
    assert_eq!(d.spellcasting[0].attack_bonus, Some(12));
    let spells = &lich.spellcasting[0];
    let frequencies: Vec<_> = spells.groups.iter().map(|g| g.frequency.clone()).collect();
    assert_eq!(
        frequencies,
        [
            SpellFrequency::Level {
                level: 0,
                slots: None
            },
            SpellFrequency::Level {
                level: 1,
                slots: Some(4)
            },
            SpellFrequency::Level {
                level: 3,
                slots: Some(3)
            },
            SpellFrequency::Level {
                level: 9,
                slots: Some(1)
            },
        ]
    );
    assert_eq!(spells.groups[1].spells[0].name, "magic missile");

    let feature = |name: &str| {
        lich.features
            .iter()
            .find(|f| f.name.starts_with(name))
            .unwrap()
    };
    assert_eq!(
        feature("Legendary Resistance").uses,
        Some(Uses::Daily {
            max: 3,
            max_lair: None,
            each: false
        })
    );
    // 2014 attack line: {@atk ms}, then the save written out after {@dc}.
    assert_eq!(
        feature("Paralyzing Touch").rollables,
        [
            Rollable::Attack {
                bonus: 12,
                kinds: vec![AttackKind::MeleeSpell]
            },
            Rollable::Damage {
                formula: "3d6".into(),
                average: Some(10),
                damage_type: Some(DamageType::Cold)
            },
            Rollable::Save {
                ability: Some(Ability::Con),
                dc: 18
            },
        ]
    );

    // Legendary actions: three a round, costs from the names.
    let legendary = lich.legendary.as_ref().unwrap();
    assert_eq!((legendary.uses, legendary.uses_lair), (3, None));
    let costs: Vec<_> = lich
        .features
        .iter()
        .filter(|f| f.section == Section::Legendary)
        .map(|f| f.cost)
        .collect();
    assert_eq!(costs, [None, Some(2), Some(3)]);
    assert_eq!(
        feature("Disrupt Life").rollables,
        [
            Rollable::Save {
                ability: Some(Ability::Con),
                dc: 18
            },
            Rollable::Damage {
                formula: "6d6".into(),
                average: Some(21),
                damage_type: Some(DamageType::Necrotic)
            },
        ]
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
