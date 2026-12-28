//! Documents, reveals, images and their live events, end to end (docs/TODO.md §8).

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

/// A real image of that size.
fn picture(width: u32, height: u32, format: image::ImageFormat) -> Res<Vec<u8>> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(width, height).write_to(&mut bytes, format)?;
    Ok(bytes.into_inner())
}

fn png(width: u32, height: u32) -> Res<Vec<u8>> {
    picture(width, height, image::ImageFormat::Png)
}

enum Payload {
    None,
    Json(Value),
    Raw(Vec<u8>),
}

struct Reply {
    status: StatusCode,
    json: Value,
    content_type: Option<String>,
}

async fn send(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
    payload: Payload,
) -> Res<Reply> {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {token}"));
    let request = match payload {
        Payload::None => request.body(Body::empty())?,
        Payload::Json(value) => request
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(value.to_string()))?,
        Payload::Raw(bytes) => request
            .header(header::CONTENT_TYPE, "application/octet-stream")
            .body(Body::from(bytes))?,
    };
    let response = app.clone().oneshot(request).await?;
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = response.into_body().collect().await?.to_bytes();
    let json = if content_type.as_deref() == Some("application/json") && !bytes.is_empty() {
        serde_json::from_slice(&bytes)?
    } else {
        Value::Null
    };
    Ok(Reply {
        status,
        json,
        content_type,
    })
}

fn code(reply: &Reply) -> &str {
    reply.json["error"]["code"].as_str().unwrap_or("")
}

struct Table {
    app: Router,
    gm: String,
    game: String,
    ana: String,
    ana_id: String,
    bia: String,
    bia_id: String,
    _dir: tempfile::TempDir,
}

/// A game with two registered players.
async fn table() -> Res<Table> {
    let dir = tempfile::tempdir()?;
    let (app, _db, gm) = common::app_with_admin(dir.path()).await?;
    let game = send(
        &app,
        Method::POST,
        "/api/v1/campaigns",
        &gm,
        Payload::Json(json!({"name": "Mesa"})),
    )
    .await?;
    let game = game.json["id"].as_str().ok_or("no game")?.to_owned();
    let invite = send(
        &app,
        Method::POST,
        &format!("/api/v1/campaigns/{game}/invites"),
        &gm,
        Payload::Json(json!({"uses": 2, "expires_in": "1h"})),
    )
    .await?;
    let token = invite.json["token"].as_str().ok_or("no invite")?.to_owned();
    let mut sessions = Vec::new();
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
        sessions.push((
            session["token"].as_str().ok_or("no token")?.to_owned(),
            session["user"]["id"].as_str().ok_or("no id")?.to_owned(),
        ));
    }
    let [(ana, ana_id), (bia, bia_id)]: [(String, String); 2] =
        sessions.try_into().map_err(|_| "two sessions")?;
    Ok(Table {
        app,
        gm,
        game,
        ana,
        ana_id,
        bia,
        bia_id,
        _dir: dir,
    })
}

impl Table {
    fn docs(&self) -> String {
        format!("/api/v1/campaigns/{}/documents", self.game)
    }

    async fn titles(&self, token: &str) -> Res<Vec<String>> {
        let reply = send(&self.app, Method::GET, &self.docs(), token, Payload::None).await?;
        Ok(reply.json["documents"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|d| d["title"].as_str().map(str::to_owned))
            .collect())
    }

    async fn create(&self, token: &str, body: Value) -> Res<Reply> {
        send(
            &self.app,
            Method::POST,
            &self.docs(),
            token,
            Payload::Json(body),
        )
        .await
    }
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

#[tokio::test]
async fn pc_documents_and_permissions() -> TestResult {
    let t = table().await?;

    // Registration created a PC document per player; PCs are visible to everyone.
    assert_eq!(t.titles(&t.bia).await?, ["ana", "bia"]);
    let list = send(&t.app, Method::GET, &t.docs(), &t.gm, Payload::None).await?;
    let ana_doc = list.json["documents"][0].clone();
    assert_eq!(ana_doc["sheet"], "pc");
    assert_eq!(
        ana_doc["visibility"]["type"], "everyone",
        "PCs are always visible"
    );
    assert_eq!(ana_doc["owner_id"], json!(t.ana_id));
    let ana_path = format!("{}/{}", t.docs(), ana_doc["id"].as_str().ok_or("id")?);

    // Bia can read Ana's PC but not edit it; Ana edits hers (not the GM notes).
    let read = send(&t.app, Method::GET, &ana_path, &t.bia, Payload::None).await?;
    assert_eq!(
        (read.status, read.json["gm_notes"].clone()),
        (StatusCode::OK, Value::Null)
    );
    let edit = json!({"version": 1, "title": "Ana, a Ladina"});
    let refused = send(
        &t.app,
        Method::PATCH,
        &ana_path,
        &t.bia,
        Payload::Json(edit.clone()),
    )
    .await?;
    assert_eq!(
        (refused.status, code(&refused)),
        (StatusCode::FORBIDDEN, "forbidden")
    );
    let edited = send(
        &t.app,
        Method::PATCH,
        &ana_path,
        &t.ana,
        Payload::Json(edit),
    )
    .await?;
    assert_eq!(
        (edited.status, edited.json["version"].clone()),
        (StatusCode::OK, json!(2))
    );
    let notes = json!({"version": 2, "gm_notes": "segredo"});
    let refused = send(
        &t.app,
        Method::PATCH,
        &ana_path,
        &t.ana,
        Payload::Json(notes),
    )
    .await?;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    // The sheet follows the document's title.
    let actors = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/actors", t.game),
        &t.gm,
        Payload::None,
    )
    .await?;
    assert_eq!(actors.json["actors"][0]["name"], "Ana, a Ladina");

