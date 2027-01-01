//! The application state and its transitions (handoff §2/§7 `app.rs`; RFC 006/007; RFC 010).
//!
//! The app owns the view-model stack, the overlay stack, the focused ref, the session refusal history,
//! and the palette colours. It **holds no repository authority** (design INV-8): every view-model is a
//! rendered snapshot of what prikk reported, re-sourced on demand. The only repository facts come from
//! `stikk_core` — the app computes nothing, and every seam error is routed through the one
//! [`fn@stikk_core::present`] mapping (ER-03), never presented ad hoc.
//!
//! **The seam runs off the UI thread (RFC 010).** `App` no longer calls `stikk-core` directly: every
//! method that used to take `prikk: &impl Prikk` now *sends* a `Request` (`crate::worker`) to the
//! worker over a channel it owns, and `App::apply` (crate-private — the worker's `Response` never
//! crosses this crate's boundary) is the one entry point for the eventual answer. A request carries a
//! sequence number; a response for a sequence the app
//! is no longer waiting on is stale — the user has navigated away — and is discarded (§ stale
//! responses, below). This is not optional polish: without it, a slow read whose result lands after the
//! user has moved on would push a screen or overlay they never asked for.
//!
//! Navigation is a stack of [`Screen`]s above the Orientation root; overlays (help/glossary, ref
//! picker, refusal, palette, refusal history, background operations) stack above the active view.
//! [`App::back`] closes the top overlay, else pops a screen (including a pending [`Screen::Loading`] —
//! this is the "stop waiting" semantics RFC 010 decision 4 describes), else quits.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use stikk_core::{
    BlockDetailView, COMMIT_OPERATION, ChangesRead, ChangesView, CommitPreviewOutcome, HistoryView,
    NextTarget, OperationContext, Presentation, RefusalHistory, SEAL_OPERATION, SealPreviewOutcome,
    Seen, Target, present, staleness_notice,
};
use stikk_core::{PatchDetailView, PatchMessageState, QueueView, RefHistory};
use stikk_model::{ChangeToken, CurrentBranch, StaleCause, StikkError, Tier};

use crate::cards::Cards;
use crate::overlay::{Overlay, RefNameKind, RefWriteKind, SavePathKind};
use crate::worker::{OrientRead, Request, RequestKind, Response, ResponseKind};

/// **What the program asks the front end to do** after an intent (RFC 067 decision 4).
///
/// The program decides everything it can decide on its own; an effect is for the one thing it
/// cannot, because only the front end knows how a text came out on a screen of a given size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    /// Nothing for the front end to do.
    None,
    /// **Move the text of `surface`.** The program has decided that this press scrolls rather than
    /// moves a selection; where the rows are, and how far they go, is the front end's.
    ///
    /// Naming the surface is what makes the effect safe to perform late: a front end that has since
    /// drawn something else scrolls nothing, because the surface it holds offsets for is no longer
    /// this one.
    Scroll {
        /// The surface to move.
        surface: Surface,
        /// Which way.
        direction: Direction,
        /// **How far** (RFC 082 Handoff B §3): a row, a page, or as far as the text goes.
        by: Step,
    },
    /// **An entry the front end gave the palette was chosen** (review C3): carry it out. The id
    /// is one of those the front end handed in, and the program knows nothing else about it.
    FrontEnd(&'static str),
}

/// **What a selection came to** (RFC 070 Handoff D's review, C3).
///
/// Almost every selection is the program's own business and it simply does it. The exception is a
/// row the front end put in the palette itself: the program lists it, filters it and hands its id
/// back, and that is all it ever does with one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Selected {
    /// The program did whatever the selection asked for, or there was nothing to do.
    Program,
    /// **An entry the front end gave the palette**, by the id it gave it under. Never an id the
    /// program was not given: a name that matches nothing is not a selection.
    FrontEnd(&'static str),
}

/// A resolved user intent.
///
/// **[`Self::Run`] carries the catalog entry itself**, so nothing here repeats what an action is
/// called or what key it has. The rest are the two halves of `app.move`, which the catalog lists as
/// one key, the gentler half of `app.back`, and text entry's own two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// No bound action for this key.
    None,
    /// Quit the application unconditionally (Ctrl-C).
    Quit,
    /// Back, **and never quit** — the left arrow, `app.back`'s gentler half (RFC 061 review v1 C2).
    ///
    /// The catalog binds one action to `←`, `Esc` and `q`; this is the one of the three that stops at
    /// the root instead of ending the session, because a reader moving around presses an arrow key
    /// constantly.
    BackWithoutQuit,
    /// Move the selection up — `app.move`'s upper half.
    Up,
    /// Move the selection down — `app.move`'s lower half.
    Down,
    /// **A page of the text being read, one way or the other** — `app.page`'s two halves
    /// (RFC 082 Handoff B §3).
    ///
    /// **Two variants with a direction, not four without one**, because the direction is already a
    /// type: a fourth and fifth key-shaped variant would have said *up* and *down* twice in names
    /// instead, where [`Direction`] says it once and `Step` says what is new.
    Page(Direction),
    /// **To the start of the text being read, or to its end** — `app.ends`'s two halves
    /// (RFC 082 Handoff B §3).
    Edge(Direction),
    /// Run one catalog action.
    Run(&'static stikk_core::Action),
    /// A typed character (text-entry overlays only).
    Input(char),
    /// Delete the last typed character (text-entry overlays only).
    Backspace,
}

/// Which way a [`Effect::Scroll`] moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Back towards the first row.
    Up,
    /// On towards the last.
    Down,
}

/// **How far a [`Effect::Scroll`] moves** (RFC 082 Handoff B §3).
///
/// **The program does not know a page's height, and does not pretend to.** A page is a fact about
/// a window -- how a text wrapped at a width, and how many rows were left over -- which is the
/// same reason the offsets themselves live in the front end (RFC 067 decision 4). So this says
/// *a page*, and the front end turns it into rows or pixels exactly as it already turns
/// [`Self::Row`] into them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// One row, which is what `↑` and `↓` have always moved.
    Row,
    /// **A page**: as much as the reader can see, less one row of it, so a line of context stays
    /// on screen and nothing is stepped over unread.
    Page,
    /// **As far as the text goes** in that direction: to the first row, or to the last.
    Edge,
}

/// Where stikk may remember this repository between launches (RFC 046).
///
/// **The caller decides whether there is one at all.** `None` to `stikk_tui::run` means no record
/// is read and none is written: `STIKK_PRIVATE=1` (decision 6), and a host with no resolvable state
/// directory, reach the TUI the same way — as a session that simply does not remember.
#[derive(Debug, Clone)]
pub struct Session {
    /// Where `sessions/` lives — [`stikk_state::paths::state_dir`]'s answer.
    pub state_dir: std::path::PathBuf,
    /// The repository's **canonical** root, which names the record and is stored inside it.
    pub canonical_root: std::path::PathBuf,
}

/// **One thing a reader can be reading**: the overlay on top, or the scrolling view under it.
///
/// An opaque token (RFC 067 decision 4). It has no public constructor, because only the program may
/// say what a surface is: a front end that could mint one could claim a card had been read.
///
/// **It changes whenever the surface does** — a new overlay, a popped overlay, or a view replaced by
/// a reload each get a fresh one, generalizing the `overlay_generation` that used to reset the
/// overlay scroll. That is what makes a late report harmless: it names a surface that is no longer
/// current, so it is ignored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Surface(u64);

impl Surface {
    /// The surface an empty stack reports, before anything has been minted.
    pub(crate) fn first() -> Self {
        Self(0)
    }

    /// **Minted by [`crate::cards::Cards`] and nowhere else**, so every surface in the program comes
    /// from one counter and two of them cannot collide in the front end's offsets.
    pub(crate) fn of(id: u64) -> Self {
        Self(id)
    }

    /// A surface for a renderer's own test, which has no `App` to be handed one by.
    ///
    /// **Test-only, and not a public constructor** (§4.1): outside the tests nothing but the
    /// program can make a surface, so nothing but the program can claim a card was read.
    #[cfg(any(test, feature = "test-fixtures"))]
    pub fn for_test(id: u64) -> Self {
        Self(id)
    }
}

/// **What the front end saw after it laid a surface out** (RFC 067 decision 4).
///
/// The program cannot know any of this: it depends on the window's size and on how the text wrapped
/// in it. So the front end measures and reports, and the program decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    /// Which surface was laid out. A report for any surface but the current one is ignored.
    pub surface: Surface,
    /// Whether anything is scrolled off the top — what `↑` asks before it scrolls back.
    pub more_above: bool,
    /// Whether the last row has been on screen — what `↓` asks before it moves a selection, and
    /// what a confirmation waits for.
    pub at_end: bool,
}

/// What the last report said, plus the latch it fed.
#[derive(Debug, Clone, Copy)]
struct Observed {
    /// The surface the report was for.
    surface: Surface,
    more_above: bool,
    at_end: bool,
    /// **The latch.** Set once the whole surface has been on screen, and never unset for this
    /// surface: a reader who has read the card has read it, whatever they scroll back to afterwards.
    seen: bool,
}

/// The fallback ref (RFC 029 Handoff B §2, §4): focused on open **only** when prikk names no current
/// branch (below 0.42, or an unresolved pointer) and `heads/main` is published, and the one row an empty
/// ref picker offers. When prikk names a branch, stikk opens on that instead. prikk has no HEAD; its
/// current branch is "a default, never an authority", and stikk's focus stays its own (FR-055).
const DEFAULT_REF: &str = "heads/main";

/// The most background operations `App` remembers, for the Background Operations overlay (TU-01).
/// Display-only bookkeeping; bounded so a long session's list does not grow forever.
const OPERATIONS_CAP: usize = 20;

/// How long stikk waits, while idle, between silent change checks (RFC 031 Q1, ruled (b)). A check is one
/// change-token read, three prikk spawns measured at 1.0 ms (20 files) to 3.0 ms (301 files, 20 blocks)
/// at prikk 0.42.0 (RFC 031 F3), so every 5 seconds is well under a tenth of a percent of one core. It
/// covers terminals that report no focus; where focus is reported, [`App::focus_gained`] checks at once.
/// **A constant, not a setting.**
const CHANGE_CHECK_INTERVAL: Duration = Duration::from_secs(5);

/// The Orientation view's load state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrientationState {
    /// No orientation has been loaded yet — real and observable now that the load runs off-thread
    /// (RFC 010 §5; it existed before but no user could ever see it).
    Loading,
    /// A successfully loaded orientation.
    Loaded(stikk_core::OrientationView),
    /// A load failure, carrying prikk's verbatim message (design NFR-I03).
    Failed(String),
}

/// stikk's focused ref (FR-055), in the three states RFC 029 Handoff B §2 names. Client-side only:
/// changing it never runs `prikk branch switch` and never touches the worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefFocus {
    /// Nothing is focused yet, and no Orientation read has succeeded. The first successful one resolves
    /// focus, unless the user picks a ref first.
    Pending,
    /// The first read arrived and no ref qualified: prikk names no current branch and `heads/main` is
    /// not published. The ref picker was opened.
    Unfocused,
    /// A ref name, which the user can change with the picker at any time.
    Ref(String),
}

/// A screen pushed above the Orientation root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Screen {
    /// A screen asked for but not yet arrived (RFC 010 §5). `App::apply` (crate-private) replaces it
    /// on success or removes it on error (surfacing the error via the usual overlay/banner);
    /// [`App::back`] pops it directly like any other screen — the "stop waiting" semantics (RFC 010
    /// decision 4).
    Loading {
        /// A short label for what is loading (e.g. `"history"`), for the loading note and the
        /// Background Operations overlay.
        what: &'static str,
        /// The request this placeholder is waiting on; a response for any other `seq` is stale here.
        seq: u64,
    },
    /// A ref's block history, with the selection cursor into `view.blocks`.
    History {
        /// The loaded lineage.
        view: HistoryView,
        /// The selected block index (0 = tip).
        cursor: usize,
        /// The `seq` of an in-flight refresh (`r`/reload), if any. Unlike [`Screen::Loading`], a
        /// refresh does not blank an already-loaded screen while it is in flight (RFC 010 §5) — the
        /// stale view stays visible, distinguished only by the `⟳ n` indicator, until the refresh
        /// resolves or is superseded by a newer one.
        refreshing: Option<u64>,
    },
    /// A single block's detail.
    BlockDetail {
        /// The ref this block's detail was read for. A refresh re-reads this ref, never the focused one,
        /// which the ref picker can have moved since (RFC 031 review v1 §2.2).
        reff: String,
        /// The loaded detail.
        view: BlockDetailView,
        /// The selected patch in the block's Patches section (RFC 035 §4.1), `0` where there are none.
        /// `Enter` opens Patch detail for it, **from the report already read**.
        cursor: usize,
        /// First content row drawn, counting from zero after wrapping — the Queue's idiom, and for
        /// the Queue's reason (RFC 060 Handoff C §1): this view is a header and a list, and at
        /// 60 × 15 it drew eleven rows of twenty-two and said nothing. The renderer clamps the value
        /// and writes it back, because only it knows the wrapped height; where a row is selected it
        /// also **follows the cursor**, so the selected row is never off screen.
        surface: Surface,
        /// The `seq` of an in-flight refresh, if any (RFC 031 §7). Only the tip's detail is ever
        /// refreshed: an older block's detail cannot change.
        refreshing: Option<u64>,
    },
    /// The worktree-vs-baseline Changes view, with the UD-08 display-only untracked filter.
    Changes {
        /// The loaded status.
        view: ChangesView,
        /// Whether untracked entries are hidden (display only — a commit still captures them).
        hide_untracked: bool,
        /// Whether the ref has published history (RFC 032 decision 5), read **beside** the view and kept
        /// beside it here; a refresh updates both.
        history: RefHistory,
        /// First content row drawn, counting from zero after wrapping (RFC 060 Handoff C §2): this
        /// view has no selectable row — what `d` compares is the whole worktree — so `↑`/`↓` scroll
        /// its content, Patch detail's idiom. It had neither a scroll nor a position, and at 60 × 15
        /// a worktree of fourteen rows showed ten of them in silence.
        surface: Surface,
        /// The `seq` of an in-flight refresh (`r`, or a detected change), if any — the view stays
        /// visible while it runs, as History's does (RFC 010 §5; RFC 031 §7).
        refreshing: Option<u64>,
    },
    /// The Queue view (RFC 028): the active queue, repository-wide.
    Queue {
        /// The loaded queue.
        view: QueueView,
        /// The `seq` of an in-flight refresh (`r`), if any — the view stays visible while it runs, as
        /// History's does (RFC 010 §5).
        refreshing: Option<u64>,
        /// First content row drawn, counting from zero after wrapping (RFC 028 A review v1 §2.1).
        /// `↑`/`↓` now move [`Self::Queue::cursor`] and the renderer **follows** it, scrolling only as
        /// far as it must to keep the selected patch on screen; it still clamps the value and writes it
        /// back, the Glossary's idiom, because only the renderer knows the wrapped height. A refresh
        /// keeps both, and the next render clamps them to the new content.
        surface: Surface,
        /// The selected queued patch (RFC 035 §4.2), `0` for an empty queue. `Enter` opens Patch detail
        /// for it, with one `show <patch-id>` read.
        cursor: usize,
    },
    /// A comparison: what changed between two points (`FR-033`; RFC 038).
    Compare {
        /// The comparison, or the band's reason there is none.
        view: stikk_core::CompareView,
        /// How it was opened, which is what the screen says about *which side is which*.
        opened: CompareSource,
        /// The selected entry — the one `v` shows prikk's own fields for.
        cursor: usize,
        /// Whether the raw view is showing for the selected entry (`v`), Patch detail's toggle.
        raw: bool,
        /// The `seq` of an in-flight re-read, if any — the comparison stays visible while it runs.
        /// Only a worktree comparison is ever re-read; two sealed blocks cannot change.
        refreshing: Option<u64>,
        /// First content row drawn, clamped and written back by the renderer (Patch detail's
        /// idiom): one entry's hunks can be a whole file.
        surface: Surface,
    },
    /// prikk's plan for merging one branch into another (`FR-080`; RFC 047 decision 4).
    ///
    /// **Inert.** It shows what prikk printed and nothing acts on it; the merge itself is RFC
    /// 047's Handoff B.
    MergePlan {
        /// The two branches, the baseline stikk found, and prikk's plan verbatim.
        view: Box<stikk_core::MergePlanView>,
        /// First content row drawn, clamped and written back by the renderer: a plan can run
        /// past a short terminal, and `FR-081` asks for all of it.
        surface: Surface,
    },
    /// What one bundle file is, and what it would change (`FR-091`; RFC 050 decision 3).
    ///
    /// **Inert.** It shows prikk's verification and prikk's preview, and nothing on it acts;
    /// importing is RFC 050's Handoff B, and until it lands the view advertises no key that
    /// would do nothing.
    Bundle {
        /// The resolved path, prikk's two answers and stikk's sentence -- or prikk's refusal.
        view: Box<stikk_core::BundleOpened>,
        /// First content row drawn, clamped and written back by the renderer: a verification
        /// and a long effect list run past a short terminal.
        surface: Surface,
    },
    /// The maintainer keys this repository trusts (RFC 054 decision 2; RFC 056 decisions 2
    /// and 3). `a` adopts a key and `x` removes the selected one, each previewed and confirmed
    /// by typing the key id.
    Trust {
        /// The list, or why there is none.
        view: stikk_core::TrustView,
        /// The highlighted key, which `x` acts on (RFC 056 decision 3).
        cursor: usize,
        /// First content row drawn, clamped and written back by the renderer — Verify's idiom:
        /// a repository can adopt more keys than a terminal has rows. The renderer keeps the
        /// cursor's own row inside it.
        surface: Surface,
    },
    /// prikk's verdict on whether the repository is sound (`FR-100`; RFC 040).
    Verify {
        /// The report, or the band's reason there is none.
        view: stikk_core::VerifyView,
        /// Whether the raw view is showing (`v`): prikk's own JSON instead of stikk's rendering.
        raw: bool,
        /// The `seq` of an in-flight re-run (`r`), if any — the report stays visible while it
        /// runs, with the heading saying so. **A verdict is never cached across runs** (RFC 040
        /// decision 4): what is on screen is what this run said.
        refreshing: Option<u64>,
        /// First content row drawn, clamped and written back by the renderer (Patch detail's
        /// idiom): 17 stages plus the raw report is taller than a terminal.
        surface: Surface,
    },
    /// One patch's detail: what it changed, in prikk's own terms (`FR-030`; RFC 035).
    PatchDetail {
        /// The loaded detail.
        view: PatchDetailView,
        /// Whether the raw view is showing: prikk's own fields for each operation, instead of stikk's
        /// rendering of them (`v`; RFC 035 decision 5). A toggle, never a second read.
        raw: bool,
        /// How this screen was opened, which decides what `r` re-reads (RFC 035 §4.3).
        source: PatchSource,
        /// The `seq` of an in-flight re-read, if any — the view stays visible while it runs.
        refreshing: Option<u64>,
        /// First content row drawn, clamped and written back by the renderer (the Queue's idiom): a
        /// patch's operations, and a bounded preimage among them, run past one screen.
        surface: Surface,
    },
}

/// How a [`Screen::Compare`] was opened — **stikk's own words for which side is which** (RFC 038
/// decision 3).
///
/// prikk's report names two points and says nothing about why they were chosen. Only this layer
/// knows, and the difference matters to a reader.
///
/// **It used to say *the previous block in this ref's history*, and that was a claim about the
/// list rather than about the block** — true by its words, and not what a reader pressing `d`
/// wants. prikk's list can leave blocks out (letter 056): in its case 3 the previous row is a
/// merge three blocks older, so `d` showed three blocks' changes under those words (RFC 091 F2).
/// It is [`Self::MadeFrom`] now, which is a claim about the block, answered by
/// [`made_from`](fn@stikk_core::made_from) from prikk's own `parent_block_ids`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompareSource {
    /// Two blocks the user marked and selected, ordered older → newer by the lineage.
    MarkedPair,
    /// **A block against the block prikk says it was made from** (RFC 091 decision 3), whether or
    /// not that block is in the loaded lineage.
    MadeFrom,
    /// The worktree against what `commit` would author against.
    WorktreeAgainstBaseline,
    /// Two refs chosen in the ref picker: the marked one against the selected one (RFC 041
    /// decision 2).
    ///
    /// **No lineage order is invented.** Two blocks in one ref's history have an order -- prikk's
    /// `update_seq` -- and [`Self::MarkedPair`] uses it. Two refs do not: neither is older in any
    /// sense stikk can read off the pointers. So the order is the one the reader chose, marked
    /// first, and the heading says which is which rather than implying a direction.
    ///
    /// **It carries the two names** so `r` can ask again. A ref moves; the comparison must follow
    /// it (RFC 041 decision 3), and a screen that only remembered the blocks prikk resolved last
    /// time would quietly re-run the old comparison for ever.
    RefPair {
        /// The marked ref.
        from: String,
        /// The selected ref.
        to: String,
    },
}

impl CompareSource {
    /// One line saying what was compared, in stikk's own voice.
    #[must_use]
    pub fn describe(&self) -> &'static str {
        match self {
            Self::MarkedPair => "the marked block, against the selected one \u{2014} older first",
            Self::MadeFrom => "this block, against the block it was made from",
            Self::WorktreeAgainstBaseline => {
                "the worktree, against what `commit` would author against"
            }
            Self::RefPair { .. } => {
                "the marked ref, against the selected one \u{2014} your order, not a lineage's"
            }
        }
    }
}

/// How a [`Screen::PatchDetail`] was opened — and therefore what `r` can honestly re-read (RFC 035
/// §4.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PatchSource {
    /// Opened from the Queue, by patch id. **`r` re-reads that same patch id**, and renders whatever
    /// prikk now reports: a patch sealed while the screen was open comes back `queued: false` with its
    /// node-addressed paths **unresolved**, because a bare sealed patch id resolves nothing (RFC 035 A1
    /// F7, row 2). The earlier read's path is **not** carried over. The resulting screen is worse than
    /// the one before it and tells the truth, which is the trade this project makes every time.
    Queued {
        /// The patch id to re-read.
        patch_id: String,
        /// The message the Queue read, carried for the re-render.
        message: PatchMessageState,
    },
    /// Opened from Block detail, out of the block's own report. **`r` re-reads nothing**: a sealed
    /// block's patches are fixed, the same reason an older block's detail is never refreshed (RFC 031
    /// §7). `r` still re-reads Orientation, as it does on every screen.
    InBlock,
}

