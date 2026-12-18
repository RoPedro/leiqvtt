//! Chat entries: storage, per-recipient visibility and live delivery (protocol `chat`).
//!
//! Every entry has a visibility (messages are public; rolls carry the roller's choice).
//! [`visible_to`] is the one rule that decides who receives an entry, used both for the
//! history endpoint and for the WebSocket (AGENTS.md rule 4).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use leiqvtt_protocol::{
    CHAT_HISTORY_LIMIT, CHAT_TEXT_MAX, ChatAuthor, ChatBody, ChatEntry, RollVisibility, User,
    UserRole,
};
use sqlx::{Row, SqlitePool};
use tokio::sync::broadcast;

#[derive(Debug, thiserror::Error)]
pub enum ChatError {
    #[error("messages have 1 to {CHAT_TEXT_MAX} characters")]
    TextInvalid,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
    #[error("stored chat entry is not valid JSON: {0}")]
    Corrupt(#[from] serde_json::Error),
}

impl ChatError {
    pub fn code(&self) -> &'static str {
        match self {
            ChatError::TextInvalid => "chat_text_invalid",
            ChatError::Database(_) | ChatError::Corrupt(_) => "internal",
        }
    }
}

/// An entry plus what [`visible_to`] needs.
#[derive(Debug, Clone)]
pub struct Delivery {
    pub entry: ChatEntry,
    pub visibility: RollVisibility,
}

/// Whether `viewer` may see an entry. The admin is the GM of every game.
pub fn visible_to(delivery: &Delivery, viewer: &User) -> bool {
    let own = delivery.entry.author.user_id.as_deref() == Some(viewer.id.as_str());
    match delivery.visibility {
        RollVisibility::Public => true,
        RollVisibility::Gm => own || viewer.role == UserRole::Admin,
        RollVisibility::SelfOnly => own,
    }
}

/// Live delivery: one broadcast channel per game with connected clients.
#[derive(Default)]
pub struct Hub {
    channels: Mutex<HashMap<String, broadcast::Sender<Arc<Delivery>>>>,
}

impl Hub {
    pub fn subscribe(&self, campaign_id: &str) -> broadcast::Receiver<Arc<Delivery>> {
        let mut channels = self.channels.lock().unwrap_or_else(|e| e.into_inner());
        channels
            .entry(campaign_id.to_owned())
            .or_insert_with(|| broadcast::channel(256).0)
            .subscribe()
    }

    fn publish(&self, delivery: Delivery) {
        let mut channels = self.channels.lock().unwrap_or_else(|e| e.into_inner());
        let campaign_id = delivery.entry.campaign_id.clone();
        if let Some(sender) = channels.get(&campaign_id)
            && sender.send(Arc::new(delivery)).is_err()
        {
            // Nobody listening any more.
            channels.remove(&campaign_id);
        }
    }
}

fn visibility_str(visibility: RollVisibility) -> &'static str {
    match visibility {
        RollVisibility::Public => "public",
        RollVisibility::Gm => "gm",
        RollVisibility::SelfOnly => "self",
    }
}

fn role_str(role: UserRole) -> &'static str {
    match role {
        UserRole::Admin => "admin",
        UserRole::Player => "player",
    }
}

/// Stores an entry and delivers it to connected clients.
pub async fn post(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    author: &User,
    body: ChatBody,
    visibility: RollVisibility,
) -> Result<ChatEntry, ChatError> {
    let id = uuid::Uuid::now_v7().to_string();
    let created_at: String = sqlx::query_scalar(
        "INSERT INTO chat_entries (id, campaign_id, author_id, author_name, author_role,
                                   visibility, body, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
         RETURNING created_at",
    )
    .bind(&id)
    .bind(campaign_id)
    .bind(&author.id)
    .bind(&author.display_name)
    .bind(role_str(author.role))
    .bind(visibility_str(visibility))
    .bind(serde_json::to_string(&body)?)
    .fetch_one(pool)
    .await?;
    let entry = ChatEntry {
        id,
        campaign_id: campaign_id.to_owned(),
        author: ChatAuthor {
            user_id: Some(author.id.clone()),
            display_name: author.display_name.clone(),
            role: author.role,
        },
        created_at,
        body,
    };
    hub.publish(Delivery {
        entry: entry.clone(),
        visibility,
    });
    Ok(entry)
}

