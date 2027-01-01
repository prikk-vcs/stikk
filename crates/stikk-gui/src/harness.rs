//! **The headless harness** (RFC 070 decision 7, level H): the app's own `view` and `update`,
//! measured without a screen.
//!
//! **Two instruments, because `iced_test` 0.14 needs both** (RFC 065 F4, measured):
//! - **`Simulator`** keeps the messages a draw produces, so the measuring sensors' reports reach
//!   the program — but it owns the widget state tree for one step only, so a scroll offset cannot
//!   survive from step to step.
//! - **`Emulator`** keeps the state tree and runs the program's tasks, and its `screenshot` is the
//!   one way to the rendered pixels (`window::Screenshot::rgba`) — but that same call passes
//!   `&mut Vec::new()` as its message sink (`emulator.rs:465`, its own *"TODO: Nested redraws!"*),
//!   so every sensor report it produces is thrown away.
//!
//! So the state and the reading seam are driven through [`Screen`], which holds the real [`Stikk`]
//! and draws it through a `Simulator` each step, and the pixels come from [`picture`], which draws
//! the same view at the same size through an `Emulator`. Nothing is written by hand: the program is
//! told what a real layout of its own view measured.
//!
//! **No prikk, and no worker.** Every fixture is built with `App::from_state` and answered with
//! `App::apply`, which is what `stikk-app`'s `test-fixtures` feature is for and what `stikk-tui`'s
//! own tests do. That is also what lets this level run on all three CI runners.
//!
//! **Zoom is modelled by the layout size, not by a scale factor** (`logical`): iced's scale factor
//! divides the window's logical size, and both harnesses take a logical size directly. 1280 × 720
//! at 150 % is 853 × 480, which is the same layout the window produces — and the real
//! `scale_factor` is exercised by the window probe and the R runs.

use std::sync::mpsc;
use std::time::{Duration, Instant};

use iced::keyboard::{Key as IcedKey, Modifiers, key::Named};
use iced::{Rectangle, Size};
use iced_test::futures::futures::channel::mpsc as test_mpsc;
use iced_test::{Simulator, emulator};
use stikk_app::{App, OrientationState, Request, Response, ResponseKind};
use stikk_core::Key as CatalogKey;
use stikk_gui_design::{Overrides, Preset};

use crate::{Message, Settings, Stikk};

/// The owner's window size, in logical pixels.
pub const WINDOW: Size = Size::new(1280.0, 720.0);
/// The smaller of the two sizes the H matrix runs — the app's own minimum.
pub const SMALL: Size = Size::new(800.0, 600.0);

/// **One rendering at a time, in this process.**
///
/// RFC 065's F4 recorded that `iced_test` 0.14 manages **one `Emulator` capture per process**, from
/// two upstream defects. Measured here: with `cargo test`'s default thread pool the test binary
/// dies with `SIGSEGV` part-way through the matrix, and the same tests pass one after another. The
/// renderer behind both harnesses — and the one global font system they share — is not safe to
/// drive from two threads at once.
///
/// So every draw and every screenshot takes this lock. Tests still run in parallel; only the
/// drawing is serialised, which is what the harness can honestly promise. **A poisoned lock is
/// taken anyway** (`into_inner`): one test panicking inside a draw must fail that test, not turn
/// every other one into a second failure with an unrelated message.
fn rendering() -> std::sync::MutexGuard<'static, ()> {
    static RENDERING: std::sync::Mutex<()> = std::sync::Mutex::new(());
    RENDERING
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The same lock, for a measurement that draws a specimen of its own rather than a screen.
pub fn rendering_for_a_specimen() -> std::sync::MutexGuard<'static, ()> {
    rendering()
}

/// A window size at a zoom, as iced lays it out: the logical size the app actually gets.
#[must_use]
pub fn logical(window: Size, zoom: f32) -> Size {
    Size::new(window.width / zoom, window.height / zoom)
}

/// Every cell of the H matrix: four presets × two zooms × two window sizes.
#[must_use]
pub fn matrix() -> Vec<(Preset, f32, Size)> {
    let mut cells = Vec::new();
    for preset in Preset::every() {
        for zoom in [1.0_f32, 1.5] {
            for window in [WINDOW, SMALL] {
                cells.push((preset, zoom, window));
            }
        }
    }
    cells
}

/// **The desktop that would give this preset**, for a measurement drawn in it (rule 3).
///
/// The high-contrast pair is reached by the configured level **plus the desktop's own mode**, so
/// every picture and every survey is taken with a desktop that says what the preset's mode is.
///
/// **It asks for no contrast of its own**: the level under measurement is the configuration's, as
/// [`drawing`] sets it, and a desktop that asked for more would be measuring RFC 085's raise
/// instead of the preset the cell is named for. The raise has its own tests.
#[must_use]
pub fn desktop_of(preset: Preset) -> crate::theme::Desktop {
    if preset.is_dark() {
        crate::theme::Desktop::dark()
    } else {
        crate::theme::Desktop::light()
    }
}

/// **The settings a reader's own configuration gives**, for a measurement about who decided the
/// preset (RFC 085 §5.6) rather than about a preset named in advance.
#[must_use]
pub fn configured(theme: stikk_state::config::Theme) -> Settings {
    Settings {
        theme,
        ..Settings::opening("/repo")
    }
}

/// A launch that draws `preset`, with every override on.
#[must_use]
pub fn drawing(preset: Preset) -> Settings {
    Settings {
        theme: match preset {
            Preset::LightAaa => stikk_state::config::Theme::Light,
            Preset::DarkAaa => stikk_state::config::Theme::Dark,
            // The high-contrast pair is reached by the level plus the desktop's mode, so a test
            // that wants one names the level here and tells the app what the desktop says.
            Preset::HcLight | Preset::HcDark => stikk_state::config::Theme::HighContrast,
        },
        ..Settings::opening("/repo")
    }
}

/// An `OrientationView` with every field a screen draws filled in.
#[must_use]
pub fn orientation_view() -> stikk_core::OrientationView {
    let readiness = stikk_model::Readiness {
        author: stikk_model::RoleReadiness::Known(stikk_model::Binding::Matches),
        maintainer: stikk_model::RoleReadiness::Known(stikk_model::Binding::Matches),
        read_only: false,
        author_retired: false,
    };
    stikk_core::OrientationView {
        interrupted_materialization: None,
        prikk_version: "prikk 0.59.0".to_string(),
        prikk_supported: true,
        prikk_validated: true,
        validated_through: "0.59".to_string(),
        prikk_persists_messages: true,
        prikk_minor: 59,
        queued_patches: 2,
        queued_target: Some("heads/main".to_string()),
        trailing_partial_wal_bytes: 0,
        main_ref_state: Some("237d0681aa11".to_string()),
        capability: stikk_model::Capability::derive(readiness),
        readiness,
        stale_seed_variables: stikk_prikk::env::StaleSeedVariables::default(),
        retired_author_key_id: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }
}

/// **Orientation with every sentence it can say**, which is the worst case the matrix measures:
/// an unvalidated prikk, both roles unverifiable, a stale seed variable, an interrupted
/// materialization with two routes, a torn tail, and an unresolved current branch.
///
/// The owner's GUI rules ask for the worst case plus one baseline; [`orientation_view`] is the
/// baseline and this is the worst case.
#[must_use]
pub fn orientation_view_at_its_longest() -> stikk_core::OrientationView {
    let readiness = stikk_model::Readiness {
        author: stikk_model::RoleReadiness::Unverifiable,
        maintainer: stikk_model::RoleReadiness::Unverifiable,
        read_only: true,
        // **RFC 090 decision 2's sentence belongs to the worst case**: it is the longest the
        // signing row can say, and the matrix measures what this fixture holds.
        author_retired: true,
    };
    stikk_core::OrientationView {
        retired_author_key_id: Some("ed25519-f9351bae8e9296a5".to_string()),
        interrupted_materialization: Some(vec![
            "prikk checkout --ref heads/main --finish".to_string(),
            "prikk checkout --ref heads/main --abandon".to_string(),
        ]),
        prikk_validated: false,
        prikk_minor: 60,
        prikk_version: "prikk 0.60.0".to_string(),
        trailing_partial_wal_bytes: 4096,
        queued_target: Some(LONG_REF.to_string()),
        main_ref_state: Some(LONG_ID.to_string()),
        current_branch: stikk_model::CurrentBranch::Unresolved(
            "<unresolved; run `prikk doctor`>".to_string(),
        ),
        capability: stikk_model::Capability::derive(readiness),
        readiness,
        ..orientation_view()
    }
}

/// **Orientation with one signing readiness**, for the per-claim tests of the signing line
/// (Handoff C §3, A1). Everything else is [`orientation_view`]'s baseline.
#[must_use]
pub fn on_orientation_signing(
    author: stikk_model::RoleReadiness,
    maintainer: stikk_model::RoleReadiness,
    read_only: bool,
    stale_seed: bool,
) -> App {
    let readiness = stikk_model::Readiness {
        author,
        maintainer,
        read_only,
        author_retired: false,
    };
    let (tx, _rx) = mpsc::channel();
    App::from_state(
        "/repo",
        OrientationState::Loaded(stikk_core::OrientationView {
            capability: stikk_model::Capability::derive(readiness),
            readiness,
            stale_seed_variables: stikk_prikk::env::StaleSeedVariables {
                author: stale_seed,
                maintainer: false,
            },
            ..orientation_view()
        }),
        tx,
    )
}

/// A program focused on Orientation at its longest.
#[must_use]
pub fn on_orientation_at_its_longest() -> App {
    let (tx, _rx) = mpsc::channel();
    App::from_state(
        "/repo",
        OrientationState::Loaded(orientation_view_at_its_longest()),
        tx,
    )
}

/// **Orientation over a checkout or switch stopped part-way, with prikk 0.63's one route** (RFC
/// 078 decision 2).
///
/// 0.63 made `interrupted_materialization.routes` hold **the one command the marker names**, where
/// it held two, and that command is usually the switch to the current branch. The command here is
/// prikk's own, from the stopped switch measured at 0.63
/// (`.git-exclude/reports/078-prikk-0-63-rebaseline/evidence/stopped-switch.txt`).
///
/// [`orientation_view_at_its_longest`] keeps **two** routes, which is the other half of the same
/// decision: both forms are drawn somewhere.
#[must_use]
pub fn orientation_view_one_route() -> stikk_core::OrientationView {
    stikk_core::OrientationView {
        interrupted_materialization: Some(vec!["prikk branch switch heads/main".to_string()]),
        prikk_minor: 63,
        prikk_version: "prikk 0.63.0".to_string(),
        validated_through: "0.63.0".to_string(),
        ..orientation_view()
    }
}

/// A program focused on Orientation over a stopped run with one route (RFC 078 decision 2).
#[must_use]
pub fn on_orientation_one_route() -> App {
    let (tx, _rx) = mpsc::channel();
    App::from_state(
        "/repo",
        OrientationState::Loaded(orientation_view_one_route()),
        tx,
    )
}

/// A ref name with no word boundary in it, long enough to fill the body's width at 150 %.
const LONG_REF: &str = "heads/feature/the-whole-team-agreed-this-was-a-good-name-for-the-branch-that-rewrites-the-delivery-pipeline-and-nobody-shortened-it";
/// A full-length object id, as prikk reports one.
const LONG_ID: &str = "237d0681aa1143c0de99f1c2b3a4958677e5d4c3b2a1908f7e6d5c4b3a291807";

/// A two-block history on `heads/main`.
#[must_use]
pub fn history_view() -> stikk_core::HistoryView {
    stikk_core::HistoryView {
        reff: "heads/main".to_string(),
        queued: 2,
        queued_target: Some("heads/main".to_string()),
        blocks: vec![
            // **The worst case a row can be** (Handoff C §3, order 5): a block that is itself a
            // rollback and still needs attestations, which the terminal's row says and this
            // screen's did not.
            stikk_prikk::BlockRow {
                rollback_block: true,
                required_attestations: 2,
                ..block_made_from("bbbb111122223333", 2, "Normal", 3, &["aaaa444455556666"])
            },
            block_made_from("aaaa444455556666", 1, "Root", 1, &[]),
        ],
    }
}

/// One row, **naming the block prikk says it was made from** (RFC 091 decision 1).
///
/// **The window's `d` asks this question**, so the fixtures behind every Compare screen here answer
/// it: with `NotReported` the program would set a banner and send no request at all, and a harness
/// that then answered a request nobody sent would be drawing a screen the program never reaches.
fn block_made_from(
    id: &str,
    update_seq: u64,
    kind: &str,
    patches: u64,
    made_from: &[&str],
) -> stikk_prikk::BlockRow {
    stikk_prikk::BlockRow {
        block_id: id.to_string(),
        ref_state_id: format!("{id}-ref"),
        update_seq,
        kind: kind.to_string(),
        rollback_block: false,
        // The count and the list are two statements of one fact, and they agree.
        parents: made_from.len() as u64,
        patches,
        parent_block_ids: stikk_prikk::ParentsNamed::Named(
            made_from.iter().map(|id| (*id).to_string()).collect(),
        ),
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: None,
    }
}

/// A program in its loaded state, with the request channel the fixture answers on.
#[must_use]
pub fn loaded() -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    let app = App::from_state("/repo", OrientationState::Loaded(orientation_view()), tx);
    (app, rx)
}

/// A program focused on Orientation, loaded.
#[must_use]
pub fn on_orientation() -> App {
    loaded().0
}

/// **The same program, with the channel a request would reach** — for a test whose claim is about
/// what did *not* reach the worker.
#[must_use]
pub fn loaded_for_test() -> (App, mpsc::Receiver<Request>) {
    loaded()
}

/// A program focused on History, with two blocks — reached the way a user reaches it, and answered
/// the way the worker answers.
#[must_use]
pub fn on_history() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    let seq = rx.try_recv().map(|request| request.seq).unwrap_or_default();
    app.apply(Response {
        seq,
        kind: ResponseKind::History(Ok(history_view())),
    });
    app
}

/// **The real app, drawn through a `Simulator` at one size.**
pub struct Screen {
    stikk: Stikk,
    /// **The window's own size, in physical pixels** — the thing that does not change when the app
    /// zooms (RFC 070 Handoff B §2).
    ///
    /// The layout size is derived from it and the app's scale factor, exactly as iced derives the
    /// viewport, so a zoom key here does what a zoom key does in a window: the window keeps its
    /// size and the app lays out against less of it.
    physical: Size,
}

impl Screen {
    /// Open `app` at `size`, as a window of that size would.
    ///
    /// The window's own two facts are **not** given here: a test that wants a confirmed viewport
    /// calls [`Screen::window_says`], and a test about rule 8's condition does not.
    #[must_use]
    pub fn open(app: App, settings: &Settings, size: Size) -> Self {
        let mut stikk = Stikk::for_test(app, settings);
        // **A fixture may arrive with a card already open**, and the shipped window only settles
        // focus on an update that changes the top card — so without this the drawing would have
        // focus nowhere while `entry_of` named a control, which is what §0.1 found.
        stikk.settle_focus_for_test();
        let scale = stikk.scale_factor();
        let mut screen = Self {
            stikk,
            physical: Size::new(size.width * scale, size.height * scale),
        };
        screen.draw();
        screen
    }

    /// **The size the app lays out against now**: the window's physical size over the app's zoom.
    #[must_use]
    pub fn size(&self) -> Size {
        let scale = self.stikk.scale_factor();
        let scale = if scale > 0.0 { scale } else { 1.0 };
        Size::new(self.physical.width / scale, self.physical.height / scale)
    }

    /// **The window is made a different size** (RFC 087 F13): the reader drags its edge, or a tiling
    /// desktop gives it a new one, while whatever is open stays open.
    ///
    /// **Both halves, in the order a window does them**: the window itself is a different size
    /// from this moment on -- which is what [`Screen::window_says`] alone does not change, because
    /// it is there for the case where the window and the app disagree -- and then the window says
    /// so. The drawings that follow settle it.
    pub fn resized(&mut self, size: Size) {
        let scale = self.stikk.scale_factor();
        let scale = if scale > 0.0 { scale } else { 1.0 };
        self.physical = Size::new(size.width * scale, size.height * scale);
        self.window_says(size, 1.0);
    }

    /// **The window answering for itself again** (rule 8), at whatever the app lays out against
    /// now — which is what a window does after a zoom has changed its viewport.
    pub fn window_answers_again(&mut self) {
        let size = self.size();
        self.window_says(size, 1.0);
    }

    /// **Open `app` at `size`, with the window's own facts and the desktop's mode already in**
    /// (§4): one draw rather than three.
    ///
    /// Rule 8's condition is what makes this safe: while the viewport is unconfirmed nothing is
    /// reported as read, so the reports the first two draws produced were discarded — and the draw
    /// that matters is the one after the window has answered, which is this one.
    #[must_use]
    pub fn opened_knowing(
        app: App,
        settings: &Settings,
        size: Size,
        desktop: crate::theme::Desktop,
    ) -> Self {
        let mut stikk = Stikk::for_test(app, settings);
        let scale = stikk.scale_factor();
        let _ = stikk.update(Message::SystemAppearance(desktop));
        let _ = stikk.update(Message::WindowSize(size));
        let _ = stikk.update(Message::ScaleFactor(1.0));
        let mut screen = Self {
            stikk,
            physical: Size::new(size.width * scale, size.height * scale),
        };
        screen.draw();
        screen
    }

    /// **What the window answers for itself** (rule 8): its own logical size, and its scale factor.
    pub fn window_says(&mut self, size: Size, scale: f32) {
        let _ = self.stikk.update(Message::WindowSize(size));
        let _ = self.stikk.update(Message::ScaleFactor(scale));
        self.draw();
    }

    /// **What the desktop says about how it wants things drawn** (rule 3, RFC 085 decision 2):
    /// its scheme, and whether it asks for more contrast.
    pub fn desktop_says(&mut self, desktop: crate::theme::Desktop) {
        let _ = self.stikk.update(Message::SystemAppearance(desktop));
        self.draw();
    }

    /// **Draw the app's own view at this size, and give it back what the drawing measured** --
    /// **and draw again while the drawing still has something to say** (RFC 087 F13).
    ///
    /// A window redraws whenever a message changed the state, and the first drawing of a card is
    /// the one that publishes what it measured: the size it was laid out against, and what its two
    /// reading sensors saw. So a reader never sees the first drawing alone, and a harness that
    /// stopped there measured a frame no window puts on screen -- the frame in which the card was
    /// laid out before its size was known.
    ///
    /// **It settles by the state, not by a count** (the project's own rule about waiting): a
    /// drawing whose reports change nothing has nothing left to tell the program, which is where
    /// a window stops redrawing too. **Not by "no reports"** -- this level builds a fresh widget
    /// tree for every drawing, so every sensor pops in afresh and every drawing publishes the same
    /// reports again; the window keeps one tree and publishes them once. The bound is there so a
    /// drawing that never settles fails as a defect rather than hanging. Measured: two drawings
    /// for every card this app draws, three where a report then moves the program.
    pub fn draw(&mut self) {
        /// How many drawings a settling may take before it is a defect.
        const SETTLES: usize = 8;
        for _ in 0..SETTLES {
            let before = self.stikk.state_line();
            let reports: Vec<Message> = {
                let _one_at_a_time = rendering();
                let mut simulator =
                    Simulator::with_size(iced::Settings::default(), self.size(), self.stikk.view());
                let _ = simulator.simulate([iced::Event::Window(
                    iced::window::Event::RedrawRequested(Instant::now()),
                )]);
                simulator.into_messages().collect()
            };
            for report in reports {
                let _ = self.stikk.update(report);
            }
            if self.stikk.state_line() == before {
                return;
            }
        }
        panic!(
            "the drawing was still changing what it said after {SETTLES} frames: {}",
            self.stikk.state_line()
        );
    }

    /// A key, as the message `keyboard::listen()` produces, then a draw.
    pub fn key(&mut self, key: IcedKey) {
        self.key_with(key, Modifiers::empty());
    }

    /// **An input method opens or ends a composition** (rule 6, review C4), as the raw event
    /// stream reports one.
    pub fn composing(&mut self, composing: bool) {
        let _ = self.stikk.update(Message::Composing(composing));
        self.draw();
    }

    /// **What the palette's filter now holds**, as the field reports it (Handoff D §3).
    pub fn filter(&mut self, typed: &str) {
        let _ = self.stikk.update(Message::Filter(typed.to_string()));
        self.draw();
    }

    /// **One character typed into the field**, as iced publishes a keystroke: the text the field
    /// now holds, which is what it had plus the character.
    ///
    /// **Character by character on purpose** (RFC 079 Handoff B, R, 2026-12-05). A test that
    /// typed a whole name in one message could not see a field that lost characters between
    /// messages, and the real window had one.
    pub fn type_char(&mut self, ch: char) {
        let now = format!("{}{ch}", self.text_in_the_field());
        let _ = self.stikk.update(Message::Filter(now));
        self.draw();
    }

    /// **A paste into the field**, as iced publishes one: the whole clipboard in a single
    /// `Filter`, which is the same message a keystroke publishes — there is no second path for a
    /// paste to take.
    pub fn paste(&mut self, text: &str) {
        let now = format!("{}{text}", self.text_in_the_field());
        let _ = self.stikk.update(Message::Filter(now));
        self.draw();
    }

    /// What the card on top holds for its field — the program's copy, which is the only one.
    fn text_in_the_field(&self) -> String {
        use stikk_app::Overlay;
        match self.stikk.app().top_card() {
            Some((Overlay::Palette { filter, .. }, _)) => filter.clone(),
            Some((
                Overlay::Confirmation { typed, .. }
                | Overlay::CommitMessage { typed, .. }
                | Overlay::UndoMessage { typed, .. }
                | Overlay::TagMessage { typed, .. }
                | Overlay::RefName { typed, .. }
                | Overlay::BundlePath { typed }
                | Overlay::ExportPath { typed, .. }
                | Overlay::SavePath { typed, .. }
                | Overlay::TrustPublicKey { typed, .. }
                | Overlay::TrustKeyId { typed, .. },
                _,
            )) => typed.clone(),
            other => panic!("the card on top takes no text: {other:?}"),
        }
    }

    /// A key with modifiers held — the zoom keys, which are `Ctrl` and one of three (rule 5).
    pub fn key_with(&mut self, key: IcedKey, modifiers: Modifiers) {
        let _ = self.stikk.update(Message::Key(key, modifiers, false));
        self.draw();
    }

    /// **The same key, as the keyboard repeating one already held** (rule 6).
    pub fn key_held(&mut self, key: IcedKey) {
        let _ = self
            .stikk
            .update(Message::Key(key, Modifiers::empty(), true));
        self.draw();
    }

    /// **One key, and what each part of answering it cost** (RFC 082 Handoff B §1).
    ///
    /// The same event [`Self::key`] sends, through the same path: nothing is measured that a
    /// press does not do, and nothing a press does is left out.
    pub fn key_cost(&mut self, key: IcedKey) -> EventCost {
        let handling = Instant::now();
        let _ = self
            .stikk
            .update(Message::Key(key, Modifiers::empty(), false));
        let handled = handling.elapsed();
        self.draw_in_parts(handled, None)
    }

    /// **One wheel step over the card, as a pointer sends one** (§4), then a draw.
    ///
    /// `lines` is wheel lines towards the end of the text, which is what a reader rolling the
    /// wheel towards themselves sends; iced turns one into 60 px
    /// (`iced_widget-0.14.2/src/scrollable.rs:873`).
    ///
    /// **A real event, not a message made up here**: `iced::widget::scrollable::Viewport` has no
    /// public constructor, so a scroll cannot be handed to the program directly — the pointer is
    /// put over the card's own scrollable and the wheel is rolled, and the `Viewport` the program
    /// is told about is the one the real widget measured.
    ///
    /// **What it does not do is move the card**, at this level: a [`Screen`] builds a fresh widget
    /// state tree for every draw (this module's own header), so the offset does not survive the
    /// step. The event, the message it publishes and what each costs are real; where the card
    /// ends up is the emulator's level.
    pub fn wheel(&mut self, lines: f32) -> EventCost {
        self.draw_in_parts(Duration::ZERO, Some(lines))
    }

