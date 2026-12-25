//! Browsing the compendium inside a game, with its visibility rules (docs/TODO.md §1,
//! "Compendium visibility"): the game's edition, the GM's switches, monsters for players.

mod common;

use std::collections::HashMap;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use leiqvtt_compendium::{DataFiles, FilesError, fivetools};
use leiqvtt_server::compendium::store;
use serde_json::{Value, json};
use tower::ServiceExt;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

struct Files(HashMap<&'static str, &'static str>);

impl DataFiles for Files {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, FilesError> {
        Ok(self.0.get(path).map(|text| text.as_bytes().to_vec()))
    }

    fn list(&self) -> Result<Vec<String>, FilesError> {
        Ok(self.0.keys().map(|k| k.to_string()).collect())
    }
}

/// 2014 and 2024 core books, an edition-neutral supplement, playtest and another
/// franchise's content, and a monster.
fn data() -> Files {
    Files(HashMap::from([
        (
            "books.json",
            r#"{"book": [
                {"id": "PHB", "source": "PHB", "name": "Player's Handbook (2014)", "group": "core", "published": "2014-08-19"},
                {"id": "MM", "source": "MM", "name": "Monster Manual (2014)", "group": "core", "published": "2014-09-30"},
                {"id": "XPHB", "source": "XPHB", "name": "Player's Handbook (2024)", "group": "core", "published": "2024-09-17"},
                {"id": "XGE", "source": "XGE", "name": "Xanathar's Guide", "group": "supplement", "published": "2017-11-21"},
                {"id": "WoW", "source": "WoW", "name": "World of Warcraft", "group": "setting", "published": "2026-01-01"},
                {"id": "UATest", "source": "UATest", "name": "Unearthed Arcana: Test", "group": "other"}
            ]}"#,
        ),
        (
            "spells/index.json",
            r#"{"PHB": "spells-phb.json", "XPHB": "spells-xphb.json", "XGE": "spells-xge.json",
                "WoW": "spells-wow.json", "UATest": "spells-ua.json"}"#,
        ),
        (
            "spells/spells-phb.json",
            r#"{"spell": [{"name": "Bolt", "source": "PHB", "level": 1, "school": "V", "entries": ["Old bolt."]}]}"#,
        ),
        (
            "spells/spells-xphb.json",
            r#"{"spell": [{"name": "Bolt", "source": "XPHB", "level": 1, "school": "V", "entries": ["New bolt."]}]}"#,
        ),
        (
            "spells/spells-xge.json",
            r#"{"spell": [
                {"name": "Spark", "source": "XGE", "level": 0, "school": "V", "entries": ["Any edition."]},
                {"name": "Spark Reworked", "source": "XGE", "edition": "one", "level": 0, "school": "V", "entries": ["Marked 2024."]}
            ]}"#,
        ),
        (
            "spells/spells-wow.json",
            r#"{"spell": [{"name": "Frost Nova", "source": "WoW", "edition": "one", "level": 2, "school": "V", "entries": ["Cold."]}]}"#,
        ),
        (
            "spells/spells-ua.json",
            r#"{"spell": [{"name": "Mind Bolt", "source": "UATest", "level": 1, "school": "E", "entries": ["Psionic."]}]}"#,
        ),
        (
            "class/index.json",
            r#"{"fighter": "class-fighter.json", "tinker": "class-tinker.json"}"#,
        ),
        (
            "class/class-tinker.json",
            r#"{
                "class": [{"name": "Tinker", "source": "XGE", "hd": {"number": 1, "faces": 8},
                    "classFeatures": ["Ability Score Improvement|Tinker|XGE|4|XGE"]}],
                "classFeature": [
                    {"name": "Ability Score Improvement", "source": "XGE", "className": "Tinker", "classSource": "XGE", "level": 4,
                     "entries": ["{@i 4th-level tinker feature}", "When you reach 4th level, increase a score."]}
                ]
            }"#,
        ),
        (
            "class/class-fighter.json",
            r#"{
                "class": [{"name": "Fighter", "source": "PHB", "hd": {"number": 1, "faces": 10},
                    "classFeatures": ["Second Wind|Fighter||1",
                        {"classFeature": "Martial Archetype|Fighter||3", "gainSubclassFeature": true},
                        "Ability Score Improvement|Fighter||4", "Ability Score Improvement|Fighter||6"]}],
                "subclass": [
                    {"name": "Cavalier", "shortName": "Cavalier", "source": "XGE", "className": "Fighter", "classSource": "PHB",
                     "subclassFeatures": ["Cavalier|Fighter||Cavalier|XGE|3", "Hold the Line|Fighter||Cavalier|XGE|10"]},
                    {"name": "Psi Test", "shortName": "Psi", "source": "UATest", "className": "Fighter", "classSource": "PHB",
                     "subclassFeatures": []}
                ],
                "classFeature": [
                    {"name": "Second Wind", "source": "PHB", "className": "Fighter", "classSource": "PHB", "level": 1, "entries": ["Heal."]},
                    {"name": "Martial Archetype", "source": "PHB", "className": "Fighter", "classSource": "PHB", "level": 3, "entries": ["Pick one."]},
                    {"name": "Ability Score Improvement", "source": "PHB", "className": "Fighter", "classSource": "PHB", "level": 4,
                     "entries": ["When you reach 4th level, increase a score."]},
                    {"name": "Ability Score Improvement", "source": "PHB", "className": "Fighter", "classSource": "PHB", "level": 6,
                     "entries": ["When you reach 6th level, increase a score."]}
                ],
                "subclassFeature": [
                    {"name": "Cavalier", "source": "XGE", "className": "Fighter", "classSource": "PHB", "subclassShortName": "Cavalier",
                     "subclassSource": "XGE", "level": 3, "entries": ["Mounted.", {"type": "refSubclassFeature",
                     "subclassFeature": "Born to the Saddle|Fighter||Cavalier|XGE|3"}]},
                    {"name": "Born to the Saddle", "source": "XGE", "className": "Fighter", "classSource": "PHB", "subclassShortName": "Cavalier",
                     "subclassSource": "XGE", "level": 3, "entries": ["Ride."]},
                    {"name": "Hold the Line", "source": "XGE", "className": "Fighter", "classSource": "PHB", "subclassShortName": "Cavalier",
                     "subclassSource": "XGE", "level": 10, "entries": ["Stop."]}
                ]
            }"#,
        ),
        ("items-base.json", r#"{"baseitem": []}"#),
        (
            "items.json",
            r#"{"item": [{"name": "Amulet", "source": "PHB", "type": "SCF", "rarity": "none"}],
                "itemGroup": [
                    {"name": "Holy Symbol", "source": "PHB", "type": "SCF", "rarity": "none", "items": ["Amulet|phb"]},
                    {"name": "Holy Symbol", "source": "XPHB", "type": "SCF", "rarity": "none", "items": ["Amulet|XPHB"]}
                ]}"#,
        ),
        (
            "magicvariants.json",
            r#"{"magicvariant": [{"name": "+1 Weapon", "type": "GV", "requires": [{"weapon": true}],
                "inherits": {"namePrefix": "+1 ", "source": "PHB", "rarity": "uncommon", "bonusWeapon": "+1", "entries": ["Better."]}}]}"#,
        ),
        ("bestiary/index.json", r#"{"MM": "bestiary-mm.json"}"#),
        (
            "bestiary/bestiary-mm.json",
            r#"{"monster": [{"name": "Goblin", "source": "MM", "size": ["S"], "cr": "1/4", "entries": []}]}"#,
        ),
    ]))
}

