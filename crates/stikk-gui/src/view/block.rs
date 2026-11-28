//! **The Block detail screen** (design VW-05, FR-030; RFC 035, RFC 037), drawn to RFC 069's rules.
//!
//! One sealed block: its own facts from the history listing, the files present at it, and its
//! patches. **Each of the last two has three states and they are not the same fact** (`C-T2c′`) —
//! listed, not reported by this prikk, or a read that failed — and the view carries the sentence
//! for each, so this screen never shows an empty list as a stand-in.

use iced::Element;
use stikk_core::{BlockDetailView, BlockPatches, BlockState};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{
    fact, facts, failed, heading, inside, instead, lines, named, pieces, pieces_selected,
};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a BlockDetailView,
    cursor: usize,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let row = &view.row;
    let mut rows = facts(tokens);
    rows = rows.push(heading(
        tokens,
        Say::BlockHeading,
        &[("id", &inside(&row.block_id))],
    ));
    rows = rows.push(design::meta(
        tokens,
        Say::BlockFacts.fill(&[
            ("seq", &row.update_seq.to_string()),
            ("kind", &inside(&row.kind)),
            ("patches", &row.patches.to_string()),
            ("parents", &row.parents.to_string()),
            ("attestations", &row.required_attestations.to_string()),
        ]),
    ));
    if view.is_tip {
        rows = rows.push(design::meta(tokens, Say::BlockTip.template()));
    }
    // **Only where there is one** (`C-T2c′`): `0 rollback patch(es)` on every ordinary block would
    // be a fact about nothing, and the terminal says it on the same condition.
    if row.rollback_patches > 0 || row.rollback_block {
        let say = if row.rollback_block {
            Say::BlockRollbackBlock
        } else {
            Say::BlockRollback
        };
        rows = rows.push(fact(
            tokens,
            Label::Rollback,
            design::body(
                tokens,
                say.fill(&[("count", &row.rollback_patches.to_string())]),
            )
            .into(),
        ));
    }
    rows = rows.push(fact(tokens, Label::Reff, named(tokens, &row.ref_state_id)));
    // **The ref state this one followed** — or stikk's own words, not an id, where there is none.
    rows = rows.push(fact(
        tokens,
        Label::PreviousRefState,
        match &row.previous_ref_state {
            Some(id) => named(tokens, id),
            None => design::body(tokens, Say::BlockNoPreviousRefState.template()).into(),
        },
    ));
    rows = rows.push(design::line(tokens));

    // The files at this block, or the one sentence that says why there is no list.
    rows = rows.push(design::title(tokens, Say::BlockFiles.template()));
    match &view.state {
        BlockState::Listed(state) => {
            let mut files = lines(tokens);
            for file in &state.files {
                files = files.push(design::body(
                    tokens,
                    Say::BlockFile.fill(&[
                        // **`None` is not reported, and never a zero** (`C-T2c′`): below the band
                        // prikk prints a path and no more, and a `0` mode would be a claim --
                        // `0o000`, a file nobody may read -- that prikk never made.
                        (
                            "mode",
                            &file.mode.map_or_else(
                                || Label::Unreported.word().to_string(),
                                |mode| mode.to_string(),
                            ),
                        ),
                        ("path", &inside(&file.path)),
                    ]),
                ));
            }
            if state.files.is_empty() {
                files = files.push(design::body(tokens, Say::ScreenEmpty.template()));
            }
            files = files.push(design::meta(
                tokens,
                Say::BlockBytes.fill(&[("bytes", &state.total_bytes.to_string())]),
            ));
            rows = rows.push(files);
        }
        BlockState::Unreported(_) => {
            // stikk's own voice about stikk's own band (`C-T4d`), from the view.
            if let Some(sentence) = view.state.unreported_reason() {
                rows = rows.push(instead(tokens, Label::Unreported, &sentence));
            }
        }
        BlockState::Failed(_) => {
            if let Some(sentence) = view.state.unreported_reason() {
                rows = rows.push(failed(tokens, Label::Unreported, &sentence));
            }
        }
    }
    rows = rows.push(design::line(tokens));

    // The patches in this block, the same three ways.
    rows = rows.push(design::title(tokens, Say::BlockPatches.template()));
    match &view.patches {
        BlockPatches::Listed(patches) => {
            for (at, patch) in patches.iter().enumerate() {
                // **The row is core's pieces** (RFC 036 review v1 §2.3): the short id is a name,
                // the message is prose, and the count is stikk's.
                rows = rows.push(if at == cursor {
                    pieces_selected(tokens, &patch.summary())
                } else {
                    pieces(tokens, &patch.summary())
                });
            }
            if patches.is_empty() {
                rows = rows.push(design::body(tokens, Say::ScreenEmpty.template()));
            }
        }
        BlockPatches::Unreported(_) => {
            if let Some(sentence) = view.patches.unreported_reason() {
                rows = rows.push(instead(tokens, Label::Unreported, &sentence));
            }
        }
        BlockPatches::Failed(_) => {
            if let Some(sentence) = view.patches.unreported_reason() {
                rows = rows.push(failed(tokens, Label::Unreported, &sentence));
            }
        }
    }
    rows.into()
}