    /// **The draw, in the parts §1 asks for** — the same three calls [`Self::draw`] makes, each
    /// timed, plus the harness's own floor measured in the same run.
    fn draw_in_parts(&mut self, handled: Duration, wheel: Option<f32>) -> EventCost {
        use iced_test::selector::Candidate;
        let size = self.size();
        let card = iced::widget::Id::from(crate::CARD_SCROLL);
        let (reports, built, renderer_and_layout, renderer_floor, redrawn) = {
            let _one_at_a_time = rendering();
            let building = Instant::now();
            let view = self.stikk.view();
            let built = building.elapsed();
            let laying = Instant::now();
            let mut simulator = Simulator::with_size(iced::Settings::default(), size, view);
            let renderer_and_layout = laying.elapsed();
            let drawing = Instant::now();
            let _ = simulator.simulate([iced::Event::Window(
                iced::window::Event::RedrawRequested(Instant::now()),
            )]);
            if let Some(lines) = wheel {
                let over_the_card = simulator.find(|candidate: Candidate<'_>| match candidate {
                    Candidate::Scrollable {
                        id: Some(id),
                        visible_bounds: Some(bounds),
                        ..
                    } if *id == card => Some(bounds.center()),
                    _ => None,
                });
                if let Ok(point) = over_the_card {
                    simulator.point_at(point);
                    let _ = simulator.simulate([iced::Event::Mouse(
                        iced::mouse::Event::WheelScrolled {
                            delta: iced::mouse::ScrollDelta::Lines {
                                x: 0.0,
                                y: -lines.abs(),
                            },
                        },
                    )]);
                }
            }
            let redrawn = drawing.elapsed();
            let reports: Vec<Message> = simulator.into_messages().collect();
            // **The floor, in the same run**, so a loaded machine moves both figures together: the
            // same call over a view of one line, which is the renderer this harness builds per
            // draw and a layout of almost nothing.
            let flooring = Instant::now();
            let floor: iced::Element<'static, Message> = iced::widget::text("x").into();
            let _ = Simulator::with_size(iced::Settings::default(), size, floor);
            let renderer_floor = flooring.elapsed();
            (reports, built, renderer_and_layout, renderer_floor, redrawn)
        };
        let reporting = Instant::now();
        for report in reports {
            let _ = self.stikk.update(report);
        }
        let reported = reporting.elapsed();
        EventCost {
            handled,
            built,
            renderer_and_layout,
            renderer_floor,
            redrawn,
            reported,
        }
    }

    /// A catalog key, as a pointer press on a control produces it, then a draw.
    pub fn press(&mut self, key: CatalogKey) {
        let _ = self.stikk.update(Message::Press(key));
        self.draw();
    }

    /// **A key pressed with focus actually on one named control** (RFC 079 Handoff C §0.3), and
    /// what the view published because of it — focus first, then the key, and the key's messages
    /// alone.
    ///
    /// See [`on_focused`] for why this cannot go through `Simulator`, and for the method it uses
    /// instead.
    ///
    /// # Panics
    /// When focus does not land on `id` — a run that measured a key with focus elsewhere would
    /// report the router's behaviour as the control's.
    pub fn key_on_focused(&self, id: &'static str, key: IcedKey) -> FocusRun {
        on_focused(&self.stikk, self.size(), id, key)
    }

    /// **A pointer press on one named control**, and what the view published because of it — the
    /// pointer path, kept apart from the keyboard's.
    ///
    /// Both are needed, and they are different readings: Snora's `Control` **presses on a click
    /// and does not focus** (snora-interaction's RFC-121), so a click publishes the control's
    /// message and moves focus nowhere, while a key publishes it only *while focused*. Measuring
    /// a key after a click reports the click's own message as the key's — which is what the first
    /// form of this measurement did (RFC 079 Handoff C §0.3), and why there are two methods.
    ///
    /// Answers the messages the view published, in order, and **nothing is given to the
    /// program**: a caller decides whether to feed them on, so that *what the view said* and
    /// *what the program did about it* stay two separate readings.
    ///
    /// # Panics
    /// When the drawing holds no control with that id — a test naming a control that is not
    /// there is a test measuring nothing, which is what §0.1 was about.
    pub fn clicked_on(&mut self, id: &'static str) -> Vec<Message> {
        let _one_at_a_time = rendering();
        let mut simulator =
            Simulator::with_size(iced::Settings::default(), self.size(), self.stikk.view());
        simulator
            .click(iced_test::selector::id(id))
            .unwrap_or_else(|error| panic!("no control named {id} in this drawing: {error}"));
        simulator.into_messages().collect()
    }

    /// **Which control the rendered tree has focus on after a click on `id`** — iced's own
    /// answer, read back through the same drawing that did the clicking.
    ///
    /// # Panics
    /// When the drawing holds no control with that id.
    #[must_use]
    pub fn focused_after_clicking(&self, id: &'static str) -> Option<String> {
        let _one_at_a_time = rendering();
        let mut simulator =
            Simulator::with_size(iced::Settings::default(), self.size(), self.stikk.view());
        simulator
            .click(iced_test::selector::id(id))
            .unwrap_or_else(|error| panic!("no control named {id} in this drawing: {error}"));
        // **The id of whatever the tree now has focus on.** `selector::is_focused()` answers a
        // `Target`, which carries no `id()` accessor, so the candidate is read directly — the
        // same way `survey` reads one.
        simulator
            .find(
                |candidate: iced_test::selector::Candidate<'_>| match candidate {
                    iced_test::selector::Candidate::Focusable { id, state, .. }
                        if state.is_focused() =>
                    {
                        Some(match id {
                            Some(id) => format!("{id:?}"),
                            None => "(no id)".to_string(),
                        })
                    }
                    _ => None,
                },
            )
            .ok()
    }

    /// Let the program's own clock run, which is how an opening script advances.
    pub fn beat(&mut self, beats: u32) {
        for _ in 0..beats {
            let task = self.stikk.update(Message::Tick);
            drop(task);
            // The opening script's step is a `Task::done`, which no harness performs — so the beat
            // sends the same message the task would have carried.
            if let Some(key) = self.stikk.next_opening_step() {
                self.press(key);
            } else {
                self.draw();
            }
        }
    }

    /// The app.
    #[must_use]
    pub fn stikk(&self) -> &Stikk {
        &self.stikk
    }

    /// The app, to drive directly where a test is about the program and not the drawing.
    pub fn stikk_mut(&mut self) -> &mut Stikk {
        &mut self.stikk
    }

    /// **Every text in the rendered tree**, with what it says and where it was laid out.
    #[must_use]
    pub fn texts(&self) -> Vec<TextBox> {
        self.walk(|candidate| match candidate {
            iced_test::selector::Candidate::Text {
                bounds,
                visible_bounds,
                content,
                ..
            } => Some(TextBox {
                content: content.to_string(),
                bounds,
                visible_bounds,
            }),
            _ => None,
        })
    }

    /// **Every text in the tree, with one of the shell's parts turned off** — the shape a guard's
    /// failing run measures.
    #[must_use]
    pub fn texts_without_the_banner_row(&self) -> Vec<TextBox> {
        self.texts_drawn_with(crate::shell::Draws {
            banner: false,
            ..crate::shell::Draws::shipped()
        })
    }

    /// Every text in the tree, drawn with `draws`.
    #[must_use]
    pub fn texts_drawn_with(&self, draws: crate::shell::Draws) -> Vec<TextBox> {
        let mut found: Vec<TextBox> = Vec::new();
        {
            let _one_at_a_time = rendering();
            let collect = |candidate: iced_test::selector::Candidate<'_>| -> Option<()> {
                if let iced_test::selector::Candidate::Text {
                    bounds,
                    visible_bounds,
                    content,
                    ..
                } = candidate
                {
                    found.push(TextBox {
                        content: content.to_string(),
                        bounds,
                        visible_bounds,
                    });
                }
                None
            };
            let mut simulator = Simulator::with_size(
                iced::Settings::default(),
                self.size(),
                crate::shell::view_with(&self.stikk, draws),
            );
            let _ = simulator.find(collect);
        }
        found
    }

    /// **The card's own frame**, when one is open: the area a measurement must stay inside, so
    /// the page the scrim covers behind it is not measured against the content floor.
    #[must_use]
    pub fn card_frame(&self) -> Option<Rectangle> {
        let wanted = iced::widget::Id::from(crate::CARD_FRAME);
        self.walk(|candidate| match candidate {
            iced_test::selector::Candidate::Container {
                id: Some(id),
                bounds,
                ..
            } if *id == wanted => Some(bounds),
            _ => None,
        })
        .into_iter()
        .next()
    }

    /// **Every control the keyboard can reach**, with the area a pointer must hit.
    #[must_use]
    pub fn controls(&self) -> Vec<Rectangle> {
        self.walk(|candidate| match candidate {
            iced_test::selector::Candidate::Focusable { bounds, .. } => Some(bounds),
            _ => None,
        })
    }

    /// **Every scrollable**, with its own area and the height of what it holds.
    #[must_use]
    pub fn scrollables(&self) -> Vec<ScrollBox> {
        self.walk(|candidate| match candidate {
            iced_test::selector::Candidate::Scrollable {
                id,
                bounds,
                content_bounds,
                translation,
                ..
            } => Some(ScrollBox {
                id: id.cloned(),
                bounds,
                content: content_bounds,
                offset: translation,
            }),
            _ => None,
        })
    }

    /// **Everything a guard asks about one drawing, from one draw** (RFC 070 Handoff B §4).
    ///
    /// `texts`, `controls`, `scrollables` and `card_frame` each lay the whole tree out again, and
    /// a guard that wants three of them paid for three layouts. The matrix grew from four scenes to
    /// thirteen in §4, which multiplied that cost by the same factor — measured: the label-fit
    /// guard alone did seven layouts per cell over 208 cells. This does one.
    #[must_use]
    pub fn survey(&self) -> Survey {
        use iced_test::selector::Candidate;
        let wanted = iced::widget::Id::from(crate::CARD_FRAME);
        // **The box an unavailable control occupies**, which reports itself as a container and not
        // as something the keyboard can reach (`crate::CARD_CONFIRM_UNAVAILABLE` says why).
        let unavailable = iced::widget::Id::from(crate::CARD_CONFIRM_UNAVAILABLE);
        let control_label = iced::widget::Id::from(stikk_gui_design::CONTROL_LABEL);
        let mut survey = Survey::default();
        {
            let _one_at_a_time = rendering();
            let collect = |candidate: Candidate<'_>| -> Option<()> {
                match candidate {
                    Candidate::Text {
                        bounds,
                        visible_bounds,
                        content,
                        ..
                    } => survey.texts.push(TextBox {
                        content: content.to_string(),
                        bounds,
                        visible_bounds,
                    }),
                    Candidate::Focusable {
                        id, bounds, state, ..
                    } => survey.controls.push(Control {
                        id: id.cloned(),
                        bounds,
                        focused: state.is_focused(),
                    }),
                    Candidate::Scrollable {
                        id,
                        bounds,
                        content_bounds,
                        translation,
                        ..
                    } => survey.scrollables.push(ScrollBox {
                        id: id.cloned(),
                        bounds,
                        content: content_bounds,
                        offset: translation,
                    }),
                    Candidate::Container {
                        id: Some(id),
                        bounds,
                        ..
                    } if *id == wanted => survey.card_frame = Some(bounds),
                    Candidate::Container {
                        id: Some(id),
                        bounds,
                        ..
                    } if *id == unavailable => survey.unavailable.push(bounds),
                    Candidate::Container {
                        id: Some(id),
                        bounds,
                        ..
                    } if *id == control_label => survey.labels.push(bounds),
                    _ => {}
                }
                None
            };
            let mut simulator =
                Simulator::with_size(iced::Settings::default(), self.size(), self.stikk.view());
            let _ = simulator.find(collect);
        }
        survey
    }

    /// **Walk the whole rendered tree**, collecting everything `pick` matches.
    ///
    /// `Simulator` has `find`, which stops at the first match, and no `find_all` — the operation
    /// behind it is not reachable from outside the crate. So the selector collects into a vector
    /// and answers `None` for every candidate, which makes `find` visit all of them and return
    /// its not-found error, and the vector is the result.
    fn walk<T: Send>(
        &self,
        mut pick: impl FnMut(iced_test::selector::Candidate<'_>) -> Option<T> + Send,
    ) -> Vec<T> {
        let mut found: Vec<T> = Vec::new();
        {
            let _one_at_a_time = rendering();
            let collect = |candidate: iced_test::selector::Candidate<'_>| -> Option<()> {
                if let Some(item) = pick(candidate) {
                    found.push(item);
                }
                None
            };
            let mut simulator =
                Simulator::with_size(iced::Settings::default(), self.size(), self.stikk.view());
            let _ = simulator.find(collect);
        }
        found
    }
}

/// **What one event cost the window, split as far as this harness can split it** (RFC 082
/// Handoff B §1).
///
/// The parts are the window's own work on one key or one wheel step, in the order it does them:
/// the program answers the event, `view` builds the element tree, the tree is laid out, the
/// redraw pass runs the card's measuring sensors, and what they reported is applied.
///
/// **One boundary is not separable here, and is not pretended to be.** `iced_test::Simulator`
/// builds a fresh headless renderer in the same call that lays the tree out
/// (`iced_test-0.14.0/src/simulator.rs:60-100`: `Renderer::new`, then `UserInterface::build`), so
/// [`Self::renderer_and_layout`] holds both. [`Self::renderer_floor`] is that same call over a
/// one-line view, measured in the same run, and [`Self::laid_out`] is the difference.
///
/// **A real window builds no renderer per event**, so the floor is this harness's own cost and
/// [`Self::window`] leaves it out. A figure that kept it in would report the harness and call it
/// the app.
#[derive(Debug, Clone, Copy)]
pub struct EventCost {
    /// `Stikk::update` on the event: the program’s own answer, [`stikk_app::App::handle`]
    /// included. Zero for a wheel step, which the program is not asked about until the drawing
    /// reports it.
    pub handled: Duration,
    /// `Stikk::view`: building the element tree — every row of a card, every time.
    pub built: Duration,
    /// `Simulator::with_size`: a fresh headless renderer **and** the layout. See the type’s own
    /// note.
    pub renderer_and_layout: Duration,
    /// The same call over a view of one line: the renderer, and a layout of almost nothing.
    pub renderer_floor: Duration,
    /// The redraw pass, which is where the card’s sensors fire — and where a wheel step is
    /// delivered, when the event is one.
    pub redrawn: Duration,
    /// Applying what the drawing reported, back through `Stikk::update`.
    pub reported: Duration,
}

impl EventCost {
    /// **The layout alone**: [`Self::renderer_and_layout`] less [`Self::renderer_floor`], and
    /// never below zero.
    #[must_use]
    pub fn laid_out(&self) -> Duration {
        self.renderer_and_layout.saturating_sub(self.renderer_floor)
    }

    /// **What the window itself spent on this event**: everything but the harness’s own renderer.
    #[must_use]
    pub fn window(&self) -> Duration {
        self.handled + self.built + self.laid_out() + self.redrawn + self.reported
    }

    /// What the harness spent, floor and all — the figure a loop over [`Screen::key`] produces,
    /// and the one earlier records hold.
    #[must_use]
    pub fn measured(&self) -> Duration {
        self.handled
            + self.built
            + self.renderer_and_layout
            + self.renderer_floor
            + self.redrawn
            + self.reported
    }
}

impl std::fmt::Display for EventCost {
    /// **One line, in milliseconds**, for a record a reviewer reads: the parts, then the two
    /// totals, named so neither can be mistaken for the other.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        write!(
            f,
            "handle={:.2}ms view={:.2}ms layout={:.2}ms redraw={:.2}ms reports={:.2}ms \
             window={:.2}ms (harness floor={:.2}ms, measured={:.2}ms)",
            ms(self.handled),
            ms(self.built),
            ms(self.laid_out()),
            ms(self.redrawn),
            ms(self.reported),
            ms(self.window()),
            ms(self.renderer_floor),
            ms(self.measured()),
        )
    }
}

/// One text in the rendered tree.
#[derive(Debug, Clone)]
pub struct TextBox {
    /// What it says.
    pub content: String,
    /// Where the layout put it.
    pub bounds: Rectangle,
    /// How much of it is on screen, if any.
    pub visible_bounds: Option<Rectangle>,
}

/// **What a window would have known about one key** (RFC 087 §8), from
/// [`Reader::key_as_the_window_hears_it`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyHeard {
    /// Whether a widget in the tree captured the event.
    pub captured: bool,
    /// Whether the program was given the key -- `!captured`, or `Escape`, which is taken back.
    pub given: bool,
}

/// **One control the keyboard can reach**, as the rendered tree reports it.
///
/// **The id is what makes rule 6 measurable** (RFC 079 Handoff C §0.1). Before this, a survey
/// carried a control's rectangle and nothing else, so the strongest thing a focus test could say
/// was *"this card draws some control"* — true of every card that draws any, which is why the
/// entry-and-focus tests could not fail on the entry. With the id, a test names the control the
/// entry names and asks whether that one is there.
#[derive(Debug, Clone)]
pub struct Control {
    /// The id the view gave it, when it gave one.
    pub id: Option<iced::widget::Id>,
    /// The area a pointer must hit (rule 5's 44 px).
    pub bounds: Rectangle,
    /// **Whether the rendered tree has focus on it.** A fresh `Simulator` is built for every
    /// draw, so this is focus *within this drawing* — what a click in the same drawing moved,
    /// never what an earlier call did. The window's own record of where it put focus is
    /// `Stikk::focus`, and the two answer different questions.
    pub focused: bool,
}

/// **One drawing, as every guard reads it** — from one layout. See [`Screen::survey`].
#[derive(Debug, Clone, Default)]
pub struct Survey {
    /// Every text, with what it says and where it was laid out.
    pub texts: Vec<TextBox>,
    /// Every control the keyboard can reach, with its id and the area a pointer must hit.
    pub controls: Vec<Control>,
    /// **Every control that is drawn unavailable**, which the keyboard cannot reach and which is
    /// therefore in no other list here (`crate::CARD_CONFIRM_UNAVAILABLE`).
    pub unavailable: Vec<Rectangle>,
    /// **Every control's own label, as the drawing names it**
    /// (`stikk_gui_design::CONTROL_LABEL`) -- so a text inside a control that is in none of these
    /// is a mark the control drew itself, and is known by where it is rather than by what
    /// character it is.
    pub labels: Vec<Rectangle>,
    /// Every scrollable, with its own area and the height of what it holds.
    pub scrollables: Vec<ScrollBox>,
    /// The card's own frame, when one is open.
    pub card_frame: Option<Rectangle>,
}

impl Survey {
    /// **The scroll area with this id**, when the drawing holds one (RFC 087 §3): the card's own
    /// (`crate::CARD_SCROLL`) among the ones around it, named rather than guessed at by where it
    /// sits.
    #[must_use]
    pub fn scroll_area(&self, id: &'static str) -> Option<&ScrollBox> {
        let wanted = iced::widget::Id::from(id);
        self.scrollables
            .iter()
            .find(|box_| box_.id.as_ref() == Some(&wanted))
    }

    /// **The control with this id**, when the drawing holds one — what a focus test names.
    #[must_use]
    pub fn named(&self, id: &'static str) -> Option<&Control> {
        let wanted = iced::widget::Id::from(id);
        self.controls
            .iter()
            .find(|control| control.id.as_ref() == Some(&wanted))
    }

    /// Every control the keyboard can reach, by id, in the order the tree gave them — so a test
    /// can say what Tab would walk and name what it found when an assertion fails.
    #[must_use]
    pub fn control_ids(&self) -> Vec<String> {
        self.controls
            .iter()
            .map(|control| match &control.id {
                Some(id) => format!("{id:?}"),
                None => "(no id)".to_string(),
            })
            .collect()
    }

    /// Every scrollable that is actually scrolling, and so has a bar drawn on it.
    #[must_use]
    pub fn scrolling(&self) -> Vec<ScrollBox> {
        self.scrollables
            .iter()
            .filter(|box_| ScrollBox::scrolls(box_))
            .cloned()
            .collect()
    }
}

/// One scrollable in the rendered tree.
#[derive(Debug, Clone)]
pub struct ScrollBox {
    /// **The id the view gave it, when it gave one** -- what names the card's own scroll area
    /// (`crate::CARD_SCROLL`) among the ones around it. Snora 0.76's dialog scrolls the card it is
    /// given, so a drawing with a card open holds a scroll area that is not this app's and sits in
    /// the same place (RFC 087 §3).
    pub id: Option<iced::widget::Id>,
    /// The scrollable's own area.
    pub bounds: Rectangle,
    /// The area of everything it holds.
    pub content: Rectangle,
    /// **How far it has been scrolled** — the translation the tree reports, which is zero in every
    /// drawing a fresh `Simulator` builds and the real offset in [`Reader`]'s kept tree.
    pub offset: iced::Vector,
}

impl ScrollBox {
    /// Whether a bar is drawn at all: the content is taller than the room for it.
    #[must_use]
    pub fn scrolls(&self) -> bool {
        self.content.height > self.bounds.height + 0.5
    }
}

/// **The rendered pixels** of the same view at the same size.
///
/// Through `Emulator::screenshot`, which is the only path to them: `Simulator::snapshot` keeps its
/// `window::Screenshot` private.
#[must_use]
pub fn picture(
    fixture: fn() -> App,
    settings: &Settings,
    size: Size,
    desktop: crate::theme::Desktop,
    open: Option<CatalogKey>,
) -> Picture {
    picture_after(fixture, settings, size, desktop, open, &[])
}

/// **The rendered pixels after the reader has pressed some keys**, each through the emulator's own
/// `update`, so **the tasks the window returns are performed** — which the `Screen` level cannot
/// do, and which is the only way to see a scroll the window itself asked for (review C2).
///
/// The emulator keeps one widget state tree across the keys, so a scroll stays where it was put;
/// a `Screen` builds a fresh tree for every measurement and always reads an offset of zero.
#[must_use]
pub fn picture_after(
    fixture: fn() -> App,
    settings: &Settings,
    size: Size,
    desktop: crate::theme::Desktop,
    open: Option<CatalogKey>,
    keys: &[Message],
) -> Picture {
    picture_and_state_after(fixture, settings, size, desktop, open, keys).0
}

/// **The same run, with the window it drew** — so a guard can read the pixels and what the
/// program made of them **from one drawing**, never from two.
#[must_use]
pub fn picture_and_state_after(
    fixture: fn() -> App,
    settings: &Settings,
    size: Size,
    desktop: crate::theme::Desktop,
    open: Option<CatalogKey>,
    keys: &[Message],
) -> (Picture, Stikk) {
    let _one_at_a_time = rendering();
    let launch = settings.clone();
    let program = iced::application(
        move || {
            let mut stikk = Stikk::for_test(fixture(), &launch);
            let _ = stikk.update(Message::SystemAppearance(desktop));
            // **The window answers for its own size, as a real one does** (review C6). A card is
            // drawn in the room the window has, so a program that has not been told the size
            // lays a card out differently from the same program in a `Screen` — and the two
            // levels then measure different drawings. `Screen::window_says` is the same three
            // messages.
            let _ = stikk.update(Message::WindowSize(size));
            let _ = stikk.update(Message::ScaleFactor(1.0));
            let _ = stikk.update(Message::LaidOut(size));
            // The same scene the tree was read from: a card is opened through the ordinary
            // message path, or the picture would be of the screen without it.
            if let Some(key) = open {
                let _ = stikk.update(Message::Press(key));
            }
            (stikk, iced::Task::none())
        },
        Stikk::update,
        Stikk::view,
    )
    .theme(Stikk::theme);
    let (sender, mut receiver) = test_mpsc::channel(1);
    let mut emulator = emulator::Emulator::new(sender, &program, emulator::Mode::Immediate, size);
    pump_until_quiet(
        &mut emulator,
        &program,
        &mut receiver,
        Duration::from_secs(10),
    );
    for key in keys {
        emulator.update(&program, key.clone());
        // **Until the key's own work is done**, not for a slice of clock: the page keys take two
        // operation passes, and a runner slow enough to miss the second one reported that the
        // card had not moved at all.
        pump_until_quiet(
            &mut emulator,
            &program,
            &mut receiver,
            Duration::from_secs(5),
        );
    }
    // The theme the app itself would draw with, computed the same way: the configuration's choice,
    // then what the desktop said. Not `Emulator::theme`, which answers `Option` and would need a
    // fallback that could quietly measure the wrong preset.
    let mut choice = crate::theme::Choice::from_config(settings.theme);
    let _ = choice.desktop_says(desktop);
    let theme = stikk_gui_design::theme(choice.preset(), settings.overrides);
    let shot = emulator.screenshot(&program, &theme, 1.0);
    let picture = Picture {
        rgba: shot.rgba.to_vec(),
        width: shot.size.width,
        height: shot.size.height,
    };
    (picture, emulator.into_state().0)
}

/// **What one step cost where the widget state tree survives it** (RFC 082 Handoff B §1).
///
/// See [`warm_tree_costs`].
#[derive(Debug, Clone, Copy)]
pub struct WarmStep {
    /// `Stikk::update` on the message: the program's own answer.
    pub updated: Duration,
    /// **Every action the window asked for, performed** — each one builds the element tree from
    /// the *kept* cache and lays it out, which is the cost this measurement is for.
    pub actions: Duration,
    /// How many actions that was. **Zero means nothing was laid out at all**, which is the
    /// emulator's own limit: it draws when it is asked for a picture, not after every message.
    pub performed: usize,
}

/// **What a key costs where the widget state tree survives the step** (§1).
///
/// [`Screen`] builds a fresh tree, with an empty `user_interface::Cache`, for every draw, so every
/// text in a card is shaped again from nothing each time. **A real window keeps that cache**, and
/// so does `Emulator` (`iced_test-0.14.0/src/emulator.rs:186-207`: `self.cache.take()`, then
/// `into_cache`). So this is the level on which the layout's cost can be read the way a window
/// pays it, and the two levels together are what §1's table is for.
///
/// **The waiting between the steps is not counted**: it is this harness watching its own channel.
/// What is counted is `update`, and each action the window asked for.
#[must_use]
pub fn warm_tree_costs(
    fixture: fn() -> App,
    settings: &Settings,
    size: Size,
    desktop: crate::theme::Desktop,
    keys: &[Message],
) -> Vec<WarmStep> {
    let _one_at_a_time = rendering();
    let launch = settings.clone();
    let program = iced::application(
        move || {
            let mut stikk = Stikk::for_test(fixture(), &launch);
            let _ = stikk.update(Message::SystemAppearance(desktop));
            let _ = stikk.update(Message::WindowSize(size));
            let _ = stikk.update(Message::ScaleFactor(1.0));
            let _ = stikk.update(Message::LaidOut(size));
            (stikk, iced::Task::none())
        },
        Stikk::update,
        Stikk::view,
    )
    .theme(Stikk::theme);
    let (sender, mut receiver) = test_mpsc::channel(1);
    let mut emulator = emulator::Emulator::new(sender, &program, emulator::Mode::Immediate, size);
    // **One settled run first**, so the cache every step below is measured against is a real one:
    // the first build of a ten-thousand-row card shapes every text in it, and a reader's next
    // keypress does not.
    pump(
        &mut emulator,
        &program,
        &mut receiver,
        Duration::from_millis(400),
    );
    let mut steps = Vec::new();
    for key in keys {
        let updating = Instant::now();
        emulator.update(&program, key.clone());
        let updated = updating.elapsed();
        let mut actions = Duration::ZERO;
        let mut performed = 0;
        let until = Instant::now() + Duration::from_millis(600);
        while Instant::now() < until {
            match receiver.try_recv() {
                Ok(emulator::Event::Action(action)) => {
                    let performing = Instant::now();
                    emulator.perform(&program, action);
                    actions += performing.elapsed();
                    performed += 1;
                }
                Ok(emulator::Event::Failed(instruction)) => {
                    panic!("the emulator refused an instruction: {instruction}")
                }
                Ok(_) => {}
                Err(_) => std::thread::sleep(Duration::from_millis(2)),
            }
        }
        steps.push(WarmStep {
            updated,
            actions,
            performed,
        });
    }
    steps
}

/// **The specimen**: one of each control, available and unavailable, in the preset under test.
///
/// RFC 065's M4 measured the same four and found Snora's unavailable pair at 1.48–2.90 : 1. The
/// confirmation and the seal's consent draw one from RFC 079 Handoff B — a Confirm that cannot be
/// pressed yet — and the matrix measures that one where it stands; the specimen is still what
/// carries **every** unavailable pair, including the outlined one no card draws unavailable — and it is drawn by the design crate's own functions, which is what the
/// rule is about.
#[must_use]
pub fn specimen(preset: Preset, overrides: Overrides) -> iced::Element<'static, ()> {
    let tokens = stikk_gui_design::tokens(preset, overrides);
    // **An unavailable control is drawn inside the box that names it**, exactly as the card draws
    // one (`card::confirm_control`, `crate::CARD_CONFIRM_UNAVAILABLE`): a control the keyboard
    // cannot reach reports no box of its own, and both the reader and what measures the drawing
    // get the same arrangement.
    let unavailable = |control| {
        iced::widget::container(control)
            .id(iced::widget::Id::from(crate::CARD_CONFIRM_UNAVAILABLE))
            .into()
    };
    let column: [iced::Element<'static, ()>; 4] = [
        stikk_gui_design::button_primary(&tokens, "spec-1", "Confirm", Some(())),
        unavailable(stikk_gui_design::button_primary(
            &tokens, "spec-2", "Confirm", None,
        )),
        stikk_gui_design::button_secondary(&tokens, "spec-3", "Go back", Some(())),
        unavailable(stikk_gui_design::button_secondary(
            &tokens, "spec-4", "Go back", None,
        )),
    ];
    iced::widget::Column::from_vec(column.into_iter().collect())
        .spacing(16)
        .padding(24)
        .into()
}

/// What the specimen is drawn with.
#[derive(Debug, Clone, Copy)]
pub struct Spec {
    /// The preset under test.
    pub preset: Preset,
    /// Which of stikk's overrides are on.
    pub overrides: Overrides,
}

/// The specimen's own view — **a named function**, because `iced`'s `ViewFn` has to hold for every
/// lifetime and a closure annotated with one concrete `&State` does not.
fn spec_view(spec: &Spec) -> iced::Element<'_, ()> {
    specimen(spec.preset, spec.overrides)
}

/// **The rendered pixels of the specimen**, for a style that no screen draws.
///
/// The same path as [`picture`] — `Emulator::screenshot`.
///
/// **It waits for the drawing, not for 200 ms of clock** (RFC 084 Handoff A §0.1). This gave the
/// emulator a flat slice, which is the shape that failed `rfc082b_*` on a loaded macOS runner from
/// the other direction: long enough here, and a promise about a machine this harness has never
/// run on. [`pump_until_quiet`] ends on an emulator that has stopped asking for things, so the
/// picture is of a specimen that finished being laid out, whatever the machine.
#[must_use]
pub fn picture_of_specimen(spec: Spec, size: Size) -> Picture {
    let _one_at_a_time = rendering();
    let theme = stikk_gui_design::theme(spec.preset, spec.overrides);
    let for_program = theme.clone();
    let program = iced::application(
        move || (spec, iced::Task::none()),
        |_: &mut Spec, ()| {},
        spec_view,
    )
    .theme(move |_: &Spec| for_program.clone());
    let (sender, mut receiver) = test_mpsc::channel(1);
    let mut emulator = emulator::Emulator::new(sender, &program, emulator::Mode::Immediate, size);
    pump_until_quiet(
        &mut emulator,
        &program,
        &mut receiver,
        Duration::from_secs(10),
    );
    let shot = emulator.screenshot(&program, &theme, 1.0);
    Picture {
        rgba: shot.rgba.to_vec(),
        width: shot.size.width,
        height: shot.size.height,
    }
}

