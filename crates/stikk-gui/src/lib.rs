//! **stikk's desktop app** (RFC 070), built to RFC 069's rules.
//!
//! It draws `stikk_app::App` — the one program both front ends drive (RFC 067) — and **adds no
//! behaviour of its own**. Everything it shows, every key it takes and every reading it reports
//! goes through the program's own types, exactly as the terminal does.
//!
//! # The seam, in four pieces
//!
//! | Piece | Where | Rule |
//! |---|---|---|
//! | iced's key events to `stikk_app::Intent` | [`keys::dispatch`] | 6, 7 |
//! | what the drawing measured, to `stikk_app::Reading` | [`reading::Report`] | 8 |
//! | the program's state, in one line, for a run's record | [`log::state_line`] | — |
//! | the look | the `stikk-gui-design` crate | 1 |
//!
//! # What this crate never does
//!
//! - **It names no colour, size, font or Snora style.** Those are `stikk-gui-design`'s, and a
//!   source check holds it (rule 1's test).
//! - **It draws no writing card yet, and never takes one as read** (RFC 079 decision 2). Its keys
//!   reach the whole catalog, so a writing card does *open* — and each one is drawn as a single
//!   sentence saying the terminal draws it. **A card drawn that way has no reading sensors**, so
//!   the program never takes it as read and its confirm gate holds: nothing in the desktop app
//!   changes a repository until Handoffs B and C draw these cards. The sentence this bullet used to
//!   carry — *"It opens no card that writes"* — was the opposite of what was measured (RFC 079 F3).
//! - **It is not published.** `publish = false`, and the release builds `-p stikk`.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[cfg(test)]
pub mod harness;
#[cfg(test)]
mod rules;

pub mod answers;
pub mod card;
pub mod cursor;
pub mod keys;
pub mod log;
pub mod reading;
pub mod shell;
pub mod text;
pub mod theme;
pub mod view;
pub mod words;

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use iced::keyboard::{self, Modifiers};
use iced::widget::scrollable;
use iced::{Element, Subscription, Task};
use stikk_app::{
    App, Direction, Effect, Intent, Overlay, Reading, Request, Response, Session, Surface,
};
use stikk_core::Key as CatalogKey;
use stikk_core::text::{identifier, inert};
use stikk_gui_design::{Overrides, Preset};

use crate::answers::{Answers, bridge};

/// The widget id of the card's own frame, so a measurement can tell the card from the page the
/// scrim covers behind it.
pub const CARD_FRAME: &str = "card-frame";
/// The widget id of the card's way out — the control a card's focus settles on (rule 6).
pub const CARD_EXIT: &str = "card-exit";

/// **The row a card's cursor is on**, which is the entry of a card a reader chooses from
/// (Handoff D §3.1). One id, because one row is selected at a time.
pub const CARD_ROW: &str = "card-row";

/// **The window's own palette entries** (RFC 070 Handoff D's review, C3).
///
/// The theme's chooser has no key and no hint, by §2's decision, so **the palette is the only way
/// to it** — and the palette is the program's list. The program is given these entries, lists and
/// filters them beside the catalog's own, and hands back the id of the one chosen; it never runs
/// one. `window.zones` is deliberately absent: Snora answers `F6` before this app is asked, so a
/// row here would be one that does nothing. The zoom keys are absent too — they have keys and
/// hints already, and this is for the entries that have neither.
pub(crate) fn window_entries() -> &'static [&'static stikk_core::Action] {
    static ENTRIES: std::sync::OnceLock<Vec<&'static stikk_core::Action>> =
        std::sync::OnceLock::new();
    ENTRIES
        .get_or_init(|| {
            stikk_core::actions::desktops_own()
                .iter()
                .filter(|action| theme_of(action.id).is_some())
                .collect()
        })
        .as_slice()
}

/// **Which preset one of those entries chooses**, and `None` for an id that is not one of them.
///
/// The one place that reads these ids, and the reason the window can be handed an id it does not
/// know without anything happening.
fn theme_of(id: &str) -> Option<stikk_state::config::Theme> {
    match id {
        "window.theme-system" => Some(stikk_state::config::Theme::System),
        "window.theme-light" => Some(stikk_state::config::Theme::Light),
        "window.theme-dark" => Some(stikk_state::config::Theme::Dark),
        "window.theme-high-contrast" => Some(stikk_state::config::Theme::HighContrast),
        _ => None,
    }
}

/// **The box around the row the cursor is on**, so a measurement can find the row by its id:
/// iced's `button` reports `container(None, bounds)` and never the id it was given
/// (`iced_widget-0.14.2/src/button.rs:264`), and a container reports its own (`container.rs:287`).
/// [`crate::cursor`] uses it to keep the cursor inside the card.
pub const CARD_ROW_BOX: &str = "card-row-box";

/// **The one text field this app draws** (decision 7): the palette's filter, a tier-three-typed
/// confirmation's own field, and — from Handoff C — every text prompt.
///
/// One id, because one field is on screen at a time: a card is the top layer, and no card draws
/// two. The id is what rule 6's focus step names when a card whose entry is its field opens.
pub const CARD_FILTER: &str = "card-filter";

/// **The control that leaves a confirmation without confirming** (decision 4). Reached by Tab:
/// a confirmation's entry is its text, not a control, so nothing here has focus when it opens.
pub const CARD_BACK: &str = "card-back";

/// **The control that confirms** (decision 4). Unavailable until the card has been read to its
/// end, with the reason drawn beside it (rule 10).
pub const CARD_CONFIRM: &str = "card-confirm";

/// **The box an unavailable Confirm occupies**, named so that what measures the drawing can see
/// it.
///
/// A control the keyboard cannot reach reports no box of its own: Snora's control asks the
/// operation for `focusable` only while it has an `on_press`
/// (`snora-interaction-0.67.0/src/control.rs`, `Control::operate`), and iced's own `button` never
/// does at all. Rule 3 holds **a text inside a control** to the label floor and every other text
/// to the content floor, and it decides which from the tree.
///
/// **What this box carries has changed, and it still carries it** (RFC 087 decision 3, 2026-12-30).
/// It was the label: stikk's own disabled style drew the seal's consent `"Confirm"` at 5.27 : 1 at
/// `light_aaa`, above the label floor it was styled for and below the content floor, so without
/// this box rule 3 read it as content and failed it. That style is gone — Snora 0.77's own draws
/// the same label at **7.62 : 1**, which clears the content floor too.
///
/// **It is the slash that needs the box now.** From 0.77 an unavailable control draws a slash
/// beside its label, in the edge's colour: a mark of the control's own, held to the mark floor and
/// belonging to no role of rule 2's table. Rule 3 and rule 2 both find it by **where it is** -- a
/// text inside this box and inside no `stikk_gui_design::CONTROL_LABEL` -- and at 3.38 : 1 it would
/// fail a label's 4.5 and a content text's 7 alike. Knowing it by the character it draws would turn
/// rule 2 off for every `/` this app writes, which is what
/// `rules::a_slash_this_app_writes_is_still_a_text` refuses.
///
/// Drawn in every build, as one container around the control that is already there, because a view
/// that draws one tree for a measurement and another for a reader measures nothing.
pub const CARD_CONFIRM_UNAVAILABLE: &str = "card-confirm-unavailable";

/// **The seal consent's checkbox** (decision 5), which is a control reached by Tab. Its toggle is
/// the program's own consent intent, by click or by the catalog's key.
pub const CARD_CONSENT: &str = "card-consent";
/// The widget id of the scrollable a card's text is drawn in, which `Effect::Scroll` moves.
pub const CARD_SCROLL: &str = "card-scroll";
/// The widget id of the scrollable a screen's body is drawn in.
pub const BODY_SCROLL: &str = "body-scroll";