struct Table {
    app: Router,
    gm: String,
    player: String,
    game: String,
    _dir: tempfile::TempDir,
}

async fn send(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
    body: Option<Value>,
) -> Res<(StatusCode, Value)> {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    let request = match body {
        Some(body) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))?,
        None => request.body(Body::empty())?,
    };
    let response = app.clone().oneshot(request).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    let json = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok((status, json))
}

/// A 2014 game with the compendium above and one registered player.
async fn table() -> Res<Table> {
    table_with(&data()).await
}

async fn table_with(files: &Files) -> Res<Table> {
    let dir = tempfile::tempdir()?;
    let (app, db, gm) = common::app_with_admin(dir.path()).await?;
    let catalog = fivetools::load(files)?;
    store::store(&db, &catalog, &[], |_| {}).await?;
    let (_, game) = send(
        &app,
        Method::POST,
        "/api/v1/campaigns",
        &gm,
        Some(json!({"name": "Mesa"})),
    )
    .await?;
    let game = game["id"].as_str().ok_or("no game")?.to_owned();
    let (_, invite) = send(
        &app,
        Method::POST,
        &format!("/api/v1/campaigns/{game}/invites"),
        &gm,
        Some(json!({"uses": 1, "expires_in": "1h"})),
    )
    .await?;
    let token = invite["token"].as_str().ok_or("no invite")?;
    let (_, session) = send(
        &app,
        Method::POST,
        &format!("/api/v1/invites/{token}/register"),
        "",
        Some(json!({"username": "ana", "password": "password-1"})),
    )
    .await?;
    let player = session["token"].as_str().ok_or("no session")?.to_owned();
    Ok(Table {
        app,
        gm,
        player,
        game,
        _dir: dir,
    })
}