    // Stale versions are refused.
    let stale = send(
        &t.app,
        Method::PATCH,
        &ana_path,
        &t.gm,
        Payload::Json(json!({"version": 1, "description": "x"})),
    )
    .await?;
    assert_eq!(
        (stale.status, code(&stale)),
        (StatusCode::CONFLICT, "document_version_conflict")
    );

    // Players can't create documents until the GM allows it (default: no).
    let refused = t.create(&t.ana, json!({"title": "Diário"})).await?;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let game_path = format!("/api/v1/campaigns/{}", t.game);
    let bad = send(
        &t.app,
        Method::PATCH,
        &game_path,
        &t.gm,
        Payload::Json(json!({"temporary_reveal_seconds": 45})),
    )
    .await?;
    assert_eq!(
        (bad.status, code(&bad)),
        (
            StatusCode::UNPROCESSABLE_ENTITY,
            "campaign_reveal_seconds_invalid"
        )
    );
    let settings = send(
        &t.app,
        Method::PATCH,
        &game_path,
        &t.gm,
        Payload::Json(
            json!({"players_can_create_documents": true, "temporary_reveal_seconds": 10}),
        ),
    )
    .await?;
    assert_eq!(settings.json["players_can_create_documents"], true);
    assert_eq!(settings.json["temporary_reveal_seconds"], 10);
    let diary = t
        .create(&t.ana, json!({"title": "Diário", "description": "# Dia 1"}))
        .await?;
    assert_eq!(diary.status, StatusCode::CREATED);
    assert_eq!(
        (diary.json["sheet"].clone(), diary.json["owner_id"].clone()),
        (Value::Null, json!(t.ana_id))
    );
    let with_notes = t
        .create(&t.ana, json!({"title": "X", "gm_notes": "y"}))
        .await?;
    assert_eq!(with_notes.status, StatusCode::FORBIDDEN);

    // Ana's handout is hers alone until revealed; the GM sees everything.
    assert_eq!(t.titles(&t.bia).await?, ["Ana, a Ladina", "bia"]);
    assert_eq!(t.titles(&t.gm).await?, ["Ana, a Ladina", "bia", "Diário"]);

    // Owners delete their handouts; their PC only when the game allows it; others never.
    let diary_path = format!("{}/{}", t.docs(), diary.json["id"].as_str().ok_or("id")?);
    assert_eq!(
        send(&t.app, Method::DELETE, &diary_path, &t.ana, Payload::None)
            .await?
            .status,
        StatusCode::NO_CONTENT
    );
    let status = |token: &str, path: &str| {
        let (app, token, path) = (t.app.clone(), token.to_owned(), path.to_owned());
        async move {
            send(&app, Method::DELETE, &path, &token, Payload::None)
                .await
                .map(|r| r.status)
        }
    };
    assert_eq!(status(&t.bia, &ana_path).await?, StatusCode::FORBIDDEN);
    // Deleting your own PC is off until the GM allows it (Players setting, default no).
    assert_eq!(status(&t.ana, &ana_path).await?, StatusCode::FORBIDDEN);
    let allowed = send(
        &t.app,
        Method::PATCH,
        &game_path,
        &t.gm,
        Payload::Json(json!({"players_can_delete_sheets": true})),
    )
    .await?;
    assert_eq!(allowed.json["players_can_delete_sheets"], true);
    assert_eq!(status(&t.ana, &ana_path).await?, StatusCode::NO_CONTENT);
    // The GM deletes anyone's PC.
    let list = send(&t.app, Method::GET, &t.docs(), &t.gm, Payload::None).await?;
    let bia_doc = list.json["documents"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["title"] == "bia")
        .ok_or("bia's PC")?;
    let bia_path = format!("{}/{}", t.docs(), bia_doc["id"].as_str().ok_or("id")?);
    assert_eq!(status(&t.gm, &bia_path).await?, StatusCode::NO_CONTENT);
    let actors = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/actors", t.game),
        &t.gm,
        Payload::None,
    )
    .await?;
    assert_eq!(
        actors.json["actors"].as_array().map(Vec::len),
        Some(0),
        "sheets go too"
    );
    Ok(())
}