/// **The scale factor the app draws at**: the measurement instrument when a run set one, and
/// otherwise the zoom step (rule 5).
#[must_use]
fn scale_of(zoom: stikk_state::Zoom, scale: Option<f32>) -> f32 {
    scale.unwrap_or_else(|| f32::from(zoom.percent()) / 100.0)
}

/// **How far one `Effect::Scroll` moves a card**, in logical pixels: one line of `body` text at its
/// own line height, which is the terminal's one row.
fn line_height(tokens: &stikk_gui_design::Tokens) -> f32 {
    tokens.typography.body.size * tokens.typography.body.line_height
}

/// **What a launch decided**, before any window exists.
///
/// Everything the app reads from its environment is read once, here, by whoever launches it — so
/// the program value itself reads nothing and every test can state the whole launch in one
/// literal (the lesson RFC 059's `theme::Environment` wrote down for the terminal).
#[derive(Debug, Clone)]
pub struct Settings {
    /// The repository to open: the working directory, or the path given on the command line.
    pub repo: PathBuf,
    /// Where this repository may be remembered, or `None` for a launch that remembers nothing.
    pub session: Option<Session>,
    /// The preset choice the user's configuration asked for.
    pub theme: stikk_state::config::Theme,
    /// **stikk's zoom** (rule 5, §2): the step the user's configuration remembered, which the zoom
    /// keys then move.
    pub zoom: stikk_state::Zoom,
    /// **Where a setting may be remembered** (§3), or `None` for a launch that remembers nothing.
    ///
    /// Read once, by whoever launches: the program value resolves no path and reads no
    /// environment, which is what lets a test state a whole launch in one literal — and what keeps
    /// `cargo test` from writing the user's own configuration file. `None` is not a failure and
    /// says nothing to the reader; a path that cannot be written is (rule 9).
    pub config: Option<PathBuf>,
    /// **`STIKK_GUI_SCALE`, the measurement instrument**, or `None` for an ordinary launch.
    ///
    /// A measured run needs a scale rule 5 does not offer a user — Handoff A's reading sequence is
    /// at 250 %, where the Glossary overflows the window — so the run states it instead of pressing
    /// a key nobody has. **It wins over [`Self::zoom`] until the first zoom key**, which takes the
    /// app back to the four steps: the keys and the instrument cannot both own the number, and the
    /// one a reader pressed is the one to obey.
    pub scale: Option<f32>,
    /// stikk's overrides over Snora's defaults. A shipped build passes [`Overrides::stikk`]; a test
    /// turns one off to show the guard that rule names failing.
    pub overrides: Overrides,
    /// **An opening script: catalog keys to run, one per beat, through the ordinary message path.**
    ///
    /// A measured run has to reach a screen or a card, and the owner's GUI rules send keys only
    /// when the keyboard is what is being measured — for a layout or a reading sequence it is not.
    /// Each step leaves through the same `Message::Press` a pointer press produces, so the state
    /// log records it exactly as it records a key, and a run can assert the card it reached.
    ///
    /// **A shipped launch passes none**, and the binary has no way to set it.
    pub opening: Vec<CatalogKey>,
}

impl Settings {
    /// A launch that opens `repo` with everything else at its default.
    #[must_use]
    pub fn opening(repo: impl Into<PathBuf>) -> Self {
        Self {
            repo: repo.into(),
            session: None,
            theme: stikk_state::config::Theme::default(),
            zoom: stikk_state::Zoom::default(),
            config: None,
            scale: None,
            overrides: Overrides::stikk(),
            opening: Vec::new(),
        }
    }
}

/// Every message the desktop app can receive.
#[derive(Debug, Clone)]
pub enum Message {
    /// **The card followed its cursor** (review C2): what the window measured, and where it put
    /// the card.
    ///
    /// The operation answers it rather than keeping it to itself, so the state log records every
    /// follow — a running window says *"the card followed its cursor to 540"* — and a measurement
    /// can read the real numbers from a real layout instead of inferring them from pixels, which
    /// would depend on how a runner rasterises a one-pixel border.
    CardFollowedCursor(cursor::Follow),
    /// **A page key or an end key moved the card** (RFC 082 Handoff B §4): what the window
    /// measured, and where the card now stands.
    ///
    /// Answered for [`Self::CardFollowedCursor`]'s reason: the state log records every page a
    /// reader turns -- *"the card moved +2905 to 2905 of 2905, at its end"*, which is the line
    /// RFC 082 Handoff B §6's own run records -- and a
    /// measurement reads the numbers from the layout that moved it.
    CardMoved(cursor::Moved),
    /// **One frame, as the window drew it** (RFC 087 §11, decision 7).
    ///
    /// `iced::window::frames()` reports the redraw the window has just performed
    /// (`iced_runtime-0.14.0/src/window.rs:208` subscribes to `window::Event::RedrawRequested`,
    /// which iced publishes **from the draw itself**, not from a message asking for one), so the
    /// line this writes is tied to a frame that really went to the screen. That is what RFC 085's
    /// first-frame question needs: *which preset drew before the desktop answered.*
    ///
    /// **Subscribed only while `STIKK_GUI_LOG` is set** ([`Stikk::subscription`]), so a shipped
    /// launch neither subscribes nor formats a line.
    Drawn(Instant),
    /// **Which control the live tree has focus on** (RFC 087 §10.4), as an operation read it
    /// back after a key.
    ///
    /// Answered for [`Self::CardFollowedCursor`]'s reason, and for one of its own: **Tab is
    /// Snora's** (decision 11), so the window asks `snora::keyboard::focus_zone` to move focus and
    /// is never told where the cycle put it. `Stikk::focus` is only where **this window** last put
    /// focus itself. A record of what a real Tab did therefore has to be read out of the tree, as
    /// the window's own focus task reads it.
    ///
    /// `None` is a real answer: a card's own text is a stop in Snora's ring, and at that stop no
    /// control is focused -- which is how `Enter` reaches the program.
    ///
    /// **Asked for only while `STIKK_GUI_LOG` is set**, and after a key or a press alone, so a
    /// shipped launch runs no operation for it at all.
    FocusInTree(Option<String>),
    /// **Whether an input method is composing a character right now** (rule 6, review C4).
    ///
    /// `true` while a non-empty pre-edit stands. Rule 6 forbids acting on a key during a
    /// composition, and the raw event stream — which this window reads so that a captured
    /// Escape still reaches it — is where a composition is visible.
    Composing(bool),
    /// **What the palette's filter holds now** (Handoff D §3).
    ///
    /// The filter is the **program's** state, as it is in the terminal, so the window turns what
    /// the field reports into the intents the program already answers — a backspace for each
    /// character gone, an input for each one added. **Nothing in `stikk-app` changed.**
    Filter(String),
    /// **A next step on a card that stopped the reader** (Handoff D §3.1), by its place in the
    /// card's list.
    ///
    /// The program's cursor is the selection, and the window moves it to the step the reader
    /// pressed before activating it — so a step run by Tab and Enter and one run by `↑↓` and
    /// Enter are the same act, and **nothing in `stikk-app` had to change** to tell them apart.
    RunStep(usize),
    /// A key press, from iced's own event loop.
    Key(keyboard::Key, Modifiers, bool),
    /// The program's clock, for its silent change check (RFC 031 §5) — **and nothing else**
    /// (RFC 070 Handoff B §1.3). The worker's answers arrive on [`Message::Answered`].
    Tick,
    /// **The worker has answered**, and the bridging thread has put the answer in the inbox.
    ///
    /// The answer itself does not travel in the message: `stikk_app::ResponseKind` is not `Clone`
    /// and `Message` must be, so the bridge leaves it in [`Answers`] and this says *go and look*.
    /// One message per answer either way, which is the whole point of §1.3.
    Answered,
    /// The next step of a test launch's opening script. A shipped launch has no script and this
    /// never arrives.
    OpeningStep,
    /// A card's or a screen's viewport moved, for the surface it was drawn for, **and the size
    /// that drawing was laid out against** (RFC 087 F13).
    Scrolled(Surface, scrollable::Viewport, Option<iced::Size>),
    /// A surface's first line was laid out: it is on screen. Carries the size that drawing was
    /// laid out against.
    TopShown(Surface, Option<iced::Size>),
    /// A surface's last line came into view, or left it. Carries the size that drawing was laid
    /// out against.
    ///
    /// **Why the size travels with the reading** (RFC 087 F13, review v2 §2): `reading.rs`'s rule
    /// is that nothing is reported for a layout the window has not answered for, and the viewport
    /// alone cannot keep it. The `LaidOut` message is the first of a draw, so by the time this
    /// one is measured the viewport is confirmed -- while the card this came from was laid out
    /// before that size was known. Measured on Snora 0.77: a commit card laid out at its content's
    /// full height, 3 537.8 px inside a 514 x 3 537.8 viewport, reported its end visible on frame
    /// 1 and the program's latch kept it.
    EndVisible(Surface, bool, Option<iced::Size>),
    /// A control was pressed with the pointer: the same catalog key a key press would run.
    Press(CatalogKey),
    /// The window's own logical size, from the window (rule 8).
    WindowSize(iced::Size),
    /// The display's own scale factor, from the window (rule 8).
    ScaleFactor(f32),
    /// The size the shell's root was laid out at (rule 8).
    LaidOut(iced::Size),
    /// **What the desktop says about how it wants things drawn** (rule 3, RFC 085 decision 2):
    /// its colour scheme and whether it asks for more contrast, both from Snora's own reader.
    SystemAppearance(theme::Desktop),
    /// A message with no effect, so a subscription can map an event it does not use.
    Ignored,
}

