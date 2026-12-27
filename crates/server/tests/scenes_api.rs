//! Scenes end to end (docs/TODO.md §3.4 and §3.7): managing them, who sees which, the
//! read-only rule, undo, and live events.

mod common;

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use leiqvtt_server::{accounts, scenes};
use serde_json::{Value, json};
use sqlx::SqlitePool;
use tokio_tungstenite::tungstenite::Message;
use tower::ServiceExt;

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Res<T> = Result<T, Box<dyn std::error::Error>>;
type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Table {
    app: Router,
    db: SqlitePool,
    game: String,
    gm: String,
    ana: String,
    ana_id: String,
    bia: String,
    bia_id: String,
    _dir: tempfile::TempDir,
}

/// A game with two players and no scenes.
async fn table() -> Res<Table> {
    table_with(scenes::UNDO_SCENE_TTL).await
}

/// Likewise, with another time to bring back deleted scenes.
async fn table_with(scene_ttl: std::time::Duration) -> Res<Table> {
    let dir = tempfile::tempdir()?;
    let (app, db, gm) = common::app_with(dir.path(), |state| {
        state.scene_undo = std::sync::Arc::new(scenes::SceneUndoLog {
            scene_ttl,
            ..scenes::SceneUndoLog::default()
        });
    })
    .await?;
    let mut t = Table {
        app,
        db,
        game: String::new(),
        gm: gm.clone(),
        ana: String::new(),
        ana_id: String::new(),
        bia: String::new(),
        bia_id: String::new(),
        _dir: dir,
    };
    let game = t
        .send(&gm, Method::POST, "/campaigns", json!({"name": "Mesa"}))
        .await?;
    t.game = text(&game.1["id"])?;
    let invites = format!("/campaigns/{}/invites", t.game);
    let invite = t
        .send(
            &gm,
            Method::POST,
            &invites,
            json!({"uses": 2, "expires_in": "1h"}),
        )
        .await?;
    let register = format!("/invites/{}/register", text(&invite.1["token"])?);
    let mut sessions = Vec::new();
    for name in ["ana", "bia"] {
        let player = json!({"username": name, "display_name": name, "password": "password-1"});
        let (_, session) = t.send("", Method::POST, &register, player).await?;
        sessions.push((text(&session["token"])?, text(&session["user"]["id"])?));
    }
    (t.bia, t.bia_id) = sessions.pop().ok_or("bia")?;
    (t.ana, t.ana_id) = sessions.pop().ok_or("ana")?;
    Ok(t)
}

fn text(value: &Value) -> Res<String> {
    Ok(value
        .as_str()
        .ok_or_else(|| format!("not a string: {value}"))?
        .to_owned())
}

fn code(reply: &(StatusCode, Value)) -> (u16, &str) {
    (
        reply.0.as_u16(),
        reply.1["error"]["code"].as_str().unwrap_or(""),
    )
}

fn names(list: &Value) -> Vec<&str> {
    list["scenes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|scene| scene["name"].as_str())
        .collect()
}

impl Table {
    async fn send(
        &self,
        token: &str,
        method: Method,
        path: &str,
        body: Value,
    ) -> Res<(StatusCode, Value)> {
        let request = Request::builder()
            .method(method)
            .uri(format!("/api/v1{path}"))
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))?;
        let response = self.app.clone().oneshot(request).await?;
        let status = response.status();
        let bytes = response.into_body().collect().await?.to_bytes();
        let json = if bytes.is_empty() {
            Value::Null
        } else {
            serde_json::from_slice(&bytes)?
        };
        Ok((status, json))
    }

    /// `POST /campaigns/{game}/scenes{path}`.
    async fn post(&self, token: &str, path: &str, body: Value) -> Res<(StatusCode, Value)> {
        let path = format!("/campaigns/{}/scenes{path}", self.game);
        self.send(token, Method::POST, &path, body).await
    }

    async fn patch(&self, id: &str, body: Value) -> Res<(StatusCode, Value)> {
        let path = format!("/campaigns/{}/scenes/{id}", self.game);
        self.send(&self.gm, Method::PATCH, &path, body).await
    }

    async fn delete(&self, id: &str) -> Res<(StatusCode, Value)> {
        let path = format!("/campaigns/{}/scenes/{id}", self.game);
        self.send(&self.gm, Method::DELETE, &path, Value::Null)
            .await
    }

    async fn list(&self, token: &str) -> Res<Value> {
        let path = format!("/campaigns/{}/scenes", self.game);
        Ok(self.send(token, Method::GET, &path, Value::Null).await?.1)
    }

    async fn scene(&self, name: &str) -> Res<String> {
        let reply = self.post(&self.gm, "", json!({"name": name})).await?;
        assert_eq!(reply.0, StatusCode::CREATED);
        text(&reply.1["id"])
    }

    /// The name of the scene this user is viewing.
    async fn viewing(&self, token: &str) -> Res<Option<String>> {
        let list = self.list(token).await?;
        let current = &list["current_scene_id"];
        Ok(list["scenes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|scene| &scene["id"] == current)
            .and_then(|scene| scene["name"].as_str())
            .map(str::to_owned))
    }

    async fn undo(&self, token: &str) -> Res<(StatusCode, Value)> {
        self.post(token, "/undo", Value::Null).await
    }

    async fn listen(&self) -> Res<std::net::SocketAddr> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let app = self.app.clone();
        tokio::spawn(async move { axum::serve(listener, app).await });
        Ok(addr)
    }

    /// Connects and returns the socket with its `welcome` data.
    async fn connect(&self, addr: std::net::SocketAddr, token: &str) -> Res<(Socket, Value)> {
        let (mut socket, _) =
            tokio_tungstenite::connect_async(format!("ws://{addr}/api/v1/ws")).await?;
        let hello = json!({"type": "hello", "data": {"token": token, "campaign_id": self.game}});
        socket.send(Message::text(hello.to_string())).await?;
        let welcome = next(&mut socket).await?;
        assert_eq!(welcome["type"], "welcome");
        Ok((socket, welcome["data"].clone()))
    }
}

