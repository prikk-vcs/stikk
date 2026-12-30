//! **Rule 8: the reading contract's front-end half.**
//!
//! RFC 067 Handoff C's four cases, on the desktop's own report, and the condition that makes the
//! desktop's half different from the terminal's: **nothing is reported until the viewport is
//! confirmed from the window.**

#![allow(clippy::unwrap_used, clippy::expect_used)]

use iced::Size;
use stikk_app::{Reading, Surface};
use stikk_gui_design::Preset;

use super::{Report, Viewport};
use crate::harness::{self, Screen};

/// The size [`confirmed`]'s viewport was laid out against -- what a drawing of that frame carries
/// (RFC 087 F13).
fn at_confirmed() -> Option<Size> {
    confirmed().laid_out
}

/// A viewport that has heard from the window and agrees with what was laid out.
fn confirmed() -> Viewport {
    Viewport {
        window: Some(Size::new(1280.0, 720.0)),
        scale: Some(1.0),
        laid_out: Some(Size::new(1280.0, 720.0)),
        app_scale: 1.0,
    }
}

/// **Confirmed needs all three facts, and the two sizes must agree.**
#[test]
fn a_viewport_is_confirmed_only_when_the_window_has_answered() {
    assert!(confirmed().confirmed());
    assert!(
        !Viewport::new(1.0).confirmed(),
        "a viewport that knows nothing is not confirmed"
    );
    for missing in [
        Viewport {
            window: None,
            ..confirmed()
        },
        Viewport {
            scale: None,
            ..confirmed()
        },
        Viewport {
            laid_out: None,
            ..confirmed()
        },
    ] {
        assert!(!missing.confirmed(), "{missing:?}");
    }
    // **The size the app laid out against must be the size the window says it has.**
    let disagreeing = Viewport {
        laid_out: Some(Size::new(1280.0, 600.0)),
        ..confirmed()
    };
    assert!(
        !disagreeing.confirmed(),
        "a layout against a different size is not this window's"
    );
    // A sub-pixel difference is not a disagreement about which window this is.
    let rounded = Viewport {
        laid_out: Some(Size::new(1279.6, 720.4)),
        ..confirmed()
    };
    assert!(rounded.confirmed());
}

/// The physical size is derived from both scales, and the line names every number.
#[test]
fn the_physical_size_is_the_logical_size_times_both_scales() {
    let viewport = Viewport {
        scale: Some(2.0),
        app_scale: 1.5,
        ..confirmed()
    };
    let physical = viewport.physical().unwrap();
    assert_eq!(physical.width, 1280.0 * 2.0 * 1.5);
    let line = viewport.line();
    for wanted in [
        "window 1280x720",
        "scale 2",
        "app_scale 1.5",
        "confirmed true",
    ] {
        assert!(line.contains(wanted), "{line:?} names {wanted:?}");
    }
}

/// **Nothing is reported until the viewport is confirmed** — and nothing is remembered either.
#[test]
fn a_report_before_the_window_has_answered_is_refused() {
    let mut report = Report::default();
    let surface = Surface::for_test(1);
    let unconfirmed = Viewport::new(1.0);
    assert!(
        report
            .measure(
                &unconfirmed,
                surface,
                at_confirmed(),
                Some(true),
                Some(false)
            )
            .is_none(),
        "the end was in view and the window had not answered: nothing is reported"
    );
    assert!(
        report.measured().is_none(),
        "and nothing is kept, so it cannot be reported one message later"
    );
    // Once the window has answered, the same measurement is reported.
    let reading = report
        .measure(
            &confirmed(),
            surface,
            at_confirmed(),
            Some(true),
            Some(false),
        )
        .expect("a confirmed viewport reports");
    assert_eq!(reading.surface, surface);
    assert!(reading.at_end);
}