#[tokio::test]
async fn reveals_decide_who_sees_a_handout() -> TestResult {
    let t = table().await?;
    let letter = t
        .create(
            &t.gm,
            json!({"title": "Carta", "description": "Venha só.", "gm_notes": "É uma armadilha"}),
        )
        .await?;
    assert_eq!(letter.json["visibility"]["type"], "hidden");
    let path = format!("{}/{}", t.docs(), letter.json["id"].as_str().ok_or("id")?);

    // Hidden: players can't list or open it.
    assert!(!t.titles(&t.ana).await?.contains(&"Carta".to_owned()));
    let hidden = send(&t.app, Method::GET, &path, &t.ana, Payload::None).await?;
    assert_eq!(
        (hidden.status, code(&hidden)),
        (StatusCode::NOT_FOUND, "document_not_found")
    );
    let edit = send(
        &t.app,
        Method::PATCH,
        &path,
        &t.ana,
        Payload::Json(json!({"version": 1, "title": "x"})),
    )
    .await?;
    assert_eq!(edit.status, StatusCode::NOT_FOUND, "no hint that it exists");

    // A temporary reveal doesn't make it visible afterwards.
    let temp = send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "temporary"})),
    )
    .await?;
    assert_eq!(temp.status, StatusCode::OK);
    assert_eq!(
        send(&t.app, Method::GET, &path, &t.ana, Payload::None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );

    // Revealed to Bia only.
    let bad = send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "permanent", "user_ids": ["nobody"]})),
    )
    .await?;
    assert_eq!(
        (bad.status, code(&bad)),
        (StatusCode::UNPROCESSABLE_ENTITY, "reveal_targets_invalid")
    );
    let to_bia = send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "permanent", "user_ids": [t.bia_id]})),
    )
    .await?;
    assert_eq!(
        to_bia.json["visibility"],
        json!({"type": "players", "data": {"user_ids": [t.bia_id]}})
    );
    let seen = send(&t.app, Method::GET, &path, &t.bia, Payload::None).await?;
    assert_eq!(seen.status, StatusCode::OK);
    assert_eq!(
        seen.json["gm_notes"],
        Value::Null,
        "GM notes never reach players"
    );
    assert_eq!(
        seen.json["visibility"]["type"], "hidden",
        "players don't see reveal targets"
    );
    assert_eq!(
        send(&t.app, Method::GET, &path, &t.ana, Payload::None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );

    // Revealed to everyone, then hidden again.
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "permanent"})),
    )
    .await?;
    assert_eq!(
        send(&t.app, Method::GET, &path, &t.ana, Payload::None)
            .await?
            .status,
        StatusCode::OK
    );
    let hidden = send(
        &t.app,
        Method::POST,
        &format!("{path}/hide"),
        &t.gm,
        Payload::None,
    )
    .await?;
    assert_eq!(hidden.json["visibility"]["type"], "hidden");
    assert_eq!(
        send(&t.app, Method::GET, &path, &t.bia, Payload::None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );

    // Only the GM reveals.
    let refused = send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.ana,
        Payload::Json(json!({"mode": "permanent"})),
    )
    .await?;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    Ok(())
}

