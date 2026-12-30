//! Character sheets end to end: values computed by the rules crate, partial edits,
//! permissions, rolls into the chat and live updates (docs/TODO.md §6).

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Res<T> = Result<T, Box<dyn std::error::Error>>;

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
        Some(value) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(value.to_string()))?,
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

fn code(json: &Value) -> &str {
    json["error"]["code"].as_str().unwrap_or("")
}

struct Table {
    app: Router,
    gm: String,
    game: String,
    ana: String,
    bia: String,
    /// Ana's sheet: `/api/v1/campaigns/{game}/documents/{ana's PC}/sheet`.
    ana_sheet: String,
    db: sqlx::SqlitePool,
    _dir: tempfile::TempDir,
}

/// A game with two players, Ana and Bia, each with the PC document registration made.
async fn table() -> Res<Table> {
    let dir = tempfile::tempdir()?;
    let (app, db, gm) = common::app_with_admin(dir.path()).await?;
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
        Some(json!({"uses": 2, "expires_in": "1h"})),
    )
    .await?;
    let token = invite["token"].as_str().ok_or("no invite")?.to_owned();
    let mut tokens = Vec::new();
    for name in ["ana", "bia"] {
        let request = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1/invites/{token}/register"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(
                json!({"username": name, "display_name": name, "password": "password-1"})
                    .to_string(),
            ))?;
        let response = app.clone().oneshot(request).await?;
        let session: Value =
            serde_json::from_slice(&response.into_body().collect().await?.to_bytes())?;
        tokens.push(session["token"].as_str().ok_or("no token")?.to_owned());
    }
    let docs = format!("/api/v1/campaigns/{game}/documents");
    let (_, list) = send(&app, Method::GET, &docs, &gm, None).await?;
    let ana_doc = list["documents"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["title"] == "ana")
        .and_then(|d| d["id"].as_str())
        .ok_or("no PC document for ana")?;
    let ana_sheet = format!("{docs}/{ana_doc}/sheet");
    let [ana, bia]: [String; 2] = tokens.try_into().map_err(|_| "two players")?;
    Ok(Table {
        app,
        gm,
        game,
        ana,
        bia,
        ana_sheet,
        db,
        _dir: dir,
    })
}

fn ability<'a>(sheet: &'a Value, code: &str) -> &'a Value {
    sheet["abilities"]
        .as_array()
        .and_then(|list| list.iter().find(|a| a["ability"] == code))
        .unwrap_or(&Value::Null)
}

fn skill<'a>(sheet: &'a Value, code: &str) -> &'a Value {
    sheet["skills"]
        .as_array()
        .and_then(|list| list.iter().find(|s| s["skill"] == code))
        .unwrap_or(&Value::Null)
}

#[tokio::test]
async fn sheet_values_edits_and_permissions() -> TestResult {
    let t = table().await?;

    // A new PC: level 1, every score 10, +2 proficiency, nothing proficient.
    let (status, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.bia, None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sheet["name"], "ana");
    assert_eq!(
        sheet["can_edit"], false,
        "Bia sees Ana's sheet but can't edit it"
    );
    assert_eq!(
        (sheet["level"].clone(), sheet["proficiency_bonus"].clone()),
        (json!(1), json!(2))
    );
    assert_eq!(sheet["abilities"].as_array().map(Vec::len), Some(6));
    assert_eq!(sheet["skills"].as_array().map(Vec::len), Some(18));
    assert_eq!(ability(&sheet, "str")["modifier"], 0);
    let (_, own) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(own["can_edit"], true);

    // Ana edits her sheet: every number follows.
    let (status, sheet) = send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({
            "level": 5,
            "abilities": [{"ability": "str", "score": 16}, {"ability": "dex", "score": 14}],
            "save_proficiencies": [{"ability": "str", "proficiency": "proficient"}],
            "skill_proficiencies": [
                {"skill": "athletics", "proficiency": "proficient"},
                {"skill": "stealth", "proficiency": "expertise"}
            ]
        })),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    assert!(sheet["version"].as_i64() > own["version"].as_i64());
    assert_eq!(sheet["proficiency_bonus"], 3);
    assert_eq!(ability(&sheet, "str")["save_bonus"], 6);
    assert_eq!(ability(&sheet, "str")["save_proficiency"], "proficient");
    assert_eq!(ability(&sheet, "dex")["save_bonus"], 2);
    assert_eq!(skill(&sheet, "athletics")["bonus"], 6);
    assert_eq!(skill(&sheet, "stealth")["bonus"], 8);
    assert_eq!(skill(&sheet, "stealth")["proficiency"], "expertise");
    assert_eq!(skill(&sheet, "stealth")["ability"], "dex");
    assert_eq!(sheet["initiative"], 2);

    // Bia may not edit it; the GM may, and only what the GM sent changes.
    let (status, refused) = send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.bia,
        Some(json!({"level": 2})),
    )
    .await?;
    assert_eq!(
        (status, code(&refused)),
        (StatusCode::FORBIDDEN, "forbidden")
    );
    let (_, sheet) = send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.gm,
        Some(json!({"abilities": [{"ability": "wis", "score": 8}]})),
    )
    .await?;
    assert_eq!(ability(&sheet, "str")["score"], 16, "Ana's change is kept");
    assert_eq!(skill(&sheet, "perception")["bonus"], -1);
    assert_eq!(sheet["passive_perception"], 9);

    // "none" removes a proficiency.
    let (_, sheet) = send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({"skill_proficiencies": [{"skill": "stealth", "proficiency": "none"}]})),
    )
    .await?;
    assert_eq!(skill(&sheet, "stealth")["bonus"], 2);
    assert_eq!(skill(&sheet, "stealth")["proficiency"], "none");

    // Out of range: scores 0–30, levels 1–100. Nothing changes.
    for body in [
        json!({"abilities": [{"ability": "str", "score": 31}]}),
        json!({"abilities": [{"ability": "str", "score": -1}]}),
        json!({"level": 0}),
        json!({"level": 101}),
    ] {
        let (status, error) = send(
            &t.app,
            Method::PATCH,
            &t.ana_sheet,
            &t.ana,
            Some(body.clone()),
        )
        .await?;
        assert_eq!(
            (status, code(&error)),
            (StatusCode::UNPROCESSABLE_ENTITY, "sheet_value_invalid"),
            "{body}"
        );
    }
    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(
        (
            ability(&sheet, "str")["score"].clone(),
            sheet["level"].clone()
        ),
        (json!(16), json!(5))
    );
    // Limits are accepted.
    let (status, sheet) = send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(
            json!({"abilities": [{"ability": "cha", "score": 30}, {"ability": "int", "score": 0}]}),
        ),
    )
    .await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(ability(&sheet, "cha")["modifier"], 10);
    assert_eq!(ability(&sheet, "int")["modifier"], -5);

    // A handout has no sheet.
    let (_, handout) = send(
        &t.app,
        Method::POST,
        &format!("/api/v1/campaigns/{}/documents", t.game),
        &t.gm,
        Some(json!({"title": "Mapa"})),
    )
    .await?;
    let path = format!(
        "/api/v1/campaigns/{}/documents/{}/sheet",
        t.game,
        handout["id"].as_str().ok_or("id")?
    );
    let (status, error) = send(&t.app, Method::GET, &path, &t.gm, None).await?;
    assert_eq!(
        (status, code(&error)),
        (StatusCode::NOT_FOUND, "sheet_not_found")
    );
    // …and players can't learn about hidden documents through it.
    let (status, error) = send(&t.app, Method::GET, &path, &t.ana, None).await?;
    assert_eq!(
        (status, code(&error)),
        (StatusCode::NOT_FOUND, "document_not_found")
    );
    Ok(())
}