/// The next frame, waiting at most 5 seconds.
async fn next(socket: &mut Socket) -> Res<Value> {
    match tokio::time::timeout(std::time::Duration::from_secs(5), socket.next()).await {
        Ok(Some(Ok(Message::Text(text)))) => Ok(serde_json::from_str(&text)?),
        other => Err(format!("no frame: {other:?}").into()),
    }
}

/// The next frames' types, in order, and the last frame's data.
async fn frames(socket: &mut Socket, types: &[&str]) -> Res<Value> {
    let mut last = Value::Null;
    for expected in types {
        let frame = next(socket).await?;
        assert_eq!(frame["type"], *expected, "{frame}");
        last = frame["data"].clone();
    }
    Ok(last)
}

#[tokio::test]
async fn the_gm_manages_scenes() -> TestResult {
    let t = table().await?;
    let village = t.scene("  Vila ").await?;
    let tower = t.scene("Torre").await?;
    let list = t.list(&t.gm).await?;
    assert_eq!(names(&list), ["Vila", "Torre"]);
    assert_eq!(list["scenes"][0]["public"], false);

    let empty = t.post(&t.gm, "", json!({"name": "  "})).await?;
    assert_eq!(code(&empty), (422, "scene_name_required"));
    let long = t.patch(&village, json!({"name": "a".repeat(81)})).await?;
    assert_eq!(code(&long), (422, "scene_name_too_long"));

    // The copy goes right after the original, private even if the original is public.
    t.patch(&village, json!({"public": true})).await?;
    let copy = t
        .post(&t.gm, &format!("/{village}/duplicate"), Value::Null)
        .await?;
    assert_eq!(copy.0, StatusCode::CREATED);
    assert_eq!(
        (&copy.1["name"], &copy.1["public"]),
        (&json!("Vila (2)"), &json!(false))
    );
    assert_eq!(names(&t.list(&t.gm).await?), ["Vila", "Vila (2)", "Torre"]);

    let copy = text(&copy.1["id"])?;
    let order = json!({"scene_ids": [tower, village, copy]});
    assert_eq!(
        t.post(&t.gm, "/order", order).await?.0,
        StatusCode::NO_CONTENT
    );
    assert_eq!(names(&t.list(&t.gm).await?), ["Torre", "Vila", "Vila (2)"]);
    for wrong in [
        json!([tower, village]),
        json!([tower, village, village]),
        json!([]),
    ] {
        let reply = t.post(&t.gm, "/order", json!({"scene_ids": wrong})).await?;
        assert_eq!(code(&reply), (422, "scene_order_invalid"));
    }

    assert_eq!(t.delete(&copy).await?.0, StatusCode::NO_CONTENT);
    assert_eq!(names(&t.list(&t.gm).await?), ["Torre", "Vila"]);
    assert_eq!(code(&t.delete(&copy).await?), (404, "scene_not_found"));

    // None of it is for players.
    for (method, path, body) in [
        (Method::POST, "".to_owned(), json!({"name": "Minha"})),
        (Method::PATCH, format!("/{village}"), json!({"name": "X"})),
        (Method::DELETE, format!("/{village}"), Value::Null),
        (Method::POST, format!("/{village}/duplicate"), Value::Null),
        (Method::POST, format!("/{village}/move"), json!({})),
        (Method::POST, "/order".to_owned(), json!({"scene_ids": []})),
        (Method::POST, "/undo".to_owned(), Value::Null),
    ] {
        let path = format!("/campaigns/{}/scenes{path}", t.game);
        let reply = t.send(&t.ana, method, &path, body).await?;
        assert_eq!(code(&reply), (403, "forbidden"), "{path}");
    }
    Ok(())
}

