//! **The worker's answers, from its channel to the program** (RFC 070 Handoff B §1.3).
//!
//! `stikk_app::run` answers on a `std::sync::mpsc` channel, which is not a stream: nothing in
//! iced's event loop can wait on it. RFC 065's prototype solved that with a 50 ms beat that drained
//! the channel whether or not anything was there, and RFC 070 Handoff A shipped the same shape —
//! so an idle window woke twenty times a second for ever.
//!
//! **One thread, blocked on the channel.** It takes each answer, puts it in the inbox, and sends
//! one [`Message::Answered`] into a stream the subscription runs. The window wakes when the worker
//! answers and at no other time, and the answer is taken up the moment it lands rather than up to
//! 50 ms later.
//!
//! **Why the answer does not travel in the message.** `iced::Program` needs `Message: Clone`, and
//! `stikk_app::ResponseKind` is not `Clone` — it carries the view-models whole. (`stikk-app` is not
//! this handoff's to change.) So the answer stays in the inbox and the message says *go and look*.
//! It is still one message per answer, which is what §1.3 is about.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};

use iced::futures::channel::mpsc::UnboundedReceiver;
use stikk_app::Response;

use crate::Message;

/// **The channel's end, the inbox, and one bridging thread between them.**
///
/// Cloned into the subscription, which is why it is an `Arc`: the program holds one and the
/// recipe holds another, and they are the same inbox.
#[derive(Debug, Clone)]
pub struct Answers {
    shared: Arc<Shared>,
}

/// What the program and the bridge share.
#[derive(Debug)]
struct Shared {
    /// The worker's channel, until the bridging thread takes it. `None` afterwards, so a second
    /// build of the recipe cannot start a second thread on the same channel.
    source: Mutex<Option<mpsc::Receiver<Response>>>,
    /// What has arrived and not yet been taken up.
    inbox: Mutex<Inbox>,
}

/// The answers waiting, and whether the worker's channel has closed.
#[derive(Debug, Default)]
struct Inbox {
    arrived: VecDeque<Response>,
    worker_stopped: bool,
}

impl Answers {
    /// Wait on `source` — the receiving end of `stikk_app::run`'s channel.
    #[must_use]
    pub fn waiting_on(source: mpsc::Receiver<Response>) -> Self {
        Self {
            shared: Arc::new(Shared {
                source: Mutex::new(Some(source)),
                inbox: Mutex::new(Inbox::default()),
            }),
        }
    }

    /// **An inbox with no worker behind it**, for the headless tests: every fixture is built with
    /// `App::from_state` and answered with `App::apply`, so nothing ever arrives here.
    #[must_use]
    pub fn for_test() -> Self {
        Self::waiting_on(mpsc::channel().1)
    }

    /// The next answer to give the program, or `None` when the inbox is empty.
    ///
    /// **The lock is released before the caller uses the answer**, because `App::apply` sends the
    /// next request and must not run under a lock of this crate's.
    pub(crate) fn next_answer(&self) -> Option<Response> {
        self.locked_inbox().arrived.pop_front()
    }

    /// Whether the worker's channel has closed, which the program surfaces as a fault screen.
    pub(crate) fn worker_has_stopped(&self) -> bool {
        self.locked_inbox().worker_stopped
    }

    /// The inbox, taking a poisoned lock anyway: a panic while one answer was being queued must
    /// not stop the window from taking up the rest.
    fn locked_inbox(&self) -> std::sync::MutexGuard<'_, Inbox> {
        self.shared
            .inbox
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The channel, once. `None` on every later call, and on a poisoned lock.
    fn take_source(&self) -> Option<mpsc::Receiver<Response>> {
        self.shared
            .source
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
    }
}

/// **One bridge per program, and the same one on every re-evaluation of the subscription.**
///
/// iced identifies a subscription by hashing its data and its builder, and re-evaluates
/// `subscription()` after every message. A hash that depended on the channel would be stable too,
/// but a hash that depended on *what is in the inbox* would change constantly — iced would tear the
/// thread down and start another, and the channel's unread answers would go with it. So the
/// identity is the kind, not the contents.
impl std::hash::Hash for Answers {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u8(1);
    }
}

/// **The bridging thread, and the stream it feeds** (§1.3).
///
/// A plain `fn`, because that is what `Subscription::run_with` takes. It is called once, when the
/// recipe first appears; the `take_source` guard is what makes a second call harmless.
///
/// **The concrete receiver, not an `impl Stream`**, so a test can ask it for what has arrived
/// without an async executor: `UnboundedReceiver::try_recv` is a plain method, and the stream iced
/// runs is the same value.
pub(crate) fn bridge(answers: &Answers) -> UnboundedReceiver<Message> {
    let (sender, receiver) = iced::futures::channel::mpsc::unbounded();
    if let Some(source) = answers.take_source() {
        let shared = Arc::clone(&answers.shared);
        let answers = Answers { shared };
        std::thread::spawn(move || {
            loop {
                match source.recv() {
                    Ok(response) => {
                        answers.locked_inbox().arrived.push_back(response);
                        // **The receiver is gone when the window has closed**, which is the one
                        // reason to stop: nothing is left to tell.
                        if sender.unbounded_send(Message::Answered).is_err() {
                            return;
                        }
                    }
                    // The worker dropped its sender: it has stopped, or it panicked and the catch
                    // in `Stikk::new` returned. Either way the program must be told once.
                    Err(mpsc::RecvError) => {
                        answers.locked_inbox().worker_stopped = true;
                        let _ = sender.unbounded_send(Message::Answered);
                        return;
                    }
                }
            }
        });
    }
    receiver
}

#[cfg(test)]
mod tests;