#[tokio::test]
async fn sheet_rolls_use_the_sheet_and_reach_the_chat() -> TestResult {
    let t = table().await?;
    send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({
            "level": 5,
            "abilities": [{"ability": "str", "score": 16}, {"ability": "wis", "score": 8}],
            "save_proficiencies": [{"ability": "wis", "proficiency": "proficient"}],
            "skill_proficiencies": [{"skill": "athletics", "proficiency": "proficient"}]
        })),
    )
    .await?;
    let rolls = format!("{}/rolls", t.ana_sheet);
    let cases = [
        (json!({"type": "skill", "data": "athletics"}), 6),
        (json!({"type": "save", "data": "wis"}), 2),
        (json!({"type": "ability", "data": "str"}), 3),
        (json!({"type": "skill", "data": "perception"}), -1),
    ];
    for (check, modifier) in &cases {
        let (status, roll) = send(
            &t.app,
            Method::POST,
            &rolls,
            &t.ana,
            Some(json!({"check": check})),
        )
        .await?;
        assert_eq!(status, StatusCode::OK, "{roll}");
        assert_eq!(
            (roll["count"].clone(), roll["sides"].clone()),
            (json!(1), json!(20))
        );
        assert_eq!(roll["modifier"], *modifier, "{check}");
        let die = roll["dice"][0].as_i64().ok_or("die")?;
        assert_eq!(roll["total"], die + modifier);
        assert_eq!(roll["label"]["sheet_name"], "ana");
        assert_eq!(roll["label"]["check"], *check);
    }

    // The rolls are in the chat with their labels, in order.
    let (_, chat) = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/chat", t.game),
        &t.bia,
        None,
    )
    .await?;
    let labels: Vec<Value> = chat["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["body"]["type"] == "roll")
        .map(|e| e["body"]["data"]["roll"]["label"]["check"].clone())
        .collect();
    let expected: Vec<Value> = cases.iter().map(|(check, _)| check.clone()).collect();
    assert_eq!(labels, expected);

    // Only the owner and the GM roll from a sheet; a GM-only roll stays GM-only.
    let check = json!({"check": {"type": "skill", "data": "stealth"}});
    let (status, error) = send(&t.app, Method::POST, &rolls, &t.bia, Some(check.clone())).await?;
    assert_eq!((status, code(&error)), (StatusCode::FORBIDDEN, "forbidden"));
    let (status, roll) = send(
        &t.app,
        Method::POST,
        &rolls,
        &t.gm,
        Some(json!({"check": {"type": "skill", "data": "stealth"}, "visibility": "gm"})),
    )
    .await?;
    assert_eq!(
        (status, roll["visibility"].clone()),
        (StatusCode::OK, json!("gm"))
    );
    let (_, chat) = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/chat", t.game),
        &t.bia,
        None,
    )
    .await?;
    assert_eq!(chat["entries"].as_array().map(Vec::len), Some(cases.len()));
    Ok(())
}

#[tokio::test]
async fn sheet_changes_reach_other_viewers() -> TestResult {
    let t = table().await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server = t.app.clone();
    tokio::spawn(async move { axum::serve(listener, server).await });

    let (mut bia, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/v1/ws")).await?;
    let hello = json!({"type": "hello", "data": {"token": t.bia, "campaign_id": t.game}});
    bia.send(Message::text(hello.to_string())).await?;
    let welcome = next_frame(&mut bia).await?;
    assert_eq!(welcome["type"], "welcome");

    send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({"level": 3})),
    )
    .await?;
    let changed = next_frame(&mut bia).await?;
    assert_eq!(changed["type"], "sheet_changed");
    let document_id = t
        .ana_sheet
        .rsplit('/')
        .nth(1)
        .ok_or("document id")?
        .to_owned();
    assert_eq!(changed["data"]["document_id"], json!(document_id));
    Ok(())
}

/// The next text frame as JSON, waiting at most 5 seconds.
async fn next_frame<S>(socket: &mut S) -> Res<Value>
where
    S: futures_util::Stream<Item = Result<Message, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    match tokio::time::timeout(std::time::Duration::from_secs(5), socket.next()).await {
        Ok(Some(Ok(Message::Text(text)))) => Ok(serde_json::from_str(&text)?),
        other => Err(format!("no frame: {other:?}").into()),
    }
}

// ── Attacks and spells (protocol `sheet_action`) ──

fn longsword() -> Value {
    json!({
        "kind": "attack", "name": "Longsword",
        "attack": {"ability": "str", "proficient": true, "bonus": 1, "crit_threshold": 20},
        "damage": [{"dice": "1d8", "ability": "str", "bonus": 1, "damage_type": "slashing",
                    "crit_dice": "", "level_dice": [], "upcast_dice": ""}],
        "range": "", "description": ""
    })
}

fn fireball() -> Value {
    json!({
        "kind": "spell", "name": "Fireball", "spell_level": 3,
        "damage": [{"dice": "8d6", "ability": "none", "bonus": 0, "damage_type": "fire",
                    "upcast_dice": "1d6"}],
        "save": {"ability": "dex", "dc": {"type": "spellcasting"}, "half_on_success": true},
        "range": "150 ft.", "description": ""
    })
}

/// Ana at level 5 (proficiency +3) with Str 16 and Int 14, casting with Int.
async fn fighter_mage(t: &Table) -> Res<()> {
    let (status, sheet) = send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({
            "level": 5,
            "abilities": [{"ability": "str", "score": 16}, {"ability": "int", "score": 14}],
            "spellcasting_ability": "int"
        })),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    assert_eq!(
        (
            sheet["spell_save_dc"].clone(),
            sheet["spell_attack_bonus"].clone()
        ),
        (json!(13), json!(5))
    );
    Ok(())
}

#[tokio::test]
async fn sheet_actions_are_created_edited_and_deleted() -> TestResult {
    let t = table().await?;
    fighter_mage(&t).await?;
    let actions = format!("{}/actions", t.ana_sheet);

    let (status, sheet) = send(&t.app, Method::POST, &actions, &t.ana, Some(longsword())).await?;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    let sword = &sheet["actions"][0];
    assert_eq!(sword["definition"]["name"], "Longsword");
    assert_eq!(sword["attack_bonus"], 3 + 3 + 1);
    assert_eq!(sword["damage_formulas"], json!(["1d8 + 4"]));
    let sword_id = sword["id"].as_str().ok_or("no id")?.to_owned();

    let (_, sheet) = send(&t.app, Method::POST, &actions, &t.gm, Some(fireball())).await?;
    let spell = &sheet["actions"][1];
    assert_eq!(spell["save_dc"], 13, "the GM may add to a player's sheet");
    assert_eq!(spell["damage_formulas"], json!(["8d6"]));

    // Edits replace the definition and keep the place in the list.
    let mut renamed = longsword();
    renamed["name"] = json!("Old Longsword");
    renamed["attack"]["ability"] = json!("finesse");
    let one = format!("{actions}/{sword_id}");
    let (status, sheet) = send(&t.app, Method::PUT, &one, &t.ana, Some(renamed)).await?;
    assert_eq!(status, StatusCode::OK, "{sheet}");
    assert_eq!(sheet["actions"][0]["definition"]["name"], "Old Longsword");
    assert_eq!(sheet["actions"][0]["attack_bonus"], 3 + 3 + 1);

    // Refused: bad dice, bad limits, other players, unknown actions.
    let mut broken = longsword();
    broken["damage"][0]["dice"] = json!("1d");
    let (status, body) = send(&t.app, Method::POST, &actions, &t.ana, Some(broken)).await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "sheet_action_invalid")
    );
    let mut broken = longsword();
    broken["attack"]["crit_threshold"] = json!(1);
    let (status, body) = send(&t.app, Method::POST, &actions, &t.ana, Some(broken)).await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "sheet_action_invalid")
    );
    let (status, body) = send(&t.app, Method::POST, &actions, &t.bia, Some(longsword())).await?;
    assert_eq!((status, code(&body)), (StatusCode::FORBIDDEN, "forbidden"));
    let (status, body) = send(&t.app, Method::DELETE, &one, &t.bia, None).await?;
    assert_eq!((status, code(&body)), (StatusCode::FORBIDDEN, "forbidden"));
    let missing = format!("{actions}/nope");
    let (status, body) = send(&t.app, Method::PUT, &missing, &t.ana, Some(longsword())).await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::NOT_FOUND, "sheet_action_not_found")
    );

    let (status, sheet) = send(&t.app, Method::DELETE, &one, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(sheet["actions"].as_array().map(Vec::len), Some(1));
    assert_eq!(sheet["actions"][0]["definition"]["name"], "Fireball");
    let (status, body) = send(&t.app, Method::DELETE, &one, &t.ana, None).await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::NOT_FOUND, "sheet_action_not_found")
    );

    // Bia reads Ana's actions with the numbers.
    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.bia, None).await?;
    assert_eq!(sheet["actions"][0]["save_dc"], 13);
    Ok(())
}

