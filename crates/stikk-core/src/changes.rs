//! Worktree-vs-baseline (Changes) operation (design FR-034; RFC 008; RFC 009 F4).
//!
//! `changes_view` drives prikk's `worktree-status` — verified fixed as of prikk 0.28 (RFC 008; the
//! audit's UD-03 defect was 0.27.x). The operation is **version-gated**: below 0.28 it returns
//! stikk-authored guidance rather than invoking the pre-fix command, honoring FR-034's "must not
//! present the broken command's error to users." Everything here is read-only and path-level — prikk
//! reports *that* a file's bytes differ, never the content difference (the UD-09 ceiling), so no
//! per-file diff is fabricated (threat T-T4).
//!
//! [`ChangesView::queued_elsewhere`] carries prikk's queued-elsewhere report when the active WAL holds
//! queued work for a **different** ref (RFC 009 F4): shipped stikk silently dropped this warning and
//! then added its own contradicting "a commit still captures them" banner, which is exactly the
//! confident-but-wrong picture (`T-T4`) the threat model names as this project's worst failure. Below
//! prikk 0.39 it is prikk's sentence verbatim; at ≥ 0.39 prikk reports only the queued ref, and
//! [`queued_elsewhere_clauses`] words the warning as stikk's own, keeping every claim prikk's sentence
//! makes (RFC 027 F6). This operation transports the field; the frontend decides how to render it.
//!
//! Each entry carries prikk's `commit` verdict ([`Authoring`], RFC 027 decision 3) — `Unreported` below
//! prikk 0.39, never read as "authored".

use std::path::Path;

use crate::piece::Piece;
use stikk_model::{Result, StikkError};
use stikk_prikk::{Handshake, Orientation, Prikk, WorktreeStatus};

/// prikk's per-entry verdict and its queued-elsewhere report, re-exported so a front-end reads the view
/// model without reaching past this crate to the seam (RFC 027 decision 3, F6).
pub use stikk_prikk::{Authoring, DeclarationResolution, QueuedElsewhere, RenameDeclaration};

/// The lowest prikk version where `worktree-status` is reliable (RFC 008; UD-03 fixed at 0.28).
/// `pub(crate)`: the commit preview (RFC 014 §3) is derived from the same read and needs the same
/// gate — a preview built atop known-unreliable worktree-status would inherit UD-03's defect.
pub(crate) const WORKTREE_STATUS_MIN: (u32, u32, u32) = (0, 28, 0);

/// A change kind, mapped from prikk's per-path label so the view can group and style it. `Other`
/// preserves any future kind rather than dropping it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChangeKind {
    /// A tracked file whose bytes differ from the baseline.
    Modified,
    /// A tracked file absent from the worktree.
    Missing,
    /// A worktree file not in the baseline.
    Untracked,
    /// A path prikk cannot represent against the baseline (prikk's `unsupported-path`).
    Unsupported,
    /// A kind stikk does not yet model (kept verbatim, never dropped).
    Other(String),
}

impl ChangeKind {
    fn from_label(label: &str) -> Self {
        match label {
            "modified" => Self::Modified,
            "missing" => Self::Missing,
            "untracked" => Self::Untracked,
            "unsupported-path" => Self::Unsupported,
            other => Self::Other(other.to_string()),
        }
    }

    /// prikk's own word for this kind — the label `worktree-status` printed, including an unmodelled
    /// kind's word, so a front-end can show what prikk said rather than a stikk paraphrase (`ER-02`).
    /// Render it inert: an `Other` word is prikk's text.
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Modified => "modified",
            Self::Missing => "missing",
            Self::Untracked => "untracked",
            Self::Unsupported => "unsupported-path",
            Self::Other(word) => word,
        }
    }

    /// True for the untracked kind — the group the UD-08 display filter hides.
    #[must_use]
    pub fn is_untracked(&self) -> bool {
        matches!(self, Self::Untracked)
    }
}

/// One changed path, for the Changes view (design FR-034).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeEntry {
    /// The change kind.
    pub kind: ChangeKind,
    /// The repo-relative worktree path.
    pub path: String,
    /// prikk's own one-line description (preserved verbatim).
    pub note: String,
    /// Whether prikk's `commit` would author this entry — authored, refused with prikk's reason, or
    /// unreported below prikk 0.39 (RFC 027 decision 3). Orthogonal to [`Self::kind`].
    pub authoring: Authoring,
    /// Which half of a **paired** declared rename this entry is (RFC 032 decision 1), or `None`. Set only
    /// when prikk lists both halves beside the declaration; a declaration alone never marks an entry.
    pub rename: Option<RenameHalf>,
}

/// Which half of a paired declared rename an entry is (RFC 032 decision 1; Q1 ruled (a): prikk's two
/// rows stay, each annotated).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenameHalf {
    /// The `missing` entry at the declaration's source; carries the destination it is renamed to.
    Source {
        /// The declaration's `new_path`.
        new_path: String,
    },
    /// The `untracked` entry at the declaration's destination; carries the source it is renamed from.
    Destination {
        /// The declaration's `old_path`.
        old_path: String,
    },
}

impl RenameHalf {
    /// stikk's annotation, rendered after prikk's note (RFC 032 handoff §5). Carries repository text:
    /// render it inert.
    #[must_use]
    pub fn annotation(&self) -> Vec<Piece> {
        // **The other half's path is a name the repository chose** (RFC 036 review v1 §2.3): it
        // comes back as its own piece, so the frontend can render it under the identifier rule
        // rather than letting a double space in it collapse inside a sentence.
        match self {
            Self::Source { new_path } => vec![
                Piece::said("\u{b7} declared rename \u{2192} "),
                Piece::name(new_path.clone()),
            ],
            Self::Destination { old_path } => vec![
                Piece::said("\u{b7} declared rename \u{2190} "),
                Piece::name(old_path.clone()),
            ],
        }
    }