/// **Let the emulator work until it has been quiet for a while**, or `ceiling` has passed — the
/// pump to use when a test needs the work *finished*.
///
/// **A slice of wall clock is not a deadline a test may rely on.** `picture_and_state_after` gave
/// each key 120 ms, which is many times what a page key costs on this machine and **not enough on
/// a loaded macOS runner**: the page keys' operation is two passes, each laying out the card, and
/// when the second one had not been performed before the slice ran out no `CardMoved` message was
/// ever delivered. `rfc082b_a_page_and_the_ends_move_the_windows_card` then failed with *"Page
/// Down moved nothing at all"* — green here and on both other runners, red on macOS, with nothing
/// wrong but the clock. Shrinking the slice to 1 ms reproduces it exactly, which is how this was
/// found rather than guessed.
///
/// So this waits for **the emulator** to stop asking for things: `quiet` with an empty channel
/// ends it, and `ceiling` is only the refusal to wait forever. On a fast machine it returns sooner
/// than the old slice did.
fn pump_until_quiet<P: iced_test::program::Program + 'static>(
    emulator: &mut emulator::Emulator<P>,
    program: &P,
    receiver: &mut test_mpsc::Receiver<emulator::Event<P>>,
    ceiling: Duration,
) {
    let quiet = Duration::from_millis(60);
    let until = Instant::now() + ceiling;
    let mut last = Instant::now();
    while Instant::now() < until {
        match receiver.try_recv() {
            Ok(emulator::Event::Action(action)) => {
                emulator.perform(program, action);
                last = Instant::now();
            }
            Ok(emulator::Event::Failed(instruction)) => {
                panic!("the emulator refused an instruction: {instruction}")
            }
            Ok(_) => last = Instant::now(),
            Err(_) => {
                if last.elapsed() >= quiet {
                    return;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
}

/// Let the emulator work for `duration`, performing whatever it asks for.
///
/// **For a settling run whose length is the point** — `warm_tree_costs` measures against the cache
/// this leaves. Anything that needs the work *done* wants [`pump_until_quiet`].
fn pump<P: iced_test::program::Program + 'static>(
    emulator: &mut emulator::Emulator<P>,
    program: &P,
    receiver: &mut test_mpsc::Receiver<emulator::Event<P>>,
    duration: Duration,
) {
    let until = Instant::now() + duration;
    while Instant::now() < until {
        match receiver.try_recv() {
            Ok(emulator::Event::Action(action)) => emulator.perform(program, action),
            Ok(emulator::Event::Failed(instruction)) => {
                panic!("the emulator refused an instruction: {instruction}")
            }
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// The rendered pixels, with the geometry to read them by.
#[derive(Debug, Clone)]
pub struct Picture {
    /// Four bytes per pixel, row by row.
    pub rgba: Vec<u8>,
    /// The picture's width in pixels.
    pub width: u32,
    /// The picture's height in pixels.
    pub height: u32,
}

impl Picture {
    /// One pixel's colour, or `None` outside the picture.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> Option<snora::design::Color> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let at = ((y * self.width + x) * 4) as usize;
        let channel = |offset: usize| self.rgba.get(at + offset).map(|&b| f32::from(b) / 255.0);
        Some(snora::design::Color {
            r: channel(0)?,
            g: channel(1)?,
            b: channel(2)?,
            a: channel(3)?,
        })
    }

    /// **Every colour in a rectangle, with how many pixels carry it**, most first.
    ///
    /// Exact `u8` triples, so a glyph's or a thumb's own colour is one entry and its antialiasing
    /// is a crowd of rare ones. That is what makes "the colour this mark was drawn in" answerable
    /// from a picture rather than guessed.
    #[must_use]
    pub fn colours_in(&self, area: Rectangle) -> Vec<(snora::design::Color, usize)> {
        let mut counts: std::collections::HashMap<[u8; 3], usize> =
            std::collections::HashMap::new();
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x0, y0) = (area.x.max(0.0) as u32, area.y.max(0.0) as u32);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x1, y1) = (
            (area.x + area.width).max(0.0).ceil() as u32,
            (area.y + area.height).max(0.0).ceil() as u32,
        );
        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                let at = ((y * self.width + x) * 4) as usize;
                let Some(bytes) = self.rgba.get(at..at + 3) else {
                    continue;
                };
                let Ok(key) = <[u8; 3]>::try_from(bytes) else {
                    continue;
                };
                *counts.entry(key).or_default() += 1;
            }
        }
        let mut out: Vec<([u8; 3], usize)> = counts.into_iter().collect();
        out.sort_by_key(|&(_, n)| std::cmp::Reverse(n));
        out.into_iter()
            .map(|([r, g, b], n)| {
                (
                    snora::design::Color {
                        r: f32::from(r) / 255.0,
                        g: f32::from(g) / 255.0,
                        b: f32::from(b) / 255.0,
                        a: 1.0,
                    },
                    n,
                )
            })
            .collect()
    }

    /// **The contrast a text was drawn at**, measured from its own rectangle.
    ///
    /// The darkest and the lightest pixel in the rectangle: a glyph's core is drawn in the text's
    /// own colour at full coverage, and the rest of the rectangle is the surface behind it, so the
    /// two extremes of luminance in a text's own bounds are its foreground and its background. The
    /// pixels between them are the antialiasing, and they are neither.
    ///
    /// `None` for a rectangle with nothing in it — an empty line, or a text off screen.
    #[must_use]
    pub fn contrast_in(&self, area: Rectangle) -> Option<f32> {
        let luminance = snora::design::contrast::relative_luminance;
        let mut darkest: Option<snora::design::Color> = None;
        let mut lightest: Option<snora::design::Color> = None;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x0, y0) = (area.x.max(0.0) as u32, area.y.max(0.0) as u32);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let (x1, y1) = (
            (area.x + area.width).max(0.0).ceil() as u32,
            (area.y + area.height).max(0.0).ceil() as u32,
        );
        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                let Some(colour) = self.at(x, y) else {
                    continue;
                };
                if darkest.is_none_or(|d| luminance(colour) < luminance(d)) {
                    darkest = Some(colour);
                }
                if lightest.is_none_or(|l| luminance(colour) > luminance(l)) {
                    lightest = Some(colour);
                }
            }
        }
        let (dark, light) = (darkest?, lightest?);
        Some(snora::design::contrast::contrast_ratio(dark, light))
    }
}

/// A named key, for the steps.
#[must_use]
pub fn named(name: Named) -> IcedKey {
    IcedKey::Named(name)
}

/// A typed character, for the steps.
#[must_use]
pub fn character(c: &str) -> IcedKey {
    IcedKey::Character(c.into())
}

/// Every override on — what a shipped build draws with.
#[must_use]
pub fn stikk_overrides() -> Overrides {
    Overrides::stikk()
}

// =================================================================================================
// The nine reading screens (RFC 070 Handoff B §4)
// =================================================================================================

/// **Each screen's fixture is its worst case** (§4): the longest names, a ref with no word
/// boundary, and the states that are sentences rather than lists. The empty state of each is a
/// fixture of its own, because "nothing to list" is a different drawing from "a list".
///
/// They are shaped after `stikk-tui`'s own golden fixtures (`golden.rs`), which are the terminal's
/// reference for the same twelve screens — written again here because `stikk-gui` cannot depend on
/// `stikk-tui` (`deny.toml` keeps ratatui inside that one crate, RFC 067 decision 6).
const LONG_PATH: &str =
    "crates/the-whole-team-agreed-this-was-a-good-name/src/delivery/pipeline/rewrite/mod.rs";

/// Answer the one request the program has just sent, with `kind`.
pub fn answer(app: &mut App, requests: &mpsc::Receiver<Request>, kind: ResponseKind) {
    let seq = requests
        .try_recv()
        .map(|request| request.seq)
        .unwrap_or_default();
    app.apply(Response { seq, kind });
}

/// **Answer the last request the program sent**, with `kind`.
///
/// **Why the last and not the first.** `answer` takes the next request off the channel, which is
/// right when a fixture answers each read in turn. Opening a block also asks for the tip's state
/// (RFC 031 §7), so a fixture that opened a block and then submitted a prompt had two requests
/// waiting: `answer` gave the preview the block-state request's sequence number, the program
/// dropped the mismatched answer, and the prompt stayed open -- the run then read the *next*
/// screen's read where it expected the write (measured, RFC 079 Handoff C §3).
pub fn answer_latest(app: &mut App, waiting: &mpsc::Receiver<Request>, kind: ResponseKind) {
    let sent = requests(waiting);
    apply(app, &sent, kind);
}

/// **Every request the program has sent and not had answered**, in order.
///
/// **For naming the request rather than counting it**: a confirmation that sent some other
/// operation's write would empty the channel just as a correct one does, so a run that only
/// checked the channel was no longer empty would pass for the wrong write (RFC 079 Handoff C §3).
#[must_use]
pub fn requests(requests: &mpsc::Receiver<Request>) -> Vec<Request> {
    let mut sent = Vec::new();
    while let Ok(request) = requests.try_recv() {
        sent.push(request);
    }
    sent
}

/// Answer the last of `sent` with `kind` — the request the program is waiting on.
pub fn apply(app: &mut App, sent: &[Request], kind: ResponseKind) {
    let seq = sent.last().map_or(0, |request| request.seq);
    app.apply(Response { seq, kind });
}

/// A full-length object id, as prikk reports one, from one character.
pub fn long_id(tag: char) -> String {
    std::iter::repeat_n(tag, 64).collect()
}

// ------------------------------------------------------------------------------------------------
// Changes

/// One changed path.
fn change_entry(path: &str, kind: stikk_core::ChangeKind, note: &str) -> stikk_core::ChangeEntry {
    stikk_core::ChangeEntry {
        kind,
        path: path.to_string(),
        note: note.to_string(),
        authoring: stikk_prikk::Authoring::Authored,
        rename: None,
    }
}

/// **Changes at its worst case**: a ref with no word boundary, the longest path this app can be
/// given, prikk's queued-elsewhere warning, a kind this release does not model, and a verdict.
#[must_use]
pub fn changes_view() -> stikk_core::ChangesView {
    use stikk_core::ChangeKind;
    stikk_core::ChangesView {
        reff: LONG_REF.to_string(),
        clean: false,
        tracked: 9,
        unchanged: 5,
        missing: 1,
        modified: 2,
        untracked: 1,
        unsupported: 1,
        refused: Some(1),
        refused_declarations: Some(0),
        entries: vec![
            change_entry(LONG_PATH, ChangeKind::Modified, "tracked file bytes differ"),
            change_entry(
                "docs/old.md",
                ChangeKind::Missing,
                "absent from the worktree",
            ),
            change_entry("notes.txt", ChangeKind::Untracked, "not in the baseline"),
            change_entry(
                "link",
                ChangeKind::Other("typechange".to_string()),
                "a kind prikk does not print today",
            ),
        ],
        queued_elsewhere: Some(stikk_prikk::QueuedElsewhere::Ref("heads/other".to_string())),
        // **A declaration prikk resolved as something other than a rename** (RFC 034 §3): the
        // worst case, because the screen then has a sentence to say about it that nothing else
        // carries.
        declarations: vec![stikk_prikk::RenameDeclaration {
            old_path: "docs/old.md".to_string(),
            new_path: "docs/new.md".to_string(),
            resolution: Some(stikk_prikk::DeclarationResolution::Deletion),
            refusal: None,
            content_changed: None,
            mode_changed: None,
        }],
        declared_renames: vec![stikk_core::DeclaredRename {
            old_path: "docs/old.md".to_string(),
            new_path: "docs/new.md".to_string(),
            state: stikk_core::DeclarationState::DestinationAbsent,
            resolution: Some(stikk_prikk::DeclarationResolution::Deletion),
            refusal: None,
            content_changed: None,
            mode_changed: None,
        }],
        renames: 0,
        // **What prikk left out** (RFC 086 decision 8), in the view every Changes rule is measured
        // over: one entry, with prikk's own sentence, so a rule that stops drawing the section
        // fails rather than passing over an empty list.
        skipped: vec![stikk_prikk::SkippedPath {
            path: "sub/.prikk".to_string(),
            kind: "nested-repository".to_string(),
            detail: "a nested repository's own `.prikk`: it is not part of this repository, and \
                     commit never reads it"
                .to_string(),
        }],
    }
}

/// A program on Changes, reached the way a user reaches it.
#[must_use]
pub fn on_changes() -> App {
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: changes_view(),
            history: stikk_core::RefHistory::Published,
        })),
    );
    app
}

/// **Changes with the same worst case and prikk's own queued-elsewhere note** (Handoff C §3, A2):
/// below prikk 0.39 the warning is prikk's sentence, verbatim, and the filter's line points at
/// prikk's warning rather than at stikk's.
#[must_use]
pub fn on_changes_with_prikks_note() -> App {
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: stikk_core::ChangesView {
                queued_elsewhere: Some(stikk_prikk::QueuedElsewhere::Note(
                    "warning: the active WAL holds patches queued for another ref".to_string(),
                )),
                ..changes_view()
            },
            history: stikk_core::RefHistory::Published,
        })),
    );
    app
}

/// **Changes with the same worst case and no queued-elsewhere warning**, which is what decides
/// which of the three sentences the untracked filter says (RFC 009 decision 3).
#[must_use]
pub fn on_changes_without_the_warning() -> App {
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: stikk_core::ChangesView {
                queued_elsewhere: None,
                ..changes_view()
            },
            history: stikk_core::RefHistory::Published,
        })),
    );
    app
}

/// **Changes on a prikk that cannot compare** (Handoff C §3, B5): below the band the screen says
/// stikk's own limit in stikk's own voice, which no window test could reach before.
#[must_use]
pub fn on_changes_below_the_compare_band() -> App {
    let (tx, rx) = mpsc::channel();
    let mut app = App::from_state(
        "/repo",
        OrientationState::Loaded(stikk_core::OrientationView {
            prikk_minor: stikk_core::COMPARE_FROM_MINOR - 1,
            prikk_version: "prikk 0.45.0".to_string(),
            ..orientation_view()
        }),
        tx,
    );
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: changes_view(),
            history: stikk_core::RefHistory::Published,
        })),
    );
    app
}

/// **Changes whose every listed change is untracked**/// **Changes whose every listed change is untracked** (Handoff C §3, B6): with the filter on,
/// the screen has no row to draw and the worktree does not match the baseline — the shape where
/// *"Nothing to list here."* read as *nothing changed*.
#[must_use]
pub fn on_changes_all_untracked() -> App {
    use stikk_core::ChangeKind;
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: stikk_core::ChangesView {
                clean: false,
                tracked: 0,
                unchanged: 0,
                missing: 0,
                modified: 0,
                untracked: 2,
                unsupported: 0,
                refused: Some(0),
                entries: vec![
                    change_entry("notes.txt", ChangeKind::Untracked, "not in the baseline"),
                    change_entry("scratch.md", ChangeKind::Untracked, "not in the baseline"),
                ],
                queued_elsewhere: None,
                declarations: Vec::new(),
                declared_renames: Vec::new(),
                renames: 0,
                ..changes_view()
            },
            history: stikk_core::RefHistory::Published,
        })),
    );
    app
}

/// **Changes with nothing in it**, and a ref with no published history/// **Changes with nothing in it**, and a ref with no published history — the two empty states at
/// once, because they are drawn together.
#[must_use]
pub fn on_changes_with_nothing() -> App {
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: stikk_core::ChangesView {
                clean: true,
                tracked: 0,
                unchanged: 0,
                missing: 0,
                modified: 0,
                untracked: 0,
                unsupported: 0,
                refused: None,
                entries: Vec::new(),
                queued_elsewhere: None,
                ..changes_view()
            },
            history: stikk_core::RefHistory::Unpublished(stikk_core::UnpublishedQueue::Empty),
        })),
    );
    app
}

/// **Changes on a prikk that reports renames, with none declared** (Handoff C §3, A6).
///
/// The one shape where the window's old condition and core's claim disagree: `declarations` is
/// empty and `renames` is 0, so *"a declaration or a paired rename is present"* is false while
/// `renames 0` is a fact — prikk reports renames here and found none.
#[must_use]
pub fn on_changes_with_no_rename_declared() -> App {
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: stikk_core::ChangesView {
                declarations: Vec::new(),
                declared_renames: Vec::new(),
                renames: 0,
                ..changes_view()
            },
            history: stikk_core::RefHistory::Published,
        })),
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Queue

/// **The Queue at its worst case**: the already-sealed head, prikk's thresholds, two patches with
/// long ids and operations, and a foot.
#[must_use]
pub fn queue_view() -> stikk_core::QueueView {
    stikk_core::QueueView {
        head: Some(
            "These patches are already in history — a seal was interrupted before it tidied up."
                .to_string(),
        ),
        heading: format!("2 patch(es) queued for {LONG_REF}"),
        thresholds: vec!["prikk seals at 64 patches; the queue holds 2".to_string()],
        patches: vec![
            stikk_core::QueuedPatchView {
                id: long_id('a'),
                message: Some("a queued change, and its first line is long enough to wrap once in the body it is drawn in…".to_string()),
                detail_message: stikk_core::PatchMessageState::Text("the whole message".to_string()),
                operations: vec![format!("modified {LONG_PATH}")],
            },
            stikk_core::QueuedPatchView {
                id: long_id('b'),
                message: None,
                detail_message: stikk_core::PatchMessageState::NotReported,
                operations: vec!["created notes.txt".to_string()],
            },
        ],
        foot: Some("This prikk does not report a queued patch's message.".to_string()),
    }
}

/// A program on the Queue.
#[must_use]
pub fn on_queue() -> App {
    let (mut app, rx) = loaded();
    app.open_queue();
    answer(&mut app, &rx, ResponseKind::Queue(Ok(queue_view())));
    app
}

/// **The Queue with nothing in it**, which is core's own sentence and no list.
#[must_use]
pub fn on_queue_with_nothing() -> App {
    let (mut app, rx) = loaded();
    app.open_queue();
    answer(
        &mut app,
        &rx,
        ResponseKind::Queue(Ok(stikk_core::QueueView {
            heading: "Nothing is queued.".to_string(),
            thresholds: Vec::new(),
            patches: Vec::new(),
            foot: None,
            head: None,
        })),
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Block detail

/// **Block detail at its worst case**: a full-length id, the files listed with a long path and a
/// mode prikk did not report, and the patches listed.
#[must_use]
pub fn block_detail_view() -> stikk_core::BlockDetailView {
    stikk_core::BlockDetailView {
        row: stikk_prikk::BlockRow {
            block_id: long_id('1'),
            ref_state_id: long_id('d'),
            update_seq: 14,
            kind: "Merge".to_string(),
            rollback_block: true,
            parents: 2,
            // **This fixture makes no claim about parentage** (RFC 091 decision 1): Block detail
            // draws the row prikk reported, and asks nothing about which block a block was made
            // from. `NotReported` is the value that makes no claim.
            parent_block_ids: stikk_prikk::ParentsNamed::NotReported,
            patches: 2,
            rollback_patches: 1,
            required_attestations: 1,
            // **Two patch messages** (RFC 015 F1), which Block detail draws **only where the
            // Patches section is not** (Handoff C §3, B8). This fixture lists its patches, so the
            // messages belong beside them and no second list is drawn; `on_block_detail_unreported`
            // is the same block with its patches unread, where these are the only messages there
            // are.
            messages: vec![
                stikk_prikk::PatchMessage {
                    patch_id: long_id('2'),
                    message: "the message a reader is here for".to_string(),
                },
                stikk_prikk::PatchMessage {
                    patch_id: long_id('3'),
                    message: "a second patch, a second message".to_string(),
                },
            ],
            previous_ref_state: Some(long_id('9')),
        },
        is_tip: true,
        state: stikk_core::BlockState::Listed(stikk_prikk::StateFiles {
            target_block: long_id('1'),
            files: vec![
                stikk_prikk::StateFile {
                    path: LONG_PATH.to_string(),
                    kind: Some("file".to_string()),
                    mode: Some(33188),
                },
                stikk_prikk::StateFile {
                    path: "notes.txt".to_string(),
                    kind: None,
                    mode: None,
                },
            ],
            total_bytes: 4096,
        }),
        patches: stikk_core::BlockPatches::Listed(vec![
            stikk_core::BlockPatchRow {
                patch: stikk_prikk::ShownPatch {
                    patch_id: long_id('2'),
                    queued: false,
                    operations: Vec::new(),
                },
                message: stikk_core::PatchMessageState::Text(
                    "a change, and a second line\nwhich the summary shows as an ellipsis"
                        .to_string(),
                ),
            },
            stikk_core::BlockPatchRow {
                patch: stikk_prikk::ShownPatch {
                    patch_id: long_id('3'),
                    queued: false,
                    operations: Vec::new(),
                },
                message: stikk_core::PatchMessageState::NotReported,
            },
        ]),
    }
}

/// A program on Block detail, reached as a user reaches it: History, then the drill-in.
#[must_use]
pub fn on_block_detail() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.select_screen_or_row();
    answer(
        &mut app,
        &rx,
        ResponseKind::BlockState {
            reff: "heads/main".to_string(),
            result: Ok(block_detail_view()),
        },
    );
    app
}

/// **Block detail where neither list could be had**: both sentences, which is the state
/// `C-T2c′` exists for — one from stikk's own band, one from a failed read.
#[must_use]
pub fn on_block_detail_unreported() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.select_screen_or_row();
    answer(
        &mut app,
        &rx,
        ResponseKind::BlockState {
            reff: "heads/main".to_string(),
            result: Ok(stikk_core::BlockDetailView {
                is_tip: false,
                state: stikk_core::BlockState::Unreported(45),
                patches: stikk_core::BlockPatches::Failed(
                    "refusal: prikk refused to read this block".to_string(),
                ),
                ..block_detail_view()
            }),
        },
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Patch detail

/// **Patch detail at its worst case**: a full-length id, every kind of row, and content whose
/// whitespace must survive the drawing.
#[must_use]
pub fn patch_detail_view() -> stikk_core::PatchDetailView {
    stikk_core::PatchDetailView {
        patch_id: long_id('2'),
        heading: vec![
            "queued, not yet sealed".to_string(),
            "a change, and its message".to_string(),
        ],
        operations: vec![stikk_core::OperationView {
            title: vec![
                stikk_core::Piece::said("text edit in "),
                stikk_core::Piece::name(LONG_PATH),
            ],
            rows: vec![
                stikk_core::OperationRow::Said("span 1, 12 byte(s) replaced".to_string()),
                // **Two spaces inside the quotes**, which is what a verbatim row is for: a layout
                // that collapsed them would draw an edit as no change at all (`T-T4`).
                stikk_core::OperationRow::Content("\"    let n  =  1;\\n\"".to_string()),
                stikk_core::OperationRow::Named(vec![
                    stikk_core::Piece::said("node "),
                    stikk_core::Piece::name(long_id('7')),
                ]),
            ],
            raw: vec!["{\"op\":\"EditText\",\"node\":\"7777\"}".to_string()],
        }],
        unreported: false,
        foot: Some("v shows prikk's own fields.".to_string()),
    }
}

/// A program on Patch detail, reached through the Queue.
#[must_use]
pub fn on_patch_detail() -> App {
    let (mut app, rx) = loaded();
    app.open_queue();
    answer(&mut app, &rx, ResponseKind::Queue(Ok(queue_view())));
    app.select_screen_or_row();
    answer(
        &mut app,
        &rx,
        ResponseKind::PatchDetail(Ok(patch_detail_view())),
    );
    app
}

/// **Patch detail where this prikk reports no content at all**: the foot carries the reason, and
/// the operation list is empty because there was nothing to ask for.
#[must_use]
pub fn on_patch_detail_unreported() -> App {
    let (mut app, rx) = loaded();
    app.open_queue();
    answer(&mut app, &rx, ResponseKind::Queue(Ok(queue_view())));
    app.select_screen_or_row();
    answer(
        &mut app,
        &rx,
        ResponseKind::PatchDetail(Ok(stikk_core::PatchDetailView {
            operations: Vec::new(),
            unreported: true,
            foot: Some(
                "stikk reads a patch's content from prikk 0.39 on; this is 0.38.".to_string(),
            ),
            ..patch_detail_view()
        })),
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Compare

/// **Compare at its worst case**: three entries, a hunk whose lines carry trailing whitespace, a
/// withheld note, and a path prikk could not compare.
#[must_use]
pub fn compare_view() -> stikk_core::CompareView {
    let side = |tag: char| stikk_core::ComparedSide {
        point: long_id(tag),
        target: stikk_prikk::DiffTarget::Block(long_id(tag)),
        queued: stikk_prikk::QueuedOnSide::NotApplicable,
    };
    stikk_core::CompareView::Listed(stikk_core::Compared {
        from: side('2'),
        to: side('1'),
        entries: vec![stikk_core::ComparedEntry {
            status: "modified".to_string(),
            title: vec![stikk_core::Piece::name(LONG_PATH)],
            facts: vec![vec![stikk_core::Piece::said("text, 96 -> 98 byte(s)")]],
            minimal_note: Some("prikk minimized this diff.".to_string()),
            rows: vec![
                stikk_core::HunkRow::Header("@@ -1 +1 @@".to_string()),
                stikk_core::HunkRow::Line {
                    marker: '-',
                    content: "    println!(\"hello\");".to_string(),
                },
                // **Trailing whitespace, deliberately**: the change *is* the whitespace.
                stikk_core::HunkRow::Line {
                    marker: '+',
                    content: "    println!(\"hello\");  ".to_string(),
                },
                stikk_core::HunkRow::Withheld(
                    "prikk withheld the rest: it is longer than stikk shows.".to_string(),
                ),
            ],
            raw: vec!["{\"path\":\"long\"}".to_string()],
        }],
        unsupported: vec![stikk_prikk::UnsupportedPath {
            path: "a link".to_string(),
            refusal: "unsupported-path: symlinks are not represented".to_string(),
        }],
    })
}

/// **Compare on a pair of refs the reader chose** (Handoff D §1.1): the one source whose heading
/// says which side was marked and which selected, because neither is older in any sense stikk can
/// read off the pointers (RFC 041 decision 2).
#[must_use]
pub fn on_compare_a_pair_the_reader_chose() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.compare();
    answer(
        &mut app,
        &rx,
        ResponseKind::Compare {
            opened: stikk_app::CompareSource::RefPair {
                from: "heads/main".to_string(),
                to: "heads/other".to_string(),
            },
            result: Ok(compare_view()),
        },
    );
    app
}

/// A program on Compare, reached from History.
#[must_use]
pub fn on_compare() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.compare();
    answer(
        &mut app,
        &rx,
        ResponseKind::Compare {
            opened: stikk_app::CompareSource::MadeFrom,
            result: Ok(compare_view()),
        },
    );
    app
}

/// **Compare below the band**, where stikk asked for nothing and says so.
#[must_use]
pub fn on_compare_unreported() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.compare();
    answer(
        &mut app,
        &rx,
        ResponseKind::Compare {
            opened: stikk_app::CompareSource::MadeFrom,
            result: Ok(stikk_core::CompareView::Unreported(37)),
        },
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Merge plan

/// **The merge plan at its worst case**: two long ref names, a full-length baseline, and twelve of
/// prikk's own lines.
#[must_use]
pub fn merge_plan_view() -> stikk_core::MergePlanView {
    stikk_core::MergePlanView {
        from: LONG_REF.to_string(),
        into: "heads/main".to_string(),
        baseline: long_id('b'),
        lines: (1..=12)
            .map(|n| format!("prikk says: pair {n} is confluent"))
            .collect(),
        // **The worst case is the plan that cannot be merged**, because that is the one with a
        // sentence to say about it (`not_confluent`).
        next_step: None,
        outcome: stikk_prikk::MergeOutcome::Conflict,
        // One operation to adopt: a plan with none is blocked before the card (RFC 086 §4), so
        // the worst case to draw is a plan that does bring something in.
        right_operations: Some(1),
    }
}

/// A program on the Merge plan, reached by marking one ref and planning into another.
#[must_use]
pub fn on_merge_plan() -> App {
    let (mut app, rx) = loaded();
    app.open_ref_picker();
    answer(
        &mut app,
        &rx,
        ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: [("heads/main", '4'), (LONG_REF, '7')]
                .into_iter()
                .map(|(name, tag)| stikk_prikk::RefEntry {
                    name: name.to_string(),
                    id: long_id(tag),
                    closed: false,
                    received: false,
                })
                .collect(),
            unpublished_current: stikk_prikk::UnpublishedBranch::None,
        })),
    );
    app.mark_block();
    app.nav_down();
    app.begin_merge_plan();
    answer(
        &mut app,
        &rx,
        ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(Box::new(
            merge_plan_view(),
        )))),
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Bundle

/// **A bundle prikk read, at its worst case**: `verify`'s lines, a conflict prikk did not
/// determine, two sealers of different standing, and a security warning.
#[must_use]
pub fn bundle_view() -> stikk_core::BundleOpened {
    stikk_core::BundleOpened::Read(Box::new(stikk_core::BundleView {
        path: "shared/the-whole-team-agreed-this-was-a-good-name.bundle".to_string(),
        note: None,
        verified: vec![
            "bundle verify: ok".to_string(),
            "note: a bundle's seal names a key; it does not prove the key signed it.".to_string(),
        ],
        preview: stikk_prikk::BundlePreviewRead {
            bundle_ref: LONG_REF.to_string(),
            local_ref: "heads/main".to_string(),
            connectivity: stikk_prikk::Connectivity::Diverged,
            conflict: None,
            conflict_detail: Some("prikk could not determine whether it applies.".to_string()),
            sealed_by: vec!["maintainer-1".to_string()],
            sealed_by_note: "prikk reports the sealing key ids only.".to_string(),
            seal_outcomes: None,
            import_refusals: Some(vec![stikk_prikk::ImportRefusal {
                id: "received-ref-exists".to_string(),
                message: "error: a received ref of that name is already here".to_string(),
            }]),
            // **Every shape of size prikk reports**, including the two it reports as one-sided:
            // a file created has no *before*, and one removed has no *after* (`C-T2c′`).
            effects: vec![
                stikk_prikk::BundleEffect {
                    path: LONG_PATH.to_string(),
                    kind: stikk_prikk::EffectKind::Edited,
                    current_bytes: Some(96),
                    after_bytes: Some(98),
                },
                stikk_prikk::BundleEffect {
                    path: "docs/new.md".to_string(),
                    kind: stikk_prikk::EffectKind::Created,
                    current_bytes: None,
                    after_bytes: Some(12),
                },
                stikk_prikk::BundleEffect {
                    path: "docs/old.md".to_string(),
                    kind: stikk_prikk::EffectKind::Deleted,
                    current_bytes: Some(40),
                    after_bytes: None,
                },
            ],
            rename_note: "note: a delete and a create above may be one move; prikk does not say."
                .to_string(),
        },
        sentence: stikk_core::DIVERGED_UNDETERMINED,
        sealers: stikk_core::SealerTrustRead::Judged(vec![
            stikk_core::Sealer {
                key_id: "maintainer-1".to_string(),
                trust: stikk_core::SealerTrust::NamesATrustedKey,
                trusted_here: Some(long_id('5')),
            },
            stikk_core::Sealer {
                key_id: "someone-else".to_string(),
                trust: stikk_core::SealerTrust::NotTrusted,
                trusted_here: None,
            },
        ]),
        warning: None,
    }))
}