#[tokio::test]
async fn sheet_actions_roll_attacks_then_damage_into_the_chat() -> TestResult {
    let t = table().await?;
    fighter_mage(&t).await?;
    let actions = format!("{}/actions", t.ana_sheet);
    let (_, sheet) = send(&t.app, Method::POST, &actions, &t.ana, Some(longsword())).await?;
    let sword = format!(
        "{actions}/{}/rolls",
        sheet["actions"][0]["id"].as_str().ok_or("id")?
    );
    let (_, sheet) = send(&t.app, Method::POST, &actions, &t.ana, Some(fireball())).await?;
    let spell = format!(
        "{actions}/{}/rolls",
        sheet["actions"][1]["id"].as_str().ok_or("id")?
    );

    // Without automatic damage: the attack only, and the card asks for damage.
    let (status, card) = send(&t.app, Method::POST, &sword, &t.ana, Some(json!({}))).await?;
    assert_eq!(status, StatusCode::OK, "{card}");
    assert_eq!(card["attack"]["bonus"], 7);
    let natural = card["attack"]["natural"].as_i64().ok_or("natural")?;
    assert_eq!(card["attack"]["total"], natural + 7);
    assert_eq!(card["damage_pending"], true);
    assert_eq!(card["damage"], json!([]));

    let history = format!("/api/v1/campaigns/{}/chat", t.game);
    let (_, chat) = send(&t.app, Method::GET, &history, &t.bia, None).await?;
    let entry = chat["entries"]
        .as_array()
        .and_then(|e| e.last())
        .ok_or("no chat entry")?
        .clone();
    assert_eq!(entry["body"]["type"], "sheet_action");
    assert_eq!(entry["body"]["data"]["card"]["action_name"], "Longsword");
    let entry_id = entry["id"].as_str().ok_or("entry id")?.to_owned();

    // Make that attack a critical hit, as if the d20 had rolled 20.
    sqlx::query(
        "UPDATE chat_entries SET body = json_set(body, '$.data.card.attack.critical', json('true'))
         WHERE id = ?",
    )
    .bind(&entry_id)
    .execute(&t.db)
    .await?;
    let (status, damage) = send(
        &t.app,
        Method::POST,
        &sword,
        &t.ana,
        Some(json!({"damage_for": entry_id})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{damage}");
    assert!(damage["attack"].is_null());
    assert_eq!(damage["critical"], true);
    assert_eq!(damage["damage"][0]["formula"], "2d8 + 4");
    assert_eq!(damage["damage"][0]["damage_type"], "slashing");
    let dice: i64 = damage["damage"][0]["dice"][0]["values"]
        .as_array()
        .ok_or("dice")?
        .iter()
        .filter_map(Value::as_i64)
        .sum();
    assert_eq!(damage["damage"][0]["total"], dice + 4);

    // `damage_for` must be an attack card of this action.
    let (status, body) = send(
        &t.app,
        Method::POST,
        &spell,
        &t.ana,
        Some(json!({"damage_for": entry_id})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::NOT_FOUND, "sheet_roll_not_found")
    );

    // A save spell rolls its damage at once; a higher slot adds the upcast dice.
    let (status, card) = send(
        &t.app,
        Method::POST,
        &spell,
        &t.ana,
        Some(json!({"slot_level": 5})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{card}");
    assert_eq!(card["slot_level"], 5);
    assert_eq!(card["damage"][0]["formula"], "8d6 + 2d6");
    assert_eq!(
        card["save"],
        json!({"ability": "dex", "dc": 13, "half_on_success": true, "effect": ""})
    );
    assert_eq!(card["damage_pending"], false);
    let (status, body) = send(
        &t.app,
        Method::POST,
        &spell,
        &t.ana,
        Some(json!({"slot_level": 2})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "sheet_slot_level_invalid")
    );

    // With automatic damage, the attack and its damage come together.
    send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({"auto_damage": true})),
    )
    .await?;
    let (_, card) = send(&t.app, Method::POST, &sword, &t.ana, Some(json!({}))).await?;
    assert_eq!(card["damage_pending"], false);
    assert_eq!(card["damage"].as_array().map(Vec::len), Some(1));
    let expected = if card["attack"]["critical"] == true {
        "2d8 + 4"
    } else {
        "1d8 + 4"
    };
    assert_eq!(card["damage"][0]["formula"], expected);

    let (status, body) = send(&t.app, Method::POST, &sword, &t.bia, Some(json!({}))).await?;
    assert_eq!((status, code(&body)), (StatusCode::FORBIDDEN, "forbidden"));
    Ok(())
}

struct Files(std::collections::HashMap<&'static str, &'static str>);

impl leiqvtt_compendium::DataFiles for Files {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, leiqvtt_compendium::FilesError> {
        Ok(self.0.get(path).map(|text| text.as_bytes().to_vec()))
    }

    fn list(&self) -> Result<Vec<String>, leiqvtt_compendium::FilesError> {
        Ok(self.0.keys().map(|k| k.to_string()).collect())
    }
}

#[tokio::test]
async fn sheet_actions_are_drafted_from_the_compendium() -> TestResult {
    let t = table().await?;
    let files = Files(std::collections::HashMap::from([
        (
            "books.json",
            r#"{"book": [{"id": "PHB", "source": "PHB", "name": "Player's Handbook (2014)",
                "group": "core", "published": "2014-08-19"}]}"#,
        ),
        (
            "items-base.json",
            r#"{"baseitem": [
                {"name": "Test Rapier", "source": "PHB", "type": "M", "rarity": "none",
                 "dmg1": "1d8", "dmgType": "P", "property": ["F"], "weapon": true},
                {"name": "Test Rope", "source": "PHB", "type": "G", "rarity": "none"}]}"#,
        ),
        ("spells/index.json", r#"{"PHB": "spells-phb.json"}"#),
        (
            "spells/spells-phb.json",
            r#"{"spell": [{"name": "Test Flame", "source": "PHB", "level": 0, "school": "V",
                "spellAttack": ["R"], "scalingLevelDice": {"scaling": {"1": "1d10", "5": "2d10"}},
                "entries": ["The target takes {@damage 1d10} fire damage."]}]}"#,
        ),
    ]));
    let catalog = leiqvtt_compendium::fivetools::load(&files)?;
    leiqvtt_server::compendium::store::store(&t.db, &catalog, &[], |_| {}).await?;
    let draft = format!("{}/actions/draft", t.ana_sheet);

    let (status, rapier) = send(
        &t.app,
        Method::POST,
        &draft,
        &t.ana,
        Some(json!({"kind": "item", "key": "test rapier|phb"})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{rapier}");
    assert_eq!(rapier["kind"], "attack");
    assert_eq!(rapier["attack"]["ability"], "finesse");
    assert_eq!(rapier["damage"][0]["damage_type"], "piercing");
    assert_eq!(
        rapier["source"],
        json!({"kind": "item", "key": "test rapier|phb"})
    );

    let (status, flame) = send(
        &t.app,
        Method::POST,
        &draft,
        &t.ana,
        Some(json!({"kind": "spell", "key": "test flame|phb"})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{flame}");
    assert_eq!(flame["spell_level"], 0);
    assert_eq!(
        flame["damage"][0]["level_dice"][1],
        json!({"level": 5, "dice": "2d10"})
    );

    // A draft is stored only when saved; then it scales with the character.
    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(sheet["actions"], json!([]));
    send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({"level": 5})),
    )
    .await?;
    let actions = format!("{}/actions", t.ana_sheet);
    let (_, sheet) = send(&t.app, Method::POST, &actions, &t.ana, Some(flame)).await?;
    assert_eq!(sheet["actions"][0]["damage_formulas"], json!(["2d10"]));

    for (request, expected) in [
        (
            json!({"kind": "item", "key": "test rope|phb"}),
            "compendium_entry_not_actionable",
        ),
        (
            json!({"kind": "monster", "key": "test rapier|phb"}),
            "compendium_entry_not_actionable",
        ),
        (
            json!({"kind": "item", "key": "nothing|phb"}),
            "compendium_entry_not_found",
        ),
    ] {
        let (_, body) = send(&t.app, Method::POST, &draft, &t.ana, Some(request)).await?;
        assert_eq!(code(&body), expected);
    }
    Ok(())
}

/// A 2014 class with a subclass and an optional feature, and a 2024 feat.
async fn store_test_class(db: &sqlx::SqlitePool) -> TestResult {
    let files = Files(std::collections::HashMap::from([
        (
            "books.json",
            r#"{"book": [{"id": "PHB", "source": "PHB", "name": "Player's Handbook (2014)",
                "group": "core", "published": "2014-08-19"},
                {"id": "XPHB", "source": "XPHB", "name": "Player's Handbook (2024)",
                "group": "core", "published": "2024-09-17"}]}"#,
        ),
        (
            "feats.json",
            r#"{"feat": [{"name": "Test Mind", "source": "XPHB",
                "entries": ["Take a {@action Magic|XPHB} action to think."]}]}"#,
        ),
        ("class/index.json", r#"{"tester": "class-tester.json"}"#),
        (
            "class/class-tester.json",
            r#"{
            "class": [
              {"name": "Tester", "source": "PHB", "edition": "classic", "hd": {"number": 1, "faces": 12},
               "proficiency": ["str", "con"], "subclassTitle": "Test Path",
               "classFeatures": ["Fury|Tester||1", "Second Look|Tester||2|PHB",
                 {"classFeature": "Test Path|Tester||3", "gainSubclassFeature": true},
                 "Ability Score Improvement|Tester||4", "Fury (two uses)|Tester||5"]},
              {"name": "Mender", "source": "PHB", "edition": "classic", "hd": {"number": 1, "faces": 8},
               "proficiency": ["wis", "cha"], "spellcastingAbility": "wis",
               "subclassTitle": "Test Domain", "classFeatures": ["Mend|Mender||1"]}],
            "subclass": [{"name": "Path of Tests", "shortName": "Tests", "source": "PHB", "edition": "classic",
               "className": "Tester", "classSource": "PHB",
               "subclassFeatures": ["Path of Tests|Tester||Tests||3"]}],
            "classFeature": [
              {"name": "Fury", "source": "PHB", "className": "Tester", "classSource": "PHB", "level": 1,
               "entries": ["You can rage as a bonus action."]},
              {"name": "Second Look", "source": "PHB", "className": "Tester", "classSource": "PHB", "level": 2,
               "isClassFeatureVariant": true, "entries": ["You look again."]},
              {"name": "Test Path", "source": "PHB", "className": "Tester", "classSource": "PHB", "level": 3,
               "entries": ["Choose a path."]},
              {"name": "Ability Score Improvement", "source": "PHB", "className": "Tester",
               "classSource": "PHB", "level": 4, "entries": ["Raise a score."]},
              {"name": "Fury (two uses)", "source": "PHB", "className": "Tester", "classSource": "PHB",
               "level": 5, "entries": ["You can rage twice."]},
              {"name": "Mend", "source": "PHB", "className": "Mender", "classSource": "PHB", "level": 1,
               "entries": ["You mend."]}],
            "subclassFeature": [
              {"name": "Path of Tests", "source": "PHB", "className": "Tester", "classSource": "PHB",
               "subclassShortName": "Tests", "subclassSource": "PHB", "level": 3,
               "entries": ["The path of testers.",
                 {"type": "refSubclassFeature", "subclassFeature": "Counter|Tester||Tests||3"}]},
              {"name": "Counter", "source": "PHB", "className": "Tester", "classSource": "PHB",
               "subclassShortName": "Tests", "subclassSource": "PHB", "level": 3,
               "entries": ["You can use your reaction to strike back."]}]}"#,
        ),
    ]));
    let catalog = leiqvtt_compendium::fivetools::load(&files)?;
    leiqvtt_server::compendium::store::store(db, &catalog, &[], |_| {}).await?;
    Ok(())
}