    /// True for the destination half, which the untracked filter never hides (RFC 032 decision 3).
    #[must_use]
    pub fn is_destination(&self) -> bool {
        matches!(self, Self::Destination { .. })
    }
}

/// What prikk's report shows about one rename declaration (RFC 032 decisions 1 and 2), classified **in
/// this order**, from the worktree report alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeclarationState {
    /// No `missing` entry at the source: the source is present again (rows 2 and 5). prikk's `commit`
    /// refuses. Checked first, because row 5 lists no entries at all.
    SourcePresent {
        /// Whether an `untracked` entry at the destination is listed. When it is not (row 5's state),
        /// `prikk mv {new} {old}` was measured at 0.42.0 to drop the declaration (RFC 032 A3).
        destination_listed: bool,
    },
    /// A `missing` entry at the source, but no `untracked` entry at the destination (rows 1 and 3):
    /// prikk authors a deletion, not a rename.
    DestinationAbsent,
    /// Both halves listed (rows A, B and C): prikk authors a rename.
    Paired,
}

/// One of prikk's rename declarations with what the report shows about it (RFC 032 handoff §3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredRename {
    /// The path the declaration renames from.
    pub old_path: String,
    /// The path it renames to.
    pub new_path: String,
    /// What **stikk inferred** from the report's two halves (RFC 032). Still computed at every version,
    /// and still what decides the sentences below prikk 0.44.
    pub state: DeclarationState,
    /// What **prikk itself says** the next commit will do with this declaration, at prikk ≥ 0.44 (RFC
    /// 034 decision 4). `Some` replaces the inference for every sentence; `None` below the band.
    pub resolution: Option<DeclarationResolution>,
    /// prikk's verbatim refusal, present exactly when [`Self::resolution`] is
    /// [`DeclarationResolution::Refused`]. It names prikk's own ways out, so stikk adds none.
    pub refusal: Option<String>,
    /// Whether the renamed file's content changed too — `None` is **unknown, never "unchanged"**.
    pub content_changed: Option<bool>,
    /// Whether its mode changed too, on the same terms.
    pub mode_changed: Option<bool>,
}

impl DeclaredRename {
    /// Whether the next commit authors this declaration as a rename: **prikk's own word inside the
    /// band, stikk's pairing below it** (RFC 034 decision 4; RFC 032 decision 1).
    #[must_use]
    pub fn is_rename(&self) -> bool {
        match &self.resolution {
            Some(resolution) => *resolution == DeclarationResolution::Rename,
            None => self.state == DeclarationState::Paired,
        }
    }

    /// stikk's sentence for a declaration the next commit will not author as a rename, or `None` when it
    /// will. Carries repository text: render it inert.
    ///
    /// **At prikk ≥ 0.44 this is prikk's own resolution** (RFC 034 decision 4), which knows *why* —
    /// a destination that is gone, one that is ignored, a source that was never tracked — where stikk
    /// could only see that the report listed one half. **Below the band** it is RFC 032's inference,
    /// with §6's corrected wording: the report not listing the destination is all stikk can say there.
    ///
    /// **A refused declaration gets no sentence here.** prikk's own refusal is shown instead, and
    /// commit is prevented (RFC 034 §5) rather than merely annotated.
    #[must_use]
    pub fn notice(&self) -> Option<String> {
        let (old, new) = (&self.old_path, &self.new_path);
        if let Some(resolution) = &self.resolution {
            return match resolution {
                DeclarationResolution::Rename | DeclarationResolution::Refused => None,
                DeclarationResolution::Deletion => Some(format!(
                    "declared rename {old} → {new}: {new} is not a file in the worktree, so prikk will record a deletion, not a rename"
                )),
                DeclarationResolution::DeletionIgnored => Some(format!(
                    "declared rename {old} → {new}: {new} is ignored, so prikk will record a deletion, not a rename"
                )),
                DeclarationResolution::NeverTracked => Some(format!(
                    "declared rename {old} → {new}: {old} was never tracked, so prikk will create {new} and drop the declaration"
                )),
                // A word this stikk does not model: say prikk's word and claim no outcome (`ER-02`).
                DeclarationResolution::Other(word) => Some(format!(
                    "declared rename {old} → {new}: prikk resolves it as \"{word}\", which this stikk does not know"
                )),
            };
        }
        match self.state {
            DeclarationState::Paired => None,
            // RFC 034 §6: below 0.44 the report cannot tell a destination that is gone from one that is
            // ignored — the ignored file **is** in the worktree, prikk simply does not list it — so the
            // sentence states only what the report shows.
            DeclarationState::DestinationAbsent => Some(format!(
                "declared rename {old} → {new}: prikk's report does not list {new}, so prikk will not author it as a rename"
            )),
            DeclarationState::SourcePresent { destination_listed } => {
                let sentence = format!(
                    "declared rename {old} → {new}: {old} is present again, and prikk refuses to commit until the declaration is resolved"
                );
                // A3: offered only where measured — the destination gone. With both copies present
                // (row 2) prikk refuses the move, and stikk does not advise moving a user's files.
                Some(if destination_listed {
                    sentence
                } else {
                    format!("{sentence}; in a terminal, prikk mv {new} {old} drops it")
                })
            }
        }
    }

    /// What prikk reports a resolved rename **also** does, at prikk ≥ 0.44 (RFC 034 §4): its content, its
    /// mode, both, or — when prikk reports `null`, as it does for a destination that is not a regular
    /// file — **nothing at all**, because unknown is not "unchanged" (`C-T2c′`).
    ///
    /// `None` is silence, and silence is the true statement when nothing else changed.
    #[must_use]
    pub fn content_sentence(&self) -> Option<String> {
        if self.resolution != Some(DeclarationResolution::Rename) {
            return None;
        }
        let (old, new) = (&self.old_path, &self.new_path);
        let also = match (self.content_changed, self.mode_changed) {
            (Some(true), Some(true)) => "its content and mode changed too",
            (Some(true), _) => "its content changed too",
            (_, Some(true)) => "its mode changed too",
            _ => return None,
        };
        Some(format!("declared rename {old} → {new}: {also}"))
    }