#[tokio::test]
async fn players_see_public_scenes_and_where_they_are() -> TestResult {
    let t = table().await?;
    let village = t.scene("Vila").await?;
    let ambush = t.scene("Emboscada").await?;
    let tavern = t.scene("Taverna").await?;

    // Nobody was moved yet: the GM sees the first scene, players none.
    assert_eq!(t.viewing(&t.gm).await?.as_deref(), Some("Vila"));
    let list = t.list(&t.ana).await?;
    assert_eq!(names(&list), Vec::<&str>::new());
    assert_eq!(
        (&list["current_scene_id"], &list["gm"]),
        (&Value::Null, &Value::Null)
    );
    let refused = t
        .post(&t.ana, &format!("/{village}/view"), Value::Null)
        .await?;
    assert_eq!(code(&refused), (404, "scene_not_found"));

    // Everyone to the village, the GM too; the other scenes stay unknown.
    t.post(&t.gm, &format!("/{tavern}/view"), Value::Null)
        .await?;
    t.post(&t.gm, &format!("/{village}/move"), json!({}))
        .await?;
    for token in [&t.gm, &t.ana, &t.bia] {
        assert_eq!(t.viewing(token).await?.as_deref(), Some("Vila"));
    }
    assert_eq!(names(&t.list(&t.ana).await?), ["Vila"]);

    // Ana alone to the ambush. The GM's list says who is where.
    t.post(
        &t.gm,
        &format!("/{ambush}/move"),
        json!({"user_ids": [t.ana_id]}),
    )
    .await?;
    assert_eq!(t.viewing(&t.ana).await?.as_deref(), Some("Emboscada"));
    assert_eq!(names(&t.list(&t.bia).await?), ["Vila"]);
    let list = t.list(&t.gm).await?;
    assert_eq!(list["home_scene_id"], json!(village));
    assert_eq!(
        list["gm"]["players"],
        json!([
            {"user_id": t.ana_id, "display_name": "ana", "scene_id": ambush},
            {"user_id": t.bia_id, "display_name": "bia", "scene_id": village},
        ])
    );

    // A public scene: Ana opens it, and can return to where the GM put her.
    t.patch(&tavern, json!({"public": true})).await?;
    let opened = t
        .post(&t.ana, &format!("/{tavern}/view"), Value::Null)
        .await?;
    assert_eq!(opened.0, StatusCode::NO_CONTENT);
    let list = t.list(&t.ana).await?;
    assert_eq!(names(&list), ["Emboscada", "Taverna"]);
    assert_eq!(list["current_scene_id"], json!(tavern));
    assert_eq!(list["home_scene_id"], json!(ambush));
    t.post(&t.ana, &format!("/{ambush}/view"), Value::Null)
        .await?;
    assert_eq!(t.viewing(&t.ana).await?.as_deref(), Some("Emboscada"));

    // Private again while she's there: back home, and publishing again doesn't pull her.
    t.post(&t.ana, &format!("/{tavern}/view"), Value::Null)
        .await?;
    t.patch(&tavern, json!({"public": false})).await?;
    assert_eq!(t.viewing(&t.ana).await?.as_deref(), Some("Emboscada"));
    t.patch(&tavern, json!({"public": true})).await?;
    assert_eq!(t.viewing(&t.ana).await?.as_deref(), Some("Emboscada"));

    // Moving everyone brings the browsing and the separated along.
    t.post(&t.bia, &format!("/{tavern}/view"), Value::Null)
        .await?;
    t.post(&t.gm, &format!("/{village}/move"), json!({}))
        .await?;
    for token in [&t.ana, &t.bia] {
        assert_eq!(t.viewing(token).await?.as_deref(), Some("Vila"));
    }

    for targets in [json!([]), json!(["nobody"]), json!([t.ana_id, "nobody"])] {
        let reply = t
            .post(
                &t.gm,
                &format!("/{ambush}/move"),
                json!({"user_ids": targets}),
            )
            .await?;
        assert_eq!(code(&reply), (422, "scene_targets_invalid"));
    }
    assert_eq!(t.viewing(&t.ana).await?.as_deref(), Some("Vila"));
    Ok(())
}

#[tokio::test]
async fn every_change_can_be_undone_in_turn() -> TestResult {
    let t = table().await?;
    let a = t.scene("A").await?;
    let b = t.scene("B").await?;
    let c = t.scene("C").await?;
    t.post(&t.gm, &format!("/{b}/move"), json!({})).await?;
    t.patch(&b, json!({"name": "Beco"})).await?;
    t.patch(&b, json!({"public": true})).await?;
    t.post(&t.gm, &format!("/{a}/duplicate"), Value::Null)
        .await?;
    let copy = text(&t.list(&t.gm).await?["scenes"][1]["id"])?;
    t.post(&t.gm, "/order", json!({"scene_ids": [c, b, a, copy]}))
        .await?;
    t.delete(&b).await?;
    assert_eq!(t.viewing(&t.ana).await?, None);

    // Newest first; the panel is told what comes next.
    for (action, scene_name, after) in [
        // Back in its place, with the party in it.
        ("deleted", json!("Beco"), vec!["C", "Beco", "A", "A (2)"]),
        ("reordered", Value::Null, vec!["A", "A (2)", "Beco", "C"]),
        ("duplicated", json!("A (2)"), vec!["A", "Beco", "C"]),
        ("published", json!("Beco"), vec!["A", "Beco", "C"]),
        ("renamed", json!("Beco"), vec!["A", "B", "C"]),
        ("created", json!("C"), vec!["A", "B"]),
        ("created", json!("B"), vec!["A"]),
        ("created", json!("A"), vec![]),
    ] {
        let next = t.list(&t.gm).await?["gm"]["undo"].clone();
        assert_eq!(
            (&next["action"], &next["scene_name"]),
            (&json!(action), &scene_name)
        );
        assert_eq!(t.undo(&t.gm).await?.0, StatusCode::NO_CONTENT);
        let list = t.list(&t.gm).await?;
        assert_eq!(names(&list), after, "after undoing {action}");
        if action == "deleted" {
            assert_eq!(t.viewing(&t.ana).await?.as_deref(), Some("Beco"));
        }
        if action == "published" {
            assert_eq!(list["scenes"][1]["public"], false);
        }
    }
    assert_eq!(t.list(&t.gm).await?["gm"]["undo"], Value::Null);
    assert_eq!(code(&t.undo(&t.gm).await?), (409, "undo_empty"));
    Ok(())
}

