//! See [`super`]: a report is made only for a surface a renderer actually laid out.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use super::*;
use stikk_app::{Direction, Effect, Step, Surface};

/// **No entry is not "at the end"** — it is nothing to report (Handoff C §2.2).
#[test]
fn a_surface_with_no_entry_is_not_reported() {
    let viewports = Viewports::default();
    assert!(
        viewports.reading(Surface::for_test(1)).is_none(),
        "a surface nothing has drawn has nothing to report"
    );
}

/// **Having an entry is not having been drawn** (trap 3).
///
/// `apply` creates an entry for a surface it has only scrolled. In 0.22.0 `reading` answered from
/// whether the entry existed, so a card that had been scrolled but never laid out — or never
/// scrolled and never laid out — was reported as having its end on screen, and the program latched
/// it as read.
#[test]
fn a_surface_only_scrolled_is_not_reported() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(2);
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Row,
    });
    assert_eq!(
        viewports.of(surface).offset(),
        1,
        "the scroll was carried out"
    );
    assert!(
        viewports.reading(surface).is_none(),
        "but nothing has drawn it, so there is nothing to report"
    );
}

/// Asking for a surface's offsets is not drawing it either.
#[test]
fn a_surface_merely_asked_for_is_not_reported() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(3);
    let _ = viewports.of(surface);
    assert!(viewports.reading(surface).is_none());
}

/// **Once a renderer has measured it, it is reported** — and the report is what that renderer found.
#[test]
fn a_surface_a_renderer_measured_is_reported() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(4);
    viewports.of(surface).note_max(9, 10);
    let reading = viewports
        .reading(surface)
        .expect("a measured surface is reported");
    assert_eq!(reading.surface, surface);
    assert!(!reading.more_above, "it is at the top");
    assert!(
        !reading.at_end,
        "and nine rows below the fold, so the end is not on screen"
    );
}

// -------------------------------------------------------------------------------------------
// RFC 082 Handoff B §4 — a page, and the two ends, in the terminal
// -------------------------------------------------------------------------------------------

/// **A page is the visible height less one row** (RFC 082 Handoff B §4), so a line of context
/// stays on screen and nothing is stepped over unread.
///
/// The renderer is the only thing that knows the height, so it is the renderer's number this
/// reads: `note_max(max, viewport)`, as every view calls it.
///
/// **The run that fails it:** a page of the whole visible height. The assertion below is `9` for a
/// ten-row viewport; a page of ten would pass every other test in this file and lose the reader a
/// row on every press.
#[test]
fn a_page_is_the_visible_height_less_one_row() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(10);
    // A hundred rows of text in a viewport of ten: the renderer's own two numbers.
    viewports.of(surface).note_max(90, 10);
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Page,
    });
    assert_eq!(
        viewports.of(surface).offset(),
        9,
        "one page down is nine rows, not ten"
    );
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Page,
    });
    assert_eq!(viewports.of(surface).offset(), 18, "and again");
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Up,
        by: Step::Page,
    });
    assert_eq!(viewports.of(surface).offset(), 9, "back by the same page");
}

/// **A page never steps over the end, and `Home` and `End` reach both of them** (§4).
///
/// `End` sets the offset past the end and the next draw clamps it, which is how a row has always
/// been carried out — so the assertion here is on what the *draw* then reports, not on the raw
/// offset.
///
/// **The run that fails it:** `Step::Edge` down mapped to `scroll.largest_offset()` instead of
/// past it. A draw between the key and the effect would then leave the card one page short of its
/// end, and rule 8's gate would stay shut on a reader who pressed `End`.
///
/// **The draws here are the renderer's own clamp** (`Scroll::fit`), not `note_max` standing in for
/// one: since review v1 §2.1 the report carries what a draw measured, so only a draw can settle
/// it — which is the order the run loop runs in anyway (key, effect, draw, report).
#[test]
fn end_reaches_the_end_and_home_comes_back() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(11);
    // A hundred rows in a ten-row window: the largest offset is 90.
    viewports.of(surface).fit(100, 10);
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Edge,
    });
    assert!(
        viewports.of(surface).offset() >= 90,
        "the offset is at or past the end before the draw: {}",
        viewports.of(surface).offset()
    );
    viewports.of(surface).fit(100, 10);
    let reading = viewports.reading(surface).expect("it has been drawn");
    assert_eq!(
        viewports.of(surface).offset(),
        90,
        "and the draw clamps it to the last row"
    );
    assert!(reading.at_end, "and reports the end on screen");

    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Up,
        by: Step::Edge,
    });
    assert_eq!(viewports.of(surface).offset(), 0, "Home is the first row");
    viewports.of(surface).fit(100, 10);
    let home = viewports.reading(surface).expect("still drawn");
    assert!(!home.more_above, "with nothing above it");
    assert!(!home.at_end, "and the end no longer on screen");
}

/// **A page of a text no renderer has measured is one row** (§4).
///
/// An entry can exist before anything has drawn it — `apply` makes one — and a surface with no
/// measured height has no page. **One row, never zero**: a key that did nothing at all would be
/// the confusion this project exists to prevent, and one row is what `↓` would have done.
///
/// **The run that fails it:** `page()` returning `viewport - 1` with no floor. The offset stays 0,
/// the key does nothing, and nothing in the drawing says why.
#[test]
fn a_page_of_an_undrawn_text_is_one_row() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(12);
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Down,
        by: Step::Page,
    });
    assert_eq!(
        viewports.of(surface).offset(),
        1,
        "a page of an unmeasured surface is one row"
    );
    assert!(
        viewports.reading(surface).is_none(),
        "and it is still not drawn, so there is still nothing to report"
    );
}

/// **A page stops at the last row** (§4): paging down through a short text leaves the offset at
/// the end rather than far past it, so `↑` afterwards is not spent coming back through rows
/// nobody saw.
///
/// **The run that fails it:** the clamp removed. Two pages of nine rows on a text whose max is ten
/// put the offset at 18, and a reader pressing `↑` presses it eight times before the text moves.
#[test]
fn paging_down_stops_at_the_last_row() {
    let mut viewports = Viewports::default();
    let surface = Surface::for_test(13);
    viewports.of(surface).note_max(10, 10);
    for _ in 0..4 {
        viewports.apply(Effect::Scroll {
            surface,
            direction: Direction::Down,
            by: Step::Page,
        });
    }
    assert_eq!(
        viewports.of(surface).offset(),
        10,
        "four pages of a text ten rows deep stop at ten"
    );
    viewports.apply(Effect::Scroll {
        surface,
        direction: Direction::Up,
        by: Step::Page,
    });
    assert_eq!(
        viewports.of(surface).offset(),
        1,
        "so one page up moves the text at once"
    );
}
