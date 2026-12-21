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
    _dir: tempfile::TempDir,
}

/// A game with two players, Ana and Bia, each with the PC document registration made.
async fn table() -> Res<Table> {
    let dir = tempfile::tempdir()?;
    let (app, _db, gm) = common::app_with_admin(dir.path()).await?;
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