#[tokio::test]
async fn undo_is_personal_and_refused_when_someone_else_changed_it() -> TestResult {
    let t = table().await?;
    let mut conn = t.db.acquire().await?;
    let user = accounts::insert_user(&mut conn, None, "mestra", "Mestra", "unused").await?;
    let other = accounts::create_session(&mut conn, user).await?;
    drop(conn);
    let other = other.token;

    let id = t.scene("Vila").await?;
    t.patch(&id, json!({"name": "Aldeia"})).await?;
    // The other GM did nothing yet: these aren't theirs to undo.
    assert_eq!(code(&t.undo(&other).await?), (409, "undo_empty"));
    let path = format!("/campaigns/{}/scenes/{id}", t.game);
    t.send(&other, Method::PATCH, &path, json!({"name": "Cidade"}))
        .await?;

    // The rename was changed since: refused once, then the one before it is next.
    assert_eq!(code(&t.undo(&t.gm).await?), (409, "undo_conflict"));
    assert_eq!(names(&t.list(&t.gm).await?), ["Cidade"]);
    assert_eq!(t.list(&t.gm).await?["gm"]["undo"]["action"], "created");
    assert_eq!(t.undo(&other).await?.0, StatusCode::NO_CONTENT);
    assert_eq!(names(&t.list(&t.gm).await?), ["Aldeia"]);
    Ok(())
}

#[tokio::test]
async fn scenes_are_read_only_without_the_gm_in_them() -> TestResult {
    let t = table().await?;
    let village = t.scene("Vila").await?;
    let tower = t.scene("Torre").await?;
    let addr = t.listen().await?;
    let (mut ana, welcome) = t.connect(addr, &t.ana).await?;
    assert_eq!(welcome["scene"], Value::Null);
    assert_eq!(names(&welcome["scenes"]), Vec::<&str>::new());

    // Moved while the GM isn't connected.
    t.post(&t.gm, &format!("/{village}/move"), json!({}))
        .await?;
    let opened = frames(&mut ana, &["scenes_changed", "scene_opened"]).await?;
    assert_eq!(opened["snapshot"]["scene"]["name"], "Vila");
    assert_eq!(opened["snapshot"]["read_only"], true);

    // The GM arrives (twice), looks at another scene, comes back, and leaves for good.
    let (mut gm, welcome) = t.connect(addr, &t.gm).await?;
    assert_eq!(welcome["scene"]["read_only"], false);
    let access = frames(&mut ana, &["scene_access"]).await?;
    assert_eq!(access, json!({"scene_id": village, "read_only": false}));
    let (mut second_tab, _) = t.connect(addr, &t.gm).await?;
    second_tab.close(None).await?;
    t.post(&t.gm, &format!("/{tower}/view"), Value::Null)
        .await?;
    let access = frames(&mut ana, &["scenes_changed", "scene_access"]).await?;
    assert_eq!(access["read_only"], true);
    let opened = frames(&mut gm, &["scenes_changed", "scene_opened"]).await?;
    assert_eq!(opened["snapshot"]["scene"]["name"], "Torre");
    t.post(&t.gm, &format!("/{village}/view"), Value::Null)
        .await?;
    let access = frames(&mut ana, &["scenes_changed", "scene_access"]).await?;
    assert_eq!(access["read_only"], false);
    gm.close(None).await?;
    let access = frames(&mut ana, &["scene_access"]).await?;
    assert_eq!(access["read_only"], true);
    Ok(())
}

#[tokio::test]
async fn changes_reach_only_whoever_views_the_scene() -> TestResult {
    let t = table().await?;
    let village = t.scene("Vila").await?;
    let secret = t.scene("Segredo").await?;
    t.post(&t.gm, &format!("/{village}/move"), json!({}))
        .await?;
    t.patch(&village, json!({"name": "Aldeia"})).await?;
    let addr = t.listen().await?;
    let (mut ana, welcome) = t.connect(addr, &t.ana).await?;
    assert_eq!(welcome["scene"]["scene"]["name"], "Aldeia");
    assert_eq!(welcome["scene"]["seq"], 1);

    // Another scene's change: only a list, which doesn't mention it.
    t.patch(&secret, json!({"name": "Covil"})).await?;
    let list = frames(&mut ana, &["scenes_changed"]).await?;
    assert_eq!(names(&list["scenes"]), ["Aldeia"]);
    assert!(!list.to_string().contains("Covil"));

    t.patch(&village, json!({"name": "Ruínas"})).await?;
    let change = frames(&mut ana, &["scene_event"]).await?;
    assert_eq!(
        (&change["scene_id"], &change["seq"]),
        (&json!(village), &json!(2))
    );
    assert_eq!(change["event"]["type"], "scene_changed");
    assert_eq!(change["event"]["data"]["scene"]["name"], "Ruínas");
    frames(&mut ana, &["scenes_changed"]).await?;

    // Deleted under her: nothing to look at any more.
    t.delete(&village).await?;
    let opened = frames(&mut ana, &["scenes_changed", "scene_opened"]).await?;
    assert_eq!(opened["snapshot"], Value::Null);
    Ok(())
}

