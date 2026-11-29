//! **The History screen** (design VW-03, FR-010/011; RFC 006), drawn to RFC 069's rules.
//!
//! A ref's block lineage, newest first, preceded by the **queued tier** — the patches in the active
//! WAL that are *not yet history* (FR-010), in core's own words. prikk's history is
//! block-granular, so a row is one sealed block.
//!
//! **Lines, not panels** (rule 4): the tier is separated from the lineage by one line, and the rows
//! by nothing at all, because a list of rows at `body`'s line height reads as a list without
//! being boxed.

use iced::Element;
use iced::widget::Column;
use iced::widget::text::Wrapping;
use stikk_core::HistoryView;
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use crate::text::name;
use crate::words::Say;
use crate::{Message, Stikk};

/// How many characters of a block id a row shows: the same twelve the terminal shows.
const SHORT_ID: usize = 12;

/// The screen.
pub fn view<'a>(
    view: &'a HistoryView,
    cursor: usize,
    stikk: &'a Stikk,
    tokens: &Tokens,
    draws: crate::shell::Draws,
) -> Element<'a, Message> {
    // **The mark is the program's, and whether it belongs on this screen is core's** (Handoff C
    // §3, B10): a mark is one block of one ref, and another ref's lineage has nothing to mark
    // (RFC 038 decision 3). This screen read no mark at all.
    let marked = stikk
        .app()
        .marked_block()
        .filter(|mark| view.mark_belongs_here(&mark.reff))
        .map(|mark| mark.block_id.as_str());
    let mut rows = Column::new().spacing(tokens.spacing.sm);
    rows = rows.push(design::heading(
        tokens,
        Say::HistoryHeading.fill(&[("ref", &name(&view.reff))]),
    ));
    // The "not yet history" tier, in core's words: whose queue it is, and **no line at all when
    // nothing is queued** (RFC 028 decision 5). Core composes a ref name into its own sentence, so
    // this is a string of both kinds and takes the composing rule.
    if let Some(tier) = view.queued_tier() {
        // **Composed for a window**: every name in core's sentence takes the identifier rule
        // and rule 12's isolates (`crate::text::composed`).
        rows = rows.push(design::body(tokens, crate::text::composed(&tier)));
    }
    // **A mark is set, said where the marked row cannot say it**: that row scrolls off, which is
    // why the terminal's title says so too.
    if marked.is_some() {
        rows = rows.push(design::meta(tokens, Say::HistoryMarked.template()));
    }
    rows = rows.push(design::line(tokens));
    if view.blocks.is_empty() {
        rows = rows.push(design::body(tokens, Say::HistoryEmpty.template()));
        return rows.into();
    }
    for (at, block) in view.blocks.iter().enumerate() {
        let id: String = block.block_id.chars().take(SHORT_ID).collect();
        let row = Say::HistoryRow.fill(&[
            ("id", &name(&id)),
            ("seq", &block.update_seq.to_string()),
            ("kind", &name(&block.kind)),
            ("patches", &block.patches.to_string()),
        ]);
        // **The selection is the program's**, and it is shown by weight and never by colour alone
        // (rule 3's *colour never alone*): the selected row is bold, every row is the same size,
        // and nothing moves.
        let drawn = if at == cursor {
            design::strong(tokens, row)
        } else {
            design::body(tokens, row)
        };
        // **Two facts of the row the terminal draws and this screen did not** (Handoff C §3,
        // order 5): a block that is itself a rollback, and one that still needs attestations.
        // Each is its own text beside the row, as the counts on Changes are, so the row's own
        // template stays whole (rule 13).
        //
        // **Each only where there is one** (`C-T2c′`): `needs 0 attestation(s)` on every ordinary
        // block would be a fact about nothing, which is the condition the terminal uses too.
        let mut line = iced::widget::Row::new()
            .spacing(tokens.spacing.sm)
            .push(drawn.wrapping(Wrapping::None));
        if block.rollback_block && draws.history_row {
            line = line.push(design::meta(tokens, Say::HistoryRollback.template()));
        }
        if marked == Some(block.block_id.as_str()) {
            line = line.push(design::meta(tokens, Say::HistoryTheMark.template()));
        }
        if block.required_attestations > 0 && draws.history_row {
            line = line.push(design::meta(
                tokens,
                Say::HistoryAttestations
                    .fill(&[("count", &block.required_attestations.to_string())]),
            ));
        }
        rows = rows.push(line.wrap());
    }
    rows.into()
}