impl Table {
    /// Names and sources listed for `token`, `query` appended to the URL.
    async fn listed(&self, token: &str, query: &str) -> Res<Vec<String>> {
        let (status, json) = send(
            &self.app,
            Method::GET,
            &format!(
                "/api/v1/campaigns/{}/compendium?limit=100{query}",
                self.game
            ),
            token,
            None,
        )
        .await?;
        assert_eq!(status, StatusCode::OK, "{json}");
        Ok(json["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| {
                format!(
                    "{}|{}",
                    e["name"].as_str().unwrap_or(""),
                    e["source"].as_str().unwrap_or("")
                )
            })
            .collect())
    }

    async fn set(&self, settings: Value) -> Res<()> {
        let (status, json) = send(
            &self.app,
            Method::PATCH,
            &format!("/api/v1/campaigns/{}", self.game),
            &self.gm,
            Some(settings),
        )
        .await?;
        assert_eq!(status, StatusCode::OK, "{json}");
        Ok(())
    }

    async fn read(&self, token: &str, kind: &str, key: &str) -> Res<(StatusCode, Value)> {
        send(
            &self.app,
            Method::GET,
            &format!(
                "/api/v1/campaigns/{}/compendium/{kind}/{}",
                self.game,
                key.replace(' ', "%20").replace('|', "%7C")
            ),
            token,
            None,
        )
        .await
    }
}

#[tokio::test]
async fn a_2014_game_shows_2014_content_by_default() -> Res<()> {
    let t = table().await?;
    assert_eq!(
        t.listed(&t.player, "&kinds=spell").await?,
        ["Bolt|PHB", "Spark|XGE"],
        "no 2024 book, no entry marked 2024, no playtest, no other franchise"
    );
    let (status, json) = t.read(&t.player, "spell", "bolt|xphb").await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(json["error"]["code"], "compendium_entry_not_found");
    let (status, json) = t.read(&t.player, "spell", "bolt|phb").await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["source_name"], "Player's Handbook (2014)");
    assert_eq!(json["data"]["entries"][0], "Old bolt.");
    Ok(())
}

#[tokio::test]
async fn all_editions_is_each_persons_choice_unless_the_gm_turns_it_on() -> Res<()> {
    let t = table().await?;
    let all = ["Bolt|PHB", "Bolt|XPHB", "Spark|XGE", "Spark Reworked|XGE"];
    assert_eq!(
        t.listed(&t.player, "&kinds=spell&all_editions=true")
            .await?,
        all
    );
    assert_eq!(
        t.listed(&t.gm, "&kinds=spell").await?,
        ["Bolt|PHB", "Spark|XGE"],
        "the GM's own view too"
    );

    t.set(json!({"compendium_all_editions": true})).await?;
    assert_eq!(
        t.listed(&t.player, "&kinds=spell").await?,
        all,
        "the GM's switch wins"
    );
    Ok(())
}

#[tokio::test]
async fn playtest_and_other_franchises_follow_the_gm_switches() -> Res<()> {
    let t = table().await?;
    t.set(json!({"compendium_show_playtest": true})).await?;
    assert!(
        t.listed(&t.player, "&kinds=spell")
            .await?
            .contains(&"Mind Bolt|UATest".to_owned())
    );
    assert!(
        !t.listed(&t.player, "&kinds=spell")
            .await?
            .contains(&"Frost Nova|WoW".to_owned())
    );

    t.set(json!({"compendium_show_playtest": false, "compendium_show_universes_beyond": true}))
        .await?;
    let listed = t.listed(&t.player, "&kinds=spell").await?;
    assert!(listed.contains(&"Frost Nova|WoW".to_owned()), "{listed:?}");
    assert!(!listed.contains(&"Mind Bolt|UATest".to_owned()));
    Ok(())
}

#[tokio::test]
async fn monsters_are_for_the_gm_unless_players_may_see_them() -> Res<()> {
    let t = table().await?;
    assert_eq!(t.listed(&t.gm, "&kinds=monster").await?, ["Goblin|MM"]);
    assert!(t.listed(&t.player, "&kinds=monster").await?.is_empty());
    assert!(
        t.listed(&t.player, "&q=goblin").await?.is_empty(),
        "not found by search either"
    );
    assert_eq!(
        t.read(&t.player, "monster", "goblin|mm").await?.0,
        StatusCode::NOT_FOUND
    );

    t.set(json!({"players_can_see_monsters": true})).await?;
    assert_eq!(t.listed(&t.player, "&kinds=monster").await?, ["Goblin|MM"]);
    assert_eq!(
        t.read(&t.player, "monster", "goblin|mm").await?.0,
        StatusCode::OK
    );
    Ok(())
}