/// Name, level, action and status of each feature.
fn lines(list: &Value) -> Vec<Value> {
    list["features"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|f| json!([f["name"], f["level"], f["action"], f["status"]]))
        .collect()
}

#[tokio::test]
async fn a_class_fills_the_sheet_from_the_compendium() -> TestResult {
    let t = table().await?;
    store_test_class(&t.db).await?;
    let features = format!("{}/features", t.ana_sheet);
    let class = format!("{}/class", t.ana_sheet);

    let (status, empty) = send(&t.app, Method::GET, &features, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "{empty}");
    assert_eq!(empty["features"], json!([]));

    let (status, list) = send(
        &t.app,
        Method::PUT,
        &class,
        &t.ana,
        Some(json!({"class_key": "tester|phb"})),
    )
    .await?;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["class"]["name"], "Tester");
    assert_eq!(
        (&list["hit_die"], &list["subclass_level"]),
        (&json!(12), &json!(3))
    );
    assert_eq!(lines(&list), [json!(["Fury", 1, "bonus", "shown"])]);
    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(ability(&sheet, "str")["save_proficiency"], "proficient");
    assert_eq!(ability(&sheet, "wis")["save_proficiency"], "none");

    // Raising the level adds features; a repeat improves its line; ASIs and the
    // subclass's placeholder and introduction aren't features.
    send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({"level": 5})),
    )
    .await?;
    let (_, list) = send(
        &t.app,
        Method::PUT,
        &class,
        &t.ana,
        Some(json!({"class_key": "tester|phb", "subclass_key": "tests|tester|phb|phb"})),
    )
    .await?;
    assert_eq!(
        lines(&list),
        [
            json!(["Fury (two uses)", 1, "bonus", "shown"]),
            json!(["Second Look", 2, null, "optional"]),
            json!(["Counter", 3, "reaction", "shown"]),
        ]
    );
    assert_eq!(list["features"][2]["origin"], "Path of Tests");

    // The full text: both entries of the merged feature, and the subclass's description.
    let text = format!("{features}/text?kind=class_feature&key=fury%7Ctester%7Cphb%7C1%7Cphb");
    let (status, fury) = send(&t.app, Method::GET, &text, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "{fury}");
    assert_eq!(fury["parts"].as_array().map(Vec::len), Some(2));
    assert_eq!(
        fury["parts"][1]["data"]["entries"][0],
        "You can rage twice."
    );
    let about = list["subclass"]["about"]["key"]
        .as_str()
        .ok_or("no about")?;
    let text = format!(
        "{features}/text?kind=subclass_feature&key={}",
        about.replace('|', "%7C").replace(' ', "%20")
    );
    let (status, about) = send(&t.app, Method::GET, &text, &t.ana, None).await?;
    assert_eq!(
        (status, &about["feature"]["name"]),
        (StatusCode::OK, &json!("Path of Tests"))
    );

    // Another class takes back the old saves and brings its own, and its casting ability.
    let (_, list) = send(
        &t.app,
        Method::PUT,
        &class,
        &t.ana,
        Some(json!({"class_key": "mender|phb"})),
    )
    .await?;
    assert_eq!(lines(&list), [json!(["Mend", 1, null, "shown"])]);
    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(ability(&sheet, "str")["save_proficiency"], "none");
    assert_eq!(ability(&sheet, "wis")["save_proficiency"], "proficient");
    assert_eq!(sheet["spellcasting_ability"], "wis");

    for (body, expected) in [
        (
            json!({"class_key": "nobody|phb"}),
            "compendium_entry_not_found",
        ),
        (
            json!({"class_key": "mender|phb", "subclass_key": "tests|tester|phb|phb"}),
            "sheet_class_invalid",
        ),
        (
            json!({"subclass_key": "tests|tester|phb|phb"}),
            "sheet_class_invalid",
        ),
    ] {
        let (_, refused) = send(&t.app, Method::PUT, &class, &t.ana, Some(body)).await?;
        assert_eq!(code(&refused), expected);
    }

    // No class: an empty list again.
    let (_, list) = send(&t.app, Method::PUT, &class, &t.ana, Some(json!({}))).await?;
    assert_eq!(
        (&list["features"], &list["class"]),
        (&json!([]), &Value::Null)
    );
    Ok(())
}

#[tokio::test]
async fn features_are_hidden_added_and_relabelled_by_hand() -> TestResult {
    let t = table().await?;
    store_test_class(&t.db).await?;
    let features = format!("{}/features", t.ana_sheet);
    send(
        &t.app,
        Method::PATCH,
        &t.ana_sheet,
        &t.ana,
        Some(json!({"level": 2})),
    )
    .await?;
    send(
        &t.app,
        Method::PUT,
        &format!("{}/class", t.ana_sheet),
        &t.ana,
        Some(json!({"class_key": "tester|phb"})),
    )
    .await?;
    let fury = |change: Value| {
        let mut body = json!({"kind": "class_feature", "key": "fury|tester|phb|1|phb"});
        for (key, value) in change.as_object().into_iter().flatten() {
            body[key] = value.clone();
        }
        Some(body)
    };
    let feat = json!({"kind": "feat", "key": "test mind|xphb", "shown": true});

    let (_, list) = send(
        &t.app,
        Method::PATCH,
        &features,
        &t.ana,
        fury(json!({"shown": false})),
    )
    .await?;
    assert_eq!(lines(&list)[0], json!(["Fury", 1, "bonus", "hidden"]));
    let (_, list) = send(
        &t.app,
        Method::PATCH,
        &features,
        &t.ana,
        fury(json!({"shown": true, "action": "none"})),
    )
    .await?;
    assert_eq!(lines(&list)[0], json!(["Fury", 1, null, "shown"]));
    let (_, list) = send(
        &t.app,
        Method::PATCH,
        &features,
        &t.ana,
        fury(json!({"action": "auto"})),
    )
    .await?;
    assert_eq!(lines(&list)[0], json!(["Fury", 1, "bonus", "shown"]));

    // Taking the optional feature.
    let look =
        json!({"kind": "class_feature", "key": "second look|tester|phb|2|phb", "shown": true});
    let (_, list) = send(&t.app, Method::PATCH, &features, &t.ana, Some(look)).await?;
    assert_eq!(lines(&list)[1], json!(["Second Look", 2, null, "shown"]));

    // A 2024 feat is hidden in a 2014 game, unless she shows all editions.
    let (status, refused) =
        send(&t.app, Method::PATCH, &features, &t.ana, Some(feat.clone())).await?;
    assert_eq!(
        (status, code(&refused)),
        (StatusCode::NOT_FOUND, "compendium_entry_not_found")
    );
    let mut allowed = feat.clone();
    allowed["all_editions"] = json!(true);
    let (_, list) = send(&t.app, Method::PATCH, &features, &t.ana, Some(allowed)).await?;
    assert_eq!(
        lines(&list)[2],
        json!(["Test Mind", null, "action", "shown"])
    );
    assert_eq!(list["features"][2]["added"], true);
    let removed = json!({"kind": "feat", "key": "test mind|xphb", "shown": false});
    let (_, list) = send(&t.app, Method::PATCH, &features, &t.ana, Some(removed)).await?;
    assert_eq!(list["features"].as_array().map(Vec::len), Some(2));

    for (body, expected) in [
        (
            json!({"kind": "monster", "key": "x|phb", "shown": true}),
            "sheet_feature_invalid",
        ),
        (
            json!({"kind": "feat", "key": "test mind|xphb", "shown": false}),
            "sheet_feature_not_found",
        ),
    ] {
        let (_, refused) = send(&t.app, Method::PATCH, &features, &t.ana, Some(body)).await?;
        assert_eq!(code(&refused), expected);
    }
    Ok(())
}