    /// **What prikk reports this rename also does**, as a type the card's row carries (RFC 082
    /// decision 2, as the review §2.2 reads it).
    ///
    /// The same two fields [`Self::content_sentence`] reads, and the same silence: prikk's `null`
    /// and prikk's `false` are both [`crate::confirm::RenameAlso::Nothing`], because *unknown* is
    /// not *unchanged* (`C-T2c′`) and a row must not claim either.
    ///
    /// **Only for a declaration prikk will author as a rename.** For any other resolution there
    /// is no rename row for this to sit on.
    #[must_use]
    pub fn rename_also(&self) -> crate::confirm::RenameAlso {
        use crate::confirm::RenameAlso;
        if self.resolution != Some(DeclarationResolution::Rename) {
            return RenameAlso::Nothing;
        }
        match (self.content_changed, self.mode_changed) {
            (Some(true), Some(true)) => RenameAlso::ContentAndMode,
            (Some(true), _) => RenameAlso::Content,
            (_, Some(true)) => RenameAlso::Mode,
            _ => RenameAlso::Nothing,
        }
    }
}

/// Said once under the entries when any declared rename is paired and prikk refuses nothing (RFC 032
/// decision 1; F3; amendment A7). Emitted through [`ChangesView::content_note`], never directly.
pub const RENAME_CONTENT_NOTE: &str = "a declared rename is authored as a rename; prikk does not report whether its content also changed";

/// **The headline of a Changes screen** (Handoff C §3, A4).
///
/// Core already decided the first of the three — a ref with no published history has no baseline
/// to be clean against, and [`RefHistory::changes_headline`] says so in its own words. **The
/// other two were each front end's**, and both asked `clean` the same way; the decision is which
/// of the three, and that is here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Headline {
    /// Core's own sentence for a ref with no published history, with the ref's rendered name
    /// inside it.
    NoPublishedHistory(String),
    /// Clean against the baseline.
    Clean,
    /// This many changes against the baseline.
    Changes(usize),
}

/// **Whether prikk reported what a commit would refuse** (Handoff C §3, A5).
///
/// Three facts, and `None` is not `Some(0)` (`C-T2c′`): below prikk 0.39 there is no verdict on
/// what a commit would refuse, which is not the same as a verdict of none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedCount {
    /// prikk reported this many refusals.
    Reported(u64),
    /// **This prikk does not report a verdict**, and the worktree is not clean, so the absence is
    /// worth saying.
    NotReported,
    /// prikk reported nothing to refuse and the worktree is clean: there is nothing to say.
    NothingToRefuse,
}

/// **stikk's standing sentence about what a commit takes** (Handoff C §3, B4; `UD-06`)./// **stikk's standing sentence about what a commit takes** (Handoff C §3, B4; `UD-06`).
///
/// Said under Changes' entries, always: a reader who has just used the untracked filter is
/// looking at a screen that hides rows a commit would still take, and prikk has no staging area
/// to explain it with. **A constant rather than a claim**, because it is true of every report —
/// which is why it belongs in one place and not in each front end that says it.
pub const COMMITS_ARE_WHOLE_WORKTREE: &str =
    "commits are whole-worktree — there is no staging, and untracked files can be hidden";

/// **What a Changes screen with no rows on it means** (Handoff C §3, B6)./// **What a Changes screen with no rows on it means** (Handoff C §3, B6).
///
/// Three different facts, and the two front ends told two of them apart differently: the terminal
/// said *"the worktree matches the baseline"* where prikk listed nothing and called the worktree
/// clean, and said nothing at all otherwise; the window said *"Nothing to list here."* whenever
/// the rows it had to draw came to none — **including where the display filter had hidden every
/// one of them on a worktree that does not match the baseline**. One is a claim about the
/// worktree; the other is a claim about a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NothingListed {
    /// **prikk listed no change and called the worktree clean**: it matches the baseline.
    TheWorktreeMatchesTheBaseline,
    /// **The display filter is hiding every change prikk listed** (`UD-08`), so the screen is
    /// empty and the worktree is not. The filter's own line says how many it hid.
    EveryRowIsHidden,
    /// **prikk listed nothing and did not call the worktree clean.** stikk says only what it can:
    /// nothing was listed. Neither of the other two claims would be true of this report.
    NothingWasListed,
}

/// **Whose warning is above the entries** (Handoff C §3, A2 and B7)./// **Whose warning is above the entries** (Handoff C §3, A2 and B7).
///
/// The same distinction decided in two places on Changes: which warning the untracked filter's
/// line points a reader at, and whose words the warning itself is. Both front ends read
/// [`QueuedElsewhere`]'s two variants for it, and each read them differently — the terminal named
/// which warning in both lines, and the window named neither.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WarningVoice {
    /// **prikk's own sentence, verbatim** (`ER-02`, below prikk 0.39): stikk did not write it and
    /// does not paraphrase it.
    Prikks,
    /// **stikk's own clauses**, written from the ref prikk reported as holding the queued work
    /// ([`queued_elsewhere_clauses`], prikk ≥ 0.39).
    Stikks,
}

/// Whose warning a queued-elsewhere report becomes (Handoff C §3, A2 and B7).
#[must_use]
pub fn warning_voice(elsewhere: &QueuedElsewhere) -> WarningVoice {
    match elsewhere {
        QueuedElsewhere::Note(_) => WarningVoice::Prikks,
        QueuedElsewhere::Ref(_) => WarningVoice::Stikks,
    }
}

