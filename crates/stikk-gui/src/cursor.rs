//! **Keeping a card's cursor where a reader can see it** (rule 6, RFC 070 Handoff D's review C2).
//!
//! A card a reader chooses from — the action list, the palette, the ref picker — holds a cursor,
//! and the list can be longer than the card. Moving a cursor below the fold without moving the
//! card leaves a reader working a selection they cannot see, which is the card's main use.
//!
//! **The program keeps no offset,** and should not: how much of a list is drawn at once is the
//! front end's own business, and the terminal answers it by drawing a slice. The window answers
//! it by scrolling, and the number it has to scroll by is a *measurement* — the row's laid-out
//! bounds and the scrollable's own — not a count of rows times a guessed row height.
//!
//! So this module asks the running window, through one widget operation
//! (`KeepRowInView`, private to this module) that reads both and chains into iced's own
//! `scroll_to`:
//!
//! - iced's `button` reports `container(None, bounds)` and never its own id
//!   (`iced_widget-0.14.2/src/button.rs:264`), so the cursor's row is wrapped in a container that
//!   carries [`crate::CARD_ROW_BOX`]; a container reports the id it was given
//!   (`container.rs:287`).
//! - a scrollable reports its viewport, its content and its translation
//!   (`scrollable.rs:554-560`), and passes its children the **untranslated** layout, so a row's
//!   bounds are in the content's own coordinates and [`offset_for`] is plain arithmetic.
//! - `Outcome::Chain` is performed by the runtime and by the test emulator
//!   (`iced_test-0.14.0/src/emulator.rs:195-205`), so the measurement and the scroll are one
//!   operation and the window needs no extra message, no extra state, and no second frame.

use iced::advanced::widget::{Id, Operation, operation};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{Rectangle, Vector};

use crate::Message;

/// **What the window measured, and where it put the card** (review C2).
///
/// The operation answers this as a message, so the state log records every follow and a
/// measurement can read the real numbers from a real layout — which no picture can do without
/// depending on how a runner rasterises a one-pixel border.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    /// The cursor's row, in the content's own coordinates.
    pub row: Rectangle,
    /// What the reader sees of the content.
    pub viewport: Rectangle,
    /// The content the row is laid out in, which is what the row's own position is relative to.
    pub content: Rectangle,
    /// Where the card stands now — after the scroll, where there was one.
    pub offset: AbsoluteOffset,
}

impl Follow {
    /// **Whether the row is wholly inside the viewport**, which is the whole point of the
    /// exercise.
    #[must_use]
    pub fn row_is_in_view(&self) -> bool {
        let top = self.row.y - self.content.y;
        top >= self.offset.y - 0.5
            && top + self.row.height <= self.offset.y + self.viewport.height + 0.5
    }
}

/// **Where the scrollable has to stand for the row to be wholly inside it**, or `None` when it
/// already is.
///
/// `row` is in the content's coordinates, as a scrollable's children are laid out
/// (`iced_widget-0.14.2/src/scrollable.rs:549`); `viewport` is what the reader sees of it, and
/// `translation` where it stands now.
///
/// A row taller than the viewport cannot be wholly inside it: its top wins, because a row is read
/// from its top.
#[must_use]
pub fn offset_for(
    row: Rectangle,
    viewport: Rectangle,
    content: Rectangle,
    translation: Vector,
) -> Option<AbsoluteOffset> {
    let top = row.y - content.y;
    let bottom = top + row.height;
    let seen_top = translation.y;
    let seen_bottom = seen_top + viewport.height;
    // **A row taller than the card shows its top**, because a row is read from its top. Without
    // this, the arm below would bring its *bottom* into view and cut the beginning of it off —
    // which the unit test caught on the first run.
    let y = if top < seen_top || row.height > viewport.height {
        top
    } else if bottom > seen_bottom {
        bottom - viewport.height
    } else {
        return None;
    };
    Some(AbsoluteOffset {
        x: translation.x,
        y: y.max(0.0),
    })
}