#[tokio::test]
async fn a_shared_feature_is_readable_but_stays_hidden_elsewhere() -> TestResult {
    let t = table().await?;
    store_test_class(&t.db).await?;
    let features = format!("{}/features", t.ana_sheet);
    let feat = json!({"kind": "feat", "key": "test mind|xphb"});
    let mut add = feat.clone();
    add["shown"] = json!(true);
    add["all_editions"] = json!(true);
    send(&t.app, Method::PATCH, &features, &t.ana, Some(add)).await?;

    // Bia can't share from Ana's sheet, nor can Ana share what isn't on it.
    let share = format!("{features}/share");
    let (status, _) = send(&t.app, Method::POST, &share, &t.bia, Some(feat.clone())).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let other = json!({"kind": "class_feature", "key": "fury|tester|phb|1|phb"});
    let (_, refused) = send(&t.app, Method::POST, &share, &t.ana, Some(other)).await?;
    assert_eq!(code(&refused), "sheet_feature_not_found");

    let (status, shared) = send(&t.app, Method::POST, &share, &t.ana, Some(feat)).await?;
    assert_eq!(status, StatusCode::OK, "{shared}");

    let chat = format!("/api/v1/campaigns/{}/chat", t.game);
    let (_, history) = send(&t.app, Method::GET, &chat, &t.bia, None).await?;
    let entries = history["entries"].as_array().ok_or("no entries")?;
    assert_eq!(entries.len(), 1, "the refused shares posted nothing");
    let body = &entries[0]["body"];
    assert_eq!(body["type"], "sheet_feature");
    assert_eq!(body["data"]["shared"]["feature"]["name"], "Test Mind");
    assert!(
        body["data"]["shared"]["parts"][0]["data"]["entries"][0]
            .as_str()
            .is_some_and(|text| text.contains("to think"))
    );

    // Her compendium still doesn't show it.
    let entry = format!(
        "/api/v1/campaigns/{}/compendium/feat/test%20mind%7Cxphb",
        t.game
    );
    let (status, _) = send(&t.app, Method::GET, &entry, &t.bia, None).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    // Ana's sheet is open to the table: Bia sees the list, but not a text her compendium
    // hides, and she can't change anything.
    let (status, list) = send(&t.app, Method::GET, &features, &t.bia, None).await?;
    assert_eq!((status, lines(&list).len()), (StatusCode::OK, 1));
    let text = format!("{features}/text?kind=feat&key=test%20mind%7Cxphb");
    let (_, refused) = send(&t.app, Method::GET, &text, &t.bia, None).await?;
    assert_eq!(code(&refused), "compendium_entry_not_found");
    let own_choice = format!("{text}&all_editions=true");
    let (status, _) = send(&t.app, Method::GET, &own_choice, &t.bia, None).await?;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(&t.app, Method::GET, &text, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "it's on her sheet");
    let class = format!("{}/class", t.ana_sheet);
    let (status, _) = send(&t.app, Method::PUT, &class, &t.bia, Some(json!({}))).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    Ok(())
}

/// Races of both editions, playtest, and one from a book that isn't tied to an edition
/// whose parent is. Subraces and a variant, as the 5etools file writes them.
async fn store_test_races(db: &sqlx::SqlitePool) -> TestResult {
    let files = Files(std::collections::HashMap::from([
        (
            "books.json",
            r#"{"book": [{"id": "PHB", "source": "PHB", "name": "Player's Handbook (2014)",
                "group": "core", "published": "2014-08-19"},
                {"id": "XPHB", "source": "XPHB", "name": "Player's Handbook (2024)",
                "group": "core", "published": "2024-09-17"},
                {"id": "EGW", "source": "EGW", "name": "Wildemount", "group": "setting",
                "published": "2020-03-17"},
                {"id": "UATest", "source": "UATest", "name": "Unearthed Arcana: Test",
                "group": "other"}]}"#,
        ),
        (
            "races.json",
            r#"{"race": [
              {"name": "Leafling", "source": "PHB", "size": ["M"], "speed": 30,
               "skillProficiencies": [{"perception": true}],
               "languageProficiencies": [{"common": true, "elvish": true}],
               "entries": ["Leaflings are keen.",
                {"type": "entries", "name": "Age", "entries": ["Old."]},
                {"type": "entries", "name": "Leaf Step",
                 "entries": ["As a bonus action, you can step."]},
                {"type": "entries", "name": "Bloom",
                 "entries": ["When you reach 5th level, you can bloom."]}]},
              {"name": "Plainfolk", "source": "PHB", "size": ["M"], "speed": 30,
               "entries": ["Folk."]},
              {"name": "Leafling", "source": "XPHB", "edition": "one", "size": ["M"], "speed": 30,
               "entries": ["New leaflings."],
               "_versions": [{"name": "Leafling; Night Lineage", "source": "XPHB"}]},
              {"name": "Testling", "source": "UATest", "size": ["S"], "speed": 30,
               "entries": ["Playtest."]}],
             "subrace": [
              {"name": "Tall", "source": "PHB", "raceName": "Leafling", "raceSource": "PHB",
               "weaponProficiencies": [{"longsword|phb": true}],
               "armorProficiencies": [{"light": true}],
               "entries": ["Tall ones.",
                {"type": "entries", "name": "Reach", "entries": ["You are tall."]}]},
              {"name": "Pale", "source": "EGW", "raceName": "Leafling", "raceSource": "PHB",
               "entries": ["Pale ones."]},
              {"source": "PHB", "raceName": "Plainfolk", "raceSource": "PHB",
               "skillProficiencies": [{"any": 2}],
               "toolProficiencies": [{"choose": {"from": ["smith's tools", "mason's tools"]}}]},
              {"name": "Odd", "source": "PHB", "raceName": "Plainfolk", "raceSource": "PHB",
               "toolProficiencies": [{"choose": {"from": ["smith's tools", "mason's tools"]}}],
               "entries": ["Odd ones."]}]}"#,
        ),
    ]));
    let catalog = leiqvtt_compendium::fivetools::load(&files)?;
    leiqvtt_server::compendium::store::store(db, &catalog, &[], |_| {}).await?;
    Ok(())
}

/// "Race (SOURCE): subrace (SOURCE), …" for each race offered.
async fn offered(t: &Table, query: &str) -> Res<Vec<String>> {
    let path = format!("/api/v1/campaigns/{}/compendium/races{query}", t.game);
    let (status, list) = send(&t.app, Method::GET, &path, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "{list}");
    let label = |e: &Value| {
        format!(
            "{} ({})",
            e["name"].as_str().unwrap_or("?"),
            e["source"].as_str().unwrap_or("?")
        )
    };
    Ok(list["races"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|race| {
            let subraces: Vec<String> = race["subraces"]
                .as_array()
                .into_iter()
                .flatten()
                .map(label)
                .collect();
            format!("{}: {}", label(race), subraces.join(", "))
        })
        .collect())
}

