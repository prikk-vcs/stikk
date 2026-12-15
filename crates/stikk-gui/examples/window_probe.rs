//! **Can a runner open the app's window, and report its viewport?** (RFC 070 Handoff A §1.)
//!
//! RFC 069 rule 3's Windows test and rule 8's Windows test both depend on the answer, and RFC 065
//! left it open: its W2 measured a card reporting its end visible before the window's scaled size
//! had arrived, and nothing in that evidence could say whether the viewport it read was the window
//! on screen. A machine has to answer it, not an owner session.
//!
//! **What this does.**
//! 1. Opens the real app — the same `stikk_gui::Stikk`, the same `view`, the same keys — on a
//!    scratch directory, so nothing about any repository is involved.
//! 2. Opens the **Glossary** through the program's own intent, with no keys sent, using the app's
//!    own opening script.
//! 3. Logs every window fact it is given — `window::size`, `window::scale_factor`, the viewport the
//!    shell was laid out at, and the derived physical size — and the program's whole state line
//!    beside each.
//! 4. **Exits 0 as soon as the viewport is confirmed** (RFC 070 decision 5), and **1** if the
//!    deadline passes without that.
//!
//! **A second card, on a real repository** (RFC 079 Handoff B §7's C test). Rule 8's Windows test
//! asks for the sequence on **a confirmation** longer than the window, and a confirmation is not a
//! card a scratch directory can reach: it is prikk's own preview of a write. So `--repo` opens a
//! repository that is already there and `--card switch-confirmation` walks to the switch's
//! confirmation through the catalog's own keys — each step waiting for the state the step before it
//! left, because prikk answers from a worker thread and a fixed clock would press into a card that
//! had not arrived.
//!
//! **It is an example**, so no probe code is in the app.
//!
//! **And what the desktop says about its appearance** (RFC 085 §6). `--appearance` keeps the
//! window open past the viewport's confirmation until the desktop's first answer arrives, and
//! writes that answer, the time it took, the preset that was drawing until then and the size this
//! runner gave the window. **A desktop that never answers is a finding, not a hang**: the deadline
//! ends the run and it exits **3**, which is the delivery probe's *"this cell does not answer"*.
//!
//! ```text
//! cargo run -p stikk-gui --example window_probe -- [--scale 2.5] [--seconds 30] [--settle 1.5]
//! cargo run -p stikk-gui --example window_probe -- --scale 2.5 --repo <path> --card switch-confirmation
//! cargo run -p stikk-gui --example window_probe -- --appearance --seconds 30
//! cargo run -p stikk-gui --example window_probe -- --watch --seconds 40
//! ```
//!
//! **`--watch` keeps the window open** for the whole deadline and writes every answer as it
//! arrives, which is how a setting changed *while the window is open* is measured: the line that
//! does not appear is the finding. `--appearance` exits on the first answer, which is how the time
//! to that answer is measured over several starts.
//!
//! **Why the exit code and not only the log:** a CI job must fail on its own, without a human
//! reading an artefact. The log is the record; the code is the gate.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use iced::Task;
use stikk_gui::{Message, Settings, Stikk};

/// Whether the viewport was confirmed before the deadline. Read by `main` after the window closes,
/// which is the only moment both facts — the run finished, and what it found — are in one place.
static CONFIRMED: AtomicBool = AtomicBool::new(false);
/// **Whether anything was ever read before the viewport was confirmed** (RFC 069 rule 8's C test).
///
/// This is the question RFC 065 left open: on Windows a card reported its end visible on arrival,
/// before the window's scaled size had arrived. If it happens here, the probe fails whatever else
/// it found.
static READ_TOO_EARLY: AtomicBool = AtomicBool::new(false);

/// **Whether the desktop ever answered** (RFC 085 §6). Under `--appearance` the run's whole
/// purpose is that answer, so a run without one is a cell that does not answer — reported, not
/// retried.
static APPEARANCE_SEEN: AtomicBool = AtomicBool::new(false);

/// **Whether the card this run was sent to reached the window at all**, and whether it arrived
/// unread and longer than the window — rule 8's own claim, on the card the C test names.
static CARD_ARRIVED: AtomicBool = AtomicBool::new(false);
/// Set when the program answered the walk with a banner: it did nothing, and said why.
static BANNER: AtomicBool = AtomicBool::new(false);
/// Set when the card arrived **already read** — rule 8's own failure, and the shape of RFC 065's
/// W2: a card that reports itself read before the window has said what size it is.
static CARD_ARRIVED_READ: AtomicBool = AtomicBool::new(false);