/// **The desktop app's own state**: the program, the worker, and what the drawing has learned.
pub struct Stikk {
    app: App,
    answers: Answers,
    worker_alive: bool,
    choice: theme::Choice,
    overrides: Overrides,
    /// The zoom step the window is drawing at (rule 5), and what §3's writer remembers.
    zoom: stikk_state::Zoom,
    /// The measurement instrument, until the first zoom key clears it. See [`Settings::scale`].
    scale: Option<f32>,
    /// Where a setting is remembered, or `None` for a launch that remembers nothing (§3).
    config: Option<PathBuf>,
    viewport: reading::Viewport,
    report: reading::Report,
    log: log::Log,
    /// **The window's own word to the reader**, about the window (rule 9): the zoom is at its
    /// largest, or it could not be remembered. The program's banner is the program's, and a zoom
    /// is nothing `stikk_app::App` knows about, so this is the one notice the front end owns.
    notice: Option<String>,
    /// Where focus is, by widget id — settled after every update and by nothing else (rule 6).
    focus: Option<&'static str>,
    /// **Where focus really is**, as an operation last read it (RFC 087 §10.4). See
    /// [`Stikk::focus_in_tree`].
    focus_in_tree: Option<String>,
    /// Where focus was before the card on top opened, to return it when that card closes (rule 6).
    focus_before_card: Vec<Option<&'static str>>,
    /// What is left of the opening script, taken one step per beat.
    opening: std::collections::VecDeque<CatalogKey>,
    /// **Whether an input method is composing right now** (rule 6, review C4): no key is acted
    /// on while it is, because the keys of a composition belong to the composition.
    composing: bool,
    /// **The last thing the card did to follow its cursor** (review C2), as the operation
    /// measured it. `None` until a cursor has moved on a card.
    followed: Option<cursor::Follow>,
    /// **Where the last page key or end key left the card** (§4), for the state log and for a
    /// measurement that must read a real layout rather than a picture.
    moved: Option<cursor::Moved>,
}

/// **What the window makes of one raw event** (rule 6; Handoff D §3.1 and the review's C4).
///
/// **Every key press, and Escape even when a widget took it.** `keyboard::listen` answers only
/// what no widget captured (`iced_futures-0.14.0/src/keyboard.rs:14`), and a focused `text_input`
/// captures Escape to unfocus itself — so the palette's own field swallowed the key a reader
/// presses to leave, and the card stayed open. **Measured in the real window** (`r8-the-cards`,
/// step 26), which is RFC 065's W3 arriving in this app.
///
/// So the raw stream is read instead, and a captured key is acted on **only when it is Escape**:
/// everything else a widget took belongs to that widget, and letting a captured Backspace through
/// would delete the character the field had already deleted.
///
/// **And whether an input method is composing** (review C4): winit's `Ime::Preedit` arrives as
/// `Event::InputMethod(Preedit(..))` (`iced_winit-0.14.1/src/conversion.rs:320-328`). A non-empty
/// pre-edit is a composition in progress; an empty one is iced's own *"preedit was cleared"*,
/// which is also what arrives immediately before a `Commit`
/// (`iced_core-0.14.0/src/input_method.rs:167-179`).
///
/// A named function rather than a closure, so what it decides can be measured.
fn from_event(event: &iced::Event, status: iced::event::Status) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::KeyPressed {
            key,
            modifiers,
            repeat,
            ..
        }) => {
            let escape = *key == keyboard::Key::Named(keyboard::key::Named::Escape);
            (status == iced::event::Status::Ignored || escape)
                .then(|| Message::Key(key.clone(), *modifiers, *repeat))
        }
        iced::Event::InputMethod(event) => Some(Message::Composing(matches!(
            event,
            iced::advanced::input_method::Event::Preedit(content, _) if !content.is_empty()
        ))),
        _ => None,
    }
}

/// **Which control the live tree has focus on**, read as the window's own focus task reads the
/// tree (RFC 087 §10.4) -- see [`Message::FocusInTree`] for why a record of Tab needs this.
///
/// **It always finishes with an answer.** `iced::widget::operation::focusable::find_focused` is an
/// `Operation<Id>` that finishes with nothing when nothing is focused, and a task that yields no
/// message would leave a key's record silently empty -- which is exactly the stop a card's text
/// holds. This records `None` instead, so every key has a line.
fn read_focus() -> Task<Message> {
    use iced::advanced::widget::{Id, Operation, operation};

    #[derive(Default)]
    struct Find(Option<String>);

    impl Operation<Option<String>> for Find {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Option<String>>)) {
            // Into the children, always: a control is always under something.
            operate(self);
        }

        fn container(&mut self, _id: Option<&Id>, _bounds: iced::Rectangle) {}

        fn focusable(
            &mut self,
            id: Option<&Id>,
            _bounds: iced::Rectangle,
            state: &mut dyn operation::Focusable,
        ) {
            if state.is_focused() {
                self.0 = Some(match id {
                    Some(id) => format!("{id:?}"),
                    None => "a control with no id".to_string(),
                });
            }
        }

        fn finish(&self) -> operation::Outcome<Option<String>> {
            operation::Outcome::Some(self.0.clone())
        }
    }

    // `iced::advanced::widget::operate` is `iced_runtime::task::widget`, re-exported: `iced`'s
    // own `operation` module offers only the typed helpers, and none of them reads the tree.
    iced::advanced::widget::operate(Find::default()).map(Message::FocusInTree)
}

