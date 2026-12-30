//! **The app's own state log** (RFC 070 Handoff A §6), for the real-window checks.
//!
//! `STIKK_GUI_LOG=<file>` writes one line after every message: what arrived, and the program's
//! whole state after it. That line is what a nested-compositor run asserts — **recorded state, not
//! pixels**, which is what the owner's GUI rules ask for first — and it is the same line the
//! headless tests read, so a step there checks what a step here checks.
//!
//! **Unset, it writes nothing**, opens no file and formats no line.
//!
//! **`STIKK_GUI_LOG_BEATS=1` records every message, state change or not** — the instrument
//! RFC 070 Handoff B §1.3's idle count needs. Without it a message that changed nothing writes no
//! line, which is what lets a session's `quiet` step assert *"nothing was recorded"*; with it, a
//! thirty-second idle window writes one line per wake-up and the count is the measurement. One
//! session sets it, and no other run does.

use std::io::Write as _;
use std::time::{Duration, Instant};

use stikk_app::{App, Focus, Overlay};

use crate::Message;
use crate::reading::{Report, Viewport};

/// The state log, open or not.
#[derive(Debug)]
pub struct Log {
    file: Option<std::fs::File>,
    last: String,
    beats: bool,
    /// **When the window opened**, so the desktop's first answer can be recorded with the time it
    /// took to arrive (RFC 085 §5.5). The log is built with the program, so this is the program's
    /// own start.
    started: Instant,
}

impl Log {
    /// Open the log named by `STIKK_GUI_LOG`, or hold nothing.
    ///
    /// A path that cannot be created is not an error the user needs: the app is running, and the
    /// log is a measurement instrument. The run's own script checks that the file appeared.
    #[must_use]
    pub fn open() -> Self {
        Self {
            file: std::env::var_os("STIKK_GUI_LOG")
                .and_then(|path| std::fs::File::create(path).ok()),
            last: String::new(),
            beats: std::env::var_os("STIKK_GUI_LOG_BEATS").is_some(),
            started: Instant::now(),
        }
    }

    /// **How long the window has been open** — what the desktop's answer is measured against.
    #[must_use]
    pub fn since_start(&self) -> Duration {
        self.started.elapsed()
    }

    /// Whether anything is being written — so a caller can skip formatting a line nobody reads.
    #[must_use]
    pub fn is_open(&self) -> bool {
        self.file.is_some()
    }

    /// **Record one message and the state it left.**
    ///
    /// `label` names what arrived. When it is empty the line is written only if the state changed,
    /// which is how an answer the worker brought — a screen that finished loading — is recorded
    /// too, rather than only the keys.
    ///
    /// **Unless `STIKK_GUI_LOG_BEATS` is set**, in which case every message writes a line and the
    /// count of them is §1.3's idle measurement.
    pub fn record(
        &mut self,
        label: &str,
        app: &App,
        viewport: &Viewport,
        report: &Report,
        focus: Option<&str>,
    ) {
        let line = state_line(app, viewport, report, focus);
        if label.is_empty() && line == self.last && !self.beats {
            self.last = line;
            return;
        }
        if let Some(file) = self.file.as_mut() {
            let shown = if label.is_empty() { "state" } else { label };
            let _ = writeln!(file, "{shown} | {line}");
        }
        self.last = line;
    }
}