#[tokio::test]
async fn deleted_scenes_go_away_at_startup() -> TestResult {
    let t = table().await?;
    let gone = t.scene("Vila").await?;
    t.scene("Torre").await?;
    t.post(&t.gm, &format!("/{gone}/move"), json!({})).await?;
    t.delete(&gone).await?;
    assert_eq!(scenes::purge_deleted(&t.db).await?, 1);
    let left: Vec<String> = sqlx::query_scalar("SELECT name FROM scenes")
        .fetch_all(&t.db)
        .await?;
    assert_eq!(left, ["Torre"]);
    assert_eq!(t.viewing(&t.gm).await?.as_deref(), Some("Torre"));
    Ok(())
}

impl Table {
    /// Uploads a blank image and returns its id. `query`: `""` for the library, or
    /// `?document_id=…`.
    async fn upload(&self, token: &str, query: &str, width: u32, height: u32) -> Res<String> {
        let mut png = std::io::Cursor::new(Vec::new());
        image::DynamicImage::new_rgba8(width, height)
            .write_to(&mut png, image::ImageFormat::Png)?;
        let request = Request::builder()
            .method(Method::POST)
            .uri(format!("/api/v1/campaigns/{}/assets{query}", self.game))
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::from(png.into_inner()))?;
        let response = self.app.clone().oneshot(request).await?;
        assert_eq!(response.status(), StatusCode::CREATED);
        let bytes = response.into_body().collect().await?.to_bytes();
        text(&serde_json::from_slice::<Value>(&bytes)?["id"])
    }

    /// Whether this user can load an image: the answer's status.
    async fn load(&self, token: &str, asset: &str) -> Res<u16> {
        let request = Request::builder()
            .uri(format!("/api/v1/assets/{asset}"))
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())?;
        Ok(self.app.clone().oneshot(request).await?.status().as_u16())
    }

    async fn place(&self, scene: &str, asset: &str, x: f64, y: f64) -> Res<Value> {
        let source = json!({"type": "asset", "data": {"asset_id": asset}});
        let reply = self
            .post(
                &self.gm,
                &format!("/{scene}/images"),
                json!({"source": source, "x": x, "y": y}),
            )
            .await?;
        assert_eq!(reply.0, StatusCode::CREATED, "{}", reply.1);
        Ok(reply.1)
    }

    /// Changes one image; answers with it alone.
    async fn change(
        &self,
        scene: &str,
        image: &Value,
        mut body: Value,
    ) -> Res<(StatusCode, Value)> {
        body["image_id"] = image["id"].clone();
        let (status, reply) = self.change_all(scene, json!([body])).await?;
        let one = reply["images"].get(0).cloned();
        Ok((status, one.unwrap_or(reply)))
    }

    async fn change_all(&self, scene: &str, changes: Value) -> Res<(StatusCode, Value)> {
        self.patch(&format!("{scene}/images"), json!({"changes": changes}))
            .await
    }

    async fn remove(&self, scene: &str, images: &[&Value]) -> Res<(StatusCode, Value)> {
        let ids: Vec<&Value> = images.iter().map(|image| &image["id"]).collect();
        let path = format!("/{scene}/images/delete");
        self.post(&self.gm, &path, json!({"image_ids": ids})).await
    }

    async fn undo_in(&self, scene: &str) -> Res<(StatusCode, Value)> {
        self.post(&self.gm, &format!("/{scene}/undo"), Value::Null)
            .await
    }

    /// The images of a scene as stored: (id, rect), in drawing order.
    async fn images(&self, scene: &str) -> Res<Vec<(String, [f64; 4])>> {
        Ok(leiqvtt_server::scene_images::list(&self.db, scene)
            .await?
            .into_iter()
            .map(|image| {
                let rect = image.rect;
                (image.id, [rect.x, rect.y, rect.width, rect.height])
            })
            .collect())
    }
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Value {
    json!({"rect": {"x": x, "y": y, "width": width, "height": height}})
}