#[tokio::test]
async fn searches_text_and_pages() -> Res<()> {
    let t = table().await?;
    assert_eq!(t.listed(&t.player, "&q=old").await?, ["Bolt|PHB"]);
    t.set(json!({"compendium_all_editions": true})).await?;
    assert_eq!(
        t.listed(&t.player, "&q=spark").await?,
        ["Spark|XGE", "Spark Reworked|XGE"],
        "the exact name first"
    );
    assert_eq!(
        t.listed(&t.player, "&q=reworked").await?,
        ["Spark Reworked|XGE"]
    );
    let (_, first) = send(
        &t.app,
        Method::GET,
        &format!(
            "/api/v1/campaigns/{}/compendium?kinds=spell&limit=1",
            t.game
        ),
        &t.player,
        None,
    )
    .await?;
    assert_eq!(first["entries"].as_array().map(Vec::len), Some(1));
    assert_eq!(first["more"], true);
    Ok(())
}

#[tokio::test]
async fn only_the_games_members_browse_it() -> Res<()> {
    let t = table().await?;
    let (status, _) = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/compendium", t.game),
        "not-a-token",
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    Ok(())
}

#[tokio::test]
async fn classes_and_subclasses_come_with_their_features() -> Res<()> {
    let t = table().await?;
    let base = format!("/api/v1/campaigns/{}/compendium", t.game);

    let (status, class) = send(
        &t.app,
        Method::GET,
        &format!("{base}/class/fighter|phb"),
        &t.player,
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::OK);
    let names = |entry: &Value, field: &str| -> Vec<String> {
        entry[field]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["name"].as_str().map(str::to_owned))
            .collect()
    };
    // The shared ASI comes once per level the class lists, under that level's key.
    assert_eq!(
        names(&class, "included"),
        [
            "Second Wind",
            "Martial Archetype",
            "Ability Score Improvement",
            "Ability Score Improvement"
        ]
    );
    let included_keys: Vec<&str> = class["included"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["key"].as_str())
        .collect();
    assert!(included_keys.contains(&"ability score improvement|fighter|phb|6|phb"));
    // The playtest subclass is hidden: the GM hasn't switched Unearthed Arcana on.
    assert_eq!(names(&class, "subclasses"), ["Cavalier"]);

    // Every level, plus the feature the level 3 one points at.
    let (_, subclass) = send(
        &t.app,
        Method::GET,
        &format!("{base}/subclass/cavalier|fighter|phb|xge"),
        &t.player,
        None,
    )
    .await?;
    assert_eq!(
        names(&subclass, "included"),
        ["Cavalier", "Hold the Line", "Born to the Saddle"]
    );

    // Other entries carry neither field.
    let (_, spell) = send(
        &t.app,
        Method::GET,
        &format!("{base}/spell/bolt|phb"),
        &t.player,
        None,
    )
    .await?;
    assert!(spell.get("included").is_none() && spell.get("subclasses").is_none());
    Ok(())
}