/// A program on the Bundle screen, reached through the program's own intent.
#[must_use]
pub fn on_bundle() -> App {
    let (mut app, rx) = loaded();
    app.begin_open_bundle();
    for ch in "shared/the-whole-team-agreed-this-was-a-good-name.bundle".chars() {
        app.input_char(ch);
    }
    app.select();
    answer(&mut app, &rx, ResponseKind::OpenBundle(Ok(bundle_view())));
    app
}

/// **A bundle prikk refused**: its words, verbatim, and the path beside them.
#[must_use]
pub fn on_bundle_refused() -> App {
    let (mut app, rx) = loaded();
    app.begin_open_bundle();
    for ch in "shared/feature.bundle".chars() {
        app.input_char(ch);
    }
    app.select();
    answer(
        &mut app,
        &rx,
        ResponseKind::OpenBundle(Ok(stikk_core::BundleOpened::Refused {
            path: "shared/feature.bundle".to_string(),
            message: "malformed persisted data: unexpected end of bundle".to_string(),
        })),
    );
    app
}

/// **A bundle an import would change nothing in** (Handoff C §3, A8): the claim that reads worst
/// as a zero in a template.
#[must_use]
pub fn on_bundle_with_no_effects() -> App {
    bundle_with(|read| read.preview.effects = Vec::new())
}

/// **A bundle nothing refuses, whose tip prikk printed**/// **A bundle nothing refuses, whose tip prikk printed** (Handoff C §3, B3): the one case where
/// an import would be offered, so the claim is where the work would land.
#[must_use]
pub fn on_bundle_that_would_land() -> App {
    bundle_with(|read| {
        read.verified = vec![
            "bundle verify: ok".to_string(),
            format!("tip block: {}", "a3".repeat(32)),
        ];
        read.preview.import_refusals = None;
    })
}

/// **A bundle nothing refuses, whose verification carries no `tip block:` line** (Handoff C §3,
/// B3): without it there is no older-bundle guard, and stikk says so rather than offering an
/// import it cannot guard.
#[must_use]
pub fn on_bundle_with_no_tip() -> App {
    bundle_with(|read| {
        read.verified = vec!["bundle verify: ok".to_string()];
        read.preview.import_refusals = None;
    })
}

/// The worst-case bundle with one thing about it changed.
fn bundle_with(change: impl FnOnce(&mut stikk_core::BundleView)) -> App {
    let stikk_core::BundleOpened::Read(mut read) = bundle_view() else {
        panic!("the fixture is a bundle prikk read");
    };
    change(&mut read);
    let (mut app, rx) = loaded();
    app.begin_open_bundle();
    for ch in "shared/feature.bundle".chars() {
        app.input_char(ch);
    }
    app.select();
    answer(
        &mut app,
        &rx,
        ResponseKind::OpenBundle(Ok(stikk_core::BundleOpened::Read(read))),
    );
    app
}

// ------------------------------------------------------------------------------------------------
// The cards (Handoff D §3)

/// **The action list**, opened the way a reader opens it: `Enter` on the row History has focused.
#[must_use]
pub fn on_action_list() -> App {
    let mut app = on_history();
    app.select();
    app
}

/// **The palette over a session whose author key this repository retired** (RFC 090 decision 2).
///
/// The measured case (RFC 090 F3): both keys usable, so the capability is **Maintainer** and the
/// ladder would offer authoring. What withholds Commit here is the author role itself.
#[must_use]
pub fn on_palette_with_a_retired_author_key() -> App {
    let mut view = orientation_view();
    view.readiness.author_retired = true;
    view.retired_author_key_id = Some("ed25519-f9351bae8e9296a5".to_string());
    assert_eq!(
        view.capability,
        stikk_model::Capability::Maintainer,
        "the fixture is the case worth testing only while the capability is unchanged"
    );
    let (tx, _rx) = mpsc::channel();
    let mut app = App::from_state("/repo", OrientationState::Loaded(view), tx);
    app.open_palette();
    app
}

/// **The palette**, empty — every action the catalog offers, in its own order.
#[must_use]
pub fn on_palette() -> App {
    let mut app = on_history();
    app.open_palette();
    app
}

/// **The palette over a History row wide enough to reach the card's own bar** (Handoff D, rule 4).
///
/// `windows-latest` found the bar check reporting a text that is **not on the screen**: in Segoe
/// UI, History's `needs 2 attestation(s)` is wider than it is here, and reached x = 554 where the
/// palette's bar is painted. **This fixture reaches it in any font**, so the measurement that
/// found it can be made on this machine too.
#[must_use]
pub fn on_palette_over_a_wide_row() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    let mut view = history_view();
    if let Some(block) = view.blocks.first_mut() {
        block.kind = "Normal, and a kind word long enough to reach the card's own scrollbar \
             wherever on the screen the card is centred, which since the card became a card \
             again is further to the right than it was"
            .to_string();
    }
    answer(&mut app, &rx, ResponseKind::History(Ok(view)));
    app.open_palette();
    app
}

/// **The palette with a filter that leaves a few rows**/// **The palette with a filter that leaves a few rows** (§3.4), typed one character at a time as
/// a reader types it.
#[must_use]
pub fn on_palette_filtered() -> App {
    let mut app = on_palette();
    for ch in "ref".chars() {
        app.input_char(ch);
    }
    app
}

/// **The palette with a filter that leaves none**, which is the one state the card has words of
/// its own for.
#[must_use]
pub fn on_palette_matching_nothing() -> App {
    let mut app = on_palette();
    for ch in "zzz".chars() {
        app.input_char(ch);
    }
    app
}

/// **The ref picker** (RFC 037), with the refs the fixture's repository has.
#[must_use]
pub fn on_ref_picker() -> App {
    let (mut app, rx) = loaded();
    app.open_ref_picker();
    answer(
        &mut app,
        &rx,
        ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: vec![
                ref_entry("heads/main"),
                ref_entry(LONG_REF),
                ref_entry("remotes/heads/main"),
            ],
            // **The branch the repository is on, before its first seal** (RFC 037 decision 4):
            // prikk does not report it as a ref, and the card names it in stikk's own words.
            unpublished_current: stikk_prikk::UnpublishedBranch::Branch("heads/new".to_string()),
        })),
    );
    app
}

/// **The ref picker over a repository with many branches** (RFC 085 §3) — opened the same way,
/// answered the same way, with twenty refs instead of three.
///
/// [`on_ref_picker`]'s three refs make a card **shorter than every window of the matrix**, so the
/// list has nothing to scroll and the question §3 asks of it — who moves the card when the cursor
/// goes below the fold — cannot be put to it at all. Twenty branches is an ordinary repository.
#[must_use]
pub fn on_a_long_ref_picker() -> App {
    let (mut app, rx) = loaded();
    app.open_ref_picker();
    let mut refs = vec![ref_entry("heads/main"), ref_entry(LONG_REF)];
    for n in 1..=18 {
        refs.push(ref_entry(&format!("heads/branch-{n:02}")));
    }
    answer(
        &mut app,
        &rx,
        ResponseKind::Refs(Ok(stikk_core::RefList {
            refs,
            unpublished_current: stikk_prikk::UnpublishedBranch::Branch("heads/new".to_string()),
        })),
    );
    app
}

/// One ref, as prikk reports it.
/// **A ref name whose last segment is one unbreakable word wider than the card** (RFC 087 §6).
///
/// [`LONG_REF`] is long but **breakable**: its hyphens and slashes are break opportunities, so a
/// card wraps it onto three lines and nothing of it is lost. The question §6 asks is the other one
/// -- a word with no break in it at all, wider than the row it is drawn in, which cannot wrap and
/// so must either overflow its row or be clipped. prikk accepts such a ref name: a branch is a
/// path of segments, and nothing requires a segment to carry punctuation.
const UNBREAKABLE_REF: &str =
    "heads/feature/thewholeteamagreedthiswasagoodnameforthebranchthatrewritesthepipeline";

/// **A path whose last segment is one unbreakable word**, the same question for the other shape
/// (RFC 087 §6). prikk reports a repository path, and a file name has no required punctuation.
const UNBREAKABLE_PATH: &str =
    "crates/thewholeteamagreedthiswasagoodnameforthecratethatrewritesthepipeline/src/mod.rs";

/// **The ref picker with its cursor on a name no row can wrap** (RFC 087 §6).
///
/// Two refs, so the cursor can be moved onto the second by the key a reader presses, and the row
/// under the cursor is the one `chosen_row` draws as a control.
#[must_use]
pub fn on_a_ref_name_wider_than_the_card() -> App {
    picker_listing(UNBREAKABLE_REF)
}

/// **The same picker, listing a path instead** (RFC 087 §6).
///
/// **Why the ref picker.** `chosen_row` is drawn in two places -- the ref picker and the action
/// list -- and the action list's entries are the catalog's own action names, which this app
/// writes. So the only row of a picker that carries a name from outside this app is the ref
/// picker's, and a path is measured there: the card draws the string prikk reported, whatever its
/// shape. Where a path really is drawn in a card, it is the action list's **subject**
/// (`meta_id_text`, not a control), which [`rules`](crate::rules) measures beside this.
#[must_use]
pub fn on_a_path_wider_than_the_card() -> App {
    picker_listing(UNBREAKABLE_PATH)
}

/// The ref picker over `heads/main` and one other name, answered as prikk answers.
fn picker_listing(name: &str) -> App {
    let (mut app, rx) = loaded();
    app.open_ref_picker();
    answer(
        &mut app,
        &rx,
        ResponseKind::Refs(Ok(stikk_core::RefList {
            refs: vec![ref_entry("heads/main"), ref_entry(name)],
            unpublished_current: stikk_prikk::UnpublishedBranch::None,
        })),
    );
    app
}

fn ref_entry(name: &str) -> stikk_prikk::RefEntry {
    stikk_prikk::RefEntry {
        name: name.to_string(),
        id: long_id('7'),
        closed: false,
        received: name.starts_with("remotes/"),
    }
}

/// **A refusal**, in prikk's own words, with the next steps stikk offers for it.
#[must_use]
pub fn on_refusal() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Err(stikk_model::StikkError::Refusal {
            message: "error: repository format 9 is not supported by this build\nnote: upgrade \
                      prikk, or open this repository with the version that wrote it"
                .to_string(),
        })),
    );
    app
}

/// **stikk stopped** (RFC 013): every line of it is stikk's own voice.
#[must_use]
pub fn on_stale() -> App {
    let (mut app, rx) = loaded();
    app.open_changes();
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Err(stikk_model::StikkError::Stale {
            operation: "commit".to_string(),
            cause: stikk_model::StaleCause::Worktree,
        })),
    );
    app
}

/// **A trust write confirmed against a list that had moved** (RFC 086 decision 6, point 1): the
/// stale card with the new cause, reached the way a reader reaches it -- the worker's answer to a
/// trust write, which is where this error comes from.
///
/// **Its own fixture rather than a parameter on [`on_stale`]**: the words differ by cause, so a rule
/// that drew one cause's card has never drawn the other's, and the three causes' sentences are
/// three sentences to read whole.
///
/// **The removal is armed and confirmed first**, which is not ceremony. `apply_trust_write` answers
/// through `loading_at(seq)` and **drops an answer with no card in flight**, so a fixture that only
/// opened the Trust view and handed the program this error built an app with no card on it at all --
/// and every rule reading that fixture would have passed over an empty screen. The assertion at the
/// end is what says which of the two happened.
#[must_use]
pub fn on_stale_trust() -> App {
    let (mut app, rx) = on_a_remove_key_confirmation();
    // Read to its end and confirmed by name, as the tier requires -- the same path
    // `a_wrong_typed_name_keeps_the_card_and_says_why` drives through the window.
    if let Some(surface) = app.reading_surface() {
        app.report_reading(stikk_app::Reading {
            surface,
            more_above: false,
            at_end: true,
        });
    }
    for ch in "someone-else".chars() {
        app.handle(stikk_app::Intent::Input(ch));
    }
    let _ = app.select();
    // **And the list it was drawn from had moved**, which is the only answer core gives for that.
    answer_latest(
        &mut app,
        &rx,
        ResponseKind::TrustWrite(Err(stikk_model::StikkError::Stale {
            operation: stikk_core::REMOVE_OPERATION.to_string(),
            cause: stikk_model::StaleCause::Trust,
        })),
    );
    assert!(
        matches!(
            app.top_card(),
            Some((
                stikk_app::Overlay::Stale {
                    cause: stikk_model::StaleCause::Trust,
                    ..
                },
                _
            ))
        ),
        "the fixture reaches the stale card, not an empty screen: {:?}",
        app.top_card()
    );
    app
}

/// **The session's refusals**, with one in it — reached the way a reader reaches it, after the
/// refusal that put it there.
#[must_use]
pub fn on_refusals() -> App {
    let mut app = on_refusal();
    app.back();
    app.open_refusals();
    app
}

/// **A refusals card longer than the window** (Handoff D §3.4): rule 8's four cases want a card
/// that cannot be read at a glance, and the Glossary was the only one Handoff A had.
#[must_use]
pub fn on_many_refusals() -> App {
    let (mut app, rx) = loaded();
    for at in 0..12 {
        app.open_verify();
        answer(
            &mut app,
            &rx,
            ResponseKind::Verify(Err(stikk_model::StikkError::Refusal {
                message: format!(
                    "error: refusal {at} — prikk refused this read, and said why in a sentence \
                     long enough to wrap at the width this card is drawn at"
                ),
            })),
        );
        app.back();
    }
    app.open_refusals();
    app
}

/// **The refusals card with nothing in it**/// **The refusals card with nothing in it**, which is a session that has had none.
#[must_use]
pub fn on_refusals_with_nothing() -> App {
    let mut app = on_orientation();
    app.open_refusals();
    app
}

/// **The background operations**, with one of each state this session can show.
#[must_use]
pub fn on_operations() -> App {
    let (mut app, rx) = loaded();
    app.open_history();
    // The request History made is still in flight, so the card has a running row to draw.
    app.open_operations();
    let _ = rx;
    app
}

/// **The background operations, more of them than a card can hold** (review C5).
///
/// Each screen opened without an answer leaves one request running, and the card lists them all —
/// so a dozen of them is a card longer than the window, which is what `↓` has to be able to read.
#[must_use]
pub fn on_many_operations() -> App {
    let (mut app, rx) = loaded();
    for _ in 0..6 {
        app.open_history();
        app.open_changes();
        app.open_verify();
        app.open_trust();
    }
    app.open_operations();
    let _ = rx;
    app
}

/// **A screen waiting for its answer**: a request has gone out and the answer has not come back.
///
/// **Not an `Overlay::Loading`** — every path to that card runs through a writing card's preview,
/// which Handoff D does not draw.
#[must_use]
pub fn on_loading() -> App {
    let (mut app, _rx) = loaded();
    app.open_trust();
    app
}

// ------------------------------------------------------------------------------------------------
// Trust

/// **Trust at its worst case**: three keys with full-length public keys, one of them yours, and
/// `key status` unread, so no row would be marked.
#[must_use]
pub fn trust_view() -> stikk_core::TrustView {
    stikk_core::TrustView::Listed {
        rows: vec![
            stikk_core::TrustRow {
                key_id: "the-maintainer-whose-id-is-long".to_string(),
                public_key: long_id('5'),
                yours: true,
                soundness: stikk_core::KeySoundness::Sound,
            },
            stikk_core::TrustRow {
                key_id: "someone-else".to_string(),
                public_key: long_id('6'),
                yours: false,
                soundness: stikk_core::KeySoundness::Sound,
            },
        ],
        own_key_unknown: None,
    }
}

/// **prikk 0.62.0's own sentence for a key it marks** (RFC 077 decision 2), from
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/defect.txt`.
pub const PRIKKS_DEFECT: &str = "ed25519-d7835618377a6b6b has the shape of a fingerprint but is \
                                 not this key's own id, which is ed25519-ba87c2bb58dcf5fd; what \
                                 it signed verifies as before, and a reader may take the id for a \
                                 fingerprint";

/// **Trust with a key prikk marks as defective** (RFC 077 decision 2): prikk 0.61 began refusing
/// an adoption under an id that is not the key's own, and marks the ones an earlier prikk stored.
/// The key stays adopted, so it stays listed -- with prikk's sentence under it.
#[must_use]
pub fn on_trust_with_a_defect() -> App {
    let (mut app, rx) = loaded();
    app.open_trust();
    let stikk_core::TrustView::Listed {
        mut rows,
        own_key_unknown,
    } = trust_view()
    else {
        panic!("the fixture is a listed policy");
    };
    if let Some(last) = rows.last_mut() {
        last.key_id = "ed25519-d7835618377a6b6b".to_string();
        last.soundness = stikk_core::KeySoundness::Defective(PRIKKS_DEFECT.to_string());
    }
    answer(
        &mut app,
        &rx,
        ResponseKind::TrustRead(Ok(stikk_core::TrustView::Listed {
            rows,
            own_key_unknown,
        })),
    );
    app
}

/// A program on Trust.
#[must_use]
pub fn on_trust() -> App {
    let (mut app, rx) = loaded();
    app.open_trust();
    answer(&mut app, &rx, ResponseKind::TrustRead(Ok(trust_view())));
    app
}

/// **Trust with no adopted key, and `key status` unread** — the list is prikk's and does not depend
/// on that read, so it is still shown with one line saying why no row is marked.
#[must_use]
pub fn on_trust_with_nothing() -> App {
    let (mut app, rx) = loaded();
    app.open_trust();
    answer(
        &mut app,
        &rx,
        ResponseKind::TrustRead(Ok(stikk_core::TrustView::Listed {
            rows: Vec::new(),
            own_key_unknown: Some(stikk_core::OWN_KEY_UNKNOWN.to_string()),
        })),
    );
    app
}

// ------------------------------------------------------------------------------------------------
// Verify

/// **Verify at its worst case**: a failing verdict, two conditions, nine stages with details, and
/// prikk's own fields.
#[must_use]
pub fn verify_view() -> stikk_core::VerifyView {
    stikk_core::VerifyView::Checked(Box::new(stikk_core::Checked {
        ok: false,
        conditions: vec![
            stikk_core::ConditionRow {
                id: "wal-replay".to_string(),
                message: "the active WAL does not replay to the ref's tip".to_string(),
            },
            stikk_core::ConditionRow {
                id: "object-connectivity".to_string(),
                message: "an object is referenced and absent".to_string(),
            },
        ],
        stages: [
            ("objects", "ok", None),
            ("refs", "ok", None),
            ("wal-replay", "failed", Some("the WAL stops at record 12")),
            ("wal-persistence", "blocked", Some("wal-replay")),
            ("commit-witness", "evaluated", None),
            ("commit-index", "ok", None),
            ("wal-ordering", "ok", None),
            ("received-refs", "ok", None),
            (
                "object-connectivity",
                "failed",
                Some("one object is absent"),
            ),
        ]
        .into_iter()
        .map(|(stage, status, detail)| stikk_core::StageRow {
            stage: stage.to_string(),
            status: status.to_string(),
            detail: detail.map(ToString::to_string),
        })
        .collect(),
        sessions: Some(stikk_prikk::ActiveSessions {
            count: 2,
            verified_count: 1,
        }),
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: stikk_prikk::TempFiles::default(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        trust_issues: Vec::new(),
        raw: vec!["{\"verdict\":{\"ok\":false}}".to_string()],
    }))
}

/// A program on Verify.
#[must_use]
pub fn on_verify() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    answer(&mut app, &rx, ResponseKind::Verify(Ok(verify_view())));
    app
}

/// **A sound verdict with what prikk attached to it** (RFC 076 decision 3): prikk 0.60 reports
/// received history signed by a key this repository has not adopted as information beside a
/// sound verdict, and a publication in flight the same way.
#[must_use]
pub fn on_verify_with_received_history() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.ok = true;
    checked.conditions = Vec::new();
    checked.received = vec![stikk_core::ReceivedRow {
        message: "received history signed by ed25519-0f1e2d3c4b5a6978, which this repository has \
                  not adopted, is not verified"
            .to_string(),
        key_id: "ed25519-0f1e2d3c4b5a6978".to_string(),
    }];
    checked.publications = vec![stikk_core::PublicationRow {
        message: "publication of heads/main is still in flight".to_string(),
        reff: Some("heads/main".to_string()),
    }];
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Checked(checked))),
    );
    app
}

/// **A sound verdict with what prikk set aside beside it** (RFC 084 decision 7): from prikk 0.66 a
/// record only closed branches reach, signed by a key that does not count here, is reported and the
/// verdict stays sound. Drawn as information, with **the verdict above it prikk's, unchanged**.
#[must_use]
pub fn on_verify_with_a_set_aside_record() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(verify_view_with_a_set_aside_record())),
    );
    app
}

/// **The view that fixture answers with**, so a rule can ask core for the sentence it draws rather
/// than retype it (RFC 084 decision 7).
#[must_use]
pub fn verify_view_with_a_set_aside_record() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.ok = true;
    checked.conditions = Vec::new();
    // **prikk's own sentence, which is the whole row** (RFC 084 decision 7, amended 2026-12-14).
    checked.set_aside = vec![stikk_core::SetAsideRow {
        message: format!(
            "block {}, signed by ed25519-0f1e2d3c4b5a6978, which does not count here, is reached \
             only by closed branches (heads/old): set aside, still readable (`prikk extract --ref \
             heads/old <dir>`); writers refuse to build on it",
            "c".repeat(64)
        ),
    }];
    stikk_core::VerifyView::Checked(checked)
}

/// **A sound verdict with what prikk noted beside it** (RFC 089 decision 3): from prikk 0.71 a
/// block nothing local reaches is noted and the repository passes, where 0.70 failed the verdict
/// over the same delivery. Drawn as information, with **the verdict above it prikk's, unchanged**.
///
/// **One note of each kind**, because stikk's sentence is chosen by which it is.
#[must_use]
pub fn on_verify_with_notes() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(verify_view_with_notes())),
    );
    app
}

/// **The same note under a verdict that failed** (RFC 089 decision 3): prikk can note a block while
/// failing the verdict for another reason, and hiding the note under the failure would be the same
/// defect in the other direction.
#[must_use]
pub fn on_verify_failed_with_a_note() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    // `verify_view` is already a failing verdict with two conditions: the note is what is added.
    checked.not_replayed = vec![not_replayed_row(stikk_prikk::ReachedBy::Nothing)];
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Checked(checked))),
    );
    app
}

/// **The view those fixtures answer with**, so a rule can ask core for the sentences it draws
/// rather than retype them (RFC 089 decision 3).
#[must_use]
pub fn verify_view_with_notes() -> stikk_core::VerifyView {
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.ok = true;
    checked.conditions = Vec::new();
    checked.not_replayed = vec![
        not_replayed_row(stikk_prikk::ReachedBy::Received),
        not_replayed_row(stikk_prikk::ReachedBy::Nothing),
    ];
    stikk_core::VerifyView::Checked(checked)
}

/// One note, with **prikk's own reason** as prikk 0.71 wrote it -- verbatim from the architect's
/// measurement (`.git-exclude/reports/089-prikk-0-71-rebaseline/architect/m71.txt`, M4), which is
/// what makes the two voices' widths real in a frame.
#[must_use]
pub fn not_replayed_row(reach: stikk_prikk::ReachedBy) -> stikk_core::NotReplayedRow {
    let block = "072ff21772df37f5ee451ad934ffbfd34aa1f625bfd0edc66771cbe305d337fa";
    stikk_core::NotReplayedRow {
        reach,
        short_id: block.chars().take(12).collect(),
        reason: format!(
            "integrity error: format-2 Block {block} state root does not match authoritative replay"
        ),
    }
}

/// **The three temporary files prikk 0.62.0 warned about** (RFC 077 decision 3), measured in
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/temp-files-ceiling-0.62.txt`: one
/// whose writer is gone, and two prikk cannot judge, for two different reasons.
#[must_use]
pub fn prikks_temp_files() -> stikk_prikk::TempFiles {
    stikk_prikk::TempFiles {
        stale: vec![stikk_prikk::StaleTemp {
            path: ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.\
                   0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d"
                .to_string(),
            pid: 999_999,
        }],
        unjudgeable: vec![
            stikk_prikk::UnjudgeableTemp {
                path: ".prikk/FORMAT.tmp.999999.1234567890abcdef.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d"
                    .to_string(),
                pid: 999_999,
                reason: stikk_prikk::UnjudgeableReason::OtherMachineOrNamespace,
            },
            stikk_prikk::UnjudgeableTemp {
                path: ".prikk/containers/index.container.tmp.424242.\
                       beefbeefbeefbeefbeefbeefbeefbeef"
                    .to_string(),
                pid: 424_242,
                reason: stikk_prikk::UnjudgeableReason::OldStyleName,
            },
        ],
    }
}

/// **A failed verdict whose reason prikk names only in `publication_trust_issues[]`** (RFC 077
/// §4, finding F-A): the condition says *"repository has publication-trust issues"*, and the
/// damaged chain is named only in the rows beside it. prikk 0.62.0's own code and sentence.
#[must_use]
pub fn on_verify_with_a_publication_trust_failure() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.conditions = vec![stikk_core::ConditionRow {
        id: "publication-trust".to_string(),
        message: "repository has publication-trust issues".to_string(),
    }];
    checked.trust_issues = vec![stikk_core::TrustIssueRow {
        code: "PRIKK-TRUST-CHAIN-BROKEN".to_string(),
        message: "the trust chain is damaged (the chain holds 0 record(s) and its witness \
                  (outside the chain file) records 1: the chain file was lost or cut); no writer \
                  trusts a damaged chain"
            .to_string(),
        object_id: None,
        key_id: None,
    }];
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Checked(checked))),
    );
    app
}

/// **A sound verdict with the files prikk warned about beside it** (RFC 077 decision 3): prikk
/// 0.61 reports the debris an interrupted write left and **leaves the verdict sound**, so a
/// screen drawing the verdict alone would say *sound* over files prikk had just named.
#[must_use]
pub fn on_verify_with_temp_files() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.ok = true;
    checked.conditions = Vec::new();
    checked.temps = prikks_temp_files();
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Checked(checked))),
    );
    app
}

/// **A sound verdict with warnings prikk printed that stikk does not draw** (RFC 078 decision 4).
///
/// prikk 0.63 counts 21 kinds of warning in `warning_counts` and prints a `warning:` line for
/// each, leaving the verdict **sound**. stikk draws two kinds itself (the temporary files, RFC
/// 077) and said nothing at all about the rest. The counts are the shape measured at 0.63 over a
/// format-9 repository holding the new anchor
/// (`.git-exclude/reports/078-prikk-0-63-rebaseline/evidence/warnings-ceiling-0.63.txt`): the
/// anchor prikk did not read, two signature-envelope lines, and the two kinds stikk lists above
/// -- which are **not** counted in what it says it does not show.
#[must_use]
pub fn on_verify_with_other_warnings() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.ok = true;
    checked.conditions = Vec::new();
    checked.temps = prikks_temp_files();
    checked.warnings = stikk_prikk::WarningCounts::reported([
        ("anchor_not_read".to_string(), 1),
        ("signature_envelope".to_string(), 2),
        ("stale_temp_files".to_string(), 1),
        ("unjudgeable_temp_files".to_string(), 2),
    ]);
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Checked(checked))),
    );
    app
}

/// **A sound verdict** (Handoff C §3, B1): prikk ran and reported no failing condition, which is
/// the state both front ends now say rather than leaving blank.
#[must_use]
pub fn on_verify_sound() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    let stikk_core::VerifyView::Checked(mut checked) = verify_view() else {
        panic!("the fixture is a run prikk answered");
    };
    checked.ok = true;
    checked.conditions = Vec::new();
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Checked(checked))),
    );
    app
}

/// **Verify below the band**, where stikk asked for nothing and says so.
#[must_use]
pub fn on_verify_unreported() -> App {
    let (mut app, rx) = loaded();
    app.open_verify();
    answer(
        &mut app,
        &rx,
        ResponseKind::Verify(Ok(stikk_core::VerifyView::Unreported(39))),
    );
    app
}

// =================================================================================================
// Rule 11 — what each screen's view-model supplies, in the view's order
// =================================================================================================