/// **The walk to the switch's confirmation**, read from the program's own state.
///
/// Not a script on a clock and not a table of expected states: **what to press next is a function
/// of the card that is open**, so every step waits for prikk's answer to the step before it — the
/// refs for the picker, the preview for the confirmation — and the walk cannot press into a card
/// that has not arrived.
///
/// Each press leaves as `Message::Key`, which is the message iced's own event loop sends for a key:
/// the program answers it exactly as it answers a reader.
fn next_step(stikk: &Stikk) -> Option<Message> {
    let named = |key: iced::keyboard::key::Named| {
        Message::Key(
            iced::keyboard::Key::Named(key),
            iced::keyboard::Modifiers::default(),
            false,
        )
    };
    match stikk.app().top_card() {
        // **No card, and the program is on a screen**: the catalog's own key for the ref picker.
        None => Some(Message::Key(
            iced::keyboard::Key::Character("b".into()),
            iced::keyboard::Modifiers::default(),
            false,
        )),
        // **The first row, which is not the branch the repository is on.**
        //
        // The picker opens with the cursor on the **current** branch (measured: `cursor 1` of
        // three, 2026-12-05), and a switch to the branch you are already on is not a switch —
        // prikk's own way out is what stikk draws for it, so the walk would ask for a card that
        // never comes. The first row is the alphabetically first ref, which in the repository this
        // test makes (`heads/feature` before `heads/main`) is the branch the switch is to.
        Some((stikk_app::Overlay::RefPicker { cursor, .. }, _)) => Some(named(if *cursor > 0 {
            iced::keyboard::key::Named::ArrowUp
        } else {
            iced::keyboard::key::Named::Enter
        })),
        // **The switch, wherever the capability leaves it in the list**: the row is found by the
        // catalog id, so a list that grows a row does not move this walk off its target.
        Some((
            stikk_app::Overlay::ActionList {
                entries, cursor, ..
            },
            _,
        )) => {
            let at = entries
                .iter()
                .position(|action| action.id == "ref.switch")?;
            Some(named(match cursor.cmp(&at) {
                std::cmp::Ordering::Less => iced::keyboard::key::Named::ArrowDown,
                std::cmp::Ordering::Greater => iced::keyboard::key::Named::ArrowUp,
                std::cmp::Ordering::Equal => iced::keyboard::key::Named::Enter,
            }))
        }
        // A card that is loading, or the confirmation itself: nothing to press.
        _ => None,
    }
}

/// The app, plus the probe's own deadline and its record.
struct Probe {
    stikk: Stikk,
    started: Instant,
    deadline: Duration,
    /// The last line written, so the log carries every change and not one line per beat.
    last: String,
    /// **Whether the window has been asked a second time** (see [`Probe::update`]).
    asked_again: bool,
    /// **How long the window is given to settle before any confirmation is believed.**
    ///
    /// **A window's first answer can be the size it asked for rather than the size it got.**
    /// Measured on `macos-latest`, 2026-11-28: the app asked for 1280 x 720, the first
    /// `window::size` answered **1280 x 720**, and the next one answered **1024 x 642**, which is
    /// what the window actually was. Rule 8's condition caught it — the layout disagreed with the
    /// first answer, so the viewport stayed unconfirmed — but only because the layout had already
    /// happened. A probe that confirmed on a first agreement, on a runner where the two happened
    /// to match before the window settled, would be measuring a window that was still moving.
    ///
    /// **Rule 8's own assertion runs throughout it**, so a longer wait makes the measurement
    /// stronger: it is more of the window's early life in which nothing may be read.
    settle: Duration,
    /// **The card the walk is for**, by the word its title carries, or `None` for the run that
    /// measures the window alone. Once it is on screen the probe records what rule 8 claims about
    /// it and exits.
    wanted: Option<&'static str>,
    /// **The state the last step was pressed from**, so a step is pressed once: the walk presses
    /// only when the program has moved since its last press.
    pressed_from: String,
    /// **When the card the run was sent to arrived**, so the probe stays for one settle after it:
    /// the card's own sensors report a beat or two later, and a probe that exits on arrival records
    /// the reading of the card *before* it (`measured Surface(6)`, the Loading card — measured,
    /// 2026-12-05). What rule 8 is asked here is what the **confirmation** reported.
    card_at: Option<Instant>,
    /// **Whether this run is waiting for the desktop's own answer** (RFC 085 §6): with it, the
    /// window stays open past the viewport's confirmation until the answer arrives or the deadline
    /// passes, because the answer is what the run is for.
    appearance: bool,
    /// **Whether this run stays open after the first answer** (RFC 085 §6), so that a setting
    /// changed *while the window is open* can be seen to arrive -- or seen not to. The first
    /// answer is measured by a run without this; a change is measured by a run with it, because a
    /// window that exits on the first answer cannot be asked about the second.
    watch: bool,
    /// **When the state last changed.** The walk presses only from a state that has stood still
    /// for [`Probe::STILL`], because a press into a program that is still moving races it: the
    /// first run of this walk pressed `Enter` while the ref picker was still on top and sent the
    /// `↓` that followed to the picker's own cursor, so the walk chose the branch it was already
    /// on, was refused, and found its way to the card only by wandering (measured, 2026-12-05).
    changed_at: Instant,
}

