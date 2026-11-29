//! History and block-detail operations (design FR-010/011/031/032; RFC 006).
//!
//! `history_view` composes a ref's block lineage with the unsealed queue count into one view-model;
//! `block_detail` assembles a block's metadata with — for the ref tip only — its replayed state file
//! set (prikk replays to the tip, not to an arbitrary historical block, RFC 006). `list_refs` is the
//! ref picker's source. Everything here is read-only and computes nothing prikk did not report.

use std::path::Path;

use stikk_model::Result;
use stikk_prikk::{
    BlockRow, Prikk, RefEntry, ShowReport, ShownPatch, StateFiles, StateReport, UnpublishedBranch,
};

use crate::patch::{CONTENT_FROM_MINOR, PatchMessageState};
use crate::piece::Piece;

/// A ref's history for the History view (design FR-010/011).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryView {
    /// The ref this lineage belongs to.
    pub reff: String,
    /// Patches queued in the active WAL, not yet sealed — the "not yet history" tier (FR-010).
    pub queued: u64,
    /// The ref the active queue targets, from the same Orientation read as `queued` (RFC 028 decision 5).
    /// `None` for an empty queue, and when prikk reports the target's metadata as missing or malformed.
    pub queued_target: Option<String>,
    /// Sealed blocks, newest-first.
    pub blocks: Vec<BlockRow>,
}

impl HistoryView {
    /// The queued tier's line, exactly (RFC 028 decision 5; Handoff A §5), or `None` when nothing is
    /// queued.
    ///
    /// **The queue is repository-wide, and the tier says whose it is.** It used to put the whole queue's
    /// count on any ref's lineage (RFC 028 F5), which is true of the WAL and wrong about the ref it sat on.
    /// The target is repository text, so the frontend renders the line through `inert` (`C-T2a`).
    #[must_use]
    pub fn queued_tier(&self) -> Option<Vec<Piece>> {
        let n = self.queued;
        match self.queued_target.as_deref() {
            _ if n == 0 => None,
            Some(target) if target == self.reff => Some(vec![Piece::said(format!(
                "{n} patch(es) in the active WAL \u{2014} not yet sealed \u{b7} see the Queue"
            ))]),
            // **The target is a name the repository chose** (RFC 036 review v1 §2.3), so it comes
            // back as its own piece and the frontend renders it under the identifier rule.
            Some(target) => Some(vec![
                Piece::said(format!("the active WAL holds {n} patch(es) for ")),
                Piece::name(target.to_string()),
                Piece::said(" \u{2014} not this ref's history \u{b7} see the Queue"),
            ]),
            None => Some(vec![Piece::said(format!(
                "the active WAL holds {n} patch(es); prikk reports no target ref \u{b7} see the Queue"
            ))]),
        }
    }
}

impl HistoryView {
    /// **Whether a mark made elsewhere belongs on this screen** (Handoff C §3, B10).
    ///
    /// A mark is one block of one ref. A screen showing another ref's lineage has nothing to mark
    /// (RFC 038 decision 3), and **both front ends had to decide that for themselves**: the
    /// terminal's shell filtered the mark by ref, and the window read no mark at all. The program
    /// holds the mark, so the ref it was made on is the front end's to pass; whether it belongs
    /// here is decided once, here.
    #[must_use]
    pub fn mark_belongs_here(&self, marked_ref: &str) -> bool {
        marked_ref == self.reff
    }
}

/// A single block's detail (design FR-031/032 at block granularity)./// A single block's detail (design FR-031/032 at block granularity).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDetailView {
    /// The block's metadata, from the history listing.
    pub row: BlockRow,
    /// Whether this block is the ref's tip.
    pub is_tip: bool,
    /// The files present **at this block** (RFC 037 decision 1), in the three states they can be in.
    pub state: BlockState,
    /// The block's patches, from its own `show <block-id>` report (`FR-030`; RFC 035 §4.1) — **for
    /// every block, not only the tip**, since `show` takes a block id and needs no replay.
    pub patches: BlockPatches,
}

impl BlockDetailView {
    /// **Where this block's patch messages belong** (Handoff C §3, B8).
    #[must_use]
    pub fn messages(&self) -> BlockMessages<'_> {
        if self.row.messages.is_empty() {
            return BlockMessages::NotRecorded;
        }
        match &self.patches {
            BlockPatches::Listed(_) => BlockMessages::WithTheirPatches,
            BlockPatches::Unreported(_) | BlockPatches::Failed(_) => {
                BlockMessages::Only(&self.row.messages)
            }
        }
    }
}

