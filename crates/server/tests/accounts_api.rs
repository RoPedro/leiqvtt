//! Accounts, invites, permissions, chat visibility and the WebSocket, end to end.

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

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> Res<(StatusCode, Value)> {
    let mut request = Request::builder().method(method).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let body = match body {
        Some(json) => {
            request = request.header(header::CONTENT_TYPE, "application/json");
            Body::from(json.to_string())
        }
        None => Body::empty(),
    };
    let response = app.clone().oneshot(request.body(body)?).await?;
    let status = response.status();
    let bytes = response.into_body().collect().await?.to_bytes();
    let value = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes)?
    };
    Ok((status, value))
}

fn code(value: &Value) -> &str {
    value["error"]["code"].as_str().unwrap_or("")
}

/// Creates a game and an invite for it; returns (game id, invite token).
async fn game_with_invite(
    app: &Router,
    admin: &str,
    name: &str,
    uses: u32,
) -> Res<(String, String)> {
    let (status, game) = call(
        app,
        Method::POST,
        "/api/v1/campaigns",
        Some(admin),
        Some(json!({"name": name})),
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED, "{game}");
    let id = game["id"].as_str().ok_or("no id")?.to_owned();
    let (status, invite) = call(
        app,
        Method::POST,
        &format!("/api/v1/campaigns/{id}/invites"),
        Some(admin),
        Some(json!({"uses": uses, "expires_in": "1h"})),
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED, "{invite}");
    Ok((id, invite["token"].as_str().ok_or("no token")?.to_owned()))
}

async fn register(
    app: &Router,
    token: &str,
    username: &str,
    display: &str,
) -> Res<(StatusCode, Value)> {
    call(
        app,
        Method::POST,
        &format!("/api/v1/invites/{token}/register"),
        None,
        Some(json!({"username": username, "display_name": display, "password": "password-1"})),
    )
    .await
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
async fn signing_in_and_permissions() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (app, _db, admin) = common::app_with_admin(dir.path()).await?;

    // Health is public; everything else needs a session.
    assert_eq!(
        call(&app, Method::GET, "/api/v1/health", None, None)
            .await?
            .0,
        StatusCode::OK
    );
    let (status, body) = call(&app, Method::GET, "/api/v1/campaigns", None, None).await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNAUTHORIZED, "unauthenticated")
    );
    let (status, _) = call(&app, Method::GET, "/api/v1/campaigns", Some("forged"), None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);

    let (status, body) = call(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"username": common::ADMIN, "password": "wrong-password"})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNAUTHORIZED, "invalid_credentials")
    );
    let (_, me) = call(&app, Method::GET, "/api/v1/me", Some(&admin), None).await?;
    assert_eq!(me["role"], "admin");

    let (game, invite) = game_with_invite(&app, &admin, "Strahd", 1).await?;
    let (other_game, _) = game_with_invite(&app, &admin, "Other", 1).await?;
    let (status, session) = register(&app, &invite, "jane", "Jane Doe").await?;
    assert_eq!(status, StatusCode::CREATED, "{session}");
    assert_eq!(session["user"]["role"], "player");
    let jane = session["token"].as_str().ok_or("no token")?;

    // A player sees only their game and can't manage games or content.
    let (_, list) = call(&app, Method::GET, "/api/v1/campaigns", Some(jane), None).await?;
    assert_eq!(list["campaigns"].as_array().map(Vec::len), Some(1));
    assert_eq!(list["campaigns"][0]["id"], json!(game));
    let forbidden = [
        (
            Method::POST,
            "/api/v1/campaigns".to_owned(),
            Some(json!({"name": "Mine"})),
        ),
        (Method::GET, format!("/api/v1/campaigns/{other_game}"), None),
        (
            Method::GET,
            format!("/api/v1/campaigns/{game}/invites"),
            None,
        ),
        (Method::DELETE, format!("/api/v1/campaigns/{game}"), None),
        (Method::GET, "/api/v1/compendium/sources".to_owned(), None),
    ];
    for (method, path, body) in forbidden {
        let (status, body) = call(&app, method, &path, Some(jane), body).await?;
        assert_eq!(
            (status, code(&body)),
            (StatusCode::FORBIDDEN, "forbidden"),
            "{path}"
        );
    }

    // The new player got a character sheet named after them.
    let (_, actors) = call(
        &app,
        Method::GET,
        &format!("/api/v1/campaigns/{game}/actors"),
        Some(jane),
        None,
    )
    .await?;
    assert_eq!(actors["actors"][0]["kind"], "pc");
    assert_eq!(actors["actors"][0]["name"], "Jane Doe");
    assert_eq!(actors["actors"][0]["owner_id"], session["user"]["id"]);

    // Profile: display name, then password (needs the current one).
    let (_, me) = call(
        &app,
        Method::PATCH,
        "/api/v1/me",
        Some(jane),
        Some(json!({"display_name": "Jane D."})),
    )
    .await?;
    assert_eq!(me["display_name"], "Jane D.");
    let (status, body) = call(
        &app,
        Method::PATCH,
        "/api/v1/me",
        Some(jane),
        Some(json!({"current_password": "nope", "new_password": "password-2"})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "current_password_wrong")
    );

    // Logging out ends the session.
    assert_eq!(
        call(&app, Method::POST, "/api/v1/auth/logout", Some(jane), None)
            .await?
            .0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(
        call(&app, Method::GET, "/api/v1/me", Some(jane), None)
            .await?
            .0,
        StatusCode::UNAUTHORIZED
    );
    Ok(())
}

