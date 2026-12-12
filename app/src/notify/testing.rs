//! Test-only: a notification backend that records every post and withdrawal,
//! and can click what it showed, for any module's tests.

use super::{Backend, Clicks, Note};
use gpui_kit::App;
use parking_lot::Mutex;
use std::sync::Arc;

/// One call a backend received.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Call {
    Post { id: String, note: Note },
    Withdraw(String),
}

#[derive(Default)]
pub(crate) struct Recorder {
    calls: Mutex<Vec<Call>>,
    clicks: Mutex<Option<Clicks>>,
}

impl Recorder {
    /// Every call so far, in order.
    pub(crate) fn calls(&self) -> Vec<Call> {
        self.calls.lock().clone()
    }

    /// Every note posted so far.
    pub(crate) fn posted(&self) -> Vec<Note> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Post { note, .. } => Some(note),
                Call::Withdraw(_) => None,
            })
            .collect()
    }

    /// The identifier of every post so far.
    pub(crate) fn posted_ids(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Post { id, .. } => Some(id),
                Call::Withdraw(_) => None,
            })
            .collect()
    }

    /// Every identifier withdrawn so far.
    pub(crate) fn withdrawn(&self) -> Vec<String> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Withdraw(id) => Some(id),
                Call::Post { .. } => None,
            })
            .collect()
    }

    /// Reports a click on the notification `id`, as a platform would.
    pub(crate) fn click(&self, id: &str) {
        let clicks = self.clicks.lock().clone().expect("something was posted");
        clicks
            .send(id.to_string())
            .expect("the click drain is running");
    }
}

impl Backend for Recorder {
    fn post(&self, id: &str, note: &Note, clicks: &Clicks) -> Result<(), String> {
        self.clicks.lock().get_or_insert_with(|| clicks.clone());
        self.calls.lock().push(Call::Post {
            id: id.to_string(),
            note: note.clone(),
        });
        Ok(())
    }

    fn withdraw(&self, id: &str) {
        self.calls.lock().push(Call::Withdraw(id.to_string()));
    }
}

/// Starts the registry on a fresh [`Recorder`], with Fernrohr in the
/// background, and returns it.
pub(crate) fn record(cx: &mut App) -> Arc<Recorder> {
    let recorder = Arc::new(Recorder::default());
    let backend: Arc<dyn Backend> = recorder.clone();
    super::set_backend(backend, cx);
    super::set_test_active(false, cx);
    recorder
}
