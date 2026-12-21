//! Compendium storage against an in-memory database, with a tiny hand-written data folder.

use std::collections::HashMap;

use leiqvtt_compendium::{DataFiles, FilesError, fivetools};
use leiqvtt_server::compendium::store;
use leiqvtt_server::storage;
use sqlx::SqlitePool;

struct Files(HashMap<&'static str, &'static str>);

impl DataFiles for Files {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        Ok(self.0.get(path).map(|text| text.as_bytes().to_vec()))
    }

    fn list(&self) -> Result<Vec<String>, FilesError> {
        Ok(self.0.keys().map(|k| k.to_string()).collect())
    }
}

fn folder(spell_name: &'static str) -> Files {
    let spells = if spell_name == "Test Bolt" {
        r#"{"spell": [{"name": "Test Bolt", "source": "TST", "level": 1, "school": "V", "entries": ["A crackling {@damage 2d8} bolt."]}]}"#
    } else {
        r#"{"spell": [{"name": "Renamed Bolt", "source": "TST", "level": 1, "school": "V", "entries": ["Renamed."]}]}"#
    };
    Files(HashMap::from([
        (
            "books.json",
            r#"{"book": [{"id": "TST", "source": "TST", "name": "Test Book", "group": "core"}]}"#,
        ),
        (
            "bestiary/index.json",
            r#"{"TST": "bestiary-tst.json", "HB": "bestiary-hb.json"}"#,
        ),
        (
            "bestiary/bestiary-tst.json",
            r#"{"monster": [{"name": "Test Brute", "source": "TST", "size": ["L"], "cr": "1/2",
                "senses": ["darkvision 60 ft."], "trait": [{"name": "Thick Hide", "entries": ["Hard to hurt."]}]}]}"#,
        ),
        (
            "bestiary/bestiary-hb.json",
            r#"{"monster": [{"name": "Brute Boss", "source": "HB", "_copy": {"name": "Test Brute", "source": "TST"}}]}"#,
        ),
        ("spells/index.json", r#"{"TST": "spells-tst.json"}"#),
        ("spells/spells-tst.json", spells),
        (
            "generated/gendata-spell-source-lookup.json",
            r#"{"tst": {"test bolt": {"class": {"TST": {"Wizard": true}}}}}"#,
        ),
    ]))
}

#[allow(clippy::unwrap_used)] // test helper: a failed query should fail the test
async fn count(pool: &SqlitePool, sql: &'static str) -> i64 {
    sqlx::query_scalar(sql).fetch_one(pool).await.unwrap()
}

/// Items and class features land in their detail tables, queryable by the questions the
/// sheets need ("what does a level 2 bard get?", "how much does it cost?").
#[tokio::test]
async fn stores_item_and_class_details() {
    let pool = storage::open_in_memory().await.unwrap();
    let mut files = folder("Test Bolt");
    files
        .0
        .insert("class/index.json", r#"{"bard": "class-bard.json"}"#);
    files.0.insert(
        "class/class-bard.json",
        r#"{"class": [{"name": "Bard", "source": "TST"}],
            "classFeature": [{"name": "Jack of All Trades", "source": "TST", "className": "Bard",
                "classSource": "TST", "level": 2, "entries": ["Half proficiency."]}]}"#,
    );
    files.0.insert(
        "items-base.json",
        r#"{"baseitem": [{"name": "Test Sword", "source": "TST", "edition": "classic", "type": "M",
            "rarity": "none", "value": 1500, "dmg1": "1d8", "weapon": true}]}"#,
    );
    files.0.insert(
        "magicvariants.json",
        r#"{"magicvariant": [{"name": "+1 Weapon", "edition": "classic", "requires": [{"weapon": true}],
            "inherits": {"namePrefix": "+1 ", "source": "TST", "rarity": "uncommon", "bonusWeapon": "+1"}}]}"#,
    );
    let catalog = fivetools::load(&files).unwrap();
    store::store(&pool, &catalog, &[], |_| {}).await.unwrap();

    let level_two: String = sqlx::query_scalar(
        "SELECT e.name FROM compendium_class_ref r JOIN compendium_entry e ON e.id = r.entry_id
         WHERE r.class_name = 'Bard' AND r.level = 2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(level_two, "Jack of All Trades");

    let price: i64 = sqlx::query_scalar(
        "SELECT i.value_cp FROM compendium_item i JOIN compendium_entry e ON e.id = i.entry_id
         WHERE e.name = 'Test Sword'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(price, 1500);

    let base: String = sqlx::query_scalar(
        "SELECT i.base_item FROM compendium_item i JOIN compendium_entry e ON e.id = i.entry_id
         WHERE e.name = '+1 Test Sword'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(base, "test sword|tst");
}

/// Re-importing the same data writes nothing; a changed source is stored again.
#[tokio::test]
async fn reimport_skips_unchanged_sources() {
    let pool = storage::open_in_memory().await.unwrap();
    let first = fivetools::load(&folder("Test Bolt")).unwrap();
    let summary = store::store(&pool, &first, &[], |_| {}).await.unwrap();
    assert!(summary.unchanged.is_empty());

    let again = store::store(&pool, &first, &[], |_| {}).await.unwrap();
    assert_eq!(again.entries(), 0, "nothing written");
    let mut unchanged = again.unchanged.clone();
    unchanged.sort();
    assert_eq!(unchanged, ["HB", "TST"]);

    // The spell in TST changed: TST is stored again, HB is still unchanged.
    let changed = fivetools::load(&folder("Renamed Bolt")).unwrap();
    let third = store::store(&pool, &changed, &[], |_| {}).await.unwrap();
    assert_eq!(third.unchanged, ["HB"]);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM compendium_entry WHERE name = 'Renamed Bolt'"
        )
        .await,
        1
    );
}