/// **The facts one screen must draw** (rule 11), listed from the view-model rather than from the
/// drawing — which is the whole point: a drawing that drops one is caught by a list built the other
/// way round.
///
/// Numbers are listed as the digits a reader sees, because a count the view supplies is as much a
/// fact as a name it supplies, and a row core returned as pieces is listed as **core's own**
/// `text::compose` renders it — the two text rules and no more.
///
/// **The isolates are not part of a fact.** Whether a name is wrapped in them is rule 12's
/// question and has its own test; rule 11's guard strips them from the drawing before it looks, so
/// neither test can pass or fail for the other's reason.
/// **Every fact a card's own state supplies** (Handoff D §3.4), in the order the card draws them.
///
/// The card's name is the one `cards()` gives it, not the screen under it: a card covers the
/// screen, and what rule 11 asks of a card is that **the card's** facts are all on screen.
#[must_use]
pub fn facts_of_card(card: &str) -> Vec<String> {
    match card {
        // The entries are the catalog's, and the subject is the row the list is about.
        "the action list" => {
            let app = on_action_list();
            let Some((
                stikk_app::Overlay::ActionList {
                    subject, entries, ..
                },
                _,
            )) = app.top_card()
            else {
                panic!("the action list is open");
            };
            let mut facts = vec![subject.clone()];
            facts.extend(entries.iter().map(|action| action.name.to_string()));
            facts
        }
        // Every action the filter leaves, in the catalog's own order.
        "the palette" | "the palette, filtered" => {
            let app = if card == "the palette" {
                on_palette()
            } else {
                on_palette_filtered()
            };
            let Some((stikk_app::Overlay::Palette { filter, .. }, _)) = app.top_card() else {
                panic!("the palette is open");
            };
            stikk_core::actions::matching(filter)
                .iter()
                .map(|action| action.name.to_string())
                .collect()
        }
        // Every ref prikk reported, and the branch before its first seal.
        "the ref picker" => {
            let app = on_ref_picker();
            let Some((stikk_app::Overlay::RefPicker { refs, .. }, _)) = app.top_card() else {
                panic!("the ref picker is open");
            };
            refs.clone()
        }
        // prikk's own message, and the steps stikk offers for it.
        "a refusal" => {
            let app = on_refusal();
            let Some((stikk_app::Overlay::Refusal { card, .. }, _)) = app.top_card() else {
                panic!("the refusal is open");
            };
            let mut facts = vec![card.verbatim.clone()];
            facts.extend(card.gloss.clone());
            facts.extend(card.next_steps.iter().map(|step| step.label.clone()));
            facts
        }
        // stikk's own headline, its gloss, and its steps -- for each cause that has its own.
        "stikk stopped" | "stikk stopped: the trusted keys" => {
            let app = if card == "stikk stopped" {
                on_stale()
            } else {
                on_stale_trust()
            };
            let Some((
                stikk_app::Overlay::Stale {
                    headline,
                    gloss,
                    next_steps,
                    ..
                },
                _,
            )) = app.top_card()
            else {
                panic!("the card is open");
            };
            let mut facts = vec![headline.clone(), gloss.clone()];
            facts.extend(next_steps.iter().map(|step| step.label.clone()));
            facts
        }
        // The first line of each refusal this session recorded.
        "the refusals" => {
            let app = on_refusals();
            let Some((stikk_app::Overlay::Refusals { records, .. }, _)) = app.top_card() else {
                panic!("the refusals are open");
            };
            records
                .iter()
                .map(|record| {
                    record
                        .verbatim
                        .lines()
                        .next()
                        .unwrap_or_default()
                        .to_string()
                })
                .collect()
        }
        // What this session asked prikk for.
        "the operations" => {
            let app = on_operations();
            let Some((stikk_app::Overlay::Operations { operations }, _)) = app.top_card() else {
                panic!("the operations are open");
            };
            operations
                .iter()
                .map(|operation| operation.label.to_string())
                .collect()
        }
        // ----- RFC 079 Handoff B's cards (§7's rule 11) -----
        //
        // **The facts come from the card's own value**, as every list above does: the summary a
        // preview stamped, the lines prikk printed, the warning core built. Nothing here is a
        // sentence written for the test.
        "the switch confirmation" => confirmation_facts(on_the_switch_confirmation()),
        "the merge confirmation" => confirmation_facts(on_the_merge_confirmation()),
        "the seal confirmation" => confirmation_facts(on_the_seal_confirmation()),
        // **The same card over a queue prikk does not call sound** (RFC 090 decision 3): the scene
        // above is at prikk 0.59, below the author outcome's band, so both cards a reader can meet
        // are measured.
        "the seal confirmation over unsound patches" => {
            confirmation_facts(on_the_seal_confirmation_over_unsound_patches())
        }
        "the close-branch confirmation" => confirmation_facts(on_the_close_branch_confirmation()),
        "the remove-key confirmation" => confirmation_facts(on_the_remove_key_confirmation()),
        // **The same card with prikk's own removal plan on it** (RFC 084 decision 4): the plan is
        // an aside, which `confirmation_facts` already walks, so the facts are the same shape --
        // what differs is that there are more of them, and that is what the check is for.
        "the remove-key confirmation with a plan" => {
            confirmation_facts(on_the_remove_key_confirmation_with_a_plan())
        }
        "the remove-key confirmation with two ids" => {
            confirmation_facts(on_the_remove_key_confirmation_with_two_ids())
        }
        // **The same card, and the same facts, with the box ticked** (RFC 085 §2). A tick is the
        // reader's own answer, not a fact the card supplies, so the two scenes are asked for the
        // same three things -- and the given one is asked of its own fixture, so a card that drew
        // a fact only while unticked would still be caught.
        "the seal's consent" | "the seal's consent, given" => {
            let app = if card == "the seal's consent" {
                on_the_seal_consent()
            } else {
                on_the_seal_consent_given()
            };
            let Some((stikk_app::Overlay::SealConsent { reff, .. }, _)) = app.top_card() else {
                panic!("the consent is open");
            };
            vec![
                reff.clone(),
                stikk_core::SEAL_CONSENT_COPY.to_string(),
                stikk_core::actions::by_id("seal.consent")
                    .map(|action| action.name.to_string())
                    .unwrap_or_default(),
            ]
        }
        "the trust conflict" => {
            let app = on_the_trust_conflict();
            let Some((stikk_app::Overlay::TrustConflict { warning }, _)) = app.top_card() else {
                panic!("the conflict is open");
            };
            let mut facts = vec![warning.heading.to_string()];
            facts.extend(warning.rows.iter().map(|row| row.value.clone()));
            facts.extend(warning.body.iter().map(|line| (*line).to_string()));
            facts.extend(warning.detail.clone());
            facts
        }
        "a commit's result" | "an undo recorded" => {
            let app = if card == "a commit's result" {
                on_a_commit_result()
            } else {
                on_an_undo_recorded()
            };
            let result = match app.top_card() {
                Some((stikk_app::Overlay::CommitResult { result }, _)) => result.clone(),
                Some((stikk_app::Overlay::UndoRecorded { result }, _)) => (**result).clone(),
                other => panic!("expected a commit result, got {other:?}"),
            };
            let mut facts = vec![result.patch_id.chars().take(SHORT).collect::<String>()];
            facts.extend(result.changes.iter().map(|change| change.path.clone()));
            facts.extend(result.notes.clone());
            facts
        }
        "an undo stopped" => {
            let app = on_an_undo_stopped();
            let Some((stikk_app::Overlay::UndoStopped { changed, text }, _)) = app.top_card()
            else {
                panic!("the card is open");
            };
            let mut facts: Vec<String> = changed.clone();
            facts.push(stikk_core::NOTHING_WAS_COMMITTED.to_string());
            facts.push(text.clone());
            facts
        }
        "a seal's result" => {
            let app = on_a_seal_result();
            let Some((stikk_app::Overlay::SealResult { result }, _)) = app.top_card() else {
                panic!("the card is open");
            };
            vec![
                result.block_id.chars().take(SHORT).collect::<String>(),
                result.ref_state.chars().take(SHORT).collect::<String>(),
            ]
        }
        "a save's result" => {
            let app = on_a_saved_file();
            let Some((stikk_app::Overlay::SaveResult { saved }, _)) = app.top_card() else {
                panic!("the card is open");
            };
            saved
                .rows()
                .into_iter()
                .map(|(_, line)| line.to_string())
                .collect()
        }
        "a trust write's result" => lines_of_card(on_a_trust_result()),
        "a trust write's result with a second id" => {
            lines_of_card(on_a_trust_result_with_a_second_id())
        }
        "an export's result" => lines_of_card(on_an_export_result()),
        "an import's result" => lines_of_card(on_an_import_result()),
        "a ref write's result" => lines_of_card(on_a_ref_write_result()),
        "a switch's result" => lines_of_card(on_a_switch_result()),
        "a merge's result" => lines_of_card(on_a_merge_result()),
        // ----- RFC 079 Handoff C's nine text prompts (§1) -----
        //
        // **Each prompt's facts are the values its own overlay carries**, read from the fixture
        // and never written out here: the ref a commit is for, the block an undo puts back, the
        // tag and what it points at, the ref a branch starts from, the path a save or export is
        // headed to, the key an id is being chosen for. What has been typed is not a fact the
        // card supplies — it is what the reader is supplying — so it is not in these lists.
        "the commit-message prompt" => prompt_facts(on_the_commit_message_prompt()),
        "the undo-message prompt" => prompt_facts(on_the_undo_message_prompt()),
        "the tag-message prompt" => prompt_facts(on_the_tag_message_prompt()),
        "the ref-name prompt" => prompt_facts(on_the_ref_name_prompt()),
        "the open-a-bundle prompt" => prompt_facts(on_the_bundle_path_prompt()),
        "the export-path prompt" => prompt_facts(on_the_export_path_prompt()),
        "the save-path prompt" => prompt_facts(on_the_save_path_prompt()),
        "the public-key prompt" => prompt_facts(on_the_public_key_prompt()),
        "the key-id prompt" => prompt_facts(on_the_key_id_prompt()),
        other => panic!("no fact list for the card {other}"),
    }
}

/// **The facts one text prompt's own overlay supplies**, in the order the card draws them
/// (`card::prompt`): the value the heading names, and the second one the tag-message prompt has.
///
/// **No `_` arm**, so a tenth prompt is a build error here rather than a card whose facts nothing
/// checks. A prompt that names no value supplies none, and an empty list is the honest answer for
/// it — three of the nine are like that.
fn prompt_facts(app: App) -> Vec<String> {
    use stikk_app::Overlay;
    let Some((overlay, _)) = app.top_card() else {
        panic!("the prompt is open");
    };
    match overlay {
        Overlay::CommitMessage { reff, .. } => vec![reff.clone()],
        // **Core's own short form of the block id**, which is what the card draws.
        Overlay::UndoMessage { block, .. } => vec![stikk_core::block_short(block)],
        Overlay::TagMessage { name, target, .. } => vec![name.clone(), target.clone()],
        Overlay::RefName { source, .. } => vec![source.clone()],
        Overlay::ExportPath { reff, .. } => vec![reff.clone()],
        Overlay::SavePath { heading, .. } => vec![heading.clone()],
        Overlay::TrustKeyId { public_key, .. } => vec![public_key.clone()],
        // **These two name no value**: the bundle prompt asks for a path with nothing to say
        // about one yet, and the public-key prompt asks for the key itself.
        Overlay::BundlePath { .. } | Overlay::TrustPublicKey { .. } => Vec::new(),
        other => panic!("not one of the nine prompts: {other:?}"),
    }
}

/// **How many characters of an id a card draws** — core's own short form, so this list cannot
/// disagree with the card about how much of an id is on screen.
const SHORT: usize = stikk_core::SHORT_ID_CHARS;

/// **The facts one confirmation's own summary supplies**, in the order the card draws them
/// (`card::confirmation`): what the operation is, stikk's own lead-in, what it acts on, what it
/// says about the destination, prikk's own plan where it carries one, and the consequence.
///
/// **Read from the summary a preview stamped**, never written here: a confirmation's words are the
/// terminal's and its facts are core's, and this is the list rule 11 walks for both front ends.
fn confirmation_facts(app: App) -> Vec<String> {
    let Some((stikk_app::Overlay::Confirmation { summary, tier, .. }, _)) = app.top_card() else {
        panic!("a confirmation is open");
    };
    let mut facts = vec![summary.operation.clone()];
    facts.extend(summary.preamble.clone());
    facts.extend(summary.target_ids.iter().map(|target| target.id.clone()));
    facts.extend(summary.branch_notice.clone());
    facts.extend(summary.history_notice.clone());
    if let Some(plan) = &summary.merge_plan {
        facts.extend(plan.clone());
    }
    // **RFC 090 decision 3's block, fact by fact**: the heading, each patch's row, prikk's own
    // word and stikk's sentence. Every one of them must reach the screen whole in every cell of
    // the matrix, which is what rule 11 is for -- and `None` on every other card, so nothing else
    // here moves.
    if let Some(unsound) = &summary.unsound {
        facts.push(unsound.heading.clone());
        for patch in &unsound.rows {
            facts.push(patch.row.clone());
            facts.extend(patch.word.clone());
            facts.push(patch.says.clone());
        }
    }
    facts.push(summary.consequence.clone());
    // **The name a typed tier asks for**, which the card shows as the text to type back.
    if *tier == stikk_model::Tier::ThreeTyped {
        facts.extend(summary.target_name.clone());
    }
    facts
}

/// prikk's own lines, from a result card that is nothing but those.
fn lines_of_card(app: App) -> Vec<String> {
    match app.top_card() {
        Some((stikk_app::Overlay::TrustResult { printed, .. }, _))
        | Some((stikk_app::Overlay::ExportResult { printed }, _))
        | Some((stikk_app::Overlay::ImportResult { printed }, _))
        | Some((stikk_app::Overlay::MergeResult { printed }, _)) => printed.clone(),
        Some((stikk_app::Overlay::RefWriteResult { lines, .. }, _)) => lines.clone(),
        Some((stikk_app::Overlay::SwitchResult { printed, noted }, _)) => {
            printed.iter().chain(noted).cloned().collect()
        }
        other => panic!("expected a result card of prikk's lines, got {other:?}"),
    }
}

/// **Every fact a screen's view supplies**, in the order the screen draws them — the list rule
/// 11's guard walks, built from the view-model and never from the drawing.
#[must_use]
pub fn facts_of(screen: &str) -> Vec<String> {
    match screen {
        "Orientation" => orientation_facts(),
        "History" => history_facts(),
        "Changes" => changes_facts(),
        "Queue" => queue_facts(),
        "Block detail" => block_detail_facts(),
        "Patch detail" => patch_detail_facts(),
        "Compare" => compare_facts(),
        "Merge plan" => merge_plan_facts(),
        "Bundle" => bundle_facts(),
        "Trust" => trust_facts(),
        "Verify" => verify_facts(),
        other => panic!("no fact list for {other}"),
    }
}

fn changes_facts() -> Vec<String> {
    let view = changes_view();
    let mut facts = vec![
        view.entries.len().to_string(),
        view.reff.clone(),
        view.tracked.to_string(),
        view.unchanged.to_string(),
        view.modified.to_string(),
        view.missing.to_string(),
        view.untracked.to_string(),
        view.unsupported.to_string(),
    ];
    if let Some(refused) = view.refused {
        facts.push(refused.to_string());
    }
    // prikk's queued-elsewhere warning, as core's four clauses flatten.
    if let Some(stikk_prikk::QueuedElsewhere::Ref(queued)) = &view.queued_elsewhere {
        for clause in stikk_core::queued_elsewhere_clauses(queued, &view.reff) {
            facts.push(stikk_core::text::compose(&clause));
        }
    }
    for entry in &view.entries {
        facts.push(entry.path.clone());
        facts.push(entry.note.clone());
    }
    // One sentence per declaration, and the content note — both the view's own.
    for declaration in &view.declared_renames {
        if let Some(notice) = declaration
            .notice()
            .or_else(|| declaration.content_sentence())
        {
            facts.push(notice);
        }
    }
    facts.extend(view.content_note().map(ToString::to_string));
    facts
}

fn queue_facts() -> Vec<String> {
    let view = queue_view();
    let mut facts = vec![view.heading.clone()];
    facts.extend(view.head.clone());
    facts.extend(view.thresholds.clone());
    for patch in &view.patches {
        facts.push(patch.id.clone());
        facts.extend(patch.message.clone());
        facts.extend(patch.operations.clone());
    }
    facts.extend(view.foot.clone());
    facts
}

/// **Orientation's facts**, in the order the screen draws them (Handoff C §4).
///
/// Handoff A drew this screen and rule 11's list never reached it; it was checked by hand for
/// Handoff B's §2.3 inventory and every field was drawn in both front ends. This is that check,
/// held by a test.
fn orientation_facts() -> Vec<String> {
    let view = orientation_view();
    let mut facts = vec![
        view.prikk_version.clone(),
        view.capability.name().to_string(),
    ];
    // The signing line is the claims' words, which this crate's own view composes; the fact the
    // *view* supplies is the readiness behind them, so each role's sentence is the fact here.
    facts.push(role_words_of(view.readiness.author, true));
    facts.push(role_words_of(view.readiness.maintainer, false));
    facts.push(view.queued_patches.to_string());
    facts.extend(view.queued_target.clone());
    if let Some(routes) = &view.interrupted_materialization {
        facts.extend(routes.iter().cloned());
    }
    if view.trailing_partial_wal_bytes != 0 {
        facts.push(view.trailing_partial_wal_bytes.to_string());
    }
    match &view.current_branch {
        stikk_model::CurrentBranch::Unresolved(said) => facts.push(said.clone()),
        stikk_model::CurrentBranch::Branch(branch) => facts.push(branch.as_str().to_string()),
        // **The name and core's sentence** (RFC 084 decision 2): both are facts the screen draws,
        // so rule 11's list holds the view to both. The fixture this reads never has a closed
        // current branch, so this arm is the next one's to use; it is written out rather than
        // folded into `Branch`, because a reader of a closed branch is shown a sentence that a
        // reader of an open one is not.
        stikk_model::CurrentBranch::Closed(branch) => {
            facts.push(branch.as_str().to_string());
            facts.push(stikk_core::no_write_onto_a_closed_branch(
                branch.as_str(),
                view.prikk_minor,
            ));
        }
        stikk_model::CurrentBranch::NotReported => {}
    }
    facts.extend(view.main_ref_state.clone());
    facts
}

/// One role's claim in the window's words, for [`orientation_facts`].
fn role_words_of(readiness: stikk_model::RoleReadiness, author: bool) -> String {
    let role = if author {
        stikk_core::SigningRole::Author
    } else {
        stikk_core::SigningRole::Maintainer
    };
    crate::view::orientation::words_for(stikk_core::SigningWords::of(readiness, role)).to_string()
}

/// **History's facts**, in the order the screen draws them (Handoff C §4).
///
/// The two the row carries and this screen did not draw — a rollback block, and the attestations
/// one still needs — are facts here, which is what makes `the_window_draws_no_history_row_facts`
/// a failing run and not a sentence in a request.
fn history_facts() -> Vec<String> {
    let view = history_view();
    let mut facts: Vec<String> = vec![view.reff.clone()];
    if let Some(tier) = view.queued_tier() {
        facts.push(stikk_core::text::compose(&tier));
    }
    for block in &view.blocks {
        facts.push(block.block_id.chars().take(12).collect());
        facts.push(block.update_seq.to_string());
        facts.push(block.kind.clone());
        facts.push(block.patches.to_string());
        if block.required_attestations > 0 {
            facts.push(block.required_attestations.to_string());
        }
    }
    facts
}

fn block_detail_facts() -> Vec<String> {
    let view = block_detail_view();
    let mut facts = vec![
        view.row.block_id.clone(),
        view.row.update_seq.to_string(),
        view.row.kind.clone(),
        view.row.patches.to_string(),
        view.row.parents.to_string(),
        view.row.required_attestations.to_string(),
    ];
    if view.row.rollback_patches > 0 || view.row.rollback_block {
        facts.push(view.row.rollback_patches.to_string());
    }
    facts.push(view.row.ref_state_id.clone());
    facts.extend(view.row.previous_ref_state.clone());
    if let stikk_core::BlockState::Listed(state) = &view.state {
        for file in &state.files {
            facts.push(file.path.clone());
        }
        facts.push(state.total_bytes.to_string());
    }
    for row in view.patches.rows() {
        // The row is core's own summary, pieces and all.
        facts.push(stikk_core::text::compose(&row.summary()));
    }
    // **The block's own patch messages, where nothing else carries them** (Handoff C §3, B8). On
    // this fixture the patches are listed, so each message is already beside its own patch and
    // this screen draws no second list — which is why they are not facts *here*.
    if let stikk_core::BlockMessages::Only(messages) = view.messages() {
        for patch in messages {
            facts.push(patch.patch_id.clone());
            facts.push(patch.message.clone());
        }
    }
    facts
}

fn patch_detail_facts() -> Vec<String> {
    let view = patch_detail_view();
    let mut facts = vec![view.patch_id.clone()];
    facts.extend(view.heading.clone());
    for operation in &view.operations {
        facts.push(stikk_core::text::compose(&operation.title));
        for row in &operation.rows {
            facts.push(match row {
                stikk_core::OperationRow::Said(text) | stikk_core::OperationRow::Content(text) => {
                    text.clone()
                }
                stikk_core::OperationRow::Named(pieces) => stikk_core::text::compose(pieces),
            });
        }
    }
    facts.extend(view.foot.clone());
    facts
}

fn compare_facts() -> Vec<String> {
    let stikk_core::CompareView::Listed(compared) = compare_view() else {
        return Vec::new();
    };
    let mut facts = vec![stikk_core::text::compose(&compared.heading())];
    for entry in &compared.entries {
        facts.push(entry.status.clone());
        facts.push(stikk_core::text::compose(&entry.title));
        for row in &entry.facts {
            facts.push(stikk_core::text::compose(row));
        }
        facts.extend(entry.minimal_note.clone());
        for row in &entry.rows {
            facts.push(match row {
                stikk_core::HunkRow::Header(text)
                | stikk_core::HunkRow::Note(text)
                | stikk_core::HunkRow::Withheld(text) => text.clone(),
                stikk_core::HunkRow::Line { content, .. } => content.clone(),
            });
        }
    }
    for path in &compared.unsupported {
        facts.push(path.path.clone());
        facts.push(path.refusal.clone());
    }
    facts
}

fn merge_plan_facts() -> Vec<String> {
    let view = merge_plan_view();
    let mut facts = vec![
        view.from.clone(),
        view.into.clone(),
        view.outcome.name().to_string(),
    ];
    if !view.outcome.is_confluent() {
        facts.push(stikk_core::not_confluent(view.outcome));
    }
    facts.push(view.baseline.clone());
    facts.extend(view.lines.clone());
    facts
}

fn bundle_facts() -> Vec<String> {
    let stikk_core::BundleOpened::Read(read) = bundle_view() else {
        return Vec::new();
    };
    let mut facts = vec![
        read.path.clone(),
        read.sentence.to_string(),
        read.preview.bundle_ref.clone(),
        read.preview.local_ref.clone(),
        read.preview.connectivity.name().to_string(),
    ];
    facts.extend(read.preview.conflict_detail.clone());
    facts.extend(read.verified.clone());
    facts.push(read.preview.effects.len().to_string());
    for effect in &read.preview.effects {
        facts.push(effect.path.clone());
        facts.push(effect.kind.name().to_string());
    }
    facts.push(read.preview.rename_note.clone());
    for refusal in read.preview.import_refusals.iter().flatten() {
        facts.push(refusal.message.clone());
    }
    for sealer in read.sealers.judged() {
        facts.push(sealer.key_id.clone());
        facts.push(sealer.trust.sentence().to_string());
    }
    facts.push(stikk_core::NAMES_BUT_DOES_NOT_PROVE.to_string());
    facts.push(read.preview.sealed_by_note.clone());
    facts
}

fn trust_facts() -> Vec<String> {
    let stikk_core::TrustView::Listed { rows, .. } = trust_view() else {
        return Vec::new();
    };
    let mut facts = Vec::new();
    for row in &rows {
        facts.push(row.key_id.clone());
        facts.push(row.public_key.clone());
    }
    facts
}

fn verify_facts() -> Vec<String> {
    let view = verify_view();
    let Some(checked) = view.checked() else {
        return Vec::new();
    };
    let mut facts = vec![checked.verdict()];
    facts.extend(checked.sessions_sentence());
    for condition in &checked.conditions {
        facts.push(stikk_core::text::compose(&condition.row()));
    }
    for stage in &checked.stages {
        facts.push(stikk_core::text::compose(&stage.row()));
    }
    facts
}

/// **The names one screen draws** (rule 12): every id, ref, path and key id its view-model
/// supplies, which the drawing must put between the isolates.
///
/// **Not every string the view supplies** — prikk's prose is not a name, and A's own rule 12 test
/// says so about the version line. These are the values that go through the identifier rule.
#[must_use]
pub fn names_of(screen: &str) -> Vec<String> {
    match screen {
        "Changes" => {
            let view = changes_view();
            let mut names = vec![view.reff.clone()];
            names.extend(view.entries.iter().map(|entry| entry.path.clone()));
            names
        }
        "Queue" => queue_view().patches.iter().map(|p| p.id.clone()).collect(),
        "Block detail" => {
            let view = block_detail_view();
            let mut names = vec![
                view.row.block_id.clone(),
                view.row.kind.clone(),
                view.row.ref_state_id.clone(),
            ];
            names.extend(view.row.previous_ref_state.clone());
            if let stikk_core::BlockState::Listed(state) = &view.state {
                names.extend(state.files.iter().map(|file| file.path.clone()));
            }
            names
        }
        "Patch detail" => {
            let view = patch_detail_view();
            let mut names = vec![view.patch_id.clone()];
            for operation in &view.operations {
                names.extend(piece_names(&operation.title));
                for row in &operation.rows {
                    if let stikk_core::OperationRow::Named(pieces) = row {
                        names.extend(piece_names(pieces));
                    }
                }
            }
            names
        }
        "Compare" => {
            let stikk_core::CompareView::Listed(compared) = compare_view() else {
                return Vec::new();
            };
            let mut names = piece_names(&compared.heading());
            for entry in &compared.entries {
                names.extend(piece_names(&entry.title));
            }
            names.extend(compared.unsupported.iter().map(|path| path.path.clone()));
            names
        }
        "Merge plan" => {
            let view = merge_plan_view();
            vec![view.from.clone(), view.into.clone(), view.baseline.clone()]
        }
        "Bundle" => {
            let stikk_core::BundleOpened::Read(read) = bundle_view() else {
                return Vec::new();
            };
            let mut names = vec![
                read.path.clone(),
                read.preview.bundle_ref.clone(),
                read.preview.local_ref.clone(),
            ];
            names.extend(read.preview.effects.iter().map(|e| e.path.clone()));
            names.extend(read.sealers.judged().iter().map(|s| s.key_id.clone()));
            names
        }
        "Trust" => {
            let stikk_core::TrustView::Listed { rows, .. } = trust_view() else {
                return Vec::new();
            };
            rows.iter()
                .flat_map(|row| [row.key_id.clone(), row.public_key.clone()])
                .collect()
        }
        // **Verify draws no name of its own.** prikk's condition ids and stage names are names its
        // own tooling chose, and core returns them as `Piece::Name` — so they are here through the
        // pieces, like Compare's titles.
        "Verify" => {
            let view = verify_view();
            let Some(checked) = view.checked() else {
                return Vec::new();
            };
            let mut names = Vec::new();
            for condition in &checked.conditions {
                names.extend(piece_names(&condition.row()));
            }
            for stage in &checked.stages {
                names.extend(piece_names(&stage.row()));
            }
            names
        }
        other => panic!("no name list for {other}"),
    }
}

/// The `Name` pieces of one row core returned, which are the values rule 12 is about.
fn piece_names(row: &[stikk_core::Piece]) -> Vec<String> {
    row.iter()
        .filter_map(|piece| match piece {
            stikk_core::Piece::Name(value) => Some(value.clone()),
            stikk_core::Piece::Said(_) => None,
        })
        .collect()
}

// ------------------------------------------------------------------------------------------------
// The writing cards (RFC 079 §1)

/// The repository the fixtures below answer for — the same path every other fixture uses.
pub(crate) fn writing_repo() -> &'static std::path::Path {
    std::path::Path::new("/repo")
}

/// A program loaded with `view`, and the request channel the worker would answer on.
fn loaded_with(view: stikk_core::OrientationView) -> (App, mpsc::Receiver<Request>) {
    let (tx, rx) = mpsc::channel();
    (
        App::from_state("/repo", OrientationState::Loaded(view), tx),
        rx,
    )
}

/// A ref name the fixture names itself.
///
/// **`panic!`, not `expect`** — this module is not a test module, and the workspace warns on
/// `expect_used` (`-D warnings` makes that an error); every other fixture here says what it is
/// with a `panic!` in the same voice.
fn a_ref(name: &'static str) -> stikk_model::RefName {
    match stikk_model::RefName::parse(name) {
        Ok(parsed) => parsed,
        Err(_) => panic!("the fixture's own ref name {name} is a ref name"),
    }
}

/// A read the fixture needs: core's own preview function over a [`stikk_prikk::NullBackend`],
/// which answers from the script it was given and cannot fail for a reason worth carrying.
fn reads<T>(what: &'static str, read: stikk_model::Result<T>) -> T {
    match read {
        Ok(answer) => answer,
        Err(e) => panic!("the fixture's {what} reads: {e}"),
    }
}

/// **A session that may write**: [`orientation_view`]'s readiness, on `heads/main`, with nothing
/// queued — what Switch and Merge both need before the program offers either.
#[must_use]
pub fn writing_orientation_view() -> stikk_core::OrientationView {
    stikk_core::OrientationView {
        current_branch: stikk_model::CurrentBranch::Branch(a_ref("heads/main")),
        queued_patches: 0,
        queued_target: None,
        ..orientation_view()
    }
}