/// **What the untracked filter says about the rows it hid** (Handoff C §3, A2).
///
/// The filter is display-only (`UD-08`), so a screen that hid rows says so — and **its usual
/// claim can be the opposite of true**. While prikk reports work queued for another ref, hidden
/// untracked files may be work already committed there, so *"a commit still captures them"* would
/// contradict prikk's own warning and prikk's fact is the true one (RFC 009 decision 3).
///
/// **Which warning it points at is part of the claim**, not a wording: a reader told to read *the*
/// warning above, on a screen that can carry either prikk's sentence or stikk's, has to work out
/// which. The terminal said which; the window did not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenUntracked {
    /// No queued-elsewhere warning is present, so the plain claim holds: a commit captures the
    /// hidden files whether they are listed or not.
    ACommitCapturesThem,
    /// **A warning is above, and it is the true account** — read it before assuming the hidden
    /// files are safe to lose. Carries whose warning it is.
    ReadTheWarning(WarningVoice),
}

/// **The first prikk minor that can declare a rename**/// **The first prikk minor that can declare a rename** (RFC 032): below it `declarations` is empty
/// as a version fact, and no count of renames is a fact at all.
pub const RENAMES_FROM_MINOR: u32 = 38;

/// **Whether this prikk reports declared renames, and how many are paired** (Handoff C §3, A6).
///
/// The one decision in Handoff B's inventory that had **already drifted**: the terminal showed the
/// count wherever prikk could declare a rename (`prikk_minor >= 38`), and the window guessed the
/// band from the data — *"a declaration or a paired rename is present"* — so on prikk ≥ 0.38 with
/// nothing renamed the terminal said `renames 0` and the window said nothing.
///
/// **`renames 0` is not silence** (RFC 032): it says prikk reports renames here and found none.
/// Silence says nothing about whether renames are reported at all, and no amount of data can tell
/// the two apart — which is why the band, and not the data, decides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenamesClaim {
    /// prikk declares renames on this version, and this many declarations are paired.
    Reported(u64),
    /// **This prikk cannot declare a rename**, so there is no count to report (below
    /// [`RENAMES_FROM_MINOR`]).
    NotReported,
}

/// Whether a ref has published history, and when not, what the queue holds for it (RFC 032 decision 5,
/// Whether a ref has published history, and when not, what the queue holds for it (RFC 032 decision 5,
/// amendment A2). **Never inside [`ChangesView`]**: commit's confirmation re-reads the worktree and
/// requires an equal view, and this is not read from the worktree report (handoff §4, trap 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefHistory {
    /// The ref appears in prikk's `refs()`.
    Published,
    /// The ref does not appear in prikk's `refs()`.
    Unpublished(UnpublishedQueue),
}

/// What the active queue holds for an unpublished ref, from Orientation's `queued_patches` and
/// `queued_target` alone (RFC 032 A2). **Nothing is inferred from `tracked`.**
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnpublishedQueue {
    /// No queued patch.
    Empty,
    /// `n` queued patches, and prikk reports this ref as their target.
    ForThisRef(u64),
    /// Queued patches for another ref, or a count with no target reported.
    NotThisRef,
}

impl RefHistory {
    /// Decide from prikk's facts: `refs()` membership, then the queue (RFC 032 A2).
    #[must_use]
    pub fn from_facts(
        reff: &str,
        refs: &[stikk_prikk::RefEntry],
        queued_patches: u64,
        queued_target: Option<&str>,
    ) -> Self {
        if refs.iter().any(|entry| entry.name == reff) {
            return Self::Published;
        }
        Self::Unpublished(match (queued_patches, queued_target) {
            (0, _) => UnpublishedQueue::Empty,
            (n, Some(target)) if target == reff => UnpublishedQueue::ForThisRef(n),
            _ => UnpublishedQueue::NotThisRef,
        })
    }

    /// The Changes headline in place of `N change(s) against baseline` or `clean against baseline`, or
    /// `None` when the ref is published (RFC 032 A2). Carries a ref name: render it inert.
    #[must_use]
    pub fn changes_headline(&self, reff: &str, clean: bool) -> Option<String> {
        let Self::Unpublished(queue) = self else {
            return None;
        };
        Some(match (queue, clean) {
            (UnpublishedQueue::Empty, false) => format!(
                "{reff} has no published history — every file is listed as untracked, and a commit would be its first"
            ),
            (UnpublishedQueue::Empty, true) => {
                format!("{reff} has no published history, and nothing in the worktree to commit")
            }
            (UnpublishedQueue::ForThisRef(n), false) => format!(
                "{reff} has no published history yet — its {n} queued patch(es) are the baseline here, and nothing is sealed"
            ),
            (UnpublishedQueue::ForThisRef(n), true) => format!(
                "{reff} has no published history yet — nothing in the worktree beyond its {n} queued patch(es), and nothing is sealed"
            ),
            (UnpublishedQueue::NotThisRef, _) => format!("{reff} has no published history"),
        })
    }

    /// Commit's card line under the targets, or `None` when the ref is published (RFC 032 A2). A clean
    /// worktree never reaches the card. Carries a ref name: render it inert.
    #[must_use]
    pub fn card_line(&self, reff: &str) -> Option<String> {
        let Self::Unpublished(queue) = self else {
            return None;
        };
        Some(match queue {
            UnpublishedQueue::Empty => {
                format!("{reff} has no published history: this would be its first commit")
            }
            UnpublishedQueue::ForThisRef(n) => format!(
                "{reff} has no published history: this adds to its {n} queued patch(es), and nothing is sealed until the queue is sealed"
            ),
            UnpublishedQueue::NotThisRef => format!("{reff} has no published history"),
        })
    }
}

/// What the Changes operation returns (RFC 032 handoff §4): the view, and **beside it**, never inside it,
/// whether the ref has published history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangesRead {
    /// The worktree-vs-baseline view, a pure function of prikk's worktree report.
    pub view: ChangesView,
    /// Whether the ref has published history, and what the queue holds for it.
    pub history: RefHistory,
}