impl Stikk {
    /// **Open a repository and start the worker.**
    ///
    /// Two tasks go out at once, and both are the window answering for itself (rule 8): its own
    /// size, and the desktop's light-or-dark setting.
    pub fn new(settings: Settings) -> (Self, Task<Message>) {
        let (req_tx, req_rx) = mpsc::channel::<Request>();
        let (res_tx, res_rx) = mpsc::channel::<Response>();
        let repo = settings.repo.clone();
        std::thread::spawn(move || {
            let backend = stikk_prikk::CliBackend::new();
            // Caught here, not propagated: a worker panic must surface as a fault screen (ER-04),
            // never a crash of the window. Either way `res_tx` is dropped when this closure
            // returns, which the drain observes as a disconnected channel.
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                stikk_app::run(&backend, &repo, req_rx, res_tx);
            }));
        });
        let mut app = App::open(settings.repo, settings.session, req_tx);
        // **The window's own palette entries, given once** (review C3).
        app.front_end_offers(window_entries());
        let stikk = Self {
            app,
            answers: Answers::waiting_on(res_rx),
            worker_alive: true,
            choice: theme::Choice::from_config(settings.theme),
            overrides: settings.overrides,
            zoom: settings.zoom,
            scale: settings.scale,
            config: settings.config,
            viewport: reading::Viewport::new(scale_of(settings.zoom, settings.scale)),
            report: reading::Report::default(),
            log: log::Log::open(),
            focus: None,
            focus_in_tree: None,
            focus_before_card: Vec::new(),
            notice: None,
            opening: settings.opening.into_iter().collect(),
            composing: false,
            followed: None,
            moved: None,
        };
        (
            stikk,
            Task::batch([
                // **Ask the window how big it really is, and at what scale** — not what stikk
                // asked for at launch. Rule 8 reports nothing until both have answered.
                iced::window::latest()
                    .and_then(iced::window::size)
                    .map(Message::WindowSize),
                iced::window::latest()
                    .and_then(iced::window::scale_factor)
                    .map(Message::ScaleFactor),
            ]),
        )
    }

    /// The tokens the app is drawing with.
    #[must_use]
    pub fn tokens(&self) -> stikk_gui_design::Tokens {
        stikk_gui_design::tokens(self.preset(), self.overrides)
    }

    /// The preset the app is drawing with (rule 3).
    #[must_use]
    pub fn preset(&self) -> Preset {
        self.choice.preset()
    }

    /// The program, for a test that asserts its state after a key.
    #[must_use]
    pub fn app(&self) -> &App {
        &self.app
    }

    /// **prikk's parsed minor version**, or 0 while Orientation has not arrived.
    ///
    /// A fact, not a claim: the decisions banded on it live in `stikk-core` (Handoff C §3), and
    /// this is where the window reads the number they are computed from — as the terminal's shell
    /// reads the same field for its own views.
    #[must_use]
    pub fn prikk_minor(&self) -> u32 {
        match self.app.state() {
            stikk_app::OrientationState::Loaded(view) => view.prikk_minor,
            stikk_app::OrientationState::Loading | stikk_app::OrientationState::Failed(_) => 0,
        }
    }

    /// **Which control the live tree had focus on when it was last read** (RFC 087 §10.4).
    ///
    /// [`Stikk::focus`] is where **this window** last put focus; this is where focus **is**, which
    /// after a Tab only the tree knows (see [`Message::FocusInTree`]). `None` means either nothing
    /// is focused -- a real stop of Snora's ring -- or that nothing has been read yet, which is
    /// every launch that is not recording.
    #[must_use]
    pub fn focus_in_tree(&self) -> Option<&str> {
        self.focus_in_tree.as_deref()
    }

    /// Where focus is, by widget id — what rule 6's focus-return test reads.
    #[must_use]
    pub fn focus(&self) -> Option<&'static str> {
        self.focus
    }

    /// What the front end knows about the window it is drawing in (rule 8).
    #[must_use]
    pub fn viewport(&self) -> &reading::Viewport {
        &self.viewport
    }

    /// Who decided the preset that is drawing (rule 3).
    #[must_use]
    pub fn theme_choice(&self) -> theme::Choice {
        self.choice
    }

    /// One state line, as the log writes it — so a test asserts exactly what a run records.
    #[must_use]
    pub fn state_line(&self) -> String {
        log::state_line(
            &self.app,
            &self.viewport,
            &self.report,
            self.focus_in_tree.as_deref(),
        )
    }

    /// **One message.**
    pub fn update(&mut self, message: Message) -> Task<Message> {
        let label = log::label(&message, self.preset(), self.log.since_start());
        // **A notice is about the last thing the reader did**, so the next thing they do clears it
        // — exactly as the program clears its own banner on the next action.
        let key_or_press = matches!(message, Message::Key(..) | Message::Press(_));
        // **A frame is where a Tab shows up** (§10.4): the key itself is answered inside the view
        // and captured, so the frame Snora asks for after it is the first thing this window hears.
        let drawn = matches!(message, Message::Drawn(_));
        if key_or_press {
            self.notice = None;
        }
        let layer_before = self.app.top_card().map(|(_, surface)| surface);
        let cursor_before = self.cursor_in_card();
        let task = self.apply(message);
        // **Focus settles here, and nowhere else** (rule 6): one step, after the update, comparing
        // the top layer before and after. No open or close site touches focus.
        let focus_task = self.settle_focus(layer_before);
        // **And so does the card's own scroll** (review C2): one step, after the update, when the
        // cursor the reader moves has moved. Running it on every message instead would undo a
        // reader's own scrolling on the next tick.
        let in_view_task = if self.cursor_in_card() == cursor_before {
            Task::none()
        } else {
            cursor::keep_in_view(CARD_ROW_BOX, CARD_SCROLL)
        };
        if self.app.should_quit() {
            return iced::exit();
        }
        if self.log.is_open() {
            self.log.record(
                &label,
                &self.app,
                &self.viewport,
                &self.report,
                self.focus_in_tree.as_deref(),
            );
        }
        // **And the control focus landed on, read back** (§10.4), after everything the key asked
        // for -- including the focus this window settles itself. Chained, not batched: an
        // operation run before the task that moves focus would record where focus was.
        let read_focus = if self.log.is_open() && (key_or_press || drawn) {
            read_focus()
        } else {
            Task::none()
        };
        Task::batch([task, focus_task, in_view_task]).chain(read_focus)
    }

    /// The message itself.
    fn apply(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::CardFollowedCursor(follow) => {
                self.followed = Some(follow);
                Task::none()
            }
            Message::CardMoved(moved) => {
                self.moved = Some(moved);
                Task::none()
            }
            Message::Composing(composing) => {
                self.composing = composing;
                Task::none()
            }
            // **Nothing to do but be recorded** (§11): the line `log::label` writes for it is the
            // whole point of the message. A frame is not a change to the program.
            Message::Drawn(_) => Task::none(),
            // **Nothing to do but be recorded** (§10.4): the line `log::label` writes for it is
            // the whole point of the message.
            Message::FocusInTree(id) => {
                self.focus_in_tree = id;
                Task::none()
            }
            Message::Key(key, modifiers, repeat) => self.key(&key, modifiers, repeat),
            // **The program's own clock, and nothing else** (§1.3): five seconds, for
            // `App::tick`'s silent change check (RFC 031 §5).
            Message::Tick => {
                self.app.tick(Instant::now());
                Task::none()
            }
            // **An answer, taken up when it arrives** (§1.3).
            Message::Answered => {
                self.drain();
                Task::none()
            }
            // One step per beat, so each is applied to a program that has reacted to the one
            // before it — and to whatever the worker answered in between.
            Message::OpeningStep => match self.opening.pop_front() {
                Some(key) => Task::done(Message::Press(key)),
                None => Task::none(),
            },
            Message::Scrolled(surface, viewport, laid_out) => {
                let above = viewport.absolute_offset().y > 0.5;
                self.measure(surface, laid_out, None, Some(above));
                Task::none()
            }
            Message::TopShown(surface, laid_out) => {
                self.measure(surface, laid_out, None, None);
                Task::none()
            }
            Message::EndVisible(surface, visible, laid_out) => {
                self.measure(surface, laid_out, Some(visible), None);
                Task::none()
            }
            Message::Press(key) => match stikk_core::actions::by_key(key) {
                Some(action) => self.act_on(Intent::Run(action)),
                None => Task::none(),
            },
            // **A next step the reader pressed** (Handoff D §3.1): the program's cursor is the
            // selection on every card, so the window moves it to the step that was pressed and
            // then activates it — the same two intents a reader's `↑↓` and `Enter` would send.
            Message::RunStep(step) => {
                let Some(at) = self.step_cursor() else {
                    return Task::none();
                };
                for _ in at..step {
                    let _ = self.app.handle(Intent::Down);
                }
                for _ in step..at {
                    let _ = self.app.handle(Intent::Up);
                }
                // **The catalog's own `Enter`**, so a step pressed and a step chosen with the
                // keyboard run by the very same path.
                if let Some(select) = stikk_core::actions::by_key(stikk_core::Key::Enter) {
                    let _ = self.app.handle(Intent::Run(select));
                }
                Task::none()
            }
            Message::Filter(typed) => {
                let Some(now) = self.filter() else {
                    return Task::none();
                };
                // **The common prefix stays**: what is behind it is deleted and what the reader
                // typed is put in its place, which is one backspace and one input per character
                // for the ordinary case of typing or deleting at the end.
                let keep = now
                    .chars()
                    .zip(typed.chars())
                    .take_while(|(a, b)| a == b)
                    .count();
                for _ in keep..now.chars().count() {
                    let _ = self.app.handle(Intent::Backspace);
                }
                for ch in typed.chars().skip(keep) {
                    let _ = self.app.handle(Intent::Input(ch));
                }
                Task::none()
            }
            Message::WindowSize(size) => {
                self.viewport.window = Some(size);
                Task::none()
            }
            Message::ScaleFactor(scale) => {
                self.viewport.scale = Some(scale);
                Task::none()
            }
            Message::LaidOut(size) => {
                self.viewport.laid_out = Some(size);
                Task::none()
            }
            Message::SystemAppearance(desktop) => {
                let _ = self.choice.desktop_says(desktop);
                Task::none()
            }
            Message::Ignored => Task::none(),
        }
    }

    /// **One key press, through the program** (rules 6 and 7).
    ///
    /// Snora's own keyboard comes first and stikk adds no model beside it: Tab moves between
    /// controls -- answered by `render` itself, before the key is a message here (RFC 087
    /// decision 11) -- and F6 between the frame's zones. What is left is a catalog key.
    fn key(&mut self, key: &keyboard::Key, modifiers: Modifiers, repeat: bool) -> Task<Message> {
        // **Never during an input-method composition** (rule 6, review C4).
        //
        // A reader composing a character is pressing keys *at the composition*, and `Escape`
        // among them means *abandon what I am composing* — not *close this card*. The window
        // reads the raw event stream so that a captured `Escape` still reaches it, which is
        // exactly the path that would otherwise take this key away from the input method.
        //
        // **What the window knows is what iced tells it**: a non-empty pre-edit is a composition
        // in progress. Whether the key reaches the window at all is the platform's business —
        // under Wayland's `text-input-v3` the input method consumes it and no key event is sent,
        // and on Windows it arrives as the `Process` key (`iced_core-0.14.0/src/keyboard/key.rs:326`,
        // W3's own `VK_PROCESSKEY`) — so this is the guard for the platform that sends it anyway.
        if self.composing {
            return Task::none();
        }
        // **The window's own keys first** (rule 5, §2). `Ctrl+0` would otherwise reach the
        // catalog's letter map as `0`, and `Ctrl+-` as `-`.
        if let Some(zoom) = keys::zoom(key, modifiers) {
            // **Held down, it does not walk the range**: four steps is a choice, not a slider, and
            // a reader holding `Ctrl +` would be at 150 % before they let go.
            if repeat {
                return Task::none();
            }
            return self.zoom_to(zoom);
        }
        // **Tab is Snora's, and this window asks nothing about it** (RFC 087 decision 11, F11).
        //
        // `snora::keyboard::traverse` stood here and answered Tab, Shift+Tab, F6 and Escape. From
        // 0.77 `render` answers Tab and Shift+Tab itself, inside the view, before the key reaches
        // the window at all -- so the call was a second answer to a key that had already been
        // answered, and it is deprecated (removed in 0.80). **Nothing stands in its place**: this
        // window's whole view is `render`'s, so `answer_tab` is not what it is for.
        if let Some(cycle) = snora::keyboard::cycle_zones(key.clone(), modifiers) {
            return snora::keyboard::focus_zone(cycle);
        }
        let intent = keys::dispatch(key, modifiers, self.app.wants_text_input());
        if matches!(intent, Intent::None) {
            return Task::none();
        }
        // **A key held down moves, and does nothing else** (rule 6, and `keys::repeats`'s own
        // documentation): the real window measured one `Enter` and thirty-five repeats of it
        // walking the app through four screens.
        if repeat && !keys::repeats(&intent) {
            return Task::none();
        }
        self.act_on(intent)
    }

    /// **What the program asked for, carried out** — the one place an [`Effect`] is answered, so
    /// a key and a press on a control cannot answer one differently (review C3 found them doing
    /// exactly that: the press path dropped every effect on the floor).
    fn act_on(&mut self, intent: Intent) -> Task<Message> {
        let scrolls = self.app.top_card().is_some();
        match self.app.handle(intent) {
            // **A row the window itself put in the palette** (review C3): the program has handed
            // back the id it was given, and this is the only place that knows what one means.
            Effect::FrontEnd(id) => match theme_of(id) {
                Some(theme) => self.choose_theme(theme),
                None => Task::none(),
            },
            Effect::Scroll { direction, by, .. } => {
                let line = line_height(&self.tokens());
                let id = if scrolls { CARD_SCROLL } else { BODY_SCROLL };
                match by {
                    // **A row, as it has been since RFC 070 Handoff B**: iced's plain `scroll_by`,
                    // one line of the app's own text at the current zoom.
                    stikk_app::Step::Row => {
                        let step = match direction {
                            Direction::Up => -line,
                            Direction::Down => line,
                        };
                        iced::widget::operation::scroll_by(
                            id,
                            scrollable::AbsoluteOffset { x: 0.0, y: step },
                        )
                    }
                    // **A page and an end are measured** (RFC 082 Handoff B §4): a page is what
                    // the reader sees less one line, and only the running window knows what that
                    // is -- `cursor::move_through` reads it from the scrollable iced laid out,
                    // never from the window's size.
                    by => cursor::move_through(id, direction, by, line),
                }
            }
            Effect::None => Task::none(),
        }
    }

    /// **One zoom key** (rule 5, §2): the next step, applied, remembered, and said when it cannot
    /// be either.
    ///
    /// **The viewport's confirmation is withdrawn** (rule 8): a zoom changes the size the app lays
    /// out against, so until the window has answered for itself again nothing may be reported as
    /// read. A card the program has already seen whole **stays** seen — that latch is the
    /// program's, and this touches only what the front end knows.
    ///
    /// **The window keeps its size**: iced's scale factor changes the viewport inside the window
    /// and not the window, which is what rule 5 means by bigger text.
    fn zoom_to(&mut self, key: stikk_core::ZoomKey) -> Task<Message> {
        let wanted = match key {
            stikk_core::ZoomKey::In => self.zoom.larger(),
            stikk_core::ZoomKey::Out => self.zoom.smaller(),
            // Reset is never refused: at 100 % already, it is simply 100 % again.
            stikk_core::ZoomKey::Reset => Some(stikk_state::Zoom::default()),
        };
        let Some(wanted) = wanted else {
            // **Nothing happened, so the window says so** (rule 9): a key that silently does
            // nothing is the confusion this project exists to prevent.
            self.notice = Some(
                match key {
                    stikk_core::ZoomKey::In => words::Say::ZoomLargest,
                    _ => words::Say::ZoomSmallest,
                }
                .template()
                .to_string(),
            );
            return Task::none();
        };
        if wanted == self.zoom && self.scale.is_none() {
            return Task::none();
        }
        self.zoom = wanted;
        // The instrument and the keys cannot both own the number; the key a reader pressed wins.
        self.scale = None;
        self.viewport = reading::Viewport::new(self.scale_factor());
        self.report = reading::Report::default();
        // **A launch that remembers nothing says nothing**: that is what it was asked for.
        if let Some(path) = self.config.clone()
            && let Err(error) = stikk_state::config::remember_in(
                &path,
                stikk_state::config::Setting::Zoom(wanted),
                Some(self.app.repo()),
            )
        {
            // **The zoom still applies** (§3): this is a convenience store, and a store that
            // cannot be written is no reason to refuse a reader the size they asked for.
            self.notice = Some(words::Say::ZoomNotRemembered.fill(&[
                ("percent", &wanted.percent().to_string()),
                // The system's own words, under the prose rule (threat model C-T2a).
                ("reason", &inert(&error.to_string())),
            ]));
        }
        // **Ask the window again**, because its logical size has changed under the new scale and
        // rule 8 reports nothing until it has answered.
        Task::batch([
            iced::window::latest()
                .and_then(iced::window::size)
                .map(Message::WindowSize),
            iced::window::latest()
                .and_then(iced::window::scale_factor)
                .map(Message::ScaleFactor),
        ])
    }

    /// **The one place a `Reading` reaches the program** (rule 8).
    ///
    /// `laid_out` is the size the drawing this message came from was laid out against, which
    /// [`reading::Report::measure`] compares with the size the window has confirmed.
    fn measure(
        &mut self,
        surface: Surface,
        laid_out: Option<iced::Size>,
        end_visible: Option<bool>,
        above: Option<bool>,
    ) {
        if let Some(reading) =
            self.report
                .measure(&self.viewport, surface, laid_out, end_visible, above)
        {
            self.app.report_reading(reading);
        }
    }

    /// **Where focus goes after an update** (rule 6).
    ///
    /// A card that reaches the top takes focus on its own entry — which is **never a control that
    /// starts a change**: in this handoff every card is read-only, so the entry is the way out. A
    /// card that closes gives focus back to wherever it was before it opened.
    fn settle_focus(&mut self, before: Option<Surface>) -> Task<Message> {
        let after = self.app.top_card().map(|(_, surface)| surface);
        if before == after {
            return Task::none();
        }
        // **The entry the card on top actually has**, which for a card that draws no control is
        // none: focus then settles nowhere, and every catalog key keeps reaching the program.
        let entry = self
            .app
            .top_card()
            .and_then(|(overlay, _)| card::entry_of(overlay));
        match (before, after) {
            (None, Some(_)) => {
                self.focus_before_card.push(self.focus);
                self.focus = entry;
                Self::focus_on(entry)
            }
            (Some(_), None) => {
                self.focus = self.focus_before_card.pop().flatten();
                Self::focus_on(self.focus)
            }
            // One card replaced by another: the new card's entry, and the focus to return to is
            // still the one the first card remembered.
            (Some(_), Some(_)) => {
                self.focus = entry;
                Self::focus_on(entry)
            }
            (None, None) => Task::none(),
        }
    }

    /// **Which row the card on top has its cursor on**, and `None` when no card is open or the
    /// card on top is one that is read rather than chosen from.
    fn cursor_in_card(&self) -> Option<usize> {
        match self.app.top_card()?.0 {
            Overlay::ActionList { cursor, .. }
            | Overlay::Palette { cursor, .. }
            | Overlay::RefPicker { cursor, .. } => Some(*cursor),
            _ => None,
        }
    }

    /// Put focus on a widget, or on nothing.
    fn focus_on(id: Option<&'static str>) -> Task<Message> {
        match id {
            Some(id) => iced::widget::operation::focus(id),
            None => Task::none(),
        }
    }

    /// **Take up whatever the worker has answered**, from the inbox the bridging thread fills.
    ///
    /// Called when [`Message::Answered`] says there is something there, and not on a beat. The
    /// lock is taken once per answer and released before the program is given it, because
    /// `App::apply` can send the next request and must never run under this crate's lock.
    fn drain(&mut self) {
        if !self.worker_alive {
            return;
        }
        loop {
            let next = self.answers.next_answer();
            match next {
                Some(response) => self.app.apply(response),
                None => break,
            }
        }
        if self.answers.worker_has_stopped() {
            self.app.worker_stopped();
            self.worker_alive = false;
        }
    }

    /// The events the app listens to.
    ///
    /// **Woken, not beaten** (RFC 070 Handoff B §1.3). RFC 065's prototype took the worker's
    /// answers up on a 50 ms beat, because `stikk_app::run` answers on a `std::sync::mpsc`
    /// channel, which is not a stream. The beat is gone: one bridging thread blocks on that
    /// channel and sends [`Message::Answered`] when an answer arrives, so an idle window wakes six
    /// times in thirty seconds instead of six hundred — and an answer is taken up the moment it
    /// lands rather than up to 50 ms later.
    ///
    /// **The five-second timer stays**, because `App::tick`'s silent change check is a clock and
    /// not an event (RFC 031 §5).
    ///
    /// **The 50 ms beat survives in one place only:** while a test launch's opening script still
    /// has steps, which today is the window probe and nothing else — a `session.sh` run has no
    /// opening script, because the app has no environment variable that opens a screen. A shipped
    /// launch has none either, so it never has that subscription; the probe keeps the timing its
    /// evidence was taken at, and the program still reacts to one step — and to whatever the
    /// worker answered — before the next arrives.
    pub fn subscription(&self) -> Subscription<Message> {
        let mut events = vec![
            // **Every key press, and Escape even when a widget took it** (rule 6, Handoff D §3.1).
            //
            // `keyboard::listen` answers only what no widget captured
            // (`iced_futures-0.14.0/src/keyboard.rs:14`), and a focused `text_input` captures
            // Escape to unfocus itself — so the palette's own field swallowed the key a reader
            // presses to leave, and the card stayed open. **Measured in the real window**
            // (`r8-the-cards`, step 26), which is RFC 065's W3 arriving in this app.
            //
            // So the raw stream is read instead, and a captured key is acted on **only when it is
            // Escape**: everything else a widget took belongs to that widget, and letting a
            // captured Backspace through would delete the character the field had already
            // deleted.
            iced::event::listen_with(|event, status, _window| from_event(&event, status)),
            Subscription::run_with(self.answers.clone(), bridge),
            iced::time::every(Duration::from_secs(5)).map(|_| Message::Tick),
            // Every resize, so no record can quote a size the window no longer had — and so rule
            // 8's confirmation is withdrawn the moment the window changes under it.
            iced::window::resize_events().map(|(_, size)| Message::WindowSize(size)),
            // **What the desktop says about how it wants things drawn** (rule 3, amended
            // 2026-11-28; RFC 085 decision 2): **one subscription, for both the first answer and
            // every change after it**, and the only place this app reads the desktop.
            //
            // It replaces `iced::system::theme()` at launch and `theme_changes()` while the app is
            // open: Snora's page says to read the system once, because two readers of one setting
            // can disagree for a moment and the window would be drawn by whichever spoke last.
            // The first item arrives when the desktop has answered, and **until then the
            // configuration's own answer stands** — a desktop that never answers gives no item and
            // holds nothing up.
            //
            // `iced_test`'s emulator drops `Action::System` with a `TODO`
            // (`emulator.rs:262-265`) and runs no subscription, so nothing here resolves headless
            // — which is why rule 3's H tests go through the message instead (RFC 070 F4).
            snora::system::appearance_changes()
                .map(|said| Message::SystemAppearance(theme::Desktop::of(said))),
        ];
        // **Every frame the window draws** (§11), and **only while the log is open**: a shipped
        // launch subscribes to nothing here, which is what decision 7 asks to be shown.
        //
        // It is also what makes §10.4's focus record readable at all: **Tab never reaches this
        // window** (decision 11 -- `render` answers it inside the view and the event is captured,
        // measured in the real window), so there is no key message to hang a focus read on. A frame
        // there is: Snora's own move asks for a redraw after it, so the frame that follows a Tab
        // carries where the ring left focus.
        if self.log.is_open() {
            events.push(iced::window::frames().map(Message::Drawn));
        }
        if !self.opening.is_empty() {
            events.push(iced::time::every(Duration::from_millis(50)).map(|_| Message::OpeningStep));
        }
        Subscription::batch(events)
    }

    /// The whole window.
    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        shell::view(self)
    }

    /// The preset's `iced::Theme`, so stock iced widgets and the window's background follow it.
    #[must_use]
    pub fn theme(&self) -> iced::Theme {
        stikk_gui_design::theme(self.preset(), self.overrides)
    }

    /// stikk's zoom, as iced's scale factor.
    #[must_use]
    pub fn scale_factor(&self) -> f32 {
        scale_of(self.zoom, self.scale)
    }

    /// **The keys a reader has here** (rule 7, §2): the program's own, and then the window's.
    ///
    /// The program knows nothing about a zoom, so the three zoom entries cannot come through
    /// `App::keys_here` — they are not in the catalog's shared table at all. They are read from the
    /// catalog here (`actions::desktops_own`), not written out: this is still one catalog, and the
    /// window keeps no list of its own.
    ///
    /// **Last, because they rank lowest** (§2): what a reader came to the screen for is read
    /// first, and a short line drops the size of its text before it drops the work.
    #[must_use]
    pub fn keys_here(&self) -> Vec<&'static stikk_core::Action> {
        let mut here = self.app.keys_here();
        // **The key line is for keys** (Handoff D §2). The catalog marks an entry as belonging
        // here with a hint — `actions::keys_here` filters the shared table the same way — and the
        // window's own table now holds entries a reader finds by name instead: a row on the key
        // line with no key beside it would be one they cannot act on.
        here.extend(
            stikk_core::actions::desktops_own()
                .iter()
                .filter(|action| action.hint.is_some()),
        );
        here
    }

    /// **What the field on the card on top holds**, or `None` when the card on top has no field.
    ///
    /// **`Message::Filter` is answered from here**, so a card missing from this match loses every
    /// character typed into it: the field publishes what it now holds, the program's own copy
    /// never moves, and the next draw puts the field back to that copy. The window then keeps
    /// **only the last character typed**. Measured in the real window on the typed confirmation
    /// (RFC 079 Handoff B, R, 2026-12-05): the state log read `filter "m"` and then `filter "2"`
    /// for a field typed `m2`, and a name typed correctly was refused.
    ///
    /// **So this match is the one list of cards that take text**, and it is held to the program's
    /// own answer: `every_card_that_wants_text_has_a_field_here` asserts it against
    /// `App::wants_text_input` over every `Overlay`, because two lists of the same thing is how
    /// the defect above got in.
    #[must_use]
    pub fn filter(&self) -> Option<&str> {
        use stikk_app::Overlay;
        match self.app.top_card()? {
            (Overlay::Palette { filter, .. }, _) => Some(filter),
            // **A typed confirmation's name is typed text** (decision 7), and so is every one of
            // decision 7's nine prompts (Handoff C §1).
            (Overlay::Confirmation { tier, typed, .. }, _)
                if *tier == stikk_model::Tier::ThreeTyped =>
            {
                Some(typed)
            }
            (
                Overlay::CommitMessage { typed, .. }
                | Overlay::UndoMessage { typed, .. }
                | Overlay::TagMessage { typed, .. }
                | Overlay::RefName { typed, .. }
                | Overlay::BundlePath { typed }
                | Overlay::ExportPath { typed, .. }
                | Overlay::SavePath { typed, .. }
                | Overlay::TrustPublicKey { typed, .. }
                | Overlay::TrustKeyId { typed, .. },
                _,
            ) => Some(typed),
            _ => None,
        }
    }

    /// **Where the cursor is on a card that offers next steps** (Handoff D §3.1), or `None` on a
    /// card that offers none.
    ///
    /// Read from the card itself, which is public state the window already draws from — so
    /// pressing a step needs nothing new of `stikk-app`.
    fn step_cursor(&self) -> Option<usize> {
        match self.app.top_card()? {
            (
                stikk_app::Overlay::Refusal { cursor, .. }
                | stikk_app::Overlay::Stale { cursor, .. },
                _,
            ) => Some(*cursor),
            _ => None,
        }
    }

    /// **The reader chose a preset** (Handoff D §2): it draws at once, and it is written to the
    /// configuration so the next launch — and the terminal — reads the same answer.
    ///
    /// **The write is a convenience, and its failure is not a refusal** (B §3's rule for the
    /// zoom): the preset applies either way, and the window says what could not be remembered.
    pub fn choose_theme(&mut self, theme: stikk_state::config::Theme) -> Task<Message> {
        self.choice.chose(theme);
        self.remember_theme(theme);
        Task::none()
    }

    /// **The shape without the write**, which §2's failing run needs: the preset applies to this
    /// drawing and to nothing after it. Nothing in a shipped build calls it.
    #[cfg(test)]
    pub fn choose_theme_without_remembering(&mut self, theme: stikk_state::config::Theme) {
        self.choice.chose(theme);
    }

    /// Write the chosen preset into the configuration file, where there is one.
    fn remember_theme(&mut self, theme: stikk_state::config::Theme) {
        if let Some(path) = self.config.clone()
            && let Err(error) = stikk_state::config::remember_in(
                &path,
                stikk_state::config::Setting::Theme(theme),
                Some(self.app.repo()),
            )
        {
            self.notice = Some(words::Say::ThemeNotRemembered.fill(&[
                // The system's own words, under the prose rule (threat model C-T2a).
                ("error", &stikk_core::text::inert(&error.to_string())),
            ]));
        } else {
            self.notice = None;
        }
    }

    /// **What the card last did to follow its cursor** (review C2), as the operation measured it
    /// in the running layout.
    #[must_use]
    pub fn followed(&self) -> Option<cursor::Follow> {
        self.followed
    }

    /// **Where the last page or end key left the card** (§4), as the operation that moved it
    /// measured.
    #[must_use]
    pub fn moved(&self) -> Option<cursor::Moved> {
        self.moved
    }

    /// The zoom step the window is drawing at (rule 5).
    #[must_use]
    pub fn zoom(&self) -> stikk_state::Zoom {
        self.zoom
    }

    /// **The window's own notice**, or `None` (rule 9). See [`Stikk::notice`].
    #[must_use]
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The window's title.
    #[must_use]
    pub fn title(&self) -> String {
        words::Say::Header.fill(&[(
            "repository",
            &identifier(&self.app.repo().display().to_string()),
        )])
    }

    /// **The app in an explicit state, with no worker and no prikk** — tests only.
    ///
    /// The headless level has to run on all three CI runners, where prikk is not installed, so
    /// every fixture is built with `App::from_state` and answered with `App::apply`. That is what
    /// `stikk-app`'s `test-fixtures` feature exists for, and what `stikk-tui`'s own tests do.
    #[cfg(test)]
    #[must_use]
    pub fn for_test(app: App, settings: &Settings) -> Self {
        let mut app = app;
        // The same offer the shipped window makes, so a measurement sees the palette a reader
        // sees (review C3).
        app.front_end_offers(window_entries());
        Self {
            app,
            answers: Answers::for_test(),
            worker_alive: false,
            choice: theme::Choice::from_config(settings.theme),
            overrides: settings.overrides,
            zoom: settings.zoom,
            scale: settings.scale,
            config: settings.config.clone(),
            viewport: reading::Viewport::new(scale_of(settings.zoom, settings.scale)),
            report: reading::Report::default(),
            log: log::Log::open(),
            focus: None,
            focus_in_tree: None,
            focus_before_card: Vec::new(),
            notice: None,
            opening: settings.opening.iter().copied().collect(),
            composing: false,
            followed: None,
            moved: None,
        }
    }

    /// **The app with a worker channel the test owns** (§1.3's bridge test).
    ///
    /// The one difference from [`Stikk::for_test`] is that the worker is held to be alive, so
    /// [`Message::Answered`] is acted on rather than ignored.
    #[cfg(test)]
    #[must_use]
    pub fn for_test_with_answers(app: App, settings: &Settings, answers: Answers) -> Self {
        Self {
            worker_alive: true,
            answers,
            ..Self::for_test(app, settings)
        }
    }

    /// The program itself, for a test that drives it rather than the drawing.
    #[cfg(test)]
    pub fn app_mut_for_test(&mut self) -> &mut App {
        &mut self.app
    }

    /// **A reading offered to the program with no condition at all** — the shape a front end that
    /// reports at once has, which is what rule 8's condition refuses. Tests only.
    #[cfg(test)]
    pub fn report_reading_without_the_condition(&mut self, reading: Reading) {
        self.app.report_reading(reading);
    }

    /// Put a card on the stack directly, through the program's own test fixture, **and settle
    /// focus as the window does when a card opens**.
    ///
    /// **The settling is not decoration** (RFC 079 Handoff C §0.1). Without it this pushed the
    /// card on the program and left `self.focus` as it was — `None` — so every test that opened
    /// a card this way measured a window with focus nowhere. Handoff B's entry-and-focus test
    /// could not see that, because its assertion was satisfied by the card drawing *any*
    /// control; strengthened to name the control, it failed on the second card in its own list
    /// and this is why.
    ///
    /// `close_card_without_settling_for_test` is the counterfactual, and stays as it is: a run
    /// that needs a card closed with focus untouched asks for it by name.
    #[cfg(test)]
    pub fn push_card_for_test(&mut self, overlay: stikk_app::Overlay) {
        let before = self.app.top_card().map(|(_, surface)| surface);
        self.app.push_overlay_for_test(overlay);
        drop(self.settle_focus(before));
    }

    /// **Focus where the card already on top would have put it**, for a fixture that arrives with
    /// one open.
    ///
    /// The shipped window never needs this: it starts with no card, and every card it opens goes
    /// through `update`, which settles focus. A fixture that hands over a program with a card
    /// already on the stack skips that, and `Screen::open` calls this so the drawing is in the
    /// state a window would be in — which is what §0.1's assertion reads.
    #[cfg(test)]
    pub fn settle_focus_for_test(&mut self) {
        drop(self.settle_focus(None));
    }

    /// Close the top card through the program alone, with no focus settling — the counterfactual
    /// rule 6's failing run needs, and the shape an open or close site touching focus would have.
    #[cfg(test)]
    pub fn close_card_without_settling_for_test(&mut self) {
        self.app.close_overlay();
    }

    /// Route an error through the program, so a test can draw the banner it sets — tests only.
    #[cfg(test)]
    pub fn surface_error_for_test(
        &mut self,
        error: &stikk_model::StikkError,
        op: stikk_core::present::OperationContext,
    ) {
        self.app.surface_error(error, op);
    }

    /// The next step of the opening script, for a harness that performs the app's tasks itself.
    #[cfg(test)]
    pub fn next_opening_step(&mut self) -> Option<CatalogKey> {
        self.opening.pop_front()
    }

    /// What the overrides are, for the tests that build a tree with one of them off.
    #[must_use]
    pub fn overrides(&self) -> Overrides {
        self.overrides
    }

    /// A reading the drawing would have reported, for a test that needs to offer one directly.
    ///
    /// **Not a second path into the program**: it goes through the same [`reading::Report`], so the
    /// viewport condition applies to it exactly as it applies to a sensor's own message.
    pub fn offer_reading(&mut self, reading: Reading) {
        // **The size the window has confirmed**, which is what a drawing of this frame would have
        // carried (RFC 087 F13): a test that offers a reading is standing in for the sensor, not
        // bypassing the rule it is measured against. Before the window has answered there is no
        // size, and the report is dropped for the reason it always was.
        let laid_out = self.viewport.laid_out;
        self.measure(
            reading.surface,
            laid_out,
            Some(reading.at_end),
            Some(reading.more_above),
        );
    }
}