/// **The program's whole state, in one line.**
///
/// The terminal's own golden frames are pixels; this is the GUI's equivalent, and it is deliberately
/// the same shape as RFC 065's prototype wrote, so the prototype's records and this app's can be
/// read side by side.
#[must_use]
pub fn state_line(app: &App, viewport: &Viewport, report: &Report, focus: Option<&str>) -> String {
    let top = match app.top_overlay() {
        Some(overlay) => format!("overlay {:?}", overlay.title().trim()),
        None => format!("focus {}", screen_name(&app.focus())),
    };
    // **The cursor of the card on top, where it has one** (review C2's session found this
    // missing): a record that showed History's cursor under an open palette said `cursor 0` while
    // the palette's own cursor walked its list, which is a reading nobody could check.
    let cursor = match app.top_overlay() {
        Some(Overlay::ActionList {
            cursor, entries, ..
        }) => format!(
            " cursor {cursor} entry {:?}",
            entries.get(*cursor).map(|a| a.name)
        ),
        Some(Overlay::Palette { filter, cursor, .. }) => {
            format!(" cursor {cursor} of {}", app.palette_matching(filter).len())
        }
        Some(
            Overlay::RefPicker { cursor, .. }
            | Overlay::Refusal { cursor, .. }
            | Overlay::Stale { cursor, .. }
            | Overlay::Refusals { cursor, .. },
        ) => format!(" cursor {cursor}"),
        _ => match app.focus() {
            Focus::History(_, cursor) => format!(" cursor {cursor}"),
            _ => String::new(),
        },
    };
    let measured = match report.measured() {
        Some((surface, at_end, above)) => {
            format!("measured {surface:?} at_end {at_end} more_above {above}")
        }
        None => "measured none".to_string(),
    };
    // **The banner, where there is one** (RFC 079 Handoff C §3). An operation the program will not
    // start says why in the banner and closes the card it was asked from -- a blocked commit, for
    // instance, is `CommitPreviewOutcome::Blocked(reason)`, and `apply_commit_preview` pops the
    // card and puts the reason there. Without it in this line a real-window pass sees the card
    // vanish and **cannot tell why**: the nine's pass of 2026-12-07 read
    // `state | focus Trust` where it expected a confirmation, and the program's own explanation
    // was on screen the whole time but nowhere in the record.
    let banner = match app.banner() {
        Some(said) => format!(" | banner {said:?}"),
        None => String::new(),
    };
    // **Where the keyboard's focus really is** (RFC 087 §10.4), in every line rather than only in
    // the one the read itself wrote: a key is followed by a redraw, and a redraw's own reports
    // write lines of their own, so a run that read only the line after a key could be reading a
    // draw report. Every line carries the whole state, and this is part of it.
    //
    // `none` is a stop of Snora's own ring -- a card's text, where `Enter` reaches the program.
    let tree = match focus {
        Some(id) => format!(" | tree-focus {id}"),
        None => " | tree-focus none".to_string(),
    };
    format!(
        "{top}{cursor} | at_end {} more_above {} seen {} | {measured} | {}{banner}{tree}",
        app.at_end(),
        app.more_above(),
        app.seen_whole_card(),
        viewport.line(),
    )
}