#[tokio::test]
async fn images_follow_document_visibility() -> TestResult {
    let t = table().await?;
    let assets = format!("/api/v1/campaigns/{}/assets", t.game);

    let svg = send(
        &t.app,
        Method::POST,
        &assets,
        &t.gm,
        Payload::Raw(b"<svg onload=alert(1)>".to_vec()),
    )
    .await?;
    assert_eq!(
        (svg.status, code(&svg)),
        (StatusCode::UNSUPPORTED_MEDIA_TYPE, "asset_type_unsupported")
    );
    let upload = send(
        &t.app,
        Method::POST,
        &assets,
        &t.gm,
        Payload::Raw(png(8, 8)?),
    )
    .await?;
    assert_eq!(
        (upload.status, upload.json["content_type"].clone()),
        (StatusCode::CREATED, json!("image/png"))
    );
    let asset = upload.json["id"].as_str().ok_or("id")?.to_owned();
    let image = format!("/api/v1/assets/{asset}");

    let map = t
        .create(&t.gm, json!({"title": "Mapa", "image_asset_id": asset}))
        .await?;
    let path = format!("{}/{}", t.docs(), map.json["id"].as_str().ok_or("id")?);
    // The GM reads it; a player can't while the document is hidden.
    let gm_read = send(&t.app, Method::GET, &image, &t.gm, Payload::None).await?;
    assert_eq!(
        (gm_read.status, gm_read.content_type.as_deref()),
        (StatusCode::OK, Some("image/png"))
    );
    let refused = send(&t.app, Method::GET, &image, &t.ana, Payload::None).await?;
    assert_eq!(
        (refused.status, code(&refused)),
        (StatusCode::NOT_FOUND, "asset_not_found")
    );

    // A temporary reveal opens it for a while; a permanent one for good.
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "temporary", "user_ids": [t.ana_id]})),
    )
    .await?;
    assert_eq!(
        send(&t.app, Method::GET, &image, &t.ana, Payload::None)
            .await?
            .status,
        StatusCode::OK
    );
    assert_eq!(
        send(&t.app, Method::GET, &image, &t.bia, Payload::None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "permanent"})),
    )
    .await?;
    assert_eq!(
        send(&t.app, Method::GET, &image, &t.bia, Payload::None)
            .await?
            .status,
        StatusCode::OK
    );

    // A player's own upload is theirs to read; images can't cross games.
    let sheet = t.sheet_of(&t.ana_id).await?;
    let own = send(
        &t.app,
        Method::POST,
        &format!("{assets}?document_id={sheet}"),
        &t.ana,
        Payload::Raw(png(8, 8)?),
    )
    .await?;
    let own_path = format!("/api/v1/assets/{}", own.json["id"].as_str().ok_or("id")?);
    assert_eq!(
        send(&t.app, Method::GET, &own_path, &t.ana, Payload::None)
            .await?
            .status,
        StatusCode::OK
    );
    assert_eq!(
        send(&t.app, Method::GET, &own_path, &t.bia, Payload::None)
            .await?
            .status,
        StatusCode::NOT_FOUND
    );
    let other = send(
        &t.app,
        Method::POST,
        "/api/v1/campaigns",
        &t.gm,
        Payload::Json(json!({"name": "Outra"})),
    )
    .await?;
    let other_docs = format!(
        "/api/v1/campaigns/{}/documents",
        other.json["id"].as_str().ok_or("id")?
    );
    let cross = send(
        &t.app,
        Method::POST,
        &other_docs,
        &t.gm,
        Payload::Json(json!({"title": "X", "image_asset_id": asset})),
    )
    .await?;
    assert_eq!(
        (cross.status, code(&cross)),
        (StatusCode::NOT_FOUND, "asset_not_found")
    );
    Ok(())
}

#[tokio::test]
async fn live_events_follow_reveals() -> TestResult {
    let t = table().await?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server = t.app.clone();
    tokio::spawn(async move { axum::serve(listener, server).await });

    let (mut ana, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/v1/ws")).await?;
    let hello = json!({"type": "hello", "data": {"token": t.ana, "campaign_id": t.game}});
    ana.send(Message::text(hello.to_string())).await?;
    assert_eq!(next_frame(&mut ana).await?["type"], "welcome");

    // Created hidden: Ana hears nothing about it. The next thing she gets is the popup.
    let letter = t
        .create(&t.gm, json!({"title": "Carta", "gm_notes": "segredo"}))
        .await?;
    let path = format!("{}/{}", t.docs(), letter.json["id"].as_str().ok_or("id")?);
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "temporary"})),
    )
    .await?;
    let removed = next_frame(&mut ana).await?; // the create's change event, re-projected for Ana
    assert_eq!(removed["type"], "document_removed");
    let popup = next_frame(&mut ana).await?;
    assert_eq!(popup["type"], "document_popup");
    assert_eq!(popup["data"]["seconds"], 30);
    assert_eq!(popup["data"]["document"]["title"], "Carta");
    assert_eq!(popup["data"]["document"]["gm_notes"], Value::Null);

    // Permanent: the document arrives in her list, then pops up without a timer.
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "permanent"})),
    )
    .await?;
    let changed = next_frame(&mut ana).await?;
    assert_eq!(
        (
            changed["type"].clone(),
            changed["data"]["document"]["title"].clone()
        ),
        (json!("document_changed"), json!("Carta"))
    );
    let popup = next_frame(&mut ana).await?;
    assert_eq!(
        (popup["type"].clone(), popup["data"]["seconds"].clone()),
        (json!("document_popup"), Value::Null)
    );

    // Hidden again: it leaves her list. Settings changes reach her too.
    send(
        &t.app,
        Method::POST,
        &format!("{path}/hide"),
        &t.gm,
        Payload::None,
    )
    .await?;
    assert_eq!(next_frame(&mut ana).await?["type"], "document_removed");
    send(
        &t.app,
        Method::PATCH,
        &format!("/api/v1/campaigns/{}", t.game),
        &t.gm,
        Payload::Json(json!({"players_can_create_documents": true})),
    )
    .await?;
    let campaign = next_frame(&mut ana).await?;
    assert_eq!(campaign["type"], "campaign_changed");
    assert_eq!(
        campaign["data"]["campaign"]["players_can_create_documents"],
        true
    );
    Ok(())
}