/// **The one program value** — the binary runs it, and the headless tests drive this same value
/// through `iced_test`'s emulator, so the thing measured headless cannot drift from the thing a
/// window runs.
pub fn program(
    settings: Settings,
) -> iced::application::Application<
    impl iced::Program<State = Stikk, Message = Message, Theme = iced::Theme>,
> {
    let launch = settings.clone();
    iced::application(
        move || Stikk::new(launch.clone()),
        Stikk::update,
        Stikk::view,
    )
    .title(Stikk::title)
    .subscription(Stikk::subscription)
    .theme(Stikk::theme)
    .scale_factor(Stikk::scale_factor)
    // **The interface font, named** (rule 2, the owner's ruling B). Unset, iced draws Open Sans
    // and not the user's own choice; `stikk_gui_design::interface_font` says why.
    .default_font(stikk_gui_design::interface_font())
    .window(window_settings(scale_of(settings.zoom, settings.scale)))
}

/// The window's settings, in one place.
///
/// - **1280 × 720 physical at launch**, the owner's GUI rule, asked for through the app's own
///   setting and never by resizing a running window (RFC 070 decision 2).
///
///   **Divided by the scale factor, because iced multiplies by it** (§2, and Handoff A's own
///   warning): `settings.size.width * scale_factor`
///   (`iced_winit-0.14.1/src/conversion.rs:38-41`). Asked for as 1280 × 720 at 150 %, the app
///   would get a **1920 × 1080** window and lay out 1280 × 720 in it. Measured at 250 % on three
///   runners, 2026-11-28: Xvfb and Windows gave the app the 3200 × 1800 window it asked for and
///   the viewport stayed 1280 × 720, while macOS clamped the window to 1024 × 642 and the viewport
///   became 409.6 × 256.8. **Zoom that enlarges the window is not what rule 5 means** — it means
///   bigger text in the same window — so a remembered zoom opens a 1280 × 720 window with a
///   853 × 480 viewport in it;
/// - **a minimum size** at which rule 4's guard passes, **divided by the scale factor for the same
///   reason**: 800 × 600 physical at every zoom, which is exactly the smaller cell of the H matrix
///   (`harness::matrix` runs `logical(800 × 600, zoom)`, so at 150 % it measures 533 × 400 —
///   the logical size this minimum leaves);
/// - **the app id on Linux only.** It is a Wayland and X11 concept, and `PlatformSpecific` is a
///   different struct per platform: on Windows it has no `application_id` at all, so naming the
///   field unconditionally stops the Windows build (found by RFC 065's own cross build).
#[must_use]
pub fn window_settings(scale_factor: f32) -> iced::window::Settings {
    // A scale factor of zero or less would divide the window to nothing; the launch contract
    // already refuses one, and this is the second line rather than a panic.
    let scale = if scale_factor > 0.0 {
        scale_factor
    } else {
        1.0
    };
    #[allow(unused_mut)]
    let mut settings = iced::window::Settings {
        size: iced::Size::new(1280.0 / scale, 720.0 / scale),
        min_size: Some(iced::Size::new(800.0 / scale, 600.0 / scale)),
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    {
        settings.platform_specific.application_id = String::from(APP_ID);
    }
    settings
}

/// **The window's `app_id`.**
///
/// RFC 071 decision 5 wants one id everywhere — the `.desktop` file's name, the window's Wayland
/// `app_id`, and later the stores' — because a Wayland desktop finds a window's icon by matching
/// the two. The id itself is RFC 071's (`io.github.prikk_vcs.stikk`); it is written here because
/// the window is the thing that carries it.
pub const APP_ID: &str = "io.github.prikk_vcs.stikk";

/// Open `settings`' repository in a window.
pub fn run(settings: Settings) -> iced::Result {
    program(settings).run()
}