/// **Whether a block's patch messages are shown here, and why** (Handoff C §3, B8).
///
/// RFC 015 F1 gives each patch's message on the block row, and RFC 035 §4.1 gives each patch its
/// own row in the Patches section with its message beside its operation count. **Both carry the
/// same text**, so a view that drew both would say it twice, the second time by a weaker join —
/// the block's list has only the patch id to join on.
///
/// The terminal decided this for itself and the desktop app did not draw the messages at all, so
/// **below stikk's JSON floor the terminal showed every message and the window showed none**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockMessages<'a> {
    /// This block carries no patch message: every patch in it was sealed below prikk 0.32, which
    /// is normal rather than an error.
    NotRecorded,
    /// **Each message is already beside its own patch** in the Patches section, joined by id, so
    /// this list would be a second account of the same text.
    WithTheirPatches,
    /// **The Patches section has nothing to list** — this prikk reports no patch content, or the
    /// read failed — so these are the only messages there are, and the only place one appears at
    /// all.
    Only(&'a [stikk_prikk::PatchMessage]),
}

/// The files present at one block, as Block detail has them (RFC 037 decisions 1, 2 and 5).
/// The files present at one block, as Block detail has them (RFC 037 decisions 1, 2 and 5).
///
/// **Three variants, and the first two are not the same fact** (`C-T2c′`). This used to be an
/// `Option<StateFiles>` that was `Some` for the tip and `None` for every older block, which was the
/// truth until prikk 0.46: `checkout --patch-plan` replays to a tip and nowhere else. `tree` takes a
/// block id, so from [`stikk_prikk::TREE_FROM_MINOR`] every block has an answer — and `None` would
/// now mean two different things, one of them false.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockState {
    /// prikk listed this block's files.
    Listed(StateFiles),
    /// **Below prikk 0.46, and this block is not the ref's tip.** Carries that prikk's minor for the
    /// sentence the view shows, the shape [`BlockPatches::Unreported`] takes for the same reason.
    Unreported(u32),
    /// **The read failed, and the rest of Block detail is unaffected** (RFC 037 decision 5, which is
    /// RFC 035 A3's rule applied again): the block's own fields and its patch list were readable
    /// before this read existed and must not start depending on it.
    Failed(String),
}

impl BlockState {
    /// The listed files, or `None` — the caller asks [`Self::unreported_reason`] for what to say
    /// instead. **Never an empty list as a stand-in**: a block with no files and a block whose files
    /// were not reported are different, and only one of them is empty.
    #[must_use]
    pub fn listed(&self) -> Option<&StateFiles> {
        match self {
            Self::Listed(state) => Some(state),
            Self::Unreported(_) | Self::Failed(_) => None,
        }
    }

    /// The sentence to show **instead of** a file list, or `None` when the files are listed.
    ///
    /// The first is stikk's own voice about stikk's own band (`C-T4d`); the second carries prikk's
    /// words for a refusal, as every failed read does (`ER-02`).
    #[must_use]
    pub fn unreported_reason(&self) -> Option<String> {
        match self {
            Self::Listed(_) => None,
            // **Only true below the band** (RFC 037 decision 2, `C-T2b`): at prikk ≥ 0.46 stikk
            // lists an older block's files, so saying prikk replays only to the tip would be stikk
            // repeating a limit that has been lifted.
            Self::Unreported(minor) => Some(format!(
                "prikk replays only to the ref tip — not shown for an older block. stikk lists any \
                 block's files from prikk 0.{} on; this is 0.{minor}.",
                stikk_prikk::TREE_FROM_MINOR
            )),
            Self::Failed(error) => {
                Some(format!("stikk could not read this block's files — {error}"))
            }
        }
    }
}

/// A block's patches, as Block detail lists them (RFC 035 §4.1).
///
/// **Three variants, because "not listed" has three different reasons and they are not the same fact**
/// (`C-T2c′`): prikk reported them, this prikk reports none at all, or the read failed. The first two
/// are the shape [`stikk_prikk::QueueReport`] takes, for the same reason.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlockPatches {
    /// prikk ≥ 0.39: one row per patch, in prikk's order.
    Listed(Vec<BlockPatchRow>),
    /// Below 0.39, carrying that prikk's minor for the sentence the view shows. **stikk's own voice**
    /// (`C-T4d`): it reads a patch's content from 0.39 on. *"prikk does not report it"* would be false
    /// at 0.36–0.38, where `show-report-v1` exists and stikk reads no JSON at all.
    Unreported(u32),
    /// **The read failed, and the rest of Block detail is unaffected** (review v1 §2.3). The block's
    /// own metadata and the tip's replayed state file set were readable before this section existed
    /// and must not start depending on it: a strict reader's error about the *patches* is not a reason
    /// to take away the block.
    ///
    /// The string is the error as [`stikk_model::StikkError`] spells it — its class, then prikk's
    /// verbatim message for a refusal or stikk's own detail for an environment fault (`ER-02`), the
    /// same one-line spelling `OrientationState::Failed` carries.
    Failed(String),
}