/// Worktree-vs-baseline status for the focused ref (design FR-034; RFC 008). Path-level: the counts
/// and the changed paths, never a per-file content diff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangesView {
    /// The ref whose replay baseline the worktree was compared against.
    pub reff: String,
    /// True when the worktree matches the baseline.
    pub clean: bool,
    /// Tracked files in the baseline.
    pub tracked: u64,
    /// Files unchanged from the baseline.
    pub unchanged: u64,
    /// Tracked files absent from the worktree.
    pub missing: u64,
    /// Tracked files whose bytes differ.
    pub modified: u64,
    /// Worktree files not in the baseline.
    pub untracked: u64,
    /// Paths prikk cannot represent.
    pub unsupported: u64,
    /// Entries prikk reports `commit` would refuse: `Some(n)` at prikk ≥ 0.39, **`None` below it —
    /// never `Some(0)`** (RFC 027 decision 3, `C-T2c′`).
    pub refused: Option<u64>,
    /// **Declarations** prikk reports `commit` would refuse: `Some(n)` at prikk ≥ 0.44, `None` below it
    /// (RFC 034 decision 4). A different fact from [`Self::refused`], which counts paths — the two are
    /// measured to disagree in both directions, and commit's preview reads both.
    pub refused_declarations: Option<u64>,
    /// The changed paths (the counts summarize these).
    pub entries: Vec<ChangeEntry>,
    /// Present when the active WAL holds queued patches for a **different** ref than the one asked
    /// about — paths listed "untracked" above may be committed-but-unsealed work (RFC 009 F4). Below
    /// prikk 0.39 it is prikk's sentence, verbatim and never paraphrased (`ER-02`); at ≥ 0.39 it is
    /// prikk's queued ref, which a front-end words with [`queued_elsewhere_clauses`] as its own (RFC 027
    /// F6). Either way, while this is present the UD-08 untracked filter's "a commit still captures
    /// them" claim is suppressed and replaced by a pointer to the warning, because the two would
    /// otherwise contradict each other and prikk's fact is the true one (RFC 009 decision 3).
    pub queued_elsewhere: Option<QueuedElsewhere>,
    /// prikk's live rename declarations, each authored into the next commit as a `RenamePath` (RFC 030
    /// amendment A1). **Carried so that equality covers them**: commit's confirmation compares the view
    /// it re-reads against the one it previewed, and a declaration made in between leaves every entry
    /// unchanged. Empty below prikk 0.38 as a version fact. **Nothing renders them yet** — showing a
    /// declaration in the preview is roadmap item 11.
    pub declarations: Vec<RenameDeclaration>,
    /// Each declaration, classified from this report alone (RFC 032 handoff §3), in `declarations`' order.
    /// Derived from the report, so commit's preview and its re-read still build equal views.
    pub declared_renames: Vec<DeclaredRename>,
    /// The number of paired declared renames (RFC 032 decision 1).
    pub renames: u64,
    /// **What prikk left out of this report** (RFC 086 decision 8; prikk >= 0.70): carried as
    /// prikk reported it, and turned into rows by [`crate::left_out_by_prikk`] -- the one builder
    /// the commit card uses too, so the two places say it alike.
    ///
    /// **Carried so that equality covers it**, as [`Self::declarations`] is: commit's confirmation
    /// compares the view it re-reads against the one it previewed, and a repository made inside
    /// the worktree in between changes this list and no entry.
    ///
    /// Empty below the band as a version fact, not an unreported zero.
    pub skipped: Vec<stikk_prikk::SkippedPath>,
}

impl ChangesView {
    /// **The headline of this screen** (Handoff C §3, A4).
    ///
    /// `reff` is the ref's name as the front end renders it — core's sentence carries it, and how
    /// a name is drawn is the front end's (RFC 036).
    #[must_use]
    pub fn headline(&self, history: &RefHistory, reff: &str) -> Headline {
        match history.changes_headline(reff, self.clean) {
            Some(sentence) => Headline::NoPublishedHistory(sentence),
            None if self.clean => Headline::Clean,
            None => Headline::Changes(self.entries.len()),
        }
    }

    /// **Whether prikk reported what a commit would refuse** (Handoff C §3, A5).
    #[must_use]
    pub fn refused_claim(&self) -> RefusedCount {
        match (self.refused, self.clean) {
            (Some(refused), _) => RefusedCount::Reported(refused),
            (None, false) => RefusedCount::NotReported,
            (None, true) => RefusedCount::NothingToRefuse,
        }
    }

    /// **What this screen may say where it has no row to draw** (Handoff C §3, B6), or `None`
    /// where it has one.
    ///
    /// `shown` is how many rows the front end is drawing, which is the filter's business and so
    /// the front end's; what an empty screen *means* is here.
    #[must_use]
    pub fn nothing_listed(&self, shown: usize) -> Option<NothingListed> {
        if shown > 0 {
            return None;
        }
        Some(match (self.entries.is_empty(), self.clean) {
            (true, true) => NothingListed::TheWorktreeMatchesTheBaseline,
            (true, false) => NothingListed::NothingWasListed,
            (false, _) => NothingListed::EveryRowIsHidden,
        })
    }

    /// **What the untracked filter's line claims about the rows it hid** (Handoff C §3, A2).
    ///
    /// The count of hidden rows is the front end's: the program decides which rows the filter
    /// leaves out (`UD-08`), and this says what may be claimed about them once it has.
    #[must_use]
    pub fn hidden_untracked_claim(&self) -> HiddenUntracked {
        match &self.queued_elsewhere {
            None => HiddenUntracked::ACommitCapturesThem,
            Some(elsewhere) => HiddenUntracked::ReadTheWarning(warning_voice(elsewhere)),
        }
    }

    /// **Whether the renames count is a fact here** (Handoff C §3, A6).
    ///
    /// `prikk_minor` is the version fact both front ends already hold — the terminal's shell read
    /// it to build its `Bands`, and the window's program carries the same Orientation view. **The
    /// condition is here**, so neither front end can decide the band for itself again.
    #[must_use]
    pub fn renames_claim(&self, prikk_minor: u32) -> RenamesClaim {
        if prikk_minor >= RENAMES_FROM_MINOR {
            RenamesClaim::Reported(self.renames)
        } else {
            RenamesClaim::NotReported
        }
    }