/// What the shell should render in the body region — the top screen, or the Orientation root.
#[derive(Debug, Clone, Copy)]
pub enum Focus<'a> {
    /// The Orientation root and its load state.
    Orientation(&'a OrientationState),
    /// A screen asked for but not yet arrived; `what` names it (e.g. `"history"`).
    Loading(&'static str),
    /// A History screen and its selection cursor.
    History(&'a HistoryView, usize),
    /// A Block-detail screen and its selected patch.
    BlockDetail(&'a BlockDetailView, usize, Surface),
    /// The Trust view (RFC 054 decision 2): the keys this repository trusts, and the scroll
    /// offset the renderer clamps and writes back.
    Trust(&'a stikk_core::TrustView, usize, Surface),
    /// The Changes view, whether untracked entries are hidden, and whether the ref has published history.
    Changes(&'a ChangesView, bool, &'a RefHistory, Surface),
    /// The Queue view, its scroll offset and its selected patch.
    Queue(&'a QueueView, Surface, usize),
    /// One patch's detail, whether the raw view is showing, and its scroll offset.
    PatchDetail(&'a PatchDetailView, bool, Surface),
    /// A comparison and the state the screen holds for it.
    Compare(CompareFocus<'a>),
    /// prikk's merge plan for two branches, and the screen's scroll offset.
    MergePlan(&'a stikk_core::MergePlanView, Surface),
    /// What one bundle file is and what it would change, and the screen's scroll offset.
    Bundle(&'a stikk_core::BundleOpened, Surface),
    /// The Verify report, whether the raw view is showing, whether a re-run is in flight, and the
    /// scroll offset.
    Verify(&'a stikk_core::VerifyView, bool, bool, Surface),
}

/// One background operation the worker has answered or is still working on — display-only bookkeeping
/// for the `⟳ n` status-bar indicator (TU-03) and the Background Operations overlay (TU-01). Never
/// authority (INV-8): nothing about a screen's own state depends on this list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operation {
    /// The request's sequence number.
    pub seq: u64,
    /// A short label naming the kind of work (e.g. `"history"`).
    pub label: &'static str,
    /// Whether it is still running or has finished.
    pub status: OperationStatus,
}

/// Whether a background [`Operation`] is still running or has finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationStatus {
    /// The worker has not yet replied.
    Running,
    /// The worker replied. `ok` is whether the result was a success — never *what* the result was
    /// (INV-8); the overlay is a listing, not a content view.
    Finished {
        /// Whether the operation succeeded.
        ok: bool,
    },
}

/// Everything [`Screen::Compare`] hands its renderer. One struct rather than five positional
/// arguments: the renderer takes a palette, a frame and an area besides, and five more alongside
/// them is where a caller swaps two of the same type without the compiler noticing.
#[derive(Debug, Clone, Copy)]
pub struct CompareFocus<'a> {
    /// The comparison, or the band's reason there is none.
    pub view: &'a stikk_core::CompareView,
    /// How it was opened — stikk's own words for which side is which.
    pub opened: &'a CompareSource,
    /// The selected entry.
    pub cursor: usize,
    /// Whether the raw view is showing for that entry.
    pub raw: bool,
    /// The scroll offset, clamped and written back by the renderer.
    pub surface: Surface,
}

/// A block marked for comparison (`m`), with the lineage it was marked in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkedBlock {
    /// The ref whose History the mark was made in.
    pub reff: String,
    /// The marked block's id.
    pub block_id: String,
    /// Its `update_seq`, which is what orders the pair **older → newer** (RFC 038 §7 trap 5) —
    /// prikk's own monotonic publication sequence, never the row index, which is a display order
    /// over however much of the lineage happens to be loaded.
    pub update_seq: u64,
}

/// The running application.
pub struct App {
    repo: PathBuf,
    state: OrientationState,
    /// The `seq` of the orientation request currently awaited, if any — matched in [`App::apply`]
    /// against both the initial load and any later refresh (`reload`), which share this one slot since
    /// there is only ever one "current" orientation.
    orientation_pending: Option<u64>,
    /// Resolved once, by [`App::resolve_focus`] on the first successful Orientation read; the user's
    /// from then on. A later read never moves it (RFC 029 Handoff B §2).
    ref_focus: RefFocus,
    screens: Vec<Screen>,
    /// **The overlay stack and the surface of the card on top** (RFC 067 decision 4), behind a type
    /// whose fields this module cannot reach — see [`crate::cards`] for why that matters: every way
    /// a card reaches the top mints a surface, so none can inherit the reading of the card it
    /// replaced. It mints screens' surfaces too, from the same counter.
    cards: Cards,
    /// **What the front end last said it saw** (RFC 067 decision 4), for the surface it named.
    ///
    /// `None`, or a report for a surface that is no longer current, reads as *"nothing is scrolled
    /// off the top, the end is on screen, and no card has been read"* — which is what an undrawn
    /// surface meant before the offsets left the program, and what the handler tests depend on.
    reading: Option<Observed>,
    refusals: RefusalHistory,
    /// A transient one-line banner for non-overlay presentations (lock-conflict, guidance, plain
    /// statements). Cleared on the next navigation (design OP-03 banner class).
    banner: Option<String>,
    /// A stikk-internal fault: the repository was untouched; the user may continue read-only (ER-04).
    fault: Option<String>,
    should_quit: bool,
    next_seq: u64,
    /// The channel to the worker thread (RFC 010). Sending is best-effort: if the worker has already
    /// stopped, the send is dropped and the caller's pending state simply never resolves — the same
    /// "stop waiting" posture as a stale response, not a crash.
    req_tx: mpsc::Sender<Request>,
    operations: Vec<Operation>,
    /// **The entries the front end gave the palette**, and nothing else about them (RFC 070
    /// Handoff D's review, C3).
    ///
    /// A front end has actions the program has no business carrying out: a window can choose a
    /// theme, and a terminal cannot. Such an entry has no key and no hint, so **the palette is
    /// the only way to it**, and the palette is the program's. So the program lists and filters
    /// these beside the catalog's own, and hands back the id of the one chosen — and does nothing
    /// else with them. It never runs one, and it never invents one: only an id given here can
    /// come back out ([`App::select`] → [`Selected::FrontEnd`]).
    ///
    /// Empty for the terminal, which has no such entries.
    front_end_entries: &'static [&'static stikk_core::Action],
    /// **The one front end's entry a selection chose**, between [`App::select`] answering it and
    /// [`App::handle`] handing it on as [`Effect::FrontEnd`].
    ///
    /// [`App::run_action`] clears it as it starts, so a selection made outside `handle` cannot
    /// leave one behind for a later press to pick up.
    front_end_choice: Option<&'static str>,
    /// The commit flow's state between overlays (RFC 014 §3) — not carried on [`Overlay::Confirmation`]
    /// itself, since [`stikk_core::PreviewToken`] has no public constructor and no `Clone`/`PartialEq`,
    /// so it cannot live on a type ([`Overlay`]) that derives those. `App` is the one place that holds
    /// it, across exactly the two round trips the flow needs (preview, then confirm+execute).
    /// The block marked for a comparison (`m`; RFC 038 decision 3), by id and by the ref whose
    /// lineage it was marked in.
    ///
    /// **On `App`, not on the History screen**, because a mark has to survive what a reader does
    /// between the two halves of a comparison: drilling into a block and coming back pops and
    /// pushes that screen. The ref is carried with it so a mark made in one lineage cannot be
    /// compared against a block the user then selected in another — the ref picker can move
    /// between the two presses.
    marked_block: Option<MarkedBlock>,
    /// The ref marked in the picker for a comparison (RFC 041 decision 1).
    ///
    /// **A different thing from [`Self::marked_block`], deliberately kept apart.** `m` and `d`
    /// mean "block" in History and "ref" in the picker, and one mark must never be read as the
    /// other: comparing the block you marked yesterday against a ref you selected today is a pair
    /// nobody asked for. Each key reads only its own mark.
    ///
    /// **Lifetime: it survives closing and reopening the picker, and is cleared by a ref change**
    /// (decision 1's *"until the next ref change"*). Surviving a reopen is what makes the mark
    /// usable at all -- the picker is where both halves of the pair are chosen, and a mark that
    /// died on `Esc` could never be paired with anything. A ref change clears it because the
    /// reader has moved on, and a stale pair is worse than an empty one.
    marked_ref: Option<String>,
    pending_commit: Option<PendingCommit>,
    /// The ref pointers the last [`RequestKind::Refs`] read, kept beside the picker's own list of
    /// names (RFC 044).
    ///
    /// **The picker offers names; three of its keys need facts about them** — whether a branch is
    /// already closed, and whether a row is a published ref at all. Those facts are read with the
    /// list and belong with it, not re-read per key press, and never guessed from the name. Looked
    /// up **by name**, so this cannot drift out of step with the picker's row order.
    ///
    /// The unpublished current branch is deliberately absent: it is not a published pointer, so a
    /// lookup for it finds nothing and the three keys decline it in stikk's own words (decision 7).
    ref_rows: Vec<stikk_prikk::RefEntry>,
    /// The seal flow's state between overlays (RFC 016 §5/§8) — the same reason [`Self::pending_commit`]
    /// exists, across the **three** round trips seal's own extra consent step needs (preview, then the
    /// consent act, then confirm+execute).
    pending_seal: Option<PendingSeal>,
    /// The ref-write flow's state between overlays (RFC 044) — the same reason
    /// [`Self::pending_commit`] exists, across the two round trips the flow needs (preview, then
    /// confirm+execute). The prompts that precede the preview carry their own text on the overlay;
    /// only what prikk will be handed travels here.
    pending_ref_write: Option<PendingRefWrite>,
    /// The switch flow's state between overlays (RFC 045) — the same reason
    /// [`Self::pending_ref_write`] exists, across the two round trips the flow needs.
    pending_switch: Option<PendingSwitch>,
    /// The merge being previewed, confirmed or run (RFC 047 decision 6). Its own slot, not a
    /// shared one: a merge is the only flow that carries three names through a confirmation,
    /// and folding it into another pending would make both ask *which kind is this*.
    pending_merge: Option<PendingMerge>,
    /// The import in flight, if any (RFC 050 decision 4). Its own slot, not `pending_merge`'s:
    /// the two carry different targets and neither can be in flight while the other is.
    pending_import: Option<PendingImport>,
    /// The export in flight, if any (RFC 050 decision 5).
    pending_export: Option<PendingExport>,
    /// The file or whole-block save in flight, if any (RFC 053).
    pending_save: Option<PendingSave>,
    /// The adopt or removal in flight (RFC 056), through the same three steps every other write
    /// takes.
    pending_trust: Option<PendingTrust>,
    /// The undo in flight, if any (RFC 058) — the same three steps, with the message step first
    /// as commit's is.
    pending_undo: Option<PendingUndo>,
    /// The change token read with the last Orientation read whose token read succeeded (RFC 031 §3). A
    /// check compares against it; `None` until the first stamp, and no check is sent before it.
    stamp: Option<ChangeToken>,
    /// The `seq` of the one silent change check in flight, if any (RFC 031 §4).
    check_pending: Option<u64>,
    /// Where this repository is remembered, or `None` for a launch that remembers nothing
    /// (RFC 046 decision 6, and a host with no resolvable state directory).
    session: Option<Session>,
    /// What was remembered, read once at open. **Never shown** — it is handed to
    /// [`stikk_core::restore`] once prikk's own reads are in, and nothing of it reaches the
    /// screen before that (`T-T4`; §5 trap 2).
    stored: Option<stikk_state::SessionRecord>,
    /// The refs read sent at open **only when there is a record to validate against it**
    /// (decision 5). `None` once it has landed, or when nothing was remembered.
    restore_refs_pending: Option<u64>,
    /// The ref list that read returned, held until Orientation lands too — focus is resolved
    /// from both or from neither.
    restore_refs: Option<Vec<stikk_prikk::RefEntry>>,
    /// The record last written, so a transition that changes nothing writes nothing.
    saved: Option<stikk_state::SessionRecord>,
    /// The untracked filter a newly opened Changes view starts with — restored from the session
    /// record (RFC 046), `false` without one, and set by the `u` toggle so the next Changes view
    /// opens the way the last one was left.
    hide_untracked_default: bool,
    /// Set once a save is refused or fails: the banner is shown once and the store is not tried
    /// again this session (decision 3).
    session_write_failed: bool,
    /// When [`CHANGE_CHECK_INTERVAL`] started counting: the last check sent, or the first
    /// [`App::tick`] after a stamp. A stamp clears it, since `apply` is not handed the time; ticks come
    /// every `POLL`, so the clock starts at most that late.
    interval_from: Option<Instant>,
}

/// See [`App::pending_commit`].
enum PendingCommit {
    /// The message step finished; a [`RequestKind::CommitPreview`] is in flight for `reff`.
    ///
    /// **Nothing is held here** (RFC 082 decision 7). The message travels in the request and comes
    /// back inside the [`stikk_core::CommitToken`], which owns it from then on, as the ref already
    /// did (RFC 030 decision 3) -- so a copy kept here would be a second place a message could be
    /// read from, and the one thing decision 7 is for is that there is only one.
    AwaitingPreview,
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` is on the stack awaiting
    /// evidence.
    Confirming {
        /// Feed this into [`stikk_core::commit_confirm_and_execute`] once evidence is supplied. It owns
        /// the previewed ref and view (RFC 030 decision 3), so no separate ref travels beside it. Boxed
        /// because it carries the whole previewed `ChangesView`, and `clippy::large_enum_variant` is right
        /// that this variant would otherwise dwarf `AwaitingPreview`.
        token: Box<stikk_core::CommitToken>,
    },
}

/// See [`App::pending_seal`].
enum PendingSeal {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::SealPreview`] is in flight for `reff`.
    AwaitingPreview {
        /// The ref this seal targets.
        reff: String,
    },
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` is on the stack awaiting the
    /// ceremony's first act (an explicit yes, tier 3 — RFC 013 Q3 keeps seal untyped).
    Confirming {
        /// Feed this into [`stikk_core::seal_confirm_and_execute`] once both acts are supplied.
        token: stikk_core::PreviewToken,
        /// The ref this seal targets (must match the preview's).
        reff: String,
    },
    /// The first act is done; `Overlay::SealConsent` is on the stack awaiting the second, distinct act
    /// (RFC 016 §8) before [`RequestKind::SealConfirmExecute`] is ever dispatched.
    AwaitingConsent {
        /// Carried through from `Confirming` unchanged.
        token: stikk_core::PreviewToken,
        /// The ref this seal targets.
        reff: String,
    },
}

/// What one ref write will hand prikk (RFC 044) — built when the user finishes the prompt, carried
/// unchanged through the preview and the confirmation, so the call that runs is the call that was
/// previewed and nothing re-derives it in between.
///
/// **The names are already prefixed.** The prompt shows `heads/`/`tags/` fixed and joins it to what
/// was typed, so by the time one of these exists there is one name, passed to prikk as **one
/// argument** whatever is in it (trap 3: a space is legal to prikk).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefWriteOp {
    /// `branch create <name> --from <from_ref>`. **`--from` is always passed** (trap 1): the user
    /// chose a ref, and prikk's default source is a different question.
    CreateBranch {
        /// The new branch's full name.
        name: String,
        /// The ref whose tip it starts at.
        from_ref: String,
    },
    /// `tag create <name> --target <target>`, plus `-m <message>` when the message is non-empty.
    CreateTag {
        /// The new tag's full name.
        name: String,
        /// A ref name or a block id (F2: `--target` takes either).
        target: String,
        /// The message, possibly empty.
        message: String,
    },
    /// `branch close <name>`.
    CloseBranch {
        /// The branch to close.
        name: String,
    },
}

impl RefWriteOp {
    /// Which write this is, for the result card's own words.
    pub(crate) fn kind(&self) -> RefWriteKind {
        match self {
            Self::CreateBranch { .. } => RefWriteKind::CreateBranch,
            Self::CreateTag { .. } => RefWriteKind::CreateTag,
            Self::CloseBranch { .. } => RefWriteKind::CloseBranch,
        }
    }

    /// The prompt to reopen when this write fails, so **a failure keeps the user's typed name**
    /// (RFC 044 §3) and the correction is one edit rather than a retype. A close has no prompt to
    /// reopen — its name was a row the user selected, not something they wrote.
    fn prompt(&self) -> Option<Overlay> {
        let (kind, source, name) = match self {
            Self::CreateBranch { name, from_ref } => (RefNameKind::Branch, from_ref, name),
            Self::CreateTag { name, target, .. } => (RefNameKind::Tag, target, name),
            Self::CloseBranch { .. } => return None,
        };
        Some(Overlay::RefName {
            kind,
            source: source.clone(),
            // What the user typed is the name less the prefix the prompt showed them. It is
            // always there (the prompt is what joined it on), and `unwrap_or` keeps the whole
            // name rather than losing it if that ever stops being true.
            typed: name.strip_prefix(kind.prefix()).unwrap_or(name).to_string(),
        })
    }
}

/// See [`App::pending_switch`].
enum PendingSwitch {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::SwitchPreview`] is in flight.
    AwaitingPreview {
        /// The branch to switch to.
        target: String,
    },
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` awaits an explicit yes.
    Confirming {
        /// Feed this into [`stikk_core::switch_confirm_and_execute`]. Boxed as every other
        /// armed token here is: a token dwarfs the name beside it.
        token: Box<stikk_core::PreviewToken>,
        /// The branch to switch to (must match the preview's).
        target: String,
    },
    /// Confirm+execute is in flight. **The target is kept** because success moves focus to it
    /// (decision 8), and by then the request that carried it is gone.
    Executing {
        /// The branch being switched to.
        target: String,
    },
}

/// See [`App::pending_import`] (RFC 050 decision 4).
///
/// **The same three states a merge keeps**, and for the same reasons: the target is needed
/// again after the request that carried it is gone, because success re-reads the ref lists and
/// opens the received branch's History.
enum PendingImport {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::ImportPreview`] is in flight.
    AwaitingPreview {
        /// The file and the received branch.
        target: stikk_core::ImportTarget,
    },
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` awaits a yes.
    Confirming {
        /// Feed this into [`stikk_core::import_confirm_and_execute`].
        token: Box<stikk_core::PreviewToken>,
        /// The file and the received branch (must match the preview's).
        target: stikk_core::ImportTarget,
    },
    /// Confirm+execute is in flight.
    Executing {
        /// The file and the received branch the import ran with.
        target: stikk_core::ImportTarget,
    },
}

/// See [`App::pending_export`] (RFC 050 decision 5).
enum PendingExport {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::ExportPreview`] is in flight.
    AwaitingPreview {
        /// The branch and the destination.
        target: stikk_core::ExportTarget,
    },
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` awaits a yes.
    Confirming {
        /// Feed this into [`stikk_core::export_confirm_and_execute`].
        token: Box<stikk_core::PreviewToken>,
        /// The branch and the destination (must match the preview's).
        target: stikk_core::ExportTarget,
    },
    /// Confirm+execute is in flight.
    Executing,
}

/// See [`App::pending_save`] (RFC 053).
///
/// **One slot for both keys.** `F` and `A` are the same ceremony over a different target, and
/// only one can be in flight — the prompt is modal. Two slots would be two things to keep in
/// step for no behaviour anyone can reach.
enum PendingSave {
    /// `Overlay::Loading` is on the stack; a preview is in flight.
    AwaitingPreview(SaveTarget),
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` awaits a yes.
    Confirming {
        /// Feed this into the matching `*_confirm_and_execute`.
        token: Box<stikk_core::PreviewToken>,
        /// Must match the preview's.
        target: SaveTarget,
    },
    /// Confirm+execute is in flight; the target is kept for the result sentence.
    Executing(SaveTarget),
}

/// See [`App::pending_undo`] (RFC 058 decision 5).
///
/// **The message step leaves nothing here.** It comes before any read, as commit's does, and the
/// message it produced travels in the preview request and from there inside the
/// [`stikk_core::UndoToken`], which owns the plan, the parent and the ref as well — so nothing
/// beside the token names what will be written.
enum PendingUndo {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::UndoPreview`] is in flight.
    AwaitingPreview,
    /// The preview armed; `Overlay::Confirmation` awaits an explicit yes (Tier Three).
    Confirming {
        /// Feed this into [`stikk_core::undo_confirm_and_execute`]. Boxed as every other armed
        /// token here is.
        token: Box<stikk_core::UndoToken>,
    },
    /// Confirm+execute is in flight.
    Executing,
}

/// See [`App::pending_trust`] (RFC 056 decisions 2 and 3).
enum PendingTrust {
    /// `Overlay::Loading` is on the stack; a preview is in flight.
    AwaitingPreview(TrustTarget),
    /// The preview armed; `Overlay::Confirmation` awaits the typed key id.
    Confirming {
        /// Feed this into the matching `*_confirm_and_execute`. **Carries the trusted keys the
        /// card was drawn from** (RFC 086 decision 6), which is what Confirm checks against.
        token: Box<stikk_core::TrustToken>,
        /// Must match the preview's.
        target: TrustTarget,
    },
    /// Confirm+execute is in flight.
    Executing,
}

/// Which trust write is pending, with the values prikk will be given.
#[derive(Clone)]
enum TrustTarget {
    /// `a`: adopt this public key under this id.
    Adopt {
        /// The id, which is also the typed evidence.
        key_id: String,
        /// The public key, already checked for shape.
        public_key: String,
    },
    /// `x`: remove this id.
    Remove {
        /// The id, which is also the typed evidence.
        key_id: String,
    },
}

/// Which of the two saves is pending.
#[derive(Clone)]
enum SaveTarget {
    /// One file, from `F`.
    File(stikk_core::SaveFileTarget),
    /// Every file at the block, from `A`.
    All(stikk_core::SaveAllTarget),
}

/// See [`App::pending_merge`] (RFC 047 decision 6).
enum PendingMerge {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::MergePreview`] is in flight.
    AwaitingPreview {
        /// The three names the merge will run with.
        target: stikk_core::MergeTarget,
    },
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` awaits a typed name.
    Confirming {
        /// Feed this into [`stikk_core::merge_confirm_and_execute`]. Boxed as every other armed
        /// token here is.
        token: Box<stikk_core::PreviewToken>,
        /// The three names (must match the preview's).
        target: stikk_core::MergeTarget,
    },
    /// Confirm+execute is in flight. **The names are kept** because success re-reads the branch
    /// merged into, and by then the request that carried them is gone.
    Executing {
        /// The three names the merge ran with.
        target: stikk_core::MergeTarget,
    },
}

impl Screen {
    /// **The surface this screen is, if it scrolls** (RFC 067 decision 4).
    ///
    /// `None` for the screens with nothing to scroll: Orientation is not a screen at all, and
    /// History and a pending `Loading` move a selection or wait. A screen with no surface has no
    /// reading to report, and the drawing holds no offsets for it.
    fn surface(&self) -> Option<Surface> {
        match self {
            Self::BlockDetail { surface, .. }
            | Self::Changes { surface, .. }
            | Self::Queue { surface, .. }
            | Self::PatchDetail { surface, .. }
            | Self::Compare { surface, .. }
            | Self::MergePlan { surface, .. }
            | Self::Bundle { surface, .. }
            | Self::Trust { surface, .. }
            | Self::Verify { surface, .. } => Some(*surface),
            Self::History { .. } | Self::Loading { .. } => None,
        }
    }
}

/// See [`App::pending_ref_write`].
enum PendingRefWrite {
    /// `Overlay::Loading` is on the stack; a [`RequestKind::RefWritePreview`] is in flight.
    AwaitingPreview {
        /// What the preview is for.
        op: RefWriteOp,
    },
    /// The preview succeeded; `token` is armed and `Overlay::Confirmation` awaits evidence.
    Confirming {
        /// Feed this into the matching `stikk_core` execution once evidence is supplied.
        ///
        /// Boxed for the reason the commit flow boxes its own: a token is far larger than the
        /// operation beside it, and `clippy::large_enum_variant` is right about the imbalance.
        token: Box<stikk_core::PreviewToken>,
        /// Carried through from `AwaitingPreview` unchanged — **the previewed call, executed**.
        op: RefWriteOp,
    },
}

impl App {
    /// Open `repo` and send the initial orientation request. The caller (normally `stikk_tui::run`)
    /// owns the paired worker and receiver — **and the colours**: what the terminal settled on is
    /// the front end's to know (RFC 067 decision 3), so it is no longer handed in here.
    #[must_use]
    pub fn open(
        repo: impl Into<PathBuf>,
        session: Option<Session>,
        req_tx: mpsc::Sender<Request>,
    ) -> Self {
        let mut app = Self::new(repo, OrientationState::Loading, req_tx);
        // Read before the first dispatch, and **shown nowhere** until prikk has confirmed it
        // (RFC 046 decision 5). `load` answers `None` for every failure, so a corrupt or foreign
        // record is simply a launch that starts fresh.
        app.stored = session
            .as_ref()
            .and_then(|s| stikk_state::session::load(&s.state_dir, &s.canonical_root));
        app.session = session;
        let seq = app.dispatch(RequestKind::Orient);
        app.orientation_pending = Some(seq);
        // **Only when there is something to validate.** Without a record, focus resolves from
        // Orientation alone, exactly as it did before sessions existed — no extra read, no
        // extra wait.
        if app.stored.is_some() {
            app.restore_refs_pending = Some(app.dispatch(RequestKind::Refs));
        }
        app
    }

    /// Construct an app in an explicit state, without sending any request — used by tests so they can
    /// drive [`App::apply`] directly without a real load (handoff §8: "do not write a test that
    /// sleeps").
    ///
    /// **A `Loaded` state starts focused on `heads/main`**, as if its first read had resolved there, so a
    /// test about something else needs no resolution step. Any other state starts `Pending`, and a test
    /// about resolution (RFC 029 Handoff B) starts there and drives `apply`.
    #[cfg(any(test, feature = "test-fixtures"))]
    #[must_use]
    pub fn from_state(
        repo: impl Into<PathBuf>,
        state: OrientationState,
        req_tx: mpsc::Sender<Request>,
    ) -> Self {
        let mut app = Self::new(repo, state, req_tx);
        if matches!(app.state, OrientationState::Loaded(_)) {
            app.ref_focus = RefFocus::Ref(DEFAULT_REF.to_string());
        }
        app
    }

    fn new(
        repo: impl Into<PathBuf>,
        state: OrientationState,
        req_tx: mpsc::Sender<Request>,
    ) -> Self {
        Self {
            repo: repo.into(),
            state,
            orientation_pending: None,
            ref_focus: RefFocus::Pending,
            screens: Vec::new(),
            cards: Cards::default(),
            reading: None,
            refusals: RefusalHistory::new(),
            banner: None,
            fault: None,
            should_quit: false,
            next_seq: 0,
            req_tx,
            operations: Vec::new(),
            front_end_entries: &[],
            front_end_choice: None,
            marked_block: None,
            marked_ref: None,
            pending_commit: None,
            pending_seal: None,
            pending_ref_write: None,
            pending_switch: None,
            pending_merge: None,
            pending_import: None,
            pending_export: None,
            pending_save: None,
            pending_trust: None,
            pending_undo: None,
            ref_rows: Vec::new(),
            session: None,
            stored: None,
            restore_refs_pending: None,
            restore_refs: None,
            saved: None,
            hide_untracked_default: false,
            session_write_failed: false,
            stamp: None,
            check_pending: None,
            interval_from: None,
        }
    }

    /// Send a request to the worker, recording it as running for the background-operations bookkeeping
    /// (TU-01/TU-03), and return its sequence number so the caller can record where the eventual
    /// response should land (an `orientation_pending`/`refreshing` slot, or a pushed `Screen::Loading`/
    /// `Overlay::Loading`).
    fn dispatch(&mut self, kind: RequestKind) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        let label = kind.label();
        self.operations.push(Operation {
            seq,
            label,
            status: OperationStatus::Running,
        });
        if self.operations.len() > OPERATIONS_CAP {
            self.operations.remove(0);
        }
        // Best-effort: if the worker has already stopped, this is dropped and the slot this seq was
        // meant to fill simply never resolves — the same posture as a stale response, not a crash.
        let _ = self.req_tx.send(Request { seq, kind });
        seq
    }

    fn record_finished(&mut self, seq: u64, ok: bool) {
        if let Some(op) = self.operations.iter_mut().find(|op| op.seq == seq) {
            op.status = OperationStatus::Finished { ok };
        }
    }

    /// Re-source the visible screens from prikk (design FR-106; the `r` key, and a detected change, RFC
    /// 031 §6): always re-requests Orientation, and the top screen too, in place, when it is History, the
    /// Queue, Changes, or the tip's Block detail. The current view stays visible while either refresh is
    /// in flight (RFC 010 §5); only the `⟳ n` indicator shows anything is happening.
    pub fn reload(&mut self) {
        self.banner = None;
        self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
        // The top screen refreshes in place, its view visible while the read runs (RFC 010 §5). Every
        // in-place refresh re-reads the ref its screen shows, never the focused ref: the ref picker can
        // push another ref's History above this screen and leave focus there (RFC 031 review v1 §2.2).
        let request = match self.screens.last() {
            Some(Screen::History { view, .. }) => Some(RequestKind::History {
                reff: view.reff.clone(),
            }),
            Some(Screen::Queue { .. }) => Some(RequestKind::Queue),
            // RFC 035 §4.3: a queued patch can be sealed while its screen is open, so `r` re-reads the
            // same patch id and renders what prikk now says. A patch opened from a block's report is
            // not re-read at all — a sealed block's patches are fixed, the same reason an older
            // block's detail is never refreshed (RFC 031 §7).
            Some(Screen::PatchDetail {
                source: PatchSource::Queued { patch_id, message },
                ..
            }) => Some(RequestKind::PatchDetail {
                patch_id: patch_id.clone(),
                message: message.clone(),
            }),
            Some(Screen::PatchDetail {
                source: PatchSource::InBlock,
                ..
            }) => None,
            // A comparison between two **blocks** cannot change, for the same reason a sealed
            // block's detail cannot. One against the **worktree** can change under the reader at
            // any moment, and that is the comparison `r` exists for.
            Some(Screen::Compare { opened, .. }) => match opened {
                CompareSource::WorktreeAgainstBaseline => Some(RequestKind::Compare {
                    comparison: stikk_prikk::Comparison::WorktreeAgainstBaseline,
                    opened: CompareSource::WorktreeAgainstBaseline,
                }),
                // **A pair of refs is re-asked by name** (RFC 041 decision 3): a ref moves, so
                // `r` compares wherever they point *now*, and the heading's block ids change with
                // it. Re-sending the blocks prikk resolved last time would re-run yesterday's
                // comparison under today's heading.
                CompareSource::RefPair { from, to } => Some(RequestKind::Compare {
                    comparison: stikk_prikk::Comparison::Points {
                        from: from.clone(),
                        to: to.clone(),
                    },
                    opened: CompareSource::RefPair {
                        from: from.clone(),
                        to: to.clone(),
                    },
                }),
                // Two sealed blocks cannot change, for the same reason a sealed block's detail
                // cannot.
                CompareSource::MarkedPair | CompareSource::MadeFrom => None,
            },
            // **`r` re-runs the verification** (RFC 040 decision 3). A verdict is about the
            // moment it was taken and is never cached across runs, so this is the only way to a
            // newer one — and it only ever happens because the reader asked.
            Some(Screen::Verify { .. }) => Some(RequestKind::Verify),
            // RFC 054: `r` re-reads the list. Adopting a key happens in prikk, in another
            // terminal, so this is the only way to a newer answer.
            Some(Screen::Trust { .. }) => Some(RequestKind::TrustRead),
            // RFC 031 §7: Changes re-reads the ref it shows.
            Some(Screen::Changes { view, .. }) => Some(RequestKind::Changes {
                reff: view.reff.clone(),
            }),
            // RFC 031 §7: only the tip's detail can change.
            Some(Screen::BlockDetail { reff, view, .. }) if view.is_tip => {
                Some(RequestKind::BlockState {
                    reff: reff.clone(),
                    row: view.row.clone(),
                    is_tip: true,
                })
            }
            // **The Merge plan is not re-read in place** (RFC 047): it holds no `refreshing`
            // slot, and a plan is about the two tips as they stood when it was read. `q` and `M`
            // ask for a current one, which is the same two reads without a half-updated screen.
            // **The Bundle view is not re-read in place either** (RFC 050): it holds no
            // `refreshing` slot, and what a file is does not change under the reader. `i` asks
            // again, with the path still in hand.
            Some(
                Screen::BlockDetail { .. }
                | Screen::MergePlan { .. }
                | Screen::Bundle { .. }
                | Screen::Loading { .. },
            )
            | None => None,
        };
        let Some(kind) = request else {
            return;
        };
        let seq = self.dispatch(kind);
        if let Some(
            Screen::History { refreshing, .. }
            | Screen::Verify { refreshing, .. }
            | Screen::Queue { refreshing, .. }
            | Screen::Changes { refreshing, .. }
            | Screen::PatchDetail { refreshing, .. }
            | Screen::BlockDetail { refreshing, .. },
        ) = self.screens.last_mut()
        {
            *refreshing = Some(seq);
        }
    }

    /// Called once per UI-loop iteration with the current time (RFC 031 §5). Sends a silent change check
    /// when 5 seconds have passed since the last check was sent or the last token was stamped, and the
    /// check's conditions hold: a token stamped, no check pending, no request running, no Orientation
    /// read pending. Does no I/O otherwise.
    pub fn tick(&mut self, now: Instant) {
        let Some(from) = self.interval_from else {
            if self.stamp.is_some() {
                self.interval_from = Some(now);
            }
            return;
        };
        if now.saturating_duration_since(from) >= CHANGE_CHECK_INTERVAL {
            self.send_check(now);
        }
    }

    /// The terminal reported focus returning (RFC 031 §5): check at once, when the check's conditions
    /// hold. Counts as a check sent for the interval.
    pub fn focus_gained(&mut self, now: Instant) {
        self.send_check(now);
    }

    /// Send the silent change check (RFC 031 §4) **only** when a token has been stamped, no check is
    /// pending, no request the user caused is running, and no Orientation read is pending. The last two
    /// are what keep stikk from ever taking its own commit or seal for an outside change: Enter
    /// dispatches confirm-and-execute, and its success dispatches Orientation, which stamps a token taken
    /// after the write. **Nothing else suppresses it** — an open confirmation especially, since §6 needs
    /// to check while one waits on the user.
    ///
    /// Sent without [`Self::dispatch`], so it adds no [`Operation`]: a check is never in the Operations
    /// list or `⟳ n`.
    fn send_check(&mut self, now: Instant) {
        if self.stamp.is_none()
            || self.check_pending.is_some()
            || self.in_flight_count() != 0
            || self.orientation_pending.is_some()
        {
            return;
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        let _ = self.req_tx.send(Request {
            seq,
            kind: RequestKind::ChangeCheck,
        });
        self.check_pending = Some(seq);
        self.interval_from = Some(now);
    }

    /// Answers [`RequestKind::ChangeCheck`] (RFC 031 §4, §6). A failure is silent. An equal token does
    /// nothing. A differing one re-stamps, makes an armed confirmation stale, refreshes what is on screen
    /// through [`Self::reload`], and then — since `reload` clears the banner — says so in `OP-04`'s words.
    fn apply_change_check(&mut self, seq: u64, result: stikk_model::Result<ChangeToken>) {
        if self.check_pending != Some(seq) {
            return;
        }
        self.check_pending = None;
        let (Ok(current), Some(previous)) = (result, self.stamp) else {
            return;
        };
        let Some(Presentation::Banner { message, .. }) = staleness_notice(&previous, &current)
        else {
            return;
        };
        self.stamp = Some(current);
        self.interval_from = None;
        self.stale_armed_confirmation();
        self.reload();
        self.banner = Some(message);
    }

    /// RFC 031 Q2 (b): an armed confirmation open when a repository change is detected is replaced at once
    /// by the stale overlay, cause *Repository*, built through `present()` so the words are RFC 030's.
    ///
    /// **Searched through the whole overlay stack, not just its top** (review v1 §2.1): over a tier-2 or
    /// untyped tier-3 card, `?`, `:`, `o` and `R` open their overlays on top of it, and that card would
    /// otherwise stay armed one Esc away. The armed overlay and **every overlay above it** are removed, since
    /// they were opened over a flow that no longer exists. The pending flows are cleared as [`Self::back`]
    /// clears them, so nothing stays armed. A `CommitMessage` is not armed (no preview exists yet) and is
    /// left open.
    fn stale_armed_confirmation(&mut self) {
        let (commit, seal) = (self.pending_commit.is_some(), self.pending_seal.is_some());
        let armed = |overlay: &Overlay| match overlay {
            Overlay::Confirmation { .. } => commit || seal,
            Overlay::SealConsent { .. } => true,
            _ => false,
        };
        let Some(index) = self.cards.iter().rposition(armed) else {
            return;
        };
        let (operation, context) = if commit {
            (COMMIT_OPERATION, OperationContext::Commit)
        } else {
            (SEAL_OPERATION, OperationContext::Other)
        };
        self.cards.truncate(index);
        self.pending_commit = None;
        self.pending_seal = None;
        let stale = StikkError::Stale {
            operation: operation.to_string(),
            cause: StaleCause::Repository,
        };
        self.surface(&stale, context);
    }

    /// Open the History view for the focused ref, pushing a pending placeholder above the current
    /// screen until the response arrives.
    pub fn open_history(&mut self) {
        self.banner = None;
        let Some(reff) = self.require_focus() else {
            return;
        };
        let seq = self.dispatch(RequestKind::History { reff });
        self.screens.push(Screen::Loading {
            what: "history",
            seq,
        });
    }

    /// Open the Changes (worktree-vs-baseline) view for the focused ref (the `w` key). Below prikk
    /// 0.28 the version gate surfaces guidance rather than the broken command (FR-034/UD-03) — that
    /// still arrives as an error response and is surfaced the same way as any other.
    pub fn open_changes(&mut self) {
        self.banner = None;
        let Some(reff) = self.require_focus() else {
            return;
        };
        let seq = self.dispatch(RequestKind::Changes { reff });
        self.screens.push(Screen::Loading {
            what: "changes",
            seq,
        });
    }

    /// Open the Queue view (the `Q` key, or the palette; RFC 028 Handoff A §6). **Needs no focused ref**:
    /// the queue is repository-wide.
    pub fn open_queue(&mut self) {
        self.banner = None;
        let seq = self.dispatch(RequestKind::Queue);
        self.screens.push(Screen::Loading { what: "queue", seq });
    }

    /// Open the Verify view (the `V` key, or the palette; `FR-100`, RFC 040 decision 3). **Needs
    /// no focused ref**: verification is repository-wide.
    ///
    /// **Only ever on demand.** `verify` scans the whole repository, so nothing else starts it:
    /// not startup, not the change check, not another screen's refresh. `V` is capital for the
    /// same reason `Q` and `R` are — it opens a repository-wide view — and lowercase `v` stays the
    /// raw toggle it already is everywhere else.
    pub fn open_verify(&mut self) {
        self.banner = None;
        let seq = self.dispatch(RequestKind::Verify);
        self.screens.push(Screen::Loading {
            what: "verify",
            seq,
        });
    }

    /// `T` anywhere a repository is open (RFC 054 decision 2): the keys this repository trusts.
    pub fn open_trust(&mut self) {
        self.banner = None;
        let seq = self.dispatch(RequestKind::TrustRead);
        self.screens.push(Screen::Loading { what: "trust", seq });
    }

    /// Answers [`RequestKind::TrustRead`]. **Nothing here can fail into a banner**: below the
    /// band and a refused list are both things the view itself says, so the screen opens either
    /// way and says what it knows.
    fn apply_trust_read(&mut self, seq: u64, result: stikk_model::Result<stikk_core::TrustView>) {
        let Some(index) = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: t, .. } if *t == seq))
        else {
            return; // stale
        };
        match result {
            Ok(view) => {
                // Minted before the borrow below, because a screen of its own is a surface of its own.
                let surface = self.mint_surface();
                if let Some(slot) = self.screens.get_mut(index) {
                    *slot = Screen::Trust {
                        view,
                        cursor: 0,
                        surface,
                    };
                }
            }
            Err(error) => {
                self.screens.remove(index);
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// `a` on the Trust view (RFC 056 decision 2): adopt a maintainer key.
    ///
    /// **The public key is asked for first**, because the id prompt is prefilled from it. Below
    /// the band there is nothing to adopt into, and the banner says so rather than opening a
    /// prompt whose answer prikk could not take.
    pub fn begin_adopt_key(&mut self) {
        self.banner = None;
        if !matches!(self.screens.last(), Some(Screen::Trust { .. })) || !self.cards.is_empty() {
            return;
        }
        if let Some(reason) = self.trust_writes_unavailable() {
            self.banner = Some(reason);
            return;
        }
        self.push_overlay(Overlay::TrustPublicKey {
            typed: String::new(),
            error: None,
        });
    }

    /// `x` on the Trust view (RFC 056 decision 3): remove the selected key.
    ///
    /// The guards are the preview's, not this key's: what this does is name the row and send
    /// the preview, so every decline is taken again at confirmation.
    pub fn begin_remove_key(&mut self) {
        self.banner = None;
        let Some(Screen::Trust { view, cursor, .. }) = self.screens.last() else {
            return;
        };
        if let Some(reason) = self.trust_writes_unavailable() {
            self.banner = Some(reason);
            return;
        }
        let stikk_core::TrustView::Listed { rows, .. } = view else {
            return; // there is no list, so there is no row to act on
        };
        let Some(row) = rows.get(*cursor) else {
            return;
        };
        let key_id = row.key_id.clone();
        self.start_trust_write(TrustTarget::Remove { key_id });
    }

    /// **stikk's own words for `U` where there is no block** — from the palette, which lists the
    /// command on every screen, or from a lineage with nothing under the cursor.
    const UNDO_NEEDS_A_BLOCK: &'static str =
        "Undo works on one block. Open History and select the block to undo.";

    /// stikk's own sentence below the band, or `None` in it — read from the Orientation this
    /// session already holds, so neither key handshakes (`C-T4d`).
    fn trust_writes_unavailable(&self) -> Option<String> {
        let minor = self.prikk_minor()?;
        (minor < stikk_core::TRUST_FROM_MINOR).then(|| stikk_core::trust_unavailable(minor))
    }

    /// The public-key prompt's `Enter` (decision 2): check the shape, then ask for the id.
    ///
    /// **A bad shape keeps the prompt open** and says why in stikk's words — prikk would refuse
    /// it, *"maintainer public key must be 64 lowercase hex characters"*, after a spawn and a
    /// closed prompt the reader would have to reopen.
    fn submit_trust_public_key(&mut self, typed: &str) {
        match stikk_core::check_public_key(typed) {
            Ok(public_key) => {
                self.pop_overlay();
                // **Prefilled with the key's own default id**, and editable: prikk does not tie
                // an id to its key (RFC 056 F3), and the owner may sign under another.
                let typed = stikk_core::default_key_id(&public_key);
                self.push_overlay(Overlay::TrustKeyId {
                    public_key,
                    typed,
                    error: None,
                });
            }
            Err(said) => {
                if let Some(Overlay::TrustPublicKey { error, .. }) = self.cards.top_mut() {
                    *error = Some(said);
                }
            }
        }
    }

    /// The id prompt's `Enter` (decision 2): check the id, then send the preview.
    fn submit_trust_key_id(&mut self, public_key: &str, typed: &str) {
        match stikk_core::check_key_id(typed) {
            Ok(key_id) => {
                self.pop_overlay();
                self.start_trust_write(TrustTarget::Adopt {
                    key_id,
                    public_key: public_key.to_string(),
                });
            }
            Err(said) => {
                if let Some(Overlay::TrustKeyId { error, .. }) = self.cards.top_mut() {
                    *error = Some(said);
                }
            }
        }
    }

    /// Send either preview and wait for it, as every other write does.
    fn start_trust_write(&mut self, target: TrustTarget) {
        let kind = match target.clone() {
            TrustTarget::Adopt { key_id, public_key } => RequestKind::TrustAdoptPreview {
                readiness: self.readiness(),
                key_id,
                public_key,
            },
            TrustTarget::Remove { key_id } => RequestKind::TrustRemovePreview {
                readiness: self.readiness(),
                key_id,
            },
        };
        let seq = self.dispatch(kind);
        self.push_overlay(Overlay::Loading {
            what: "trust preview",
            seq,
        });
        self.pending_trust = Some(PendingTrust::AwaitingPreview(target));
    }

    /// Answers [`RequestKind::TrustAdoptPreview`]: the card, the security event, or stikk's own
    /// reason.
    fn apply_adopt_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::AdoptPreview>,
    ) {
        let Some(index) = self.loading_at(seq) else {
            return; // stale
        };
        let pending = self.pending_trust.take();
        match result {
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Other);
            }
            Ok(stikk_core::AdoptPreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            // **Its own overlay, and no confirmation** (decision 4).
            Ok(stikk_core::AdoptPreview::TwoKeys(warning)) => {
                self.cards
                    .replace(index, Overlay::TrustConflict { warning });
            }
            Ok(stikk_core::AdoptPreview::Ready { token }) => {
                self.arm_trust_confirmation(index, token, pending);
            }
        }
    }

    /// Answers [`RequestKind::TrustRemovePreview`]: the card, or stikk's own reason.
    fn apply_remove_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::RemovePreview>,
    ) {
        let Some(index) = self.loading_at(seq) else {
            return; // stale
        };
        let pending = self.pending_trust.take();
        match result {
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Other);
            }
            Ok(stikk_core::RemovePreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            Ok(stikk_core::RemovePreview::Ready { token }) => {
                self.arm_trust_confirmation(index, token, pending);
            }
        }
    }

    /// Put the armed card on screen, in the Loading overlay's place.
    fn arm_trust_confirmation(
        &mut self,
        index: usize,
        token: Box<stikk_core::TrustToken>,
        pending: Option<PendingTrust>,
    ) {
        let Some(PendingTrust::AwaitingPreview(target)) = pending else {
            self.cards.remove(index);
            return; // defensive
        };
        self.cards.replace(
            index,
            Overlay::Confirmation {
                summary: Box::new(token.summary().clone()),
                tier: token.tier(),
                typed: String::new(),
                error: None,
            },
        );
        self.pending_trust = Some(PendingTrust::Confirming { token, target });
    }

    /// The confirmation step's `Enter` for a pending trust write: **Tier Three Typed**, and the
    /// typed name is the key id (§7 trap 1).
    fn submit_trust_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingTrust::Confirming { token, target }) = self.pending_trust.take() else {
            return; // nothing is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(token.judge_evidence(&evidence), OperationContext::Trust) {
            self.pending_trust = Some(PendingTrust::Confirming { token, target });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let kind = match target {
            TrustTarget::Adopt { key_id, public_key } => RequestKind::TrustAdoptConfirmExecute {
                token,
                readiness,
                evidence,
                key_id,
                public_key,
            },
            TrustTarget::Remove { key_id } => RequestKind::TrustRemoveConfirmExecute {
                token,
                readiness,
                evidence,
                key_id,
            },
        };
        let seq = self.dispatch(kind);
        self.push_overlay(Overlay::Loading {
            what: "trust write",
            seq,
        });
        self.pending_trust = Some(PendingTrust::Executing);
    }

    /// Answers either write: prikk's lines, and the list as it is now (decision 1).
    fn apply_trust_write(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_core::TrustWriteResult>>,
    ) {
        let Some(index) = self.loading_at(seq) else {
            return; // stale
        };
        self.pending_trust = None;
        match result {
            Err(error) => {
                self.cards.remove(index);
                // **prikk's own words, under stikk's heading** (decision 5). The refusal path
                // is the usual one; what RFC 056 adds is the heading, which `surface` draws
                // from the context.
                self.surface(&error, OperationContext::Trust);
            }
            Ok(outcome) => {
                // **The list is re-read by the core**, so the screen beneath shows what is true
                // now rather than what it read when it opened.
                if let Some(Screen::Trust { view, cursor, .. }) = self.screens.last_mut() {
                    *view = outcome.result.view.clone();
                    *cursor = 0;
                }
                // **prikk's own key-id conflict is the security event** (RFC 063
                // decision 7), and it arrives here rather than from the preview for a
                // removed id, which is not in the list stikk's guard reads.
                self.cards.replace(
                    index,
                    match outcome.result.warning.clone() {
                        Some(warning) => Overlay::TrustConflict { warning },
                        None => Overlay::TrustResult {
                            printed: outcome.result.printed.clone(),
                            // **Core's own comparison of its two reads** (RFC 086 decision 6,
                            // point 2), carried so one title can be drawn from it.
                            changed_the_list: outcome.result.changed_the_list,
                            see_verify: outcome.result.see_verify,
                            stikk_said: outcome.result.stikk_said.clone(),
                            also_trusted_as: outcome.result.also_trusted_as.clone(),
                        },
                    },
                );
            }
        }
    }

    /// The index of the `Loading` overlay waiting on `seq`, or `None` where it has gone.
    fn loading_at(&self, seq: u64) -> Option<usize> {
        self.cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
    }

    /// Toggle the display-only untracked filter on a focused Changes screen (the `u` key; UD-08).
    pub fn toggle_untracked(&mut self) {
        if let Some(Screen::Changes { hide_untracked, .. }) = self.screens.last_mut() {
            *hide_untracked = !*hide_untracked;
            self.hide_untracked_default = *hide_untracked;
            self.flush_session();
        }
    }

    /// Toggle Patch detail's raw view (the `v` key; RFC 035 decision 5) — prikk's own fields for each
    /// operation instead of stikk's rendering of them. **A toggle, never a second read**: both sides
    /// come out of the one report already in hand, which is also the only place an `unresolved_node_id`
    /// is legible rather than apologised for (F6). A no-op on every other screen, as `u` is.
    pub fn toggle_raw(&mut self) {
        match self.screens.last_mut() {
            Some(Screen::PatchDetail { raw, .. })
            | Some(Screen::Compare { raw, .. })
            | Some(Screen::Verify { raw, .. }) => {
                *raw = !*raw;
            }
            _ => {}
        }
    }

    /// Begin the commit flow (`FL-05` step 1; the `C` key; RFC 014 §3). Checked here, before the
    /// message prompt even opens (`C-T4d`): a session that cannot commit sees why immediately, rather
    /// than typing a message only to be refused at confirmation. This is the same
    /// [`stikk_core::capability_gate`] check the palette's `op.commit` entry uses (RFC 014 §6) — the two
    /// must agree.
    pub fn begin_commit(&mut self) {
        self.banner = None;
        let readiness = self.readiness();
        match stikk_core::capability_gate(
            stikk_core::COMMIT_OPERATION,
            stikk_model::RequestCategory::QueueMutation,
            readiness,
        ) {
            Ok(()) => {
                // After the capability check, as the palette orders its reasons (`Action::
                // unavailable_reason`): the two must agree.
                let Some(reff) = self.require_focus() else {
                    return;
                };
                self.push_overlay(Overlay::CommitMessage {
                    reff,
                    typed: String::new(),
                    messages_persist: self.messages_persist(),
                });
            }
            Err(stikk_model::StikkError::NotReady { detail }) => self.banner = Some(detail),
            // `capability_gate` only ever returns `NotReady`; kept exhaustive so a future change to
            // that contract fails here loudly rather than silently swallowing a new error shape.
            Err(other) => self.banner = Some(other.to_string()),
        }
    }

    /// `FL-05` step 2 → 3: the message step finished (`Enter` on [`Overlay::CommitMessage`]) — dispatch
    /// the preview, which does the fresh reads and the cross-ref/clean-worktree prevention (RFC 014
    /// §3).
    ///
    /// **A blank message is still nothing happening**, and `Enter` does nothing, as before
    /// (`UD-01`: required non-empty) — but **what counts as blank is core's** now (RFC 082
    /// decision 7): [`stikk_core::CommitMessage::new`] trims and refuses, so the one rule lives
    /// where the message is recorded rather than in whichever screen typed it.
    fn submit_commit_message(&mut self, reff: String, typed: &str) {
        let Some(message) = stikk_core::CommitMessage::new(typed) else {
            return;
        };
        self.pop_overlay();
        let seq = self.dispatch(RequestKind::CommitPreview { reff, message });
        self.push_overlay(Overlay::Loading {
            what: "commit preview",
            seq,
        });
        self.pending_commit = Some(PendingCommit::AwaitingPreview);
    }

    /// The confirmation step's `Enter`: dispatch confirm+execute with whatever evidence the tier needs.
    /// Tier 2 (commit's own tier) needs only an explicit yes; the typed-name shape stays reachable for
    /// whichever tier-3-typed operation lands next, matching this overlay's general contract (RFC 013
    /// §6) even though nothing at tier 3-typed drives it through `App` yet.
    fn submit_commit_confirmation(&mut self, tier: Tier, typed: &str) {
        // **The message is not here** (RFC 082 decision 7): the token carries what was
        // confirmed, so there is nothing for this step to pass beside it and nothing to get
        // wrong.
        let Some(PendingCommit::Confirming { token }) = self.pending_commit.take() else {
            return; // no commit is actually pending — a stray Enter on a Confirmation this app did not open
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(token.judge_evidence(&evidence), OperationContext::Other) {
            self.pending_commit = Some(PendingCommit::Confirming { token });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::CommitConfirmExecute {
            token,
            readiness,
            evidence,
        });
        self.push_overlay(Overlay::Loading {
            what: "commit",
            seq,
        });
    }

    /// Begin the seal flow (`FL-06` step 1; the `S` key; RFC 016 §5). Checked here, before anything is
    /// dispatched (`C-T4d`), the same [`stikk_core::capability_gate`] check the palette's `op.seal`
    /// entry uses — the two must agree, matching `begin_commit`'s own precedent.
    pub fn begin_seal(&mut self) {
        self.begin_seal_for(None);
    }

    /// As [`Self::begin_seal`], for the branch **prikk's own refusal named** (RFC 074 decision 4).
    ///
    /// `None` is the focused ref, which is every other caller. A `Some` comes from one place: a
    /// refusal card whose message carries prikk's `prikk seal --allow-no-audit --ref <branch>`,
    /// already validated as a ref name by `stikk_core::switch::seal_offer`. The ceremony from here
    /// is the same one in every respect -- the capability gate, the preview, the confirmation that
    /// restates the ref -- so the only thing the refusal decides is *which* branch is offered, and
    /// the reader still consents to it by name.
    pub fn begin_seal_for(&mut self, offered: Option<String>) {
        self.banner = None;
        let readiness = self.readiness();
        match stikk_core::capability_gate(
            SEAL_OPERATION,
            stikk_model::RequestCategory::Publication,
            readiness,
        ) {
            Ok(()) => {
                let reff = match offered {
                    Some(reff) => reff,
                    None => {
                        let Some(reff) = self.require_focus() else {
                            return;
                        };
                        reff
                    }
                };
                let seq = self.dispatch(RequestKind::SealPreview { reff: reff.clone() });
                self.push_overlay(Overlay::Loading {
                    what: "seal preview",
                    seq,
                });
                self.pending_seal = Some(PendingSeal::AwaitingPreview { reff });
            }
            Err(stikk_model::StikkError::NotReady { detail }) => self.banner = Some(detail),
            // `capability_gate` only ever returns `NotReady`; kept exhaustive so a future change to
            // that contract fails here loudly rather than silently swallowing a new error shape.
            Err(other) => self.banner = Some(other.to_string()),
        }
    }

    /// The confirmation step's `Enter` for a pending seal (RFC 016 §5's first act). **Does not**
    /// dispatch anything yet — unlike commit, seal has a second, distinct act still to come (the
    /// no-audit consent, RFC 016 §8), so this only records the evidence and opens
    /// [`Overlay::SealConsent`]. Seal stays untyped (RFC 013 Q3), so `tier`/`typed` are accepted for
    /// shape parity with [`Self::submit_commit_confirmation`] but only `Evidence::ExplicitYes` is
    /// ever produced in practice.
    fn submit_seal_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingSeal::Confirming { token, reff }) = self.pending_seal.take() else {
            return; // no seal is actually pending — a stray Enter on a Confirmation this app did not open
        };
        let _ = (tier, typed); // seal's confirm() evidence is always ExplicitYes (RFC 013 Q3)
        self.pop_overlay();
        self.push_overlay(Overlay::SealConsent {
            reff: reff.clone(),
            acknowledged: false,
        });
        self.pending_seal = Some(PendingSeal::AwaitingConsent { token, reff });
    }

    /// Toggle the seal consent acknowledgement (RFC 016 §8; the Space key) — the only way
    /// `Overlay::SealConsent.acknowledged` ever changes. Reaching this screen implies nothing; only
    /// this explicit act does.
    pub fn toggle_seal_consent(&mut self) {
        if let Some(Overlay::SealConsent { acknowledged, .. }) = self.cards.top_mut() {
            *acknowledged = !*acknowledged;
        }
    }

    /// The consent step's `Enter` (RFC 016 §8's second act): dispatches confirm+execute **only when
    /// acknowledged is true** — an unacknowledged `Enter` does nothing, which is the whole point of
    /// this step existing (cannot be defaulted).
    fn submit_seal_consent(&mut self) {
        let Some(Overlay::SealConsent { acknowledged, .. }) = self.cards.top() else {
            return;
        };
        if !*acknowledged {
            return;
        }
        let Some(PendingSeal::AwaitingConsent { token, reff }) = self.pending_seal.take() else {
            return; // defensive: should not happen if SealConsent is on the stack at all
        };
        // **Read before the card is popped** (RFC 060 decision 3): popping hands the next overlay a
        // reader of its own, and what core is told must be what *this* reader saw.
        let evidence = stikk_core::Evidence::ExplicitYes(self.seen());
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::SealConfirmExecute {
            token: Box::new(token),
            readiness,
            evidence,
            reff,
        });
        self.push_overlay(Overlay::Loading { what: "seal", seq });
    }

    /// **stikk's own words for a row with no tip** (RFC 044 decision 7, following RFC 041
    /// decision 4's precedent). The branch you are on before its first seal names nothing prikk
    /// published, so there is nothing to branch from, tag or close -- and prikk's own answer for
    /// it is *"ref heads/main does not exist in this repository"*, which is false and alarming.
    const UNPUBLISHED_HAS_NO_TIP: &'static str = "this branch has no published history yet \u{2014} there is no tip to branch from, to tag, or \
         to close. Commit and seal on it first.";

    /// **stikk's own words for `x` on a row that is already closed** (RFC 044 §3), read from the
    /// list's own `closed` flag, so prikk is never asked a question stikk already has the answer
    /// to -- and the reader is never shown prikk's *"is already closed"* for a state the picker
    /// was showing them at the moment they pressed the key.
    const ALREADY_CLOSED: &'static str = "this branch is already closed.";

    /// **stikk's own words for `x` on a tag** (RFC 044 decision 4): closing is a branch
    /// operation, and prikk has no delete for either.
    const TAGS_ARE_NOT_CLOSED: &'static str =
        "only a branch can be closed; a tag has no open or closed state, and prikk has no delete.";

    /// Begin creating a branch at the selected ref's tip (the `n` key in the ref picker; RFC 044
    /// decision 4). Opens the name prompt; **nothing is dispatched until a name exists**.
    pub fn begin_create_branch(&mut self) {
        let Some(from_ref) = self.ref_write_source() else {
            return;
        };
        self.pop_overlay(); // the picker closes on its way, as `d` does
        self.push_overlay(Overlay::RefName {
            kind: RefNameKind::Branch,
            source: from_ref,
            typed: String::new(),
        });
    }

    /// Begin creating a tag (the `t` key; RFC 044 decision 4): **at the selected ref's tip** in
    /// the picker, and **at the selected block, by block id**, in History and Block detail. Those
    /// are the two things prikk's `--target` takes (F2), and the key means the one the reader is
    /// looking at.
    pub fn begin_create_tag(&mut self) {
        let target = if matches!(self.cards.top(), Some(Overlay::RefPicker { .. })) {
            let Some(reff) = self.ref_write_source() else {
                return;
            };
            self.pop_overlay();
            reff
        } else {
            if !self.cards.is_empty() || !self.ref_writes_offered() {
                return;
            }
            match self.screens.last() {
                Some(Screen::History { view, cursor, .. }) => {
                    let Some(row) = view.blocks.get(*cursor) else {
                        return;
                    };
                    row.block_id.clone()
                }
                Some(Screen::BlockDetail { view, .. }) => view.row.block_id.clone(),
                _ => return,
            }
        };
        self.push_overlay(Overlay::RefName {
            kind: RefNameKind::Tag,
            source: target,
            typed: String::new(),
        });
    }

    /// Begin closing the selected branch (the `x` key in the ref picker; RFC 044 decision 4).
    ///
    /// **Three answers come from what stikk already knows**, before any preview: a tag cannot be
    /// closed, an already-closed branch says so from the list's own flag, and a row with no
    /// published tip has nothing to close. **The fourth -- closing the branch you are on -- is
    /// core's** ([`stikk_core::CLOSING_THE_CURRENT_BRANCH`]), because only the preview's own read
    /// knows which branch that is at the moment the key is pressed.
    pub fn begin_close_branch(&mut self) {
        // **Neither of these has a key any more** (RFC 061 decision 2): `x` meant *close a branch*
        // in the picker and *remove a key* on Trust, and each is now found by name where it applies
        // (`ref.close`, `trust.remove`). The Trust guard stays, so that `ref.close` run from the
        // palette on the Trust screen still cannot close the branch under it.
        if self.cards.is_empty() && matches!(self.screens.last(), Some(Screen::Trust { .. })) {
            return;
        }
        let Some(name) = self.ref_write_source() else {
            return;
        };
        let flags = self
            .ref_rows
            .iter()
            .find(|entry| entry.name == name)
            .map_or((false, false), |entry| (entry.is_tag(), entry.closed));
        match flags {
            (true, _) => {
                self.banner = Some(Self::TAGS_ARE_NOT_CLOSED.to_string());
                return;
            }
            (_, true) => {
                self.banner = Some(Self::ALREADY_CLOSED.to_string());
                return;
            }
            _ => {}
        }
        self.pop_overlay(); // the picker closes on its way, as `d` does
        self.start_ref_write(RefWriteOp::CloseBranch { name });
    }

    /// The selected published ref the three keys act on, or `None` with stikk's own reason already
    /// in the banner.
    ///
    /// **Everything the three keys share** -- the band, the capability, and the rows that name no
    /// published tip -- so none of them can answer one of those differently from the others.
    fn ref_write_source(&mut self) -> Option<String> {
        self.banner = None;
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        }) = self.cards.top()
        else {
            return None;
        };
        let (cursor, unpublished_main, first_is_unpublished) =
            (*cursor, *unpublished_main, *unpublished_current);
        let name = refs.get(cursor).cloned();
        if !self.ref_writes_offered() {
            return None;
        }
        // The guessed row of an empty picker (RFC 029 Handoff B §4) and the unpublished current
        // branch (RFC 037 decision 3) are the same case here: neither names a published tip.
        if unpublished_main || (first_is_unpublished && cursor == 0) {
            self.banner = Some(Self::UNPUBLISHED_HAS_NO_TIP.to_string());
            return None;
        }
        name
    }

    /// Whether the three ref writes are offered at all: the band first, then the capability.
    ///
    /// **The band comes first** because below it the operations do not exist -- telling a reader
    /// they need a maintainer key for something their prikk cannot do either way would send them
    /// to fix the wrong thing. Above it, [`stikk_core::capability_gate`] is the same check the
    /// palette's own entries use, in stikk's words and **before prikk runs** (decision 2), so
    /// prikk's signature refusal is the fallback and never the first thing a user meets.
    fn ref_writes_offered(&mut self) -> bool {
        self.banner = None;
        if let Some(minor) = self.prikk_minor()
            && minor < stikk_core::REF_WRITES_FROM_MINOR
        {
            self.banner = Some(stikk_core::ref_writes_unavailable(minor));
            return false;
        }
        let readiness = self.readiness();
        match stikk_core::capability_gate(
            stikk_core::CREATE_BRANCH_OPERATION,
            stikk_model::RequestCategory::Publication,
            readiness,
        ) {
            Ok(()) => true,
            Err(stikk_model::StikkError::NotReady { detail }) => {
                self.banner = Some(detail);
                false
            }
            // `capability_gate` only ever returns `NotReady`; kept exhaustive so a future change to
            // that contract fails here loudly rather than silently swallowing a new error shape.
            Err(other) => {
                self.banner = Some(other.to_string());
                false
            }
        }
    }

    /// **stikk's own words for `s` on a tag** (RFC 045 decision 7): a switch moves the current
    /// branch, and a tag is not one.
    const TAGS_ARE_NOT_SWITCHED_TO: &'static str =
        "only a branch can be switched to; a tag names a point in history, not a place to work.";

    /// **stikk's own words for `s` on the branch already current** — the same fact
    /// [`stikk_core::ALREADY_THE_CURRENT_BRANCH`] states, said here so prikk is never asked.
    const ALREADY_HERE: &'static str = stikk_core::ALREADY_THE_CURRENT_BRANCH;

    /// **stikk's own words for `s` on a closed branch**, from the list's own flag — prikk refuses
    /// it too, and being told by the list you are looking at beats being told by a spawn.
    ///
    /// **Core's constant since RFC 083 decision 3**, which put every closed-branch decision in
    /// one place: [`stikk_core::switch_preview`] asks the same question of a list it reads
    /// itself, so the sentence cannot drift between the key and the preview.
    const CLOSED_CANNOT_BE_SWITCHED_TO: &'static str = stikk_core::CLOSED_IS_NOT_SWITCHED_TO;

    /// Begin switching to the selected branch (the `s` key in the ref picker; RFC 045 decision 7).
    ///
    /// **Four answers come from what stikk already knows**, before any preview: a tag cannot be
    /// switched to, a closed branch says so from the list's own flag, the branch already current
    /// says so from orientation, and a row with no published tip has nothing to switch to. The
    /// band is checked first, as RFC 044's keys check theirs.
    pub fn begin_switch_branch(&mut self) {
        let Some(target) = self.switch_target() else {
            return;
        };
        self.pop_overlay(); // the picker closes on its way, as `d` and `n` do
        let seq = self.dispatch(RequestKind::SwitchPreview {
            target: target.clone(),
        });
        self.push_overlay(Overlay::Loading {
            what: "switch preview",
            seq,
        });
        self.pending_switch = Some(PendingSwitch::AwaitingPreview { target });
    }

    /// The branch `s` acts on, or `None` with stikk's own reason already in the banner.
    fn switch_target(&mut self) -> Option<String> {
        self.banner = None;
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        }) = self.cards.top()
        else {
            return None;
        };
        let (cursor, unpublished_main, first_is_unpublished) =
            (*cursor, *unpublished_main, *unpublished_current);
        let name = refs.get(cursor).cloned();
        if let Some(minor) = self.prikk_minor()
            && minor < stikk_core::SWITCH_FROM_MINOR
        {
            self.banner = Some(stikk_core::switch_unavailable(minor));
            return None;
        }
        // A switch needs read-write and no key (RFC 045 decision 2) — the gate reads that from
        // `Materialization` itself, so read-only is the only session this refuses.
        let readiness = self.readiness();
        if let Err(error) = stikk_core::capability_gate(
            stikk_core::SWITCH_OPERATION,
            stikk_model::RequestCategory::Materialization,
            readiness,
        ) {
            self.banner = Some(error.to_string());
            return None;
        }
        if unpublished_main || (first_is_unpublished && cursor == 0) {
            self.banner = Some(Self::UNPUBLISHED_HAS_NO_TIP.to_string());
            return None;
        }
        let name = name?;
        // **By the name, so a closed current branch still answers *already here*** (RFC 084
        // decision 2). This compared a whole `CurrentBranch::Branch`, which a `Closed` of the same
        // name is not equal to -- a reader asking to switch to the branch they are already on would
        // have been told it is closed instead, which is true and not an answer to what they asked.
        // The parse stays, and still ends the switch for a name no ref name could be.
        let parsed = stikk_model::RefName::parse(&name).ok()?;
        if self.current_branch_name().as_deref() == Some(parsed.as_str()) {
            self.banner = Some(Self::ALREADY_HERE.to_string());
            return None;
        }
        match self
            .ref_rows
            .iter()
            .find(|entry| entry.name == name)
            .map_or((false, false), |entry| (entry.is_tag(), entry.closed))
        {
            (true, _) => {
                self.banner = Some(Self::TAGS_ARE_NOT_SWITCHED_TO.to_string());
                None
            }
            (_, true) => {
                self.banner = Some(Self::CLOSED_CANNOT_BE_SWITCHED_TO.to_string());
                None
            }
            _ => Some(name),
        }
    }

    /// **The five sentences `M` declines with live in `stikk-core`** (RFC 047 Handoff B §2).
    ///
    /// The preview re-checks every one of these against freshly read state, because the current
    /// branch or the queue can change between the view opening and the confirmation. Two copies
    /// of the same sentence are two things that can drift, and the one that drifts is the one
    /// the reader sees less often -- so there is one copy, and this key and that preview answer
    /// from it.
    /// **stikk's own words for `M` with nothing marked** -- `d`'s sentence, for `d`'s reason.
    const NOTHING_IS_MARKED: &'static str = "mark a branch with m first";

    /// Open the Merge plan for *the marked branch into the selected one* (the `M` key; RFC 047
    /// decision 4).
    ///
    /// **Every guard answers from what stikk already holds** (decision 5): the band from
    /// orientation, the current branch and the queue from the same read, closed and tag from the
    /// ref list the picker is drawn from. None of them spawns prikk, so a merge stikk will not
    /// show costs nothing to be told about.
    pub fn begin_merge_plan(&mut self) {
        let Some((into, from)) = self.merge_pair() else {
            return;
        };
        self.pop_overlay(); // the picker closes on its way, as `d` and `s` do
        let seq = self.dispatch(RequestKind::MergePlan { into, from });
        self.screens.push(Screen::Loading {
            what: "merge plan",
            seq,
        });
    }

    /// Open the path prompt for a bundle file (the `i` key; RFC 050 decision 3).
    ///
    /// **Wherever a repository is open**, not only in the ref picker: a bundle arrives from
    /// outside the repository and belongs to no ref, so there is no row for it to hang off.
    ///
    /// **The band answers before the prompt**, from orientation and without spawning anything:
    /// asking a reader to type a path and then telling them this prikk cannot read it would
    /// waste the typing.
    pub fn begin_open_bundle(&mut self) {
        self.banner = None;
        if !self.cards.is_empty() {
            return;
        }
        if let Some(minor) = self.prikk_minor()
            && minor < stikk_core::BUNDLE_FROM_MINOR
        {
            self.banner = Some(stikk_core::bundle_unavailable(minor));
            return;
        }
        self.push_overlay(Overlay::BundlePath {
            typed: String::new(),
        });
    }

    /// The bundle path prompt's `Enter` (RFC 050 decision 3). **An empty path is not sent** --
    /// the same rule the name prompt applies, for the same reason: there is nothing to ask prikk.
    ///
    /// **The path is resolved here, on the UI thread**, against the directory stikk was started
    /// in -- the process's own working directory, which stikk never changes. Resolving here and
    /// passing the result means the worker runs, and the view shows, one string.
    fn submit_bundle_path(&mut self, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        self.pop_overlay();
        // `std::path::absolute` joins and tidies **without touching the filesystem**:
        // `canonicalize` would fail on a path that does not exist, and *this file is not there*
        // is prikk's answer to give, in prikk's words, not a shape stikk invents before asking.
        let path = std::path::Path::new(typed);
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let seq = self.dispatch(RequestKind::OpenBundle { path });
        self.screens.push(Screen::Loading {
            what: "bundle",
            seq,
        });
    }

    /// The pair `M` means -- **the marked branch into the selected one** -- or `None` with
    /// stikk's own reason already in the banner.
    fn merge_pair(&mut self) -> Option<(String, String)> {
        self.banner = None;
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        }) = self.cards.top()
        else {
            return None;
        };
        let (cursor, unpublished_main, first_is_unpublished) =
            (*cursor, *unpublished_main, *unpublished_current);
        let into = refs.get(cursor).cloned();
        // **The band first**, as `s` and RFC 044's keys check theirs: below it the operation does
        // not exist, and a sentence about marking a branch would send the reader to fix the
        // wrong thing.
        if let Some(minor) = self.prikk_minor()
            && minor < stikk_core::MERGE_FROM_MINOR
        {
            self.banner = Some(stikk_core::merge_unavailable(minor));
            return None;
        }
        // The guessed row of an empty picker and the unpublished current branch name no
        // published tip, so neither side can be one (RFC 037 B).
        if unpublished_main || (first_is_unpublished && cursor == 0) {
            self.banner = Some(Self::UNPUBLISHED_HAS_NO_TIP.to_string());
            return None;
        }
        let into = into?;
        let Some(from) = self.marked_ref.clone() else {
            self.banner = Some(Self::NOTHING_IS_MARKED.to_string());
            return None;
        };
        if from == into {
            self.banner = Some(stikk_core::THE_SAME_BRANCH_TWICE.to_string());
            return None;
        }
        // **Both sides**, against the list the picker is drawn from: a tag or a closed branch is
        // no more mergeable for being the marked one.
        for name in [&into, &from] {
            match self
                .ref_rows
                .iter()
                .find(|entry| &entry.name == name)
                .map_or((false, false), |entry| (entry.is_tag(), entry.closed))
            {
                (true, _) => {
                    self.banner = Some(stikk_core::TAGS_ARE_NOT_MERGED.to_string());
                    return None;
                }
                (_, true) => {
                    self.banner = Some(stikk_core::CLOSED_IS_NOT_MERGED.to_string());
                    return None;
                }
                _ => {}
            }
        }
        // **F3 and F4, and only about `into`.** Both are facts about the branch being merged
        // *into*; the branch merged *from* is read, not moved, and neither applies to it.
        //
        // **The version gate is core's own** (RFC 063 decision 2): from prikk 0.56 that merge
        // writes this worktree, which is what the guard protected against, so it is offered. The
        // answer comes from `stikk_core::into_current_branch` rather than being decided again
        // here — this copy of the guard is the one that would drift.
        if stikk_core::into_current_branch(
            self.prikk_minor().unwrap_or_default(),
            &into,
            &self.current_branch(),
        ) == stikk_core::IntoCurrentBranch::LeavesTheWorktreeBehind
        {
            self.banner = Some(stikk_core::INTO_THE_CURRENT_BRANCH.to_string());
            return None;
        }
        if let OrientationState::Loaded(view) = &self.state
            && view.queued_patches > 0
            && view.queued_target.as_deref() == Some(into.as_str())
        {
            self.banner = Some(stikk_core::WORK_IS_QUEUED_FOR_INTO.to_string());
            return None;
        }
        Some((into, from))
    }

    /// Begin the merge the open Merge plan describes (`Enter`; RFC 047 decision 6).
    ///
    /// **Only from a `Confluent` plan.** prikk merges nothing else, so a confirmation for any
    /// other outcome would be a question whose only answer is a refusal; the banner says which
    /// word prikk used instead.
    pub fn begin_merge(&mut self) {
        self.banner = None;
        let Some(Screen::MergePlan { view, .. }) = self.screens.last() else {
            return;
        };
        if !view.outcome.is_confluent() {
            self.banner = Some(stikk_core::not_confluent(view.outcome));
            return;
        }
        let shown_baseline = view.baseline_short();
        let target = stikk_core::MergeTarget {
            baseline: view.baseline.clone(),
            into: view.into.clone(),
            from: view.from.clone(),
        };
        let seq = self.dispatch(RequestKind::MergePreview {
            target: target.clone(),
            shown_baseline,
        });
        self.push_overlay(Overlay::Loading {
            what: "merge preview",
            seq,
        });
        self.pending_merge = Some(PendingMerge::AwaitingPreview { target });
    }

    /// Begin the import the open Bundle view describes (the `I` key; RFC 050 decision 4).
    ///
    /// **Only where the view has prikk's verification and its tip line** (§3b): without the tip
    /// there is no older-bundle guard, and an import with no guard is the one F2 measured. The
    /// view does not advertise `I` in that state either, so this is the same answer twice --
    /// here because a key must not act on a screen that does not offer it.
    pub fn begin_import(&mut self) {
        self.banner = None;
        let Some(Screen::Bundle { view, .. }) = self.screens.last() else {
            return;
        };
        let stikk_core::BundleOpened::Read(view) = view.as_ref() else {
            return;
        };
        let Some(received) = view.received_branch() else {
            return;
        };
        // **The key does nothing where prikk says the import would be refused** (RFC 063
        // decision 6): the card says so and lists prikk's own sentences, and the view and the
        // key agree, as they already do for a bundle whose tip stikk could not read.
        if view
            .preview
            .import_refusals
            .as_deref()
            .is_some_and(|refusals| !refusals.is_empty())
        {
            return;
        }
        let target = stikk_core::ImportTarget {
            path: std::path::PathBuf::from(&view.path),
            received,
        };
        let seq = self.dispatch(RequestKind::ImportPreview {
            target: target.clone(),
        });
        self.push_overlay(Overlay::Loading {
            what: "import preview",
            seq,
        });
        self.pending_import = Some(PendingImport::AwaitingPreview { target });
    }

    /// The confirmation step's `Enter` for a pending import: Tier Two, and no key.
    fn submit_import_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingImport::Confirming { token, target }) = self.pending_import.take() else {
            return; // no import is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(
            stikk_core::judge_evidence(&token, &evidence),
            OperationContext::Other,
        ) {
            self.pending_import = Some(PendingImport::Confirming { token, target });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::ImportConfirmExecute {
            token,
            readiness,
            evidence,
            target: target.clone(),
        });
        self.push_overlay(Overlay::Loading {
            what: "import",
            seq,
        });
        self.pending_import = Some(PendingImport::Executing { target });
    }

    /// Answers [`RequestKind::ImportPreview`]. A block is a banner; the Bundle view stays open
    /// underneath it, which is where the reader can see prikk's own words.
    fn apply_import_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::ImportPreview>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale: the reader navigated away before the preview resolved
        };
        let pending = self.pending_import.take();
        match result {
            Ok(stikk_core::ImportPreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            // **prikk says it would refuse this import** (RFC 063 decision 6). The bundle card
            // lists these already and does not offer Import, so this is the case where the
            // answer changed between opening the card and asking: stikk's own lead, then
            // prikk's sentences verbatim.
            Ok(stikk_core::ImportPreview::WouldRefuse(refusals)) => {
                self.cards.remove(index);
                self.banner = Some(stikk_core::would_refuse_the_import(&refusals));
            }
            // **A seal that does not verify against the key trusted under its id**, at
            // 0.56–0.57, where prikk refuses the import but does not yet list its refusals in
            // full: the same card the bundle view opens, so one event is one card.
            Ok(stikk_core::ImportPreview::InvalidSeal(warning)) => {
                self.cards
                    .replace(index, Overlay::TrustConflict { warning });
            }
            Ok(stikk_core::ImportPreview::Ready { token }) => {
                let Some(PendingImport::AwaitingPreview { target }) = pending else {
                    self.cards.remove(index);
                    return; // defensive: nothing to confirm without this
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_import = Some(PendingImport::Confirming { token, target });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// Answers [`RequestKind::ImportConfirmExecute`].
    ///
    /// On success: prikk's lines verbatim on the result card, the ref lists re-read, and
    /// **focus moves to the received branch with its History open** (`FR-091`). Unlike a merge,
    /// this is a move the reader asked for: they pointed stikk at a file and said import it,
    /// and what arrived is a branch they have never seen. Leaving them on the Bundle view
    /// would make them go and find it.
    fn apply_import_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::BundleImport>>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        let target = match self.pending_import.take() {
            Some(
                PendingImport::Executing { target } | PendingImport::Confirming { target, .. },
            ) => Some(target),
            Some(PendingImport::AwaitingPreview { .. }) | None => None,
        };
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::BundleImport::Done(printed) => {
                    self.cards.replace(index, Overlay::ImportResult { printed });
                    if let Some(target) = target {
                        self.clear_ref_mark_on_ref_change(&target.received);
                        self.ref_focus = RefFocus::Ref(target.received.clone());
                        let seq = self.dispatch(RequestKind::History {
                            reff: target.received,
                        });
                        self.screens.push(Screen::Loading {
                            what: "history",
                            seq,
                        });
                    }
                    self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
                    self.dispatch(RequestKind::Refs);
                }
                // The band is checked before the key offers anything, so this is only reachable
                // if prikk changed under the session.
                stikk_prikk::BundleImport::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::bundle_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// Begin exporting the selected branch (the `E` key in the ref picker; RFC 050 decision 5).
    ///
    /// **Four rows are declined from what stikk already holds**, before any preview: a tag, a
    /// received ref, a closed branch and the unpublished row. The preview re-asks them all from
    /// freshly read refs, because a branch can be closed between this key and the confirmation
    /// -- so these are the picker's copy of one rule, not a second rule.
    pub fn begin_export(&mut self) {
        self.banner = None;
        if let Some(minor) = self.prikk_minor()
            && minor < stikk_core::BUNDLE_FROM_MINOR
        {
            self.banner = Some(stikk_core::export_unavailable(minor));
            return;
        }
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        }) = self.cards.top()
        else {
            return;
        };
        // **The guessed row of an empty picker and the unpublished current branch are one
        // case**, as they are for the ref writes: neither names a published tip, and a closure
        // of nothing is not a bundle.
        if *unpublished_main || (*unpublished_current && *cursor == 0) {
            self.banner = Some(stikk_core::UNPUBLISHED_IS_NOT_EXPORTED.to_string());
            return;
        }
        let Some(reff) = refs.get(*cursor).cloned() else {
            return;
        };
        let Some(entry) = self.ref_rows.iter().find(|entry| entry.name == reff) else {
            // In the picker but not in the rows is the unpublished case again.
            self.banner = Some(stikk_core::UNPUBLISHED_IS_NOT_EXPORTED.to_string());
            return;
        };
        if entry.is_tag() {
            self.banner = Some(stikk_core::TAGS_ARE_NOT_EXPORTED.to_string());
            return;
        }
        if entry.received {
            self.banner = Some(stikk_core::RECEIVED_IS_NOT_EXPORTED.to_string());
            return;
        }
        if entry.closed {
            self.banner = Some(stikk_core::CLOSED_IS_NOT_EXPORTED.to_string());
            return;
        }
        // **The suggestion uses the ref pointer the picker already holds**, so no read is spent
        // on a prompt the reader may cancel. It is a display id either way: the card reads the
        // tip again from `history`, which is the value prikk would name.
        let suggested = stikk_core::suggested_destination(&self.repo, &reff, &entry.id);
        self.pop_overlay(); // the picker closes on its way, as `n`, `t` and `M` do
        self.push_overlay(Overlay::ExportPath {
            reff,
            typed: suggested.display().to_string(),
        });
    }

    /// The export prompt's `Enter` (RFC 050 decision 5). **An empty path is not sent**, and the
    /// path is resolved here, as the open prompt's is.
    fn submit_export_path(&mut self, reff: String, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        self.pop_overlay();
        let output = std::path::Path::new(typed);
        let output = std::path::absolute(output).unwrap_or_else(|_| output.to_path_buf());
        let target = stikk_core::ExportTarget { reff, output };
        let seq = self.dispatch(RequestKind::ExportPreview {
            target: target.clone(),
        });
        self.push_overlay(Overlay::Loading {
            what: "export preview",
            seq,
        });
        self.pending_export = Some(PendingExport::AwaitingPreview { target });
    }

    /// The confirmation step's `Enter` for a pending export: Tier Two, and no key.
    fn submit_export_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingExport::Confirming { token, target }) = self.pending_export.take() else {
            return; // no export is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(
            stikk_core::judge_evidence(&token, &evidence),
            OperationContext::Other,
        ) {
            self.pending_export = Some(PendingExport::Confirming { token, target });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::ExportConfirmExecute {
            token,
            readiness,
            evidence,
            target,
        });
        self.push_overlay(Overlay::Loading {
            what: "export",
            seq,
        });
        self.pending_export = Some(PendingExport::Executing);
    }

    /// `F` in Block detail (RFC 053 decision 3): save the file the cursor is on.
    ///
    /// **Nothing is spawned by any of the answers below** — the band, the missing list and the
    /// cursor-on-a-patch case are all decided from what Block detail already read.
    pub fn begin_save_file(&mut self) {
        let Some(Screen::BlockDetail { view, cursor, .. }) = self.screens.last() else {
            return;
        };
        if let Some(reason) = self.files_unavailable_reason() {
            self.banner = Some(reason);
            return;
        }
        if let Some(reason) = view.state.unreported_reason() {
            self.banner = Some(stikk_core::no_files_to_save(&reason));
            return;
        }
        let Some(path) = stikk_core::block_cursor_file(view, *cursor) else {
            // **The cursor is on a patch** (or past the end): `F` saves a file, and saying which
            // is better than saving whatever happens to be first.
            self.banner = Some(stikk_core::F_SAVES_A_FILE.to_string());
            return;
        };
        let (path, block) = (path.to_string(), view.row.block_id.clone());
        let suggested = stikk_core::suggested_file_destination(&self.repo, &path, &block);
        self.push_overlay(Overlay::SavePath {
            what: SavePathKind::File {
                block,
                path: path.clone(),
            },
            heading: path,
            typed: suggested.display().to_string(),
        });
    }

    /// `A` in Block detail (RFC 053 decision 3): save every file at this block.
    pub fn begin_save_all(&mut self) {
        let Some(Screen::BlockDetail { view, .. }) = self.screens.last() else {
            return;
        };
        if let Some(reason) = self.files_unavailable_reason() {
            self.banner = Some(reason);
            return;
        }
        if let Some(reason) = view.state.unreported_reason() {
            self.banner = Some(stikk_core::no_files_to_save(&reason));
            return;
        }
        let block = view.row.block_id.clone();
        let suggested = stikk_core::suggested_all_destination(&self.repo, &block);
        self.push_overlay(Overlay::SavePath {
            heading: stikk_core::block_short(&block),
            what: SavePathKind::All { block },
            typed: suggested.display().to_string(),
        });
    }

    /// stikk's own sentence below the band, or `None` in it — read from the Orientation this
    /// session already holds, so neither key handshakes (`C-T4d`).
    fn files_unavailable_reason(&self) -> Option<String> {
        let minor = self.prikk_minor()?;
        (minor < stikk_core::FILES_FROM_MINOR).then(|| stikk_core::files_unavailable(minor))
    }

    /// The save prompt's `Enter`. **An empty path is not sent**, and the path is resolved here,
    /// as the export prompt's is — the seam takes absolute paths only.
    fn submit_save_path(&mut self, what: SavePathKind, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        self.pop_overlay();
        let resolved = std::path::Path::new(typed);
        let resolved = std::path::absolute(resolved).unwrap_or_else(|_| resolved.to_path_buf());
        let (target, kind) = match what {
            SavePathKind::File { block, path } => {
                let target = stikk_core::SaveFileTarget {
                    block,
                    path,
                    output: resolved,
                };
                (
                    SaveTarget::File(target.clone()),
                    RequestKind::SaveFilePreview { target },
                )
            }
            SavePathKind::All { block } => {
                let target = stikk_core::SaveAllTarget {
                    block,
                    dir: resolved,
                };
                (
                    SaveTarget::All(target.clone()),
                    RequestKind::SaveAllPreview { target },
                )
            }
        };
        let seq = self.dispatch(kind);
        self.push_overlay(Overlay::Loading {
            what: "save preview",
            seq,
        });
        self.pending_save = Some(PendingSave::AwaitingPreview(target));
    }

    /// The confirmation step's `Enter` for a pending save: Tier Two, and no key.
    fn submit_save_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingSave::Confirming { token, target }) = self.pending_save.take() else {
            return; // no save is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(
            stikk_core::judge_evidence(&token, &evidence),
            OperationContext::Other,
        ) {
            self.pending_save = Some(PendingSave::Confirming { token, target });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let kind = match target.clone() {
            SaveTarget::File(target) => RequestKind::SaveFileConfirmExecute {
                token,
                readiness,
                evidence,
                target,
            },
            SaveTarget::All(target) => RequestKind::SaveAllConfirmExecute {
                token,
                readiness,
                evidence,
                target,
            },
        };
        let seq = self.dispatch(kind);
        self.push_overlay(Overlay::Loading { what: "save", seq });
        self.pending_save = Some(PendingSave::Executing(target));
    }

    /// `U` in History on the selected block, or in Block detail (RFC 058 decision 5).
    ///
    /// **Four answers come before anything is dispatched** (`C-T4d`), each from what this session
    /// already holds: the AUTHOR gate commit's own key takes, the band, a History that is not
    /// showing prikk's current branch (decision 3), and a lineage with no block under the cursor.
    /// The seven guards are the preview's, because only its own reads know the worktree and the
    /// queue at the moment the key was pressed.
    pub fn begin_undo_block(&mut self) {
        self.banner = None;
        if !self.cards.is_empty() {
            return;
        }
        // The same gate `undo_confirm_and_execute` takes, with commit's category, so the key and
        // the palette entry and the execution all refuse for one reason (§3.2).
        let readiness = self.readiness();
        if let Err(error) = stikk_core::capability_gate(
            stikk_core::UNDO_OPERATION,
            stikk_model::RequestCategory::QueueMutation,
            readiness,
        ) {
            self.banner = Some(match error {
                stikk_model::StikkError::NotReady { detail } => detail,
                other => other.to_string(),
            });
            return;
        }
        if let Some(minor) = self.prikk_minor()
            && minor < stikk_core::UNDO_FROM_MINOR
        {
            self.banner = Some(stikk_core::undo_unavailable(minor));
            return;
        }
        let Some((reff, block)) = self.selected_block() else {
            // **The palette can reach this key from anywhere** (RFC 007's whole point), and an
            // undo needs a block. Saying which is better than doing nothing.
            self.banner = Some(Self::UNDO_NEEDS_A_BLOCK.to_string());
            return;
        };
        // **Decision 3**: the undo is offered on the branch the repository is on, and the ref this
        // History is showing need not be that one. prikk's own `current branch`, from the
        // Orientation this session already read — never `.prikk/current-branch` (`CON-1`).
        let current = self.current_branch();
        // **By the name** (RFC 084 decision 2), for the reason the switch key's own check gives:
        // comparing a built `Branch` would have read a closed current branch as *not this ref* for
        // the very ref it names, and sent the reader core's sentence about a branch nobody named.
        if self.current_branch_name().as_deref() != Some(reff.as_str()) {
            // **Which of the two sentences is core's to decide** (review §2.3). This check is
            // reached before `undo_preview`, so core's sentence for an unnamed current branch
            // cannot be the one a reader meets unless this says it too -- a reader on a closed
            // branch, which prikk reports as no branch at all, was told to switch to a branch
            // nobody can name. The program keeps its own check of *whether* this ref is the
            // current branch, and asks core *what to say*.
            self.banner = Some(stikk_core::not_on_this_branch(&current).to_string());
            return;
        }
        self.push_overlay(Overlay::UndoMessage {
            block: block.block_id.clone(),
            typed: stikk_core::prefilled_undo_message(&block),
        });
    }

    /// The ref the current screen is showing and the block the cursor is on — History's selected
    /// row, or Block detail's own block. `None` on any other screen, and on a History with no
    /// block under the cursor.
    fn selected_block(&self) -> Option<(String, stikk_prikk::BlockRow)> {
        match self.screens.last() {
            Some(Screen::History { view, cursor, .. }) => {
                Some((view.reff.clone(), view.blocks.get(*cursor).cloned()?))
            }
            Some(Screen::BlockDetail { view, reff, .. }) => Some((reff.clone(), view.row.clone())),
            _ => None,
        }
    }

    /// The undo's message prompt finished (decision 5). **An empty message keeps the prompt
    /// open**, as commit's does — prikk refuses an empty message, and the prefill is right there
    /// to edit.
    fn submit_undo_message(&mut self, block: String, typed: &str) {
        let message = typed.trim().to_string();
        if message.is_empty() {
            return;
        }
        self.pop_overlay();
        let seq = self.dispatch(RequestKind::UndoPreview { block, message });
        self.push_overlay(Overlay::Loading {
            what: "undo preview",
            seq,
        });
        self.pending_undo = Some(PendingUndo::AwaitingPreview);
    }

    /// The confirmation step's `Enter` for a pending undo: Tier Three, so an explicit yes.
    fn submit_undo_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingUndo::Confirming { token }) = self.pending_undo.take() else {
            return; // no undo is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(token.judge_evidence(&evidence), OperationContext::Other) {
            self.pending_undo = Some(PendingUndo::Confirming { token });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::UndoConfirmExecute {
            token,
            readiness,
            evidence,
        });
        self.push_overlay(Overlay::Loading { what: "undo", seq });
        self.pending_undo = Some(PendingUndo::Executing);
    }

    /// Answers [`RequestKind::UndoPreview`]: the card, or stikk's own reason in a banner — a
    /// blocked preview is not an error and never passes through `present()` (`C-T4d`).
    fn apply_undo_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::UndoPreviewOutcome>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        self.pending_undo = None;
        match result {
            Ok(stikk_core::UndoPreviewOutcome::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            Ok(stikk_core::UndoPreviewOutcome::Ready { token, .. }) => {
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_undo = Some(PendingUndo::Confirming { token });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Commit);
            }
        }
    }

    /// Answers [`RequestKind::UndoConfirmExecute`] — the one response that can carry a worktree
    /// stikk itself changed.
    ///
    /// **Both outcomes re-read the Orientation**: a recorded undo queued a patch, and a stopped
    /// one left the worktree changed, so neither leaves the session's own facts as they were.
    fn apply_undo_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_core::UndoResult>>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        self.pending_undo = None;
        match result {
            Ok(outcome) => {
                let overlay = match outcome.result {
                    stikk_core::UndoResult::Done(result) => Overlay::UndoRecorded { result },
                    stikk_core::UndoResult::Stopped(stopped) => Overlay::UndoStopped {
                        changed: stopped.changed,
                        text: stikk_core::stopped_text(&stopped.cause),
                    },
                };
                self.cards.replace(index, overlay);
                self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Commit);
            }
        }
    }

    /// Answers either save preview: the card, or stikk's own reason.
    fn apply_save_preview(
        &mut self,
        seq: u64,
        blocked: Option<String>,
        token: Option<Box<stikk_core::PreviewToken>>,
        error: Option<stikk_model::StikkError>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        let pending = self.pending_save.take();
        if let Some(error) = error {
            self.cards.remove(index);
            self.surface(&error, OperationContext::Bundle);
            return;
        }
        if let Some(reason) = blocked {
            self.cards.remove(index);
            self.banner = Some(reason);
            return;
        }
        let (Some(token), Some(PendingSave::AwaitingPreview(target))) = (token, pending) else {
            self.cards.remove(index);
            return; // defensive
        };
        self.cards.replace(
            index,
            Overlay::Confirmation {
                summary: Box::new(token.summary().clone()),
                tier: token.tier(),
                typed: String::new(),
                error: None,
            },
        );
        self.pending_save = Some(PendingSave::Confirming { token, target });
    }

    /// Answers [`RequestKind::SaveFileConfirmExecute`]. **Nothing is re-read**: nothing in the
    /// repository changed (RFC 053 decision 6).
    fn apply_save_file_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::FileSaved>>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        let pending = self.pending_save.take();
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::FileSaved::Done => {
                    let Some(PendingSave::Executing(SaveTarget::File(target))) = pending else {
                        self.cards.remove(index);
                        return; // defensive
                    };
                    self.cards.replace(
                        index,
                        Overlay::SaveResult {
                            saved: stikk_core::Saved::file(&target),
                        },
                    );
                }
                stikk_prikk::FileSaved::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::files_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// Answers [`RequestKind::SaveAllConfirmExecute`].
    fn apply_save_all_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::Extracted>>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        let pending = self.pending_save.take();
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::Extracted::Read(report) => {
                    let Some(PendingSave::Executing(SaveTarget::All(target))) = pending else {
                        self.cards.remove(index);
                        return; // defensive
                    };
                    self.cards.replace(
                        index,
                        Overlay::SaveResult {
                            saved: stikk_core::Saved::all(&target, &report),
                        },
                    );
                }
                stikk_prikk::Extracted::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::files_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// Answers [`RequestKind::ExportPreview`]. A block is a banner: the reader is back where
    /// they were, with stikk's reason and the path still theirs to change.
    fn apply_export_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::ExportPreview>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        let pending = self.pending_export.take();
        match result {
            Ok(stikk_core::ExportPreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            Ok(stikk_core::ExportPreview::Ready { token }) => {
                let Some(PendingExport::AwaitingPreview { target }) = pending else {
                    self.cards.remove(index);
                    return; // defensive
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_export = Some(PendingExport::Confirming { token, target });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// Answers [`RequestKind::ExportConfirmExecute`]. prikk's lines verbatim, and **nothing in
    /// the repository is re-read**: an export changes no ref, no block and no file of the
    /// repository's -- it writes one file outside it.
    fn apply_export_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::BundleExport>>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        self.pending_export = None;
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::BundleExport::Done(printed) => {
                    self.cards.replace(index, Overlay::ExportResult { printed });
                }
                stikk_prikk::BundleExport::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::export_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// The confirmation step's `Enter` for a pending merge: Tier Three, as seal's is.
    fn submit_merge_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingMerge::Confirming { token, target }) = self.pending_merge.take() else {
            return; // no merge is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(
            stikk_core::judge_evidence(&token, &evidence),
            OperationContext::Other,
        ) {
            self.pending_merge = Some(PendingMerge::Confirming { token, target });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::MergeConfirmExecute {
            token,
            readiness,
            evidence,
            target: target.clone(),
        });
        self.push_overlay(Overlay::Loading { what: "merge", seq });
        self.pending_merge = Some(PendingMerge::Executing { target });
    }

    /// Answers [`RequestKind::MergePreview`]. A block is a banner; the plan view stays open
    /// underneath it, which is where the reader can see prikk's own reasoning.
    fn apply_merge_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::MergePreview>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale: the reader navigated away before the preview resolved
        };
        let pending = self.pending_merge.take();
        match result {
            Ok(stikk_core::MergePreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            Ok(stikk_core::MergePreview::Ready { token }) => {
                let Some(PendingMerge::AwaitingPreview { target }) = pending else {
                    self.cards.remove(index);
                    return; // defensive: nothing to confirm without this
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_merge = Some(PendingMerge::Confirming { token, target });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::MergePlan);
            }
        }
    }

    /// Answers [`RequestKind::MergeConfirmExecute`].
    ///
    /// On success: prikk's lines verbatim on the result card, then **the ref lists and any open
    /// History are re-read**. **Focus does not move** — unlike a switch, a merge changes no file
    /// and the reader is still working wherever they were; the card's own line says how to go to
    /// the merged branch if they want to.
    fn apply_merge_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::MergeResult>>,
    ) {
        let Some(index) = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq))
        else {
            return; // stale
        };
        let target = match self.pending_merge.take() {
            Some(PendingMerge::Executing { target } | PendingMerge::Confirming { target, .. }) => {
                Some(target)
            }
            Some(PendingMerge::AwaitingPreview { .. }) | None => None,
        };
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::MergeResult::Done(printed) => {
                    self.cards.replace(index, Overlay::MergeResult { printed });
                    // **The branch merged into gained a block**, so a History of it is now
                    // short by one. Every other screen shows something this did not touch.
                    if let Some(target) = &target
                        && let Some(Screen::History { view, .. }) = self.screens.last()
                        && view.reff == target.into
                    {
                        let seq = self.dispatch(RequestKind::History {
                            reff: target.into.clone(),
                        });
                        if let Some(Screen::History { refreshing, .. }) = self.screens.last_mut() {
                            *refreshing = Some(seq);
                        }
                    }
                    self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
                    self.dispatch(RequestKind::Refs);
                }
                // The band is checked before the key offers anything, so this is only reachable
                // if prikk changed under the session.
                stikk_prikk::MergeResult::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::merge_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::MergePlan);
            }
        }
    }

    /// prikk's current branch, as the last orientation read reported it.
    fn current_branch(&self) -> stikk_model::CurrentBranch {
        match &self.state {
            OrientationState::Loaded(view) => view.current_branch.clone(),
            OrientationState::Loading | OrientationState::Failed(_) => {
                stikk_model::CurrentBranch::NotReported
            }
        }
    }

    /// **The name prikk's current branch has, when prikk named one** (RFC 084 decision 2).
    ///
    /// `Closed` answers with its name, as `Branch` does: a closed current branch is still the branch
    /// the reader is on, and every question the program asks of this one -- *is the ref I am looking
    /// at the branch I am on?* -- has the same answer whether it is closed or not. What *closed*
    /// adds is drawn where the reader is told where they are, not decided here.
    ///
    /// **It is the program's one `match` over the variants, with no `_`,** so a fifth state is a
    /// compile error in this function instead of a silent *prikk named no branch* at each of the
    /// two keys that ask. That is the same rule [`stikk_core::not_on_this_branch`] follows for the
    /// sentence: one question, one place, and the two can never answer differently.
    fn current_branch_name(&self) -> Option<String> {
        match self.current_branch() {
            stikk_model::CurrentBranch::Branch(branch)
            | stikk_model::CurrentBranch::Closed(branch) => Some(branch.as_str().to_string()),
            stikk_model::CurrentBranch::NotReported | stikk_model::CurrentBranch::Unresolved(_) => {
                None
            }
        }
    }

    /// The confirmation step's `Enter` for a pending switch (RFC 045 decision 3): Tier Three, so
    /// an explicit yes and no typed name.
    fn submit_switch_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingSwitch::Confirming { token, target }) = self.pending_switch.take() else {
            return; // no switch is actually pending
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(
            stikk_core::judge_evidence(&token, &evidence),
            OperationContext::Other,
        ) {
            self.pending_switch = Some(PendingSwitch::Confirming { token, target });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::SwitchConfirmExecute {
            token,
            readiness,
            evidence,
            target: target.clone(),
        });
        self.push_overlay(Overlay::Loading {
            what: "switch",
            seq,
        });
        self.pending_switch = Some(PendingSwitch::Executing { target });
    }

    /// The name prompt's `Enter` (RFC 044 decision 5). **An empty name is not sent** -- the one
    /// rule stikk applies to a name -- and a tag goes on to its message prompt before anything is
    /// previewed, because `-m` is part of the call the preview restates.
    fn submit_ref_name(&mut self, kind: RefNameKind, source: String, typed: &str) {
        let typed = typed.trim();
        if typed.is_empty() {
            return;
        }
        let name = format!("{}{typed}", kind.prefix());
        self.pop_overlay();
        match kind {
            RefNameKind::Branch => self.start_ref_write(RefWriteOp::CreateBranch {
                name,
                from_ref: source,
            }),
            RefNameKind::Tag => self.push_overlay(Overlay::TagMessage {
                name,
                target: source,
                typed: String::new(),
            }),
        }
    }

    /// The tag message prompt's `Enter` (RFC 044 decision 5). **Empty is a valid answer**: it
    /// sends no `-m`, which is what prikk does for a tag without a message.
    fn submit_tag_message(&mut self, name: String, target: String, typed: &str) {
        self.pop_overlay();
        self.start_ref_write(RefWriteOp::CreateTag {
            name,
            target,
            message: typed.trim().to_string(),
        });
    }

    /// Dispatch the preview for `op` and park the flow on it.
    fn start_ref_write(&mut self, op: RefWriteOp) {
        let seq = self.dispatch(RequestKind::RefWritePreview { op: op.clone() });
        self.push_overlay(Overlay::Loading {
            what: "ref write preview",
            seq,
        });
        self.pending_ref_write = Some(PendingRefWrite::AwaitingPreview { op });
    }

    /// The confirmation step's `Enter` for a pending ref write (RFC 044; RFC 013 §6). Tier Three,
    /// as seal is, so the evidence is an explicit yes; the typed shape is accepted for parity with
    /// the other two flows and never produced here.
    fn submit_ref_write_confirmation(&mut self, tier: Tier, typed: &str) {
        let Some(PendingRefWrite::Confirming { token, op }) = self.pending_ref_write.take() else {
            return; // no ref write is actually pending -- a stray Enter on a Confirmation this app did not open
        };
        let evidence = match tier {
            Tier::ThreeTyped => stikk_core::Evidence::TypedName(typed.to_string(), self.seen()),
            _ => stikk_core::Evidence::ExplicitYes(self.seen()),
        };
        // **Core judges before the token leaves** (RFC 079 Handoff C §0.4). A wrong or empty
        // typed name used to be found in the worker, with the card already popped and nowhere to
        // say so; now the card stays, keeps what was typed, and shows core's own sentence.
        if !self.evidence_is_enough(
            stikk_core::judge_evidence(&token, &evidence),
            OperationContext::Other,
        ) {
            self.pending_ref_write = Some(PendingRefWrite::Confirming { token, op });
            return;
        }
        self.pop_overlay();
        let readiness = self.readiness();
        let seq = self.dispatch(RequestKind::RefWriteConfirmExecute {
            token,
            readiness,
            evidence,
            op,
        });
        self.push_overlay(Overlay::Loading {
            what: "ref write",
            seq,
        });
    }

    /// **Focus the selected ref and open its history** (the catalog's `ref.open-history`): what
    /// `Enter` on a picker row did before RFC 061, and now its first action.
    fn focus_selected_ref(&mut self) {
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            ..
        }) = self.cards.top()
        else {
            return;
        };
        // **The unpublished current branch needs no case of its own**: RFC 037 Handoff B §3 says
        // selecting it focuses that ref like any other, and it is in `refs`.
        let picked = if *unpublished_main {
            // RFC 029 Handoff B §4: the one row an empty picker offers. It acts like any other
            // pick: prikk reports an unpublished ref's history as empty (exit 0, at 0.28 and
            // 0.42), and the History view says there are no sealed blocks yet.
            Some(DEFAULT_REF.to_string())
        } else {
            refs.get(*cursor).cloned()
        };
        if let Some(name) = picked {
            self.pop_overlay();
            // **The next ref change ends the mark's life** (RFC 041 decision 1). It survives
            // closing and reopening the picker -- that is where both halves of a pair are chosen,
            // so a mark that died on `Esc` could never be paired -- but choosing a different ref
            // means the reader has moved on.
            self.clear_ref_mark_on_ref_change(&name);
            self.ref_focus = RefFocus::Ref(name);
            if matches!(self.screens.last(), Some(Screen::History { .. })) {
                self.screens.pop();
            }
            self.open_history();
        }
    }

    /// The context-sensitive select/drill-in action (the `Enter` key). Overlays take priority.
    ///
    /// **Answers [`Selected`]**: almost always [`Selected::Program`], because the program did the
    /// thing itself; [`Selected::FrontEnd`] only for a row the front end gave the palette, whose
    /// id it hands straight back (review C3).
    pub fn select(&mut self) -> Selected {
        match self.cards.top() {
            // **A row list answers Enter with its row's actions** (RFC 061 decision 3). The picker is
            // an overlay, but its rows are rows: the trap's *"Enter inside an overlay is unchanged"*
            // is about the cards that are read or chosen from, and decision 3 names a ref in the
            // picker as a row kind with eight actions of its own.
            Some(Overlay::RefPicker { .. }) => self.open_action_list(),
            Some(Overlay::ActionList {
                entries,
                cursor,
                readiness,
                ref_focused,
                ..
            }) => {
                let chosen = entries.get(*cursor).copied();
                let (readiness, ref_focused) = (*readiness, *ref_focused);
                if let Some(action) = chosen
                    && action.available(readiness, ref_focused)
                {
                    self.pop_overlay();
                    let _ran = self.run_action(action.id);
                }
            }
            Some(Overlay::Refusal { card, cursor }) => {
                if let Some(step) = card.next_steps.get(*cursor) {
                    let target = step.target;
                    // The branch prikk's refusal named, if it named one (RFC 074 decision 4): read
                    // before the overlay goes, since the card goes with it.
                    let offered = stikk_core::switch::seal_offer(&card.verbatim);
                    self.pop_overlay();
                    match (target, offered) {
                        (NextTarget::OpenView(Target::Seal), Some(reff)) => {
                            self.begin_seal_for(Some(reff));
                        }
                        (target, _) => self.activate(target),
                    }
                }
            }
            Some(Overlay::Stale {
                next_steps, cursor, ..
            }) => {
                if let Some(step) = next_steps.get(*cursor) {
                    let target = step.target;
                    self.pop_overlay();
                    self.activate(target);
                }
            }
            Some(Overlay::Palette { filter, cursor, .. }) => {
                let hits = self.palette_matching(filter);
                if let Some(action) = hits.get(*cursor).copied() {
                    let readiness = self.readiness();
                    if action.available(readiness, self.focused_ref().is_some()) {
                        self.pop_overlay();
                        // **The front end's own row is handed back, not run** (review C3): the
                        // program has no idea what it means, and `run_action` would refuse it.
                        if self.is_front_ends(action.id) {
                            return Selected::FrontEnd(action.id);
                        }
                        self.run_action(action.id);
                    }
                }
            }
            Some(Overlay::Refusals { records, cursor }) => {
                if let Some(record) = records.get(*cursor).cloned() {
                    self.pop_overlay();
                    // Rebuild the card from the remembered refusal (history holds refusals only).
                    let err = stikk_model::StikkError::Refusal {
                        message: record.verbatim.clone(),
                    };
                    if let Presentation::RefusalOverlay(card) =
                        present(&err, record.operation, self.prikk_minor())
                    {
                        self.push_overlay(Overlay::Refusal { card, cursor: 0 });
                    }
                }
            }
            Some(Overlay::CommitMessage { reff, typed, .. }) => {
                let (reff, typed) = (reff.clone(), typed.clone());
                self.submit_commit_message(reff, &typed);
            }
            Some(Overlay::UndoMessage { block, typed }) => {
                let (block, typed) = (block.clone(), typed.clone());
                self.submit_undo_message(block, &typed);
            }
            Some(Overlay::RefName {
                kind,
                source,
                typed,
            }) => {
                let (kind, source, typed) = (*kind, source.clone(), typed.clone());
                self.submit_ref_name(kind, source, &typed);
            }
            Some(Overlay::BundlePath { typed }) => {
                let typed = typed.clone();
                self.submit_bundle_path(&typed);
            }
            Some(Overlay::ExportPath { reff, typed }) => {
                let (reff, typed) = (reff.clone(), typed.clone());
                self.submit_export_path(reff, &typed);
            }
            Some(Overlay::SavePath { what, typed, .. }) => {
                let (what, typed) = (what.clone(), typed.clone());
                self.submit_save_path(what, &typed);
            }
            // **RFC 056's two prompts.** Each checks what was typed in stikk's own words and
            // stays open where the shape is wrong, rather than sending it to prikk to refuse.
            Some(Overlay::TrustPublicKey { typed, .. }) => {
                let typed = typed.clone();
                self.submit_trust_public_key(&typed);
            }
            Some(Overlay::TrustKeyId {
                public_key, typed, ..
            }) => {
                let (public_key, typed) = (public_key.clone(), typed.clone());
                self.submit_trust_key_id(&public_key, &typed);
            }
            Some(Overlay::TagMessage {
                name,
                target,
                typed,
            }) => {
                let (name, target, typed) = (name.clone(), target.clone(), typed.clone());
                self.submit_tag_message(name, target, &typed);
            }
            // Shared by commit (RFC 014 §3, this overlay's first consumer) and seal (RFC 016 §5) —
            // routed by whichever pending flow is actually waiting, never by the overlay's own content
            // (both use tier/typed identically; only what happens next differs). Neither should ever be
            // `Some` at once (each flow pops its own message/consent step before pushing this one), so
            // checking commit first is a tie-break that cannot actually occur, not a real ambiguity.
            Some(Overlay::Confirmation { tier, typed, .. }) => {
                // **Nothing is confirmed from a card whose text has not been on screen** (RFC 060
                // decision 3). The key does nothing and dispatches nothing: the reader has not seen
                // the consequence they would be agreeing to. The confirm line says so, and `↓` is
                // the way on. `stikk_core::confirm` refuses the same thing again, so a renderer that
                // drew the key anyway could not open the gate either.
                if !self.seen_whole_card() {
                    return Selected::Program;
                }
                let (tier, typed) = (*tier, typed.clone());
                if self.pending_commit.is_some() {
                    self.submit_commit_confirmation(tier, &typed);
                } else if self.pending_seal.is_some() {
                    self.submit_seal_confirmation(tier, &typed);
                } else if self.pending_ref_write.is_some() {
                    self.submit_ref_write_confirmation(tier, &typed);
                } else if self.pending_switch.is_some() {
                    self.submit_switch_confirmation(tier, &typed);
                } else if self.pending_merge.is_some() {
                    self.submit_merge_confirmation(tier, &typed);
                } else if self.pending_import.is_some() {
                    self.submit_import_confirmation(tier, &typed);
                } else if self.pending_export.is_some() {
                    self.submit_export_confirmation(tier, &typed);
                } else if self.pending_save.is_some() {
                    self.submit_save_confirmation(tier, &typed);
                } else if self.pending_trust.is_some() {
                    self.submit_trust_confirmation(tier, &typed);
                } else if self.pending_undo.is_some() {
                    self.submit_undo_confirmation(tier, &typed);
                }
            }
            Some(Overlay::SealConsent { .. }) => self.submit_seal_consent(),
            // A commit/seal result is dismissed like any other content overlay — no drill-in.
            Some(
                // **The Glossary scrolls like every other card** (RFC 060 Handoff B): through the
                // shared `Scroll`, which `nav_down`'s first branch moved before this match was
                // reached. Its own offset is gone, and so is the one key that used to reach it.
                Overlay::Glossary
                | Overlay::Operations { .. }
                | Overlay::Loading { .. }
                | Overlay::CommitWouldRefuse { .. }
                | Overlay::CommitWouldRefuseDeclarations { .. }
                | Overlay::CommitResult { .. }
                | Overlay::SealResult { .. }
                | Overlay::RefWriteResult { .. }
                | Overlay::SwitchResult { .. }
                | Overlay::MergeResult { .. }
                | Overlay::ImportResult { .. }
                | Overlay::ExportResult { .. }
                | Overlay::SaveResult { .. }
                | Overlay::UndoRecorded { .. }
                | Overlay::UndoStopped { .. }
                // **The security event takes no `Enter`** (decision 4): there is nothing on it
                // to approve, and `Esc` is the only way out.
                | Overlay::TrustConflict { .. }
                | Overlay::TrustResult { .. },
            )
            | None => {
                // **A card is read, not chosen from** (RFC 061 trap 4): these take no Enter, and the
                // key falls through to the screen under them only when there is no card at all.
                if self.cards.is_empty() {
                    self.open_action_list();
                }
            }
        }
        // **Every other selection is the program's own, and it has just done it.** The one that
        // is not returns above.
        Selected::Program
    }

    /// **Open the selected row** — what `Enter` did before RFC 061, and what `→` does now
    /// (decision 2). The catalog's `row.open`, and the first entry of every row's action list.
    pub fn select_screen_or_row(&mut self) {
        if matches!(self.cards.top(), Some(Overlay::RefPicker { .. })) {
            self.focus_selected_ref();
            return;
        }
        if self.cards.is_empty() {
            self.select_screen();
        }
    }

    fn select_screen(&mut self) {
        match self.screens.last() {
            Some(Screen::History { view, cursor, .. }) => {
                let cursor = *cursor;
                if let Some(row) = view.blocks.get(cursor).cloned() {
                    // The ref this History shows, which the focused ref need not be (§ `reload`).
                    let reff = view.reff.clone();
                    let is_tip = cursor == 0;
                    let seq = self.dispatch(RequestKind::BlockState { reff, row, is_tip });
                    self.screens.push(Screen::Loading {
                        what: "block detail",
                        seq,
                    });
                }
            }
            // RFC 035 §4.1: one patch of this block, rendered **from the report Block detail already
            // read**. No second read, and the label decision 3a may add comes from that same report's
            // patch count — never from inspecting a later patch for a rename (§5 trap 3).
            Some(Screen::BlockDetail { view, cursor, .. }) => {
                let rows = view.patches.rows();
                if let Some(row) = rows.get(*cursor) {
                    // The minor the Orientation read already carries — Patch detail spawns
                    // nothing here, so it must not handshake for it (RFC 043 decision 2).
                    let detail = stikk_core::patch_detail_in_block(
                        &row.patch,
                        &view.row.block_id,
                        &row.message,
                        rows.len(),
                        self.prikk_minor(),
                    );
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    self.screens.push(Screen::PatchDetail {
                        view: detail,
                        raw: false,
                        source: PatchSource::InBlock,
                        refreshing: None,
                        surface,
                    });
                }
            }
            // Nothing to do while a load is pending.
            Some(Screen::Loading { .. }) => {}
            // **`d` opens the per-file content diff** (RFC 038 decision 3) — `Enter` on a Changes
            // row still has nothing to drill into, since the diff is of the whole worktree and not
            // of the selected row.
            Some(Screen::Changes { .. }) => {}
            // RFC 035 §4.2: the selected queued patch, with one `show <patch-id>` read. A queued patch
            // has no block to ask about (F2), so the patch id is the id that resolves the most.
            Some(Screen::Queue { view, cursor, .. }) => {
                if let Some(patch) = view.patches.get(*cursor) {
                    let patch_id = patch.id.clone();
                    let message = patch.detail_message.clone();
                    let seq = self.dispatch(RequestKind::PatchDetail { patch_id, message });
                    self.screens.push(Screen::Loading {
                        what: "patch detail",
                        seq,
                    });
                }
            }
            // Patch detail is the leaf: `v` toggles prikk's own fields, and there is nothing below it.
            Some(Screen::PatchDetail { .. }) => {}
            // Compare is a leaf too: `v` toggles prikk's own fields for the selected entry, and
            // `↑`/`↓` move between entries. There is nothing below an entry to open.
            Some(Screen::Compare { .. }) => {}
            // Verify is a leaf: `v` toggles prikk's own JSON and `r` re-runs it. There is nothing
            // below a verdict to open — and **nothing here acts on it** (RFC 040 decision 4):
            // Verify repairs nothing, clears no lock, and changes nothing at all.
            Some(Screen::Verify { .. }) => {}
            // **The Trust view is a leaf** (RFC 054 decision 2): there is nothing below a key
            // to open. It is no longer read-only -- `a` and `x` write (RFC 056) -- but neither
            // is `Enter`, which would be a write nobody asked for on the selected row.
            Some(Screen::Trust { .. }) => {}
            // **`Enter` is the merge** (RFC 047 decision 6) — offered only from a plan prikk
            // judged `Confluent`, because that is the only outcome prikk will merge from.
            Some(Screen::MergePlan { .. }) => self.begin_merge(),
            // **The Bundle view is a leaf, and nothing on it acts** (RFC 050 Handoff A §4c):
            // `I` arrives with Handoff B, and until it does `Enter` here must do nothing rather
            // than find something to do.
            Some(Screen::Bundle { .. }) => {}
            None => self.open_history(),
        }
    }

    /// Mark or unmark the selected block, for a comparison (the `m` key; RFC 038 decision 3).
    ///
    /// Only History has a lineage to mark in. Pressing `m` on the already-marked block clears the
    /// mark, which is the only way to take one back without making a comparison.
    pub fn mark_block(&mut self) {
        // **The picker's `m` marks a ref, not a block** (RFC 041 decision 1). An overlay is what
        // the reader is looking at, so it answers the key first -- and the two marks are stored
        // apart, so neither key can ever read the other's.
        if matches!(self.cards.top(), Some(Overlay::RefPicker { .. })) {
            self.mark_ref();
            return;
        }
        let Some(Screen::History { view, cursor, .. }) = self.screens.last() else {
            return;
        };
        let Some(row) = view.blocks.get(*cursor) else {
            return;
        };
        let mark = MarkedBlock {
            reff: view.reff.clone(),
            block_id: row.block_id.clone(),
            update_seq: row.update_seq,
        };
        if self.marked_block.as_ref() == Some(&mark) {
            self.marked_block = None;
            self.banner = Some("mark cleared".to_string());
        } else {
            self.marked_block = Some(mark);
            self.banner = Some("marked \u{2014} d compares it with the selected block".to_string());
        }
    }

    /// The block currently marked for a comparison, if any — what History draws its mark from.
    #[must_use]
    pub fn marked_block(&self) -> Option<&MarkedBlock> {
        self.marked_block.as_ref()
    }

    /// **stikk's own words for the row that cannot be a side** (RFC 041 decision 4). The branch
    /// you are on before its first seal has no block, so prikk has nothing to compare -- measured
    /// at 0.51, where naming it is `exit 1`, *"ref heads/main does not exist in this
    /// repository"*, the same words a ref that was never created gets. Passing that through would
    /// tell a reader their branch does not exist, which is false and alarming; stikk says what is
    /// actually true and points at the comparison that branch *does* have.
    const UNPUBLISHED_CANNOT_COMPARE: &'static str = "this branch has no published history to compare yet \u{2014} w, then d, compares your \
         worktree with what commit would author against";

    /// Mark or unmark the selected **ref**, for a comparison (the `m` key in the picker; RFC 041
    /// decision 1).
    fn mark_ref(&mut self) {
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        }) = self.cards.top()
        else {
            return;
        };
        // The guessed row of an empty picker names nothing prikk published either (RFC 029
        // Handoff B §4), so it cannot be a side any more than the unpublished current branch can.
        if *unpublished_main {
            self.banner = Some(Self::UNPUBLISHED_CANNOT_COMPARE.to_string());
            return;
        }
        let cursor = *cursor;
        let first_is_unpublished = *unpublished_current;
        let Some(name) = refs.get(cursor).cloned() else {
            return;
        };
        if first_is_unpublished && cursor == 0 {
            self.banner = Some(Self::UNPUBLISHED_CANNOT_COMPARE.to_string());
            return;
        }
        // **The banner never names the ref.** It is repository text, and a banner is one line of
        // stikk's own voice; the mark itself is visible on the row, under the identifier rule.
        if self.marked_ref.as_deref() == Some(name.as_str()) {
            self.marked_ref = None;
            self.banner = Some("mark cleared".to_string());
        } else {
            self.marked_ref = Some(name);
            self.banner = Some("marked \u{2014} d compares it with the selected ref".to_string());
        }
    }

    /// The ref currently marked for a comparison, if any -- what the picker draws its mark from.
    #[must_use]
    pub fn marked_ref(&self) -> Option<&str> {
        self.marked_ref.as_deref()
    }

    /// Forget the ref mark, because the reader moved to another ref (RFC 041 decision 1's
    /// *"until the next ref change"*). **A stale pair is worse than an empty one.**
    fn clear_ref_mark_on_ref_change(&mut self, new_ref: &str) {
        if !matches!(&self.ref_focus, RefFocus::Ref(current) if current == new_ref) {
            self.marked_ref = None;
        }
    }

    /// Compare (the `d` key; RFC 038 decision 3). What is compared depends on the screen.
    pub fn compare(&mut self) {
        // **The picker's `d` compares two refs** (RFC 041 decision 1), and it closes the picker
        // on its way, so the Compare screen is not drawn under an overlay.
        let pair = if matches!(self.cards.top(), Some(Overlay::RefPicker { .. })) {
            match self.ref_pair_comparison() {
                Some(pair) => {
                    self.pop_overlay();
                    Some(pair)
                }
                // The reason is already in the banner, and the picker stays open so the reader
                // can act on it.
                None => return,
            }
        } else {
            self.comparison()
        };
        let Some((comparison, opened)) = pair else {
            return;
        };
        let seq = self.dispatch(RequestKind::Compare { comparison, opened });
        self.screens.push(Screen::Loading {
            what: "compare",
            seq,
        });
    }

    /// The pair the picker's `d` means: **the marked ref against the selected one** (RFC 041
    /// decision 2), or `None` with the reason said in the banner.
    fn ref_pair_comparison(&mut self) -> Option<(stikk_prikk::Comparison, CompareSource)> {
        let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        }) = self.cards.top()
        else {
            return None;
        };
        if *unpublished_main {
            self.banner = Some(Self::UNPUBLISHED_CANNOT_COMPARE.to_string());
            return None;
        }
        let cursor = *cursor;
        let first_is_unpublished = *unpublished_current;
        let to = refs.get(cursor).cloned()?;
        // **Neither side may be the unpublished current branch** (decision 4). `m` already
        // refuses it, so it can only arrive here as the *selected* side.
        if first_is_unpublished && cursor == 0 {
            self.banner = Some(Self::UNPUBLISHED_CANNOT_COMPARE.to_string());
            return None;
        }
        let Some(from) = self.marked_ref.clone() else {
            self.banner = Some("mark a ref with m first".to_string());
            return None;
        };
        // **No order is invented** (decision 2): marked is `from`, selected is `to`, even when
        // they are the same ref -- which prikk answers as "no differences" like any other pair,
        // and is not special-cased here.
        Some((
            stikk_prikk::Comparison::Points {
                from: from.clone(),
                to: to.clone(),
            },
            CompareSource::RefPair { from, to },
        ))
    }

    /// Which comparison `d` means here, or `None` with the reason said — the three entry points of
    /// RFC 038 decision 3, and nothing else.
    fn comparison(&mut self) -> Option<(stikk_prikk::Comparison, CompareSource)> {
        match self.screens.last() {
            // **The worktree against what `commit` would author against**: the bare `diff`.
            Some(Screen::Changes { .. }) => Some((
                stikk_prikk::Comparison::WorktreeAgainstBaseline,
                CompareSource::WorktreeAgainstBaseline,
            )),
            Some(Screen::History { view, cursor, .. }) => {
                // Cloned out of the screen before `block_comparison` takes `&mut self` to set a
                // banner. **The lineage is not cloned with it any more** (RFC 091 decision 3): the
                // block carries the id of the block it was made from, so the list around it says
                // nothing this needs.
                let selected = view.blocks.get(*cursor)?.clone();
                let reff = view.reff.clone();
                self.block_comparison(&reff, &selected)
            }
            Some(Screen::BlockDetail { reff, view, .. }) => {
                let reff = reff.clone();
                let row = view.row.clone();
                self.block_comparison(&reff, &row)
            }
            _ => None,
        }
    }

    /// A block's comparison: against the marked block when there is one in this lineage, else
    /// against the block prikk says it was made from (RFC 091 decision 3).
    fn block_comparison(
        &mut self,
        reff: &str,
        selected: &stikk_prikk::BlockRow,
    ) -> Option<(stikk_prikk::Comparison, CompareSource)> {
        // **A mark made in another lineage is not a pair.** The ref picker can move between the
        // two presses, and comparing across refs is not what `m` offered.
        if let Some(mark) = self.marked_block.clone().filter(|m| m.reff == reff) {
            // **Older → newer, by prikk's own `update_seq`** (§7 trap 5), whichever was marked
            // first. Marking a row and selecting the same row is a comparison of a block with
            // itself, which prikk answers as "no differences" like any other — not special-cased.
            let (from, to) = if mark.update_seq <= selected.update_seq {
                (mark.block_id, selected.block_id.clone())
            } else {
                (selected.block_id.clone(), mark.block_id)
            };
            return Some((
                stikk_prikk::Comparison::Points { from, to },
                CompareSource::MarkedPair,
            ));
        }
        // **The block it was made from** (RFC 091 decision 3), from prikk's own
        // `parent_block_ids` — not the row below it, which is the parent only while the list has
        // no gap, and not "the parent" as a guess.
        //
        // **Every arm is answered, and three of them compare nothing.** The banner carries core's
        // own sentence for each, so the terminal and the window say the same words; and no
        // history is fetched in any of them (Handoff A §3), because a keypress that meant
        // *compare* is not permission to read more of the lineage.
        match stikk_core::made_from(selected) {
            stikk_core::MadeFrom::One(parent) => Some((
                stikk_prikk::Comparison::Points {
                    from: parent,
                    to: selected.block_id.clone(),
                },
                CompareSource::MadeFrom,
            )),
            stikk_core::MadeFrom::Root => {
                self.banner = Some(stikk_core::NOTHING_BEFORE_IT_TO_COMPARE.to_string());
                None
            }
            stikk_core::MadeFrom::Merge(_) => {
                self.banner = Some(stikk_core::A_MERGE_HAS_NO_ONE_BLOCK.to_string());
                None
            }
            stikk_core::MadeFrom::NotReported => {
                self.banner = Some(stikk_core::nothing_made_from_to_compare());
                None
            }
        }
    }

    /// Open the ref picker overlay, sourcing the ref list through the seam (the `b` key).
    pub fn open_ref_picker(&mut self) {
        self.banner = None;
        let seq = self.dispatch(RequestKind::Refs);
        self.push_overlay(Overlay::Loading { what: "refs", seq });
    }

    /// Open the glossary / help browser (the `?` key).
    pub fn open_glossary(&mut self) {
        if matches!(self.cards.top(), Some(Overlay::Glossary)) {
            self.pop_overlay();
        } else {
            self.push_overlay(Overlay::Glossary);
        }
    }

    /// **Give the palette the front end's own entries**, once, at launch (review C3).
    ///
    /// The program lists them, filters them and hands back the id of the one chosen. It never
    /// runs one and never invents one. A terminal calls this with nothing, or not at all.
    pub fn front_end_offers(&mut self, entries: &'static [&'static stikk_core::Action]) {
        self.front_end_entries = entries;
    }

    /// **Every row the palette shows for `filter`**: the catalog's own, then the front end's.
    ///
    /// One function, so the three places that need the list — what is drawn, how far the cursor
    /// goes, and what `Enter` chose — can never disagree about it, which is what
    /// *one decision, one place* asks for.
    #[must_use]
    pub fn palette_matching(&self, filter: &str) -> Vec<&'static stikk_core::Action> {
        let needle = filter.to_ascii_lowercase();
        let mut rows = stikk_core::actions::matching(filter);
        rows.extend(self.front_end_entries.iter().copied().filter(|action| {
            needle.is_empty() || action.name.to_ascii_lowercase().contains(&needle)
        }));
        rows
    }

    /// Whether an entry is one the front end gave, by the id it gave it under.
    fn is_front_ends(&self, id: &str) -> bool {
        self.front_end_entries.iter().any(|action| action.id == id)
    }

    /// Open the command palette (the `:` key).
    pub fn open_palette(&mut self) {
        let readiness = self.readiness();
        let ref_focused = self.focused_ref().is_some();
        self.push_overlay(Overlay::Palette {
            filter: String::new(),
            cursor: 0,
            readiness,
            ref_focused,
        });
    }

    /// Open the session refusal history (the `R` key).
    pub fn open_refusals(&mut self) {
        let records = self
            .refusals
            .recent()
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        self.push_overlay(Overlay::Refusals { records, cursor: 0 });
    }

    /// Open the Background Operations overlay (the `o` key; TU-01) — a snapshot listing, no cancel
    /// action (RFC 010 decision 6).
    pub fn open_operations(&mut self) {
        if matches!(self.cards.top(), Some(Overlay::Operations { .. })) {
            self.pop_overlay();
        } else {
            self.push_overlay(Overlay::Operations {
                operations: self.operations.clone(),
            });
        }
    }

    /// Type a character — the palette's filter, a tier-3-typed confirmation's typed name (RFC 013 §6),
    /// or the commit message (RFC 014 §3, reusing this same plumbing).
    pub fn input_char(&mut self, ch: char) {
        match self.cards.top_mut() {
            Some(Overlay::Palette { filter, cursor, .. }) => {
                filter.push(ch);
                *cursor = 0;
            }
            Some(Overlay::Confirmation { tier, typed, .. }) if *tier == Tier::ThreeTyped => {
                typed.push(ch);
            }
            Some(
                Overlay::CommitMessage { typed, .. }
                | Overlay::UndoMessage { typed, .. }
                | Overlay::RefName { typed, .. }
                | Overlay::BundlePath { typed }
                | Overlay::ExportPath { typed, .. }
                | Overlay::SavePath { typed, .. }
                | Overlay::TrustPublicKey { typed, .. }
                | Overlay::TrustKeyId { typed, .. }
                | Overlay::TagMessage { typed, .. },
            ) => typed.push(ch),
            _ => {}
        }
    }

    /// Delete the last typed character — the palette's filter, a tier-3-typed confirmation's typed
    /// name, or the commit message.
    pub fn backspace(&mut self) {
        match self.cards.top_mut() {
            Some(Overlay::Palette { filter, cursor, .. }) => {
                filter.pop();
                *cursor = 0;
            }
            Some(Overlay::Confirmation { tier, typed, .. }) if *tier == Tier::ThreeTyped => {
                typed.pop();
            }
            Some(
                Overlay::CommitMessage { typed, .. }
                | Overlay::UndoMessage { typed, .. }
                | Overlay::RefName { typed, .. }
                | Overlay::BundlePath { typed }
                | Overlay::ExportPath { typed, .. }
                | Overlay::SavePath { typed, .. }
                | Overlay::TrustPublicKey { typed, .. }
                | Overlay::TrustKeyId { typed, .. }
                | Overlay::TagMessage { typed, .. },
            ) => {
                typed.pop();
            }
            _ => {}
        }
    }

    /// Whether the top overlay is a text-entry surface (so the key layer routes chars to it). A
    /// confirmation overlay wants text only at [`Tier::ThreeTyped`] (RFC 013 §6) — tiers 2/3 take a
    /// plain yes/no, not typed input. The commit message prompt (RFC 014 §3) always wants text.
    ///
    /// **Every card here holds text the reader is composing.** [`Overlay::SaveResult`] was in this
    /// list and is not: it has no `typed` field and no arm in [`Self::input_char`], so the terminal
    /// turned every printable key on the Saved card into an `Intent::Input` the program then
    /// dropped — the reader lost `q`, `?`, `:` and `j`/`k` on a card with nothing to type (RFC 079
    /// F5, measured in Handoff A §5.2; it was carried in beside `SavePath` by `003e126`, and no
    /// reason for it was ever recorded).
    #[must_use]
    pub fn wants_text_input(&self) -> bool {
        matches!(
            self.cards.top(),
            Some(
                Overlay::Palette { .. }
                    | Overlay::CommitMessage { .. }
                    | Overlay::UndoMessage { .. }
                    | Overlay::RefName { .. }
                    | Overlay::BundlePath { .. }
                    | Overlay::ExportPath { .. }
                    | Overlay::SavePath { .. }
                    | Overlay::TrustPublicKey { .. }
                    | Overlay::TrustKeyId { .. }
                    | Overlay::TagMessage { .. }
            )
        ) || matches!(
            self.cards.top(),
            Some(Overlay::Confirmation { tier, .. }) if *tier == Tier::ThreeTyped
        )
    }

    /// Move the selection up (the top overlay's cursor if it has one, else the History cursor).
    pub fn nav_up(&mut self) -> Effect {
        // **One reading path, read top to bottom** (RFC 060 decision 3). `↑` walks up the action
        // list to its first row and only then scrolls the text back up, which is `↓`'s path in
        // reverse. Where the text fits, nothing is scrolled and this is exactly today's behaviour.
        //
        // **The answer comes from the last report** (RFC 067 decision 4), where it came from the
        // renderer's write-back before: the program asks what the reader saw, and the front end is
        // the only thing that can know.
        if !self.cards.is_empty()
            && self.overlay_cursor().unwrap_or(0) == 0
            && self.more_above()
            && !self.top_card_is_a_list()
        {
            return self.scroll(Direction::Up);
        }
        // **Whether this press scrolls a view** instead of moving a selection — asked before the
        // match, because the match holds the borrow an effect's surface would need, and asked of
        // [`Self::text_scrolls_here`], which is the one place that says so (RFC 082 Handoff B §3).
        // A card on top is dealt with above, so this is about the screen under it.
        let scrolls = self.cards.is_empty() && self.text_scrolls_here();
        match self.cards.top_mut() {
            Some(Overlay::RefPicker { cursor, .. })
            | Some(Overlay::Refusal { cursor, .. })
            | Some(Overlay::Stale { cursor, .. })
            | Some(Overlay::Palette { cursor, .. })
            | Some(Overlay::ActionList { cursor, .. })
            | Some(Overlay::Refusals { cursor, .. }) => *cursor = cursor.saturating_sub(1),
            // A single prompt or content pane, not a list — no cursor to move (RFC 013 §6/RFC 014 §3).
            // **The Glossary is here too** (RFC 060 Handoff B): it has nothing to select, and `↑`
            // scrolled it through the shared `Scroll` before this match was reached.
            Some(
                Overlay::Glossary
                | Overlay::Operations { .. }
                | Overlay::Loading { .. }
                | Overlay::CommitWouldRefuse { .. }
                | Overlay::CommitWouldRefuseDeclarations { .. }
                | Overlay::Confirmation { .. }
                | Overlay::CommitMessage { .. }
                | Overlay::CommitResult { .. }
                | Overlay::SealConsent { .. }
                | Overlay::SealResult { .. }
                | Overlay::RefName { .. }
                | Overlay::BundlePath { .. }
                | Overlay::ExportPath { .. }
                | Overlay::SavePath { .. }
                | Overlay::SaveResult { .. }
                | Overlay::TrustPublicKey { .. }
                | Overlay::TrustKeyId { .. }
                | Overlay::TrustConflict { .. }
                | Overlay::TrustResult { .. }
                | Overlay::TagMessage { .. }
                | Overlay::RefWriteResult { .. }
                | Overlay::SwitchResult { .. }
                | Overlay::MergeResult { .. }
                | Overlay::ImportResult { .. }
                | Overlay::ExportResult { .. }
                | Overlay::UndoMessage { .. }
                | Overlay::UndoRecorded { .. }
                | Overlay::UndoStopped { .. },
            ) => {}
            None => match self.screens.last_mut() {
                Some(Screen::History { cursor, .. }) => *cursor = cursor.saturating_sub(1),
                // RFC 035 §4.2: the Queue now has a selection, and the renderer scrolls to follow it.
                Some(Screen::Queue { cursor, .. }) | Some(Screen::Compare { cursor, .. }) => {
                    *cursor = cursor.saturating_sub(1);
                }
                // As `nav_down`: the cursor where the block offers a row, the content where it does
                // not (RFC 060 Handoff C §1) — and where it does not, `scrolls` already says so.
                Some(Screen::BlockDetail { view, cursor, .. }) => {
                    if stikk_core::block_cursor_len(view) > 0 {
                        *cursor = cursor.saturating_sub(1);
                    }
                }
                // Patch detail has no selection — it scrolls, the Glossary's idiom. The Merge
                // plan is prikk's prose, so it scrolls the same way and for the same reason, and
                // **so is Verify's report**: its renderer has always clamped an offset and its
                // title has always offered `↑/↓` once the report outgrew the panel, but no arm
                // here moved it, so the keys did nothing and a long report's tail could not be
                // reached at all.
                Some(
                    Screen::PatchDetail { .. }
                    | Screen::MergePlan { .. }
                    | Screen::Bundle { .. }
                    | Screen::Changes { .. }
                    | Screen::Verify { .. },
                ) => {}
                // **A row, not a scroll** (RFC 056 decision 3): see `nav_down`.
                Some(Screen::Trust { cursor, .. }) => *cursor = cursor.saturating_sub(1),
                _ => {}
            },
        }
        if scrolls {
            return self.scroll(Direction::Up);
        }
        Effect::None
    }

    /// Move the selection down, clamped to the active list length.
    pub fn nav_down(&mut self) -> Effect {
        // **`↓` scrolls the card's text to its end, and only then moves the highlight into the
        // actions** (RFC 060 decision 3). `at_end` is the front end's answer from the last draw
        // (RFC 067 decision 4) — the same answer the renderer's write-back gave before — so the
        // keys and the panel cannot disagree about where the card is.
        //
        // **Except on a card that is a list** ([`Overlay::is_a_list`], RFC 070 Handoff D's review
        // C2): there is nothing to read before choosing, walking the rows *is* the reading, and
        // the front end keeps the row the cursor is on in view. The terminal has always behaved
        // this way, because it measures nothing for those six cards and this branch never saw a
        // `false`; the window measures every card, so the same palette scrolled there instead of
        // walking — and once the window also moved the card to follow its cursor, the two rules
        // fought and the cursor advanced once per full re-scroll (measured in `r9`).
        if !self.cards.is_empty() && !self.at_end() && !self.top_card_is_a_list() {
            return self.scroll(Direction::Down);
        }
        // **Whether this press scrolls a view** instead of moving a selection — as `nav_up` asks
        // it, from the one place that says so (RFC 082 Handoff B §3).
        let scrolls = self.cards.is_empty() && self.text_scrolls_here();
        match self.cards.top_mut() {
            Some(Overlay::RefPicker {
                refs,
                cursor,
                unpublished_main,
                ..
            }) => {
                let len = if *unpublished_main { 1 } else { refs.len() };
                *cursor = next_index(*cursor, len);
            }
            Some(Overlay::Refusal { card, cursor }) => {
                *cursor = next_index(*cursor, card.next_steps.len());
            }
            Some(Overlay::Stale {
                next_steps, cursor, ..
            }) => {
                *cursor = next_index(*cursor, next_steps.len());
            }
            Some(Overlay::Refusals { records, cursor }) => {
                *cursor = next_index(*cursor, records.len());
            }
            Some(Overlay::Palette { filter, cursor, .. }) => {
                let count = palette_count(self.front_end_entries, filter);
                *cursor = next_index(*cursor, count);
            }
            Some(Overlay::ActionList {
                entries, cursor, ..
            }) => {
                *cursor = next_index(*cursor, entries.len());
            }
            Some(
                // Nothing to select: `↓` scrolled it through the shared `Scroll` above (RFC 060
                // Handoff B).
                Overlay::Glossary
                | Overlay::Operations { .. }
                | Overlay::Loading { .. }
                | Overlay::CommitWouldRefuse { .. }
                | Overlay::CommitWouldRefuseDeclarations { .. }
                | Overlay::Confirmation { .. }
                | Overlay::CommitMessage { .. }
                | Overlay::CommitResult { .. }
                | Overlay::SealConsent { .. }
                | Overlay::SealResult { .. }
                | Overlay::RefName { .. }
                | Overlay::BundlePath { .. }
                | Overlay::ExportPath { .. }
                | Overlay::SavePath { .. }
                | Overlay::SaveResult { .. }
                | Overlay::TrustPublicKey { .. }
                | Overlay::TrustKeyId { .. }
                | Overlay::TrustConflict { .. }
                | Overlay::TrustResult { .. }
                | Overlay::TagMessage { .. }
                | Overlay::RefWriteResult { .. }
                | Overlay::SwitchResult { .. }
                | Overlay::MergeResult { .. }
                | Overlay::ImportResult { .. }
                | Overlay::ExportResult { .. }
                | Overlay::UndoMessage { .. }
                | Overlay::UndoRecorded { .. }
                | Overlay::UndoStopped { .. },
            ) => {}
            None => match self.screens.last_mut() {
                Some(Screen::History { view, cursor, .. }) => {
                    *cursor = next_index(*cursor, view.blocks.len());
                }
                Some(Screen::Queue { view, cursor, .. }) => {
                    *cursor = next_index(*cursor, view.patches.len());
                }
                // **Patches, then files** (RFC 053 decision 3): one cursor over both sections,
                // so `↓` reaches a file without a second selection to keep in step — and the
                // renderer scrolls to follow it (RFC 060 Handoff C §1).
                //
                // **Where the block offers no row at all**, which is every block below prikk's
                // JSON floor and every one whose files prikk did not list, `↓` scrolls the content
                // instead: the view is twenty-two rows at 60 × 15 either way, and a key that did
                // nothing there is the defect this handoff is about.
                Some(Screen::BlockDetail { view, cursor, .. }) => {
                    let rows = stikk_core::block_cursor_len(view);
                    if rows > 0 {
                        *cursor = next_index(*cursor, rows);
                    }
                }
                // Deliberately unclamped here: only the renderer knows the wrapped height, so it clamps
                // and writes the clamped value back, as the Glossary does.
                Some(
                    Screen::PatchDetail { .. }
                    | Screen::MergePlan { .. }
                    | Screen::Bundle { .. }
                    | Screen::Changes { .. }
                    | Screen::Verify { .. },
                ) => {}
                // **The Trust view selects a row** (RFC 056 decision 3), because `x` acts on
                // one. The renderer still scrolls, and keeps the selected row in view.
                Some(Screen::Trust { view, cursor, .. }) => {
                    *cursor = next_index(*cursor, trust_rows(view));
                }
                // **The cursor moves between entries, and the renderer follows it** — the Queue's
                // idiom. `↑`/`↓` on a view whose sections are arbitrarily tall must select, not
                // scroll by one row, or reaching the third entry of a long diff is a hundred
                // presses.
                Some(Screen::Compare { view, cursor, .. }) => {
                    let entries = view.listed().map_or(0, |c| c.entries.len());
                    *cursor = next_index(*cursor, entries);
                }
                _ => {}
            },
        }
        if scrolls {
            return self.scroll(Direction::Down);
        }
        Effect::None
    }

    /// **What one intent does** (RFC 067 decision 1) — the program's own entry point, which takes an
    /// [`Intent`] and never a key event.
    ///
    /// Nothing about a keyboard reaches here: `stikk_tui::handle_key` does the translating, so
    /// the next front end drives the program with intents of its own making.
    ///
    /// The returned [`Effect`] is what the program asks the front end to do afterwards, for the one
    /// thing the program cannot do itself — move a text the front end laid out. Today there is
    /// nothing to ask for.
    pub fn handle(&mut self, intent: Intent) -> Effect {
        // **One arm per intent, not one per action** (RFC 061 decision 1): a catalog action goes to
        // `run_action`, which is the one place that says what an action does.
        match intent {
            // **The two intents that may scroll** return what they decided; the rest decide
            // nothing the front end has to carry out.
            Intent::Up => return self.nav_up(),
            Intent::Down => return self.nav_down(),
            // **The four keys of §3 scroll, and do nothing else**: no cursor moves, no card
            // opens, and on a list they answer nothing at all.
            Intent::Page(direction) => return self.through_the_text(direction, Step::Page),
            Intent::Edge(direction) => return self.through_the_text(direction, Step::Edge),
            Intent::Quit => self.quit(),
            Intent::BackWithoutQuit => self.back_without_quit(),
            Intent::Run(action) => {
                // Every catalog id has an arm (`every_catalog_action_runs`); the key press is spent
                // either way.
                let _ran = self.run_action(action.id);
                // **A row the front end gave the palette goes back to the front end** (review
                // C3), which is the only thing the program ever does with one.
                if let Some(chosen) = self.front_end_choice.take() {
                    return Effect::FrontEnd(chosen);
                }
            }
            Intent::Input(c) => self.input_char(c),
            Intent::Backspace => self.backspace(),
            Intent::None => {}
        }
        Effect::None
    }

    /// Go back one step: dismiss a fault or banner, close the top overlay, pop a screen (a pending
    /// [`Screen::Loading`] included — this is the "stop waiting" semantics, RFC 010 decision 4), else
    /// quit.
    ///
    /// **`Esc` and `q` arrive here; the left arrow arrives at `back_without_quit`** (RFC 061
    /// review v1 C2), which goes back the same way and stops at the root instead of quitting.
    pub fn back(&mut self) {
        self.go_back(true);
    }

    /// **Back, and never quit** — the left arrow (RFC 061 review v1 C2).
    ///
    /// `Esc` and `q` quit at the root, as they always have. An arrow key does not: a reader moving
    /// around presses it constantly, and one press too many at the root would end the session.
    pub(crate) fn back_without_quit(&mut self) {
        self.go_back(false);
    }

    /// Back one step. `may_quit` is false for the one key that must never end the session.
    fn go_back(&mut self, may_quit: bool) {
        if self.fault.take().is_some() {
            return;
        }
        if let Some(overlay) = self.pop_overlay() {
            // Cancelling the message step or a confirmation abandons the commit it belonged to (RFC
            // 014 §3) — otherwise a stale `PreviewToken` would sit unused until a later, unrelated
            // commit's response arrived and (harmlessly, but confusingly) found nothing to attach it
            // to. Popping either overlay is exactly "the user is not doing this anymore." `Confirmation`
            // is shared with seal (RFC 016 §5), so clear both pending flows unconditionally — only the
            // one actually in flight is ever `Some`.
            if matches!(
                overlay,
                Overlay::CommitMessage { .. } | Overlay::Confirmation { .. }
            ) {
                self.pending_commit = None;
                self.pending_seal = None;
            }
            // The same posture for RFC 044's prompts and its share of `Confirmation`: cancelling
            // any step of the flow abandons the write it belonged to. The prompts come *before*
            // anything is dispatched, so there is usually nothing pending to clear — clearing it
            // anyway is what keeps a token from a flow the user walked away from out of the next
            // one's path.
            if matches!(
                overlay,
                Overlay::RefName { .. } | Overlay::TagMessage { .. } | Overlay::Confirmation { .. }
            ) {
                self.pending_ref_write = None;
            }
            // RFC 045: the same posture for a switch, which shares `Confirmation` with the rest.
            // RFC 050: and for an import, which shares it too.
            if matches!(overlay, Overlay::Confirmation { .. }) {
                self.pending_switch = None;
                self.pending_import = None;
                self.pending_export = None;
            }
            // RFC 058: and for an undo, whose message step comes before any read — as commit's
            // does, so cancelling either step abandons the flow.
            if matches!(
                overlay,
                Overlay::UndoMessage { .. } | Overlay::Confirmation { .. }
            ) {
                self.pending_undo = None;
            }
            // Cancelling the consent step abandons the seal it belonged to (RFC 016 §8) — the same
            // posture, one step later in seal's own flow.
            if matches!(overlay, Overlay::SealConsent { .. }) {
                self.pending_seal = None;
            }
            return;
        }
        if self.banner.take().is_some() {
            return;
        }
        if self.screens.pop().is_some() {
            // Popping back to another top-level view is a transition like any other.
            self.flush_session();
            return;
        }
        // At the root there is nothing left to go back to: `Esc` and `q` quit here, and the left
        // arrow does nothing at all (RFC 061 review v1 C2).
        if may_quit {
            self.should_quit = true;
        }
    }

    /// Apply a response from the worker (RFC 010's one entry point for results). A response whose
    /// `seq` does not match what is currently awaited for its slot is stale — the user has navigated
    /// away since it was requested — and its content is discarded; the background-operations
    /// bookkeeping still records that the operation finished either way (§4/§5).
    pub fn apply(&mut self, response: Response) {
        let Response { seq, kind } = response;
        let ok = match &kind {
            ResponseKind::ChangeCheck(r) => r.is_ok(),
            ResponseKind::Orient(r) => r.view.is_ok(),
            ResponseKind::History(r) => r.is_ok(),
            ResponseKind::BlockState { result, .. } => result.is_ok(),
            ResponseKind::Refs(r) => r.is_ok(),
            ResponseKind::Changes(r) => r.is_ok(),
            ResponseKind::Queue(r) => r.is_ok(),
            ResponseKind::PatchDetail(r) => r.is_ok(),
            ResponseKind::Compare { result, .. } => result.is_ok(),
            // **Whether the *operation* succeeded, never whether the repository is sound.** A
            // damaged repository is a successful read of a bad verdict (RFC 040 F2), and the
            // background-operations overlay is a listing, not a content view (INV-8).
            ResponseKind::Verify(r) => r.is_ok(),
            ResponseKind::CommitPreview(r) => r.is_ok(),
            ResponseKind::CommitConfirmExecute(r) => r.is_ok(),
            ResponseKind::SealPreview(r) => r.is_ok(),
            ResponseKind::SealConfirmExecute(r) => r.is_ok(),
            ResponseKind::RefWritePreview(r) => r.is_ok(),
            ResponseKind::RefWriteConfirmExecute { result, .. } => result.is_ok(),
            ResponseKind::SwitchPreview(r) => r.is_ok(),
            ResponseKind::SwitchConfirmExecute(r) => r.is_ok(),
            ResponseKind::MergePlan(r) => r.is_ok(),
            ResponseKind::MergePreview(r) => r.is_ok(),
            ResponseKind::MergeConfirmExecute(r) => r.is_ok(),
            // **Whether the *read* succeeded, never whether the bundle is sound.** A file prikk
            // refuses is a successful read of a refusal, the same posture Verify takes.
            ResponseKind::OpenBundle(r) => r.is_ok(),
            ResponseKind::ImportPreview(r) => r.is_ok(),
            ResponseKind::ImportConfirmExecute(r) => r.is_ok(),
            ResponseKind::ExportPreview(r) => r.is_ok(),
            ResponseKind::ExportConfirmExecute(r) => r.is_ok(),
            ResponseKind::TrustRead(r) => r.is_ok(),
            ResponseKind::TrustAdoptPreview(r) => r.is_ok(),
            ResponseKind::TrustRemovePreview(r) => r.is_ok(),
            ResponseKind::TrustWrite(r) => r.is_ok(),
            ResponseKind::SaveFilePreview(r) => r.is_ok(),
            ResponseKind::SaveFileConfirmExecute(r) => r.is_ok(),
            ResponseKind::SaveAllPreview(r) => r.is_ok(),
            ResponseKind::SaveAllConfirmExecute(r) => r.is_ok(),
            // **Whether the operation ran, never whether it wrote everything it meant to.** An
            // undo that stopped part-way is a successful request carrying a true report of a
            // partial write (RFC 058 decision 6), the posture Verify and the bundle read take.
            ResponseKind::UndoPreview(r) => r.is_ok(),
            ResponseKind::UndoConfirmExecute(r) => r.is_ok(),
        };
        // A check was never recorded as an operation (RFC 031 §4), so this finds nothing for it.
        self.record_finished(seq, ok);
        match kind {
            ResponseKind::ChangeCheck(result) => self.apply_change_check(seq, result),
            ResponseKind::Orient(read) => self.apply_orient(seq, read),
            ResponseKind::History(result) => self.apply_history(seq, result),
            ResponseKind::BlockState { reff, result } => self.apply_block_state(seq, reff, result),
            ResponseKind::Refs(result) => self.apply_refs(seq, result),
            ResponseKind::Changes(result) => self.apply_changes(seq, result),
            ResponseKind::Queue(result) => self.apply_queue(seq, result),
            ResponseKind::PatchDetail(result) => self.apply_patch_detail(seq, result),
            ResponseKind::Verify(result) => self.apply_verify(seq, result),
            ResponseKind::Compare { opened, result } => self.apply_compare(seq, opened, result),
            ResponseKind::CommitPreview(result) => self.apply_commit_preview(seq, result),
            ResponseKind::UndoPreview(result) => self.apply_undo_preview(seq, result),
            ResponseKind::UndoConfirmExecute(result) => {
                self.apply_undo_confirm_execute(seq, result);
            }
            ResponseKind::CommitConfirmExecute(result) => {
                self.apply_commit_confirm_execute(seq, result);
            }
            ResponseKind::SealPreview(result) => self.apply_seal_preview(seq, result),
            ResponseKind::SealConfirmExecute(result) => {
                self.apply_seal_confirm_execute(seq, result);
            }
            ResponseKind::RefWritePreview(result) => self.apply_ref_write_preview(seq, result),
            ResponseKind::RefWriteConfirmExecute { kind, result } => {
                self.apply_ref_write_confirm_execute(seq, kind, result);
            }
            ResponseKind::TrustRead(result) => self.apply_trust_read(seq, result),
            ResponseKind::TrustAdoptPreview(result) => self.apply_adopt_preview(seq, result),
            ResponseKind::TrustRemovePreview(result) => self.apply_remove_preview(seq, result),
            ResponseKind::TrustWrite(result) => self.apply_trust_write(seq, result),
            ResponseKind::SaveFilePreview(result) => match result {
                Ok(stikk_core::SaveFilePreview::Blocked(reason)) => {
                    self.apply_save_preview(seq, Some(reason), None, None);
                }
                Ok(stikk_core::SaveFilePreview::Ready { token }) => {
                    self.apply_save_preview(seq, None, Some(token), None);
                }
                Err(error) => self.apply_save_preview(seq, None, None, Some(error)),
            },
            ResponseKind::SaveAllPreview(result) => match result {
                Ok(stikk_core::SaveAllPreview::Blocked(reason)) => {
                    self.apply_save_preview(seq, Some(reason), None, None);
                }
                Ok(stikk_core::SaveAllPreview::Ready { token }) => {
                    self.apply_save_preview(seq, None, Some(token), None);
                }
                Err(error) => self.apply_save_preview(seq, None, None, Some(error)),
            },
            ResponseKind::SaveFileConfirmExecute(result) => {
                self.apply_save_file_confirm_execute(seq, result);
            }
            ResponseKind::SaveAllConfirmExecute(result) => {
                self.apply_save_all_confirm_execute(seq, result);
            }
            ResponseKind::SwitchPreview(result) => self.apply_switch_preview(seq, result),
            ResponseKind::SwitchConfirmExecute(result) => {
                self.apply_switch_confirm_execute(seq, result);
            }
            ResponseKind::MergePlan(result) => self.apply_merge_plan(seq, result),
            ResponseKind::MergePreview(result) => self.apply_merge_preview(seq, result),
            ResponseKind::MergeConfirmExecute(result) => {
                self.apply_merge_confirm_execute(seq, result);
            }
            ResponseKind::OpenBundle(result) => self.apply_open_bundle(seq, result),
            ResponseKind::ImportPreview(result) => self.apply_import_preview(seq, result),
            ResponseKind::ImportConfirmExecute(result) => {
                self.apply_import_confirm_execute(seq, result);
            }
            ResponseKind::ExportPreview(result) => self.apply_export_preview(seq, result),
            ResponseKind::ExportConfirmExecute(result) => {
                self.apply_export_confirm_execute(seq, result);
            }
        }
        // **One flush point for every transition a response completes** (RFC 046 decision 4):
        // the view that just landed, the focus a switch just moved, the picker's pick once its
        // History arrives. Not a timer — a response only exists because something happened — and
        // `flush_session` writes nothing when nothing in the record changed, so the silent
        // change check costs no write.
        self.flush_session();
    }

    fn apply_orient(&mut self, seq: u64, read: OrientRead) {
        if self.orientation_pending != Some(seq) {
            return; // stale: a newer orientation request has since superseded this one
        }
        self.orientation_pending = None;
        // RFC 031 §3: stamped whenever the token read succeeded, whatever Orientation's own result; a
        // failed token read keeps the previous stamp. Stamping says nothing, the first time or any other.
        if let Ok(token) = read.token {
            self.stamp = Some(token);
            self.interval_from = None;
        }
        self.state = match read.view {
            Ok(view) => {
                // Once, and only while nothing is focused yet: a later read — `r`, the read after a
                // commit or seal — never moves focus, and a pick made while pending has already won.
                //
                // **With a record in hand, focus waits for the ref list too** (RFC 046 decision 5):
                // the remembered ref is used only if prikk still lists it, and until that read
                // lands there is nothing stikk may honestly show. Until then the screen is what a
                // loading screen was before sessions existed.
                if self.ref_focus == RefFocus::Pending
                    && (self.stored.is_none() || self.restore_refs.is_some())
                {
                    self.resolve_session(&view);
                }
                OrientationState::Loaded(view)
            }
            // A failed read leaves focus pending, so the first *successful* read still resolves it.
            Err(error) => OrientationState::Failed(error.to_string()),
        };
    }

    /// Which of RFC 046 F2's four top-level views is open, for the record.
    ///
    /// **Read from the top down, skipping what a record may not hold.** Block detail, Patch
    /// detail and Compare are pushed on the view they were opened from, so skipping them finds
    /// that view — which is what decision 2 asks for, without this needing to know *how* each
    /// was opened. Verify is skipped for `NFR-P05`: reopening it would run a full verification
    /// at launch.
    fn current_view(&self) -> stikk_state::LastView {
        for screen in self.screens.iter().rev() {
            match screen {
                Screen::History { .. } => return stikk_state::LastView::History,
                Screen::Changes { .. } => return stikk_state::LastView::Changes,
                Screen::Queue { .. } => return stikk_state::LastView::Queue,
                Screen::BlockDetail { .. }
                | Screen::PatchDetail { .. }
                | Screen::Compare { .. }
                | Screen::MergePlan { .. }
                | Screen::Bundle { .. }
                | Screen::Verify { .. }
                | Screen::Trust { .. }
                | Screen::Loading { .. } => {}
            }
        }
        stikk_state::LastView::Orientation
    }

    /// Write the record, if there is a store, if anything changed, and if the store has not
    /// already refused once (RFC 046 decisions 3 and 4).
    ///
    /// **Called on transitions, never on a timer.** A refused or failed write says so once, in a
    /// banner, and is not tried again this session: a reader who cannot be remembered should
    /// hear it once, not at every key press.
    fn flush_session(&mut self) {
        if self.session_write_failed {
            return;
        }
        let Some(session) = self.session.clone() else {
            return;
        };
        let record = stikk_state::SessionRecord {
            root: session.canonical_root.clone(),
            focus: self.focused_ref().map(ToString::to_string),
            view: self.current_view(),
            hide_untracked: self.hide_untracked_default,
        };
        if self.saved.as_ref() == Some(&record) {
            return;
        }
        match stikk_state::session::save(&session.state_dir, &session.canonical_root, &record) {
            Ok(()) => self.saved = Some(record),
            Err(error) => {
                self.session_write_failed = true;
                self.banner = Some(format!("this session will not be remembered: {error}"));
            }
        }
    }

    /// Resolve focus, the view and the filter — from the record where prikk confirms it, and
    /// from today's rule where it does not (RFC 046 decision 5).
    ///
    /// **Everything this opens is re-read from prikk**, which is what makes restoring a *view*
    /// safe: the record says which of four, never what is in it.
    fn resolve_session(&mut self, view: &stikk_core::OrientationView) {
        let Some(stored) = self.stored.take() else {
            self.resolve_focus(view);
            return;
        };
        let refs = self.restore_refs.take().unwrap_or_default();
        let restored = stikk_core::restore(
            Some(&stored),
            &refs,
            &view.current_branch,
            view.main_ref_state.is_some(),
        );
        self.ref_focus = match restored.focus {
            Some(name) => RefFocus::Ref(name),
            None => RefFocus::Unfocused,
        };
        self.hide_untracked_default = restored.hide_untracked;
        match restored.view {
            stikk_state::LastView::Orientation => {}
            stikk_state::LastView::History if self.focused_ref().is_some() => self.open_history(),
            stikk_state::LastView::Changes if self.focused_ref().is_some() => self.open_changes(),
            stikk_state::LastView::Queue => self.open_queue(),
            // History and Changes both need a ref; with none focused there is nothing to open
            // them on, and Orientation is where a session with no focus belongs anyway.
            stikk_state::LastView::History | stikk_state::LastView::Changes => {}
        }
        if self.ref_focus == RefFocus::Unfocused {
            self.open_ref_picker();
        }
        // **Set last.** Every `open_*` above clears the banner on its way, as each does for an
        // ordinary key press; a note set before them would be gone before it was drawn.
        if let Some(note) = restored.note {
            self.banner = Some(note);
        }
        // The record is now what is on screen, so the first transition does not rewrite it.
        self.saved = Some(stored);
    }

    /// Where stikk opens (RFC 029 Q1, ruled (b); Handoff B §2). **stikk follows where prikk would start,
    /// and never moves prikk**: it reads the current branch from the `status` report Orientation already
    /// makes, and never `.prikk/current-branch` itself.
    ///
    /// A branch prikk names is followed even when it is unpublished — a fresh 0.42 repository names
    /// `heads/main` before anything is sealed there, and prikk would author a first commit on it. The
    /// fallback governs only when prikk names no branch.
    fn resolve_focus(&mut self, view: &stikk_core::OrientationView) {
        match (&view.current_branch, &view.main_ref_state) {
            // **A closed current branch is followed too** (RFC 084 decision 2): it is where prikk
            // says the reader is, and the fallback's `heads/main` is often that same branch --
            // closed and current is the state this handoff measured. Opening elsewhere would be
            // stikk putting the reader somewhere they are not. The status bar says *closed*.
            (CurrentBranch::Branch(branch) | CurrentBranch::Closed(branch), _) => {
                self.ref_focus = RefFocus::Ref(branch.as_str().to_string());
            }
            (CurrentBranch::NotReported | CurrentBranch::Unresolved(_), Some(_)) => {
                self.ref_focus = RefFocus::Ref(DEFAULT_REF.to_string());
            }
            (CurrentBranch::NotReported | CurrentBranch::Unresolved(_), None) => {
                self.ref_focus = RefFocus::Unfocused;
                self.open_ref_picker();
            }
        }
    }

    fn apply_history(&mut self, seq: u64, result: stikk_model::Result<HistoryView>) {
        // Case 1: a reload-refresh of the top History screen — the view stays visible on error.
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::History { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            match result {
                Ok(new_view) => {
                    if let Some(Screen::History {
                        view,
                        cursor,
                        refreshing,
                    }) = self.screens.last_mut()
                    {
                        *cursor = clamp_cursor(*cursor, new_view.blocks.len());
                        *view = new_view;
                        *refreshing = None;
                    }
                }
                Err(error) => {
                    if let Some(Screen::History { refreshing, .. }) = self.screens.last_mut() {
                        *refreshing = None;
                    }
                    self.surface(&error, OperationContext::LoadHistory);
                }
            }
            return;
        }

        // Case 2: a pushed `Screen::Loading` placeholder somewhere in the stack.
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(view) => {
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::History {
                            view,
                            cursor: 0,
                            refreshing: None,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    self.surface(&error, OperationContext::LoadHistory);
                }
            }
        }
        // Else: no matching slot anywhere — stale, discard.
    }

    fn apply_block_state(
        &mut self,
        seq: u64,
        reff: String,
        result: stikk_model::Result<BlockDetailView>,
    ) {
        // RFC 031 §7: an in-place refresh of the tip's detail, which stays visible on error.
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::BlockDetail { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            if let Some(Screen::BlockDetail { refreshing, .. }) = self.screens.last_mut() {
                *refreshing = None;
            }
            match result {
                Ok(detail) => {
                    if let Some(Screen::BlockDetail { view, .. }) = self.screens.last_mut() {
                        *view = detail;
                    }
                }
                Err(error) => self.surface(&error, OperationContext::LoadBlockState),
            }
            return;
        }
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(detail) => {
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::BlockDetail {
                            reff,
                            view: detail,
                            cursor: 0,
                            refreshing: None,
                            surface,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    self.surface(&error, OperationContext::LoadBlockState);
                }
            }
        }
    }

    /// Answers [`RequestKind::Queue`] (RFC 028). The same two cases as [`Self::apply_history`]: an
    /// in-place refresh of the top Queue screen, which stays visible on error, or a pushed
    /// `Screen::Loading` placeholder.
    fn apply_queue(&mut self, seq: u64, result: stikk_model::Result<QueueView>) {
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::Queue { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            match result {
                Ok(new_view) => {
                    // The offset stays: the next render clamps it to the new content.
                    if let Some(Screen::Queue {
                        view, refreshing, ..
                    }) = self.screens.last_mut()
                    {
                        *view = new_view;
                        *refreshing = None;
                    }
                }
                Err(error) => {
                    if let Some(Screen::Queue { refreshing, .. }) = self.screens.last_mut() {
                        *refreshing = None;
                    }
                    self.surface(&error, OperationContext::LoadQueue);
                }
            }
            return;
        }
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(view) => {
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::Queue {
                            view,
                            refreshing: None,
                            surface,
                            cursor: 0,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    self.surface(&error, OperationContext::LoadQueue);
                }
            }
        }
    }

    /// Answers [`RequestKind::PatchDetail`] (RFC 035 §4.2/§4.3): the Queue's drill-in, or its own
    /// `r` re-read.
    ///
    /// **A re-read replaces the view wholesale.** Nothing is merged forward from the earlier read —
    /// not a path, not prikk's `queued` word — because a patch sealed since then reports both
    /// differently, and carrying either over would show a state prikk no longer reports (RFC 035 A1 F7,
    /// row 2). The raw toggle is the user's own and stays as they left it.
    /// Answers [`RequestKind::Compare`]. A comparison against the worktree can be refreshed in
    /// place; one between two blocks is never re-read, so only the first branch below ever fires
    /// for it.
    fn apply_compare(
        &mut self,
        seq: u64,
        opened: CompareSource,
        result: stikk_model::Result<stikk_core::CompareView>,
    ) {
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::Compare { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            if let Some(Screen::Compare { refreshing, .. }) = self.screens.last_mut() {
                *refreshing = None;
            }
            match result {
                Ok(compared) => {
                    // **A reload is a new surface** (RFC 067 decision 4): the text is not the text
                    // that was read, so neither the offset nor the latch carries over. Minted
                    // before the borrow below.
                    let fresh = self.mint_surface();
                    if let Some(Screen::Compare {
                        view,
                        cursor,
                        surface,
                        ..
                    }) = self.screens.last_mut()
                    {
                        *view = compared;
                        // The content changed shape; the next render clamps both to it.
                        *cursor = 0;
                        *surface = fresh;
                    }
                }
                Err(error) => self.surface(&error, OperationContext::Compare),
            }
            return;
        }
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(view) => {
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::Compare {
                            view,
                            opened,
                            cursor: 0,
                            raw: false,
                            refreshing: None,
                            surface,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    // **A refusal from `diff` goes through the usual path, verbatim** (RFC 038
                    // decision 6). Unlike Block detail's file list there is nothing left to show
                    // beside it: this screen *is* the comparison.
                    self.surface(&error, OperationContext::Compare);
                }
            }
        }
    }

    /// Answers [`RequestKind::MergePlan`].
    ///
    /// **A decline is a banner, not a screen.** stikk's reason for naming no baseline is one
    /// sentence, and the reader is still in the picker's world -- the same shape `d`'s own
    /// declines take, rather than a screen whose only content is why there is no content.
    fn apply_merge_plan(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::MergePlanRead>,
    ) {
        let Some(index) = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq))
        else {
            return;
        };
        match result {
            Ok(stikk_core::MergePlanRead::Read(view)) => {
                // Minted before the borrow below, because a screen of its own is a surface of its own.
                let surface = self.mint_surface();
                if let Some(slot) = self.screens.get_mut(index) {
                    *slot = Screen::MergePlan { view, surface };
                }
            }
            Ok(stikk_core::MergePlanRead::Declined(reason)) => {
                self.screens.remove(index);
                self.banner = Some(reason);
            }
            Err(error) => {
                self.screens.remove(index);
                self.surface(&error, OperationContext::MergePlan);
            }
        }
    }

    /// Answers [`RequestKind::OpenBundle`].
    ///
    /// **A refusal and a band are screens here, not banners** — unlike the Merge plan's decline.
    /// The reader asked about one named file, and prikk's reason for not reading it is the whole
    /// answer to that question: a banner over the view they came from would put prikk's words
    /// where the path is not, and the path is what they would want to check.
    fn apply_open_bundle(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::BundleOpened>,
    ) {
        let Some(index) = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq))
        else {
            return;
        };
        match result {
            Ok(opened) => {
                // **A seal that does not match the key trusted under its id opens the warning
                // over the card** (RFC 063 decision 6): a reader who opened this bundle to
                // decide whether to import it is told the one thing that decides it, before
                // they read anything else. `Esc` dismisses the card and leaves the bundle
                // beneath, still listing what prikk would refuse.
                let warning = match &opened {
                    stikk_core::BundleOpened::Read(view) => view.warning.clone(),
                    _ => None,
                };
                // Minted before the borrow below, because a screen of its own is a surface of its own.
                let surface = self.mint_surface();
                if let Some(slot) = self.screens.get_mut(index) {
                    *slot = Screen::Bundle {
                        view: Box::new(opened),
                        surface,
                    };
                }
                if let Some(warning) = warning {
                    self.push_overlay(Overlay::TrustConflict {
                        warning: Box::new(warning),
                    });
                }
            }
            Err(error) => {
                self.screens.remove(index);
                self.surface(&error, OperationContext::Bundle);
            }
        }
    }

    /// Answers [`RequestKind::Verify`]. Re-runnable in place with `r`, like History and the
    /// Queue: the report stays visible while the new run works.
    fn apply_verify(&mut self, seq: u64, result: stikk_model::Result<stikk_core::VerifyView>) {
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::Verify { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            if let Some(Screen::Verify { refreshing, .. }) = self.screens.last_mut() {
                *refreshing = None;
            }
            // A reload is a new surface (RFC 067 decision 4); minted before the borrow.
            let reloaded = self.mint_surface();
            match result {
                Ok(fresh) => {
                    if let Some(Screen::Verify { view, surface, .. }) = self.screens.last_mut() {
                        // **Replaced, never merged.** A verdict is about the moment it was taken
                        // (RFC 040 decision 4), so the previous one is gone the instant this one
                        // lands -- there is no state in which the screen shows two runs at once.
                        *view = fresh;
                        *surface = reloaded;
                    }
                }
                Err(error) => self.surface(&error, OperationContext::Verify),
            }
            return;
        }
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(view) => {
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::Verify {
                            view,
                            raw: false,
                            refreshing: None,
                            surface,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    // **A refusal goes through the usual path, verbatim.** This screen *is* the
                    // report, so there is nothing left to show beside the failure -- and a
                    // damaged repository never arrives here, because the seam already read its
                    // exit 1 as the report it carried (RFC 040 decision 1).
                    self.surface(&error, OperationContext::Verify);
                }
            }
        }
    }

    fn apply_patch_detail(&mut self, seq: u64, result: stikk_model::Result<PatchDetailView>) {
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::PatchDetail { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            if let Some(Screen::PatchDetail { refreshing, .. }) = self.screens.last_mut() {
                *refreshing = None;
            }
            // A reload is a new surface (RFC 067 decision 4); minted before the borrow.
            let reloaded = self.mint_surface();
            match result {
                Ok(detail) => {
                    if let Some(Screen::PatchDetail { view, surface, .. }) = self.screens.last_mut()
                    {
                        *view = detail;
                        // The content changed shape; the next render clamps this to it.
                        *surface = reloaded;
                    }
                }
                Err(error) => self.surface(&error, OperationContext::LoadPatch),
            }
            return;
        }
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(view) => {
                    // Only a Queue drill-in reaches here, so the source is that patch id (§4.3).
                    let source = PatchSource::Queued {
                        patch_id: view.patch_id.clone(),
                        message: self.queued_message(&view.patch_id),
                    };
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::PatchDetail {
                            view,
                            raw: false,
                            source,
                            refreshing: None,
                            surface,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    self.surface(&error, OperationContext::LoadPatch);
                }
            }
        }
    }

    /// The message the Queue screen below holds for `patch_id`, for a later re-read to render with.
    /// Falls back to *not reported* when the Queue has since been popped or no longer lists the patch —
    /// which is absence, not an empty message (`C-T2c′`).
    fn queued_message(&self, patch_id: &str) -> PatchMessageState {
        self.screens
            .iter()
            .rev()
            .find_map(|screen| match screen {
                Screen::Queue { view, .. } => view
                    .patches
                    .iter()
                    .find(|patch| patch.id == patch_id)
                    .map(|patch| patch.detail_message.clone()),
                _ => None,
            })
            .unwrap_or(PatchMessageState::NotReported)
    }

    fn apply_changes(&mut self, seq: u64, result: stikk_model::Result<ChangesRead>) {
        // RFC 031 §7: an in-place refresh, as the Queue's; `hide_untracked` stays as the user set it, and
        // the view stays visible on error.
        let is_top_refresh = matches!(
            self.screens.last(),
            Some(Screen::Changes { refreshing: Some(s), .. }) if *s == seq
        );
        if is_top_refresh {
            if let Some(Screen::Changes { refreshing, .. }) = self.screens.last_mut() {
                *refreshing = None;
            }
            match result {
                Ok(read) => {
                    if let Some(Screen::Changes { view, history, .. }) = self.screens.last_mut() {
                        *view = read.view;
                        *history = read.history;
                    }
                }
                Err(error) => self.surface(&error, OperationContext::LoadChanges),
            }
            return;
        }
        let index = self
            .screens
            .iter()
            .position(|s| matches!(s, Screen::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(read) => {
                    // Minted before the borrow below, because a screen of its own is a surface of its own.
                    let surface = self.mint_surface();
                    if let Some(slot) = self.screens.get_mut(index) {
                        *slot = Screen::Changes {
                            view: read.view,
                            hide_untracked: self.hide_untracked_default,
                            history: read.history,
                            refreshing: None,
                            surface,
                        };
                    }
                }
                Err(error) => {
                    self.screens.remove(index);
                    self.surface(&error, OperationContext::LoadChanges);
                }
            }
        }
    }

    fn apply_refs(&mut self, seq: u64, result: stikk_model::Result<stikk_core::RefList>) {
        // **The restore read** (RFC 046 decision 5), which opened no overlay: it exists only so
        // the remembered ref can be checked against what prikk lists before anything is shown.
        // A failed read is an empty list, which makes every remembered ref "gone" — the safe
        // direction, and the fallback is today's rule.
        if self.restore_refs_pending == Some(seq) {
            self.restore_refs_pending = None;
            let refs = result.map(|list| list.refs).unwrap_or_default();
            self.ref_rows.clone_from(&refs);
            self.restore_refs = Some(refs);
            if self.ref_focus == RefFocus::Pending
                && let OrientationState::Loaded(view) = &self.state
            {
                let view = view.clone();
                self.resolve_session(&view);
            }
            return;
        }
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        if let Some(index) = index {
            match result {
                Ok(list) => {
                    // **The rows, kept beside the names** (RFC 044): `n`, `t` and `x` need to
                    // know whether a row is a tag and whether a branch is already closed, and
                    // those facts arrive with this read and nowhere else.
                    self.ref_rows.clone_from(&list.refs);
                    let named = list.unpublished_current.name().map(ToString::to_string);
                    // **The branch prikk named goes first** (RFC 037 decision 4). It is the branch
                    // the user is standing on, and in a fresh repository it is the only row — so
                    // the cursor's default position lands on the row they almost certainly want.
                    let mut refs: Vec<String> = named.iter().cloned().collect();
                    refs.extend(list.refs.into_iter().map(|entry| entry.name));
                    let unpublished_current = named.is_some();
                    let cursor = refs
                        .iter()
                        .position(|name| Some(name.as_str()) == self.focused_ref())
                        .unwrap_or(0);
                    // RFC 029 Handoff B §4: only an empty list offers the unpublished `heads/main`. A
                    // repository with other refs does not, because that is roadmap item 8's confusion.
                    //
                    // **And only where prikk cannot say** (RFC 037 decision 3). That row is a guess
                    // stikk made because prikk would not answer; from prikk 0.47 prikk answers, and
                    // a guess beside an answer is the worse of the two — including when the answer
                    // is `null`, where the guess would assert a branch prikk just denied.
                    let unpublished_main = refs.is_empty()
                        && matches!(
                            list.unpublished_current,
                            stikk_prikk::UnpublishedBranch::NotReported
                        );
                    self.cards.replace(
                        index,
                        Overlay::RefPicker {
                            refs,
                            cursor,
                            unpublished_main,
                            unpublished_current,
                        },
                    );
                }
                Err(error) => {
                    self.cards.remove(index);
                    self.surface(&error, OperationContext::ListRefs);
                }
            }
        }
    }

    /// Answers [`RequestKind::CommitPreview`] (RFC 014 §3). Three outcomes, all replacing (or removing)
    /// the `Overlay::Loading` placeholder [`Self::submit_commit_message`] pushed: blocked (`C-T4d`,
    /// stikk's own words — never routed through `present()`, since neither condition is an error),
    /// ready (arms the confirmation), or a genuine seam failure (the usual `present()` routing).
    fn apply_commit_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<CommitPreviewOutcome>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the preview resolved
        };
        // Consumed regardless of outcome: a blocked or failed preview leaves nothing to confirm, and a
        // ready one hands its pieces to the new `Confirming` state below — never both.
        let pending = self.pending_commit.take();
        match result {
            Ok(CommitPreviewOutcome::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            // RFC 027 decision 5: prikk says commit would refuse. In place of the loading placeholder,
            // as an overlay — never the one-line banner above, which cannot hold a path and prikk's
            // reason for each — and never through `present()`: nothing was attempted.
            Ok(CommitPreviewOutcome::WouldRefuse(paths)) => {
                self.cards
                    .replace(index, Overlay::CommitWouldRefuse { paths });
            }
            // RFC 034 §5: the same posture for a declaration prikk would refuse — an overlay, because
            // prikk's refusal is two sentences and a banner would clip it.
            Ok(CommitPreviewOutcome::WouldRefuseDeclarations(declarations)) => {
                self.cards.replace(
                    index,
                    Overlay::CommitWouldRefuseDeclarations { declarations },
                );
            }
            Ok(CommitPreviewOutcome::Ready { preview: _, token }) => {
                // **The message is inside the token now** (RFC 082 decision 7), which is why
                // nothing is taken out of the pending state here: this step only checks that a
                // commit really was pending before putting a confirmation on the stack.
                let Some(PendingCommit::AwaitingPreview) = pending else {
                    self.cards.remove(index);
                    return; // defensive: should not happen, but nothing to confirm without this
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_commit = Some(PendingCommit::Confirming { token });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Commit);
            }
        }
    }

    /// Answers [`RequestKind::CommitConfirmExecute`] (RFC 014 §3 step 4). On success, shows prikk's
    /// result verbatim and refreshes Orientation so the queue count reflects the new patch; on failure
    /// (`Stale`, `Declined`, the `CrossRef` race, or a genuine refusal), the usual `present()` routing.
    fn apply_commit_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::CommitResult>>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the response arrived
        };
        match result {
            Ok(outcome) => {
                self.cards.replace(
                    index,
                    Overlay::CommitResult {
                        result: outcome.result,
                    },
                );
                self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Commit);
            }
        }
    }

    /// Answers [`RequestKind::SealPreview`] (RFC 016 §5/§6). Mirrors
    /// [`Self::apply_commit_preview`]'s three-outcome shape: blocked (`C-T4d`, an empty queue or a
    /// cross-ref target, stikk's own words, never routed through `present()`), ready (opens the
    /// confirmation — seal's first act), or a genuine seam failure (the usual `present()` routing).
    fn apply_seal_preview(&mut self, seq: u64, result: stikk_model::Result<SealPreviewOutcome>) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the preview resolved
        };
        // Consumed regardless of outcome: a blocked or failed preview leaves nothing to confirm, and a
        // ready one hands its pieces to the new `Confirming` state below — never both.
        let pending = self.pending_seal.take();
        match result {
            Ok(SealPreviewOutcome::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            Ok(SealPreviewOutcome::Ready { token }) => {
                let Some(PendingSeal::AwaitingPreview { reff }) = pending else {
                    self.cards.remove(index);
                    return; // defensive: should not happen, but nothing to confirm without this
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_seal = Some(PendingSeal::Confirming {
                    token: *token,
                    reff,
                });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// Answers [`RequestKind::SealConfirmExecute`] (RFC 016 §5, the ceremony's tail — both acts already
    /// happened client-side before this was ever dispatched). On success, shows prikk's result verbatim
    /// and refreshes Orientation so the queue count reflects the seal; on failure (`Stale`, `Declined`,
    /// the `CrossRef` race, a trust refusal, or a genuine refusal), the usual `present()` routing.
    fn apply_seal_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::SealResult>>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the response arrived
        };
        match result {
            Ok(outcome) => {
                self.cards.replace(
                    index,
                    Overlay::SealResult {
                        result: outcome.result,
                    },
                );
                self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// Answers [`RequestKind::RefWritePreview`] (RFC 044). The same three-outcome shape commit's
    /// and seal's previews have: blocked (stikk's own words, never routed through `present()` --
    /// nothing was attempted and nothing refused), ready (arms the confirmation), or a genuine
    /// seam failure.
    fn apply_ref_write_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::RefWritePreview>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the preview resolved
        };
        // Consumed regardless of outcome, as commit's is: a blocked or failed preview leaves
        // nothing to confirm, and a ready one hands its pieces to `Confirming` below.
        let pending = self.pending_ref_write.take();
        match result {
            Ok(stikk_core::RefWritePreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
                // **The typed name survives a block too** (RFC 044 §3). A blocked close has no
                // prompt to come back to; a blocked create does, and retyping it would be the
                // reader's second attempt at a name stikk never sent.
                if let Some(PendingRefWrite::AwaitingPreview { op }) = pending
                    && let Some(prompt) = op.prompt()
                {
                    self.push_overlay(prompt);
                }
            }
            Ok(stikk_core::RefWritePreview::Ready { token }) => {
                let Some(PendingRefWrite::AwaitingPreview { op }) = pending else {
                    self.cards.remove(index);
                    return; // defensive: should not happen, but nothing to confirm without this
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_ref_write = Some(PendingRefWrite::Confirming { token, op });
            }
            Err(error) => {
                self.cards.remove(index);
                self.restore_prompt(pending);
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// Answers [`RequestKind::RefWriteConfirmExecute`] (RFC 044 decision 8).
    ///
    /// On success: prikk's lines verbatim, and **the ref lists are re-read**, so the new branch or
    /// tag is in the picker the next time it opens and a closed branch has moved to the closed
    /// rows. Nothing is parsed out of the lines themselves (trap 2) -- the lists are the state.
    ///
    /// On failure: the usual `present()` routing, with **the name prompt put back underneath it**
    /// carrying what the user typed, so dismissing prikk's refusal lands on the name again.
    fn apply_ref_write_confirm_execute(
        &mut self,
        seq: u64,
        kind: RefWriteKind,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::RefWrite>>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the response arrived
        };
        // Taken here and not at dispatch: this is the one place that knows whether the flow is
        // over (it succeeded) or the user is being handed their name back (it did not).
        let pending = self.pending_ref_write.take();
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::RefWrite::Done(lines) => {
                    self.cards
                        .replace(index, Overlay::RefWriteResult { kind, lines });
                    self.dispatch(RequestKind::Refs);
                }
                // The band is checked before the keys offer anything, so this is only reachable
                // if prikk changed under the session. stikk's own words, never prikk's silence.
                stikk_prikk::RefWrite::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::ref_writes_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                self.restore_prompt(pending);
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// Put a create's name prompt back, carrying what the user typed (RFC 044 §3). A close has no
    /// prompt, and a flow with nothing pending has nothing to restore.
    fn restore_prompt(&mut self, pending: Option<PendingRefWrite>) {
        let op = match pending {
            Some(
                PendingRefWrite::AwaitingPreview { op } | PendingRefWrite::Confirming { op, .. },
            ) => op,
            None => return,
        };
        if let Some(prompt) = op.prompt() {
            self.push_overlay(prompt);
        }
    }

    /// Answers [`RequestKind::SwitchPreview`] (RFC 045). The three-outcome shape commit, seal and
    /// the ref writes already have: blocked (stikk's own words, never through `present()` —
    /// nothing was attempted), ready (arms the confirmation), or a genuine seam failure.
    fn apply_switch_preview(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::SwitchPreview>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the preview resolved
        };
        let pending = self.pending_switch.take();
        match result {
            Ok(stikk_core::SwitchPreview::Blocked(reason)) => {
                self.cards.remove(index);
                self.banner = Some(reason);
            }
            Ok(stikk_core::SwitchPreview::Ready { token }) => {
                let Some(PendingSwitch::AwaitingPreview { target }) = pending else {
                    self.cards.remove(index);
                    return; // defensive: nothing to confirm without this
                };
                self.cards.replace(
                    index,
                    Overlay::Confirmation {
                        summary: Box::new(token.summary().clone()),
                        tier: token.tier(),
                        typed: String::new(),
                        error: None,
                    },
                );
                self.pending_switch = Some(PendingSwitch::Confirming { token, target });
            }
            Err(error) => {
                self.cards.remove(index);
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// Answers [`RequestKind::SwitchConfirmExecute`] (RFC 045 decision 8).
    ///
    /// On success: prikk's two streams verbatim, then **orientation, the ref lists and Changes
    /// are re-read**, and **focus moves to the branch switched to**. `FR-055` says a later *read*
    /// never moves focus; this is the user's own action, and leaving History on the old branch
    /// would show a worktree that is no longer its files.
    ///
    /// On failure: the usual `present()` routing. Every refusal here wrote nothing (F2).
    fn apply_switch_confirm_execute(
        &mut self,
        seq: u64,
        result: stikk_model::Result<stikk_core::Outcome<stikk_prikk::SwitchResult>>,
    ) {
        let index = self
            .cards
            .iter()
            .position(|o| matches!(o, Overlay::Loading { seq: s, .. } if *s == seq));
        let Some(index) = index else {
            return; // stale: the user navigated away before the response arrived
        };
        let target = match self.pending_switch.take() {
            Some(
                PendingSwitch::Executing { target } | PendingSwitch::Confirming { target, .. },
            ) => Some(target),
            Some(PendingSwitch::AwaitingPreview { .. }) | None => None,
        };
        match result {
            Ok(outcome) => match outcome.result {
                stikk_prikk::SwitchResult::Done { printed, noted } => {
                    self.cards
                        .replace(index, Overlay::SwitchResult { printed, noted });
                    if let Some(target) = target {
                        self.clear_ref_mark_on_ref_change(&target);
                        self.ref_focus = RefFocus::Ref(target.clone());
                        // **Changes is the one screen a switch makes wrong** (§3e). It compares
                        // the worktree against a baseline, and the worktree is now another
                        // branch's files -- so it is re-read against the branch switched to, not
                        // refreshed against the one that was left. History below it is not
                        // wrong: a screen shows its own ref, never the focused one (RFC 031
                        // review v1 §2.2), and that branch's lineage is unchanged.
                        if matches!(self.screens.last(), Some(Screen::Changes { .. })) {
                            let seq = self.dispatch(RequestKind::Changes {
                                reff: target.clone(),
                            });
                            if let Some(Screen::Changes {
                                view, refreshing, ..
                            }) = self.screens.last_mut()
                            {
                                view.reff = target;
                                *refreshing = Some(seq);
                            }
                        }
                    }
                    self.orientation_pending = Some(self.dispatch(RequestKind::Orient));
                    self.dispatch(RequestKind::Refs);
                }
                // The band is checked before the key offers anything, so this is only reachable
                // if prikk changed under the session.
                stikk_prikk::SwitchResult::Unavailable => {
                    self.cards.remove(index);
                    self.banner = Some(stikk_core::switch_unavailable(
                        self.prikk_minor().unwrap_or_default(),
                    ));
                }
            },
            Err(error) => {
                self.cards.remove(index);
                // **Back to the picker, under prikk's refusal** (§3e). A dirty worktree or a
                // file in the way is something the reader fixes and tries again, and the picker
                // is where the second attempt starts; the list is re-read on the way, because
                // the refusal may be about a ref that moved.
                self.reopen_ref_picker();
                self.surface(&error, OperationContext::Other);
            }
        }
    }

    /// Re-read the ref list and leave the picker where the reader left it.
    ///
    /// Pushed **under** whatever is surfaced next, so dismissing a refusal lands on the picker
    /// rather than on the screen behind it.
    fn reopen_ref_picker(&mut self) {
        let seq = self.dispatch(RequestKind::Refs);
        self.push_overlay(Overlay::Loading { what: "refs", seq });
    }

    /// Record that the worker thread itself has stopped (RFC 010 §7/ER-04) — there is no
    /// [`stikk_model::StikkError`] to route through `present()` for "the channel closed", so this is a
    /// direct fault, stated exactly once by the caller (repeating it on every subsequent poll would
    /// make the fault screen impossible to dismiss).
    pub fn worker_stopped(&mut self) {
        self.fault = Some(
            "the background worker stopped unexpectedly; your session is preserved, but nothing new \
             can be loaded until you restart stikk"
                .to_string(),
        );
    }

    /// prikk's minor version, when orientation has loaded.
    ///
    /// `None` before the first load, and on a load failure — which `present` reads as "cannot exclude
    /// prikk 0.28", the direction that keeps an explanation rather than hiding it (RFC 026 C §2).
    fn prikk_minor(&self) -> Option<u32> {
        match &self.state {
            OrientationState::Loaded(view) => Some(view.prikk_minor),
            OrientationState::Loading | OrientationState::Failed(_) => None,
        }
    }

    /// Route a seam error through the one presentation mapping (ER-03) and surface it accordingly.
    fn surface(&mut self, error: &stikk_model::StikkError, op: OperationContext) {
        match present(error, op, self.prikk_minor()) {
            Presentation::RefusalOverlay(card) => {
                self.refusals.record(card.verbatim.clone(), "refusal", op);
                self.push_overlay(Overlay::Refusal { card, cursor: 0 });
            }
            // Never folded into `RefusalOverlay`/`refusals` (design-review C1): nothing here is
            // prikk's message, so it must not be recorded as one nor rendered under prikk's label.
            Presentation::Stale {
                operation,
                cause,
                headline,
                gloss,
                next_steps,
            } => {
                self.push_overlay(Overlay::Stale {
                    operation,
                    cause,
                    headline,
                    gloss,
                    next_steps,
                    cursor: 0,
                });
            }
            Presentation::Banner { message, .. } | Presentation::RoutedIntoView { message, .. } => {
                self.banner = Some(message)
            }
            // **On the card it belongs to, not in the banner** (RFC 079 Handoff C §0.4).
            //
            // The variant is named `InConfirmation` and RFC 013 §4 says a declined attempt is
            // shown **in place** — *"the user is still mid-confirmation, not facing a new
            // failure"* — which is also what `Overlay::Confirmation::error`'s own documentation
            // says. This arm sent it to the banner instead, so **nothing ever set that field**:
            // a reader who mistyped a name saw the card vanish and a one-line banner behind it.
            //
            // **The banner is still the answer when no confirmation is on top.** `Limits` reaches
            // this arm too, and it can arrive with no card at all.
            Presentation::InConfirmation { message } => match self.confirmation_error_mut() {
                Some(slot) => *slot = Some(message),
                None => self.banner = Some(message),
            },
            Presentation::InlineGuidance { detail, toward: _ } => {
                // RFC 018 F2: this arm used to send `Target::TrustKeys` toward "see Glossary → Trust &
                // Keys" — there is no such section (`Keys` names the keybinding table; a user following
                // the old pointer after a signing-readiness refusal landed on what `j`/`k` do). A
                // pointer to a place that does not exist costs a navigation to discover that; no pointer
                // is the honest answer until `FR-104`'s Trust & Keys view exists to point at. `detail`
                // is already the complete, actionable message on its own for every `toward` value today.
                // The trust-refusal shape no longer reaches this arm at all (review v2, C1): its
                // explanation needs room to wrap, which this one-line banner cannot give it, so
                // `present()` routes it through `RefusalOverlay` above instead.
                //
                // `toward` stays load-bearing even though nothing here reads it: `present()`'s own
                // classification (RFC 012 F-b) still distinguishes `PrikkVersion` from `TrustKeys`, and
                // a future Trust & Keys view (`FR-104`) has somewhere real to route it once it exists.
                self.banner = Some(detail);
            }
            Presentation::PlainStatement { detail, original } => {
                self.banner = Some(match original {
                    Some(cause) => format!("{detail}: {cause}"),
                    None => detail,
                });
            }
            Presentation::FaultScreen { detail } => self.fault = Some(detail),
            // `Presentation` is `#[non_exhaustive]`: a class added later degrades to an honest banner
            // carrying prikk's own text, never a panic (RR-5 discipline).
            _ => self.banner = Some(error.to_string()),
        }
    }

    /// Activate a refusal card's next-step target (navigational only — NFR-S04).
    fn activate(&mut self, target: NextTarget) {
        match target {
            NextTarget::OpenView(view) => self.activate_view(view),
            NextTarget::Refresh => self.reload(),
            NextTarget::DismissAndResolveExternally => {}
            _ => {}
        }
    }

    /// Navigate to a view/overlay target (shared by refusal next-steps and the palette).
    fn activate_view(&mut self, target: Target) {
        self.banner = None;
        match target {
            Target::Orientation => self.screens.clear(),
            Target::History => self.open_history(),
            Target::RefPicker => self.open_ref_picker(),
            Target::Changes => self.open_changes(),
            Target::Queue => self.open_queue(),
            Target::Glossary => self.push_overlay(Overlay::Glossary),
            // RFC 016: the full-queue refusal's own next-step lands here — the same entry point the
            // palette's `op.seal` command uses (`Self::begin_seal`'s own capability pre-check applies
            // either way, so a session that cannot seal sees why, not a silently-armed ceremony).
            Target::Seal => self.begin_seal(),
            // Targets whose views land in later increments: no-op for now (the mapping is complete).
            Target::LockInspector | Target::TrustKeys | Target::Verify | Target::Doctor => {}
            _ => {}
        }
    }

    /// Run a palette command (already checked available).
    /// An id in the short form a seal confirmation and History both name one by.
    fn short_id(id: &str) -> String {
        id.chars()
            .take(stikk_core::confirm::SHORT_ID_CHARS)
            .collect()
    }

    /// **The keys a reader has here** (RFC 061 decision 5), for the key line — the same row and
    /// screen Enter's list is built from, so the line and the list cannot disagree about what a key
    /// does here.
    pub fn keys_here(&self) -> Vec<&'static stikk_core::Action> {
        let row = self.selected_row().map(|(kind, _)| kind);
        let screen = if self.cards.is_empty() {
            self.screen_kind()
        } else {
            None
        };
        stikk_core::actions::keys_here(row, screen)
    }

    /// **What Enter opens** (RFC 061 decision 3): the actions for the selected row, then for the
    /// screen, titled by the row itself.
    ///
    /// The entries come from [`stikk_core::actions::here`], so the list and the palette cannot
    /// disagree about what exists, what it is called or what key it has.
    fn open_action_list(&mut self) {
        let (row, subject) = self.selected_row().unzip();
        // **The picker's rows belong to the picker, not to the screen under it** (RFC 061 decision
        // 3): a ref row's list is the ref's eight actions, and the screen below is not *here*.
        let screen = if self.cards.is_empty() {
            self.screen_kind()
        } else {
            None
        };
        let entries = stikk_core::actions::here(row, screen);
        if entries.is_empty() {
            return;
        }
        let subject = subject.unwrap_or_else(|| self.screen_name().to_string());
        self.push_overlay(Overlay::ActionList {
            subject,
            entries,
            cursor: 0,
            readiness: self.readiness(),
            ref_focused: self.focused_ref().is_some(),
        });
    }

    /// Which screen is showing, for the catalog's `Where::Screen` (RFC 061 decision 1). `None` while
    /// a load is pending: a screen that has not arrived offers nothing of its own.
    fn screen_kind(&self) -> Option<stikk_core::ScreenKind> {
        use stikk_core::ScreenKind as Kind;
        Some(match self.screens.last() {
            None => Kind::Orientation,
            Some(Screen::History { .. }) => Kind::History,
            Some(Screen::BlockDetail { .. }) => Kind::BlockDetail,
            Some(Screen::Changes { .. }) => Kind::Changes,
            Some(Screen::Queue { .. }) => Kind::Queue,
            Some(Screen::PatchDetail { .. }) => Kind::PatchDetail,
            Some(Screen::Compare { .. }) => Kind::Compare,
            Some(Screen::Verify { .. }) => Kind::Verify,
            Some(Screen::Trust { .. }) => Kind::Trust,
            Some(Screen::MergePlan { .. }) => Kind::MergePlan,
            Some(Screen::Bundle { .. }) => Kind::Bundle,
            Some(Screen::Loading { .. }) => return None,
        })
    }

    /// What the screen itself is called, for an action list with no row to name.
    fn screen_name(&self) -> &'static str {
        match self.screens.last() {
            None => "Orientation",
            Some(Screen::History { .. }) => "History",
            Some(Screen::BlockDetail { .. }) => "Block",
            Some(Screen::Changes { .. }) => "Changes",
            Some(Screen::Queue { .. }) => "Queue",
            Some(Screen::PatchDetail { .. }) => "Patch",
            Some(Screen::Compare { .. }) => "Compare",
            Some(Screen::Verify { .. }) => "Verify",
            Some(Screen::Trust { .. }) => "Trust",
            Some(Screen::MergePlan { .. }) => "Merge plan",
            Some(Screen::Bundle { .. }) => "Bundle",
            Some(Screen::Loading { .. }) => "Loading",
        }
    }

    /// **The kind of row the cursor is on, and what to call it** (RFC 061 decision 3).
    ///
    /// The ref picker is included, because its rows are rows; every other overlay is a card that is
    /// read or chosen from, and answers Enter as it did before (trap 4).
    fn selected_row(&self) -> Option<(stikk_core::RowKind, String)> {
        use stikk_core::RowKind as Kind;
        if let Some(Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            ..
        }) = self.cards.top()
        {
            let name = if *unpublished_main {
                DEFAULT_REF.to_string()
            } else {
                refs.get(*cursor).cloned()?
            };
            let is_tag = self
                .ref_rows
                .iter()
                .find(|entry| entry.name == name)
                .is_some_and(stikk_prikk::RefEntry::is_tag);
            let what = if is_tag { "Tag" } else { "Branch" };
            return Some((Kind::Ref, format!("{what} {name}")));
        }
        if !self.cards.is_empty() {
            return None;
        }
        match self.screens.last() {
            Some(Screen::History { view, cursor, .. }) => {
                let row = view.blocks.get(*cursor)?;
                Some((
                    Kind::Block,
                    format!("Block {}", Self::short_id(&row.block_id)),
                ))
            }
            Some(Screen::BlockDetail { view, cursor, .. }) => {
                match stikk_core::block_cursor_row(view, *cursor)? {
                    stikk_core::BlockCursorRow::Patch(at) => {
                        let row = view.patches.rows().get(at)?;
                        Some((
                            Kind::BlockPatch,
                            format!("Patch {}", Self::short_id(&row.patch.patch_id)),
                        ))
                    }
                    stikk_core::BlockCursorRow::File(_) => {
                        let path = stikk_core::block_cursor_file(view, *cursor)?;
                        Some((Kind::File, format!("File {path}")))
                    }
                }
            }
            Some(Screen::Queue { view, cursor, .. }) => {
                let patch = view.patches.get(*cursor)?;
                Some((
                    Kind::QueuedPatch,
                    format!("Patch {}", Self::short_id(&patch.id)),
                ))
            }
            Some(Screen::Trust { view, cursor, .. }) => {
                let stikk_core::TrustView::Listed { rows, .. } = view else {
                    // No list, so no row to be about: the screen's own actions answer Enter.
                    return None;
                };
                let row = rows.get(*cursor)?;
                Some((
                    Kind::TrustKey,
                    format!("Key {}", Self::short_id(&row.key_id)),
                ))
            }
            _ => None,
        }
    }

    /// **Run one catalog action, by id** (RFC 061 decision 1). The palette, an action list and a key
    /// all arrive here, so there is one place that says what an action *does* — and the catalog is the
    /// one place that says what it is called and what key it has.
    ///
    /// Returns whether the id was one this build runs: `every_catalog_action_runs` asserts it for
    /// every entry, so an action the catalog lists and nothing answers cannot ship.
    pub fn run_action(&mut self, id: &str) -> bool {
        // **Nothing carried over from a selection made before this one** (review C3).
        self.front_end_choice = None;
        match id {
            // moving around
            "row.actions" => {
                if let Selected::FrontEnd(chosen) = self.select() {
                    self.front_end_choice = Some(chosen);
                }
            }
            "row.open" => self.select_screen_or_row(),
            "app.back" => self.back(),
            // **Three entries that are keys rather than operations.** `app.move`, `app.page` and
            // `app.ends` exist in the catalog so that both shortcuts sheets and the guide can
            // teach the keys from one place (RFC 061 decision 6, RFC 069 rule 7); what they do is
            // decided by `Intent::Up`, `Intent::Down`, `Intent::Page` and `Intent::Edge`, each of
            // which carries a direction an action cannot. **Chosen by name they do nothing**,
            // because *which way* is not in the choice -- the long-standing behaviour of
            // `app.move`, which these two now share.
            //
            // **And nobody can choose them by name any more**: `Action::by_name` is false for
            // these three and for `window.zones`, so `actions::matching` never offers them
            // (RFC 082 Handoff B §2, and its review v1 §2.2, which answered the question this
            // comment used to leave to the catalog's own RFC). This arm stays because the catalog
            // still holds the entries, and every entry must have an arm.
            "app.move" | "app.page" | "app.ends" => {}
            // the views
            "view.orientation" => self.activate_view(Target::Orientation),
            "view.history" => self.open_history(),
            "ref.pick" => self.open_ref_picker(),
            "view.changes" => self.open_changes(),
            "view.queue" => self.open_queue(),
            "view.verify" => self.open_verify(),
            "view.trust" => self.open_trust(),
            "view.glossary" => self.open_glossary(),
            "view.palette" => self.open_palette(),
            "view.operations" => self.open_operations(),
            "view.refresh" => self.reload(),
            "view.raw" => self.toggle_raw(),
            "session.refusals" => self.open_refusals(),
            "app.quit" => self.should_quit = true,
            // the operations
            "op.commit" => self.begin_commit(),
            "op.seal" => self.begin_seal(),
            "op.compare" => self.compare(),
            "changes.untracked" => self.toggle_untracked(),
            // a ref
            "ref.open-history" => self.focus_selected_ref(),
            "ref.switch" => self.begin_switch_branch(),
            "ref.merge-plan" => self.begin_merge_plan(),
            "ref.branch" => self.begin_create_branch(),
            "ref.tag" | "block.tag" => self.begin_create_tag(),
            "ref.close" => self.begin_close_branch(),
            "ref.export" => self.begin_export(),
            // a block, a file, a patch
            "block.open" | "file.open-patch" | "patch.open" => self.select_screen_or_row(),
            "block.mark" => self.mark_block(),
            "block.undo" => self.begin_undo_block(),
            "file.save" => self.begin_save_file(),
            "file.save-all" => self.begin_save_all(),
            // trust and bundles
            "trust.adopt" => self.begin_adopt_key(),
            "trust.remove" => self.begin_remove_key(),
            "bundle.open" => self.begin_open_bundle(),
            "bundle.import" => self.begin_import(),
            "merge.run" => self.begin_merge(),
            // a card's own key
            "seal.consent" => self.toggle_seal_consent(),
            // **Not an action this build runs.** `every_catalog_action_runs` refuses an id the
            // catalog lists and nothing here answers, so this arm is only ever reached by a caller
            // inventing an id.
            _ => return false,
        }
        true
    }

    /// The session's signing readiness (RFC 014 §6) — the tier-aware palette affordance and
    /// [`Self::begin_commit`]'s pre-check both need this, not a derived [`stikk_model::Capability`]
    /// alone, since
    /// only `Readiness` carries whether read-only mode is on. Defaults to
    /// [`stikk_model::Readiness::none`] before orientation has loaded (Viewer-equivalent, matching
    /// every other pre-load default in this file).
    #[must_use]
    fn readiness(&self) -> stikk_model::Readiness {
        match &self.state {
            OrientationState::Loaded(view) => view.readiness,
            _ => stikk_model::Readiness::none(),
        }
    }

    /// Whether this session's prikk persists a commit message (RFC 015 F2) — the commit-message
    /// prompt's copy needs this. Defaults to `false` (the pre-0.32 claim) if orientation has not
    /// loaded, which cannot actually happen in practice: [`Self::begin_commit`] is unreachable before
    /// then, since every key/palette path to it requires a loaded, non-Viewer capability first.
    #[must_use]
    fn messages_persist(&self) -> bool {
        match &self.state {
            OrientationState::Loaded(view) => view.prikk_persists_messages,
            _ => false,
        }
    }

    /// The repository root this app opened.
    #[must_use]
    pub fn repo(&self) -> &Path {
        &self.repo
    }

    /// The ref the session is focused on, or `None` while focus is pending or unfocused (RFC 029 Handoff
    /// B §2). Never a HEAD (FR-055).
    #[must_use]
    pub fn focused_ref(&self) -> Option<&str> {
        match &self.ref_focus {
            RefFocus::Ref(name) => Some(name),
            RefFocus::Pending | RefFocus::Unfocused => None,
        }
    }

    /// Which of focus's three states the session is in (RFC 029 Handoff B §2), for the status bar.
    #[must_use]
    pub fn ref_focus(&self) -> &RefFocus {
        &self.ref_focus
    }

    /// The focused ref for an action that needs one, or — with none — `C-T4d`'s reason in the banner
    /// and `None`, so the caller dispatches nothing (RFC 029 Handoff B §2).
    fn require_focus(&mut self) -> Option<String> {
        let focused = self.focused_ref().map(str::to_string);
        if focused.is_none() {
            self.banner = Some(stikk_core::no_focused_ref_reason());
        }
        focused
    }

    /// The current orientation load state (the root screen's data).
    #[must_use]
    pub fn state(&self) -> &OrientationState {
        &self.state
    }

    /// The transient banner, if any (design OP-03 banner/inline classes).
    #[must_use]
    pub fn banner(&self) -> Option<&str> {
        self.banner.as_deref()
    }

    /// The active fault message, if a stikk-internal fault occurred (ER-04).
    #[must_use]
    pub fn fault(&self) -> Option<&str> {
        self.fault.as_deref()
    }

    /// The session refusal history (FR-112), for the recent-refusals overlay and tests.
    #[must_use]
    pub fn refusals(&self) -> &RefusalHistory {
        &self.refusals
    }

    /// The count of requests currently awaiting a response, for the `⟳ n` status-bar indicator
    /// (TU-03).
    #[must_use]
    pub fn in_flight_count(&self) -> usize {
        self.operations
            .iter()
            .filter(|op| op.status == OperationStatus::Running)
            .count()
    }

    /// The session's background operations, oldest-first, for the Background Operations overlay
    /// (TU-01).
    #[must_use]
    pub fn operations(&self) -> &[Operation] {
        &self.operations
    }

    /// What the shell should render in the body region.
    #[must_use]
    pub fn focus(&self) -> Focus<'_> {
        match self.screens.last() {
            Some(Screen::Loading { what, .. }) => Focus::Loading(what),
            Some(Screen::History { view, cursor, .. }) => Focus::History(view, *cursor),
            Some(Screen::BlockDetail {
                view,
                cursor,
                surface,
                ..
            }) => Focus::BlockDetail(view, *cursor, *surface),
            Some(Screen::Changes {
                view,
                hide_untracked,
                history,
                surface,
                ..
            }) => Focus::Changes(view, *hide_untracked, history, *surface),
            Some(Screen::Queue {
                view,
                surface,
                cursor,
                ..
            }) => Focus::Queue(view, *surface, *cursor),
            Some(Screen::PatchDetail {
                view, raw, surface, ..
            }) => Focus::PatchDetail(view, *raw, *surface),
            Some(Screen::MergePlan { view, surface }) => Focus::MergePlan(view, *surface),
            Some(Screen::Bundle { view, surface }) => Focus::Bundle(view, *surface),
            Some(Screen::Verify {
                view,
                raw,
                refreshing,
                surface,
            }) => Focus::Verify(view, *raw, refreshing.is_some(), *surface),
            Some(Screen::Trust {
                view,
                cursor,
                surface,
            }) => Focus::Trust(view, *cursor, *surface),
            Some(Screen::Compare {
                view,
                opened,
                cursor,
                raw,
                surface,
                ..
            }) => Focus::Compare(CompareFocus {
                view,
                opened,
                cursor: *cursor,
                raw: *raw,
                surface: *surface,
            }),
            None => Focus::Orientation(&self.state),
        }
    }

    /// Mint a surface for a screen. Overlays' surfaces are minted by [`crate::cards::Cards`]
    /// itself, whenever the card on top changes.
    fn mint_surface(&mut self) -> Surface {
        self.cards.mint_for_screen()
    }

    /// **What the reader is reading now**: the top overlay, or the scrolling view under it.
    ///
    /// `None` on a screen with nothing to scroll (Orientation, History), where there is no surface
    /// for a front end to report about.
    ///
    /// (Named for the reading, because `App::surface` already means *"show this error"*.)
    #[must_use]
    pub fn reading_surface(&self) -> Option<Surface> {
        if self.cards.is_empty() {
            self.screens.last().and_then(Screen::surface)
        } else {
            Some(self.cards.surface())
        }
    }

    /// **The card on top, with the surface it is** (RFC 067 decision 4 / §4.1).
    ///
    /// One accessor, because the two are one fact: a card on top *is* the current surface, and
    /// handing them out together means the drawing cannot hold a card without the offsets that
    /// belong to it, nor have to answer for a surface that cannot be missing.
    #[must_use]
    pub fn top_card(&self) -> Option<(&Overlay, Surface)> {
        self.cards.top().map(|top| (top, self.cards.surface()))
    }

    /// **Core's judgment of the evidence, asked before the token leaves** (RFC 079 Handoff C
    /// §0.4) — `true` when the write may go.
    ///
    /// **A front end asking first does not move the gate.** `stikk_core::confirm` asks the same
    /// function in the worker, so a submit that forgot this still cannot write. What this buys is
    /// the card: on a decline the caller puts its pending state back and returns, and the reader
    /// keeps the card, keeps what they typed, and reads core's own sentence on it — which is what
    /// RFC 013 §4 asked for and what the `error` field was for all along.
    ///
    /// **The caller must restore its pending state when this is `false`.** Every submit takes the
    /// pending flow out of `self` before it can build the evidence, and a declined attempt is not
    /// the end of that flow.
    fn evidence_is_enough(
        &mut self,
        judged: stikk_model::Result<()>,
        op: OperationContext,
    ) -> bool {
        match judged {
            Ok(()) => true,
            Err(error) => {
                self.surface(&error, op);
                false
            }
        }
    }

    /// **The confirmation on top, by its inline-message field** — `None` if the card on top is
    /// anything else (RFC 079 Handoff C §0.4).
    fn confirmation_error_mut(&mut self) -> Option<&mut Option<String>> {
        match self.cards.top_mut() {
            Some(Overlay::Confirmation { error, .. }) => Some(error),
            _ => None,
        }
    }

    /// **Every surface a reader can still return to** (review v1 F1).
    ///
    /// Each screen on the stack that scrolls, and the card on top. A surface not in this list is
    /// unreachable for ever: its screen has been popped, or its card closed, and the surfaces are
    /// never reused — so the front end may forget whatever it was holding for it.
    ///
    /// **A screen deeper in the stack is live**, which is why this is the whole stack and not just
    /// the top: a reader who opens a card over a scrolled view, or walks into a deeper screen and
    /// comes back, returns to the view where they left it.
    #[must_use]
    pub fn live_surfaces(&self) -> Vec<Surface> {
        let mut live: Vec<Surface> = self.screens.iter().filter_map(Screen::surface).collect();
        if !self.cards.is_empty() {
            live.push(self.cards.surface());
        }
        live
    }

    /// **The front end reports what it saw** (RFC 067 decision 4), after it has laid a surface out.
    ///
    /// **A report for any surface but the current one is ignored**, which is the whole reason the
    /// surface is in the report: a draw that finished after the reader moved on cannot mark a newer
    /// card read. `seen` only ever goes from false to true, and only for its own surface.
    pub fn report_reading(&mut self, reading: Reading) {
        if self.reading_surface() != Some(reading.surface) {
            return;
        }
        let seen_already = self
            .reading
            .is_some_and(|o| o.surface == reading.surface && o.seen);
        self.reading = Some(Observed {
            surface: reading.surface,
            more_above: reading.more_above,
            at_end: reading.at_end,
            // **The latch** (RFC 060 decision 3): the end having been on screen is a fact about the
            // reader, not about the current offset.
            seen: seen_already || reading.at_end,
        });
    }

    /// **Ask the front end to move the current surface** (RFC 067 decision 4).
    ///
    /// The program changes nothing: where the rows are, and how far they go, is known only where
    /// the text was laid out. With no current surface there is nothing to scroll.
    fn scroll(&self, direction: Direction) -> Effect {
        self.scroll_by(direction, Step::Row)
    }

    /// **Ask the front end to move the current surface by `by`** (§3), which is [`Self::scroll`]
    /// for anything but a row.
    fn scroll_by(&self, direction: Direction, by: Step) -> Effect {
        match self.reading_surface() {
            Some(surface) => Effect::Scroll {
                surface,
                direction,
                by,
            },
            None => Effect::None,
        }
    }

    /// **Whether the keys that move through a text have a text to move through, here** (RFC 082
    /// Handoff B §3) — said once, and read by all six keys that ask it.
    ///
    /// `↑` and `↓` ask it for the half of their job that scrolls; `Page Up`, `Page Down`, `Home`
    /// and `End` ask it for the whole of theirs. **A reader on a list gets nothing from them**: the
    /// rows of a list are walked, not read, and what a page key should do to a selection is a later
    /// decision rather than one to guess at here.
    ///
    /// **A card first, because a card is on top of whatever screen is under it.** A card that is
    /// [`Overlay::is_a_list`] is walked; every other card is read. With no card, the screens that
    /// scroll are the ones with nothing to select: prikk's prose in Patch detail, the merge plan, a
    /// bundle, Changes and Verify's report -- and Block detail **only** where prikk offered no row
    /// at all, which is every block below its JSON floor.
    fn text_scrolls_here(&self) -> bool {
        if !self.cards.is_empty() {
            return !self.top_card_is_a_list();
        }
        match self.screens.last() {
            Some(
                Screen::PatchDetail { .. }
                | Screen::MergePlan { .. }
                | Screen::Bundle { .. }
                | Screen::Changes { .. }
                | Screen::Verify { .. },
            ) => true,
            Some(Screen::BlockDetail { view, .. }) => stikk_core::block_cursor_len(view) == 0,
            _ => false,
        }
    }

    /// **A page of text, or the whole of it, in one press** (§3).
    ///
    /// **The reading latch is not touched, and must not be** (the handoff's own *not sanctioned*):
    /// these keys change how quickly a reader reaches the end, never what reaching it means. The
    /// front end moves the text, draws it, and reports what it saw — the same path a row takes, so
    /// `End` marks a card read for exactly the reason nine thousand presses of `↓` would have.
    ///
    /// **`End` stops at the last row of the text.** Moving from there into a card's actions stays
    /// `↓`'s job, as it is today: a key that both scrolled to the end *and* moved the highlight
    /// would make the reader's last press do two things at once.
    fn through_the_text(&self, direction: Direction, by: Step) -> Effect {
        if !self.text_scrolls_here() {
            return Effect::None;
        }
        self.scroll_by(direction, by)
    }

    /// The last report, if it was about the surface that is current now.
    fn observed(&self) -> Option<Observed> {
        let surface = self.reading_surface()?;
        self.reading.filter(|o| o.surface == surface)
    }

    /// Whether the text is scrolled as far as it goes — **the question `↓` asks** before it moves a
    /// highlight into the actions (RFC 060 decision 3's one reading path).
    ///
    /// **No report means "at the end"**, which is what an undrawn card meant when the renderer
    /// wrote the offsets: `max` was zero, so `at_end` was true and `↓` moved the cursor. Every
    /// handler test that never draws depends on it.
    #[must_use]
    pub fn at_end(&self) -> bool {
        self.observed().is_none_or(|o| o.at_end)
    }

    /// Whether anything is scrolled off the top — what `↑` asks before it scrolls back. **No report
    /// means nothing is**, as an undrawn card's zero offset meant.
    #[must_use]
    pub fn more_above(&self) -> bool {
        self.observed().is_some_and(|o| o.more_above)
    }

    /// **Whether a confirmation may be offered at all** (RFC 060 decision 3): the whole card has
    /// been on screen. **No report means not read**, which is the safe failure — a front end that
    /// never reports leaves every confirmation closed.
    #[must_use]
    pub fn seen_whole_card(&self) -> bool {
        self.observed().is_some_and(|o| o.seen)
    }

    /// **What the reader has seen of the card on top**, in the shape `stikk_core::confirm` asks for
    /// (RFC 060 decision 3).
    ///
    /// Read *before* the card is popped, since popping gives the next overlay a reader of its own.
    /// `select` already refuses to dispatch without the latch; passing the real answer here is what
    /// makes core's own gate load-bearing rather than decorative.
    fn seen(&self) -> Seen {
        if self.seen_whole_card() {
            Seen::WholeCard
        } else {
            Seen::NotYet
        }
    }

    /// The top overlay's selection, where it has one — what `↑` asks before it scrolls (RFC 060
    /// decision 3). `None` for a card that is read rather than chosen from.
    fn overlay_cursor(&self) -> Option<usize> {
        match self.cards.top() {
            Some(
                Overlay::RefPicker { cursor, .. }
                | Overlay::Refusal { cursor, .. }
                | Overlay::Stale { cursor, .. }
                | Overlay::Palette { cursor, .. }
                | Overlay::ActionList { cursor, .. }
                | Overlay::Refusals { cursor, .. },
            ) => Some(*cursor),
            _ => None,
        }
    }

    /// **Whether the card on top is a list to walk rather than a text to read**
    /// ([`Overlay::is_a_list`]), and `false` when no card is open.
    fn top_card_is_a_list(&self) -> bool {
        self.cards.top().is_some_and(Overlay::is_a_list)
    }

    /// Push an overlay, and give it a reader of its own (RFC 060 decision 3).
    ///
    /// **Every card that reaches the top — by push, by replace or by pop — has a surface no earlier
    /// card had** (Handoff C §1.3). That is [`crate::cards::Cards`]'s doing, not this method's: it
    /// owns the stack and the surface together, so there is no way to put a card on top without
    /// minting. Until 0.22.1 this doc claimed to be *"the only way an overlay reaches the stack"*
    /// while twenty-six places replaced a card in its slot without minting, and a confirmation that
    /// took a short Loading card's place was born already read.
    ///
    /// **`pub(crate)`, deliberately** (review v1 F1). `Overlay`'s variants are public and
    /// constructible, so a public way onto the stack would let a front end show a confirmation card
    /// the program never decided to show -- built from a plan the front end made up -- and a key
    /// would then act on it. A card reaches the stack only where the program decided to open it.
    /// A test that needs one directly uses [`Self::push_overlay_for_test`].
    pub(crate) fn push_overlay(&mut self, overlay: Overlay) {
        self.cards.push(overlay);
    }

    /// Pop the top overlay; whatever is under it is a different card, with its own reader.
    fn pop_overlay(&mut self) -> Option<Overlay> {
        self.cards.pop()
    }

    /// The top overlay, if any (the one that renders and receives navigation keys).
    #[must_use]
    pub fn top_overlay(&self) -> Option<&Overlay> {
        self.cards.top()
    }

    /// Whether any overlay is open.
    #[must_use]
    pub fn has_overlay(&self) -> bool {
        !self.cards.is_empty()
    }

    /// Whether the run loop should exit.
    #[must_use]
    pub fn should_quit(&self) -> bool {
        self.should_quit
    }

    /// Request exit.
    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    /// Close the top overlay, if any.
    pub fn close_overlay(&mut self) {
        self.pop_overlay();
    }

    /// Push a screen directly, without loading through the seam — for tests.
    #[cfg(test)]
    pub(crate) fn push_screen(&mut self, screen: Screen) {
        self.screens.push(screen);
    }

    /// **Put a card on the stack directly** — test fixtures only.
    ///
    /// Named like the other fixtures, and behind the same feature, because it is one: a golden
    /// scene needs to draw a card no key sequence reaches (a confirmation with a consequence too
    /// long for any window), and that is a test's business and nobody else's. See
    /// [`Self::push_overlay`] for why no shipped build has a way in.
    #[cfg(any(test, feature = "test-fixtures"))]
    pub fn push_overlay_for_test(&mut self, overlay: Overlay) {
        self.push_overlay(overlay);
    }

    /// **Put a sentence in the banner directly** — test fixtures only (RFC 083 decision 3).
    ///
    /// Every `Blocked` arm of a preview's response does exactly this, so a rule that measures
    /// whether a blocked preview's sentence is *drawn whole* needs the same state without a
    /// round trip through a worker. The sentence a caller passes is core's; nothing here writes
    /// words of its own.
    #[cfg(any(test, feature = "test-fixtures"))]
    pub fn set_banner_for_test(&mut self, sentence: String) {
        self.banner = Some(sentence);
    }

    /// Focus a ref directly — for tests about how the status bar fits a long one (RFC 060
    /// decision 5).
    #[cfg(any(test, feature = "test-fixtures"))]
    pub fn focus_ref_for_tests(&mut self, reff: &str) {
        self.ref_focus = RefFocus::Ref(reff.to_string());
    }

    /// Surface a seam error directly — for tests (drives the ER-03 routing).
    #[cfg(any(test, feature = "test-fixtures"))]
    pub fn surface_error(&mut self, error: &stikk_model::StikkError, op: OperationContext) {
        self.surface(error, op);
    }
}

/// The next cursor index, clamped so it never runs off the end of a `len`-item list.
/// How many rows the Trust view offers a cursor — zero where there is no list at all.
fn trust_rows(view: &stikk_core::TrustView) -> usize {
    match view {
        stikk_core::TrustView::Listed { rows, .. } => rows.len(),
        stikk_core::TrustView::Unavailable(_) | stikk_core::TrustView::Failed(_) => 0,
    }
}

/// **How many rows the palette has for `filter`**, as a free function.
///
/// The same list as [`App::palette_matching`], counted where the cursor's own field is already
/// borrowed from the card stack and `self` cannot be asked.
fn palette_count(front_ends: &'static [&'static stikk_core::Action], filter: &str) -> usize {
    let needle = filter.to_ascii_lowercase();
    stikk_core::actions::matching(filter).len()
        + front_ends
            .iter()
            .filter(|action| {
                needle.is_empty() || action.name.to_ascii_lowercase().contains(&needle)
            })
            .count()
}

fn next_index(cursor: usize, len: usize) -> usize {
    if len == 0 {
        0
    } else {
        (cursor + 1).min(len - 1)
    }
}

/// Clamp an existing cursor to a (possibly shrunk) list length.
fn clamp_cursor(cursor: usize, len: usize) -> usize {
    if len == 0 { 0 } else { cursor.min(len - 1) }
}

#[cfg(test)]
mod tests;
