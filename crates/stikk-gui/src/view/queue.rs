//! **The Queue screen** (design FR-051; RFC 028), drawn to RFC 069's rules.
//!
//! The patches in the active WAL that are not yet history. Every string here is the view's: the
//! heading, the head that changes what the list below it means, prikk's thresholds, each patch's
//! id, message and operations, and the foot.

use iced::Element;
use stikk_core::QueueView;
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{fact, facts, inside, lines, said, sentences};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a QueueView,
    cursor: usize,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    // The heading is core's whole sentence — the count and the target, or that nothing is queued.
    rows = rows.push(design::heading(
        tokens,
        stikk_core::text::inert(&view.heading),
    ));
    // **A head, not a foot** (RFC 063 decision 9): it changes what the list means, so it is above
    // it. These patches are already in history and Seal finishes their block.
    if let Some(head) = &view.head {
        rows = rows.push(fact(tokens, Label::Head, said(tokens, head)));
    }
    if let Some(thresholds) = sentences(tokens, Label::Thresholds, &view.thresholds) {
        rows = rows.push(thresholds);
    }
    rows = rows.push(design::line(tokens));

    if view.patches.is_empty() {
        if let Some(foot) = &view.foot {
            rows = rows.push(said(tokens, foot));
        }
        return rows.into();
    }
    for (at, patch) in view.patches.iter().enumerate() {
        let mut patch_lines = lines(tokens);
        let id = Say::QueuePatch.fill(&[("id", &inside(&patch.id))]);
        // **The selection is the program's**, shown by weight and never by colour alone (rule 3).
        patch_lines = patch_lines.push(if at == cursor {
            design::strong(tokens, id)
        } else {
            design::body(tokens, id)
        });
        // The message line core rendered: its first line, or that the patch carries none. `None`
        // is *not reported*, which the foot explains once (`C-T2c′`).
        if let Some(message) = &patch.message {
            patch_lines = patch_lines.push(design::body(tokens, stikk_core::text::inert(message)));
        }
        for operation in &patch.operations {
            patch_lines =
                patch_lines.push(design::meta(tokens, stikk_core::text::inert(operation)));
        }
        rows = rows.push(patch_lines);
    }
    if let Some(foot) = &view.foot {
        rows = rows.push(design::line(tokens));
        rows = rows.push(said(tokens, foot));
    }
    rows.into()
}