    /// [`RENAME_CONTENT_NOTE`], when this report has a paired declared rename to say it about — and
    /// **`None` while prikk reports that `commit` would refuse something** (RFC 032 amendment A7).
    ///
    /// **Why a refusal withholds it.** The sentence promises an outcome: *authored as a rename*. One refused
    /// entry refuses the whole commit (RFC 027 F2), so prikk would author **nothing** — and a paired rename
    /// whose own destination is the refused entry is exactly the measured case (a symlink at `{new}`). A
    /// `refused —` marker elsewhere on the screen does not make the promise true (`C-T2b`).
    ///
    /// **prikk's verdict only.** Below prikk 0.39 [`Self::refused`] is `None`: the verdict is **unreported,
    /// never a zero** (`C-T2c′`), so the sentence stays exactly as it was. At prikk 0.43 this becomes
    /// `resolution`, prikk's own word for what each declaration will do.
    #[must_use]
    pub fn content_note(&self) -> Option<&'static str> {
        if self.renames == 0 || self.refused.is_some_and(|refused| refused >= 1) {
            return None;
        }
        // RFC 034 §4: **false at prikk ≥ 0.44**, where prikk reports content and mode per rename and
        // `DeclaredRename::content_sentence` says what it reports. A resolution present anywhere is the
        // band, since the reader fills it for every declaration or none.
        if self
            .declared_renames
            .iter()
            .any(|declaration| declaration.resolution.is_some())
        {
            return None;
        }
        Some(RENAME_CONTENT_NOTE)
    }
}

/// Produce the Changes view for `reff` (design FR-034; RFC 008), with whether `reff` has published history
/// beside it (RFC 032 decision 5, A2).
///
/// **Three reads, and a race accepted, not hidden:** `worktree-status`, `refs()` and Orientation. A
/// terminal `prikk commit` or `prikk seal` landing between them can show the no-published-history words
/// once for a state that has just moved. RFC 031's check notices and refreshes within five seconds, and
/// RFC 030's change token stops a confirmation armed on the old state.
///
/// # Errors
/// [`StikkError::NotReady`] when the prikk version predates the `worktree-status` fix (< 0.28), so the
/// caller shows guidance rather than the broken command's output (FR-034/UD-03). Otherwise propagates
/// any [`StikkError`] the seam raises (a bad ref, an unrecognized shape), including a failed `refs()` or
/// Orientation read: publication is never guessed.
pub fn changes_view(prikk: &impl Prikk, repo: &Path, reff: &str) -> Result<ChangesRead> {
    let handshake = prikk.handshake()?;
    ensure_worktree_status_supported(&handshake)?;
    let status = prikk.worktree_status(repo, reff)?;
    let view = from_status(status);
    let history = ref_history(prikk, repo, reff)?;
    Ok(ChangesRead { view, history })
}

/// Read whether `reff` has published history (RFC 032 decision 5, A2): `refs()` membership, closed and
/// received refs included, then Orientation's queue facts.
///
/// # Errors
/// Propagates a failed `refs()` or Orientation read.
pub(crate) fn ref_history(prikk: &impl Prikk, repo: &Path, reff: &str) -> Result<RefHistory> {
    // **`.refs` and nothing else** (RFC 037 F4). prikk kept `branches[]` unchanged and added the
    // unpublished current branch as a separate field precisely so this test would keep its meaning:
    // a branch with no published history must not become "published" by being reported.
    let refs = prikk.refs(repo)?.refs;
    let orientation = prikk.orientation(repo)?;
    Ok(history_from(reff, &refs, &orientation))
}

pub(crate) fn history_from(
    reff: &str,
    refs: &[stikk_prikk::RefEntry],
    orientation: &Orientation,
) -> RefHistory {
    RefHistory::from_facts(
        reff,
        refs,
        orientation.queued_patches,
        orientation.queued_target.as_deref(),
    )
}

/// Refuse with stikk-authored guidance, rather than invoke the pre-fix command, below prikk 0.28
/// (RFC 008; UD-03). Shared with the commit preview (RFC 014 §3), which is derived from the same
/// `worktree-status` read and would otherwise inherit the same unreliability silently.
///
/// # Errors
/// [`StikkError::NotReady`] below the floor.
pub(crate) fn ensure_worktree_status_supported(handshake: &Handshake) -> Result<()> {
    let version = handshake.version;
    if (version.major, version.minor, version.patch) < WORKTREE_STATUS_MIN {
        return Err(StikkError::NotReady {
            detail: format!(
                "Worktree review needs prikk ≥ 0.28 — this prikk is {version}. Before 0.28, \
                 worktree-status is unreliable (audit UD-03); the rest of stikk works. Update prikk \
                 to review changes.",
            ),
        });
    }
    Ok(())
}

/// Map the seam's [`WorktreeStatus`] into the view-model (labels → [`ChangeKind`]).
///
/// **Pure: nothing but the report goes in** (RFC 032 handoff §3), so commit's preview and its re-read at
/// Enter build equal views from equal reports (RFC 030).
pub(crate) fn from_status(status: WorktreeStatus) -> ChangesView {
    let mut entries: Vec<ChangeEntry> = status
        .entries
        .into_iter()
        .map(|entry| ChangeEntry {
            kind: ChangeKind::from_label(&entry.kind),
            path: entry.path,
            note: entry.note,
            authoring: entry.authoring,
            rename: None,
        })
        .collect();
    let declared_renames = classify(&status.declarations, &mut entries);
    let renames = declared_renames
        .iter()
        .filter(|declaration| declaration.is_rename())
        .count() as u64;
    ChangesView {
        reff: status.reff,
        clean: status.clean,
        tracked: status.tracked,
        unchanged: status.unchanged,
        missing: status.missing,
        modified: status.modified,
        untracked: status.untracked,
        unsupported: status.unsupported,
        refused: status.refused,
        refused_declarations: status.refused_declarations,
        entries,
        queued_elsewhere: status.queued_elsewhere,
        declarations: status.declarations,
        declared_renames,
        renames,
        skipped: status.skipped,
    }
}