#[tokio::test]
async fn invites_run_out_and_expire() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (app, _db, admin) = common::app_with_admin(dir.path()).await?;
    let (game, invite) = game_with_invite(&app, &admin, "Three friends", 3).await?;

    let (status, info) = call(
        &app,
        Method::GET,
        &format!("/api/v1/invites/{invite}"),
        None,
        None,
    )
    .await?;
    assert_eq!(
        (status, info["campaign_name"].clone()),
        (StatusCode::OK, json!("Three friends"))
    );

    // A refused registration (bad password, taken username) doesn't use up the invite.
    let (status, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/invites/{invite}/register"),
        None,
        Some(json!({"username": "ana", "password": "short"})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "password_too_short")
    );
    assert_eq!(
        register(&app, &invite, "ana", "Ana").await?.0,
        StatusCode::CREATED
    );
    let (status, body) = register(&app, &invite, "ANA", "Ana again").await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::CONFLICT, "username_taken")
    );
    let (_, list) = call(
        &app,
        Method::GET,
        &format!("/api/v1/campaigns/{game}/invites"),
        Some(&admin),
        None,
    )
    .await?;
    assert_eq!(list["invites"][0]["uses_remaining"], 2);
    assert!(
        list["invites"][0].get("token").is_none(),
        "the token is shown only once"
    );

    assert_eq!(
        register(&app, &invite, "bia", "Bia").await?.0,
        StatusCode::CREATED
    );
    assert_eq!(
        register(&app, &invite, "caio", "Caio").await?.0,
        StatusCode::CREATED
    );
    // Three friends joined: the forwarded link does nothing for a fourth person.
    let (status, body) = register(&app, &invite, "intruso", "Intruso").await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::NOT_FOUND, "invite_invalid")
    );
    let (status, _) = call(
        &app,
        Method::GET,
        &format!("/api/v1/invites/{invite}"),
        None,
        None,
    )
    .await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, list) = call(
        &app,
        Method::GET,
        &format!("/api/v1/campaigns/{game}/invites"),
        Some(&admin),
        None,
    )
    .await?;
    assert_eq!(list["invites"], json!([]));

    Ok(())
}

#[tokio::test]
async fn expired_invites_refuse_registration() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (app, db, admin) = common::app_with_admin(dir.path()).await?;
    let (_, invite) = game_with_invite(&app, &admin, "Old", 5).await?;
    sqlx::query("UPDATE invites SET expires_at = '2000-01-01T00:00:00.000Z'")
        .execute(&db)
        .await?;
    let (status, body) = register(&app, &invite, "late", "Late").await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::NOT_FOUND, "invite_invalid")
    );

    let (game, _) = game_with_invite(&app, &admin, "New", 5).await?;
    let (status, body) = call(
        &app,
        Method::POST,
        &format!("/api/v1/campaigns/{game}/invites"),
        Some(&admin),
        Some(json!({"uses": 0, "expires_in": "10m"})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "invite_uses_invalid")
    );
    Ok(())
}

#[tokio::test]
async fn same_username_in_two_games() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (app, _db, admin) = common::app_with_admin(dir.path()).await?;
    let (first, a) = game_with_invite(&app, &admin, "A", 1).await?;
    let (_, b) = game_with_invite(&app, &admin, "B", 1).await?;
    assert_eq!(
        register(&app, &a, "jane", "Jane").await?.0,
        StatusCode::CREATED
    );
    assert_eq!(
        register(&app, &b, "jane", "Jane").await?.0,
        StatusCode::CREATED
    );

    let login = json!({"username": "jane", "password": "password-1"});
    let (_, response) = call(&app, Method::POST, "/api/v1/auth/login", None, Some(login)).await?;
    assert_eq!(response["type"], "choose_game");
    assert_eq!(response["data"]["games"].as_array().map(Vec::len), Some(2));

    let login = json!({"username": "jane", "password": "password-1", "campaign_id": first});
    let (_, response) = call(&app, Method::POST, "/api/v1/auth/login", None, Some(login)).await?;
    assert_eq!(response["type"], "signed_in");
    assert_eq!(response["data"]["user"]["campaign_id"], json!(first));
    Ok(())
}

