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
    let dir = tempfile::tempdir()?;
    let (app, db, gm) = common::app_with_admin(dir.path()).await?;
    let catalog = fivetools::load(&data())?;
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