#[tokio::test]
async fn creating_sheets_and_the_creation_lock() -> TestResult {
    let t = table().await?;

    // The GM creates documents with an empty sheet of either kind, and holds them.
    let npc = t
        .create(&t.gm, json!({"title": "Strahd", "sheet": "npc"}))
        .await?;
    assert_eq!(npc.status, StatusCode::CREATED);
    assert_eq!(npc.json["sheet"], "npc");
    assert!(npc.json["actor_id"].is_string());
    let pc = t
        .create(&t.gm, json!({"title": "Jarlaxle", "sheet": "pc"}))
        .await?;
    assert_eq!(pc.json["sheet"], "pc");
    let actors = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/actors", t.game),
        &t.gm,
        Payload::None,
    )
    .await?;
    assert_eq!(
        actors.json["actors"].as_array().map(Vec::len),
        Some(4),
        "2 players + 2"
    );
    // NPC sheets stay hidden from players; PC sheets are visible to everyone.
    let seen = t.titles(&t.ana).await?;
    assert!(seen.contains(&"Jarlaxle".to_owned()) && !seen.contains(&"Strahd".to_owned()));

    // Players: a clear code while creation is off, and sheets are the GM's.
    let locked = t.create(&t.ana, json!({"title": "Diário"})).await?;
    assert_eq!(
        (locked.status, code(&locked)),
        (StatusCode::FORBIDDEN, "document_creation_disabled")
    );
    send(
        &t.app,
        Method::PATCH,
        &format!("/api/v1/campaigns/{}", t.game),
        &t.gm,
        Payload::Json(json!({"players_can_create_documents": true})),
    )
    .await?;
    let sheet = t
        .create(&t.ana, json!({"title": "Familiar", "sheet": "npc"}))
        .await?;
    assert_eq!(
        (sheet.status, code(&sheet)),
        (StatusCode::FORBIDDEN, "document_sheet_gm_only")
    );
    assert_eq!(
        t.create(&t.ana, json!({"title": "Diário"})).await?.status,
        StatusCode::CREATED
    );
    Ok(())
}

#[tokio::test]
async fn archiving_moves_documents_aside() -> TestResult {
    let t = table().await?;
    let letter = t.create(&t.gm, json!({"title": "Carta"})).await?;
    let path = format!("{}/{}", t.docs(), letter.json["id"].as_str().ok_or("id")?);
    let post = |token: &str, action: &str| {
        let (app, token, url) = (t.app.clone(), token.to_owned(), format!("{path}/{action}"));
        async move { send(&app, Method::POST, &url, &token, Payload::None).await }
    };

    // Hidden from Ana: she can't even find it to archive.
    assert_eq!(post(&t.ana, "archive").await?.status, StatusCode::NOT_FOUND);

    // The GM archives it; the version doesn't move, so an edit in progress still saves.
    let archived = post(&t.gm, "archive").await?;
    assert_eq!(
        (
            archived.json["archived"].clone(),
            archived.json["version"].clone()
        ),
        (json!(true), json!(1))
    );
    let edit = send(
        &t.app,
        Method::PATCH,
        &path,
        &t.gm,
        Payload::Json(json!({"version": 1, "description": "x"})),
    )
    .await?;
    assert_eq!(edit.status, StatusCode::OK);
    let list = send(&t.app, Method::GET, &t.docs(), &t.gm, Payload::None).await?;
    let entry = list.json["documents"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["title"] == "Carta")
        .ok_or("listed")?;
    assert_eq!(entry["archived"], true);

    // Revealed to Ana, it's still the GM's to archive, not hers.
    send(
        &t.app,
        Method::POST,
        &format!("{path}/reveal"),
        &t.gm,
        Payload::Json(json!({"mode": "permanent"})),
    )
    .await?;
    let refused = post(&t.ana, "unarchive").await?;
    assert_eq!(
        (refused.status, code(&refused)),
        (StatusCode::FORBIDDEN, "forbidden")
    );
    assert_eq!(post(&t.gm, "unarchive").await?.json["archived"], false);

    // Owners archive their own documents (Ana's PC).
    let mine = send(&t.app, Method::GET, &t.docs(), &t.ana, Payload::None).await?;
    let pc = mine.json["documents"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|d| d["owner_id"] == json!(t.ana_id))
        .ok_or("Ana's PC")?;
    let pc_path = format!("{}/{}/archive", t.docs(), pc["id"].as_str().ok_or("id")?);
    let own = send(&t.app, Method::POST, &pc_path, &t.ana, Payload::None).await?;
    assert_eq!(
        (own.status, own.json["archived"].clone()),
        (StatusCode::OK, json!(true))
    );
    Ok(())
}