/// The two branches the picker lists for these fixtures: the current one, and one to act on.
fn two_branches() -> stikk_core::RefList {
    stikk_core::RefList {
        refs: [("heads/main", '4'), ("heads/feature", '7')]
            .into_iter()
            .map(|(name, tag)| stikk_prikk::RefEntry {
                name: name.to_string(),
                id: long_id(tag),
                closed: false,
                received: false,
            })
            .collect(),
        unpublished_current: stikk_prikk::UnpublishedBranch::None,
    }
}

/// **prikk as the three previews read it** — one backend, so a token minted here was computed
/// from the same repository the card restates.
///
/// Built in `stikk-core`, by the function the worker itself calls: a `PreviewToken` has no public
/// constructor (`stikk-app`'s `Overlay::Confirmation` carries only the summary), so a confirmation
/// is armed the way the program arms one or not at all.
fn writing_backend() -> stikk_prikk::NullBackend {
    let current = stikk_model::CurrentBranch::Branch(a_ref("heads/main"));
    stikk_prikk::NullBackend::supported()
        .with_version(0, 59, 0)
        .with_orientation(stikk_prikk::Orientation {
            interrupted_materialization: None,
            queued_patches: 0,
            queued_target: None,
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: None,
            current_branch: current.clone(),
        })
        .with_change_token(stikk_model::ChangeToken::compose(
            [("heads/main", "0".repeat(64).as_str())],
            0,
            None,
            &current,
        ))
        .with_refs(
            two_branches()
                .refs
                .into_iter()
                .collect::<Vec<stikk_prikk::RefEntry>>(),
        )
}

/// One changed file, which is the plan a switch confirmation restates.
fn one_file_switched() -> stikk_prikk::Diff {
    let side = |point: &str| stikk_prikk::DiffSide {
        point: point.to_string(),
        target: stikk_prikk::DiffTarget::Block(long_id('b')),
        queued: stikk_prikk::QueuedOnSide::NotApplicable,
    };
    stikk_prikk::Diff {
        from: side("heads/main"),
        to: side("heads/feature"),
        entries: vec![stikk_prikk::DiffEntry {
            path: "notes.txt".to_string(),
            status: "modified".to_string(),
            from_path: None,
            from: None,
            to: None,
            minimal: true,
            hunks: Vec::new(),
            raw: "{}".to_string(),
        }],
        unsupported_paths: Vec::new(),
    }
}

/// **The program on the Switch confirmation**, and the channel a press would reach (§1.1).
///
/// Reached as a reader reaches it: the ref picker, the cursor on the other branch, the catalog's
/// own `ref.switch`, and the preview answered as the worker answers it.
#[must_use]
pub fn on_a_switch_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_ref_picker();
    answer(&mut app, &rx, ResponseKind::Refs(Ok(two_branches())));
    app.nav_down();
    assert!(app.run_action("ref.switch"), "the catalog runs the switch");
    let preview = reads(
        "switch preview",
        stikk_core::switch_preview(
            &writing_backend().with_diff(one_file_switched()),
            writing_repo(),
            "heads/feature",
        ),
    );
    assert!(
        matches!(preview, stikk_core::SwitchPreview::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::SwitchPreview(Ok(preview)));
    (app, rx)
}

/// The backend a merge reads: two branches sharing a root, and a confluent plan.
fn merge_backend() -> stikk_prikk::NullBackend {
    let lineage = |reff: &str, tip: &str| stikk_prikk::History {
        reff: reff.to_string(),
        blocks: vec![
            block_row(tip, 2, "Normal", &[&long_id('a')]),
            block_row(&long_id('a'), 1, "Root", &[]),
        ],
    };
    writing_backend()
        .with_orientation(stikk_prikk::Orientation {
            // Neither side is the branch the repository is on, which is the merge stikk offers at
            // every version (`into_current_branch`).
            current_branch: stikk_model::CurrentBranch::Branch(a_ref("heads/other")),
            interrupted_materialization: None,
            queued_patches: 0,
            queued_target: None,
            main_ref_state: None,
            trailing_partial_wal_bytes: 0,
            active_patch_warning: None,
        })
        .with_history_of("heads/main", lineage("heads/main", &long_id('c')))
        .with_history_of("heads/feature", lineage("heads/feature", &long_id('d')))
        .with_merge_plan(
            vec!["evidence outcome: Confluent".to_string()],
            stikk_prikk::MergeOutcome::Confluent,
        )
}

/// One block of a lineage.
fn block_row(id: &str, seq: u64, kind: &str, made_from: &[&str]) -> stikk_prikk::BlockRow {
    stikk_prikk::BlockRow {
        block_id: id.to_string(),
        ref_state_id: format!("rs-{seq}"),
        update_seq: seq,
        kind: kind.to_string(),
        rollback_block: false,
        // The count and the list are two statements of one fact, and they agree.
        parents: made_from.len() as u64,
        patches: 1,
        // **These rows are acted on, not only drawn** (RFC 091 decision 2): the undo card's fixture
        // runs `undo_preview` over this history, and this backend reports prikk 0.59 -- above the
        // band -- so a `NotReported` here would be a report no prikk of that version writes, and
        // the preview would decline instead of arming the card.
        parent_block_ids: stikk_prikk::ParentsNamed::Named(
            made_from.iter().map(|id| (*id).to_string()).collect(),
        ),
        rollback_patches: 0,
        required_attestations: 0,
        messages: Vec::new(),
        previous_ref_state: None,
    }
}

/// **The program on the Merge confirmation**, and the channel a press would reach (§1.1).
///
/// The marked branch into the selected one, prikk's plan read, then `merge.run`.
#[must_use]
pub fn on_a_merge_confirmation() -> (App, mpsc::Receiver<Request>) {
    let backend = merge_backend();
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_ref_picker();
    answer(&mut app, &rx, ResponseKind::Refs(Ok(two_branches())));
    app.nav_down();
    app.mark_block(); // heads/feature is the side merged from
    app.nav_up();
    assert!(
        app.run_action("ref.merge-plan"),
        "the catalog runs the plan"
    );
    let plan = reads(
        "merge plan",
        stikk_core::merge_plan_view(
            &backend,
            writing_repo(),
            "heads/main",
            "heads/feature",
            stikk_core::MERGE_LINEAGE_LIMIT,
        ),
    );
    let stikk_core::MergePlanRead::Read(plan) = plan else {
        panic!("the fixture's plan is confluent");
    };
    let shown_baseline = plan.baseline_short();
    answer(
        &mut app,
        &rx,
        ResponseKind::MergePlan(Ok(stikk_core::MergePlanRead::Read(plan))),
    );
    assert!(app.run_action("merge.run"), "the catalog runs the merge");
    let preview = reads(
        "merge preview",
        stikk_core::merge_preview(
            &backend,
            writing_repo(),
            "heads/main",
            "heads/feature",
            &shown_baseline,
            stikk_core::MERGE_LINEAGE_LIMIT,
        ),
    );
    assert!(
        matches!(preview, stikk_core::MergePreview::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::MergePreview(Ok(preview)));
    (app, rx)
}

/// **The program on the Seal confirmation**, and the channel a press would reach (§1.1).
#[must_use]
pub fn on_a_seal_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.begin_seal();
    let preview = reads(
        "seal preview",
        stikk_core::seal_preview(
            &writing_backend().with_queue(stikk_prikk::QueueReport::Unreported {
                count: 2,
                target: Some("heads/main".to_string()),
            }),
            writing_repo(),
            "heads/main",
        ),
    );
    assert!(
        matches!(preview, stikk_core::SealPreviewOutcome::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::SealPreview(Ok(preview)));
    (app, rx)
}

/// **The Seal confirmation over a queue prikk does not call sound** (RFC 090 decision 3).
///
/// A prikk 0.72 whose queue lists two patches: one whose author key this repository retired, and
/// one that names no author key at all. The second is the row with no word of prikk's, so the card
/// draws both shapes the block has.
#[must_use]
pub fn on_a_seal_confirmation_over_unsound_patches() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_history();
    answer(&mut app, &rx, ResponseKind::History(Ok(history_view())));
    app.begin_seal();
    let patch =
        |tag: char, message: &str, author: stikk_prikk::QueuedAuthor| stikk_prikk::QueuedPatch {
            patch_id: long_id(tag),
            message: stikk_prikk::QueuedMessage::Text(message.to_string()),
            operations: Vec::new(),
            author,
        };
    let preview = reads(
        "seal preview",
        stikk_core::seal_preview(
            &writing_backend()
                .with_version(0, 72, 0)
                .with_queue(stikk_prikk::QueueReport::Listed(stikk_prikk::Queue {
                    count: 2,
                    target: stikk_prikk::QueueTarget::Ref("heads/main".to_string()),
                    threshold: Some(stikk_prikk::QueueThreshold {
                        status: stikk_prikk::ThresholdStatus::None,
                        warn: 800,
                        hard_limit: 1000,
                    }),
                    patches: vec![
                        patch(
                            'a',
                            "the retired key's change",
                            stikk_prikk::QueuedAuthor::Outcome(stikk_prikk::AuthorOutcome::Retired),
                        ),
                        patch(
                            'b',
                            "no author key at all",
                            stikk_prikk::QueuedAuthor::NoKey,
                        ),
                    ],
                    already_sealed_in: None,
                })),
            writing_repo(),
            "heads/main",
        ),
    );
    assert!(
        matches!(preview, stikk_core::SealPreviewOutcome::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::SealPreview(Ok(preview)));
    (app, rx)
}

/// **The Seal confirmation over a doubted queue, for the matrix** (RFC 090 decision 3): the card
/// alone, as every other scene gives it.
#[must_use]
pub fn on_the_seal_confirmation_over_unsound_patches() -> App {
    on_a_seal_confirmation_over_unsound_patches().0
}

/// **The program on the branch-close confirmation**, and the channel a press would reach.
///
/// The fifth of the five operations this handoff draws, and the one whose confirmation is shortest:
/// a ref write names what it closes and nothing else, so it is the card that fits in every window
/// of the matrix.
#[must_use]
pub fn on_a_close_branch_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_ref_picker();
    answer(&mut app, &rx, ResponseKind::Refs(Ok(two_branches())));
    app.nav_down();
    assert!(app.run_action("ref.close"), "the catalog closes the branch");
    let preview = reads(
        "close branch preview",
        stikk_core::close_branch_preview(&writing_backend(), writing_repo(), "heads/feature"),
    );
    assert!(
        matches!(preview, stikk_core::RefWritePreview::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::RefWritePreview(Ok(preview)));
    (app, rx)
}

/// **The program on the remove-a-key confirmation** — **Tier Three Typed**, the one card in the app
/// that asks the reader to type a name back (decision 7).
///
/// The key removed is the one that is **not** this repository's own, reached as a reader reaches
/// it: `↓` to the second row, then the catalog's own `trust.remove`.
#[must_use]
pub fn on_a_remove_key_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_trust();
    answer(&mut app, &rx, ResponseKind::TrustRead(Ok(trust_view())));
    app.nav_down();
    assert!(
        app.run_action("trust.remove"),
        "the catalog removes the key"
    );
    let stikk_core::TrustView::Listed { rows, .. } = trust_view() else {
        unreachable!("the fixture lists keys")
    };
    let backend = writing_backend().with_trusted_keys(
        rows.iter()
            .map(|row| stikk_prikk::TrustedKey {
                key_id: row.key_id.clone(),
                public_key: row.public_key.clone(),
                defect: None,
                defect_message: None,
            })
            .collect(),
    );
    let preview = reads(
        "remove preview",
        stikk_core::remove_preview(
            &backend,
            writing_repo(),
            // The readiness the writing fixtures run under, which is what makes the card a card
            // rather than a refusal.
            writing_orientation_view().readiness,
            "someone-else",
        ),
    );
    assert!(
        matches!(preview, stikk_core::RemovePreview::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::TrustRemovePreview(Ok(preview)));
    (app, rx)
}

/// **The remove-a-key confirmation carrying prikk's own removal plan** (RFC 084 decision 4).
///
/// Its own scene beside [`on_a_remove_key_confirmation`], because the card draws something no other
/// card does: **an aside whose body is many lines of prikk's prose**, under stikk's label and with
/// no notice beside it. The other scene's prikk is 0.59, below
/// [`stikk_prikk::REMOVAL_PLAN_FROM_MINOR`], so it keeps the card a reader met before the plan
/// existed -- both are real cards, at versions stikk supports.
///
/// The lines are the ones the suite measured at both ceilings
/// (`rfc084_the_remove_card_carries_prikks_own_removal_plan`).
#[must_use]
pub fn on_a_remove_key_confirmation_with_a_plan() -> (App, mpsc::Receiver<Request>) {
    a_remove_card_with_a_plan(None)
}

/// **The same card where this repository holds that key under a second id** (RFC 084 decision 5,
/// amended 2026-12-14).
///
/// The trust list gets one more row: the key `someone-else` carries, under `someone-else-again`.
/// That is the state prikk allows and stikk no longer creates, and the card it draws is the one F4
/// was about -- the consequence narrowed to the id, and core's notice naming the id that stays.
#[must_use]
pub fn on_a_remove_key_confirmation_with_two_ids() -> (App, mpsc::Receiver<Request>) {
    a_remove_card_with_a_plan(Some("someone-else-again"))
}

/// The remove card both fixtures above build. `second_id`, where given, holds the same public key
/// as `someone-else` -- which is the whole of what makes the two cards differ.
fn a_remove_card_with_a_plan(second_id: Option<&str>) -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_trust();
    answer(&mut app, &rx, ResponseKind::TrustRead(Ok(trust_view())));
    app.nav_down();
    assert!(
        app.run_action("trust.remove"),
        "the catalog removes the key"
    );
    let stikk_core::TrustView::Listed { rows, .. } = trust_view() else {
        unreachable!("the fixture lists keys")
    };
    let mut keys: Vec<stikk_prikk::TrustedKey> = rows
        .iter()
        .map(|row| stikk_prikk::TrustedKey {
            key_id: row.key_id.clone(),
            public_key: row.public_key.clone(),
            defect: None,
            defect_message: None,
        })
        .collect();
    if let Some(id) = second_id {
        let held = keys
            .iter()
            .find(|key| key.key_id == "someone-else")
            .map(|key| key.public_key.clone())
            .unwrap_or_else(|| panic!("the fixture lists the key this card removes"));
        keys.push(stikk_prikk::TrustedKey {
            key_id: id.to_string(),
            public_key: held,
            defect: None,
            defect_message: None,
        });
    }
    let backend = writing_backend()
        .with_version(0, 67, 0)
        .with_trusted_keys(keys)
        .with_trust_remove_plan(Ok(stikk_prikk::RemovalPlan::Read(vec![
            "plan: removing someone-else (its signatures never count) stops 3 object(s) \
             verifying, by kind:"
                .to_string(),
            "  block: 1".to_string(),
            "  ref-state: 1".to_string(),
            "  ref-update: 1".to_string(),
            "refs that hold them: heads/main".to_string(),
            "writers will then refuse to build on: heads/main".to_string(),
            "`prikk trust maintainer retire --key-id someone-else` instead keeps what \
             someone-else signed and refuses what it signs next"
                .to_string(),
            "nothing was written".to_string(),
        ])));
    let preview = reads(
        "remove preview",
        stikk_core::remove_preview(
            &backend,
            writing_repo(),
            writing_orientation_view().readiness,
            "someone-else",
        ),
    );
    assert!(
        matches!(preview, stikk_core::RemovePreview::Ready { .. }),
        "the fixture arms the card"
    );
    answer(&mut app, &rx, ResponseKind::TrustRemovePreview(Ok(preview)));
    (app, rx)
}

/// The program on the remove-a-key confirmation **with prikk's plan on it** (RFC 084 decision 4).
#[must_use]
pub fn on_the_remove_key_confirmation_with_a_plan() -> App {
    on_a_remove_key_confirmation_with_a_plan().0
}

/// The program on the remove-a-key confirmation **where the key is held under two ids** (RFC 084
/// decision 5, amended 2026-12-14).
#[must_use]
pub fn on_the_remove_key_confirmation_with_two_ids() -> App {
    on_a_remove_key_confirmation_with_two_ids().0
}

/// The program showing **a trust write's result that names the id a removed key is still trusted
/// under** (RFC 084 decision 5, amended 2026-12-14).
#[must_use]
pub fn on_a_trust_result_with_a_second_id() -> App {
    a_writing_card("a trust write's result with a second id")
}

/// The program on **the commit-message prompt** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_commit_message_prompt() -> App {
    a_prompt("the commit message")
}

/// The program on **the undo-message prompt** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_undo_message_prompt() -> App {
    a_prompt("the undo message")
}

/// The program on **the tag-message prompt** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_tag_message_prompt() -> App {
    a_prompt("the tag message")
}

/// The program on **the ref-name prompt, which draws the prefix prikk will see** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_ref_name_prompt() -> App {
    a_prompt("a ref name")
}

/// The program on **the open-a-bundle prompt** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_bundle_path_prompt() -> App {
    a_prompt("the bundle path")
}

/// The program on **the export-path prompt** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_export_path_prompt() -> App {
    a_prompt("the export path")
}

/// The program on **the save-path prompt** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_save_path_prompt() -> App {
    a_prompt("the save path")
}

/// The program on **the adopt prompt's first step, the public key** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_public_key_prompt() -> App {
    a_prompt("a public key")
}

/// The program on **the adopt prompt's second step, the key id** (RFC 079 decision 7, drawn in Handoff C §1).
#[must_use]
pub fn on_the_key_id_prompt() -> App {
    a_prompt("a key id")
}

/// **One of [`the_nine_prompts`], on top of a loaded Orientation** — the shape every scene of the
/// matrix needs, and the same route [`writing_cards`] takes for Handoff B's own cards.
fn a_prompt(name: &str) -> App {
    let (_, overlay) = the_nine_prompts()
        .into_iter()
        .find(|(card, _)| *card == name)
        .unwrap_or_else(|| panic!("{name} is one of the nine prompts"));
    let mut app = on_orientation();
    app.push_overlay_for_test(overlay);
    app
}

/// **One of [`writing_cards`], on top of a loaded Orientation** — the shape every scene of the
/// matrix needs: a program with that card open.
///
/// **A result card is put on the stack rather than written for**, and that is the right fixture
/// for what these scenes measure: a drawing of a card holding the facts a worker's answer carries.
/// **That a write actually produces one** is a different claim, and
/// `rules::writing`'s end-to-end runs it through the fixture backend for each of the five
/// operations — card by card, from the screen it opens on to the result drawn.
fn a_writing_card(name: &str) -> App {
    let (_, overlay) = writing_cards()
        .into_iter()
        .find(|(card, _)| *card == name)
        .unwrap_or_else(|| panic!("{name} is one of the cards this handoff draws"));
    let mut app = on_orientation();
    app.push_overlay_for_test(overlay);
    app
}

/// **The program on the adopt card** (RFC 083 decision 2), as a reader reaches it: the card whose
/// consequence now says what adopting a key grants.
///
/// Not in [`writing_cards`]: the rules over that list each expect a card of a particular shape --
/// a result card's lines, a prompt's field, an entry that returns focus -- and the adopt card
/// answers none of those questions. It gets its own rule instead.
#[must_use]
pub fn on_the_adopt_card() -> App {
    let mut app = on_orientation();
    app.push_overlay_for_test(stikk_app::Overlay::Confirmation {
        summary: Box::new(an_adopt_summary()),
        tier: stikk_model::Tier::ThreeTyped,
        typed: String::new(),
        error: None,
    });
    app
}

/// **The program with a closed branch's refusal in its banner** (RFC 083 decision 3).
///
/// **A blocked preview is a banner, not a card** (`app.rs`: every `Blocked` arm removes the
/// loading card and sets the banner), so this is where the sentence is drawn and where a rule
/// must look for it. The sentence itself is core's, taken from core rather than retyped.
#[must_use]
pub fn on_a_closed_branch_block() -> App {
    let mut app = on_orientation();
    app.set_banner_for_test(stikk_core::no_write_onto_a_closed_branch(
        "heads/main",
        stikk_prikk::BRANCH_REOPEN_FROM_MINOR,
    ));
    app
}

/// The program on **the confirmation for a switch**, as a reader reaches it.
#[must_use]
pub fn on_the_switch_confirmation() -> App {
    on_a_switch_confirmation().0
}

/// The program on **the confirmation for a merge**.
#[must_use]
pub fn on_the_merge_confirmation() -> App {
    on_a_merge_confirmation().0
}

/// The program on **the confirmation for a seal**, which is the one with a consent behind it.
#[must_use]
pub fn on_the_seal_confirmation() -> App {
    on_a_seal_confirmation().0
}

/// The program on **the confirmation for closing a branch**.
#[must_use]
pub fn on_the_close_branch_confirmation() -> App {
    on_a_close_branch_confirmation().0
}

/// The program on **the confirmation for removing a key** — Tier Three Typed, the one card that
/// asks the reader to type a name back.
#[must_use]
pub fn on_the_remove_key_confirmation() -> App {
    on_a_remove_key_confirmation().0
}

/// The program on **the seal's consent**, which is the card behind the seal confirmation.
#[must_use]
pub fn on_the_seal_consent() -> App {
    a_writing_card("the seal's consent")
}

/// **The program on the seal's consent with the consent given** (RFC 085 §2) — the one drawing in
/// this app that holds a tick.
///
/// [`on_the_seal_consent`] draws the card as a reader first meets it, `acknowledged: false`, and
/// that is the scene every rule over the cards measures. **An unchecked box draws no tick at
/// all** (`snora-widgets-0.72.0/src/form.rs`: the mark's content is a space when it is not
/// checked), so no measurement of this app had ever drawn one — and Snora 0.69 changed what a
/// tick is made of. The tick is now a glyph of **Snora's own font**, `snora-marks`, at
/// `U+10FD00`, announced to operations as the `U+2713` it used to be
/// (`snora-interaction-0.72.0/src/em.rs`, `MarkGlyph::characters`). This fixture is what makes
/// that drawable, and so measurable.
#[must_use]
pub fn on_the_seal_consent_given() -> App {
    let mut app = on_orientation();
    app.push_overlay_for_test(stikk_app::Overlay::SealConsent {
        reff: "heads/main".to_string(),
        acknowledged: true,
    });
    app
}

/// The program on **the trust conflict** — the security event, whose only control is its way out.
#[must_use]
pub fn on_the_trust_conflict() -> App {
    a_writing_card("the trust conflict")
}

/// The program showing **a commit's result**.
#[must_use]
pub fn on_a_commit_result() -> App {
    a_writing_card("a commit's result")
}

/// The program showing **an undo recorded**.
#[must_use]
pub fn on_an_undo_recorded() -> App {
    a_writing_card("an undo recorded")
}

/// The program showing **an undo stopped**.
#[must_use]
pub fn on_an_undo_stopped() -> App {
    a_writing_card("an undo stopped")
}

/// The program showing **a seal's result**.
#[must_use]
pub fn on_a_seal_result() -> App {
    a_writing_card("a seal's result")
}

/// The program showing **a save's result**.
#[must_use]
pub fn on_a_saved_file() -> App {
    a_writing_card("a save's result")
}

/// The program showing **a trust write's result**.
#[must_use]
pub fn on_a_trust_result() -> App {
    a_writing_card("a trust write's result")
}

/// The program showing **an export's result**.
#[must_use]
pub fn on_an_export_result() -> App {
    a_writing_card("an export's result")
}

/// The program showing **an import's result**.
#[must_use]
pub fn on_an_import_result() -> App {
    a_writing_card("an import's result")
}

/// The program showing **a ref write's result**.
#[must_use]
pub fn on_a_ref_write_result() -> App {
    a_writing_card("a ref write's result")
}

/// The program showing **a switch's result**.
#[must_use]
pub fn on_a_switch_result() -> App {
    a_writing_card("a switch's result")
}

/// The program showing **a merge's result**.
#[must_use]
pub fn on_a_merge_result() -> App {
    a_writing_card("a merge's result")
}

/// **One commit result, as prikk reports one**: the counts, one changed file, and prikk's own
/// note. Shared, so the commit card and the undo-recorded card draw the same facts.
fn commit_result_fixture() -> stikk_prikk::CommitResult {
    stikk_prikk::CommitResult {
        baseline_ref: "heads/main".to_string(),
        patch_id: long_id('1'),
        wal_sequence: 1,
        operations: 1,
        referenced_blobs: 1,
        text_edits: 0,
        changes: vec![stikk_prikk::CommitChange {
            operation: "modify".to_string(),
            path: "notes.txt".to_string(),
        }],
        notes: vec!["note: multi-operation diffs are not minimised".to_string()],
    }
}

/// **The nine text prompts** — each with the data the program would carry (RFC 079 decision 7,
/// drawn in Handoff C §1).
///
/// **This list was `cards_not_drawn_yet`**, and each handoff took entries out of it as a card was
/// drawn: Handoff B took fourteen (the confirmation, the consent, the trust conflict and the
/// twelve result cards, which are [`writing_cards`] -- review v1 C1 has since added a thirteenth
/// result card there, the adopt prikk answers in JSON), and these nine were what was left. **They
/// are drawn now**, so the list is no longer *what has no reading sensors* — it is the subject of
/// §1's and §3's measurements: the matrix over the nine, rule 6 for each, and rules 11, 12 and 13.
#[must_use]
pub fn the_nine_prompts() -> Vec<(&'static str, stikk_app::Overlay)> {
    vec![
        (
            "the commit message",
            stikk_app::Overlay::CommitMessage {
                reff: "heads/main".to_string(),
                typed: String::new(),
                messages_persist: true,
            },
        ),
        (
            "the undo message",
            stikk_app::Overlay::UndoMessage {
                block: long_id('c'),
                typed: String::new(),
            },
        ),
        (
            "a ref name",
            stikk_app::Overlay::RefName {
                kind: stikk_app::RefNameKind::Branch,
                source: "heads/main".to_string(),
                typed: String::new(),
            },
        ),
        (
            "the export path",
            stikk_app::Overlay::ExportPath {
                reff: "heads/main".to_string(),
                typed: String::new(),
            },
        ),
        (
            "the save path",
            stikk_app::Overlay::SavePath {
                what: stikk_app::SavePathKind::File {
                    block: long_id('c'),
                    path: "notes.txt".to_string(),
                },
                heading: "Save notes.txt as it was at this block".to_string(),
                typed: String::new(),
            },
        ),
        (
            "a public key",
            stikk_app::Overlay::TrustPublicKey {
                typed: String::new(),
                error: None,
            },
        ),
        (
            "a key id",
            stikk_app::Overlay::TrustKeyId {
                public_key: "ed25519:AAAA".to_string(),
                typed: String::new(),
                error: None,
            },
        ),
        (
            "the bundle path",
            stikk_app::Overlay::BundlePath {
                typed: String::new(),
            },
        ),
        (
            "the tag message",
            stikk_app::Overlay::TagMessage {
                name: "tags/v1".to_string(),
                target: long_id('c'),
                typed: String::new(),
            },
        ),
    ]
}

