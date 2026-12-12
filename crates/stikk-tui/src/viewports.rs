//! **Where every surface is scrolled to** (RFC 067 decision 4) — the offsets, in the drawing.
//!
//! Until RFC 067 the program held them: ten `Cell<u16>`s on `App` and one `Scroll` for the overlay
//! on top. But an offset is a fact about a window — about how a text wrapped at a width, and how
//! many rows were left over — and the program has no window. So the offsets live here, beside the
//! renderer that is the only thing able to clamp them, and the program is told what the reader saw
//! through an [`stikk_app::Reading`] after each draw.
//!
//! **Keyed by [`Surface`]**, which the program mints and hands out. A surface that is no longer
//! current simply never comes up again, and a new one has no entry, so a new card starts at the top
//! with nothing inherited — which is what stamping the old `Scroll` with a generation was for.

use std::collections::HashMap;

use crate::overlay::Scroll;
use stikk_app::{Direction, Effect, Reading, Step, Surface};

/// Every surface's offset, by surface.
#[derive(Debug, Default)]
pub struct Viewports {
    by_surface: HashMap<Surface, Scroll>,
}

impl Viewports {
    /// The offsets for `surface`, created at the top of the text if this is the first draw of it.
    pub(crate) fn of(&mut self, surface: Surface) -> &Scroll {
        self.by_surface.entry(surface).or_default()
    }

    /// **Carry out what the program asked for** (RFC 067 decision 4).
    ///
    /// Unclamped, as the key handlers were before: the renderer clamps on the next draw, against a
    /// height only it knows. An effect for a surface never drawn is applied to a fresh entry, which
    /// the next draw clamps like any other.
    pub(crate) fn apply(&mut self, effect: Effect) {
        let Effect::Scroll {
            surface,
            direction,
            by,
        } = effect
        else {
            return;
        };
        let scroll = self.of(surface);
        let offset = scroll.offset();
        // **How far, in rows** (RFC 082 Handoff B §4). The program says *a row*, *a page* or *as
        // far as it goes*; only the drawing knows what any of those are in rows, which is this
        // module's whole reason for existing.
        //
        // **To the end is past the end**, deliberately: `max` is the last draw's, and a draw that
        // happens between the key and this would leave a stale one. `usize::MAX` cannot be short,
        // and the next draw clamps it to the real last row — the same clamp a row has always
        // relied on. Going to the start needs no such trick, because the start is 0 whatever the
        // text does.
        //
        // **`usize`, since review v1 §2.1**: with `u16::MAX` here, a card of more rows than that
        // was sent to row 65,535 and no further, while the drawing's saturated max reported it as
        // the end.
        let rows: usize = match by {
            Step::Row => 1,
            Step::Page => scroll.page(),
            Step::Edge => usize::MAX,
        };
        scroll.set_offset(match direction {
            Direction::Up => offset.saturating_sub(rows),
            Direction::Down => offset.saturating_add(rows),
        });
        // **A page never steps over the end**: without this, paging down through a long text would
        // run the offset far past `max`, and `↑` afterwards would spend presses coming back
        // through rows the reader never saw. A row has always been clamped by the next draw
        // instead, which is enough for one row and not for a page.
        //
        // **Only against a max a draw actually wrote.** An entry this map made for a scroll it
        // carried out has `max` 0 until something draws it (`Scroll::measured`), and clamping to
        // that would turn the first page key on an undrawn surface into a key that did nothing.
        if matches!(by, Step::Page) && scroll.was_measured() {
            let max = scroll.largest_offset();
            if scroll.offset() > max {
                scroll.set_offset(max);
            }
        }
    }

    /// **Forget every surface the reader can no longer return to** (review v1 F1).
    ///
    /// The map gains an entry for every surface drawn, and surfaces are minted afresh by every card
    /// opened, every view replaced and every reload — 69 places. Without this a long session's map
    /// would grow without bound, holding offsets for text nobody can ever see again.
    ///
    /// **It must not forget what is still live**, which is why the program is asked rather than
    /// guessed at: a view deeper in the screen stack keeps its offset, so a reader who opens a card
    /// over it, or walks into a deeper screen and comes back, finds it where they left it.
    pub(crate) fn retain(&mut self, live: &[Surface]) {
        self.by_surface.retain(|surface, _| live.contains(surface));
    }

    /// How many surfaces are held. **For the test that this map does not grow without bound.**
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.by_surface.len()
    }

    /// **What the last draw of `surface` found**, or `None` if no draw has laid it out.
    ///
    /// **`None` is how *"not drawn"* reaches the program** (Handoff C §2.2), and it is the whole
    /// point of this signature. The two questions the program asks about a surface have different
    /// answers for one that was never drawn, and 0.22.0 merged them:
    ///
    /// - **may `↓` move into the actions?** For an undrawn card, *"yes, it is at the end"* — which
    ///   is what `App::at_end`'s *"no report means at the end"* already says, and every handler test
    ///   that never draws depends on it.
    /// - **has the reader seen the end?** For an undrawn card, **no**, and only a draw can make it
    ///   yes.
    ///
    /// Reporting `at_end: true` for an undrawn surface answered the first question and silently
    /// answered the second as well, so a confirmation hidden behind the *"window too small"* notice
    /// -- where `shell::render` returns before any card is drawn -- was latched as read and could be
    /// confirmed unseen. Saying nothing leaves both answers to the program's own defaults, which are
    /// right: `↓` still moves, and the gate stays closed.
    ///
    /// **Having an entry is not having been drawn** (trap 3): [`Self::apply`] creates one for a
    /// surface it has only scrolled, so the answer comes from
    /// [`crate::overlay::Scroll::was_measured`], which only a renderer sets.
    pub(crate) fn reading(&self, surface: Surface) -> Option<Reading> {
        let scroll = self.by_surface.get(&surface)?;
        if !scroll.was_measured() {
            return None;
        }
        Some(Reading {
            surface,
            more_above: scroll.more_above(),
            at_end: scroll.at_end(),
        })
    }
}

#[cfg(test)]
mod tests;