#[tokio::test]
async fn images_are_placed_by_what_they_are() -> TestResult {
    let t = table().await?;
    let scene = t.scene("Vila").await?;
    let map = t.upload(&t.gm, "", 1400, 2100).await?;
    // From the library: 70 pixels per cell, corners on junctions.
    let placed = t.place(&scene, &map, 0.3, 0.2).await?;
    assert_eq!(
        (&placed["layer"], &placed["locked"]),
        (&json!("map"), &json!(false))
    );
    assert_eq!(placed["rect"], rect(-10.0, -15.0, 20.0, 30.0)["rect"]);

    // From a document: one cell, above the maps.
    let documents = format!("/campaigns/{}/documents", t.game);
    let npc = json!({"title": "Goblin", "sheet": "npc"});
    let npc = t.send(&t.gm, Method::POST, &documents, npc).await?.1;
    let npc_id = text(&npc["id"])?;
    let from_npc = |free: bool| {
        json!({"source": {"type": "document", "data": {"document_id": npc_id}},
               "x": 3.9, "y": 2.2, "free": free})
    };
    let images = format!("/{scene}/images");
    let none = t.post(&t.gm, &images, from_npc(false)).await?;
    assert_eq!(code(&none), (422, "document_image_missing"));
    let query = format!("?document_id={npc_id}");
    let portrait = t.upload(&t.gm, &query, 40, 80).await?;
    // As before images had their size noted down.
    sqlx::query("UPDATE assets SET width = NULL, height = NULL WHERE id = ?")
        .bind(&portrait)
        .execute(&t.db)
        .await?;
    let update = json!({"version": npc["version"], "image_asset_id": portrait});
    let saved = t
        .send(
            &t.gm,
            Method::PATCH,
            &format!("{documents}/{npc_id}"),
            update,
        )
        .await?;
    assert_eq!(saved.0, StatusCode::OK, "{}", saved.1);
    let token = t.post(&t.gm, &images, from_npc(false)).await?.1;
    assert_eq!(token["layer"], "tokens");
    assert_eq!(token["rect"], rect(3.25, 2.0, 0.5, 1.0)["rect"]);
    let free = t.post(&t.gm, &images, from_npc(true)).await?.1;
    assert_eq!(free["rect"]["y"], 1.7);

    // Nobody else, nothing that isn't there, nothing out of bounds.
    let body = json!({"source": {"type": "asset", "data": {"asset_id": map}}, "x": 0, "y": 0});
    let player = t.post(&t.ana, &images, body.clone()).await?;
    assert_eq!(code(&player), (403, "forbidden"));
    let nowhere = t.post(&t.gm, "/nope/images", body).await?;
    assert_eq!(code(&nowhere), (404, "scene_not_found"));
    let missing =
        json!({"source": {"type": "asset", "data": {"asset_id": "nope"}}, "x": 0, "y": 0});
    let missing = t.post(&t.gm, &images, missing).await?;
    assert_eq!(code(&missing), (404, "asset_not_found"));
    for bad in [rect(0.0, 0.0, 0.0, 5.0), rect(1e6, 0.0, 5.0, 5.0)] {
        let reply = t.change(&scene, &placed, bad).await?;
        assert_eq!(code(&reply), (422, "scene_rect_invalid"));
    }
    Ok(())
}

#[tokio::test]
async fn edits_inside_a_scene_are_undone_in_turn() -> TestResult {
    let t = table().await?;
    let scene = t.scene("Vila").await?;
    let other = t.scene("Torre").await?;
    let asset = t.upload(&t.gm, "", 70, 70).await?;
    let a = t.place(&scene, &asset, 0.5, 0.5).await?;
    let b = t.place(&scene, &asset, 5.5, 0.5).await?;
    t.place(&other, &asset, 0.5, 0.5).await?;
    let placed = t.images(&scene).await?;
    assert_eq!(placed[0].0, text(&a["id"])?);

    t.change(&scene, &a, rect(2.0, 3.0, 4.0, 5.0)).await?;
    let front = t.change(&scene, &a, json!({"order": "front"})).await?.1;
    assert!(front["z"].as_i64() > b["z"].as_i64());
    // Already there: nothing to undo.
    t.change(&scene, &a, json!({"order": "front"})).await?;
    t.change(&scene, &a, json!({"locked": true})).await?;
    for refused in [
        t.change(&scene, &a, rect(0.0, 0.0, 1.0, 1.0)).await?,
        t.change(&scene, &a, json!({"order": "back"})).await?,
        t.remove(&scene, &[&a]).await?,
    ] {
        assert_eq!(code(&refused), (409, "scene_image_locked"));
    }
    t.change(&scene, &a, json!({"locked": false})).await?;
    let grid = json!({"grid": {"color": "#FF0000", "opacity": 60}});
    assert_eq!(t.patch(&scene, grid).await?.1["grid"]["color"], "#ff0000");
    for bad in [
        json!({"color": "red", "opacity": 1}),
        json!({"color": "#ff0000", "opacity": 101}),
    ] {
        let reply = t.patch(&scene, json!({"grid": bad})).await?;
        assert_eq!(code(&reply), (422, "scene_grid_invalid"));
    }
    assert_eq!(t.remove(&scene, &[&a]).await?.0, StatusCode::NO_CONTENT);
    assert_eq!(t.images(&scene).await?.len(), 1);

    t.undo_in(&scene).await?; // the deletion: back in front, where it was
    assert_eq!(t.images(&scene).await?[1].1, [2.0, 3.0, 4.0, 5.0]);
    t.undo_in(&scene).await?; // the grid
    let list = t.list(&t.gm).await?;
    assert_eq!(
        list["scenes"][0]["grid"],
        json!({"color": "#ffffff", "opacity": 10})
    );
    for _ in 0..4 {
        assert_eq!(t.undo_in(&scene).await?.0, StatusCode::NO_CONTENT); // unlock, lock, order, move
    }
    assert_eq!(t.images(&scene).await?, placed);
    t.undo_in(&scene).await?;
    t.undo_in(&scene).await?;
    assert_eq!(t.images(&scene).await?, []);
    assert_eq!(code(&t.undo_in(&scene).await?), (409, "undo_empty"));
    // The other scene has its own history.
    assert_eq!(t.images(&other).await?.len(), 1);
    assert_eq!(t.undo_in(&other).await?.0, StatusCode::NO_CONTENT);
    Ok(())
}