/// The operation: measure the row and the scrollable, then chain into the scroll that puts one
/// inside the other.
struct KeepRowInView {
    row: Id,
    scrolling: Id,
    row_bounds: Option<Rectangle>,
    frame: Option<(Rectangle, Rectangle, Vector)>,
}

impl Operation<Message> for KeepRowInView {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
        if id == Some(&self.row) {
            self.row_bounds = Some(bounds);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.scrolling) {
            self.frame = Some((bounds, content_bounds, translation));
        }
    }

    fn finish(&self) -> operation::Outcome<Message> {
        let (Some(row), Some((viewport, content, translation))) = (self.row_bounds, self.frame)
        else {
            // No cursor row drawn, or no scrollable: a card with no cursor, or one that fits.
            return operation::Outcome::None;
        };
        match offset_for(row, viewport, content, translation) {
            // **The scroll and the report are one step**, so what the window says it did is what
            // it did: the same operation moves the card and answers the numbers it moved it by.
            Some(offset) => operation::Outcome::Chain(Box::new(ScrollAndSay {
                target: self.scrolling.clone(),
                said: Follow {
                    row,
                    viewport,
                    content,
                    offset,
                },
            })),
            // Already inside: nothing to do, and the window says so with the card where it is.
            None => operation::Outcome::Some(Message::CardFollowedCursor(Follow {
                row,
                viewport,
                content,
                offset: AbsoluteOffset {
                    x: translation.x,
                    y: translation.y,
                },
            })),
        }
    }
}

/// The chained half: scroll the card, and say what was measured and where it was put.
struct ScrollAndSay {
    target: Id,
    said: Follow,
}

impl Operation<Message> for ScrollAndSay {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        _translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.target) {
            state.scroll_to(AbsoluteOffset {
                x: Some(self.said.offset.x),
                y: Some(self.said.offset.y),
            });
        }
    }

    fn finish(&self) -> operation::Outcome<Message> {
        debug_assert!(
            self.said.row_is_in_view(),
            "the offset this operation just scrolled to does not hold the row it measured"
        );
        operation::Outcome::Some(Message::CardFollowedCursor(self.said))
    }
}

/// **Where a page key or an end key left the card** (RFC 082 Handoff B §4).
///
/// Answered as a message, for [`Follow`]'s reason: the state log then records every page a reader
/// turns, and a measurement reads the numbers from the layout that moved the card rather than
/// inferring them from pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// What the reader sees of the content.
    pub viewport: Rectangle,
    /// The whole content the card holds.
    pub content: Rectangle,
    /// Where the card stood when the key was pressed.
    pub was: AbsoluteOffset,
    /// Where it stands after it — **iced’s own clamp, read back from the card** by a second
    /// operation pass, not computed here from what the move asked for (review v1 §2.3; the
    /// request's §7.2b for why).
    ///
    /// (That pass is `ReadTheCardBack`, named rather than linked: it is private to this module,
    /// and this field's documentation is public. Gate 5 is what says so.)
    pub offset: AbsoluteOffset,
}

impl Moved {
    /// **The furthest this card can be scrolled**: its content, less what shows at once.
    #[must_use]
    pub fn furthest(&self) -> f32 {
        (self.content.height - self.viewport.height).max(0.0)
    }

    /// **Whether the card now stands at its end** — the question rule 8’s gate turns on, and what
    /// `End` is for. Half a pixel of tolerance, as [`crate::card`]’s own end sensor allows one.
    #[must_use]
    pub fn at_the_end(&self) -> bool {
        self.offset.y + 0.5 >= self.furthest()
    }

    /// Whether it now stands at its start — what `Home` is for.
    #[must_use]
    pub fn at_the_start(&self) -> bool {
        self.offset.y <= 0.5
    }

    /// How far this press actually moved it, in pixels.
    #[must_use]
    pub fn by(&self) -> f32 {
        self.offset.y - self.was.y
    }
}

/// **How far one press of a page key moves a card** (§4): what the reader sees, less one line, so
/// a line of context stays on screen and nothing is stepped over unread.
///
/// **Never less than a line.** A card shorter than one line of text would otherwise page by zero
/// or by a negative number, which is a key that does nothing or one that goes the wrong way.
#[must_use]
pub fn a_page(viewport_height: f32, line_height: f32) -> f32 {
    (viewport_height - line_height).max(line_height)
}