/// **A reading of a layout the window did not confirm is refused** (RFC 087 F13).
///
/// The viewport is confirmed here, which is exactly the case the first condition cannot catch: the
/// `LaidOut` message is the first of a draw, so a sensor's message from that same draw is measured
/// against a viewport that has just become confirmed, while what it measured was laid out before
/// that size was known. On Snora 0.77 that was a commit card laid out 3 537.8 px tall inside a
/// 514 x 3 537.8 viewport, reporting its end visible on frame 1.
#[test]
fn a_reading_measured_against_another_layout_is_refused() {
    let mut report = Report::default();
    let surface = Surface::for_test(1);
    // The card was laid out at its content's full height, as Snora 0.77's dialog lays one out.
    assert!(
        report
            .measure(
                &confirmed(),
                surface,
                Some(Size::new(514.0, 3537.8)),
                Some(true),
                Some(false),
            )
            .is_none(),
        "the viewport is confirmed and the card is not of it: nothing is reported"
    );
    assert!(
        report.measured().is_none(),
        "and nothing is kept, so it cannot be reported one message later"
    );
    // **A drawing that names no size at all** -- the view had none when it built the card.
    assert!(
        report
            .measure(&confirmed(), surface, None, Some(true), Some(false))
            .is_none(),
        "a reading that names no layout names nothing to believe"
    );
    // **Within a pixel is the same layout**, as `confirmed()` itself holds: the two numbers travel
    // different paths.
    let rounded = report
        .measure(
            &confirmed(),
            surface,
            Some(Size::new(1279.6, 720.4)),
            Some(true),
            Some(false),
        )
        .expect("a sub-pixel difference is not another layout");
    assert!(rounded.at_end);
}

/// **Each half of a measurement is remembered without claiming the other.**
#[test]
fn a_scroll_claims_nothing_about_the_end_and_a_sensor_nothing_about_the_top() {
    let mut report = Report::default();
    let surface = Surface::for_test(1);
    let first = report
        .measure(&confirmed(), surface, at_confirmed(), Some(true), None)
        .unwrap();
    assert!(first.at_end && !first.more_above);
    let second = report
        .measure(&confirmed(), surface, at_confirmed(), None, Some(true))
        .unwrap();
    assert!(
        second.at_end && second.more_above,
        "the end is still in view, and now something is above it"
    );
    // A different surface starts from nothing, so a closed card's reading cannot leak into it.
    let other = report
        .measure(
            &confirmed(),
            Surface::for_test(2),
            at_confirmed(),
            None,
            Some(true),
        )
        .unwrap();
    assert!(!other.at_end, "a new surface has not been read");
}

/// **The whole app, with the window withheld:** a card drawn to its end stays unread.
///
/// This is rule 8's own failing case, both halves in one test: with the window's facts withheld the
/// card is never latched however it is drawn, and the same reading offered to the program directly
/// — *"the prototype's report, which reports at once"* — latches it. So the condition is what
/// refuses, and not an accident of the harness.
#[test]
fn a_card_drawn_to_its_end_is_unread_until_the_window_has_answered() {
    let settings = harness::drawing(Preset::LightAaa);
    // Tall enough that the Glossary's own end is laid out.
    let size = Size::new(1280.0, 8000.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.press(stikk_core::Key::Help);
    screen.draw();
    assert!(
        screen.stikk().app().top_overlay().is_some(),
        "the Glossary is open"
    );
    assert!(
        !screen.stikk().viewport().confirmed(),
        "the window has answered nothing yet: {}",
        screen.stikk().viewport().line()
    );
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "nothing was reported, so the program's latch is closed — which is the safe failure"
    );

    // **The same reading, offered the way a front end with no condition would offer it.**
    let surface = screen.stikk().app().top_card().map(|(_, s)| s).unwrap();
    screen
        .stikk_mut()
        .report_reading_without_the_condition(Reading {
            surface,
            more_above: false,
            at_end: true,
        });
    assert!(
        screen.stikk().app().seen_whole_card(),
        "a report that skips the condition latches at once, which is what the condition prevents"
    );
}

/// **And once the window has answered, a card drawn to its end is read.**
#[test]
fn a_card_drawn_to_its_end_is_read_once_the_window_has_answered() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = Size::new(1280.0, 8000.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    screen.draw();
    assert!(screen.stikk().viewport().confirmed());
    assert!(
        screen.stikk().app().at_end(),
        "the whole card was laid out, and the drawing said so: {}",
        screen.stikk().state_line()
    );
    assert!(screen.stikk().app().seen_whole_card());
}