#[tokio::test]
async fn an_edit_that_someone_else_changed_is_not_undone() -> TestResult {
    let t = table().await?;
    let scene = t.scene("Vila").await?;
    let asset = t.upload(&t.gm, "", 70, 70).await?;
    let image = t.place(&scene, &asset, 0.5, 0.5).await?;
    t.change(&scene, &image, rect(2.0, 2.0, 1.0, 1.0)).await?;
    sqlx::query("UPDATE scene_images SET x = 9")
        .execute(&t.db)
        .await?;
    assert_eq!(code(&t.undo_in(&scene).await?), (409, "undo_conflict"));
    assert_eq!(t.images(&scene).await?[0].1[0], 9.0);
    // An image deleted from the scene and then from the library can't come back.
    let gone = t.upload(&t.gm, "", 70, 70).await?;
    let image = t.place(&scene, &gone, 0.5, 0.5).await?;
    t.remove(&scene, &[&image]).await?;
    let path = format!("/campaigns/{}/assets/{gone}", t.game);
    let deleted = t.send(&t.gm, Method::DELETE, &path, Value::Null).await?;
    assert_eq!(deleted.0, StatusCode::NO_CONTENT);
    assert_eq!(code(&t.undo_in(&scene).await?), (409, "undo_conflict"));
    Ok(())
}