/// Which of the two keys this is, and which way.
#[derive(Debug, Clone, Copy)]
enum Through {
    /// A page of it (`Page Up`, `Page Down`).
    Page(stikk_app::Direction),
    /// All of it (`Home`, `End`).
    Edge(stikk_app::Direction),
}

/// The operation: move the scrollable, and remember what it was before the move.
///
/// **Two passes, like [`KeepRowInView`] and in the other order** (review v1 §2.3 corrected this
/// comment, which claimed one): that one measures and then scrolls, and this one scrolls and then
/// reads the card back through [`ReadTheCardBack`]. The first version of it did report from *"the
/// very layout that it moved"*, and that was the defect §7.2b of the request records: the offset
/// this pass is handed is the one from **before** its own move, so an answer built here is an
/// answer about where the card was asked to go.
///
/// **iced’s own two calls do the moving.** `snap_to(RelativeOffset::END)` is what *the end* means
/// to iced, and `scroll_by` applies iced’s own clamp to a page; neither is reimplemented here, so
/// neither can drift from what every other scrollable in the app does.
struct MoveTheCard {
    target: Id,
    through: Through,
    line_height: f32,
    /// What the card was, and what was asked of it — **not where it ended up**, which only a
    /// second pass can say. [`ReadTheCardBack`] says it.
    moved: Option<(Rectangle, Rectangle, AbsoluteOffset)>,
}

impl Operation<Message> for MoveTheCard {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn operation::Scrollable,
    ) {
        if id != Some(&self.target) {
            return;
        }
        let was = AbsoluteOffset {
            x: translation.x,
            y: translation.y,
        };
        match self.through {
            Through::Page(direction) => {
                let page = a_page(bounds.height, self.line_height);
                let by = match direction {
                    stikk_app::Direction::Up => -page,
                    stikk_app::Direction::Down => page,
                };
                state.scroll_by(AbsoluteOffset { x: 0.0, y: by }, bounds, content_bounds);
            }
            Through::Edge(direction) => {
                let relative = match direction {
                    stikk_app::Direction::Up => iced::widget::scrollable::RelativeOffset::START,
                    stikk_app::Direction::Down => iced::widget::scrollable::RelativeOffset::END,
                };
                state.snap_to(relative.into());
            }
        }
        self.moved = Some((bounds, content_bounds, was));
    }

    fn finish(&self) -> operation::Outcome<Message> {
        match self.moved {
            // **Nothing to say where there was no such scrollable**: a card that fits, or a screen
            // whose body is not the one named. The reader sees no change, and the log gets no
            // claim that one happened.
            None => operation::Outcome::None,
            // **A second pass reads the card back**, rather than this one reporting what it asked
            // for. The two are not the same thing, and a measurement must be the second: iced
            // clamps a page, and `snap_to` is iced's idea of an end, not this module's.
            Some((viewport, content, was)) => {
                operation::Outcome::Chain(Box::new(ReadTheCardBack {
                    target: self.target.clone(),
                    viewport,
                    content,
                    was,
                    offset: None,
                }))
            }
        }
    }
}

/// **Where the card actually is, after the move** (§4) — the second pass of
/// [`MoveTheCard`], and the one that answers.
///
/// **Why a pass of its own.** `operation::Scrollable` can move a scrollable and cannot ask it
/// where it is: the offset this pass is handed is the one the move produced. The first version of
/// this computed the answer instead — zero for `Home`, *content less viewport* for `End` — and
/// `fails-without.sh` proved what that was worth: with iced's two `RelativeOffset`s swapped, so
/// that `End` snapped to the start, **the report still said *at its end*** and the matrix run
/// stayed green. A report that cannot be wrong cannot be evidence, and the state log would have
/// printed that claim to a reader whose card had gone the other way.
struct ReadTheCardBack {
    target: Id,
    viewport: Rectangle,
    content: Rectangle,
    was: AbsoluteOffset,
    offset: Option<AbsoluteOffset>,
}

