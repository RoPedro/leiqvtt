//! Live delivery to WebSocket clients: one broadcast channel per game with listeners.
//!
//! Events carry only what each connection needs to decide, for its own user, what to
//! send (AGENTS.md rule 4): chat entries come with their visibility, document events
//! carry an id and each connection re-reads the document as its user may see it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use leiqvtt_protocol::SceneEvent;
use tokio::sync::broadcast;

use crate::chat::Delivery;

#[derive(Debug, Clone)]
pub enum LiveEvent {
    /// Boxed: a chat entry is much larger than the other events.
    Chat(Box<Delivery>),
    /// Created or changed; each connection re-projects it for its user.
    DocumentChanged { document_id: String },
    /// Deleted.
    DocumentRemoved { document_id: String },
    /// The GM revealed a document. `user_ids: None` means every player; `seconds` makes it
    /// temporary.
    DocumentPopup {
        document_id: String,
        user_ids: Option<Vec<String>>,
        seconds: Option<u32>,
    },
    /// A sheet changed; each connection checks its user may still see the document.
    SheetChanged { document_id: String },
    /// The game's name or settings changed.
    CampaignChanged,
    /// The scenes or who is where changed; each connection re-reads its user's view.
    ScenesChanged,
    /// A change inside a scene, for whoever is viewing it.
    SceneEvent {
        scene_id: String,
        seq: i64,
        event: SceneEvent,
    },
    /// What this user can undo in a scene changed.
    SceneUndoChanged { scene_id: String, user_id: String },
    /// The GM connected or left: scenes may have become read-only, or stopped being so.
    GmPresenceChanged,
}

#[derive(Default)]
pub struct Hub {
    channels: Mutex<HashMap<String, broadcast::Sender<Arc<LiveEvent>>>>,
    /// Open connections of each GM: (game, user id) → how many.
    gms: Mutex<HashMap<(String, String), usize>>,
    /// Held from reading a scene until its change is published: clients drop events that
    /// arrive out of order.
    pub scene_writes: tokio::sync::Mutex<()>,
}

/// Counts one GM connection to a game while it lives.
pub struct GmPresence {
    hub: Arc<Hub>,
    key: (String, String),
}

impl GmPresence {
    pub fn enter(hub: Arc<Hub>, campaign_id: &str, user_id: &str) -> Self {
        let key = (campaign_id.to_owned(), user_id.to_owned());
        let first = {
            let mut gms = hub.gms.lock().unwrap_or_else(|e| e.into_inner());
            let count = gms.entry(key.clone()).or_default();
            *count += 1;
            *count == 1
        };
        if first {
            hub.publish(campaign_id, LiveEvent::GmPresenceChanged);
        }
        Self { hub, key }
    }
}

impl Drop for GmPresence {
    fn drop(&mut self) {
        let last = {
            let mut gms = self.hub.gms.lock().unwrap_or_else(|e| e.into_inner());
            let count = gms.get(&self.key).copied().unwrap_or(0);
            if count <= 1 {
                gms.remove(&self.key);
            } else {
                gms.insert(self.key.clone(), count - 1);
            }
            count <= 1
        };
        if last {
            self.hub.publish(&self.key.0, LiveEvent::GmPresenceChanged);
        }
    }
}

impl Hub {
    /// The GMs connected to a game.
    pub fn gms(&self, campaign_id: &str) -> Vec<String> {
        let gms = self.gms.lock().unwrap_or_else(|e| e.into_inner());
        gms.keys()
            .filter(|(game, _)| game == campaign_id)
            .map(|(_, user_id)| user_id.clone())
            .collect()
    }

    pub fn subscribe(&self, campaign_id: &str) -> broadcast::Receiver<Arc<LiveEvent>> {
        let mut channels = self.channels.lock().unwrap_or_else(|e| e.into_inner());
        channels
            .entry(campaign_id.to_owned())
            .or_insert_with(|| broadcast::channel(256).0)
            .subscribe()
    }

    pub fn publish(&self, campaign_id: &str, event: LiveEvent) {
        let mut channels = self.channels.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(sender) = channels.get(campaign_id)
            && sender.send(Arc::new(event)).is_err()
        {
            // Nobody listening any more.
            channels.remove(campaign_id);
        }
    }
}