impl BlockPatches {
    /// The sentence to show **instead of** a list, or `None` when the patches are listed: either this
    /// prikk reports none, or the read failed.
    #[must_use]
    pub fn unreported_reason(&self) -> Option<String> {
        match self {
            Self::Listed(_) => None,
            Self::Unreported(minor) => Some(format!(
                "stikk reads a patch's content from prikk 0.{CONTENT_FROM_MINOR} on; this is \
                 0.{minor}."
            )),
            Self::Failed(error) => Some(format!(
                "stikk could not read this block's patches — {error}"
            )),
        }
    }

    /// The listed rows, or an empty slice. **Never a stand-in for the other two** — the caller asks
    /// [`Self::unreported_reason`] first, and the view shows the sentence rather than a list of
    /// nothing.
    #[must_use]
    pub fn rows(&self) -> &[BlockPatchRow] {
        match self {
            Self::Listed(rows) => rows,
            Self::Unreported(_) | Self::Failed(_) => &[],
        }
    }
}

/// One patch of a block, for the Patches section and the detail `Enter` opens from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockPatchRow {
    /// The patch exactly as prikk reported it. **Carried, not re-read**: `Enter` renders Patch detail
    /// from this, so opening a patch spawns nothing (RFC 035 decision 6, §5 trap 7).
    pub patch: ShownPatch,
    /// The patch's message, **joined by `patch_id`** from the block's `log` row, in its own three
    /// states (`C-T2c′`). Never joined by position: `patch_messages` omits a patch that carries no
    /// message, so positions drift (§5 trap 4).
    pub message: PatchMessageState,
}

impl BlockPatchRow {
    /// The row's one line, **as pieces** (RFC 036 review v1 §2.3): the short patch id, the message,
    /// and the operation count. The id is a name the repository chose, so the frontend renders it
    /// under its identifier rule; the message is prose, and the rest is stikk's.
    #[must_use]
    pub fn summary(&self) -> Vec<Piece> {
        let short: String = self
            .patch
            .patch_id
            .chars()
            .take(crate::SHORT_ID_CHARS)
            .collect();
        let count = self.patch.operations.len();
        let tail = format!("  \u{b7}  {count} operation(s)");
        match &self.message {
            PatchMessageState::Text(text) => {
                let mut lines = text.lines();
                let first = lines.next().unwrap_or_default().to_string();
                let ellipsis = if lines.next().is_some() {
                    "\u{2026}"
                } else {
                    ""
                };
                vec![
                    Piece::name(short),
                    Piece::said("  "),
                    Piece::said(format!("{first}{ellipsis}")),
                    Piece::said(tail),
                ]
            }
            PatchMessageState::Absent => vec![
                Piece::name(short),
                Piece::said(format!("  (no message){tail}")),
            ],
            PatchMessageState::NotReported => vec![
                Piece::name(short),
                Piece::said(format!("  (no message reported){tail}")),
            ],
        }
    }
}

/// Produce the History view for `reff`, driving prikk through the seam (design FR-010/011).
///
/// # Errors
/// Propagates any [`stikk_model::StikkError`] the seam raises.
pub fn history_view(
    prikk: &impl Prikk,
    repo: &Path,
    reff: &str,
    limit: usize,
) -> Result<HistoryView> {
    let history = prikk.history(repo, reff, limit)?;
    // RFC 028 decision 5: the count and the target from one Orientation read, so the tier cannot pair
    // one moment's count with another's target.
    let orientation = prikk.orientation(repo)?;
    Ok(HistoryView {
        reff: history.reff,
        queued: orientation.queued_patches,
        queued_target: orientation.queued_target,
        blocks: history.blocks,
    })
}