#[tokio::test]
async fn assigning_changes_who_holds_a_document() -> TestResult {
    let t = table().await?;
    let wolf = t
        .create(&t.gm, json!({"title": "Lobo", "sheet": "npc"}))
        .await?;
    let path = format!("{}/{}", t.docs(), wolf.json["id"].as_str().ok_or("id")?);
    let assign = async |token: &str, body: Value| {
        send(
            &t.app,
            Method::POST,
            &format!("{path}/assign"),
            token,
            Payload::Json(body),
        )
        .await
    };
    let has_wolf = async |token: &str| -> Res<bool> {
        Ok(t.titles(token).await?.contains(&"Lobo".to_owned()))
    };
    let edit = json!({"version": 1, "description": "Fiel."});

    // The GM's NPC: Ana neither sees nor edits it, and can't take it herself.
    assert!(!has_wolf(&t.ana).await?);
    let refused = assign(&t.ana, json!({"user_id": t.ana_id})).await?;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);

    // Given to Ana: hers to see and edit (sheet included), still hidden from Bia.
    let given = assign(&t.gm, json!({"user_id": t.ana_id})).await?;
    assert_eq!(given.status, StatusCode::OK);
    assert_eq!(given.json["owner_id"], json!(t.ana_id));
    assert_eq!(given.json["owner_name"], "ana");
    assert_eq!(given.json["version"], 1);
    assert!(has_wolf(&t.ana).await?);
    assert!(!has_wolf(&t.bia).await?);
    let sheet = send(
        &t.app,
        Method::GET,
        &format!("{path}/sheet"),
        &t.ana,
        Payload::None,
    )
    .await?;
    assert_eq!(sheet.status, StatusCode::OK);
    assert_eq!(sheet.json["can_edit"], true);
    let actors = send(
        &t.app,
        Method::GET,
        &format!("/api/v1/campaigns/{}/actors", t.game),
        &t.gm,
        Payload::None,
    )
    .await?;
    let holder = actors.json["actors"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| a["name"] == "Lobo")
        .ok_or("no actor")?;
    assert_eq!(holder["owner_id"], json!(t.ana_id));
    let edited = send(
        &t.app,
        Method::PATCH,
        &path,
        &t.ana,
        Payload::Json(edit.clone()),
    )
    .await?;
    assert_eq!(edited.status, StatusCode::OK);

    // On to Bia, then back to the GM: whoever loses it loses access.
    assign(&t.gm, json!({"user_id": t.bia_id})).await?;
    assert!(!has_wolf(&t.ana).await?);
    assert!(has_wolf(&t.bia).await?);
    let edited = send(&t.app, Method::PATCH, &path, &t.ana, Payload::Json(edit)).await?;
    assert_eq!(edited.status, StatusCode::NOT_FOUND);
    let back = assign(&t.gm, json!({})).await?;
    assert_eq!(back.status, StatusCode::OK);
    assert!(!has_wolf(&t.bia).await?);
    Ok(())
}

#[tokio::test]
async fn documents_are_assigned_only_to_players_of_the_game() -> TestResult {
    let t = table().await?;
    let letter = t.create(&t.gm, json!({"title": "Carta"})).await?;
    let id = letter.json["id"].as_str().ok_or("id")?;
    let gm_id = letter.json["owner_id"].as_str().ok_or("owner")?;

    // A player of another game.
    let other = send(
        &t.app,
        Method::POST,
        "/api/v1/campaigns",
        &t.gm,
        Payload::Json(json!({"name": "Outra"})),
    )
    .await?;
    let other = other.json["id"].as_str().ok_or("no game")?;
    let invite = send(
        &t.app,
        Method::POST,
        &format!("/api/v1/campaigns/{other}/invites"),
        &t.gm,
        Payload::Json(json!({"uses": 1, "expires_in": "1h"})),
    )
    .await?;
    let invite = invite.json["token"].as_str().ok_or("no invite")?;
    let outsider = send(
        &t.app,
        Method::POST,
        &format!("/api/v1/invites/{invite}/register"),
        "",
        Payload::Json(
            json!({"username": "caio", "display_name": "caio", "password": "password-1"}),
        ),
    )
    .await?;
    let outsider = outsider.json["user"]["id"].as_str().ok_or("no id")?;

    for user_id in ["nobody", outsider, gm_id] {
        let reply = send(
            &t.app,
            Method::POST,
            &format!("{}/{id}/assign", t.docs()),
            &t.gm,
            Payload::Json(json!({"user_id": user_id})),
        )
        .await?;
        assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY, "{user_id}");
        assert_eq!(code(&reply), "document_assignee_invalid");
    }
    let missing = send(
        &t.app,
        Method::POST,
        &format!("{}/nope/assign", t.docs()),
        &t.gm,
        Payload::Json(json!({"user_id": t.ana_id})),
    )
    .await?;
    assert_eq!(missing.status, StatusCode::NOT_FOUND);

    // The list to choose from: this game's players, for the GM only.
    let players = format!("/api/v1/campaigns/{}/players", t.game);
    let list = send(&t.app, Method::GET, &players, &t.gm, Payload::None).await?;
    assert_eq!(
        list.json,
        json!({"players": [
            {"id": t.ana_id, "display_name": "ana"},
            {"id": t.bia_id, "display_name": "bia"},
        ]})
    );
    let refused = send(&t.app, Method::GET, &players, &t.ana, Payload::None).await?;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    Ok(())
}