impl Operation<Message> for ReadTheCardBack {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Message>)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        id: Option<&Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn operation::Scrollable,
    ) {
        if id == Some(&self.target) {
            self.offset = Some(AbsoluteOffset {
                x: translation.x,
                y: translation.y,
            });
        }
    }

    fn finish(&self) -> operation::Outcome<Message> {
        match self.offset {
            None => operation::Outcome::None,
            Some(offset) => operation::Outcome::Some(Message::CardMoved(Moved {
                viewport: self.viewport,
                content: self.content,
                was: self.was,
                offset,
            })),
        }
    }
}

/// **The task for one press of a page key or an end key** (§4).
///
/// `line_height` is the app’s own line height at the current zoom, which is what a page is
/// measured in — the same number `↓` moves by.
pub fn move_through(
    scrolling: &'static str,
    direction: stikk_app::Direction,
    by: stikk_app::Step,
    line_height: f32,
) -> iced::Task<Message> {
    let through = match by {
        stikk_app::Step::Page => Through::Page(direction),
        stikk_app::Step::Edge => Through::Edge(direction),
        // **A row is iced’s plain `scroll_by`**, as it has been since RFC 070 Handoff B: it needs
        // no measurement, and reporting one on every arrow press would fill the state log with a
        // line per row.
        stikk_app::Step::Row => return iced::Task::none(),
    };
    iced::advanced::widget::operate(MoveTheCard {
        target: Id::new(scrolling),
        through,
        line_height,
        moved: None,
    })
}