impl Probe {
    fn new(
        settings: Settings,
        deadline: Duration,
        settle: Duration,
        wanted: Option<&'static str>,
        appearance: bool,
        watch: bool,
    ) -> (Self, iced::Task<Message>) {
        let (stikk, task) = Stikk::new(settings);
        println!(
            "probe: opening, deadline {} s, settling for {} s before a confirmation is believed",
            deadline.as_secs_f32(),
            settle.as_secs_f32(),
        );
        (
            Self {
                stikk,
                started: Instant::now(),
                deadline,
                last: String::new(),
                asked_again: false,
                settle,
                wanted,
                pressed_from: String::new(),
                card_at: None,
                appearance,
                watch,
                changed_at: Instant::now(),
            },
            task,
        )
    }

    /// The app's own view, unchanged: what is measured is what ships.
    ///
    /// A named function and not a closure, because `iced`'s `ViewFn` has to hold for every
    /// lifetime and a closure annotated with one concrete `&Probe` does not.
    fn view(&self) -> iced::Element<'_, Message> {
        self.stikk.view()
    }

    /// **How long a state must stand still before the walk presses from it.** One beat of the
    /// program is a message, and a card that has just opened is still asking the worker for what
    /// it draws; a fifth of a second of quiet is the difference between a walk and a wander.
    const STILL: Duration = Duration::from_millis(400);

    /// **Whether the card this run was sent to is the card on screen.**
    fn card_is_here(&self) -> bool {
        self.wanted.is_some_and(|wanted| {
            self.stikk
                .app()
                .top_card()
                .is_some_and(|(card, _)| card.title().contains(wanted))
        })
    }

    fn update(&mut self, message: Message) -> iced::Task<Message> {
        // **Named before the update**, so a line that reports a window fact names the fact that
        // produced it rather than the one after it.
        let arrived = match &message {
            Message::WindowSize(size) => {
                Some(format!("window::size {}x{}", size.width, size.height))
            }
            Message::ScaleFactor(scale) => Some(format!("window::scale_factor {scale}")),
            Message::LaidOut(size) => Some(format!("laid out {}x{}", size.width, size.height)),
            // **What the desktop said about how it wants things drawn** (RFC 085 decision 2):
            // its scheme, whether it asks for more contrast, and -- for RFC 085 §6's own
            // measurement -- how long after the window opened it said it.
            Message::SystemAppearance(desktop) => {
                // **What drew before the answer** (RFC 085 §6), named here because the next line
                // of this log is drawn with whatever the answer chose.
                let before = self.stikk.preset().name();
                Some(format!(
                    "system::appearance {}, {} more contrast, {} ms after this probe started, \
                     drawing {before} until now",
                    desktop.scheme(),
                    if desktop.more_contrast() {
                        "asks for"
                    } else {
                        "does not ask for"
                    },
                    self.started.elapsed().as_millis()
                ))
            }
            _ => None,
        };
        let is_appearance = matches!(message, Message::SystemAppearance(_));
        let task = self.stikk.update(message);
        if is_appearance {
            APPEARANCE_SEEN.store(true, Ordering::SeqCst);
            // **The preset the answer chose**, read after the program has taken the answer in, so
            // a reader of this log sees what changed rather than inferring it. A line with no
            // answer before it at all is what *"not heard"* looks like.
            println!(
                "probe: now drawing {}, {} ms after this probe started",
                self.stikk.preset().name(),
                self.started.elapsed().as_millis()
            );
        }
        if let Some(arrived) = arrived {
            println!("probe: {arrived}");
        }
        let line = format!(
            "{} | preset {} | {}",
            self.stikk.viewport().line(),
            self.stikk.preset().name(),
            self.stikk.state_line(),
        );
        if line != self.last {
            println!("probe: {line}");
            self.last = line;
            self.changed_at = Instant::now();
        }
        // **Rule 8's own assertion, taken on every message**: nothing may be read before the
        // window has answered for itself.
        if !self.stikk.viewport().confirmed()
            && (self.stikk.app().seen_whole_card() || self.stikk.app().more_above())
        {
            READ_TOO_EARLY.store(true, Ordering::SeqCst);
            println!(
                "probe: something was read before the viewport was confirmed: {}",
                self.stikk.state_line()
            );
        }
        // **The walk to the card** (the C test's own sequence), pressed once per state the program
        // reaches. `next_step` reads the card that is open, so each press waits for prikk's answer
        // to the one before it.
        if self.wanted.is_some() && !self.card_is_here() {
            let state = self.stikk.state_line();
            if state != self.pressed_from
                && self.changed_at.elapsed() >= Self::STILL
                && let Some(message) = next_step(&self.stikk)
            {
                self.pressed_from = state.clone();
                println!("probe: step, from: {state}");
                return Task::done(message);
            }
        }
        // **A refusal the program answered with a banner stops the run.** Without this the walk
        // would press the same keys until the deadline: its first run looped `Enter`, `↓`, `Enter`
        // over a switch to the branch the repository was already on (measured, 2026-12-05).
        if self.wanted.is_some()
            && let Some(banner) = self.stikk.app().banner()
        {
            eprintln!("probe: the program answered the walk with a banner: {banner}");
            BANNER.store(true, Ordering::SeqCst);
            return iced::exit();
        }
        // **The card the C test names, measured where it arrives.** Rule 8's claim is that it comes
        // unread; at 250 % it is also far longer than the window, so an end already in view would
        // mean the run measured a card that fits and not the one it was sent to.
        if self.card_is_here() {
            if !CARD_ARRIVED.swap(true, Ordering::SeqCst) {
                println!("probe: the card arrived: {}", self.stikk.state_line());
                self.card_at = Some(Instant::now());
            }
            // **One settle with the card on screen**, and then the measurement: by now the card's
            // own sensors have reported, so the line below is what the **confirmation** says about
            // itself — `measured Surface(n) at_end false` for a card longer than the window — and
            // `seen false`, which is rule 8's claim about a card nobody has scrolled.
            if self.stikk.viewport().confirmed()
                && self.card_at.is_some_and(|at| at.elapsed() >= self.settle)
            {
                println!(
                    "probe: the card, one settle on: {}",
                    self.stikk.state_line()
                );
                println!(
                    "probe: the viewport is confirmed with the card on screen: {}",
                    self.stikk.viewport().line()
                );
                if self.stikk.app().seen_whole_card() {
                    CARD_ARRIVED_READ.store(true, Ordering::SeqCst);
                }
                CONFIRMED.store(true, Ordering::SeqCst);
                return iced::exit();
            }
        }
        // **The desktop's own answer, where the run is for it** (RFC 085 §6): the window is kept
        // open past the viewport's confirmation until the answer arrives, and the preset it chose
        // and the size this runner gave the window are written beside it. **Waiting for the
        // answer, never for a slice of clock**: the deadline below is the failure, not the
        // measurement.
        if self.appearance
            && !self.watch
            && APPEARANCE_SEEN.load(Ordering::SeqCst)
            && self.stikk.viewport().confirmed()
        {
            // **This branch waited for the confirmation**, so it records it: without this the run
            // ends on the `unconfirmed` arm below and reports 1, which is how the first local run
            // of this mode reported five answered starts as five failures.
            CONFIRMED.store(true, Ordering::SeqCst);
            println!(
                "probe: the desktop answered; drawing {} in a window the runner made {}",
                self.stikk.preset().name(),
                self.stikk.viewport().line()
            );
            return iced::exit();
        }
        if self.wanted.is_none()
            && !self.appearance
            && self.stikk.viewport().confirmed()
            && self.started.elapsed() >= self.settle
        {
            // **The window is asked a second time before the probe believes it.**
            //
            // iced applies the app's own scale factor to the window's viewport when it
            // synchronizes with the program, which is not necessarily before the first answers
            // arrive — measured on GitHub's Windows runner, 2026-11-28: at `--scale 2.5` the
            // first confirmation read 1280 x 720, the size *before* the zoom, and a probe that
            // exited there would have reported a 250 % run it never laid out. So the first
            // confirmation asks again, and only a second one that agrees with a layout in
            // between is the answer. That is also the honest reading of rule 8: a viewport
            // confirmed once by a window that is still settling is not confirmed.
            if !self.asked_again {
                self.asked_again = true;
                println!("probe: confirmed once; asking the window again before believing it");
                return Task::batch([
                    iced::window::latest()
                        .and_then(iced::window::size)
                        .map(Message::WindowSize),
                    iced::window::latest()
                        .and_then(iced::window::scale_factor)
                        .map(Message::ScaleFactor),
                ]);
            }
            // `iced::exit()` does not stop a message already on its way, so the line is written
            // once however many arrive after it.
            if !CONFIRMED.swap(true, Ordering::SeqCst) {
                println!("probe: the viewport is confirmed; the app may report a reading");
            }
            return iced::exit();
        }
        if self.started.elapsed() >= self.deadline {
            if self.watch && APPEARANCE_SEEN.load(Ordering::SeqCst) {
                if self.stikk.viewport().confirmed() {
                    CONFIRMED.store(true, Ordering::SeqCst);
                }
                println!(
                    "probe: the watch is over; it ends drawing {} in a window the runner made {}",
                    self.stikk.preset().name(),
                    self.stikk.viewport().line()
                );
            } else if self.appearance && !APPEARANCE_SEEN.load(Ordering::SeqCst) {
                println!(
                    "probe: the deadline passed and this desktop never answered; it was drawing \
                     {} in a window the runner made {}",
                    self.stikk.preset().name(),
                    self.stikk.viewport().line()
                );
            } else {
                println!(
                    "probe: the deadline passed with the viewport unconfirmed: {}",
                    self.stikk.viewport().line()
                );
            }
            return iced::exit();
        }
        task
    }
}