#[tokio::test]
async fn repeated_features_are_one_shared_entry() -> Res<()> {
    let t = table().await?;
    let base = format!("/api/v1/campaigns/{}/compendium", t.game);

    let (_, found) = send(
        &t.app,
        Method::GET,
        &format!("{base}?kinds=class_feature&q=ability"),
        &t.player,
        None,
    )
    .await?;
    let keys: Vec<&str> = found["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["key"].as_str())
        .collect();
    // One per level: the level 4 one the Fighter and the Tinker share (from the book
    // most of its members are in), and the Fighter's own level 6 one.
    assert_eq!(
        keys,
        [
            "ability score improvement|4|phb",
            "ability score improvement|fighter|phb|6|phb"
        ]
    );
    // Lists say which level each one is.
    let levels: Vec<i64> = found["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["level"].as_i64())
        .collect();
    assert_eq!(levels, [4, 6]);

    // A per-level key still opens it, and it says who gains it when.
    let (status, asi) = send(
        &t.app,
        Method::GET,
        &format!("{base}/class_feature/ability%20score%20improvement|tinker|xge|4|xge"),
        &t.player,
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(asi["key"], "ability score improvement|tinker|xge|4|xge");
    assert_eq!(
        asi["data"]["entries"],
        json!(["When you reach 4th level, increase a score."])
    );
    assert_eq!(
        asi["class_levels"],
        json!([
            {"class_name": "Fighter", "class_source": "PHB", "level": 4},
            {"class_name": "Tinker", "class_source": "XGE", "level": 4}
        ])
    );

    // In a 2024 game the PHB is hidden, but the Tinker (Xanathar's fits both editions)
    // still comes with its shared ASI.
    let (status, _) = send(
        &t.app,
        Method::PATCH,
        &format!("/api/v1/campaigns/{}", t.game),
        &t.gm,
        Some(json!({"rules_edition": "2024"})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK);
    let (_, tinker) = send(
        &t.app,
        Method::GET,
        &format!("{base}/class/tinker|xge"),
        &t.player,
        None,
    )
    .await?;
    assert_eq!(tinker["included"][0]["name"], "Ability Score Improvement");
    Ok(())
}

#[tokio::test]
async fn item_links_reach_groups_and_generic_items() -> Res<()> {
    let table = table().await?;
    // `{@item holy symbol|phb}` and `{@item +1 weapon|phb}` both ask for an `item`.
    for (key, kind) in [
        ("amulet|phb", "item"),
        ("holy symbol|phb", "item_group"),
        ("+1 weapon|phb", "magic_variant"),
    ] {
        let (status, entry) = table.read(&table.player, "item", key).await?;
        assert_eq!(status, StatusCode::OK, "{key}: {entry}");
        assert_eq!(entry["kind"], kind, "{key}");
    }
    // Hidden groups stay hidden, and other kinds don't fall back.
    let (status, _) = table
        .read(&table.player, "item", "holy symbol|xphb")
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = table
        .read(&table.player, "spell", "holy symbol|phb")
        .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn classes_and_subclasses_are_listed_book_by_book() -> Res<()> {
    let class =
        |name: &str, source: &str| json!({"name": name, "source": source, "classFeatures": []});
    let subclass = |name: &str, source: &str| {
        json!({"name": name, "shortName": name, "source": source, "className": "Fighter",
               "classSource": "PHB", "subclassFeatures": []})
    };
    let fighter = json!({
        "class": [class("Fighter", "PHB"), class("Bard", "WoW"), class("Alchemist", "XGE"),
                  class("Fighter", "XPHB"), class("Barbarian", "PHB")],
        "subclass": [subclass("Arcane Archer", "XGE"), subclass("Champion", "PHB"),
                     subclass("Azeroth Guard", "WoW"), subclass("Samurai", "XGE"),
                     subclass("Battle Master", "PHB"), subclass("Banneret", "XPHB")],
    })
    .to_string();
    let mut files = data();
    files.0.insert("class/class-fighter.json", fighter.leak());
    files
        .0
        .insert("class/index.json", r#"{"fighter": "class-fighter.json"}"#);
    let t = table_with(&files).await?;
    t.set(json!({"compendium_show_universes_beyond": true}))
        .await?;
    let subclasses = async || -> Res<Vec<String>> {
        let (status, entry) = t.read(&t.player, "class", "fighter|phb").await?;
        assert_eq!(status, StatusCode::OK, "{entry}");
        Ok(entry["subclasses"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["name"].as_str().map(str::to_owned))
            .collect())
    };

    assert_eq!(
        t.listed(&t.player, "&kinds=class&by_book=true").await?,
        ["Barbarian|PHB", "Fighter|PHB", "Alchemist|XGE", "Bard|WoW"],
        "oldest book first"
    );
    assert_eq!(
        t.listed(&t.player, "&kinds=class").await?,
        ["Alchemist|XGE", "Barbarian|PHB", "Bard|WoW", "Fighter|PHB"],
        "by name unless asked"
    );
    assert_eq!(
        subclasses().await?,
        [
            "Battle Master",
            "Champion",
            "Arcane Archer",
            "Samurai",
            "Azeroth Guard"
        ]
    );

    t.set(json!({"compendium_all_editions": true})).await?;
    assert_eq!(
        t.listed(&t.player, "&kinds=class&by_book=true").await?,
        [
            "Fighter|XPHB",
            "Alchemist|XGE",
            "Barbarian|PHB",
            "Fighter|PHB",
            "Bard|WoW"
        ],
        "newest book first, the other franchise still last"
    );
    assert_eq!(
        subclasses().await?,
        [
            "Banneret",
            "Arcane Archer",
            "Samurai",
            "Battle Master",
            "Champion",
            "Azeroth Guard"
        ]
    );
    Ok(())
}
