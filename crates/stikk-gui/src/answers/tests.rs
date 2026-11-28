//! **The bridge, with no beat running** (RFC 070 Handoff B §1.3, level H).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::mpsc;
use std::time::{Duration, Instant};

use stikk_app::{Response, ResponseKind};

use super::{Answers, bridge};
use crate::{Message, Settings, Stikk, harness};

/// What the bridge has sent, waited for with a bound.
///
/// The bridging thread is a real thread, so the first ask can be a few microseconds early. The
/// bound is generous and the normal path leaves on the first turn; a bridge that never sends is a
/// failure the test has to be able to report rather than hang on.
fn sent(stream: &mut iced::futures::channel::mpsc::UnboundedReceiver<Message>) -> Option<Message> {
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        if let Ok(message) = stream.try_recv() {
            return Some(message);
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    None
}

/// **A worker answer reaches the program with no beat running** (§1.3).
///
/// The program asks for the History, the worker answers on its channel, and the only message in
/// the whole test is the one the bridge sent. **No `Message::Tick` is ever sent**, which is the
/// point: under Handoff A's shape this screen arrived because a 50 ms beat happened to drain the
/// channel, and nothing else would have woken the window at all.
#[test]
fn a_worker_answer_reaches_the_program_with_no_beat() {
    let (worker, answered) = mpsc::channel::<Response>();
    let answers = Answers::waiting_on(answered);
    let mut stream = bridge(&answers);

    let settings = Settings::opening("/repo");
    let (app, requests) = harness::loaded();
    let mut stikk = Stikk::for_test_with_answers(app, &settings, answers);
    stikk.app_mut_for_test().open_history();
    let seq = requests
        .try_recv()
        .expect("asking for the History sends a request")
        .seq;
    assert_eq!(
        crate::log::screen_name(&stikk.app().focus()),
        "Loading",
        "the screen is waiting for the answer"
    );

    worker
        .send(Response {
            seq,
            kind: ResponseKind::History(Ok(harness::history_view())),
        })
        .expect("the bridge is listening");

    assert!(
        matches!(sent(&mut stream), Some(Message::Answered)),
        "the bridge sends one message when an answer arrives"
    );
    let _ = stikk.update(Message::Answered);
    assert_eq!(
        crate::log::screen_name(&stikk.app().focus()),
        "History",
        "the answer reached the program, woken and not beaten"
    );
}

/// **One message per answer**, and the inbox gives them up in the order they arrived.
#[test]
fn two_answers_are_two_messages_and_keep_their_order() {
    let (worker, answered) = mpsc::channel::<Response>();
    let answers = Answers::waiting_on(answered);
    let mut stream = bridge(&answers);
    for seq in [7, 8] {
        worker
            .send(Response {
                seq,
                kind: ResponseKind::History(Ok(harness::history_view())),
            })
            .expect("the bridge is listening");
    }
    assert!(matches!(sent(&mut stream), Some(Message::Answered)));
    assert!(matches!(sent(&mut stream), Some(Message::Answered)));
    assert_eq!(answers.next_answer().map(|r| r.seq), Some(7));
    assert_eq!(answers.next_answer().map(|r| r.seq), Some(8));
    assert!(answers.next_answer().is_none());
    assert!(
        !answers.worker_has_stopped(),
        "the worker is still holding its end"
    );
}

/// **A worker that stops is one message too** — the fault screen's own path (`ER-04`), which the
/// beat used to discover by finding the channel disconnected.
#[test]
fn a_worker_that_drops_its_channel_wakes_the_window_once() {
    let (worker, answered) = mpsc::channel::<Response>();
    let answers = Answers::waiting_on(answered);
    let mut stream = bridge(&answers);
    drop(worker);
    assert!(matches!(sent(&mut stream), Some(Message::Answered)));
    assert!(answers.worker_has_stopped());

    let settings = Settings::opening("/repo");
    let mut stikk = Stikk::for_test_with_answers(harness::on_orientation(), &settings, answers);
    let _ = stikk.update(Message::Answered);
    assert!(
        stikk.app().fault().is_some(),
        "the program says the worker has stopped"
    );
}

/// **The bridge is one thread, however often the subscription is re-evaluated.**
///
/// iced hashes a recipe's data to decide whether it is the same subscription; a second build must
/// not start a second thread on the same channel, or two readers would race for every answer.
#[test]
fn the_channel_is_bridged_once_however_often_the_recipe_is_built() {
    let (worker, answered) = mpsc::channel::<Response>();
    let answers = Answers::waiting_on(answered);
    let mut first = bridge(&answers);
    let mut second = bridge(&answers);
    worker
        .send(Response {
            seq: 1,
            kind: ResponseKind::History(Ok(harness::history_view())),
        })
        .expect("the bridge is listening");
    assert!(
        matches!(sent(&mut first), Some(Message::Answered)),
        "the first build owns the channel"
    );
    assert!(
        second.try_recv().is_err(),
        "the second build has no thread and sends nothing"
    );
    // And the hash is the same either way, which is what keeps iced from rebuilding it.
    assert_eq!(hash_of(&answers), hash_of(&answers.clone()));
}

fn hash_of(answers: &Answers) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    answers.hash(&mut hasher);
    hasher.finish()
}