/// **And on a viewport too short for it, the same card is unread.**
///
/// The pair is the gate: the only difference between the two runs is how much of the card a real
/// layout put on screen.
#[test]
fn a_card_taller_than_the_window_is_unread() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    screen.draw();
    assert!(screen.stikk().viewport().confirmed());
    assert!(
        !screen.stikk().app().at_end(),
        "the Glossary is longer than the window: {}",
        screen.stikk().state_line()
    );
    assert!(!screen.stikk().app().seen_whole_card());
}

/// **A card is not read by a window that has changed size under it** (RFC 087 F13, review v2 §2).
///
/// The card is open and longer than the window; the window is then made smaller while it is open.
/// Snora 0.77's dialog lays its content out at full height and scrolls it, so the frame in which
/// the new size arrives holds a card laid out against the **old** one -- and the sensor on its last
/// line is inside that layout's own viewport. A reading of that frame would say the reader had
/// reached the end of a card that had just become longer than what they can see.
///
/// **What makes it safe is the size the reading carries**, not the order the messages arrive in:
/// a reading measured against any layout but the confirmed one is dropped.
#[test]
fn a_card_is_unread_while_the_window_is_changing_size_under_it() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = Size::new(1280.0, 720.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    screen.draw();
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "the Glossary is longer than this window: {}",
        screen.stikk().state_line()
    );

    // **Smaller, while the card is open** -- and smaller again, because one resize is one frame
    // and the defect this guards is a frame's worth of disagreement.
    for height in [520.0, 360.0, 300.0] {
        let smaller = Size::new(1280.0, height);
        screen.resized(smaller);
        assert!(
            screen.stikk().viewport().confirmed(),
            "the window answered the resize: {}",
            screen.stikk().viewport().line()
        );
        assert!(
            !screen.stikk().app().seen_whole_card(),
            "a card that just became longer than the window is not read at {height}: {}",
            screen.stikk().state_line()
        );
        assert!(
            !screen.stikk().app().at_end(),
            "and its end is not in view at {height}: {}",
            screen.stikk().state_line()
        );
    }

    // **And the guard is not vacuous**: made tall enough to hold the whole card, the same card is
    // read -- on the frame whose layout the window has answered for, and not before.
    screen.resized(Size::new(1280.0, 8000.0));
    assert!(
        screen.stikk().app().at_end(),
        "the window now holds the whole card: {}",
        screen.stikk().state_line()
    );
    assert!(screen.stikk().app().seen_whole_card());
    println!(
        "F13: the card stayed unread through three resizes and was read once the window held it: \
         {}",
        screen.stikk().state_line()
    );
}

/// **A card that fits is read on the frame the window has answered for -- in the tree a window
/// keeps** (RFC 087 F13, review v2 §2's second half).
///
/// **Why this is not the same case as the one above.** A [`Screen`] builds a fresh widget tree for
/// every drawing, so every sensor pops in afresh and the key it is given changes nothing there.
/// A window keeps one tree: iced's sensor publishes `on_show` once and again only after it hides
/// **or its key changes** (`iced_widget-0.14.2/src/sensor.rs:200`-`:204`). So a card whose end is
/// in view reports itself exactly once -- on the frame where the window has not answered yet, which
/// is the frame a reading is refused from -- and the key is the whole of what asks the sensor to
/// speak a second time.
///
/// Measured without it: `a card that fits is never read at all`, on the first run of the revert
/// case this guard exists for.
#[test]
fn a_card_that_fits_is_read_on_the_frame_after_the_window_answered() {
    let settings = harness::drawing(Preset::LightAaa);
    // **A card that is open on the very first frame**, which is the frame this is about: a card
    // opened by a later key is already laid out against a size the window has answered for, and
    // its reading is kept at once. Tall enough that this short card's end is laid out.
    let size = Size::new(1280.0, 8000.0);
    let mut reader = harness::Reader::open(harness::on_a_ref_write_result(), &settings, size);
    assert!(
        reader.stikk().app().top_overlay().is_some(),
        "the card is open from the first frame"
    );
    assert!(
        reader.stikk().viewport().confirmed(),
        "and the window has answered: {}",
        reader.stikk().viewport().line()
    );
    // **The frame that opened it measured the card before its size was known**, so its reading was
    // refused -- and nothing was kept from it.
    assert!(
        !reader.stikk().app().seen_whole_card(),
        "the opening frame's reading is refused: {}",
        reader.stikk().state_line()
    );

    // **The next frame**, with the card laid out against the size the window answered for. The
    // sensor speaks again because its key changed with that size, and this reading is of the
    // layout a reader is looking at.
    reader.draw();
    assert!(
        reader.stikk().app().at_end(),
        "the whole card is on screen and the drawing said so: {}",
        reader.stikk().state_line()
    );
    assert!(
        reader.stikk().app().seen_whole_card(),
        "so the card is read: {}",
        reader.stikk().state_line()
    );
    println!(
        "F13: the kept tree reported the card on the frame after the window answered: {}",
        reader.stikk().state_line()
    );
}