#[tokio::test]
async fn chat_and_roll_visibility() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (app, _db, admin) = common::app_with_admin(dir.path()).await?;
    let (game, invite) = game_with_invite(&app, &admin, "Table", 2).await?;
    let (_, jane) = register(&app, &invite, "jane", "Jane Doe").await?;
    let (_, bob) = register(&app, &invite, "bob", "Bob").await?;
    let (jane, bob) = (
        jane["token"].as_str().ok_or("t")?,
        bob["token"].as_str().ok_or("t")?,
    );
    let chat = format!("/api/v1/campaigns/{game}/chat");
    let rolls = format!("/api/v1/campaigns/{game}/rolls");

    let (status, entry) = call(
        &app,
        Method::POST,
        &chat,
        Some(jane),
        Some(json!({"text": "  Olá!  "})),
    )
    .await?;
    assert_eq!(status, StatusCode::CREATED, "{entry}");
    assert_eq!(
        entry["body"],
        json!({"type": "message", "data": {"text": "Olá!"}})
    );
    assert_eq!(entry["author"]["display_name"], "Jane Doe");
    let (status, body) = call(
        &app,
        Method::POST,
        &chat,
        Some(jane),
        Some(json!({"text": "   "})),
    )
    .await?;
    assert_eq!(
        (status, code(&body)),
        (StatusCode::UNPROCESSABLE_ENTITY, "chat_text_invalid")
    );

    for visibility in ["public", "gm", "self"] {
        let body = json!({"count": 1, "sides": 20, "visibility": visibility});
        assert_eq!(
            call(&app, Method::POST, &rolls, Some(jane), Some(body))
                .await?
                .0,
            StatusCode::OK
        );
    }
    let seen = |history: &Value| -> Vec<String> {
        history["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|e| match e["body"]["type"].as_str() {
                Some("roll") => format!(
                    "roll:{}",
                    e["body"]["data"]["roll"]["visibility"]
                        .as_str()
                        .unwrap_or("")
                ),
                _ => "message".to_owned(),
            })
            .collect()
    };
    let (_, history) = call(&app, Method::GET, &chat, Some(jane), None).await?;
    assert_eq!(
        seen(&history),
        ["message", "roll:public", "roll:gm", "roll:self"]
    );
    let (_, history) = call(&app, Method::GET, &chat, Some(&admin), None).await?;
    assert_eq!(seen(&history), ["message", "roll:public", "roll:gm"]);
    let (_, history) = call(&app, Method::GET, &chat, Some(bob), None).await?;
    assert_eq!(seen(&history), ["message", "roll:public"]);
    Ok(())
}

#[tokio::test]
async fn websocket_delivers_only_what_each_user_may_see() -> TestResult {
    let dir = tempfile::tempdir()?;
    let (app, _db, admin) = common::app_with_admin(dir.path()).await?;
    let (game, invite) = game_with_invite(&app, &admin, "Live", 2).await?;
    let (_, jane) = register(&app, &invite, "jane", "Jane Doe").await?;
    let (_, bob) = register(&app, &invite, "bob", "Bob").await?;
    let (jane, bob) = (
        jane["token"].as_str().ok_or("t")?.to_owned(),
        bob["token"].as_str().ok_or("t")?.to_owned(),
    );

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let server_app = app.clone();
    tokio::spawn(async move { axum::serve(listener, server_app).await });
    let url = format!("ws://{addr}/api/v1/ws");

    let connect = |token: String| {
        let (url, game) = (url.clone(), game.clone());
        async move {
            let (mut socket, _) = tokio_tungstenite::connect_async(url).await?;
            let hello = json!({"type": "hello", "data": {"token": token, "campaign_id": game}});
            socket.send(Message::text(hello.to_string())).await?;
            let welcome: Value = match socket.next().await {
                Some(Ok(Message::Text(text))) => serde_json::from_str(&text)?,
                other => return Err(format!("no welcome: {other:?}").into()),
            };
            assert_eq!(welcome["type"], "welcome");
            Ok::<_, Box<dyn std::error::Error>>(socket)
        }
    };
    let mut gm_socket = connect(admin.clone()).await?;
    let mut bob_socket = connect(bob.clone()).await?;

    // Jane rolls for the GM only, then everyone gets a public message.
    let rolls = format!("/api/v1/campaigns/{game}/rolls");
    call(
        &app,
        Method::POST,
        &rolls,
        Some(&jane),
        Some(json!({"count": 2, "sides": 6, "visibility": "gm"})),
    )
    .await?;
    let chat = format!("/api/v1/campaigns/{game}/chat");
    call(
        &app,
        Method::POST,
        &chat,
        Some(&jane),
        Some(json!({"text": "next"})),
    )
    .await?;

    let first = next_frame(&mut gm_socket).await?;
    assert_eq!(first["data"]["entry"]["body"]["type"], "roll");
    assert_eq!(first["data"]["entry"]["author"]["display_name"], "Jane Doe");
    assert_eq!(
        next_frame(&mut gm_socket).await?["data"]["entry"]["body"]["type"],
        "message"
    );
    // Bob never receives the GM-only roll: his first frame is the message.
    assert_eq!(
        next_frame(&mut bob_socket).await?["data"]["entry"]["body"]["type"],
        "message"
    );

    // A bad hello is refused.
    let (mut socket, _) = tokio_tungstenite::connect_async(url.clone()).await?;
    let hello = json!({"type": "hello", "data": {"token": "forged", "campaign_id": game}});
    socket.send(Message::text(hello.to_string())).await?;
    assert_eq!(
        next_frame(&mut socket).await?,
        json!({"type": "error", "data": {"code": "unauthenticated"}})
    );
    Ok(())
}