/// **The cards RFC 079 Handoff B draws**, each with the data the program would carry: the
/// confirmation, the seal's consent, the trust conflict, and the twelve result cards.
///
/// **One list, for every test that must cover all of them**: the matrix, rules 3, 4, 5, 11, 12
/// and 13, and rule 6's entry and focus return. A card added to the app and not to this list
/// would be a card no guard measured, which is the whole reason the list that these came out of
/// (`the_nine_prompts`) is written the same way.
///
/// **Each value is one a program produced or a type core stamps**, never a hand-made shape: the
/// confirmation's summary comes from a real preview, and the trust conflict's warning from
/// `two_keys_warning`.
#[must_use]
pub fn writing_cards() -> Vec<(&'static str, stikk_app::Overlay)> {
    let commit_result = commit_result_fixture();
    vec![
        (
            "the confirmation",
            stikk_app::Overlay::Confirmation {
                summary: Box::new(a_confirmation_summary()),
                tier: stikk_model::Tier::Three,
                typed: String::new(),
                error: None,
            },
        ),
        (
            "an undo recorded",
            stikk_app::Overlay::UndoRecorded {
                result: Box::new(commit_result.clone()),
            },
        ),
        (
            "an undo stopped",
            stikk_app::Overlay::UndoStopped {
                changed: vec!["notes.txt".to_string()],
                text: "prikk stopped before it wrote anything.".to_string(),
            },
        ),
        (
            "a commit's result",
            stikk_app::Overlay::CommitResult {
                result: commit_result,
            },
        ),
        (
            "the seal's consent",
            stikk_app::Overlay::SealConsent {
                reff: "heads/main".to_string(),
                acknowledged: false,
            },
        ),
        (
            "a seal's result",
            stikk_app::Overlay::SealResult {
                result: stikk_prikk::SealResult {
                    patches: 2,
                    block_id: long_id('2'),
                    reff: "heads/main".to_string(),
                    ref_state: long_id('3'),
                    notes: Vec::new(),
                },
            },
        ),
        (
            // **Core's own type, stamped by core** (§1.2): a whole-block save whose replay was
            // provisional, which is the one real case that carries both a result and a caution.
            "a save's result",
            stikk_app::Overlay::SaveResult {
                saved: stikk_core::Saved::all(
                    &stikk_core::SaveAllTarget {
                        block: long_id('c'),
                        dir: std::path::PathBuf::from("/tmp/saved"),
                    },
                    &stikk_prikk::ExtractReport {
                        target_block_id: long_id('c'),
                        provisional: true,
                        written: true,
                        file_count: 3,
                        total_bytes: 4096,
                        largest_file_bytes: 2048,
                    },
                ),
            },
        ),
        (
            "the trust conflict",
            stikk_app::Overlay::TrustConflict {
                warning: Box::new(stikk_core::two_keys_warning(&stikk_core::TwoKeysOneId {
                    key_id: "ed25519-9c0a44b1d2e3f501".to_string(),
                    adopted: "ed25519:AAAA".to_string(),
                    given: "ed25519:BBBB".to_string(),
                })),
            },
        ),
        // **An adopt below prikk 0.56**: prikk printed its own line, and stikk counts nothing
        // (review v1 C1).
        (
            "a trust write's result",
            stikk_app::Overlay::TrustResult {
                printed: vec!["adopted maintainer key: ed25519-9c0a44b1d2e3f501".to_string()],
                changed_the_list: true,
                see_verify: None,
                stikk_said: None,
                also_trusted_as: None,
            },
        ),
        // **An adopt from prikk 0.56, which answers in JSON** (RFC 086 Handoff B's review v1, C1):
        // prikk printed nothing, so there is no `prikk reported` band on this card at all, and the
        // one sentence on it is stikk's own -- counted from prikk's `key_id` and `adopted_count`,
        // and drawn in stikk's voice. It stood inside that band until this change.
        (
            "a trust write's result, the adopt counted",
            stikk_app::Overlay::TrustResult {
                printed: Vec::new(),
                changed_the_list: true,
                see_verify: None,
                stikk_said: Some(stikk_core::adopted_line(&stikk_prikk::TrustAdded {
                    key_id: "ed25519-9c0a44b1d2e3f501".to_string(),
                    public_key: "a".repeat(64),
                    newly_added: true,
                    adopted_count: 2,
                })),
                also_trusted_as: None,
            },
        ),
        // **A write that changed nothing** (RFC 086 decision 6, point 2, third amendment): prikk's
        // own line, whole, under *" Trust unchanged "* -- the heading F10 found saying the
        // opposite. stikk adds nothing of its own here, so there is no Verify pointer and no
        // sentence above the line. prikk's words are `m70-trust.txt`'s at 0.70 (T3).
        (
            "a trust write that changed nothing",
            stikk_app::Overlay::TrustResult {
                printed: vec![
                    "nothing to do: doomed is not adopted any more (it was removed)".to_string(),
                ],
                changed_the_list: false,
                see_verify: None,
                stikk_said: None,
                also_trusted_as: None,
            },
        ),
        // **What a removal of one of two ids leaves on screen** (RFC 084 decision 5, amended
        // 2026-12-14): core's sentence above prikk's own lines, which stay whole. prikk's lines
        // here are the ones the suite recorded after removing a key held under two ids.
        (
            "a trust write's result with a second id",
            stikk_app::Overlay::TrustResult {
                printed: vec![
                    "revoked maintainer key: someone-else".to_string(),
                    "everything it signed stops verifying (`prikk verify` lists it)".to_string(),
                    "writers will now refuse to build on: heads/main".to_string(),
                ],
                changed_the_list: true,
                see_verify: Some(stikk_core::REMOVED_SEE_VERIFY),
                stikk_said: None,
                also_trusted_as: Some(stikk_core::stays_trusted_as("someone-else-again")),
            },
        ),
        (
            "an export's result",
            stikk_app::Overlay::ExportResult {
                printed: vec!["wrote main.prikkbundle".to_string()],
            },
        ),
        (
            "an import's result",
            stikk_app::Overlay::ImportResult {
                printed: vec!["imported 2 patches".to_string()],
            },
        ),
        (
            "a ref write's result",
            stikk_app::Overlay::RefWriteResult {
                kind: stikk_app::RefWriteKind::CreateBranch,
                lines: vec!["created heads/feature".to_string()],
            },
        ),
        (
            "a switch's result",
            stikk_app::Overlay::SwitchResult {
                printed: vec!["wrote notes.txt".to_string()],
                noted: vec!["note: 1 file written".to_string()],
            },
        ),
        (
            "a merge's result",
            stikk_app::Overlay::MergeResult {
                printed: vec!["sealed merge block".to_string()],
            },
        ),
    ]
}

/// **The adopt card's own summary, from `adopt_preview`** (RFC 083 decision 2).
///
/// Built by the preview, like [`a_confirmation_summary`]: the consequence a reader weighs must be
/// the one core composes, not a copy of the constant that could drift from it.
#[must_use]
pub fn an_adopt_summary() -> stikk_core::ConfirmationSummary {
    let preview = reads(
        "adopt preview",
        stikk_core::adopt_preview(
            // **The trust list has to be answerable** for an adopt to arm: without it the seam
            // says the list is unavailable, and core reports that as the band's own sentence.
            &writing_backend().with_trusted_keys(vec![stikk_prikk::TrustedKey {
                key_id: "maintainer-0".to_string(),
                public_key: "0".repeat(64),
                defect: None,
                defect_message: None,
            }]),
            writing_repo(),
            stikk_model::Readiness {
                read_only: false,
                author_retired: false,
                ..stikk_model::Readiness::none()
            },
            "maintainer-1",
            &"7".repeat(64),
        ),
    );
    let stikk_core::AdoptPreview::Ready { token } = preview else {
        panic!("the fixture arms the adopt card, got {preview:?}");
    };
    token.summary().clone()
}

/// One real [`stikk_core::ConfirmationSummary`], from the preview that mints one.
///
/// Built rather than written: the summary is what a preview stamped, and a hand-made one could
/// claim something no read produced.
pub fn a_confirmation_summary() -> stikk_core::ConfirmationSummary {
    let preview = reads(
        "switch preview",
        stikk_core::switch_preview(
            &writing_backend().with_diff(one_file_switched()),
            writing_repo(),
            "heads/feature",
        ),
    );
    let stikk_core::SwitchPreview::Ready { token } = preview else {
        panic!("the fixture arms the card");
    };
    token.summary().clone()
}

/// **What one key did, with focus where a test put it** — see [`on_focused`].
#[derive(Debug)]
pub struct FocusRun {
    /// The id the runtime's own search reports focus on, after the focus operation ran.
    pub focused: Option<String>,
    /// Every message the view published while the key was delivered, in order.
    pub published: Vec<Message>,
    /// Whether the widget tree captured the key, which is how a control says *this was mine*.
    pub captured: bool,
}

/// **Focus on one control, then a key on it** — the keyboard path, measured.
///
/// **Why not `Simulator`.** `iced_test`'s simulator has no runtime, and its selectors see a
/// focusable's state read-only, so nothing in it can move focus. A click does not stand in for
/// Tab either: Snora's `Control` **presses on a click and does not focus** (snora-interaction's
/// RFC-121, in `control.rs`: *"A click presses and does not focus"*), so a click publishes the
/// control's message and leaves focus where it was. Measuring a key after a click would report
/// the click's own message as the key's.
///
/// **The method is Snora's**, from `snora-0.72.0/tests/focus_traversal.rs` -- byte-identical to
/// `snora-0.65.0`'s, where this was first read -- which closed the same
/// gap for its sidebar: *"That reason was about the Simulator. It was not about iced. The
/// runtime's own `UserInterface` is public, and `operate` takes any `Operation`, so a test can
/// build the same interface the window loop builds and run the same operations against it."* This
/// builds that interface around **this app's own `view`**, runs the same
/// `widget::operation::focus` the app's own focus task runs, and then delivers the key.
///
/// **Operations run to completion**, as the window loop runs them: `focus` is a chain, and a
/// helper that ran one pass would report *"focus did nothing"* — a fault in the helper that looks
/// exactly like one in the widget. Snora's note on that is the reason this loops on
/// `Outcome::Chain`.
///
/// **tiny-skia, never wgpu**: this measures focus, not pixels, and needs no GPU.
///
/// # Panics
/// When the renderer cannot be built, or when focus does not land on `id` after the operation —
/// a key measured with focus elsewhere is not a measurement of that control.
#[must_use]
pub fn on_focused(stikk: &Stikk, size: Size, id: &'static str, key: IcedKey) -> FocusRun {
    use iced::advanced::widget::{Id, Operation, operation};
    use iced_runtime::user_interface::{self, UserInterface};

    let _one_at_a_time = rendering();
    let built = iced::futures::executor::block_on(
        <iced::Renderer as iced::advanced::renderer::Headless>::new(
            iced::Font::DEFAULT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ),
    );
    let Some(mut renderer) = built else {
        panic!("a tiny-skia renderer needs no GPU, and this one was not built")
    };
    let mut ui = UserInterface::build(
        stikk.view(),
        size,
        user_interface::Cache::default(),
        &mut renderer,
    );

    // **Run an operation to completion**, as the window loop does.
    fn run<T: 'static>(
        ui: &mut UserInterface<'_, Message, iced::Theme, iced::Renderer>,
        renderer: &iced::Renderer,
        operation: impl Operation<T> + 'static,
    ) -> Option<T> {
        let mut current: Box<dyn Operation<T>> = Box::new(operation);
        loop {
            ui.operate(renderer, &mut operation::black_box(current.as_mut()));
            match current.finish() {
                operation::Outcome::None => return None,
                operation::Outcome::Some(value) => return Some(value),
                operation::Outcome::Chain(next) => current = next,
            }
        }
    }

    // **The app's own focus task, run here**: `Stikk::focus_on` issues
    // `iced::widget::operation::focus(id)`, and this is that operation.
    run::<()>(
        &mut ui,
        &renderer,
        operation::focusable::focus(Id::from(id)),
    );
    let focused = run(&mut ui, &renderer, operation::focusable::find_focused())
        .map(|id: Id| format!("{id:?}"));
    assert!(
        focused == Some(format!("{:?}", Id::from(id))),
        "focus did not land on {id}: the runtime reports {focused:?}"
    );

    let mut messages = Vec::new();
    let mut clipboard = iced::advanced::clipboard::Null;
    let (_, statuses) = ui.update(
        &[
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key: key.clone(),
                modified_key: key.clone(),
                physical_key: iced::keyboard::key::Physical::Unidentified(
                    iced::keyboard::key::NativeCode::Unidentified,
                ),
                location: iced::keyboard::Location::Standard,
                modifiers: Modifiers::empty(),
                // **A character key carries its text**, as a real keyboard sends it: iced's
                // `text_input` inserts from `text` and ignores a key that has none, so a rig
                // that left this `None` reported that a focused field took no characters at all
                // (measured, RFC 079 Handoff C §1).
                text: match &key {
                    IcedKey::Character(character) => Some(character.clone()),
                    _ => None,
                },
                repeat: false,
            }),
            iced::Event::Keyboard(iced::keyboard::Event::KeyReleased {
                key: key.clone(),
                modified_key: key,
                physical_key: iced::keyboard::key::Physical::Unidentified(
                    iced::keyboard::key::NativeCode::Unidentified,
                ),
                location: iced::keyboard::Location::Standard,
                modifiers: Modifiers::empty(),
            }),
        ],
        iced::advanced::mouse::Cursor::Unavailable,
        &mut renderer,
        &mut clipboard,
        &mut messages,
    );
    FocusRun {
        focused,
        published: messages,
        captured: statuses.contains(&iced::event::Status::Captured),
    }
}

// ===== RFC 079 Handoff C §3: the nine operations Handoff B did not take end to end =====
//
// **Each is reached as a reader reaches it**: the screen it starts on, the catalog's own action,
// the text typed into its prompt one character at a time, and the preview answered as the worker
// answers it — built in `stikk-core`, by the function the worker itself calls, because a
// `PreviewToken` has no public constructor. A fixture that armed a card any other way would be
// measuring a card the program cannot reach.

/// What a commit reads: a worktree with one modified file, which is what makes a commit possible.
fn dirty_worktree() -> stikk_prikk::WorktreeStatus {
    stikk_prikk::WorktreeStatus {
        refused_declarations: None,
        reff: "heads/main".to_string(),
        clean: false,
        tracked: 1,
        unchanged: 0,
        missing: 0,
        modified: 1,
        untracked: 0,
        unsupported: 0,
        refused: None,
        // **The entry the count claims** (RFC 082). This was `Vec::new()` beside `modified: 1`:
        // a worktree prikk would never report, and harmless only while the card drew counts and
        // named no file. The card lists what the commit records now, so a fixture with no entry
        // would arm a commit whose card says it records nothing -- and every rule over that card
        // would be measuring a state the program cannot reach.
        entries: vec![stikk_prikk::WorktreeEntry {
            kind: "modified".to_string(),
            path: "notes.txt".to_string(),
            note: "tracked file bytes differ from the baseline".to_string(),
            authoring: stikk_prikk::Authoring::Authored,
        }],
        queued_elsewhere: None,
        declarations: Vec::new(),
        skipped: Vec::new(),
    }
}

/// **One file with both of its sides**, which is the comparison an undo needs: to put a file back
/// it must know what the file was, and prikk reports that as the comparison's `from`.
fn one_file_undone() -> stikk_prikk::Diff {
    let file = || stikk_prikk::DiffFile {
        kind: "file".to_string(),
        encoding: "text".to_string(),
        mode: 33188,
        size: 4,
        content_id: None,
    };
    let mut diff = one_file_switched();
    for entry in &mut diff.entries {
        entry.from = Some(file());
        entry.to = Some(file());
    }
    diff
}

/// **A clean worktree**, which is what an undo requires: *"Undo needs a clean worktree. It must
/// not overwrite your work"* -- core's own refusal, met on this fixture's first run.
fn clean_worktree() -> stikk_prikk::WorktreeStatus {
    stikk_prikk::WorktreeStatus {
        clean: true,
        modified: 0,
        unchanged: 1,
        // **No entries**, which is what makes it clean: core's own gate reads the list, not only
        // the counts (`undo.rs`: `|| !status.entries.is_empty()`). This spread from
        // `dirty_worktree`, which carried none when it claimed `modified: 1` -- so the moment that
        // fixture gained the entry its count had always implied, this one inherited it and every
        // undo in the window was blocked for a worktree that says it is clean.
        entries: Vec::new(),
        ..dirty_worktree()
    }
}

/// The backend an undo and a save read: a **clean** worktree, and a history to act on.
fn undoing_backend() -> stikk_prikk::NullBackend {
    writing_backend_with_work()
        .with_worktree_status(clean_worktree())
        // **A comparison with both sides of the file**, because an undo reads one for each
        // direction and refuses without them. Core's own refusals, met on this fixture's second
        // and third runs: *"prikk reported no comparison at or above 0.54"*, then *"prikk's
        // comparison carries no earlier file for `notes.txt`"* -- which the switch fixture's own
        // diff does not carry, because a switch needs no earlier content and an undo does.
        .with_diff(one_file_undone())
}

/// The backend a commit reads: the writing backend with a dirty worktree -- one modified file,
/// which is what makes a commit possible -- and a history to act on.
fn writing_backend_with_work() -> stikk_prikk::NullBackend {
    writing_backend()
        .with_worktree_status(dirty_worktree())
        .with_history(stikk_prikk::History {
            reff: "heads/main".to_string(),
            blocks: vec![
                block_row(&long_id('b'), 2, "Normal", &[&long_id('a')]),
                block_row(&long_id('a'), 1, "Root", &[]),
            ],
        })
}

/// **Type one name into the card on top**, character by character, as a reader types it — which is
/// also the path that lost characters in the real window (Handoff B, R, 2026-12-05).
fn type_into(app: &mut App, text: &str) {
    for ch in text.chars() {
        app.input_char(ch);
    }
}

/// **The program on a commit's confirmation**: the changes screen, the catalog's `op.commit`, a
/// message typed, and the preview answered.
#[must_use]
pub fn on_a_commit_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_changes();
    // **The screen's own read is answered first.** A fixture that left it waiting answered it
    // with the preview instead, the sequence numbers did not match, the answer was dropped, and
    // the prompt stayed open -- so the `Enter` that followed re-submitted the prompt and the run
    // read a second preview request where it expected the write (measured, §3).
    answer(
        &mut app,
        &rx,
        ResponseKind::Changes(Ok(stikk_core::ChangesRead {
            view: changes_view(),
            history: stikk_core::RefHistory::Published,
        })),
    );
    assert!(app.run_action("op.commit"), "the catalog begins the commit");
    type_into(&mut app, "a first note");
    let _ = app.select();
    // **The preview is armed with the message that was just typed** (RFC 082 decision 6), not with
    // a stand-in: the card restates `message_note` now, so a fixture that previewed some other
    // sentence would draw a card showing a message the reader never wrote.
    let typed = stikk_core::CommitMessage::new("a first note")
        .unwrap_or_else(|| panic!("a typed sentence is a message"));
    let outcome = reads(
        "commit preview",
        stikk_core::commit_preview(
            &writing_backend_with_work(),
            writing_repo(),
            "heads/main",
            &typed,
        ),
    );
    assert!(
        matches!(outcome, stikk_core::CommitPreviewOutcome::Ready { .. }),
        "the fixture arms the card: {outcome:?}"
    );
    answer(&mut app, &rx, ResponseKind::CommitPreview(Ok(outcome)));
    (app, rx)
}

/// **The program on an undo's confirmation**: the history screen, a block opened, the catalog's
/// `block.undo`, a message typed, and the preview answered.
#[must_use]
pub fn on_an_undo_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_history();
    answer(
        &mut app,
        &rx,
        ResponseKind::History(Ok(stikk_core::HistoryView {
            reff: "heads/main".to_string(),
            queued: 0,
            queued_target: None,
            blocks: vec![
                block_row(&long_id('b'), 2, "Normal", &[&long_id('a')]),
                block_row(&long_id('a'), 1, "Root", &[]),
            ],
        })),
    );
    assert!(app.run_action("block.undo"), "the catalog begins the undo");
    type_into(&mut app, "putting it back");
    let _ = app.select();
    let outcome = reads(
        "undo preview",
        stikk_core::undo_preview(
            &undoing_backend(),
            writing_repo(),
            &long_id('b'),
            "putting it back",
        ),
    );
    assert!(
        matches!(outcome, stikk_core::UndoPreviewOutcome::Ready { .. }),
        "the fixture arms the card: {outcome:?}"
    );
    answer(&mut app, &rx, ResponseKind::UndoPreview(Ok(outcome)));
    (app, rx)
}

/// **The program on a new branch's confirmation**: the ref picker, the catalog's `ref.branch`, a
/// name typed, and the preview answered.
#[must_use]
pub fn on_a_new_branch_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_ref_picker();
    answer(&mut app, &rx, ResponseKind::Refs(Ok(two_branches())));
    assert!(app.run_action("ref.branch"), "the catalog names the branch");
    type_into(&mut app, "topic");
    let _ = app.select();
    let preview = reads(
        "create branch preview",
        stikk_core::create_branch_preview(
            &writing_backend(),
            writing_repo(),
            "topic",
            "heads/main",
        ),
    );
    answer(&mut app, &rx, ResponseKind::RefWritePreview(Ok(preview)));
    (app, rx)
}

/// **The program on a new tag's confirmation**: the ref picker, the catalog's `ref.tag`, a name
/// and then a message typed, and the preview answered.
#[must_use]
pub fn on_a_new_tag_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_ref_picker();
    answer(&mut app, &rx, ResponseKind::Refs(Ok(two_branches())));
    assert!(app.run_action("ref.tag"), "the catalog names the tag");
    type_into(&mut app, "v1");
    let _ = app.select();
    type_into(&mut app, "the first one");
    let _ = app.select();
    let preview = reads(
        "create tag preview",
        stikk_core::create_tag_preview(
            &writing_backend(),
            writing_repo(),
            stikk_core::NewTag {
                name: "v1",
                target: "heads/main",
                message: "the first one",
            },
        ),
    );
    answer(&mut app, &rx, ResponseKind::RefWritePreview(Ok(preview)));
    (app, rx)
}

/// **The program on an export's confirmation**: the ref picker, the catalog's `ref.export`, the
/// prefilled path taken as it stands, and the preview answered.
#[must_use]
pub fn on_an_export_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_ref_picker();
    answer(&mut app, &rx, ResponseKind::Refs(Ok(two_branches())));
    assert!(app.run_action("ref.export"), "the catalog exports");
    // **The suggestion is taken as it stands**, which is what a reader does when the program has
    // already put a path in the field.
    let _ = app.select();
    let preview = reads(
        "export preview",
        stikk_core::export_preview(
            &writing_backend(),
            writing_repo(),
            "heads/main",
            // **Outside the repository**, which core requires: *"That path is inside this
            // repository. The bundle would sit in your worktree as an untracked file, and the
            // next commit would capture it."* -- met on this fixture's first run.
            std::path::Path::new("/elsewhere/heads-main.prikkbundle"),
        ),
    );
    assert!(
        matches!(preview, stikk_core::ExportPreview::Ready { .. }),
        "the fixture arms the card: {preview:?}"
    );
    answer(&mut app, &rx, ResponseKind::ExportPreview(Ok(preview)));
    (app, rx)
}

/// What a save reads: prikk's own plan for a block, and one file's own metadata.
///
/// The numbers are prikk 0.54.1's own, from `.git-exclude/reports/053-get-files-back`, which is
/// where `stikk-core`'s own tests take them from.
fn saving_backend() -> stikk_prikk::NullBackend {
    let plan = stikk_prikk::ExtractReport {
        target_block_id: long_id('b'),
        provisional: false,
        written: false,
        file_count: 4,
        total_bytes: 30,
        largest_file_bytes: 18,
    };
    undoing_backend()
        .with_file_meta(stikk_prikk::FileMeta {
            kind: "file".to_string(),
            encoding: "text".to_string(),
            mode: 33188,
            size: 4,
        })
        .with_extract_plan(plan)
}

/// **The program on a block's own screen, with its files listed** — where both saves start.
fn on_a_block_with_files() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_history();
    answer(
        &mut app,
        &rx,
        ResponseKind::History(Ok(stikk_core::HistoryView {
            reff: "heads/main".to_string(),
            queued: 0,
            queued_target: None,
            blocks: vec![
                block_row(&long_id('b'), 2, "Normal", &[&long_id('a')]),
                block_row(&long_id('a'), 1, "Root", &[]),
            ],
        })),
    );
    assert!(app.run_action("block.open"), "the catalog opens the block");
    // **The block's own read is answered**, because opening a block asks prikk for the tip's
    // state (RFC 031 §7): a fixture that left it waiting sat on a Loading screen, where neither
    // save is available (measured, §3).
    let view = block_detail_view();
    let reff = "heads/main".to_string();
    answer_latest(
        &mut app,
        &rx,
        ResponseKind::BlockState {
            reff,
            result: Ok(view),
        },
    );
    (app, rx)
}

/// **The program on a save's confirmation, for one file**: the history screen, a block opened, a
/// file picked, the catalog's `file.save`, the prefilled path taken, and the preview answered.
#[must_use]
pub fn on_a_save_file_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = on_a_block_with_files();
    // **Down to a file row, as the program itself says to.** Saving one file needs the cursor on
    // a file, and `begin_save_file` opens nothing otherwise -- it puts its own sentence in the
    // banner: *"move down to the files below the patches and press Enter there"*. A fixture that
    // ran the action from the block's first row got that sentence, no card, and no request at
    // all; `select` then opened the row's own actions card (measured, §3). So this walks down the
    // screen until the action opens its prompt, which is what a reader does when the program
    // tells them where to go.
    let mut cursor_at = 0;
    while !matches!(
        app.top_card(),
        Some((stikk_app::Overlay::SavePath { .. }, _))
    ) {
        assert!(
            cursor_at < 12,
            "a file row is reachable from the block's own screen; the banner says {:?}",
            app.banner()
        );
        assert!(app.run_action("file.save"), "the catalog saves the file");
        if matches!(
            app.top_card(),
            Some((stikk_app::Overlay::SavePath { .. }, _))
        ) {
            break;
        }
        app.nav_down();
        cursor_at += 1;
    }
    let _ = app.select();
    let preview = reads(
        "save file preview",
        stikk_core::save_file_preview(
            &saving_backend(),
            writing_repo(),
            &long_id('b'),
            "notes.txt",
            // **Outside the repository**, for the reason the export is: a copy inside the
            // worktree would be captured by the next commit.
            std::path::Path::new("/elsewhere/notes.txt"),
        ),
    );
    assert!(
        matches!(preview, stikk_core::SaveFilePreview::Ready { .. }),
        "the fixture arms the card: {preview:?}"
    );
    answer_latest(&mut app, &rx, ResponseKind::SaveFilePreview(Ok(preview)));
    (app, rx)
}

/// **The program on a save's confirmation, for a whole block**: the same screen, the catalog's
/// `file.save-all`, the prefilled directory taken, and the preview answered.
#[must_use]
pub fn on_a_save_all_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = on_a_block_with_files();
    assert!(
        app.run_action("file.save-all"),
        "the catalog saves the block"
    );
    let _ = app.select();
    let preview = reads(
        "save all preview",
        stikk_core::save_all_preview(
            &saving_backend(),
            writing_repo(),
            &long_id('b'),
            std::path::Path::new("/elsewhere/block-b"),
        ),
    );
    assert!(
        matches!(preview, stikk_core::SaveAllPreview::Ready { .. }),
        "the fixture arms the card: {preview:?}"
    );
    answer_latest(&mut app, &rx, ResponseKind::SaveAllPreview(Ok(preview)));
    (app, rx)
}

/// **The program on a key adoption's confirmation**: the trust screen, the catalog's
/// `trust.adopt`, a public key typed, the id it suggests taken as it stands, and the preview
/// answered.
///
/// **No key is generated and none is read.** The key below is an invented 64-character hex string
/// of the shape core requires, and the seam is a `NullBackend`: nothing here runs `prikk key`
/// (C-I1e), and no seed value is read, quoted or printed (C-I1).
#[must_use]
pub fn on_an_adopt_key_confirmation() -> (App, mpsc::Receiver<Request>) {
    let (mut app, rx) = loaded_with(writing_orientation_view());
    app.open_trust();
    answer(&mut app, &rx, ResponseKind::TrustRead(Ok(trust_view())));
    assert!(app.run_action("trust.adopt"), "the catalog adopts a key");
    type_into(&mut app, ADOPTED_KEY);
    let _ = app.select();
    // **The suggested id is taken as it stands**, which is what the prompt prefills it for.
    let _ = app.select();
    let preview = reads(
        "adopt preview",
        stikk_core::adopt_preview(
            // **With the keys scripted**, because `adopt_preview` reads the list to see whether
            // this key is already adopted. Left unscripted the seam answers `Unavailable`, which
            // core words as *"needs prikk >= 0.54 -- this prikk is 0.59"* -- a sentence that
            // contradicts itself, and that no shipped build can reach: the seam answers
            // `Unavailable` only below the band. Raised in the request's findings.
            &writing_backend().with_trusted_keys(Vec::new()),
            writing_repo(),
            // The readiness the writing fixtures run under, as the remove fixture takes it.
            writing_orientation_view().readiness,
            &stikk_core::default_key_id(ADOPTED_KEY),
            ADOPTED_KEY,
        ),
    );
    assert!(
        matches!(preview, stikk_core::AdoptPreview::Ready { .. }),
        "the fixture arms the card: {preview:?}"
    );
    answer(&mut app, &rx, ResponseKind::TrustAdoptPreview(Ok(preview)));
    (app, rx)
}

/// **The key the adoption fixture adopts** — invented, of the shape `check_public_key` requires,
/// and never a key material of anyone's.
const ADOPTED_KEY: &str = "9c0a44b1d2e3f5067890abcdef1234567890abcdef1234567890abcdef123456";