/// **`more_above` after a resize, in the tree the reader has been scrolling** (review v2 §2).
///
/// A fresh drawing reads every offset as zero, so a rule about what a scroll left above the fold
/// can only be measured in the kept tree. The card is scrolled, the window is then resized under
/// it, and the next frame's reading is measured against the layout the window answered for.
#[test]
fn what_is_above_the_fold_is_right_on_the_frame_after_a_resize() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut reader = harness::Reader::open(harness::on_orientation(), &settings, size);
    reader.press(stikk_core::Key::Help);
    reader.draw();
    assert!(
        !reader.stikk().app().more_above(),
        "nothing is above the fold before a scroll: {}",
        reader.stikk().state_line()
    );

    // **Scrolled with the wheel**, which is the one way an offset is really moved here.
    let _ = reader.wheel(-6.0);
    let scrolled = reader
        .survey()
        .scroll_area(crate::CARD_SCROLL)
        .map(|box_| box_.offset.y)
        .expect("the card's own scroll area");
    assert!(
        scrolled > 1.0,
        "the wheel moved the card's own area: {scrolled:.1} px"
    );
    assert!(
        reader.stikk().app().more_above(),
        "and the window said so: {}",
        reader.stikk().state_line()
    );

    // **Resized while scrolled.** What is above the fold is still above it, and the claim is made
    // of the layout the window has answered for.
    let smaller = Size::new(size.width, size.height - 120.0);
    reader.window_says(smaller, 1.0);
    let after = reader
        .survey()
        .scroll_area(crate::CARD_SCROLL)
        .map(|box_| box_.offset.y)
        .expect("the card's own scroll area");
    assert!(
        reader.stikk().viewport().confirmed(),
        "the window answered the new size: {}",
        reader.stikk().viewport().line()
    );
    assert!(
        reader.stikk().app().more_above(),
        "the card is still scrolled, so there is still something above the fold \
         (offset {after:.1} px): {}",
        reader.stikk().state_line()
    );
    assert!(
        !reader.stikk().app().seen_whole_card(),
        "and a smaller window has not read it: {}",
        reader.stikk().state_line()
    );
    println!(
        "F13: scrolled {scrolled:.1} px, resized to {}x{}, offset {after:.1} px, and the window \
         still says {}",
        smaller.width,
        smaller.height,
        reader.stikk().state_line()
    );
}

/// **A surface that was never drawn reports nothing** (RFC 067 Handoff C's second case).
#[test]
fn a_card_that_was_never_drawn_reports_nothing() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    // A card put on the stack without a draw: the program has a surface, and the drawing has
    // measured nothing for it.
    screen
        .stikk_mut()
        .push_card_for_test(stikk_app::Overlay::Glossary);
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "no report means not read, which is the safe failure"
    );
    assert!(
        !screen.stikk().app().more_above(),
        "and nothing is claimed about the top either"
    );
    // **`at_end` is deliberately the other way round in the program**: *"no report means at the
    // end"*, because that is what an undrawn card meant when the renderer owned the offsets
    // (`App::at_end`'s own documentation). It is `seen_whole_card` that gates a confirmation, and
    // it is the one that fails safe — which is why rule 8 is written about the latch and not about
    // the offsets.
    assert!(screen.stikk().app().at_end());
}