/// A text message (always public).
pub async fn send_message(
    pool: &SqlitePool,
    hub: &Hub,
    campaign_id: &str,
    author: &User,
    text: &str,
) -> Result<ChatEntry, ChatError> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > CHAT_TEXT_MAX {
        return Err(ChatError::TextInvalid);
    }
    post(
        pool,
        hub,
        campaign_id,
        author,
        ChatBody::Message {
            text: text.to_owned(),
        },
        RollVisibility::Public,
    )
    .await
    .inspect(|_| {
        tracing::debug!(
            "{:?} sent a chat message in game {campaign_id}",
            author.username
        );
    })
}

/// The latest entries `viewer` may see, oldest first.
pub async fn history(
    pool: &SqlitePool,
    campaign_id: &str,
    viewer: &User,
) -> Result<Vec<ChatEntry>, ChatError> {
    // Same rule as `visible_to`, in SQL, so the limit counts only visible entries.
    let rows = sqlx::query(
        "SELECT id, campaign_id, author_id, author_name, author_role, body, created_at
         FROM chat_entries
         WHERE campaign_id = ?
           AND (visibility = 'public' OR author_id = ? OR (visibility = 'gm' AND ?))
         ORDER BY id DESC LIMIT ?",
    )
    .bind(campaign_id)
    .bind(&viewer.id)
    .bind(viewer.role == UserRole::Admin)
    .bind(i64::from(CHAT_HISTORY_LIMIT))
    .fetch_all(pool)
    .await?;
    let mut entries = rows
        .iter()
        .map(|row| -> Result<ChatEntry, ChatError> {
            let role: String = row.try_get("author_role")?;
            let body: String = row.try_get("body")?;
            Ok(ChatEntry {
                id: row.try_get("id")?,
                campaign_id: row.try_get("campaign_id")?,
                author: ChatAuthor {
                    user_id: row.try_get("author_id")?,
                    display_name: row.try_get("author_name")?,
                    role: if role == "admin" {
                        UserRole::Admin
                    } else {
                        UserRole::Player
                    },
                },
                created_at: row.try_get("created_at")?,
                body: serde_json::from_str(&body)?,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    entries.reverse();
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn user(id: &str, role: UserRole) -> User {
        User {
            id: id.into(),
            username: id.into(),
            display_name: id.into(),
            role,
            campaign_id: None,
        }
    }

    fn delivery(author: &str, visibility: RollVisibility) -> Delivery {
        Delivery {
            entry: ChatEntry {
                id: "e".into(),
                campaign_id: "c".into(),
                author: ChatAuthor {
                    user_id: Some(author.into()),
                    display_name: author.into(),
                    role: UserRole::Player,
                },
                created_at: String::new(),
                body: ChatBody::Message { text: "x".into() },
            },
            visibility,
        }
    }

    #[test]
    fn visibility_rules() {
        let (jane, bob, gm) = (
            user("jane", UserRole::Player),
            user("bob", UserRole::Player),
            user("gm", UserRole::Admin),
        );
        let public = delivery("jane", RollVisibility::Public);
        let to_gm = delivery("jane", RollVisibility::Gm);
        let hidden = delivery("jane", RollVisibility::SelfOnly);
        assert!([&jane, &bob, &gm].iter().all(|u| visible_to(&public, u)));
        assert!(visible_to(&to_gm, &jane) && visible_to(&to_gm, &gm) && !visible_to(&to_gm, &bob));
        assert!(
            visible_to(&hidden, &jane) && !visible_to(&hidden, &gm) && !visible_to(&hidden, &bob)
        );
    }
}