#[tokio::test]
async fn races_offered_follow_the_games_compendium() -> TestResult {
    let t = table().await?;
    store_test_races(&t.db).await?;
    let game = format!("/api/v1/campaigns/{}", t.game);

    assert_eq!(
        offered(&t, "").await?,
        [
            "Leafling (PHB): Tall (PHB), Pale (EGW)",
            "Plainfolk (PHB): Odd (PHB)"
        ]
    );
    assert_eq!(
        offered(&t, "?all_editions=true").await?,
        [
            "Leafling (XPHB): Night Lineage (XPHB)",
            "Leafling (PHB): Pale (EGW), Tall (PHB)",
            "Plainfolk (PHB): Odd (PHB)",
        ]
    );

    // Playtest is hidden until the GM shows it, and can't be chosen by its key either.
    let race = format!("{}/race", t.ana_sheet);
    let testling = json!({"race_key": "testling|uatest"});
    let (status, refused) =
        send(&t.app, Method::PUT, &race, &t.ana, Some(testling.clone())).await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(code(&refused), "compendium_entry_not_found");
    let switch = |on: bool| Some(json!({"compendium_show_playtest": on}));
    send(&t.app, Method::PATCH, &game, &t.gm, switch(true)).await?;
    assert!(
        offered(&t, "")
            .await?
            .contains(&"Testling (UATest): ".to_owned())
    );
    let (status, _) = send(&t.app, Method::PUT, &race, &t.ana, Some(testling.clone())).await?;
    assert_eq!(status, StatusCode::OK);
    // Hidden again, the race already on the sheet stays valid.
    send(&t.app, Method::PATCH, &game, &t.gm, switch(false)).await?;
    let (status, _) = send(&t.app, Method::PUT, &race, &t.ana, Some(testling)).await?;
    assert_eq!(status, StatusCode::OK);

    // A 2024 game hides the 2014 race; its subrace from another book stands alone.
    send(
        &t.app,
        Method::PATCH,
        &game,
        &t.gm,
        Some(json!({"rules_edition": "2024"})),
    )
    .await?;
    assert_eq!(
        offered(&t, "").await?,
        [
            "Leafling (XPHB): Night Lineage (XPHB)",
            "Leafling (Pale) (EGW): "
        ]
    );
    Ok(())
}

/// `kind:value` of each proficiency listed.
fn proficiencies(list: &Value) -> Vec<String> {
    list["proficiencies"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            format!(
                "{}:{}",
                p["kind"].as_str().unwrap_or("?"),
                p["value"].as_str().unwrap_or("?")
            )
        })
        .collect()
}

#[tokio::test]
async fn a_race_gives_its_proficiencies_and_takes_them_back() -> TestResult {
    let t = table().await?;
    store_test_races(&t.db).await?;
    let race = format!("{}/race", t.ana_sheet);
    let set = async |body: Value| send(&t.app, Method::PUT, &race, &t.ana, Some(body)).await;
    let skill_of = async |code: &str| -> Res<Value> {
        let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
        Ok(skill(&sheet, code)["proficiency"].clone())
    };

    let (status, list) = set(json!({"race_key": "leafling|phb"})).await?;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["race"]["name"], "Leafling");
    assert_eq!(list["race"]["about"]["key"], "leafling|phb");
    assert_eq!(proficiencies(&list), ["language:common", "language:elvish"]);
    assert_eq!(skill_of("perception").await?, "proficient");

    // The subrace adds to its race.
    let tall = json!({"race_key": "leafling|phb", "subrace_key": "leafling (tall)|phb"});
    let (_, list) = set(tall).await?;
    assert_eq!(list["subrace"]["name"], "Tall");
    assert_eq!(
        list["race"]["about"],
        Value::Null,
        "the subrace's covers it"
    );
    assert_eq!(
        proficiencies(&list),
        [
            "armor:light",
            "weapon:longsword",
            "language:common",
            "language:elvish"
        ]
    );
    assert_eq!(list["proficiencies"][0]["origin"], "Leafling");
    assert_eq!(skill_of("perception").await?, "proficient");
    let text = format!(
        "{}/features/text?kind=race&key=leafling%20(tall)%7Cphb",
        t.ana_sheet
    );
    let (status, about) = send(&t.app, Method::GET, &text, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "{about}");
    let whole = about["parts"][0]["data"]["entries"].to_string();
    assert!(
        whole.contains("Leaflings are keen.") && whole.contains("Tall ones."),
        "{whole}"
    );

    // Another race: the plain version gives two skills and a tool to pick.
    let (_, list) = set(json!({"race_key": "plainfolk|phb"})).await?;
    assert_eq!(skill_of("perception").await?, "none");
    assert_eq!(list["race_choices"][0]["count"], 2);
    assert_eq!(list["race_choices"][1]["picked"], json!([]));
    let arcana = json!({"kind": "skill", "value": "arcana"});
    let smith = json!({"kind": "tool", "value": "smith's tools"});
    let (_, list) = set(json!({"race_key": "plainfolk|phb", "picks": [arcana, smith]})).await?;
    assert_eq!(list["race_choices"][0]["picked"], json!([arcana]));
    assert_eq!(proficiencies(&list), ["tool:smith's tools"]);
    assert_eq!(skill_of("arcana").await?, "proficient");

    // Changing only the subrace keeps the picks it also offers.
    let odd = json!({"race_key": "plainfolk|phb", "subrace_key": "plainfolk (odd)|phb"});
    let (_, list) = set(odd).await?;
    assert_eq!(list["race_choices"][0]["picked"], json!([smith]));
    assert_eq!(skill_of("arcana").await?, "none");

    for (body, expected) in [
        (
            json!({"race_key": "nobody|phb"}),
            "compendium_entry_not_found",
        ),
        (
            json!({"race_key": "plainfolk|phb", "subrace_key": "leafling (tall)|phb"}),
            "sheet_race_invalid",
        ),
        (
            json!({"race_key": "leafling|phb", "picks": [arcana]}),
            "sheet_race_invalid",
        ),
        (
            json!({"subrace_key": "leafling (tall)|phb"}),
            "sheet_race_invalid",
        ),
    ] {
        let (_, refused) = set(body).await?;
        assert_eq!(code(&refused), expected);
    }
    let (status, _) = send(&t.app, Method::PUT, &race, &t.bia, Some(json!({}))).await?;
    assert_ne!(status, StatusCode::OK, "Bia can't change Ana's sheet");

    let (_, list) = set(json!({})).await?;
    assert_eq!(
        (&list["race"], proficiencies(&list).len()),
        (&Value::Null, 0)
    );
    Ok(())
}

#[tokio::test]
async fn a_races_traits_are_features_at_their_level() -> TestResult {
    let t = table().await?;
    store_test_races(&t.db).await?;
    let race = format!("{}/race", t.ana_sheet);
    let features = format!("{}/features", t.ana_sheet);
    let set = async |body: Value| send(&t.app, Method::PUT, &race, &t.ana, Some(body)).await;
    let change =
        async |body: Value| send(&t.app, Method::PATCH, &features, &t.ana, Some(body)).await;

    let tall = json!({"race_key": "leafling|phb", "subrace_key": "leafling (tall)|phb"});
    let (_, list) = set(tall).await?;
    assert_eq!(
        lines(&list),
        [
            json!(["Leaf Step", 1, "bonus", "shown"]),
            json!(["Reach", 1, null, "shown"]),
        ]
    );
    assert_eq!(list["features"][0]["kind"], "race_trait");
    assert_eq!(list["features"][0]["origin"], "Leafling");
    assert_eq!(list["features"][1]["origin"], "Leafling (Tall)");

    // The next one comes with its level.
    let level = json!({"level": 5});
    send(&t.app, Method::PATCH, &t.ana_sheet, &t.ana, Some(level)).await?;
    let (_, list) = send(&t.app, Method::GET, &features, &t.ana, None).await?;
    assert_eq!(lines(&list)[2], json!(["Bloom", 5, null, "shown"]));

    // Reading and sharing give only the trait's text.
    let step = json!({"kind": "race_trait", "key": "leafling (tall)|phb|leaf step"});
    let share = format!("{features}/share");
    let (status, shared) = send(&t.app, Method::POST, &share, &t.ana, Some(step.clone())).await?;
    assert_eq!(status, StatusCode::OK, "{shared}");
    assert_eq!(shared["parts"][0]["name"], "Leaf Step");
    assert_eq!(
        shared["parts"][0]["data"],
        json!({"entries": ["As a bonus action, you can step."]})
    );
    let text = format!("{features}/text?kind=race_trait&key=leafling%20(tall)%7Cphb%7Creach");
    let (status, reach) = send(&t.app, Method::GET, &text, &t.bia, None).await?;
    assert_eq!(status, StatusCode::OK, "{reach}");
    assert_eq!(
        reach["parts"][0]["data"]["entries"],
        json!(["You are tall."])
    );

    // Hidden and relabelled like any feature, but none can be added.
    let mut hide = step.clone();
    hide["shown"] = json!(false);
    hide["action"] = json!("reaction");
    let (_, list) = change(hide).await?;
    assert_eq!(
        lines(&list)[0],
        json!(["Leaf Step", 1, "reaction", "hidden"])
    );
    let foreign = json!({"kind": "race_trait", "key": "plainfolk|phb|luck", "shown": true});
    let (_, refused) = change(foreign).await?;
    assert_eq!(code(&refused), "sheet_feature_not_found");

    // Those changes end with the race.
    set(json!({"race_key": "plainfolk|phb"})).await?;
    let (_, list) =
        set(json!({"race_key": "leafling|phb", "subrace_key": "leafling (tall)|phb"})).await?;
    assert_eq!(lines(&list)[0], json!(["Leaf Step", 1, "bonus", "shown"]));
    Ok(())
}