/// **A card that replaces a read one starts unread** (RFC 067 Handoff C's first case).
///
/// Every card that reaches the top has a surface no earlier card had, so a reading reported for the
/// one before it cannot be read as this one's.
#[test]
fn a_card_replacing_a_read_card_starts_unread() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = Size::new(1280.0, 8000.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    screen.draw();
    assert!(
        screen.stikk().app().seen_whole_card(),
        "the first card is read"
    );
    let first = screen.stikk().app().top_card().map(|(_, s)| s).unwrap();

    screen
        .stikk_mut()
        .push_card_for_test(stikk_app::Overlay::Loading {
            what: "refs",
            seq: 1,
        });
    let second = screen.stikk().app().top_card().map(|(_, s)| s).unwrap();
    assert_ne!(first, second, "the new card has a surface of its own");
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "and it starts unread, however well the card under it was read"
    );
}

/// **A reading for a surface that is no longer current is ignored** (the third and fourth cases:
/// a card replaced below the top keeps the top's reading, and the two latches agree through a
/// swap).
#[test]
fn a_late_reading_for_a_closed_card_is_ignored() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_orientation(), &settings, size);
    screen.window_says(size, 1.0);
    screen.press(stikk_core::Key::Help);
    let closed = screen.stikk().app().top_card().map(|(_, s)| s).unwrap();
    screen.key(harness::named(iced::keyboard::key::Named::Escape));
    assert!(screen.stikk().app().top_overlay().is_none());

    screen
        .stikk_mut()
        .push_card_for_test(stikk_app::Overlay::Glossary);
    let current = screen.stikk().app().top_card().map(|(_, s)| s).unwrap();
    assert_ne!(closed, current);

    // The sensor of the card that closed fires late, naming its own surface.
    screen.stikk_mut().offer_reading(Reading {
        surface: closed,
        more_above: false,
        at_end: true,
    });
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "the card on top was not read by a report that names a surface that has gone: {}",
        screen.stikk().state_line()
    );
    assert!(
        !screen.stikk().app().more_above(),
        "and nothing of the closed card's position leaked into it: {}",
        screen.stikk().state_line()
    );
}

/// **Rule 8's four cases on a card that is not the Glossary** (Handoff D §3.4).
///
/// The Glossary was the only card Handoff A had that is longer than the window; the session's
/// refusals is the second, and a reader has as much reason to be told they have not reached the
/// end of it.
#[test]
fn a_long_refusals_card_is_unread_until_its_end_is_in_view() {
    let settings = harness::drawing(Preset::LightAaa);
    let size = harness::logical(harness::WINDOW, 1.0);
    let mut screen = Screen::open(harness::on_many_refusals(), &settings, size);
    screen.window_says(size, 1.0);
    screen.draw();

    // ① the viewport is answered, so a reading may be believed at all.
    assert!(screen.stikk().viewport().confirmed());
    // ② the card is longer than the window, so its end is not in view…
    assert!(
        !screen.stikk().app().at_end(),
        "a dozen refusals do not fit: {}",
        screen.stikk().state_line()
    );
    // ③ …and nothing has been read.
    assert!(!screen.stikk().app().seen_whole_card());
    // ④ nothing is claimed about the top either, until a scroll says so.
    assert!(!screen.stikk().app().more_above());

    // **And `↓` does not reach the end of this card**, which the Glossary's own reading sequence
    // does. The difference is the cursor: a card with one spends `↓` on moving the selection
    // (`App`'s own `scrolls` flag is false for it), so the card itself never scrolls and its last
    // rows stay below the fold however long a reader holds the key.
    //
    // **Recorded here rather than fixed** (Handoff D's request, *what was not done*): keeping a
    // moving cursor in view wants the row's laid-out position, which is a measurement this level
    // has and the program does not — and inventing an offset from a row count would be a guess
    // drawn as a fact. The terminal has no such gap: its panel scrolls to the cursor because the
    // renderer owns both.
    for _ in 0..40 {
        screen.key(harness::named(iced::keyboard::key::Named::ArrowDown));
    }
    assert!(
        !screen.stikk().app().seen_whole_card(),
        "this is the gap, asserted so it cannot close unnoticed: {}",
        screen.stikk().state_line()
    );
    assert!(
        !screen.stikk().app().at_end(),
        "and the end is still below the fold"
    );
}