/// stikk's heading over what prikk left out of a worktree report (RFC 086 decision 8).
///
/// **stikk's words, not prikk's** (`C-T2b`): prikk writes a sentence per path and no heading over
/// them, and these rows must not sit under a *"prikk reported"* band -- the sentences beneath it
/// are prikk's, the label is stikk's.
pub const LEFT_OUT_BY_PRIKK: &str = "Left out by prikk";

/// **The rows under [`LEFT_OUT_BY_PRIKK`]** -- the one builder both places use (RFC 086 decision
/// 8): the Changes view, after the changes, and the commit card, after the changes it will record.
///
/// **One builder, because it is one list said twice.** A reader who sees it on the Changes screen
/// and then on the card is owed the same words in the same order, and two mappings would
/// eventually differ -- which is the trap RFC 050's review recorded for the three lists beside it.
///
/// Each row is prikk's own `kind`, the path, and prikk's `detail` verbatim --
/// [`crate::confirm::UnrecordedPath`]'s shape, which the front ends already draw: the path through
/// `identifier`, the detail through `inert`. **prikk's `kind` is carried and matched on by
/// nothing**, so a kind prikk adds later is shown rather than dropped.
///
/// **Empty below prikk 0.70** as a version fact: the seam reads the field only at
/// [`stikk_prikk::WORKTREE_SKIPPED_FROM_MINOR`] and above, so nothing is said where nothing was
/// reported (`C-T2c'`).
#[must_use]
pub fn left_out_by_prikk(
    skipped: &[stikk_prikk::SkippedPath],
) -> Vec<crate::confirm::UnrecordedPath> {
    skipped
        .iter()
        .map(|path| crate::confirm::UnrecordedPath {
            kind: path.kind.clone(),
            path: path.path.clone(),
            detail: path.detail.clone(),
        })
        .collect()
}

/// RFC 032 handoff §3, **in this order**: source present again, then destination absent, then paired.
/// Marks the two entries of each pair, and nothing else.
fn classify(
    declarations: &[RenameDeclaration],
    entries: &mut [ChangeEntry],
) -> Vec<DeclaredRename> {
    let listed = |entries: &[ChangeEntry], kind: ChangeKind, path: &str| {
        entries
            .iter()
            .position(|e| e.kind == kind && e.path == path)
    };
    declarations
        .iter()
        .map(|declaration| {
            let (old, new) = (&declaration.old_path, &declaration.new_path);
            let source = listed(entries, ChangeKind::Missing, old);
            let destination = listed(entries, ChangeKind::Untracked, new);
            let state = match (source, destination) {
                (None, destination) => DeclarationState::SourcePresent {
                    destination_listed: destination.is_some(),
                },
                (Some(_), None) => DeclarationState::DestinationAbsent,
                (Some(_), Some(_)) => DeclarationState::Paired,
            };
            // **Who decides it is a rename**: prikk inside its band, stikk's pairing below (RFC 034
            // decision 4; RFC 032 decision 1).
            let is_rename = match &declaration.resolution {
                Some(resolution) => *resolution == DeclarationResolution::Rename,
                None => state == DeclarationState::Paired,
            };
            // **The marks still need a row to sit on.** Where prikk resolves a rename and the report
            // lists only one half, the half that exists is annotated and **the other is not invented**
            // (RFC 034 §3).
            if is_rename {
                if let Some(entry) = source.and_then(|index| entries.get_mut(index)) {
                    entry.rename = Some(RenameHalf::Source {
                        new_path: new.clone(),
                    });
                }
                if let Some(entry) = destination.and_then(|index| entries.get_mut(index)) {
                    entry.rename = Some(RenameHalf::Destination {
                        old_path: old.clone(),
                    });
                }
            }
            DeclaredRename {
                old_path: old.clone(),
                new_path: new.clone(),
                state,
                resolution: declaration.resolution.clone(),
                refusal: declaration.refusal.clone(),
                content_changed: declaration.content_changed,
                mode_changed: declaration.mode_changed,
            }
        })
        .collect()
}

/// **stikk's wording of prikk's queued-elsewhere fact**, for prikk ≥ 0.39, where the report carries only
/// the queued ref (RFC 027 F6, ruled by the architect).
///
/// One sentence per safety claim in prikk's own sentence, **in its order, adding none**:
///
/// | # | prikk says (prose, 0.28 and 0.41 alike) | stikk says |
/// |---|---|---|
/// | 1 | the active WAL has queued (unsealed) patches for `<queued>`, not `<focused>` | the queue holds unsealed patches for `<queued>`, not for `<focused>` |
/// | 2 | that is real, committed work, not shown above | that is real, committed work, not shown here |
/// | 3 | any "untracked" file here may be exactly that work seen from this ref's own baseline | an untracked entry here may be exactly that work, seen from this ref's own baseline |
/// | 4 | so do not delete based on this report alone | do not delete anything on the strength of this view alone |
///
/// These are **stikk's words**, and a front-end must render them as stikk's — never inside a
/// "prikk reported" quote band, which stays reserved for prikk's own text (`C-T2b`). The clause-by-clause
/// test in `changes/tests.rs` holds each sentence to prikk's captured one, so an edit that drops a claim
/// fails by name.
///
/// # Each clause is a piece list
///
/// Returned as [`Piece`]s, one list per clause (the shape [`crate::ComparedEntry::facts`] already
/// uses), so the **two refs are [`Piece::Name`]** and the words around them are [`Piece::Said`].
/// This was the last place core took text a frontend had already rendered — the caller used to
/// hand in `identifier(queued_ref)` — which is the pattern RFC 036 review v1 §2.3 ruled out,
/// because it decides an identifier's spelling in the one layer that cannot know how it will be
/// drawn. A GUI renders a name as a name; it should not be given a terminal's escaping.
///
/// **The words do not change.** Flattening a clause's pieces ([`crate::flatten`]) gives exactly the
/// sentence this function returned before, and the clause-by-clause test above runs over the
/// flattened text for that reason.
#[must_use]
pub fn queued_elsewhere_clauses(queued_ref: &str, focused_ref: &str) -> [Vec<Piece>; 4] {
    [
        vec![
            Piece::said("The active queue holds unsealed patches for "),
            Piece::name(queued_ref),
            Piece::said(", not for "),
            Piece::name(focused_ref),
            Piece::said("."),
        ],
        vec![Piece::said(
            "That is real, committed work, and it is not shown here.",
        )],
        vec![Piece::said(
            "An untracked entry here may be exactly that work, seen from this ref's own baseline.",
        )],
        vec![Piece::said(
            "Do not delete anything on the strength of this view alone.",
        )],
    ]
}