/// Assemble a block's detail: its metadata, the files present at it, and its patches.
///
/// `is_tip` says whether `row` is `reff`'s tip. **It no longer decides whether the files are read**
/// (RFC 037 decision 1) — prikk 0.46's `tree` answers for any block — only which command the seam
/// can use below that band, where a tip is still the only thing prikk replays to.
///
/// # Errors
/// Propagates any [`stikk_model::StikkError`] the seam raises **from the handshake**. Neither the
/// file read nor the patch read propagates: each is carried as its own failed section (decision 5).
pub fn block_detail(
    prikk: &impl Prikk,
    repo: &Path,
    reff: &str,
    row: BlockRow,
    is_tip: bool,
) -> Result<BlockDetailView> {
    // RFC 037 decision 1: **every** block's files at prikk ≥ 0.46, the tip's alone below. The band
    // is the seam's, not this function's — all `block_detail` passes is which block, and whether it
    // is the tip (the one fact only this layer knows).
    //
    // **A failure here is carried, not propagated** (decision 5), on the same terms as the patches
    // below: this read did not exist when the block's own fields did, and a report stikk refuses to
    // read about the *files* is not a reason to take the block away from the reader.
    let state = match prikk.block_state(repo, reff, &row.block_id, is_tip) {
        Ok(StateReport::Listed(files)) => BlockState::Listed(files),
        Ok(StateReport::Unreported) => BlockState::Unreported(prikk.handshake()?.version.minor),
        Err(error) => BlockState::Failed(error.to_string()),
    };
    // RFC 035 §4.1: the block's own patches, for **every** block. `show` takes a block id and resolves
    // against that block, so nothing here is tip-only — unlike the state read above, which is, because
    // prikk replays only to the tip.
    //
    // **A failure here is carried, not propagated** (review v1 §2.3). Everything above — the block's
    // metadata, and the tip's replayed state — worked before this read existed, and a strict reader
    // refusing a report about the *patches* is not a reason to take the block away from the reader.
    let patches = match prikk.show(repo, &row.block_id) {
        Err(error) => BlockPatches::Failed(error.to_string()),
        Ok(ShowReport::Unreported) => BlockPatches::Unreported(prikk.handshake()?.version.minor),
        Ok(ShowReport::Listed(patches)) => BlockPatches::Listed(
            patches
                .into_iter()
                .map(|patch| BlockPatchRow {
                    // Joined by id, never by position (§5 trap 4).
                    message: PatchMessageState::from_block_join(
                        row.messages
                            .iter()
                            .find(|message| message.patch_id == patch.patch_id)
                            .map(|message| message.message.as_str()),
                    ),
                    patch,
                })
                .collect(),
        ),
    };
    Ok(BlockDetailView {
        row,
        is_tip,
        state,
        patches,
    })
}

/// List every ref pointer — branches and tags — for the ref picker (design FR-014, completed RFC 012).
///
/// Merges [`Prikk::refs`] and [`Prikk::tags`], **de-duplicated by name**: `Prikk::refs`'s own
/// documentation notes it does not reliably exclude tags (`prikk branch list --all`'s real
/// implementation lists every ref pointer regardless of namespace — discovered empirically while
/// building this very completion, not documented prikk behavior stikk can rely on), so naively
/// concatenating the two lists would show every tag twice the day that leak is present, and merging by
/// name is what stays correct whether or not it is. An entry from `tags` wins on a name collision (the
/// documented, stable source for tags); order is `refs` first, then any `tags` entry not already named.
///
/// **Since RFC 037 it also carries the unpublished current branch**, beside the list and never in
/// it (decision 3): the merge above decides what is *published*, and a branch with no published
/// history must not be able to enter that answer by being listed (RFC 032 decision 5, F4).
///
/// # Errors
/// Propagates any [`stikk_model::StikkError`] the seam raises, from either read.
pub fn list_refs(prikk: &impl Prikk, repo: &Path) -> Result<RefList> {
    let branches = prikk.refs(repo)?;
    let tags = prikk.tags(repo)?;
    let mut merged: Vec<RefEntry> = branches
        .refs
        .into_iter()
        .filter(|entry| !tags.iter().any(|tag| tag.name == entry.name))
        .collect();
    merged.extend(tags);
    // **The published entry wins** (RFC 037 Handoff B §3). prikk should never report a branch as
    // unpublished *and* list it, and if it ever does, the list is the one RFC 032's test reads —
    // so the extra row is dropped rather than drawn beside the row it contradicts.
    let unpublished_current = match branches.unpublished_current {
        UnpublishedBranch::Branch(name) if merged.iter().any(|entry| entry.name == name) => {
            UnpublishedBranch::None
        }
        other => other,
    };
    Ok(RefList {
        refs: merged,
        unpublished_current,
    })
}

/// Every ref the picker can offer: the merged pointers, and the current branch before its first
/// seal (RFC 037 decision 3).
///
/// **The branch is a sibling of the list, not a member.** `refs` is what RFC 032's *published*
/// test reads, and it means exactly what it meant before this type existed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefList {
    /// Branches and tags, merged and de-duplicated by name.
    pub refs: Vec<RefEntry>,
    /// The branch the user is on, before its first seal — in the three states prikk's report has,
    /// with [`UnpublishedBranch::None`] also standing for a branch prikk contradicted itself about
    /// by listing (see [`list_refs`]).
    pub unpublished_current: UnpublishedBranch,
}

#[cfg(test)]
mod tests;