/// Two backgrounds of the 2014 book and one of the 2024 book, whose feat is a choice.
async fn store_test_backgrounds(db: &sqlx::SqlitePool) -> TestResult {
    let files = Files(std::collections::HashMap::from([
        (
            "books.json",
            r#"{"book": [{"id": "PHB", "source": "PHB", "name": "Player's Handbook (2014)",
                "group": "core", "published": "2014-08-19"},
                {"id": "XPHB", "source": "XPHB", "name": "Player's Handbook (2024)",
                "group": "core", "published": "2024-09-17"}]}"#,
        ),
        (
            "races.json",
            r#"{"race": [{"name": "Leafling", "source": "PHB", "size": ["M"], "speed": 30,
                "skillProficiencies": [{"perception": true}], "entries": ["Keen."]}]}"#,
        ),
        (
            "feats.json",
            r#"{"feat": [
              {"name": "Steady", "source": "PHB", "entries": ["As a bonus action, you stand."]},
              {"name": "Dark Eye", "source": "PHB", "category": "DG", "entries": ["You see."]},
              {"name": "Cold Hand", "source": "PHB", "category": "DG", "entries": ["You touch."]}]}"#,
        ),
        (
            "backgrounds.json",
            r#"{"background": [
              {"name": "Scout", "source": "PHB",
               "skillProficiencies": [{"perception": true, "choose": {"from": ["arcana", "nature"]}}],
               "toolProficiencies": [{"choose": {"from": ["gaming set", "disguise kit"]}}],
               "languageProficiencies": [{"giant": true}],
               "entries": [
                {"type": "list", "items": [{"type": "item", "name": "Skills:", "entry": "Two"}]},
                {"type": "entries", "name": "Feature: Trail Sense", "entries": ["You find paths."],
                 "data": {"isFeature": true}},
                {"type": "entries", "name": "Suggested Characteristics", "entries": ["Bold."]}]},
              {"name": "Marked", "source": "PHB", "skillProficiencies": [{"stealth": true}],
               "feats": [{"steady|phb": true}, {"anyFromCategory": {"category": ["DG"]}}],
               "entries": ["Something found you."]},
              {"name": "Drilled", "source": "XPHB", "edition": "one",
               "feats": [{"steady|phb": true}], "entries": ["New."]}]}"#,
        ),
    ]));
    let catalog = leiqvtt_compendium::fivetools::load(&files)?;
    leiqvtt_server::compendium::store::store(db, &catalog, &[], |_| {}).await?;
    Ok(())
}

#[tokio::test]
async fn a_background_gives_proficiencies_choices_and_features() -> TestResult {
    let t = table().await?;
    store_test_backgrounds(&t.db).await?;
    let background = format!("{}/background", t.ana_sheet);
    let race = format!("{}/race", t.ana_sheet);
    let features = format!("{}/features", t.ana_sheet);
    let set = async |body: Value| send(&t.app, Method::PUT, &background, &t.ana, Some(body)).await;
    let change =
        async |body: Value| send(&t.app, Method::PATCH, &features, &t.ana, Some(body)).await;
    let skill_of = async |code: &str| -> Res<Value> {
        let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
        Ok(skill(&sheet, code)["proficiency"].clone())
    };

    let leafling = json!({"race_key": "leafling|phb"});
    send(&t.app, Method::PUT, &race, &t.ana, Some(leafling)).await?;
    let (status, list) = set(json!({"background_key": "Scout|PHB"})).await?;
    assert_eq!(status, StatusCode::OK, "{list}");
    assert_eq!(list["background"]["name"], "Scout");
    assert_eq!(proficiencies(&list), ["language:giant"]);
    assert_eq!(list["proficiencies"][0]["origin"], "Scout");
    assert_eq!(
        list["background_choices"][1]["options"]
            .as_array()
            .map(Vec::len),
        Some(5),
        "the four gaming sets and the kit"
    );
    assert_eq!(lines(&list), [json!(["Trail Sense", null, null, "shown"])]);
    assert_eq!(list["features"][0]["kind"], "background_feature");
    assert_eq!(list["features"][0]["given_by"], "background");
    assert_eq!(list["features"][0]["origin"], "Scout");

    let nature = json!({"kind": "skill", "value": "nature"});
    let kit = json!({"kind": "tool", "value": "disguise kit"});
    let scout = json!({"background_key": "scout|phb", "picks": [nature, kit]});
    let (_, list) = set(scout).await?;
    assert_eq!(list["background_choices"][0]["picked"], json!([nature]));
    assert_eq!(
        proficiencies(&list),
        ["language:giant", "tool:disguise kit"]
    );
    assert_eq!(skill_of("nature").await?, "proficient");

    // The race gave Perception as well: it stays until both are gone.
    send(&t.app, Method::PUT, &race, &t.ana, Some(json!({}))).await?;
    assert_eq!(skill_of("perception").await?, "proficient");

    // Reading the background, and only the feature's part of it.
    let about = format!("{features}/text?kind=background&key=scout%7Cphb");
    let (status, about) = send(&t.app, Method::GET, &about, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "{about}");
    assert!(about.to_string().contains("Suggested Characteristics"));
    let trail = json!({"kind": "background_feature", "key": "scout|phb|trail sense"});
    let share = format!("{features}/share");
    let (_, shared) = send(&t.app, Method::POST, &share, &t.ana, Some(trail.clone())).await?;
    assert_eq!(
        shared["parts"][0]["data"],
        json!({"entries": ["You find paths."]})
    );
    let mut hide = trail;
    hide["shown"] = json!(false);
    let (_, list) = change(hide).await?;
    assert_eq!(lines(&list)[0][3], "hidden");

    // Another background: the old skills go, and its feat is a choice.
    let (_, list) = set(json!({"background_key": "marked|phb"})).await?;
    assert_eq!(skill_of("perception").await?, "none");
    assert_eq!(skill_of("nature").await?, "none");
    assert_eq!(skill_of("stealth").await?, "proficient");
    assert!(lines(&list).is_empty());
    let names: Vec<&Value> = list["background_choices"][0]["options"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| &o["name"])
        .collect();
    assert_eq!(names, ["Steady", "Cold Hand", "Dark Eye"]);
    let steady = json!({"kind": "feat", "value": "steady|phb"});
    let picked = json!({"background_key": "marked|phb", "picks": [steady]});
    let (_, list) = set(picked).await?;
    assert_eq!(lines(&list), [json!(["Steady", null, "bonus", "shown"])]);
    assert_eq!(list["features"][0]["given_by"], "background");
    assert_eq!(list["features"][0]["origin"], "Marked");
    assert!(proficiencies(&list).is_empty(), "a feat is a feature");
    // Added by hand as well, it's still listed once.
    let by_hand = json!({"kind": "feat", "key": "steady|phb", "shown": true});
    let (_, list) = change(by_hand).await?;
    assert_eq!(lines(&list).len(), 1);

    for (body, expected) in [
        (
            json!({"background_key": "nobody|phb"}),
            "compendium_entry_not_found",
        ),
        (
            json!({"background_key": "drilled|xphb"}),
            "compendium_entry_not_found",
        ),
        (
            json!({"background_key": "marked|phb", "picks": [nature]}),
            "sheet_background_invalid",
        ),
        (json!({"picks": [nature]}), "sheet_background_invalid"),
    ] {
        let (_, refused) = set(body).await?;
        assert_eq!(code(&refused), expected);
    }
    let foreign =
        json!({"kind": "background_feature", "key": "scout|phb|trail sense", "shown": true});
    let (_, refused) = change(foreign).await?;
    assert_eq!(code(&refused), "sheet_feature_not_found");
    let (status, _) = send(&t.app, Method::PUT, &background, &t.bia, Some(json!({}))).await?;
    assert_ne!(status, StatusCode::OK, "Bia can't change Ana's sheet");

    let (_, list) = set(json!({})).await?;
    assert_eq!(list["background"], Value::Null);
    assert_eq!(skill_of("stealth").await?, "none");
    Ok(())
}

#[tokio::test]
async fn a_sheet_has_an_alignment() -> TestResult {
    let t = table().await?;
    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(sheet["alignment"], "none");
    for alignment in ["chaotic_good", "neutral", "none"] {
        let body = Some(json!({"alignment": alignment}));
        let (status, sheet) = send(&t.app, Method::PATCH, &t.ana_sheet, &t.ana, body).await?;
        assert_eq!(status, StatusCode::OK, "{sheet}");
        assert_eq!(sheet["alignment"], alignment);
    }
    // Changing something else leaves it alone.
    let body = Some(json!({"alignment": "lawful_evil"}));
    send(&t.app, Method::PATCH, &t.ana_sheet, &t.ana, body).await?;
    let body = Some(json!({"level": 2}));
    let (_, sheet) = send(&t.app, Method::PATCH, &t.ana_sheet, &t.ana, body).await?;
    assert_eq!(sheet["alignment"], "lawful_evil");
    Ok(())
}