/// **The program on an import's confirmation**: the bundle prompt, a path typed, the bundle read,
/// the catalog's `bundle.import`, and the preview answered.
///
/// **The fourteenth operation, and the only one that asks for text and then reads a file before
/// its confirmation**: `bundle.open` reads the bundle, and `bundle.import` previews writing it in.
#[must_use]
pub fn on_an_import_confirmation() -> (App, mpsc::Receiver<Request>) {
    let stikk_core::BundleOpened::Read(mut read) = bundle_view() else {
        panic!("the fixture is a bundle prikk read");
    };
    // **A bundle prikk would not refuse.** The screen's own fixture is the worst case a bundle
    // screen draws and carries one of prikk's refusals -- *"a received ref of that name is
    // already here"* -- and `begin_import` does nothing for such a bundle by design (RFC 063
    // decision 6: the card says so and lists prikk's own sentences). On this fixture's first run
    // the import key reported that it ran and sent nothing, and no card opened. The refusal's own
    // card is measured elsewhere; this fixture is for the import that goes through.
    read.preview.import_refusals = Some(Vec::new());
    // **And prikk's own `tip block:` line**, which the screen's fixture also lacks:
    // `received_branch` reads the tip from these lines and answers `None` without it, and
    // `begin_import` then does nothing -- which on this fixture's second run left the bundle
    // screen up with no card and no request.
    read.verified.push(format!("tip block: {}", long_id('f')));
    let (mut app, rx) = loaded_with(writing_orientation_view());
    assert!(app.run_action("bundle.open"), "the catalog opens a bundle");
    type_into(&mut app, "shared/feature.bundle");
    let _ = app.select();
    answer_latest(
        &mut app,
        &rx,
        ResponseKind::OpenBundle(Ok(stikk_core::BundleOpened::Read(read.clone()))),
    );
    assert!(
        matches!(app.focus(), stikk_app::Focus::Bundle(..)),
        "the bundle screen is open; it is {:?}",
        app.focus()
    );
    assert!(app.run_action("bundle.import"), "the catalog imports it");
    let preview = reads(
        "import preview",
        stikk_core::import_preview(
            &importing_backend(&read),
            writing_repo(),
            std::path::Path::new("shared/feature.bundle"),
            stikk_core::BUNDLE_EFFECTS_SHOWN,
        ),
    );
    assert!(
        matches!(preview, stikk_core::ImportPreview::Ready { .. }),
        "the fixture arms the card: {preview:?}"
    );
    answer_latest(&mut app, &rx, ResponseKind::ImportPreview(Ok(preview)));
    assert!(
        matches!(
            app.top_card(),
            Some((stikk_app::Overlay::Confirmation { .. }, _))
        ),
        "the import's confirmation is open; the card is {:?} and the screen is {:?}",
        app.top_card().map(|(card, _)| card.title()),
        app.focus()
    );
    (app, rx)
}

/// The backend an import reads: the bundle the screen is already showing, answered again for the
/// preview — so the card restates the bundle the reader opened and not a second one.
fn importing_backend(read: &stikk_core::BundleView) -> stikk_prikk::NullBackend {
    // **The bundle the screen is showing, answered again** -- the same verified lines, the
    // `tip block:` among them, which `import_preview` requires too: *"stikk will not guess at the
    // bundle's tip, and will not offer an import without it"* (core's own refusal, met on this
    // fixture's first run).
    writing_backend()
        .with_bundle_verify(read.verified.clone())
        .with_bundle_preview(read.preview.clone())
}

/// **A commit message for these tests** (RFC 082 decision 7): core's own type, so a test cannot
/// preview a commit with a message core would refuse.
fn a_message() -> stikk_core::CommitMessage {
    stikk_core::CommitMessage::new("a patch")
        .unwrap_or_else(|| panic!("a typed sentence is a message"))
}

/// **A backend whose worktree report holds exactly these entries** (RFC 082 §7), each as prikk
/// would list it: `(kind, path)`, with prikk's own kind word.
///
/// For the window's own cases of the commit card. The counts are derived from the entries rather
/// than given, so a case cannot describe a worktree prikk would never report.
#[must_use]
pub fn records_backend(entries: &[(&str, &str)]) -> stikk_prikk::NullBackend {
    let count = |kind: &str| {
        u64::try_from(entries.iter().filter(|(k, _)| *k == kind).count()).unwrap_or_default()
    };
    writing_backend().with_worktree_status(stikk_prikk::WorktreeStatus {
        clean: entries.is_empty(),
        tracked: u64::try_from(entries.len()).unwrap_or_default(),
        unchanged: 0,
        missing: count("missing"),
        modified: count("modified"),
        untracked: count("untracked"),
        unsupported: count("unsupported-path"),
        entries: entries
            .iter()
            .map(|(kind, path)| stikk_prikk::WorktreeEntry {
                kind: (*kind).to_string(),
                path: (*path).to_string(),
                note: "prikk's own detail for this entry".to_string(),
                authoring: stikk_prikk::Authoring::Authored,
            })
            .collect(),
        ..dirty_worktree()
    })
}

/// **The program on a commit's confirmation, with the records, message and notices a case asks
/// for** (RFC 082 §7).
///
/// **Not a hand-made summary.** The card is the one a real `commit_preview` armed, with the
/// previewed worktree built from the case's own entries -- so what the window draws is what core
/// would hand it, and a case cannot ask for a card the program cannot reach. Only `records`,
/// `message_note` and `declaration_notices` are set from the case: the two fields RFC 082 adds,
/// and the notices it moved out of the counts block.
#[must_use]
pub fn on_a_commit_card(
    records: stikk_core::RecordedChanges,
    message: &str,
    notices: Vec<String>,
) -> App {
    let mut summary = a_commit_summary();
    summary.records = Some(records);
    summary.message_note = Some(message.to_string());
    summary.declaration_notices = notices;
    let mut app = on_orientation();
    app.push_overlay_for_test(stikk_app::Overlay::Confirmation {
        summary: Box::new(summary),
        tier: stikk_model::Tier::Two,
        typed: String::new(),
        error: None,
    });
    app
}

/// **A commit card far taller than the window** (RFC 082 Handoff B §6): a hundred and twenty
/// recorded changes.
///
/// **Enough to be past the fold in every cell of the matrix**, including 1280 × 720 at 100 %,
/// and small enough that one layout of it costs a fraction of a millisecond — the ten-thousand-row
/// card is for §5's bound, not for a behaviour the row count cannot change.
#[must_use]
pub fn on_a_commit_card_past_the_fold() -> App {
    on_a_commit_card(
        stikk_core::RecordedChanges {
            changes: (0..120)
                .map(|n| stikk_core::RecordedChange::Changed(format!("src/module/{n:03}.rs")))
                .collect(),
            not_recorded: Vec::new(),
            unmeasured: Vec::new(),
            left_out: Vec::new(),
        },
        "the whole module, renamed",
        Vec::new(),
    )
}

/// **The commit card of RFC 082 §3: ten thousand recorded changes** (Handoff B §5).
///
/// The RFC's own case — a build folder a `.prikkignore` does not cover — as a fixture, so §5's
/// bound and §1's table measure the same card.
#[must_use]
pub fn on_ten_thousand_recorded_changes() -> App {
    on_a_card_recording(10_000)
}

/// **The same card past 65,535 changes** (review v1 §2.1).
///
/// The terminal confirmed a commit of 70,000 files whose last 4,460 rows it had never drawn,
/// because its offsets were `u16`. The window's are `f32` pixels and never were — which is a
/// claim, so it is run: `rfc082b_the_window_reaches_the_end_of_seventy_thousand_changes`.
#[must_use]
pub fn on_seventy_thousand_recorded_changes() -> App {
    on_a_card_recording(70_000)
}

/// **A commit card recording `total` changed files**, for the two fixtures above.
fn on_a_card_recording(total: usize) -> App {
    on_a_commit_card(
        stikk_core::RecordedChanges {
            changes: (0..total)
                .map(|n| stikk_core::RecordedChange::Changed(format!("build/out/{n:05}.o")))
                .collect(),
            not_recorded: Vec::new(),
            unmeasured: Vec::new(),
            left_out: Vec::new(),
        },
        "the build folder, by accident",
        Vec::new(),
    )
}

/// The summary a real commit preview produces on the writing fixture.
fn a_commit_summary() -> stikk_core::ConfirmationSummary {
    let outcome = reads(
        "commit preview",
        stikk_core::commit_preview(
            &writing_backend_with_work(),
            writing_repo(),
            "heads/main",
            &a_message(),
        ),
    );
    let stikk_core::CommitPreviewOutcome::Ready { token, .. } = outcome else {
        panic!("the fixture arms the commit card");
    };
    token.summary().clone()
}

/// **A reader's window, kept between frames** — the level on which a key's whole journey can be
/// measured (RFC 082 Handoff B §6).
///
/// [`Screen`] and the emulator each hold one half of what this handoff needed, and neither holds
/// both:
///
/// - **[`Screen`]** builds a fresh widget state tree for every draw, so a scroll position set by
///   one event is gone by the next. It does collect what the drawing reports.
/// - **`iced_test`'s `Emulator`** keeps the tree and performs tasks, but its `screenshot` throws
///   away the messages of the redraw it performs (`iced_test-0.14.0/src/emulator.rs:470` passes
///   `&mut Vec::new()`), and a scrollable publishes its position **on a redraw**
///   (`iced_widget-0.14.2/src/scrollable.rs:1083`, `notify_viewport`, outside every branch). So
///   the one message this handoff turns on is the one message that level cannot deliver.
///
/// A window keeps both, and so does this: **one renderer, one widget state tree, the tasks an
/// update returns performed against that tree, and the messages of each redraw fed back to the
/// program**. That is the window loop's own order (`iced_winit`'s is the same: pull the actions of
/// the task, run a widget operation against the live interface, then redraw), which is why this
/// can show what neither half can — that `End` ends with *Confirm* available to a reader who
/// pressed it once.
///
/// **Not a replacement for either.** It is slower than `Screen` (it is a real layout per draw), it
/// takes no pictures, and a rule about what a reader *sees* still belongs on `Screen` or in a real
/// window session. This measures the wire.
///
/// **The method is Snora's**, as [`on_focused`] records: the runtime's `UserInterface` is public,
/// and `operate` takes any operation, so a test can build the interface the window loop builds.
pub struct Reader {
    stikk: Stikk,
    renderer: iced::Renderer,
    /// `None` only while an interface is built from it, which is never across a public method.
    cache: Option<iced_runtime::user_interface::Cache>,
    size: Size,
}

impl Reader {
    /// Open `app` at `size`, with the window's own two facts given, as [`Screen::window_says`]
    /// gives them.
    ///
    /// # Panics
    /// When the headless renderer cannot be built.
    #[must_use]
    pub fn open(app: App, settings: &Settings, size: Size) -> Self {
        // **The lock is held for the renderer and given back**, because what follows draws, and
        // drawing takes the same lock: a `Mutex` is not re-entrant, and holding it across the
        // first draw hung this level on its own first frame (the third of the three hangs this
        // type's methods record).
        let built = {
            let _one_at_a_time = rendering();
            iced::futures::executor::block_on(
                <iced::Renderer as iced::advanced::renderer::Headless>::new(
                    // **The font the shipped window asks for** (`lib.rs`'s `default_font`), not
                    // iced_test's substitute: `Simulator` turns `Font::DEFAULT` into *Fira Sans*
                    // (`simulator.rs:66`), and what a page of text measures depends on the font, so
                    // the level that measures a page uses the app's own.
                    stikk_gui_design::interface_font(),
                    iced::Pixels(16.0),
                    Some("tiny-skia"),
                ),
            )
        };
        let Some(renderer) = built else {
            panic!("a tiny-skia renderer needs no GPU, and this one was not built")
        };
        let mut stikk = Stikk::for_test(app, settings);
        stikk.settle_focus_for_test();
        let mut reader = Self {
            stikk,
            renderer,
            cache: Some(iced_runtime::user_interface::Cache::default()),
            size,
        };
        let scale = reader.stikk.scale_factor();
        reader.send(Message::WindowSize(size));
        reader.send(Message::ScaleFactor(scale));
        reader.draw();
        reader
    }

    /// **The program under the window, to answer a read on its behalf** (RFC 085 §4).
    ///
    /// The worker is not running in a test, so an answer a running window would receive from it is
    /// delivered here instead — `harness::answer(reader.stikk_mut().app_mut_for_test(), ..)`,
    /// exactly as the `Screen` tests deliver one. **It is not a way to move the drawing**: the
    /// tree is rebuilt from the program on the next [`Reader::draw`], which is what makes rows
    /// arriving under a reader measurable at all.
    pub fn stikk_mut(&mut self) -> &mut Stikk {
        &mut self.stikk
    }

    /// The program under the window.
    #[must_use]
    pub fn stikk(&self) -> &Stikk {
        &self.stikk
    }

    /// A key, as the message `keyboard::listen()` produces, then a draw — the whole journey: the
    /// window's dispatch, the program's effect, the task that carries it, the operation run
    /// against the live tree, and the redraw that reports where the card now is.
    pub fn key(&mut self, key: IcedKey) {
        self.send(Message::Key(key, Modifiers::empty(), false));
        self.draw();
    }

    /// **A catalog action, as a pointer press on a control runs it** — the same message
    /// [`Screen::press`] sends, with every task it answers performed against the live tree.
    pub fn press(&mut self, key: CatalogKey) {
        self.send(Message::Press(key));
        self.draw();
    }

    /// **What the palette's field holds now** (`Message::Filter`), which is how a card's rows are
    /// refreshed while the reader is in it.
    pub fn filter(&mut self, typed: &str) {
        self.send(Message::Filter(typed.to_string()));
        self.draw();
    }

    /// **What the desktop says**, as [`Screen::desktop_says`] says it — which the high-contrast
    /// pair needs as well as its configured level.
    pub fn desktop_says(&mut self, desktop: crate::theme::Desktop) {
        self.send(Message::SystemAppearance(desktop));
        self.draw();
    }

    /// **The window is resized while the reader is in it** (RFC 087 F13): its new logical size
    /// and scale, as [`Screen::window_says`] gives them, and then the frames that settle it.
    ///
    /// **Two frames, because the drawing is one behind the window.** The first frame after a
    /// resize lays the card out at the new size and publishes it; the card's sensors were keyed by
    /// the size the view was built with, so only the frame after that one reports what this layout
    /// shows. That is the window's own sequence, and it is the one case this harness has to draw
    /// out by hand: it keeps one tree, so nothing redraws unless a test asks.
    pub fn window_says(&mut self, size: Size, scale: f32) {
        self.size = size;
        self.send(Message::WindowSize(size));
        self.send(Message::ScaleFactor(scale));
        self.draw();
        self.draw();
    }

    /// **Focus on one control, in the live tree** (RFC 085 §2) — the app's own focus task, run
    /// here.
    ///
    /// `Stikk::settle_focus` answers `iced::widget::operation::focus(id)` whenever the top card
    /// changes, and this is that task, performed against the tree this reader keeps. It is how a
    /// picture of a **focus ring** is taken at all: the ring is drawn by the control that has
    /// focus and by nothing else, and a fresh tree has focus nowhere.
    ///
    /// # Panics
    /// When focus does not land on `id` — a picture taken with focus elsewhere is not a picture of
    /// that control's ring.
    pub fn focus_on(&mut self, id: &'static str) {
        self.perform(iced::widget::operation::focus(id));
        let survey = self.survey();
        let focused: Vec<String> = survey
            .controls
            .iter()
            .filter(|control| control.focused)
            .map(|control| format!("{:?}", control.id))
            .collect();
        assert!(
            focused == vec![format!("{:?}", Some(iced::widget::Id::from(id)))],
            "focus did not land on {id} alone: the live tree reports {focused:?} focused, of \
             {:?}",
            survey.control_ids()
        );
    }

    /// **A key offered to the tree first, as a window offers one** (RFC 087 §8).
    ///
    /// [`Self::key`] hands the program `Message::Key` directly, which is right for a test about
    /// what the program does with a key and **cannot answer whether the program would have been
    /// given it at all**. A window's subscription asks that question: `Stikk::from_event` makes a
    /// `Message::Key` only when the event's status is `Ignored` -- or when the key is `Escape`,
    /// which the window takes back from anything that captured it.
    ///
    /// So this does what the window loop does, in its order: build the interface from the tree
    /// this reader keeps, give it the key press and release, feed back whatever the widgets
    /// published, and hand the program the key **only if nothing captured it**.
    ///
    /// Returns what the window would have known: whether a widget captured the key, and whether
    /// the program was given it.
    pub fn key_as_the_window_hears_it(&mut self, key: IcedKey) -> KeyHeard {
        let (captured, published) = {
            let _one_at_a_time = rendering();
            let Self {
                stikk,
                renderer,
                cache,
                size,
            } = self;
            let mut ui = iced_runtime::user_interface::UserInterface::build(
                stikk.view(),
                *size,
                cache.take().unwrap_or_default(),
                renderer,
            );
            let mut messages = Vec::new();
            let mut clipboard = iced::advanced::clipboard::Null;
            let (_, statuses) = ui.update(
                &[
                    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                        key: key.clone(),
                        modified_key: key.clone(),
                        physical_key: iced::keyboard::key::Physical::Unidentified(
                            iced::keyboard::key::NativeCode::Unidentified,
                        ),
                        location: iced::keyboard::Location::Standard,
                        modifiers: Modifiers::empty(),
                        text: match &key {
                            IcedKey::Character(character) => Some(character.clone()),
                            _ => None,
                        },
                        repeat: false,
                    }),
                    iced::Event::Keyboard(iced::keyboard::Event::KeyReleased {
                        key: key.clone(),
                        modified_key: key.clone(),
                        physical_key: iced::keyboard::key::Physical::Unidentified(
                            iced::keyboard::key::NativeCode::Unidentified,
                        ),
                        location: iced::keyboard::Location::Standard,
                        modifiers: Modifiers::empty(),
                    }),
                ],
                iced::advanced::mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard,
                &mut messages,
            );
            *cache = Some(ui.into_cache());
            (statuses.contains(&iced::event::Status::Captured), messages)
        };
        for message in published {
            self.send(message);
        }
        // **`Escape` is the one key taken back** (`from_event`), so that a card always closes.
        let escape = key == IcedKey::Named(iced::keyboard::key::Named::Escape);
        let given = !captured || escape;
        if given {
            self.send(Message::Key(key, Modifiers::empty(), false));
        }
        self.draw();
        KeyHeard { captured, given }
    }

    /// One message, and everything its task asks for.
    fn send(&mut self, message: Message) {
        let task = self.stikk.update(message);
        self.perform(task);
    }

    /// **Perform a task the way the window loop performs one**: pull its actions in order, run a
    /// widget operation against the interface built from the kept tree, and feed an output back
    /// into the program. Everything else a window would do — a clipboard read, a window action —
    /// is not what this level measures, and is passed over.
    ///
    /// **What is ready, and never a wait on the world.** A task may await something only a running
    /// program has — an answer from the worker that talks to prikk, a window the compositor owns —
    /// and such a task never completes here. So each action is **polled**, and a stream that is
    /// not ready is left: the operations this measures are ready the moment they are asked for,
    /// and the output of one is ready as soon as it has run.
    ///
    /// **Two of this type's three hangs are behind that sentence**, each found by running it. The first version took the
    /// drawing lock for the whole call and recursed on each output message; the lock is a plain
    /// `Mutex`, so the first `End` deadlocked on its own second message. The second blocked on the
    /// first action of the first task, which is one of those a test can never be given. A
    /// measurement that hangs measures nothing, and neither hang could be told from a slow layout
    /// from outside — hence a queue, a scoped lock, and a poll.
    fn perform(&mut self, task: iced::Task<Message>) {
        use iced::futures::stream::StreamExt;
        let mut queue = std::collections::VecDeque::from([task]);
        while let Some(task) = queue.pop_front() {
            let Some(mut actions) = iced_runtime::task::into_stream(task) else {
                continue;
            };
            let waker = std::task::Waker::noop();
            let mut context = std::task::Context::from_waker(waker);
            while let std::task::Poll::Ready(Some(action)) = actions.poll_next_unpin(&mut context) {
                match action {
                    iced_runtime::Action::Widget(mut operation) => {
                        let _one_at_a_time = rendering();
                        let Self {
                            stikk,
                            renderer,
                            cache,
                            size,
                        } = self;
                        let mut ui = iced_runtime::user_interface::UserInterface::build(
                            stikk.view(),
                            *size,
                            cache.take().unwrap_or_default(),
                            renderer,
                        );
                        // **To completion**, as the loop runs it: a chain whose first pass is run
                        // and dropped reports that the operation did nothing, which looks exactly
                        // like a widget that refused it ([`on_focused`]).
                        loop {
                            ui.operate(
                                renderer,
                                &mut iced::advanced::widget::operation::black_box(
                                    operation.as_mut(),
                                ),
                            );
                            match operation.finish() {
                                iced::advanced::widget::operation::Outcome::Chain(next) => {
                                    operation = next;
                                }
                                _ => break,
                            }
                        }
                        *cache = Some(ui.into_cache());
                    }
                    iced_runtime::Action::Output(message) => {
                        queue.push_back(self.stikk.update(message));
                    }
                    _ => {}
                }
            }
        }
    }

    /// **One turn of the wheel, over the card, on the kept tree** (RFC 082 Handoff B §5) — and
    /// what the window paid for it, which is the layout plus the handling.
    ///
    /// **The only level a warm wheel can be measured on.** `iced_test`'s emulator has no wheel
    /// interaction at all (`iced_test-0.14.0/src/instruction.rs:310`: move, press, release,
    /// click), and a [`Screen`] re-shapes every text per draw. So §5's bound over *scroll
    /// events* was otherwise an argument from the key figures; here it is a reading.
    ///
    /// **The cursor goes where the card is**, asked of the layout rather than guessed from the
    /// window's middle: a wheel event with the cursor outside the scrollable scrolls nothing, and
    /// would be a measurement of nothing at all. If the card is not found, or the offset does not
    /// move, this panics rather than returning a figure.
    ///
    /// # Panics
    /// When the card is not in the layout, or when the wheel moved nothing.
    pub fn wheel(&mut self, lines: f32) -> Duration {
        use iced::advanced::widget::{Id, Operation};
        /// Where the card is, read from the layout that holds it.
        struct WhereTheCardIs {
            target: Id,
            found: Option<iced::Rectangle>,
            offset: f32,
        }
        impl Operation<Message> for WhereTheCardIs {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
                operate(self);
            }
            fn scrollable(
                &mut self,
                id: Option<&Id>,
                bounds: iced::Rectangle,
                _content: iced::Rectangle,
                translation: iced::Vector,
                _state: &mut dyn iced::advanced::widget::operation::Scrollable,
            ) {
                if id == Some(&self.target) {
                    self.found = Some(bounds);
                    self.offset = translation.y;
                }
            }
        }

        let (cost, reports, before, after) = {
            let _one_at_a_time = rendering();
            let Self {
                stikk,
                renderer,
                cache,
                size,
            } = self;
            let spent = Instant::now();
            let mut ui = iced_runtime::user_interface::UserInterface::build(
                stikk.view(),
                *size,
                cache.take().unwrap_or_default(),
                renderer,
            );
            let mut where_it_is = WhereTheCardIs {
                target: Id::from(crate::CARD_SCROLL),
                found: None,
                offset: 0.0,
            };
            ui.operate(
                renderer,
                &mut iced::advanced::widget::operation::black_box(&mut where_it_is),
            );
            let Some(card) = where_it_is.found else {
                panic!("the card is in the layout, or there is nothing for a wheel to scroll")
            };
            let before = where_it_is.offset;
            let mut messages = Vec::new();
            let mut clipboard = iced::advanced::clipboard::Null;
            let _ = ui.update(
                &[
                    iced::Event::Mouse(iced::advanced::mouse::Event::CursorMoved {
                        position: card.center(),
                    }),
                    iced::Event::Mouse(iced::advanced::mouse::Event::WheelScrolled {
                        delta: iced::advanced::mouse::ScrollDelta::Lines {
                            x: 0.0,
                            y: -lines.abs(),
                        },
                    }),
                ],
                iced::advanced::mouse::Cursor::Available(card.center()),
                renderer,
                &mut clipboard,
                &mut messages,
            );
            let cost = spent.elapsed();
            let mut after = WhereTheCardIs {
                target: Id::from(crate::CARD_SCROLL),
                found: None,
                offset: 0.0,
            };
            ui.operate(
                renderer,
                &mut iced::advanced::widget::operation::black_box(&mut after),
            );
            *cache = Some(ui.into_cache());
            (cost, messages, before, after.offset)
        };
        assert!(
            (after - before).abs() > 0.0,
            "the wheel moved the card from {before} to {after}: a measurement of nothing"
        );
        for report in reports {
            self.send(report);
        }
        cost
    }

    /// **A frame**: the redraw a window performs, and the reports it publishes, given back to the
    /// program — including a scrollable's position, which iced publishes on a redraw and nowhere
    /// else once an operation has moved it.
    pub fn draw(&mut self) {
        let reports: Vec<Message> = {
            let _one_at_a_time = rendering();
            let Self {
                stikk,
                renderer,
                cache,
                size,
            } = self;
            let mut ui = iced_runtime::user_interface::UserInterface::build(
                stikk.view(),
                *size,
                cache.take().unwrap_or_default(),
                renderer,
            );
            let mut messages = Vec::new();
            let mut clipboard = iced::advanced::clipboard::Null;
            let _ = ui.update(
                &[iced::Event::Window(iced::window::Event::RedrawRequested(
                    Instant::now(),
                ))],
                iced::advanced::mouse::Cursor::Unavailable,
                renderer,
                &mut clipboard,
                &mut messages,
            );
            *cache = Some(ui.into_cache());
            messages
        };
        for report in reports {
            self.send(report);
        }
    }

    /// **What the live tree holds now** (RFC 085 §2): every control with the focus it really has,
    /// every scrollable at the offset it has really been moved to, and the card's own frame.
    ///
    /// **Why not [`Screen::survey`].** That builds a fresh `Simulator`, and a fresh tree has focus
    /// nowhere and every scrollable at zero — which is what makes it right for a rule about a
    /// drawing and useless for one about what a key moved. This reads the interface this reader
    /// has been pressing keys against, through an operation, as the window's own focus task reads
    /// it.
    ///
    /// **No texts.** `Operation::text` carries no `visible_bounds`, and every text rule in this
    /// crate measures against that; a survey that filled it with `None` would turn those rules off
    /// without saying so. Texts come from [`Screen`].
    pub fn survey(&mut self) -> Survey {
        use iced::advanced::widget::{Id, Operation, operation};

        /// Everything one pass over the tree can say about where things are.
        struct Collect {
            survey: Survey,
            frame: Id,
            unavailable: Id,
        }

        impl Operation for Collect {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                // **Into the children, always**: an operation that does not call this is given the
                // widget it asked about and nothing under it, and a card's controls are all under
                // something.
                operate(self);
            }

            fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
                if id == Some(&self.frame) {
                    self.survey.card_frame = Some(bounds);
                } else if id == Some(&self.unavailable) {
                    self.survey.unavailable.push(bounds);
                }
            }

            fn focusable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                state: &mut dyn iced::advanced::widget::operation::Focusable,
            ) {
                self.survey.controls.push(Control {
                    id: id.cloned(),
                    bounds,
                    focused: state.is_focused(),
                });
            }

            fn scrollable(
                &mut self,
                id: Option<&Id>,
                bounds: Rectangle,
                content_bounds: Rectangle,
                translation: iced::Vector,
                _state: &mut dyn iced::advanced::widget::operation::Scrollable,
            ) {
                self.survey.scrollables.push(ScrollBox {
                    id: id.cloned(),
                    bounds,
                    content: content_bounds,
                    offset: translation,
                });
            }
        }

        let mut collect = Collect {
            survey: Survey::default(),
            frame: Id::from(crate::CARD_FRAME),
            unavailable: Id::from(crate::CARD_CONFIRM_UNAVAILABLE),
        };
        {
            let _one_at_a_time = rendering();
            let Self {
                stikk,
                renderer,
                cache,
                size,
            } = self;
            let mut ui = iced_runtime::user_interface::UserInterface::build(
                stikk.view(),
                *size,
                cache.take().unwrap_or_default(),
                renderer,
            );
            ui.operate(renderer, &mut operation::black_box(&mut collect));
            *cache = Some(ui.into_cache());
        }
        collect.survey
    }

    /// **The pixels this window is showing now** (RFC 085 §2) — drawn from the tree the keys have
    /// moved, so **what only a focused control draws is in it**.
    ///
    /// [`picture_after`] cannot do this: its keys are messages, and focus moves in the widget
    /// layer, which a message never reaches. A focus ring is drawn by the control that has focus
    /// and by nothing else, so a picture of a ring has to come from a tree a real key event moved.
    ///
    /// The frame is the window's own: a redraw first, with what it reports given back to the
    /// program (as [`Self::draw`] does), and then the same interface drawn into the renderer and
    /// read out of it — the order `Emulator::screenshot` uses, on this level's kept tree.
    pub fn picture(&mut self) -> Picture {
        use iced::advanced::renderer::Headless;
        self.draw();
        let theme = self.stikk.theme();
        let style = iced::theme::Base::base(&theme);
        let _one_at_a_time = rendering();
        let Self {
            stikk,
            renderer,
            cache,
            size,
        } = self;
        let mut ui = iced_runtime::user_interface::UserInterface::build(
            stikk.view(),
            *size,
            cache.take().unwrap_or_default(),
            renderer,
        );
        ui.draw(
            renderer,
            &theme,
            &iced::advanced::renderer::Style {
                text_color: style.text_color,
            },
            iced::advanced::mouse::Cursor::Unavailable,
        );
        *cache = Some(ui.into_cache());
        let physical = iced::Size::new(size.width.round() as u32, size.height.round() as u32);
        let rgba = renderer.screenshot(physical, 1.0, style.background_color);
        Picture {
            rgba,
            width: physical.width,
            height: physical.height,
        }
    }
}
