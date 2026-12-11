//! The notification worker: one thread that runs every post and withdrawal,
//! in the order they were asked for. A withdrawal never overtakes the post it
//! withdraws, which two independent blocking tasks could, leaving a
//! notification up for an item already resolved. The UI thread only sends.

use super::{Backend, Clicks, Note};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::time::Duration;

/// One job for the worker.
enum Op {
    Post {
        id: String,
        note: Note,
    },
    Withdraw(String),
    /// Answers once every earlier job has run.
    Flush(Sender<()>),
}

/// The worker's inbox. The thread ends when this is dropped.
pub(super) struct Queue {
    ops: Sender<Op>,
}

impl Queue {
    /// Starts the worker on `backend`, reporting clicks on `clicks`. If the
    /// thread can't start, posting does nothing; the in-app prompts remain.
    pub(super) fn start(backend: Arc<dyn Backend>, clicks: Clicks) -> Self {
        let (ops, inbox) = mpsc::channel::<Op>();
        // Not joined: it ends when the inbox closes, which is when the app
        // drops `Attention` at exit, and it holds nothing that needs a join.
        let started = std::thread::Builder::new()
            .name("fernrohr-notify".into())
            .spawn(move || {
                for op in inbox {
                    match op {
                        Op::Post { id, note } => {
                            if let Err(error) = backend.post(&id, &note, &clicks) {
                                log::warn!(
                                    target: "fernrohr::notify",
                                    "the notification {:?} wasn't shown: {error}",
                                    note.title
                                );
                            }
                        }
                        Op::Withdraw(id) => backend.withdraw(&id),
                        Op::Flush(done) => {
                            let _ = done.send(());
                        }
                    }
                }
            });
        if let Err(error) = started {
            log::warn!(target: "fernrohr::notify", "no notification worker: {error}");
        }
        Self { ops }
    }

    pub(super) fn post(&self, id: String, note: Note) {
        // Fails only when the worker never started, which `start` logged.
        let _ = self.ops.send(Op::Post { id, note });
    }

    pub(super) fn withdraw(&self, id: String) {
        let _ = self.ops.send(Op::Withdraw(id));
    }

    /// Waits up to `limit` for every job sent so far to run. `false` on
    /// timeout, or when there is no worker.
    pub(super) fn flush(&self, limit: Duration) -> bool {
        let (done, wait) = mpsc::channel();
        if self.ops.send(Op::Flush(done)).is_err() {
            return false;
        }
        wait.recv_timeout(limit).is_ok()
    }
}
