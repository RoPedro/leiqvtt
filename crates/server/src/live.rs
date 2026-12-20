//! Live delivery to WebSocket clients: one broadcast channel per game with listeners.
//!
//! Events carry only what each connection needs to decide, for its own user, what to
//! send (AGENTS.md rule 4): chat entries come with their visibility, document events
//! carry an id and each connection re-reads the document as its user may see it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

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
}

#[derive(Default)]
pub struct Hub {
    channels: Mutex<HashMap<String, broadcast::Sender<Arc<LiveEvent>>>>,
}

impl Hub {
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
