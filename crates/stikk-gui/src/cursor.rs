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

impl<T: 'static> Operation<T> for KeepRowInView {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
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

    fn finish(&self) -> operation::Outcome<T> {
        let (Some(row), Some((viewport, content, translation))) = (self.row_bounds, self.frame)
        else {
            // No cursor row drawn, or no scrollable: a card with no cursor, or one that fits.
            return operation::Outcome::None;
        };
        match offset_for(row, viewport, content, translation) {
            Some(offset) => operation::Outcome::Chain(Box::new(operation::scrollable::scroll_to(
                self.scrolling.clone(),
                AbsoluteOffset {
                    x: Some(offset.x),
                    y: Some(offset.y),
                },
            ))),
            None => operation::Outcome::None,
        }
    }
}

/// **The task to run after a cursor moves**: nothing a reader can see, unless the row they are on
/// is outside the card.
pub fn keep_in_view(row: &'static str, scrolling: &'static str) -> iced::Task<crate::Message> {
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
}