#[tokio::test]
async fn assigning_reaches_players_live() -> TestResult {
    let t = table().await?;
    let wolf = t
        .create(&t.gm, json!({"title": "Lobo", "sheet": "npc"}))
        .await?;
    let id = wolf.json["id"].as_str().ok_or("id")?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server = t.app.clone();
    tokio::spawn(async move { axum::serve(listener, server).await });
    let (mut ana, _) = tokio_tungstenite::connect_async(format!("ws://{addr}/api/v1/ws")).await?;
    let hello = json!({"type": "hello", "data": {"token": t.ana, "campaign_id": t.game}});
    ana.send(Message::text(hello.to_string())).await?;
    assert_eq!(next_frame(&mut ana).await?["type"], "welcome");
    let assign = async |body: Value| {
        send(
            &t.app,
            Method::POST,
            &format!("{}/{id}/assign", t.docs()),
            &t.gm,
            Payload::Json(body),
        )
        .await
    };

    assign(json!({"user_id": t.ana_id})).await?;
    let arrived = next_frame(&mut ana).await?;
    assert_eq!(arrived["type"], "document_changed");
    assert_eq!(arrived["data"]["document"]["owner_id"], json!(t.ana_id));
    assert_eq!(next_frame(&mut ana).await?["type"], "sheet_changed");

    // Taken back: it leaves her list, and nothing more is said about its sheet.
    assign(json!({})).await?;
    let gone = next_frame(&mut ana).await?;
    assert_eq!(gone["type"], "document_removed");
    assert_eq!(gone["data"]["document_id"], json!(id));
    t.create(&t.gm, json!({"title": "Outro"})).await?;
    let next = next_frame(&mut ana).await?;
    assert_eq!(next["type"], "document_removed");
    assert_ne!(next["data"]["document_id"], json!(id));
    Ok(())
}

impl Table {
    /// The document of a player's character sheet.
    async fn sheet_of(&self, user_id: &str) -> Res<String> {
        let list = send(
            &self.app,
            Method::GET,
            &self.docs(),
            &self.gm,
            Payload::None,
        )
        .await?;
        let documents = list.json["documents"].as_array().ok_or("documents")?;
        let sheet = documents
            .iter()
            .find(|d| d["owner_id"] == user_id && d["sheet"] == "pc")
            .ok_or("no sheet")?;
        Ok(sheet["id"].as_str().ok_or("id")?.to_owned())
    }

    async fn upload(&self, token: &str, query: &str, bytes: Vec<u8>) -> Res<Reply> {
        let path = format!("/api/v1/campaigns/{}/assets{query}", self.game);
        send(&self.app, Method::POST, &path, token, Payload::Raw(bytes)).await
    }

    async fn library(&self, token: &str) -> Res<Vec<Value>> {
        let path = format!("/api/v1/campaigns/{}/assets", self.game);
        let list = send(&self.app, Method::GET, &path, token, Payload::None).await?;
        Ok(list.json["assets"].as_array().ok_or("assets")?.clone())
    }
}

