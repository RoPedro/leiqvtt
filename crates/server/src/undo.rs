//! Undo histories (docs/TODO.md §3.7): each person undoes only their own actions, the last
//! [`LIMIT`] of them, forgotten when the server restarts.

use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};

/// Actions remembered per history.
pub const LIMIT: usize = 50;

/// One history per user and per game or scene.
type Owner = (String, String);

pub struct UndoLog<A> {
    histories: Mutex<HashMap<Owner, VecDeque<A>>>,
}

impl<A> Default for UndoLog<A> {
    fn default() -> Self {
        Self {
            histories: Mutex::new(HashMap::new()),
        }
    }
}

impl<A: Clone> UndoLog<A> {
    fn lock(&self) -> MutexGuard<'_, HashMap<Owner, VecDeque<A>>> {
        self.histories.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `scope`: the game or scene the history is about.
    pub fn push(&self, user_id: &str, scope: &str, action: A) {
        let mut histories = self.lock();
        let history = histories
            .entry((user_id.to_owned(), scope.to_owned()))
            .or_default();
        if history.len() == LIMIT {
            history.pop_front();
        }
        history.push_back(action);
    }

    /// Takes the latest action out of the history.
    pub fn pop(&self, user_id: &str, scope: &str) -> Option<A> {
        self.lock()
            .get_mut(&(user_id.to_owned(), scope.to_owned()))?
            .pop_back()
    }

    /// Whether anyone has something to undo there.
    pub fn any(&self, scope: &str) -> bool {
        self.lock()
            .iter()
            .any(|((_, each), history)| each == scope && !history.is_empty())
    }

    pub fn latest(&self, user_id: &str, scope: &str) -> Option<A> {
        self.lock()
            .get(&(user_id.to_owned(), scope.to_owned()))?
            .back()
            .cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_person_has_their_own_history() {
        let log = UndoLog::default();
        log.push("gm", "game", 1);
        log.push("ana", "game", 2);
        log.push("gm", "other", 3);
        assert_eq!(log.latest("gm", "game"), Some(1));
        assert_eq!(log.pop("gm", "game"), Some(1));
        assert_eq!(log.pop("gm", "game"), None);
        assert_eq!(log.pop("ana", "game"), Some(2));
        assert_eq!(log.pop("gm", "other"), Some(3));
    }

    #[test]
    fn only_the_last_actions_are_kept() {
        let log = UndoLog::default();
        for n in 0..=LIMIT {
            log.push("gm", "game", n);
        }
        let kept: Vec<usize> = std::iter::from_fn(|| log.pop("gm", "game")).collect();
        assert_eq!(kept.len(), LIMIT);
        assert_eq!((kept.first(), kept.last()), (Some(&LIMIT), Some(&1)));
    }
}