/// **The task to run after a cursor moves**: nothing a reader can see, unless the row they are on
/// is outside the card.
pub fn keep_in_view(row: &'static str, scrolling: &'static str) -> iced::Task<Message> {
    iced::advanced::widget::operate(KeepRowInView {
        row: Id::new(row),
        scrolling: Id::new(scrolling),
        row_bounds: None,
        frame: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A card's list, 24 rows of 30 px, in a viewport 120 px tall standing at the top.
    fn card(translation: f32) -> (Rectangle, Rectangle, Vector) {
        (
            Rectangle {
                x: 0.0,
                y: 100.0,
                width: 500.0,
                height: 120.0,
            },
            Rectangle {
                x: 0.0,
                y: 100.0,
                width: 500.0,
                height: 720.0,
            },
            Vector::new(0.0, translation),
        )
    }

    fn row(index: usize) -> Rectangle {
        Rectangle {
            x: 0.0,
            y: 100.0 + 30.0 * index as f32,
            width: 500.0,
            height: 30.0,
        }
    }

    #[test]
    fn a_row_already_inside_the_card_moves_nothing() {
        let (viewport, content, translation) = card(0.0);
        for index in 0..4 {
            assert_eq!(
                offset_for(row(index), viewport, content, translation),
                None,
                "row {index} is inside the first 120 px and needs no scroll"
            );
        }
    }

    #[test]
    fn a_row_below_the_fold_brings_its_bottom_to_the_bottom() {
        let (viewport, content, translation) = card(0.0);
        // Row 4 begins at 120 and ends at 150: the card has to stand 30 lower.
        assert_eq!(
            offset_for(row(4), viewport, content, translation),
            Some(AbsoluteOffset { x: 0.0, y: 30.0 })
        );
        // The last of 24 rows ends at 720: the card stands at 600, its own end.
        assert_eq!(
            offset_for(row(23), viewport, content, translation),
            Some(AbsoluteOffset { x: 0.0, y: 600.0 })
        );
    }

    #[test]
    fn a_row_above_the_fold_brings_its_top_to_the_top() {
        let (viewport, content, translation) = card(300.0);
        assert_eq!(
            offset_for(row(0), viewport, content, translation),
            Some(AbsoluteOffset { x: 0.0, y: 0.0 })
        );
        assert_eq!(
            offset_for(row(9), viewport, content, translation),
            Some(AbsoluteOffset { x: 0.0, y: 270.0 })
        );
    }

    #[test]
    fn a_row_taller_than_the_card_shows_its_top() {
        let (viewport, content, translation) = card(0.0);
        let tall = Rectangle {
            x: 0.0,
            y: 400.0,
            width: 500.0,
            height: 300.0,
        };
        // Its bottom cannot be reached without losing its top, so the top is what is shown:
        // the row begins 300 px into the content.
        assert_eq!(
            offset_for(tall, viewport, content, translation),
            Some(AbsoluteOffset { x: 0.0, y: 300.0 })
        );
    }

    /// **The offset is never negative**, which would be a scroll above the content's own start.
    #[test]
    fn the_card_never_stands_above_its_own_start() {
        let (viewport, content, translation) = card(0.0);
        let before_the_start = Rectangle {
            x: 0.0,
            y: 40.0,
            width: 500.0,
            height: 30.0,
        };
        assert_eq!(
            offset_for(before_the_start, viewport, content, translation),
            Some(AbsoluteOffset { x: 0.0, y: 0.0 })
        );
    }

    /// The horizontal offset is left where the reader left it: a card's list scrolls one way.
    #[test]
    fn across_is_left_alone() {
        let (viewport, content, _) = card(0.0);
        let Some(offset) = offset_for(row(23), viewport, content, Vector::new(17.0, 0.0)) else {
            panic!("the last row needs a scroll");
        };
        assert_eq!(offset.x, 17.0);
    }

    /// **A page is what the reader sees, less one line** (RFC 082 Handoff B §4), and it stops at
    /// both ends of the text.
    ///
    /// The card here shows 120 px of 720, with a 20 px line: a page is 100 px.
    ///
    /// **Only the rule, not where it lands.** Where a page lands is iced's answer, clamped by
    /// iced, and the window now reads it back from the card instead of predicting it -- so there
    /// is nothing of this module's to assert about it (see [`ReadTheCardBack`]).
    ///
    /// **The run that fails it:** `a_page` returning the whole viewport height. A reader then
    /// loses the line they were on at every press — the one row that is supposed to stay — which
    /// no test of *where it lands* would notice, because it lands somewhere plausible either way.
    #[test]
    fn a_page_is_the_viewport_less_one_line_and_stops_at_both_ends() {
        assert!((a_page(120.0, 20.0) - 100.0).abs() < f32::EPSILON);
        // **Never less than a line**: a card shorter than one line would otherwise page by zero,
        // or backwards.
        assert!((a_page(10.0, 20.0) - 20.0).abs() < f32::EPSILON);
    }

    /// **What `Moved` says about where the card stands** (§4): the two questions rule 8 and the
    /// reader ask — is it at its end, and is it back at its start.
    ///
    /// **The run that fails it:** `at_the_end` comparing the offset with the content's whole
    /// height instead of the content less the viewport. It then answers `false` at the real end of
    /// every card, and `End` would look as though it had done nothing.
    #[test]
    fn moved_says_whether_the_card_is_at_either_end() {
        let (viewport, content, _) = card(0.0);
        let at = |y: f32| Moved {
            viewport,
            content,
            was: AbsoluteOffset { x: 0.0, y: 0.0 },
            offset: AbsoluteOffset { x: 0.0, y },
        };
        assert!((at(0.0).furthest() - 600.0).abs() < f32::EPSILON);
        assert!(at(0.0).at_the_start());
        assert!(!at(0.0).at_the_end());
        assert!(at(600.0).at_the_end());
        assert!(!at(600.0).at_the_start());
        assert!(
            !at(300.0).at_the_end() && !at(300.0).at_the_start(),
            "half way is neither"
        );
        // A card that fits is at both ends at once, which is the truth about it: there is nothing
        // to scroll, so `End` and `Home` both leave it where it is.
        let fits = Moved {
            viewport,
            content: Rectangle {
                height: 100.0,
                ..content
            },
            was: AbsoluteOffset { x: 0.0, y: 0.0 },
            offset: AbsoluteOffset { x: 0.0, y: 0.0 },
        };
        assert!(fits.at_the_end() && fits.at_the_start());
    }
}