#[cfg(test)]
mod tests;

/// **What the view's own declaration says this rename also does** (RFC 082 decision 2).
///
/// Asked of the view rather than carried on the rename's halves: the halves are marks on entries
/// (`RenameHalf`), and the two extra facts belong to the declaration prikk resolved. `Nothing`
/// when no declaration names this pair -- which cannot happen for a row built from a mark, and is
/// silence rather than a guess if it ever does.
fn rename_also(view: &ChangesView, from: &str, to: &str) -> crate::confirm::RenameAlso {
    view.declared_renames
        .iter()
        .find(|declared| declared.old_path == from && declared.new_path == to)
        .map_or(
            crate::confirm::RenameAlso::Nothing,
            DeclaredRename::rename_also,
        )
}

/// **What a commit records, from the previewed worktree report** (RFC 082 decisions 1 to 3).
///
/// **In prikk's order**, so a reader comparing the card against the Changes view finds the rows
/// where they expect them. Three lists come out, and nothing moves between them:
/// - **the recorded changes**, one per entry, mapped as decision 1 says and as this RFC's §1
///   measured: `untracked` is *new*, `modified` is *changed* (bytes, mode or both -- prikk
///   records both and the Changes view shows which), `missing` is *deleted*;
/// - **a declaration prikk will author as a rename is one row** (decision 2, measured: prikk
///   lists two entries and records a single `rename-path`). Its two halves are already marked by
///   `classify`, and this folds them into that row rather than listing them again. The row goes
///   where the **source** was, which is where a reader of the Changes view saw the rename start;
/// - **`unsupported` paths**, which the commit does not record, and **kinds stikk has not
///   measured**, each under its own label (decision 3) and never among the rows above.
///
/// **This reads the view and nothing else.** It asks prikk nothing, so it cannot disagree with
/// the view the token owns -- which is the trap RFC 032's handoff §4 recorded: a second read at
/// confirm time would build a different card from the one that was confirmed.
#[must_use]
pub fn what_a_commit_records(view: &ChangesView) -> crate::confirm::RecordedChanges {
    use crate::confirm::{RecordedChange, UnrecordedPath};

    let mut records = crate::confirm::RecordedChanges::default();
    for entry in &view.entries {
        match (&entry.kind, &entry.rename) {
            // **The source half of a rename becomes the rename's one row**, carrying what prikk
            // says the rename also does (decision 2, on the row: review §2.2).
            (_, Some(RenameHalf::Source { new_path })) => {
                records.changes.push(RecordedChange::Renamed {
                    from: entry.path.clone(),
                    to: new_path.clone(),
                    also: rename_also(view, &entry.path, new_path),
                });
            }
            // **And the destination half is not a row at all** -- the rename above is it. Where
            // prikk listed only the destination (RFC 034 §3: the source half may be absent), the
            // rename is still one row, and this is where it goes.
            //
            // **Asked of the view, not of the rows drawn so far.** prikk's report does not promise
            // the source comes first: measured at 0.64 and 0.65, a report carrying two renames
            // listed `k2.txt` (a destination) before `keep.txt` (its source). Deciding this from
            // what had already been pushed drew that rename twice -- found by
            // `rfc032_a_paired_declared_rename_is_marked_counted_and_authored_as_a_rename`, and
            // held by `a_renames_destination_listed_first_is_still_one_row`.
            (_, Some(RenameHalf::Destination { old_path })) => {
                let source_listed = view.entries.iter().any(|other| {
                    other.path == *old_path
                        && matches!(&other.rename, Some(RenameHalf::Source { new_path })
                            if *new_path == entry.path)
                });
                if !source_listed {
                    records.changes.push(RecordedChange::Renamed {
                        from: old_path.clone(),
                        to: entry.path.clone(),
                        also: rename_also(view, old_path, &entry.path),
                    });
                }
            }
            (ChangeKind::Untracked, None) => {
                records
                    .changes
                    .push(RecordedChange::New(entry.path.clone()));
            }
            (ChangeKind::Modified, None) => {
                records
                    .changes
                    .push(RecordedChange::Changed(entry.path.clone()));
            }
            (ChangeKind::Missing, None) => {
                records
                    .changes
                    .push(RecordedChange::Deleted(entry.path.clone()));
            }
            // **Not a recorded change, and not a guess either** (decision 3).
            (ChangeKind::Unsupported, None) => {
                records.not_recorded.push(UnrecordedPath {
                    kind: entry.kind.label().to_string(),
                    path: entry.path.clone(),
                    detail: entry.note.clone(),
                });
            }
            (ChangeKind::Other(word), None) => {
                records.unmeasured.push(UnrecordedPath {
                    kind: word.clone(),
                    path: entry.path.clone(),
                    detail: entry.note.clone(),
                });
            }
        }
    }
    // **And what prikk left out, after the changes it will record** (RFC 086 decision 8), from the
    // one builder the Changes view uses.
    records.left_out = left_out_by_prikk(&view.skipped);
    records
}