fn main() -> std::process::ExitCode {
    let mut repo: Option<std::path::PathBuf> = None;
    let mut card: Option<&'static str> = None;
    let mut scale = 1.0_f32;
    let mut seconds = 30_u64;
    let mut settle = 1.5_f32;
    // **Wait for the desktop's own answer** (RFC 085 §6), rather than exiting as soon as the
    // window has reported its viewport.
    let mut appearance = false;
    // **Stay open and keep listening** (RFC 085 §6), for the run that changes a setting while the
    // window is open.
    let mut watch = false;
    let mut arguments = std::env::args().skip(1);
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--scale" => {
                scale = arguments
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(scale);
            }
            "--seconds" => {
                seconds = arguments
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(seconds);
            }
            "--settle" => {
                settle = arguments
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(settle);
            }
            "--appearance" => appearance = true,
            "--watch" => {
                appearance = true;
                watch = true;
            }
            // **A repository that is already there**, for the card that needs one.
            "--repo" => match arguments.next() {
                Some(path) => repo = Some(std::path::PathBuf::from(path)),
                None => {
                    eprintln!("probe: --repo needs a path");
                    return std::process::ExitCode::from(2);
                }
            },
            "--card" => match arguments.next().as_deref() {
                Some("switch-confirmation") => card = Some("Confirm"),
                other => {
                    eprintln!("probe: --card takes switch-confirmation, not {other:?}");
                    return std::process::ExitCode::from(2);
                }
            },
            other => {
                eprintln!("probe: unknown argument {other:?}");
                return std::process::ExitCode::from(2);
            }
        }
    }

    // **A scratch directory, and no repository.** The question is about the window, so nothing
    // here depends on prikk being installed: the program reports its own fault on the screen and
    // the window opens all the same, which is exactly what is being measured.
    //
    // **Unless a repository was named** (`--repo`): a confirmation is prikk's own preview of a
    // write, so the card the C test asks for cannot be reached without one. Nothing is created or
    // removed there; the run reads it and walks to a confirmation it never confirms.
    let scratch = std::env::temp_dir().join(format!("stikk-window-probe-{}", std::process::id()));
    let made_scratch = repo.is_none();
    if made_scratch && let Err(error) = std::fs::create_dir_all(&scratch) {
        eprintln!("probe: could not make a scratch directory: {error}");
        return std::process::ExitCode::from(1);
    }
    let opened = repo.clone().unwrap_or_else(|| scratch.clone());

    // **The card walked to by the catalog's own keys** (`--card`), or the Glossary through the
    // program's own opening script — the card rule 8's sequence needs, opened with no keys sent.
    let wanted = card;
    let settings = Settings {
        scale: Some(scale),
        opening: if card.is_some() || appearance {
            // **An appearance run opens nothing** (RFC 085 §6): what drew before the desktop's
            // answer is the screen the window opens on, and a card opened over it by a scripted
            // key would be what the record showed instead.
            Vec::new()
        } else {
            vec![stikk_core::Key::Help]
        },
        ..Settings::opening(&opened)
    };
    println!(
        "probe: scale {scale}, repository {}, card {:?}, interface font {:?}",
        opened.display(),
        card.unwrap_or("the Glossary"),
        stikk_gui_design::interface_font_name(),
    );

    let deadline = Duration::from_secs(seconds);
    let settle = Duration::from_secs_f32(settle);
    let outcome = iced::application(
        move || {
            Probe::new(
                settings.clone(),
                deadline,
                settle,
                wanted,
                appearance,
                watch,
            )
        },
        Probe::update,
        Probe::view,
    )
    .title(|probe: &Probe| probe.stikk.title())
    .subscription(|probe: &Probe| probe.stikk.subscription())
    .theme(|probe: &Probe| probe.stikk.theme())
    .scale_factor(|probe: &Probe| probe.stikk.scale_factor())
    .default_font(stikk_gui_design::interface_font())
    .window(stikk_gui::window_settings(scale))
    .run();

    if made_scratch {
        let _ = std::fs::remove_dir_all(&scratch);
    }
    match outcome {
        Err(error) => {
            // **A runner that cannot open a window at all says so here**, with iced's own words,
            // and the job reports it rather than retrying.
            eprintln!("probe: the window could not be opened: {error}");
            std::process::ExitCode::from(1)
        }
        // **A cell that does not answer** (RFC 085 §6): the window opened, and this desktop said
        // nothing about its appearance before the deadline. **Its own code**, so the job's table
        // can name it rather than confusing it with a window that never opened — which is the
        // difference between *"this platform reports nothing"* and *"this runner is broken"*.
        Ok(()) if appearance && !APPEARANCE_SEEN.load(Ordering::SeqCst) => {
            eprintln!(
                "probe: this desktop never answered about its appearance before the deadline"
            );
            std::process::ExitCode::from(3)
        }
        Ok(()) if READ_TOO_EARLY.load(Ordering::SeqCst) => {
            eprintln!(
                "probe: a reading was taken before the viewport was confirmed — rule 8's \
                 condition did not hold on this runner"
            );
            std::process::ExitCode::from(1)
        }
        // **The program refused the walk**, in its own words, which are above.
        Ok(()) if BANNER.load(Ordering::SeqCst) => {
            eprintln!("probe: the walk was refused, so nothing was measured");
            std::process::ExitCode::from(1)
        }
        // **The card the C test names never arrived**, so the run has nothing to say about it.
        Ok(()) if card.is_some() && !CARD_ARRIVED.load(Ordering::SeqCst) => {
            eprintln!(
                "probe: the walk did not reach the card: every step waits for the state before it, \
                 and the log above ends at the one that never came"
            );
            std::process::ExitCode::from(1)
        }
        // **It arrived read.** That is rule 8's own failure on this runner: a card the reader has
        // not scrolled, taken as read.
        Ok(()) if CARD_ARRIVED_READ.load(Ordering::SeqCst) => {
            eprintln!(
                "probe: the card arrived already read, which is what rule 8 forbids: nothing may \
                 be taken as read before the reader has seen its end"
            );
            std::process::ExitCode::from(1)
        }
        Ok(()) if CONFIRMED.load(Ordering::SeqCst) => {
            println!("probe: confirmed, and nothing was read before it was");
            std::process::ExitCode::SUCCESS
        }
        Ok(()) => {
            eprintln!("probe: unconfirmed");
            std::process::ExitCode::from(1)
        }
    }
}