/// A screen's own name, as the header line and the records write it.
#[must_use]
pub fn screen_name(focus: &Focus<'_>) -> &'static str {
    match focus {
        Focus::Orientation(_) => "Orientation",
        Focus::Loading(_) => "Loading",
        Focus::History(..) => "History",
        Focus::BlockDetail(..) => "Block detail",
        Focus::Trust(..) => "Trust",
        Focus::Changes(..) => "Changes",
        Focus::Queue(..) => "Queue",
        Focus::PatchDetail(..) => "Patch detail",
        Focus::Compare(..) => "Compare",
        Focus::MergePlan(..) => "Merge plan",
        Focus::Bundle(..) => "Bundle",
        Focus::Verify(..) => "Verify",
    }
}

/// **What a message is, for the state log.**
///
/// In this module and not beside `update`, because it is a record and not a sentence anyone reads
/// on the screen: rule 13's check holds the views to the template table, and this is the one place
/// that writes the words a measured run is asserted on.
#[must_use]
pub fn label(message: &Message, preset: stikk_gui_design::Preset, since_start: Duration) -> String {
    match message {
        Message::Key(key, _, repeat) => {
            format!("key {key:?}{}", if *repeat { " (repeat)" } else { "" })
        }
        Message::Scrolled(..) => "scrolled".to_string(),
        Message::TopShown(..) => "top shown".to_string(),
        // **The size it was measured at is in the line** (RFC 087 F13): a reading dropped because
        // the card was laid out against another size is the thing the state log has to be able to
        // show, and `diagnose.sh` reads exactly this line.
        Message::EndVisible(_, visible, laid_out) => match laid_out {
            Some(size) => format!("end visible {visible} at {}x{}", size.width, size.height),
            None => format!("end visible {visible} at no laid-out size"),
        },
        Message::Press(key) => format!("button {key:?}"),
        // **One frame, with the preset it was drawn in** (RFC 087 §11): the time the window
        // reports for the draw, and the time since the window opened, so a record can be read
        // against the desktop's own answer above without subtracting two clocks.
        Message::Drawn(_) => format!(
            "frame drawn in {}, {} ms after the window opened",
            preset.name(),
            since_start.as_millis()
        ),
        // **Where the last key left focus** (RFC 087 §10.4), read out of the live tree. `none`
        // is a stop of Snora's own ring -- the card's text, where `Enter` reaches the program --
        // and not a failure to read.
        Message::FocusInTree(id) => match id {
            Some(id) => format!("focus in tree {id}"),
            None => "focus in tree none".to_string(),
        },
        Message::RunStep(step) => format!("step {step}"),
        Message::Filter(typed) => format!("filter {typed:?}"),
        // **So a record shows why a key did nothing** (review C4): a composition is the one
        // state in which the window ignores a key a reader pressed.
        Message::Composing(composing) => format!("composing {composing}"),
        // **What the card did to keep its cursor in sight** (review C2), in the record, so a
        // running window can be read for it as well as measured for it.
        Message::CardFollowedCursor(follow) => format!(
            "the card followed its cursor to {:.0}, the row at {:.0} in a viewport {:.0} tall",
            follow.offset.y, follow.row.y, follow.viewport.height
        ),
        // **And what a page key or an end key did to it** (RFC 082 Handoff B §4), in the same
        // record and for the same reason: a reader's report of a key that seemed to do nothing is
        // answerable from the log, with the numbers the window measured.
        Message::CardMoved(moved) => format!(
            "the card moved {:+.0} to {:.0} of {:.0}{}",
            moved.by(),
            moved.offset.y,
            moved.furthest(),
            if moved.at_the_end() {
                ", at its end"
            } else if moved.at_the_start() {
                ", at its start"
            } else {
                ""
            }
        ),
        Message::WindowSize(size) => format!("window {}x{}", size.width, size.height),
        Message::ScaleFactor(scale) => format!("scale {scale}"),
        Message::LaidOut(size) => format!("laid out {}x{}", size.width, size.height),
        // **What the desktop said, and how long it took to say it** (RFC 085 §5.5). Both of its
        // answers are recorded whether or not rule 3 used them: a reader whose desktop asks for
        // more contrast and whose configuration names a level sees no change, and the record is
        // where that is answerable.
        //
        // **The preset named is the one that was drawing when the answer arrived** -- this label
        // is written before the message is applied, which is what makes it the measurement RFC 085
        // §6 asks for: *what drew before the desktop answered*. What it became is the preset of
        // every line after it.
        Message::SystemAppearance(desktop) => {
            format!(
                "desktop appearance: {}, {} more contrast, {} ms after the window opened; it was \
                 drawing {}",
                desktop.scheme(),
                if desktop.more_contrast() {
                    "asks for"
                } else {
                    "does not ask for"
                },
                since_start.as_millis(),
                preset.name()
            )
        }
        // **Nameless on purpose**: a beat, an answer and the opening script's own step are not
        // things a reader does, so they leave a line only when they changed the state (see
        // `Log::record`) -- which is how a screen the worker finished loading is still recorded.
        Message::Tick | Message::Answered | Message::OpeningStep | Message::Ignored => {
            String::new()
        }
    }
}
