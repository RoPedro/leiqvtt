//! Attacks and spells from the real compendium, when `LEIQVTT_5ETOOLS_DATA` points to a
//! 5etools `data/` folder (no 5etools content ships in the repo; the unit tests in
//! `src/drafts.rs` use made-up entries).
//!
//! `LEIQVTT_5ETOOLS_DATA=/path/to/5etools/data cargo test -p leiqvtt-dnd5e --test actions -- --nocapture`

use std::path::PathBuf;

use leiqvtt_compendium::{DataFiles, EntryKind, FilesError};
use leiqvtt_dnd5e::actions::{Cast, action_line, damage_formula, validate};
use leiqvtt_dnd5e::{Creature, drafts};

struct Dir(PathBuf);

impl DataFiles for Dir {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        match std::fs::read(self.0.join(path)) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(FilesError(e.to_string())),
        }
    }

    fn list(&self) -> Result<Vec<String>, FilesError> {
        Ok(Vec::new())
    }
}

#[test]
fn real_weapons_and_spells() {
    let Some(dir) = std::env::var_os("LEIQVTT_5ETOOLS_DATA") else {
        eprintln!("skipped: set LEIQVTT_5ETOOLS_DATA to a 5etools data/ folder");
        return;
    };
    let catalog = leiqvtt_compendium::fivetools::load(&Dir(PathBuf::from(dir))).unwrap();
    let mut character = Creature::character("Test");
    character.level = Some(20);
    let crit = Cast {
        slot_level: Some(9),
        critical: true,
    };

    let (mut weapons, mut with_damage) = (0, 0);
    for entry in catalog.entries.iter().filter(|e| e.kind == EntryKind::Item) {
        let Ok(action) = drafts::weapon(&entry.key, &entry.data) else {
            continue;
        };
        weapons += 1;
        with_damage += usize::from(!action.damage.is_empty());
        assert_eq!(validate(&action), Ok(()), "{}", entry.key);
        for part in &action.damage {
            damage_formula(&character, &action, part, crit)
                .unwrap_or_else(|e| panic!("{}: {e}", entry.key));
        }
    }

    let (mut spells, mut damaging, mut parts, mut scaled, mut upcast) = (0, 0, 0, 0, 0);
    let mut missing = Vec::new();
    for entry in catalog
        .entries
        .iter()
        .filter(|e| e.kind == EntryKind::Spell)
    {
        let action = drafts::spell(&entry.key, &entry.data);
        spells += 1;
        assert_eq!(validate(&action), Ok(()), "{}", entry.key);
        for part in &action.damage {
            damage_formula(&character, &action, part, crit)
                .unwrap_or_else(|e| panic!("{}: {e}", entry.key));
        }
        action_line(&character, &action);
        let inflicts = entry
            .data
            .get("damageInflict")
            .and_then(|d| d.as_array())
            .is_some_and(|d| !d.is_empty());
        if inflicts {
            damaging += 1;
            if action.damage.is_empty() {
                missing.push(entry.key.clone());
            }
        }
        parts += action.damage.len();
        scaled += usize::from(action.damage.iter().any(|p| !p.level_dice.is_empty()));
        upcast += usize::from(action.damage.iter().any(|p| !p.upcast_dice.is_empty()));
    }
    eprintln!("{weapons} weapons, {with_damage} with damage");
    eprintln!(
        "{spells} spells; {damaging} deal damage, {} of them got damage parts ({parts} parts); \
         {scaled} scale with level, {upcast} with slots",
        damaging - missing.len()
    );
    for key in missing.iter().take(20) {
        eprintln!("  no damage found: {key}");
    }
}