#[tokio::test]
async fn stores_searches_reimports_and_removes() {
    let pool = storage::open_in_memory().await.unwrap();
    let catalog = fivetools::load(&folder("Test Bolt")).unwrap();

    let summary = store::store(&pool, &catalog, &[], |_| {}).await.unwrap();
    assert_eq!(summary.entries(), 3);
    assert_eq!(count(&pool, "SELECT count(*) FROM compendium_monster WHERE size = 'L' AND cr = 0.5 AND darkvision = 60").await, 2);
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM compendium_spell_class WHERE class_name = 'Wizard'"
        )
        .await,
        1
    );
    // Copies keep their original JSON; plain entries don't need to.
    assert_eq!(
        count(
            &pool,
            "SELECT count(*) FROM compendium_entry WHERE original IS NOT NULL"
        )
        .await,
        1
    );
    let data: String = sqlx::query_scalar(
        "SELECT json(data) ->> '$.trait[0].name' FROM compendium_entry WHERE key = 'brute boss|hb'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(data, "Thick Hide");

    // Search: by name prefix and by text, with tags stripped.
    let hits = store::search(&pool, "brut", 10).await.unwrap();
    assert_eq!(hits.len(), 2);
    let hits = store::search(&pool, "crackling", 10).await.unwrap();
    assert_eq!(
        (hits[0].kind.as_str(), hits[0].name.as_str()),
        ("spell", "Test Bolt")
    );

    // Re-importing a source replaces its entries (and their search rows).
    let renamed = fivetools::load(&folder("Renamed Bolt")).unwrap();
    store::store(&pool, &renamed, &["tst".to_owned()], |_| {})
        .await
        .unwrap();
    assert!(
        store::search(&pool, "crackling", 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(store::search(&pool, "renamed", 10).await.unwrap().len(), 1);
    assert_eq!(
        count(&pool, "SELECT count(*) FROM compendium_entry").await,
        3
    );

    // Removing a source removes everything that belongs to it.
    let sources = store::list_sources(&pool).await.unwrap();
    assert_eq!(
        sources
            .iter()
            .map(|s| (s.id.as_str(), s.entries))
            .collect::<Vec<_>>(),
        [("HB", 1), ("TST", 2)]
    );
    assert!(store::remove_source(&pool, "tst").await.unwrap());
    assert_eq!(
        count(&pool, "SELECT count(*) FROM compendium_entry").await,
        1
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM compendium_monster").await,
        1
    );
    assert_eq!(
        count(&pool, "SELECT count(*) FROM compendium_spell").await,
        0
    );
    assert!(
        store::search(&pool, "renamed", 10)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(!store::remove_source(&pool, "tst").await.unwrap());
}

/// A shared feature whose members' book changes between imports keeps answering to every
/// member's old key. The new owner's book can be written before the old one is cleared.
#[tokio::test]
async fn reimport_moves_shared_feature_aliases() {
    let feature = |class: &str, book: &str| {
        format!(
            r#"{{"name": "Boost", "source": "{book}", "className": "{class}", "classSource": "{book}",
                "level": 4, "entries": ["Gain a boost."]}}"#
        )
    };
    let folder = |with_core: bool| {
        let mut features = vec![feature("Xan", "ZZZ"), feature("Yor", "ZZZ")];
        let mut books =
            vec![r#"{"id": "ZZZ", "source": "ZZZ", "name": "Later Book", "group": "supplement"}"#];
        if with_core {
            features.extend([
                feature("Abe", "AAA"),
                feature("Bea", "AAA"),
                feature("Cid", "AAA"),
            ]);
            books.push(r#"{"id": "AAA", "source": "AAA", "name": "Core Book", "group": "core"}"#);
        }
        let mut files = HashMap::new();
        files.insert(
            "books.json".to_owned(),
            format!(r#"{{"book": [{}]}}"#, books.join(",")),
        );
        files.insert(
            "class/index.json".to_owned(),
            r#"{"all": "class-all.json"}"#.to_owned(),
        );
        files.insert(
            "class/class-all.json".to_owned(),
            format!(r#"{{"classFeature": [{}]}}"#, features.join(",")),
        );
        OwnedFiles(files)
    };
    let pool = storage::open_in_memory().await.unwrap();
    // First: the two ZZZ classes share "Boost", stored in ZZZ.
    let first = fivetools::load(&folder(false)).unwrap();
    store::store(&pool, &first, &[], |_| {}).await.unwrap();
    // Then the core book's classes join: the shared entry moves to AAA (most members),
    // which is written first, while ZZZ's old entry still holds the aliases.
    let second = fivetools::load(&folder(true)).unwrap();
    store::store(&pool, &second, &[], |_| {}).await.unwrap();

    for key in [
        "boost|xan|zzz|4|zzz",
        "boost|yor|zzz|4|zzz",
        "boost|bea|aaa|4|aaa",
    ] {
        let owner: Option<String> = sqlx::query_scalar(
            "SELECT e.key FROM compendium_entry_alias a JOIN compendium_entry e ON e.id = a.entry_id
             WHERE a.kind = 'class_feature' AND a.key = ?",
        )
        .bind(key)
        .fetch_optional(&pool)
        .await
        .unwrap();
        assert_eq!(owner.as_deref(), Some("boost|4|aaa"), "{key}");
    }
}

struct OwnedFiles(HashMap<String, String>);

impl DataFiles for OwnedFiles {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        Ok(self.0.get(path).map(|text| text.as_bytes().to_vec()))
    }

    fn list(&self) -> Result<Vec<String>, FilesError> {
        Ok(self.0.keys().cloned().collect())
    }
}