#[tokio::test]
async fn library_holds_the_gms_images_with_thumbnails() -> TestResult {
    let t = table().await?;
    let map = t
        .upload(&t.gm, "?name=Vila%20velha.jpg", {
            picture(600, 300, image::ImageFormat::Jpeg)?
        })
        .await?;
    assert_eq!(map.status, StatusCode::CREATED);
    assert_eq!(
        (&map.json["name"], &map.json["width"], &map.json["height"]),
        (&json!("Vila velha.jpg"), &json!(600), &json!(300))
    );
    // An image for a document stays out of the library.
    let sheet = t.sheet_of(&t.ana_id).await?;
    let token = t
        .upload(&t.gm, &format!("?document_id={sheet}"), png(8, 8)?)
        .await?;
    assert_eq!(token.status, StatusCode::CREATED);
    assert_eq!(t.library(&t.gm).await?, std::slice::from_ref(&map.json));
    assert!(t.library(&t.ana).await?.is_empty());

    let id = map.json["id"].as_str().ok_or("id")?;
    let small = format!("/api/v1/assets/{id}/thumbnail");
    let request = Request::builder()
        .uri(&small)
        .header(header::AUTHORIZATION, format!("Bearer {}", t.gm))
        .body(Body::empty())?;
    let bytes = t.app.clone().oneshot(request).await?.into_body();
    let thumbnail = image::load_from_memory(&bytes.collect().await?.to_bytes())?;
    assert_eq!((thumbnail.width(), thumbnail.height()), (256, 128));
    let hidden = send(&t.app, Method::GET, &small, &t.ana, Payload::None).await?;
    assert_eq!(hidden.status, StatusCode::NOT_FOUND);

    // Deleting: the GM only, and not while a document uses it.
    let path = format!("/api/v1/campaigns/{}/assets/{id}", t.game);
    let refused = send(&t.app, Method::DELETE, &path, &t.ana, Payload::None).await?;
    assert_eq!(refused.status, StatusCode::FORBIDDEN);
    let document = t
        .create(&t.gm, json!({"title": "Mapa", "image_asset_id": id}))
        .await?;
    let used = send(&t.app, Method::DELETE, &path, &t.gm, Payload::None).await?;
    assert_eq!(
        (used.status, code(&used)),
        (StatusCode::CONFLICT, "asset_in_use")
    );
    let document = format!("{}/{}", t.docs(), document.json["id"].as_str().ok_or("id")?);
    send(&t.app, Method::DELETE, &document, &t.gm, Payload::None).await?;
    let deleted = send(&t.app, Method::DELETE, &path, &t.gm, Payload::None).await?;
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);
    assert!(t.library(&t.gm).await?.is_empty());
    let left: Vec<String> = std::fs::read_dir(t._dir.path().join("assets"))?
        .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<_, std::io::Error>>()?;
    assert_eq!(left, [token.json["id"].as_str().ok_or("id")?]);
    Ok(())
}

#[tokio::test]
async fn players_upload_only_for_their_own_documents() -> TestResult {
    let t = table().await?;
    let (own, other) = (t.sheet_of(&t.ana_id).await?, t.sheet_of(&t.bia_id).await?);
    let secret = t.create(&t.gm, json!({"title": "Segredo"})).await?;
    let secret = secret.json["id"].as_str().ok_or("id")?.to_owned();
    for (query, status) in [
        (String::new(), StatusCode::FORBIDDEN),
        (format!("?document_id={other}"), StatusCode::FORBIDDEN),
        (format!("?document_id={secret}"), StatusCode::NOT_FOUND),
        (format!("?document_id={own}"), StatusCode::CREATED),
    ] {
        let reply = t.upload(&t.ana, &query, png(8, 8)?).await?;
        assert_eq!(reply.status, status, "{query}: {}", reply.json);
    }

    // Attaching someone else's image would let her see it.
    let map = t.upload(&t.gm, "?name=mapa.png", png(8, 8)?).await?;
    let stolen = send(
        &t.app,
        Method::PATCH,
        &format!("{}/{own}", t.docs()),
        &t.ana,
        Payload::Json(json!({"version": 1, "image_asset_id": map.json["id"]})),
    )
    .await?;
    assert_eq!(
        (stolen.status, code(&stolen)),
        (StatusCode::NOT_FOUND, "asset_not_found")
    );
    Ok(())
}

#[tokio::test]
async fn image_limits_depend_on_who_uploads_and_for_what() -> TestResult {
    let t = table().await?;
    let own = format!("?document_id={}", t.sheet_of(&t.ana_id).await?);
    for (token, query, bytes, expected) in [
        (&t.gm, "", png(8192, 1)?, ""),
        (&t.gm, "", png(1, 8193)?, "asset_dimensions_too_large"),
        (&t.ana, own.as_str(), png(4096, 1)?, ""),
        (&t.ana, &own, png(4097, 1)?, "asset_dimensions_too_large"),
        // 10 MB for a document, 50 MB for the library (where this isn't an image).
        (&t.gm, &own, vec![0; 10_000_001], "asset_too_large"),
        (&t.gm, "", vec![0; 10_000_001], "asset_type_unsupported"),
        (&t.gm, "", vec![0; 50_000_001], "asset_too_large"),
    ] {
        let size = bytes.len();
        let reply = t.upload(token, query, bytes).await?;
        assert_eq!(code(&reply), expected, "{size} bytes to {query:?}");
    }
    // The header alone isn't enough for the library: the image must be whole.
    let mut cut = png(64, 64)?;
    cut.truncate(40);
    let reply = t.upload(&t.gm, "", cut).await?;
    assert_eq!(code(&reply), "asset_type_unsupported");
    Ok(())
}