#[tokio::test]
async fn creating_a_scene_with_images_is_not_undone() -> TestResult {
    let t = table().await?;
    let scene = t.scene("Vila").await?;
    let asset = t.upload(&t.gm, "", 70, 70).await?;
    t.place(&scene, &asset, 0.5, 0.5).await?;
    t.patch(&scene, json!({"grid": {"color": "#000000", "opacity": 50}}))
        .await?;
    // A copy has the same content; while untouched, making it can be undone.
    let copy = t
        .post(&t.gm, &format!("/{scene}/duplicate"), Value::Null)
        .await?
        .1;
    assert_eq!(copy["grid"]["opacity"], 50);
    let copy_id = text(&copy["id"])?;
    let (original, copied) = (t.images(&scene).await?, t.images(&copy_id).await?);
    assert_eq!(original[0].1, copied[0].1);
    assert_ne!(original[0].0, copied[0].0);
    assert_eq!(t.undo(&t.gm).await?.0, StatusCode::NO_CONTENT);
    assert_eq!(names(&t.list(&t.gm).await?), ["Vila"]);

    assert_eq!(code(&t.undo(&t.gm).await?), (409, "undo_scene_in_use"));
    assert_eq!(names(&t.list(&t.gm).await?), ["Vila"]);
    // Deleting it can, and brings the images back.
    t.delete(&scene).await?;
    t.undo(&t.gm).await?;
    assert_eq!(t.images(&scene).await?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn players_load_images_only_of_scenes_they_may_open() -> TestResult {
    let t = table().await?;
    let party = t.scene("Vila").await?;
    let secret = t.scene("Torre").await?;
    let (shown, hidden) = (
        t.upload(&t.gm, "", 70, 70).await?,
        t.upload(&t.gm, "", 70, 70).await?,
    );
    t.place(&party, &shown, 0.0, 0.0).await?;
    t.place(&secret, &hidden, 0.0, 0.0).await?;
    assert_eq!(t.load(&t.ana, &shown).await?, 404);
    t.post(&t.gm, &format!("/{party}/move"), json!({})).await?;
    assert_eq!(t.load(&t.ana, &shown).await?, 200);
    assert_eq!(t.load(&t.ana, &hidden).await?, 404);
    t.patch(&secret, json!({"public": true})).await?;
    assert_eq!(t.load(&t.ana, &hidden).await?, 200);

    // In use: the library keeps it. A deleted scene doesn't count.
    let path = format!("/campaigns/{}/assets/{hidden}", t.game);
    let refused = t.send(&t.gm, Method::DELETE, &path, Value::Null).await?;
    assert_eq!(code(&refused), (409, "asset_in_use"));
    t.delete(&secret).await?;
    assert_eq!(t.load(&t.ana, &hidden).await?, 404);
    let deleted = t.send(&t.gm, Method::DELETE, &path, Value::Null).await?;
    assert_eq!(deleted.0, StatusCode::NO_CONTENT);
    Ok(())
}

#[tokio::test]
async fn image_changes_arrive_live_and_undo_only_at_its_author() -> TestResult {
    let t = table().await?;
    let scene = t.scene("Vila").await?;
    t.post(&t.gm, &format!("/{scene}/move"), json!({})).await?;
    let asset = t.upload(&t.gm, "", 70, 70).await?;
    let first = t.place(&scene, &asset, 0.5, 0.5).await?;
    let addr = t.listen().await?;
    let (mut gm, welcome) = t.connect(addr, &t.gm).await?;
    assert_eq!(welcome["scene"]["images"], json!([first]));
    assert_eq!(welcome["scene"]["undo"], "image_placed");
    let (mut ana, welcome) = t.connect(addr, &t.ana).await?;
    assert_eq!(welcome["scene"]["images"], json!([first]));
    assert_eq!(welcome["scene"]["undo"], Value::Null);

    t.change(&scene, &first, rect(4.0, 0.0, 1.0, 1.0)).await?;
    let event = frames(&mut ana, &["scene_event"]).await?;
    assert_eq!(event["event"]["type"], "images_changed");
    assert_eq!(event["event"]["data"]["images"][0]["rect"]["x"], 4.0);
    let undo = frames(&mut gm, &["scene_event", "scene_undo"]).await?;
    assert_eq!(undo["undo"], "image_moved");

    t.remove(&scene, &[&first]).await?;
    // Right after the change: no undo frame in between for a player.
    let event = frames(&mut ana, &["scene_event"]).await?;
    assert_eq!(event["event"]["type"], "images_removed");
    let undo = frames(&mut gm, &["scene_event", "scene_undo"]).await?;
    assert_eq!(undo["undo"], "image_deleted");
    Ok(())
}

#[tokio::test]
async fn several_images_change_and_are_undone_together() -> TestResult {
    let t = table().await?;
    let scene = t.scene("Vila").await?;
    let asset = t.upload(&t.gm, "", 70, 70).await?;
    let mut images = Vec::new();
    for x in 0..3 {
        images.push(t.place(&scene, &asset, f64::from(x) + 0.5, 0.5).await?);
    }
    let [a, b, c] = &images[..] else {
        return Err("three images".into());
    };
    let placed = t.images(&scene).await?;
    let to = |image: &Value, x: f64| {
        let mut change = rect(x, 5.0, 1.0, 1.0);
        change["image_id"] = image["id"].clone();
        change
    };
    let moved = t
        .change_all(&scene, json!([to(a, 7.0), to(b, 8.0)]))
        .await?;
    assert_eq!(moved.1["images"].as_array().map(Vec::len), Some(2));
    assert_eq!(t.images(&scene).await?[1].1, [8.0, 5.0, 1.0, 1.0]);
    t.undo_in(&scene).await?;
    assert_eq!(t.images(&scene).await?, placed);

    // To the front, keeping their own order.
    let front = |image: &Value| json!({"image_id": image["id"], "order": "front"});
    t.change_all(&scene, json!([front(a), front(b)])).await?;
    let order: Vec<Value> = t
        .images(&scene)
        .await?
        .into_iter()
        .map(|(id, _)| json!(id))
        .collect();
    assert_eq!(order, [c["id"].clone(), a["id"].clone(), b["id"].clone()]);
    t.undo_in(&scene).await?;

    // All or none.
    t.change(&scene, b, json!({"locked": true})).await?;
    let refused = t
        .change_all(&scene, json!([to(a, 7.0), to(b, 8.0)]))
        .await?;
    assert_eq!(code(&refused), (409, "scene_image_locked"));
    assert_eq!(
        code(&t.remove(&scene, &[a, b]).await?),
        (409, "scene_image_locked")
    );
    let ghost = json!({"id": "nope"});
    let missing = t.remove(&scene, &[a, &ghost]).await?;
    assert_eq!(code(&missing), (404, "scene_image_not_found"));
    assert_eq!(t.images(&scene).await?, placed);
    t.undo_in(&scene).await?;

    t.remove(&scene, &[a, b, c]).await?;
    assert_eq!(t.images(&scene).await?, []);
    t.undo_in(&scene).await?;
    assert_eq!(t.images(&scene).await?, placed);
    Ok(())
}

/// Scenes in the database, deleted ones included.
async fn stored(t: &Table) -> Res<Vec<String>> {
    Ok(sqlx::query_scalar("SELECT name FROM scenes ORDER BY name")
        .fetch_all(&t.db)
        .await?)
}

#[tokio::test]
async fn a_deleted_scene_is_erased_when_its_time_runs_out() -> TestResult {
    let ttl = std::time::Duration::from_millis(800);
    let t = table_with(ttl).await?;
    let tower = t.scene("Torre").await?;
    let village = t.scene("Vila").await?;
    let asset = t.upload(&t.gm, "", 70, 70).await?;
    t.place(&village, &asset, 0.0, 0.0).await?;
    let order = json!({"scene_ids": [village, tower]});
    t.post(&t.gm, "/order", order).await?;

    // Brought back in time: the first clock no longer counts, only the second deletion's.
    t.delete(&village).await?;
    let undo = t.list(&t.gm).await?["gm"]["undo"].clone();
    assert_eq!(
        (&undo["action"], &undo["expires"]["total_ms"]),
        (&json!("deleted"), &json!(800))
    );
    let left = undo["expires"]["left_ms"].as_u64().ok_or("no time")?;
    assert!((1..=800).contains(&left), "{left}");
    tokio::time::sleep(ttl / 2).await;
    t.undo(&t.gm).await?;
    t.delete(&village).await?;
    t.patch(&tower, json!({"name": "Farol"})).await?;
    tokio::time::sleep(ttl * 3 / 4).await;
    assert_eq!(stored(&t).await?, ["Farol", "Vila"]);

    let mut waited = 0;
    while stored(&t).await?.len() > 1 {
        waited += 1;
        assert!(waited < 100, "never erased");
        tokio::time::sleep(ttl / 20).await;
    }
    tokio::time::sleep(ttl / 20).await;
    let images: i64 = sqlx::query_scalar("SELECT count(*) FROM scene_images")
        .fetch_one(&t.db)
        .await?;
    assert_eq!(images, 0);
    // What came after the deletion can still be undone, and nothing before it: a late undo
    // must not take back something else.
    let mut undone = 0;
    while t.undo(&t.gm).await?.0 == StatusCode::NO_CONTENT {
        undone += 1;
    }
    assert_eq!(undone, 1);
    assert_eq!(stored(&t).await?, ["Torre"]);

    // Undoing a creation keeps nothing, either.
    t.scene("Beco").await?;
    t.undo(&t.gm).await?;
    assert_eq!(stored(&t).await?, ["Torre"]);
    Ok(())
}