#[tokio::test]
async fn a_class_lists_its_armor_and_weapons_after_the_races() -> TestResult {
    let t = table().await?;
    let files = Files(std::collections::HashMap::from([
        (
            "books.json",
            r#"{"book": [{"id": "PHB", "source": "PHB", "name": "PHB", "group": "core",
                "published": "2014-08-19"}]}"#,
        ),
        (
            "races.json",
            r#"{"race": [{"name": "Leafling", "source": "PHB", "size": ["M"], "speed": 30,
                "weaponProficiencies": [{"longsword|phb": true}], "entries": ["Keen."]}]}"#,
        ),
        ("class/index.json", r#"{"tester": "class-tester.json"}"#),
        (
            "class/class-tester.json",
            r#"{"class": [{"name": "Tester", "source": "PHB", "hd": {"number": 1, "faces": 12},
                "proficiency": ["str"], "classFeatures": [], "startingProficiencies": {
                "armor": ["light", "shield"],
                "weapons": ["simple", "{@item longsword|phb|longswords}"]}}]}"#,
        ),
    ]));
    let catalog = leiqvtt_compendium::fivetools::load(&files)?;
    leiqvtt_server::compendium::store::store(&t.db, &catalog, &[], |_| {}).await?;

    for (path, body) in [
        ("race", json!({"race_key": "leafling|phb"})),
        ("class", json!({"class_key": "tester|phb"})),
    ] {
        let path = format!("{}/{path}", t.ana_sheet);
        let (status, answer) = send(&t.app, Method::PUT, &path, &t.ana, Some(body)).await?;
        assert_eq!(status, StatusCode::OK, "{answer}");
    }
    let features = format!("{}/features", t.ana_sheet);
    let (_, list) = send(&t.app, Method::GET, &features, &t.ana, None).await?;
    assert_eq!(
        proficiencies(&list),
        [
            "weapon:longsword",
            "armor:light",
            "armor:shield",
            "weapon:simple"
        ],
        "the longsword both give is listed once"
    );
    assert_eq!(list["proficiencies"][0]["origin"], "Leafling");
    assert_eq!(list["proficiencies"][1]["origin"], "Tester");
    Ok(())
}

#[tokio::test]
async fn hit_points_follow_the_class_and_take_macros() -> TestResult {
    let t = table().await?;
    store_test_class(&t.db).await?;
    let patch = |token: &str, body: Value| {
        let token = token.to_owned();
        let t = &t;
        async move { send(&t.app, Method::PATCH, &t.ana_sheet, &token, Some(body)).await }
    };
    let enter = |text: &str, shown: i32| json!({"hit_points": {"type": "enter", "data": {"text": text, "shown": shown}}});

    let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.ana, None).await?;
    assert_eq!(sheet["hit_points"], json!({"current": 0, "temporary": 0}));

    // d12, Con 14: 14 at level 1, then 9 a level. An unhurt sheet follows the maximum.
    let class = format!("{}/class", t.ana_sheet);
    let tester = Some(json!({"class_key": "tester|phb"}));
    send(&t.app, Method::PUT, &class, &t.ana, tester).await?;
    let body = json!({"level": 3, "abilities": [{"ability": "con", "score": 14}]});
    let (_, sheet) = patch(&t.ana, body).await?;
    assert_eq!(
        sheet["hit_points"],
        json!({"current": 32, "max": 32, "temporary": 0})
    );

    let steps = [
        (json!({"hit_points": {"type": "adjust", "data": -1}}), 31),
        (enter("31-6", 31), 25),
        (enter("+525", 25), 30),
        // The box still showed 25: the change applies to the latest value.
        (enter("25-40", 25), -10),
        (json!({"hit_points": {"type": "reset"}}), 32),
    ];
    for (body, expected) in steps {
        let (status, sheet) = patch(&t.gm, body.clone()).await?;
        assert_eq!(status, StatusCode::OK, "{body}: {sheet}");
        assert_eq!(sheet["hit_points"]["current"], expected, "{body}");
    }

    let temporary =
        |text: &str, shown: i32| json!({"temporary_hit_points": {"text": text, "shown": shown}});
    let (_, sheet) = patch(&t.ana, temporary("8", 0)).await?;
    assert_eq!(sheet["hit_points"]["temporary"], 8);
    for body in [temporary("8+2", 8), enter("5+32", 32), enter("x", 32)] {
        let (status, error) = patch(&t.ana, body.clone()).await?;
        assert_eq!(
            (status, code(&error)),
            (StatusCode::UNPROCESSABLE_ENTITY, "sheet_hit_points_invalid"),
            "{body}"
        );
    }
    let (status, _) = patch(&t.bia, enter("1", 32)).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (_, seen) = send(&t.app, Method::GET, &t.ana_sheet, &t.bia, None).await?;
    assert_eq!(
        seen["hit_points"],
        json!({"current": 32, "max": 32, "temporary": 8})
    );
    Ok(())
}

#[tokio::test]
async fn an_npcs_hit_points_stay_with_the_gm() -> TestResult {
    let t = table().await?;
    let documents = format!("/api/v1/campaigns/{}/documents", t.game);
    let npc = Some(json!({"title": "Lich", "sheet": "npc"}));
    let (_, npc) = send(&t.app, Method::POST, &documents, &t.gm, npc).await?;
    let path = format!("{documents}/{}", npc["id"].as_str().ok_or("no id")?);
    let reveal = Some(json!({"mode": "permanent"}));
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        reveal,
    )
    .await?;

    let sheet = format!("{path}/sheet");
    let (_, own) = send(&t.app, Method::GET, &sheet, &t.gm, None).await?;
    assert_eq!(own["hit_points"]["current"], 0);
    let (status, seen) = send(&t.app, Method::GET, &sheet, &t.ana, None).await?;
    assert_eq!(status, StatusCode::OK, "{seen}");
    assert_eq!(seen.get("hit_points"), None);
    assert_eq!(seen.get("death_saves"), None);
    Ok(())
}

#[tokio::test]
async fn death_saves_are_rolled_counted_and_cleared() -> TestResult {
    let t = table().await?;
    let rolls = format!("{}/rolls", t.ana_sheet);
    let check = json!({"check": {"type": "death_save"}});
    let (status, _) = send(&t.app, Method::POST, &rolls, &t.bia, Some(check.clone())).await?;
    assert_eq!(status, StatusCode::FORBIDDEN);

    let (mut successes, mut failures) = (0, 0);
    for _ in 0..4 {
        let (status, roll) =
            send(&t.app, Method::POST, &rolls, &t.ana, Some(check.clone())).await?;
        assert_eq!(status, StatusCode::OK, "{roll}");
        assert_eq!((&roll["sides"], &roll["modifier"]), (&json!(20), &json!(0)));
        match roll["dice"][0].as_i64().ok_or("die")? {
            20 => successes = 3,
            10..=19 => successes = 3.min(successes + 1),
            1 => failures = 3.min(failures + 2),
            _ => failures = 3.min(failures + 1),
        }
        let (_, sheet) = send(&t.app, Method::GET, &t.ana_sheet, &t.bia, None).await?;
        assert_eq!(
            sheet["death_saves"],
            json!({"successes": successes, "failures": failures})
        );
    }
    let chat = format!("/api/v1/campaigns/{}/chat", t.game);
    let (_, chat) = send(&t.app, Method::GET, &chat, &t.bia, None).await?;
    assert_eq!(chat["entries"].as_array().map(Vec::len), Some(4));

    // By hand, one count at a time; then healing clears both.
    let cases = [
        (
            json!({"death_saves": {"successes": 1}}),
            json!([1, failures]),
        ),
        (json!({"death_saves": {"failures": 2}}), json!([1, 2])),
        (
            json!({"hit_points": {"type": "adjust", "data": -4}}),
            json!([1, 2]),
        ),
        (
            json!({"hit_points": {"type": "adjust", "data": 5}}),
            json!([0, 0]),
        ),
    ];
    for (body, expected) in cases {
        let (_, sheet) = send(
            &t.app,
            Method::PATCH,
            &t.ana_sheet,
            &t.ana,
            Some(body.clone()),
        )
        .await?;
        let saves = &sheet["death_saves"];
        assert_eq!(
            json!([saves["successes"], saves["failures"]]),
            expected,
            "{body}"
        );
    }
    let body = Some(json!({"death_saves": {"failures": 4}}));
    let (_, error) = send(&t.app, Method::PATCH, &t.ana_sheet, &t.ana, body).await?;
    assert_eq!(code(&error), "sheet_value_invalid");
    Ok(())
}
