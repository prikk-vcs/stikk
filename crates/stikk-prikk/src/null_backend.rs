//! A scripted [`Prikk`] implementation for tests and offline demos (design MOD-02 `null_backend`).
//!
//! It returns canned responses with no repository and no `prikk` binary, so the operation layer and
//! the frontends can be exercised deterministically — including refusal branches — without a real
//! prikk. It is the seam the layers above test against (design TS-02).

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use stikk_model::{ChangeToken, CurrentBranch, Result, StikkError};

use crate::version::Version;
use crate::{
    CommitResult, Handshake, History, Orientation, Prikk, QueueReport, RefEntry, SealResult,
    ShowReport, StateFiles, StateReport, UnpublishedBranch, WorktreeStatus,
};

type Scripted<T> = std::result::Result<T, String>;

/// A scripted commit outcome. Not `Scripted<T>` (`Result<T, String>`) like every other field, because
/// commit is the one seam method a test needs to fail under **two** distinct classes — an ordinary
/// refusal, and the RFC 014 F2 race ([`StikkError::CrossRef`]) — and [`deliver`] only ever produces
/// [`StikkError::Refusal`] from a bare `String`.
#[derive(Debug, Clone)]
enum ScriptedCommit {
    Ok(CommitResult),
    Refusal(String),
    CrossRef(String),
}

/// A scripted seal outcome (RFC 016 §5). `NotReady` covers both shapes stikk's classifier produces for
/// seal: absent MAINTAINER signing readiness (the seam-side re-check) and prikk's trust refusal (RFC
/// 017 F5/F6) — the ceremony must render either one the same way (`present()` already routes both
/// identically), so one scripted variant suffices for both.
#[derive(Debug, Clone)]
enum ScriptedSeal {
    Ok(SealResult),
    Refusal(String),
    CrossRef(String),
    NotReady(String),
}

/// A scripted comparison. Not `Scripted<T>`, for the reason [`ScriptedCommit`] is not: the switch
/// preview (RFC 045) must tell a comparison prikk **refused** — which means there is no file plan
/// to confirm — from one a lock or the environment stopped, which is not a fact about the plan at
/// all. [`deliver`] only ever produces [`StikkError::Refusal`], so that distinction needs its own
/// shape here.
#[derive(Debug, Clone)]
enum ScriptedDiff {
    Ok(crate::DiffReport),
    Refusal(String),
    LockConflict(String),
}

/// A [`Prikk`] whose answers are set up front.
#[derive(Debug, Clone)]
pub struct NullBackend {
    handshake: Handshake,
    /// Scripted signing readiness (RFC 026). Defaults to the Viewer state, so an existing test that
    /// never mentions readiness keeps the answer it always had.
    readiness: Scripted<crate::ReadinessReport>,
    orientation: Scripted<Orientation>,
    history: Scripted<History>,
    /// Lineages scripted **per ref**, consulted before [`Self::history`]. RFC 047's baseline
    /// finder is the first caller that reads two different lineages in one operation, and a
    /// backend that answers both with the same blocks cannot show it anything.
    history_by_ref: Vec<(String, History)>,
    state: Scripted<StateReport>,
    diff: ScriptedDiff,
    /// Comparisons scripted **per `(from, to)` pair**, consulted before [`Self::diff`]. RFC 058's
    /// undo is the first operation that reads two comparisons in one preview -- the block against
    /// its parent, and the block against the branch tip -- and a backend that answers both with
    /// the same entries cannot show it either comparison's own guard.
    diff_by_points: Vec<(String, String, ScriptedDiff)>,
    verify: Scripted<crate::VerifyReport>,
    /// What a ref write answers. One slot for all three (RFC 044): a test drives one
    /// operation at a time, and sharing it keeps the builder small.
    ref_write: Scripted<crate::RefWrite>,
    /// What [`Prikk::switch_branch`] answers (RFC 045). Its own slot, not `ref_write`'s: a switch
    /// keeps two streams apart and a ref write keeps one.
    switch: Scripted<crate::SwitchResult>,
    /// What [`Prikk::merge_plan`] answers (RFC 047).
    merge_plan: Scripted<crate::MergePlan>,
    merge: Scripted<crate::MergeResult>,
    /// What [`Prikk::bundle_verify`] answers (RFC 050).
    bundle_verify: Scripted<crate::BundleVerify>,
    /// What [`Prikk::bundle_import`] answers (RFC 050).
    bundle_import: Scripted<crate::BundleImport>,
    /// How many times [`Prikk::bundle_import`] has been asked — so a test can prove a guard
    /// declined **without spawning it** (F2's whole point). Shared across clones.
    bundle_import_calls: Arc<AtomicUsize>,
    /// What [`Prikk::bundle_export`] answers (RFC 050).
    bundle_export: Scripted<crate::BundleExport>,
    /// How many times [`Prikk::bundle_export`] has been asked — as
    /// [`Self::bundle_import_calls`], for the two destination rules.
    bundle_export_calls: Arc<AtomicUsize>,
    /// What [`Prikk::trusted_keys`] answers (RFC 054).
    trusted_keys: Scripted<crate::TrustedKeys>,
    /// **What `trusted_keys` answers once a trust write has run** (RFC 086 decision 6, third
    /// amendment), where a test scripts one. `None` leaves the list the same before and after,
    /// which is what every test written before this one expects.
    trusted_keys_after_a_write: Option<crate::TrustedKeys>,
    /// What the two trust writes answer (RFC 056). **One script for both**, as the three ref
    /// writes share one: a test drives one of them at a time, and the counters below say which
    /// ran.
    trust_write: Scripted<crate::TrustWritten>,
    /// What [`Prikk::rename_path`] answers (RFC 058).
    rename_path: Scripted<crate::Renamed>,
    /// Every `(from, to)` [`Prikk::rename_path`] was asked for, **in order** -- an undo's
    /// renames must run before its removals, and the order is the thing under test. Shared
    /// across clones.
    rename_path_calls: Arc<std::sync::Mutex<Vec<(String, String)>>>,
    /// How many times [`Prikk::trust_add`] has been asked -- the number every guard test
    /// asserts is **zero**. Shared across clones.
    trust_add_calls: Arc<AtomicUsize>,
    /// How many times [`Prikk::trust_remove`] has been asked, for the same reason.
    trust_remove_calls: Arc<AtomicUsize>,
    /// What [`Prikk::trust_remove_plan`] answers (RFC 084 decision 4). **`Unavailable` by
    /// default**, so a test written before the plan existed meets the card it always met.
    trust_remove_plan: Scripted<crate::RemovalPlan>,
    /// How many times [`Prikk::trust_remove_plan`] has been asked -- **a plan is a spawn**, and a
    /// card that shows no plan must not have paid for one.
    trust_remove_plan_calls: Arc<AtomicUsize>,
    /// What [`Prikk::file_meta`] answers (RFC 053).
    file_meta: Scripted<crate::FileMetaRead>,
    /// What [`Prikk::save_file`] answers (RFC 053).
    save_file: Scripted<crate::FileSaved>,
    /// Whether a successful [`Prikk::save_file`] also **writes the file** (RFC 058).
    ///
    /// **The one place this backend touches a filesystem**, and only when a test asks for it: an
    /// undo fetches every earlier file and then copies what it fetched, and a fetch that wrote
    /// nothing could not exercise the copy at all. The bytes written are the `path` asked for, so
    /// a test can tell which file landed where.
    save_file_writes: bool,
    /// How many times [`Prikk::save_file`] has been asked — so a test can prove a destination
    /// rule declined **without spawning it** (RFC 053 §7 trap 5). Shared across clones.
    save_file_calls: Arc<AtomicUsize>,
    /// The seam calls an undo makes, **in order** (RFC 058 decision 6): `save-file <path>`,
    /// `rename-path <from> -> <to>` and `commit <ref>`.
    ///
    /// **Per-method counters cannot show an order**, and for an undo the order *is* the safety
    /// argument: every byte is fetched before the worktree is touched, and the renames run before
    /// the removals. Only the three methods an undo uses record here; another operation's methods
    /// can join them when one needs it. Shared across clones.
    calls: Arc<std::sync::Mutex<Vec<String>>>,
    /// What [`Prikk::extract_plan`] answers (RFC 053). **Its own slot, not [`Self::extract`]'s**:
    /// the plan is read in the preview and the write runs at confirmation, and a test that shows
    /// a destination rule stopping before either needs to script the two apart.
    extract_plan: Scripted<crate::Extracted>,
    /// How many times [`Prikk::extract_plan`] has been asked. Shared across clones.
    extract_plan_calls: Arc<AtomicUsize>,
    /// What [`Prikk::extract`] answers (RFC 053).
    extract: Scripted<crate::Extracted>,
    /// How many times [`Prikk::extract`] has been asked — as [`Self::save_file_calls`], for the
    /// same two destination rules. Shared across clones.
    extract_calls: Arc<AtomicUsize>,
    /// What [`Prikk::bundle_preview`] answers (RFC 050). **Its own slot, not `bundle_verify`'s**:
    /// the pair is read together, and a core test that shows a refused verify stopping before the
    /// preview needs to script the two independently.
    bundle_preview: Scripted<crate::BundlePreview>,
    /// How many times [`Prikk::bundle_preview`] has been asked — so a test can prove that a
    /// bundle prikk refused to verify is never previewed. Shared across clones.
    bundle_preview_calls: Arc<AtomicUsize>,
    refs: Scripted<Vec<RefEntry>>,
    /// The unpublished current branch this backend reports beside the list (RFC 037 decision 3).
    unpublished_current: UnpublishedBranch,
    tags: Scripted<Vec<RefEntry>>,
    worktree: Scripted<WorktreeStatus>,
    /// The answer from the **second** `worktree_status` call on, when set — how a test shows commit's
    /// confirmation re-reading a worktree that changed after its preview (RFC 030 §5d). The first call
    /// still answers `worktree`.
    worktree_on_reread: Option<Scripted<WorktreeStatus>>,
    /// How many times `worktree_status` has been asked. Shared across clones.
    worktree_calls: Arc<AtomicUsize>,
    change_token: Scripted<ChangeToken>,
    commit: ScriptedCommit,
    /// How many times `commit` has been asked — so a test can prove a stale or refused confirmation never
    /// ran it (RFC 030 §5d). Shared across clones.
    commit_calls: Arc<AtomicUsize>,
    /// **Every message a commit was asked to record**, in order and shared across clones — for the
    /// tests that follow one along its whole path (RFC 082 decision 7). It was dropped here, so no
    /// test could see what message actually reached the seam, which is the one thing that decision
    /// claims.
    commit_messages: Arc<std::sync::Mutex<Vec<String>>>,
    seal: ScriptedSeal,
    /// Scripted queue (RFC 028). Defaults to an empty, **unreported** queue — this backend reports prikk
    /// 0.30, below the 0.39 enumeration band, so an unscripted backend never claims a list it could not
    /// have read.
    queue: Scripted<QueueReport>,
    /// Scripted `show` report (RFC 035). Defaults to [`ShowReport::Unreported`], for the same reason
    /// `queue` defaults to an unreported queue: at the version this backend reports, stikk reads no
    /// JSON from prikk at all.
    show: Scripted<ShowReport>,
    /// How many times `show` has been asked — so a test can prove Patch detail opened from Block detail
    /// spawns nothing (RFC 035 §5 trap 7). Shared across clones.
    show_calls: Arc<AtomicUsize>,
}

impl NullBackend {
    /// A backend reporting a supported, validated prikk (RFC 009: the floor is 0.28; the version
    /// reported here, 0.30.0, is left as-is by RFC 012 F-e's ceiling raise to 0.31 — many render tests
    /// assert this exact string, and moving it is unrelated churn this increment does not need) and a
    /// clean, empty repository — the common happy path.
    #[must_use]
    pub fn supported() -> Self {
        Self {
            handshake: Handshake {
                version: Version {
                    major: 0,
                    minor: 30,
                    patch: 0,
                },
                raw_version: "prikk 0.30.0".to_string(),
                supported: true,
                validated: true,
            },
            readiness: Ok(crate::ReadinessReport {
                readiness: stikk_model::Readiness::none(),
                author: crate::RoleDetail::default(),
                maintainer: crate::RoleDetail::default(),
            }),
            orientation: Ok(Orientation {
                interrupted_materialization: None,
                queued_patches: 0,
                queued_target: None,
                main_ref_state: None,
                trailing_partial_wal_bytes: 0,
                active_patch_warning: None,
                current_branch: CurrentBranch::NotReported,
            }),
            history_by_ref: Vec::new(),
            history: Ok(History {
                reff: "heads/main".to_string(),
                blocks: Vec::new(),
            }),
            // The default is the band below 0.46, matching this backend's default version.
            diff: ScriptedDiff::Ok(crate::DiffReport::Unreported),
            diff_by_points: Vec::new(),
            // The default is the band below 0.39: a backend that has not been given a report
            // has not checked, which is not the same as finding the repository sound.
            verify: Ok(crate::VerifyReport::Unreported),
            // The default matches this backend's default version, which is below 0.42.
            ref_write: Ok(crate::RefWrite::Unavailable),
            // The default matches this backend's default version, which is below 0.46.
            switch: Ok(crate::SwitchResult::Unavailable),
            // The default matches this backend's default version, which is below 0.42.
            merge_plan: Ok(crate::MergePlan::Unavailable),
            merge: Ok(crate::MergeResult::Unavailable),
            // The default matches this backend's default version, which is below 0.53.
            bundle_verify: Ok(crate::BundleVerify::Unavailable),
            bundle_preview: Ok(crate::BundlePreview::Unavailable),
            trusted_keys: Ok(crate::TrustedKeys::Unavailable),
            trusted_keys_after_a_write: None,
            trust_write: Ok(crate::TrustWritten::Unavailable),
            rename_path: Ok(crate::Renamed::Unavailable),
            rename_path_calls: Arc::new(std::sync::Mutex::new(Vec::new())),
            trust_add_calls: Arc::new(AtomicUsize::new(0)),
            trust_remove_calls: Arc::new(AtomicUsize::new(0)),
            trust_remove_plan: Ok(crate::RemovalPlan::Unavailable),
            trust_remove_plan_calls: Arc::new(AtomicUsize::new(0)),
            file_meta: Ok(crate::FileMetaRead::Unavailable),
            save_file: Ok(crate::FileSaved::Unavailable),
            save_file_writes: false,
            save_file_calls: Arc::new(AtomicUsize::new(0)),
            calls: Arc::new(std::sync::Mutex::new(Vec::new())),
            extract_plan: Ok(crate::Extracted::Unavailable),
            extract_plan_calls: Arc::new(AtomicUsize::new(0)),
            extract: Ok(crate::Extracted::Unavailable),
            extract_calls: Arc::new(AtomicUsize::new(0)),
            bundle_preview_calls: Arc::new(AtomicUsize::new(0)),
            bundle_import: Ok(crate::BundleImport::Unavailable),
            bundle_import_calls: Arc::new(AtomicUsize::new(0)),
            bundle_export: Ok(crate::BundleExport::Unavailable),
            bundle_export_calls: Arc::new(AtomicUsize::new(0)),
            state: Ok(StateReport::Listed(StateFiles {
                target_block: String::new(),
                files: Vec::new(),
                total_bytes: 0,
            })),
            refs: Ok(vec![RefEntry {
                name: "heads/main".to_string(),
                id: "0".repeat(64),
                closed: false,
                received: false,
            }]),
            // The default is the band below 0.47, matching this backend's default version.
            unpublished_current: UnpublishedBranch::NotReported,
            tags: Ok(Vec::new()),
            worktree: Ok(WorktreeStatus {
                refused_declarations: None,
                reff: "heads/main".to_string(),
                clean: true,
                tracked: 0,
                unchanged: 0,
                missing: 0,
                modified: 0,
                untracked: 0,
                unsupported: 0,
                refused: None,
                entries: Vec::new(),
                queued_elsewhere: None,
                declarations: Vec::new(),
                skipped: Vec::new(),
            }),
            worktree_on_reread: None,
            worktree_calls: Arc::new(AtomicUsize::new(0)),
            // Matches the default `refs`/`orientation` above, so an un-scripted backend's token is
            // internally consistent rather than an arbitrary placeholder.
            change_token: Ok(ChangeToken::compose(
                [("heads/main", "0".repeat(64).as_str())],
                0,
                None,
                &CurrentBranch::NotReported,
            )),
            commit: ScriptedCommit::Ok(CommitResult {
                baseline_ref: "heads/main".to_string(),
                patch_id: "1".repeat(64),
                wal_sequence: 1,
                operations: 1,
                referenced_blobs: 1,
                text_edits: 0,
                changes: Vec::new(),
                notes: Vec::new(),
            }),
            seal: ScriptedSeal::Ok(SealResult {
                patches: 1,
                block_id: "2".repeat(64),
                reff: "heads/main".to_string(),
                ref_state: "3".repeat(64),
                notes: vec!["note: audit plugins remain later PRs".to_string()],
            }),
            commit_calls: Arc::new(AtomicUsize::new(0)),
            commit_messages: Arc::new(std::sync::Mutex::new(Vec::new())),
            queue: Ok(QueueReport::Unreported {
                count: 0,
                target: None,
            }),
            show: Ok(ShowReport::Unreported),
            show_calls: Arc::new(AtomicUsize::new(0)),
        }
    }

    /// Replace the queue this backend returns (RFC 028).
    #[must_use]
    pub fn with_queue(mut self, queue: QueueReport) -> Self {
        self.queue = Ok(queue);
        self
    }

    /// Make the queue call fail with a refusal carrying `message`.
    #[must_use]
    pub fn with_queue_refusal(mut self, message: impl Into<String>) -> Self {
        self.queue = Err(message.into());
        self
    }

    /// Replace the `show` report this backend returns (RFC 035).
    #[must_use]
    pub fn with_show(mut self, show: ShowReport) -> Self {
        self.show = Ok(show);
        self
    }

    /// Make the `show` call fail with a refusal carrying `message`.
    #[must_use]
    pub fn with_show_refusal(mut self, message: impl Into<String>) -> Self {
        self.show = Err(message.into());
        self
    }

    /// How many times `show` has been asked (RFC 035 §5 trap 7: one read per screen).
    #[must_use]
    pub fn show_calls(&self) -> usize {
        self.show_calls.load(Ordering::SeqCst)
    }

    /// Set the reported prikk version (for testing the version floor/ceiling — e.g. Changes needs
    /// ≥ 0.28, or a version above 0.30 to exercise the unvalidated-but-running case, RFC 009 decision
    /// 7). Recomputes both `supported` and `validated`.
    #[must_use]
    pub fn with_version(mut self, major: u32, minor: u32, patch: u32) -> Self {
        self.handshake.version = Version {
            major,
            minor,
            patch,
        };
        self.handshake.raw_version = format!("prikk {major}.{minor}.{patch}");
        self.handshake.supported = self.handshake.version.is_supported();
        self.handshake.validated = self.handshake.version.is_validated();
        self
    }

    /// Replace the worktree status this backend returns.
    #[must_use]
    pub fn with_worktree_status(mut self, status: WorktreeStatus) -> Self {
        self.worktree = Ok(status);
        self
    }

    /// Set prikk's queued-elsewhere **sentence** on the worktree status this backend returns, as the
    /// prose report below prikk 0.39 carries it, leaving everything else as previously set (RFC 009
    /// F4) — the state that caused the defect, made drivable with no prikk and no repository.
    #[must_use]
    pub fn with_queued_elsewhere(mut self, note: impl Into<String>) -> Self {
        if let Ok(status) = &mut self.worktree {
            status.queued_elsewhere = Some(crate::QueuedElsewhere::Note(note.into()));
        }
        self
    }

    /// Set prikk's queued-elsewhere **ref** on the worktree status this backend returns, as the JSON
    /// report at prikk ≥ 0.39 carries it (RFC 027 F6), leaving everything else as previously set.
    #[must_use]
    pub fn with_queued_elsewhere_ref(mut self, queued_ref: impl Into<String>) -> Self {
        if let Ok(status) = &mut self.worktree {
            status.queued_elsewhere = Some(crate::QueuedElsewhere::Ref(queued_ref.into()));
        }
        self
    }

    /// Answer `status` from the **second** `worktree_status` call on (RFC 030 §5d): the first call —
    /// commit's preview — still answers [`Self::with_worktree_status`]'s status, and every later one, such
    /// as the confirmation's re-read, answers this.
    #[must_use]
    pub fn with_worktree_status_on_reread(mut self, status: WorktreeStatus) -> Self {
        self.worktree_on_reread = Some(Ok(status));
        self
    }

    /// Make the **second** and later `worktree_status` calls fail with a refusal carrying `message` (RFC
    /// 030 §5d) — the re-read refused, while the preview's read succeeded.
    #[must_use]
    pub fn with_worktree_status_refusal_on_reread(mut self, message: impl Into<String>) -> Self {
        self.worktree_on_reread = Some(Err(message.into()));
        self
    }

    /// How many times `commit` has been called on this backend or any clone of it (RFC 030 §5d).
    #[must_use]
    pub fn commit_calls(&self) -> usize {
        self.commit_calls.load(Ordering::SeqCst)
    }

    /// **The message each commit was asked to record**, in the order the calls were made
    /// (RFC 082 decision 7).
    #[must_use]
    pub fn commit_messages(&self) -> Vec<String> {
        self.commit_messages
            .lock()
            .map(|messages| messages.clone())
            .unwrap_or_default()
    }

    /// Make the worktree-status call fail with a refusal carrying `message`.
    #[must_use]
    pub fn with_worktree_status_refusal(mut self, message: impl Into<String>) -> Self {
        self.worktree = Err(message.into());
        self
    }

    /// Script this session's signing readiness (RFC 026).
    #[must_use]
    pub fn with_readiness(mut self, readiness: crate::ReadinessReport) -> Self {
        self.readiness = Ok(readiness);
        self
    }

    /// Fail [`Prikk::readiness`], so a test can show what a view does when stikk cannot learn
    /// which key is its own -- RFC 054's Trust view keeps the list and marks no row.
    #[must_use]
    pub fn with_readiness_refusal(mut self, message: impl Into<String>) -> Self {
        self.readiness = Err(message.into());
        self
    }

    /// Replace the orientation this backend returns.
    #[must_use]
    pub fn with_orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = Ok(orientation);
        self
    }

    /// Make the orientation call fail with a refusal carrying `message` (for testing refusal flows).
    #[must_use]
    pub fn with_orientation_refusal(mut self, message: impl Into<String>) -> Self {
        self.orientation = Err(message.into());
        self
    }

    /// Replace the block lineage this backend returns.
    #[must_use]
    pub fn with_history(mut self, history: History) -> Self {
        self.history = Ok(history);
        self
    }

    /// Answer [`Prikk::history`] for `reff` with `history`, leaving every other ref to
    /// [`Self::with_history`].
    #[must_use]
    pub fn with_history_of(mut self, reff: impl Into<String>, history: History) -> Self {
        let reff = reff.into();
        // **The later call wins**, so a test can build a shared backend and then change one
        // lineage; appending would leave the first one answering and the change silently unread.
        match self
            .history_by_ref
            .iter_mut()
            .find(|(scripted, _)| *scripted == reff)
        {
            Some(slot) => slot.1 = history,
            None => self.history_by_ref.push((reff, history)),
        }
        self
    }

    /// Make the history call fail with a refusal carrying `message`.
    #[must_use]
    pub fn with_history_refusal(mut self, message: impl Into<String>) -> Self {
        self.history = Err(message.into());
        self
    }

    /// Replace the block state file set this backend returns, as a listed report.
    #[must_use]
    pub fn with_state(mut self, state: StateFiles) -> Self {
        self.state = Ok(StateReport::Listed(state));
        self
    }

    /// Replace the comparison this backend returns from [`Prikk::diff`] (RFC 038).
    #[must_use]
    pub fn with_diff(mut self, diff: crate::Diff) -> Self {
        self.diff = ScriptedDiff::Ok(crate::DiffReport::Listed(diff));
        self
    }

    /// Answer `diff --from <from> --to <to>` with `diff`, and only that comparison (RFC 058).
    ///
    /// Consulted before [`Self::with_diff`]'s single answer, so a test can script an undo's two
    /// comparisons apart: the block against its parent, and the block against the branch tip.
    #[must_use]
    pub fn with_diff_from_to(
        mut self,
        from: impl Into<String>,
        to: impl Into<String>,
        diff: crate::Diff,
    ) -> Self {
        let (from, to) = (from.into(), to.into());
        // **Replaces, like every other builder.** A second answer for the same pair is a test
        // narrowing the one it inherited from a shared fixture, not a second comparison.
        self.diff_by_points
            .retain(|(left, right, _)| !(left == &from && right == &to));
        self.diff_by_points
            .push((from, to, ScriptedDiff::Ok(crate::DiffReport::Listed(diff))));
        self
    }

    /// Answer the three ref writes with prikk's printed lines (RFC 044).
    #[must_use]
    pub fn with_ref_write(mut self, lines: Vec<String>) -> Self {
        self.ref_write = Ok(crate::RefWrite::Done(lines));
        self
    }

    /// Fail the three ref writes, so a test can show prikk's refusal reaching the usual path
    /// verbatim.
    #[must_use]
    pub fn with_ref_write_refusal(mut self, message: impl Into<String>) -> Self {
        self.ref_write = Err(message.into());
        self
    }

    /// Answer [`Prikk::switch_branch`] with prikk's two streams (RFC 045).
    #[must_use]
    pub fn with_switch(mut self, printed: Vec<String>, noted: Vec<String>) -> Self {
        self.switch = Ok(crate::SwitchResult::Done { printed, noted });
        self
    }

    /// Fail [`Prikk::switch_branch`], so a test can show prikk's refusal reaching the usual path
    /// verbatim — a dirty worktree, a closed branch, an untracked file in the way.
    #[must_use]
    pub fn with_switch_refusal(mut self, message: impl Into<String>) -> Self {
        self.switch = Err(message.into());
        self
    }

    /// Answer [`Prikk::merge_plan`] with prikk's lines and the verdict they carry (RFC 047).
    ///
    /// **The plan names the baseline it was asked with**, as prikk's own does below
    /// [`crate::MERGE_FINDS_BASE_FROM_MINOR`] (measured at 0.68, M2: *"the plan names the baseline
    /// it was given"*). A caller that asked with `None` gets an empty one, which is what a test of
    /// the band above wants to see unless it scripts a baseline of prikk's own with
    /// [`Self::with_merge_plan_baseline`]. `right_operations` is `None`, the shape below
    /// [`crate::MERGE_PLAN_JSON_FROM_MINOR`]; [`Self::with_merge_plan_adopting`] sets a count.
    #[must_use]
    pub fn with_merge_plan(mut self, printed: Vec<String>, outcome: crate::MergeOutcome) -> Self {
        self.merge_plan = Ok(crate::MergePlan::Read {
            printed,
            outcome,
            status: None,
            action: None,
            action_message: None,
            baseline: String::new(),
            right_operations: None,
        });
        self
    }

    /// Script the baseline the plan reports, **whatever the caller asked with** — prikk 0.68 and
    /// above, which find one themselves (RFC 086 decision 2).
    ///
    /// Use it to show a view the block *prikk* chose rather than the one stikk passed, which is
    /// the whole point of the band: the two differ exactly where stikk's own finder would have
    /// declined.
    #[must_use]
    pub fn with_merge_plan_baseline(mut self, baseline: impl Into<String>) -> Self {
        if let Ok(crate::MergePlan::Read { baseline: at, .. }) = &mut self.merge_plan {
            *at = baseline.into();
        }
        self
    }

    /// Script `right.operation_count`, what the adopted side holds that the other lacks (RFC 086
    /// decision 7). **`0` is *nothing to adopt*.**
    #[must_use]
    pub fn with_merge_plan_adopting(mut self, operations: u64) -> Self {
        if let Ok(crate::MergePlan::Read {
            right_operations, ..
        }) = &mut self.merge_plan
        {
            *right_operations = Some(operations);
        }
        self
    }

    /// Answer [`Prikk::merge_plan`] with prikk's `merge-base-ambiguous` refusal (RFC 086 decision
    /// 2, Q1 answered A) — a criss-cross prikk will not pick a baseline for.
    #[must_use]
    pub fn with_merge_plan_ambiguous(mut self, message: impl Into<String>) -> Self {
        self.merge_plan = Ok(crate::MergePlan::Ambiguous {
            message: message.into(),
        });
        self
    }

    /// Answer [`Prikk::merge`] with `printed`, as a merge that ran.
    #[must_use]
    pub fn with_merge(mut self, printed: Vec<String>) -> Self {
        self.merge = Ok(crate::MergeResult::Done(printed));
        self
    }

    /// Fail [`Prikk::merge`], so a test can show prikk's refusal -- a pair it will not merge, or
    /// a key it does not trust -- reaching the usual path verbatim.
    #[must_use]
    pub fn with_merge_refusal(mut self, message: impl Into<String>) -> Self {
        self.merge = Err(message.into());
        self
    }

    /// Fail [`Prikk::merge_plan`], so a test can show prikk's refusal — a baseline that is not an
    /// ancestor, or one no block names — reaching the usual path verbatim.
    #[must_use]
    pub fn with_merge_plan_refusal(mut self, message: impl Into<String>) -> Self {
        self.merge_plan = Err(message.into());
        self
    }

    /// Answer [`Prikk::bundle_verify`] with prikk's lines, as a bundle that verified (RFC 050).
    #[must_use]
    pub fn with_bundle_verify(mut self, printed: Vec<String>) -> Self {
        self.bundle_verify = Ok(crate::BundleVerify::Verified {
            printed,
            note: None,
        });
        self
    }

    /// Fail [`Prikk::bundle_verify`], so a test can show prikk's refusal — a truncated or
    /// foreign file, *"malformed persisted data: …"* — reaching the usual path verbatim.
    #[must_use]
    pub fn with_bundle_verify_refusal(mut self, message: impl Into<String>) -> Self {
        self.bundle_verify = Err(message.into());
        self
    }

    /// Answer [`Prikk::bundle_preview`] with `read` (RFC 050).
    #[must_use]
    pub fn with_bundle_preview(mut self, read: crate::BundlePreviewRead) -> Self {
        self.bundle_preview = Ok(crate::BundlePreview::Read(Box::new(read)));
        self
    }

    /// Fail [`Prikk::bundle_preview`], so a test can show prikk's refusal reaching the usual path
    /// verbatim.
    #[must_use]
    pub fn with_bundle_preview_refusal(mut self, message: impl Into<String>) -> Self {
        self.bundle_preview = Err(message.into());
        self
    }

    /// How many times [`Prikk::bundle_preview`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn bundle_preview_calls(&self) -> usize {
        self.bundle_preview_calls.load(Ordering::SeqCst)
    }

    /// Answer [`Prikk::bundle_import`] with prikk's lines, as an import that ran (RFC 050).
    #[must_use]
    pub fn with_bundle_import(mut self, printed: Vec<String>) -> Self {
        self.bundle_import = Ok(crate::BundleImport::Done(printed));
        self
    }

    /// Fail [`Prikk::bundle_import`], so a test can show prikk's refusal reaching the usual path
    /// verbatim.
    #[must_use]
    pub fn with_bundle_import_refusal(mut self, message: impl Into<String>) -> Self {
        self.bundle_import = Err(message.into());
        self
    }

    /// How many times [`Prikk::bundle_import`] has been asked of this backend (and its clones).
    ///
    /// **The number a guard test asserts is zero**: RFC 050 F2's guards exist to decline
    /// *without* importing, and a guard that declines after the write would be no guard.
    #[must_use]
    pub fn bundle_import_calls(&self) -> usize {
        self.bundle_import_calls.load(Ordering::SeqCst)
    }

    /// Answer [`Prikk::bundle_export`] with prikk's lines, as an export that ran (RFC 050).
    #[must_use]
    pub fn with_bundle_export(mut self, printed: Vec<String>) -> Self {
        self.bundle_export = Ok(crate::BundleExport::Done(printed));
        self
    }

    /// Fail [`Prikk::bundle_export`], so a test can show prikk's refusal -- a missing directory,
    /// a ref it cannot find -- reaching the usual path verbatim.
    #[must_use]
    pub fn with_bundle_export_refusal(mut self, message: impl Into<String>) -> Self {
        self.bundle_export = Err(message.into());
        self
    }

    /// How many times [`Prikk::bundle_export`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn bundle_export_calls(&self) -> usize {
        self.bundle_export_calls.load(Ordering::SeqCst)
    }

    /// Answer [`Prikk::trusted_keys`] with `keys`, in the order given (RFC 054). **An empty
    /// vector is a repository that has adopted nothing**, which is an answer.
    #[must_use]
    pub fn with_trusted_keys(mut self, keys: Vec<crate::TrustedKey>) -> Self {
        self.trusted_keys = Ok(crate::TrustedKeys::Listed(keys));
        self
    }

    /// **Answer [`Prikk::trusted_keys`] with a different list once a trust write has run** (RFC
    /// 086 decision 6, third amendment).
    ///
    /// A real prikk's list is not the same before and after a write: an adopt adds a row, a remove
    /// and a retire take one away (`m70-trust.txt` T2, T6). A backend that answers one fixed list
    /// can show a write that changed **nothing** -- prikk's *"nothing to do: …"* -- but never one
    /// that changed something, and the heading a trust result carries is decided by exactly that
    /// difference. **The write itself is unaffected**: what `trust_add` and `trust_remove` answer
    /// is scripted as before, and only the reads after them see this list.
    #[must_use]
    pub fn with_trusted_keys_after_a_write(mut self, keys: Vec<crate::TrustedKey>) -> Self {
        self.trusted_keys_after_a_write = Some(crate::TrustedKeys::Listed(keys));
        self
    }

    /// Fail [`Prikk::trusted_keys`], so a test can show what a card says when the trust read
    /// does not answer -- the rest of it unchanged (RFC 035 A3's rule).
    #[must_use]
    pub fn with_trusted_keys_refusal(mut self, message: impl Into<String>) -> Self {
        self.trusted_keys = Err(message.into());
        self
    }

    /// Answer both trust writes with prikk's printed lines (RFC 056).
    #[must_use]
    pub fn with_trust_write(mut self, lines: Vec<String>) -> Self {
        self.trust_write = Ok(crate::TrustWritten::Done(lines));
        self
    }

    /// Fail both trust writes, so a test can show prikk's refusal reaching the usual path
    /// verbatim -- the case decision 5 shows under stikk's own heading.
    #[must_use]
    pub fn with_trust_write_refusal(mut self, message: impl Into<String>) -> Self {
        self.trust_write = Err(message.into());
        self
    }

    /// Answer both trust writes with prikk's **typed key-id conflict** (RFC 063 F7), as
    /// `trust maintainer add --format json` answers one from 0.56.
    #[must_use]
    pub fn with_trust_write_conflict(
        mut self,
        conflict: crate::KeyIdConflict,
        message: impl Into<String>,
    ) -> Self {
        self.trust_write = Ok(crate::TrustWritten::KeyIdConflict {
            conflict,
            message: message.into(),
        });
        self
    }

    /// Answer both trust writes with prikk's **`trust-add-v1` success document** (RFC 063 F7).
    #[must_use]
    pub fn with_trust_added(mut self, added: crate::TrustAdded) -> Self {
        self.trust_write = Ok(crate::TrustWritten::Adopted(added));
        self
    }

    /// How many times [`Prikk::trust_add`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn trust_add_calls(&self) -> usize {
        self.trust_add_calls.load(Ordering::SeqCst)
    }

    /// How many times [`Prikk::trust_remove`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn trust_remove_calls(&self) -> usize {
        self.trust_remove_calls.load(Ordering::SeqCst)
    }

    /// Script what [`Prikk::trust_remove_plan`] answers (RFC 084 decision 4).
    #[must_use]
    pub fn with_trust_remove_plan(mut self, plan: Scripted<crate::RemovalPlan>) -> Self {
        self.trust_remove_plan = plan;
        self
    }

    /// How many times [`Prikk::trust_remove_plan`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn trust_remove_plan_calls(&self) -> usize {
        self.trust_remove_plan_calls.load(Ordering::SeqCst)
    }

    /// Answer [`Prikk::rename_path`] with prikk's printed lines (RFC 058).
    #[must_use]
    pub fn with_rename_path(mut self, lines: Vec<String>) -> Self {
        self.rename_path = Ok(crate::Renamed::Done(lines));
        self
    }

    /// Fail [`Prikk::rename_path`], so a test can show an undo stopping part-way with prikk's
    /// refusal verbatim.
    #[must_use]
    pub fn with_rename_path_refusal(mut self, message: impl Into<String>) -> Self {
        self.rename_path = Err(message.into());
        self
    }

    /// Every rename this backend (and its clones) was asked for, **in order**.
    #[must_use]
    pub fn rename_path_calls(&self) -> Vec<(String, String)> {
        self.rename_path_calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    /// Answer [`Prikk::file_meta`] with one file's metadata (RFC 053).
    #[must_use]
    pub fn with_file_meta(mut self, meta: crate::FileMeta) -> Self {
        self.file_meta = Ok(crate::FileMetaRead::Read(meta));
        self
    }

    /// Fail [`Prikk::file_meta`], so a test can show prikk's refusal -- a path absent at that
    /// block -- reaching the usual path verbatim.
    #[must_use]
    pub fn with_file_meta_refusal(mut self, message: impl Into<String>) -> Self {
        self.file_meta = Err(message.into());
        self
    }

    /// Answer [`Prikk::save_file`] as prikk does on success: nothing written back (RFC 053 F1).
    #[must_use]
    pub fn with_save_file(mut self) -> Self {
        self.save_file = Ok(crate::FileSaved::Done);
        self
    }

    /// Fail [`Prikk::save_file`], so a test can show prikk's refusal -- an existing file, a
    /// missing parent directory -- reaching the usual path verbatim.
    #[must_use]
    pub fn with_save_file_refusal(mut self, message: impl Into<String>) -> Self {
        self.save_file = Err(message.into());
        self
    }

    /// Answer [`Prikk::save_file`] as prikk does **and write the file**, so an operation that
    /// copies what it fetched can be exercised end to end (RFC 058).
    ///
    /// The bytes written are the `path` asked for, which is how a test tells which of several
    /// fetched files landed where.
    #[must_use]
    pub fn with_save_file_writing(mut self) -> Self {
        self.save_file = Ok(crate::FileSaved::Done);
        self.save_file_writes = true;
        self
    }

    /// How many times [`Prikk::save_file`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn save_file_calls(&self) -> usize {
        self.save_file_calls.load(Ordering::SeqCst)
    }

    /// Record one seam call in [`Self::calls`]. A poisoned lock drops the entry rather than
    /// panicking a test binary that is already failing for another reason.
    fn record(&self, call: String) {
        if let Ok(mut calls) = self.calls.lock() {
            calls.push(call);
        }
    }

    /// The seam calls an undo made, in order (RFC 058) -- see [`Self::calls`]'s own field.
    #[must_use]
    pub fn calls(&self) -> Vec<String> {
        self.calls
            .lock()
            .map(|calls| calls.clone())
            .unwrap_or_default()
    }

    /// Answer [`Prikk::extract_plan`] with `report` (RFC 053).
    #[must_use]
    pub fn with_extract_plan(mut self, report: crate::ExtractReport) -> Self {
        self.extract_plan = Ok(crate::Extracted::Read(report));
        self
    }

    /// Fail [`Prikk::extract_plan`], so a test can show prikk's refusal -- including a
    /// `refusal-v1` document's message -- reaching the usual path verbatim.
    #[must_use]
    pub fn with_extract_plan_refusal(mut self, message: impl Into<String>) -> Self {
        self.extract_plan = Err(message.into());
        self
    }

    /// How many times [`Prikk::extract_plan`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn extract_plan_calls(&self) -> usize {
        self.extract_plan_calls.load(Ordering::SeqCst)
    }

    /// Answer [`Prikk::extract`] with `report` (RFC 053).
    #[must_use]
    pub fn with_extract(mut self, report: crate::ExtractReport) -> Self {
        self.extract = Ok(crate::Extracted::Read(report));
        self
    }

    /// Fail [`Prikk::extract`], so a test can show prikk's refusal reaching the usual path
    /// verbatim.
    #[must_use]
    pub fn with_extract_refusal(mut self, message: impl Into<String>) -> Self {
        self.extract = Err(message.into());
        self
    }

    /// How many times [`Prikk::extract`] has been asked of this backend (and its clones).
    #[must_use]
    pub fn extract_calls(&self) -> usize {
        self.extract_calls.load(Ordering::SeqCst)
    }

    /// Answer [`Prikk::verify`] with `verification` (RFC 040).
    #[must_use]
    pub fn with_verification(mut self, verification: crate::Verification) -> Self {
        self.verify = Ok(crate::VerifyReport::Listed(Box::new(verification)));
        self
    }

    /// Fail [`Prikk::verify`], so a test can show a refusal — an exit 1 whose stdout was *not* a
    /// report — reaching the usual path verbatim.
    #[must_use]
    pub fn with_verify_refusal(mut self, message: impl Into<String>) -> Self {
        self.verify = Err(message.into());
        self
    }

    /// Fail [`Prikk::diff`], so a test can show a refusal reaching the usual path verbatim.
    #[must_use]
    pub fn with_diff_refusal(mut self, message: impl Into<String>) -> Self {
        self.diff = ScriptedDiff::Refusal(message.into());
        self
    }

    /// Make [`Prikk::diff`] fail with a **lock conflict** rather than a refusal (RFC 045 review
    /// v1 C1). A comparison stopped by a lock says nothing about whether a plan exists, so the
    /// switch preview must let it travel as itself instead of answering *no file plan*.
    #[must_use]
    pub fn with_diff_lock_conflict(mut self, message: impl Into<String>) -> Self {
        self.diff = ScriptedDiff::LockConflict(message.into());
        self
    }

    /// Answer [`Prikk::block_state`] as **not reported** — the band below
    /// [`crate::TREE_FROM_MINOR`] for a block that is not the ref's tip (RFC 037 decision 2).
    #[must_use]
    pub fn with_state_unreported(mut self) -> Self {
        self.state = Ok(StateReport::Unreported);
        self
    }

    /// Fail [`Prikk::block_state`], so a test can show that a block keeps its fields and its patch
    /// list when only the file read breaks (RFC 037 decision 5).
    #[must_use]
    pub fn with_state_refusal(mut self, message: impl Into<String>) -> Self {
        self.state = Err(message.into());
        self
    }

    /// Script the unpublished current branch this backend reports beside the ref list — the third
    /// state prikk gained at 0.47 (RFC 037 decision 3).
    #[must_use]
    pub fn with_unpublished_current(mut self, branch: UnpublishedBranch) -> Self {
        self.unpublished_current = branch;
        self
    }

    /// Replace the branch ref list this backend returns from [`Prikk::refs`].
    #[must_use]
    pub fn with_refs(mut self, refs: Vec<RefEntry>) -> Self {
        self.refs = Ok(refs);
        self
    }

    /// Make [`Prikk::refs`] refuse with `message` (RFC 032: publication is never guessed, so a failed read
    /// fails the Changes operation and the commit preview).
    #[must_use]
    pub fn with_refs_refusal(mut self, message: impl Into<String>) -> Self {
        self.refs = Err(message.into());
        self
    }

    /// Replace the tag list this backend returns from [`Prikk::tags`] (RFC 012 FR-014).
    #[must_use]
    pub fn with_tags(mut self, tags: Vec<RefEntry>) -> Self {
        self.tags = Ok(tags);
        self
    }

    /// Make the tag-list call fail with a refusal carrying `message`.
    #[must_use]
    pub fn with_tags_refusal(mut self, message: impl Into<String>) -> Self {
        self.tags = Err(message.into());
        self
    }

    /// Replace the change token this backend returns from [`Prikk::change_token`] (RFC 003), so the
    /// layers above can script staleness deterministically — set two backends (or a session's before
    /// and after) to different tokens to exercise "the repository changed", or to the same one to
    /// exercise "nothing changed". Independent of this backend's own `refs`/`orientation` fields: a
    /// real `CliBackend` composes its token from those reads, but a script may want an arbitrary token
    /// with no matching ref/orientation state, since only equality between two tokens is ever
    /// load-bearing — never their contents.
    #[must_use]
    pub fn with_change_token(mut self, token: ChangeToken) -> Self {
        self.change_token = Ok(token);
        self
    }

    /// Make the change-token call fail with a refusal carrying `message`.
    #[must_use]
    pub fn with_change_token_refusal(mut self, message: impl Into<String>) -> Self {
        self.change_token = Err(message.into());
        self
    }

    /// Replace the commit result this backend returns from [`Prikk::commit`] (RFC 014).
    #[must_use]
    pub fn with_commit(mut self, result: CommitResult) -> Self {
        self.commit = ScriptedCommit::Ok(result);
        self
    }

    /// Make the commit call fail with an ordinary refusal carrying `message`.
    #[must_use]
    pub fn with_commit_refusal(mut self, message: impl Into<String>) -> Self {
        self.commit = ScriptedCommit::Refusal(message.into());
        self
    }

    /// Make the commit call fail with the RFC 014 F2 cross-ref race
    /// ([`StikkError::CrossRef`]) — the queue moved between preview and this call.
    #[must_use]
    pub fn with_commit_cross_ref(mut self, message: impl Into<String>) -> Self {
        self.commit = ScriptedCommit::CrossRef(message.into());
        self
    }

    /// Mark the reported prikk version as unsupported (for testing the version-skew path).
    #[must_use]
    pub fn unsupported(mut self) -> Self {
        self.handshake.supported = false;
        self
    }

    /// Replace the seal result this backend returns from [`Prikk::seal`] (RFC 016 §5).
    #[must_use]
    pub fn with_seal(mut self, result: SealResult) -> Self {
        self.seal = ScriptedSeal::Ok(result);
        self
    }

    /// Make the seal call fail with an ordinary refusal carrying `message`.
    #[must_use]
    pub fn with_seal_refusal(mut self, message: impl Into<String>) -> Self {
        self.seal = ScriptedSeal::Refusal(message.into());
        self
    }

    /// Make the seal call fail with the RFC 016 F4 cross-ref race ([`StikkError::CrossRef`]) — the
    /// queue moved to a different ref between preview and this call.
    #[must_use]
    pub fn with_seal_cross_ref(mut self, message: impl Into<String>) -> Self {
        self.seal = ScriptedSeal::CrossRef(message.into());
        self
    }

    /// Make the seal call fail as [`StikkError::NotReady`] — either absent MAINTAINER signing
    /// readiness or prikk's trust refusal (RFC 016 §9; RFC 017 F5/F6); both reach the ceremony the
    /// same way, so this one builder covers both.
    #[must_use]
    pub fn with_seal_not_ready(mut self, message: impl Into<String>) -> Self {
        self.seal = ScriptedSeal::NotReady(message.into());
        self
    }
}

fn deliver<T: Clone>(scripted: &Scripted<T>) -> Result<T> {
    scripted
        .clone()
        .map_err(|message| StikkError::Refusal { message })
}

impl Prikk for NullBackend {
    fn handshake(&self) -> Result<Handshake> {
        Ok(self.handshake.clone())
    }

    fn readiness(&self, _repo: &Path) -> Result<crate::ReadinessReport> {
        deliver(&self.readiness)
    }

    fn orientation(&self, _repo: &Path) -> Result<Orientation> {
        deliver(&self.orientation)
    }

    fn history(&self, _repo: &Path, reff: &str, _limit: usize) -> Result<History> {
        match self
            .history_by_ref
            .iter()
            .find(|(scripted, _)| scripted == reff)
        {
            Some((_, history)) => Ok(history.clone()),
            None => deliver(&self.history),
        }
    }

    fn queue(&self, _repo: &Path) -> Result<QueueReport> {
        deliver(&self.queue)
    }

    fn show(&self, _repo: &Path, _id: &str) -> Result<ShowReport> {
        self.show_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.show)
    }

    fn diff(&self, _repo: &Path, comparison: &crate::Comparison) -> Result<crate::DiffReport> {
        let scripted = match comparison {
            crate::Comparison::Points { from, to } => self
                .diff_by_points
                .iter()
                .find(|(left, right, _)| left == from && right == to)
                .map(|(_, _, scripted)| scripted.clone()),
            crate::Comparison::WorktreeAgainstBaseline => None,
        };
        match scripted.unwrap_or_else(|| self.diff.clone()) {
            ScriptedDiff::Ok(report) => Ok(report),
            ScriptedDiff::Refusal(message) => Err(StikkError::Refusal { message }),
            ScriptedDiff::LockConflict(message) => Err(StikkError::LockConflict { message }),
        }
    }

    fn verify(&self, _repo: &Path) -> Result<crate::VerifyReport> {
        deliver(&self.verify)
    }

    fn create_branch(&self, _repo: &Path, _name: &str, _from_ref: &str) -> Result<crate::RefWrite> {
        deliver(&self.ref_write)
    }

    fn create_tag(
        &self,
        _repo: &Path,
        _name: &str,
        _target: &str,
        _message: &str,
    ) -> Result<crate::RefWrite> {
        deliver(&self.ref_write)
    }

    fn close_branch(&self, _repo: &Path, _name: &str) -> Result<crate::RefWrite> {
        deliver(&self.ref_write)
    }

    fn switch_branch(&self, _repo: &Path, _name: &str) -> Result<crate::SwitchResult> {
        deliver(&self.switch)
    }

    fn merge_plan(
        &self,
        _repo: &Path,
        baseline: Option<&str>,
        _left: &str,
        _right: &str,
    ) -> Result<crate::MergePlan> {
        let plan = deliver(&self.merge_plan)?;
        // **A scripted plan with no baseline of its own names the one it was asked with**, which
        // is what prikk does below [`crate::MERGE_FINDS_BASE_FROM_MINOR`] (M2). A script that
        // *does* carry one -- [`Scripted::with_merge_plan_baseline`] -- keeps it, so a test of
        // the band can show prikk choosing a block stikk never passed.
        if let crate::MergePlan::Read {
            baseline: at,
            printed,
            outcome,
            status,
            action,
            action_message,
            right_operations,
        } = plan
            && at.is_empty()
        {
            return Ok(crate::MergePlan::Read {
                baseline: baseline.unwrap_or_default().to_string(),
                printed,
                outcome,
                status,
                action,
                action_message,
                right_operations,
            });
        }
        deliver(&self.merge_plan)
    }

    fn merge(
        &self,
        _repo: &Path,
        _baseline: &str,
        _into: &str,
        _from: &str,
    ) -> Result<crate::MergeResult> {
        deliver(&self.merge)
    }

    fn bundle_verify(&self, _path: &Path) -> Result<crate::BundleVerify> {
        deliver(&self.bundle_verify)
    }

    fn bundle_preview(
        &self,
        _repo: &Path,
        _path: &Path,
        _local_ref: Option<&str>,
    ) -> Result<crate::BundlePreview> {
        self.bundle_preview_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.bundle_preview)
    }

    fn bundle_import(&self, _repo: &Path, _path: &Path) -> Result<crate::BundleImport> {
        self.bundle_import_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.bundle_import)
    }

    fn bundle_export(
        &self,
        _repo: &Path,
        _ref_name: &str,
        _output: &Path,
    ) -> Result<crate::BundleExport> {
        self.bundle_export_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.bundle_export)
    }

    fn trusted_keys(&self, _repo: &Path) -> Result<crate::TrustedKeys> {
        // **After a write, the list a test scripted for after a write** -- and only where one was
        // scripted, so nothing else changes meaning. The counters are the backend's own record of
        // whether a write has run, shared with every clone as they are.
        if let Some(after) = &self.trusted_keys_after_a_write
            && self.trust_add_calls() + self.trust_remove_calls() > 0
        {
            return Ok(after.clone());
        }
        deliver(&self.trusted_keys)
    }

    fn trust_add(
        &self,
        _repo: &Path,
        _key_id: &str,
        _public_key: &str,
    ) -> Result<crate::TrustWritten> {
        self.trust_add_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.trust_write)
    }

    fn trust_remove(&self, _repo: &Path, _key_id: &str) -> Result<crate::TrustWritten> {
        self.trust_remove_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.trust_write)
    }

    fn trust_remove_plan(&self, _repo: &Path, _key_id: &str) -> Result<crate::RemovalPlan> {
        self.trust_remove_plan_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.trust_remove_plan)
    }

    fn rename_path(&self, _repo: &Path, from: &str, to: &str) -> Result<crate::Renamed> {
        if let Ok(mut calls) = self.rename_path_calls.lock() {
            calls.push((from.to_string(), to.to_string()));
        }
        self.record(format!("rename-path {from} -> {to}"));
        deliver(&self.rename_path)
    }

    fn file_meta(&self, _repo: &Path, _block: &str, _path: &str) -> Result<crate::FileMetaRead> {
        deliver(&self.file_meta)
    }

    fn save_file(
        &self,
        _repo: &Path,
        _block: &str,
        path: &str,
        output: &Path,
    ) -> Result<crate::FileSaved> {
        self.save_file_calls.fetch_add(1, Ordering::SeqCst);
        self.record(format!("save-file {path}"));
        let saved = deliver(&self.save_file)?;
        if self.save_file_writes && saved == crate::FileSaved::Done {
            std::fs::write(output, path.as_bytes()).map_err(|error| {
                StikkError::environment("the scripted backend could not write the file", error)
            })?;
        }
        Ok(saved)
    }

    fn extract_plan(&self, _repo: &Path, _block: &str, _dir: &Path) -> Result<crate::Extracted> {
        self.extract_plan_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.extract_plan)
    }

    fn extract(&self, _repo: &Path, _block: &str, _dir: &Path) -> Result<crate::Extracted> {
        self.extract_calls.fetch_add(1, Ordering::SeqCst);
        deliver(&self.extract)
    }

    fn block_state(
        &self,
        _repo: &Path,
        _reff: &str,
        _block_id: &str,
        _is_tip: bool,
    ) -> Result<StateReport> {
        deliver(&self.state)
    }

    fn refs(&self, _repo: &Path) -> Result<crate::BranchList> {
        Ok(crate::BranchList {
            refs: deliver(&self.refs)?,
            unpublished_current: self.unpublished_current.clone(),
        })
    }

    fn tags(&self, _repo: &Path) -> Result<Vec<RefEntry>> {
        deliver(&self.tags)
    }

    fn worktree_status(&self, _repo: &Path, _reff: &str) -> Result<WorktreeStatus> {
        let call = self.worktree_calls.fetch_add(1, Ordering::SeqCst);
        match &self.worktree_on_reread {
            Some(reread) if call >= 1 => deliver(reread),
            _ => deliver(&self.worktree),
        }
    }

    fn change_token(&self, _repo: &Path) -> Result<ChangeToken> {
        deliver(&self.change_token)
    }

    fn commit(&self, _repo: &Path, reff: &str, message: &str) -> Result<CommitResult> {
        self.commit_calls.fetch_add(1, Ordering::SeqCst);
        self.record(format!("commit {reff}"));
        if let Ok(mut messages) = self.commit_messages.lock() {
            messages.push(message.to_string());
        }
        match self.commit.clone() {
            ScriptedCommit::Ok(result) => Ok(result),
            ScriptedCommit::Refusal(message) => Err(StikkError::Refusal { message }),
            ScriptedCommit::CrossRef(message) => Err(StikkError::CrossRef { message }),
        }
    }

    fn seal(&self, _repo: &Path, _reff: &str) -> Result<SealResult> {
        match self.seal.clone() {
            ScriptedSeal::Ok(result) => Ok(result),
            ScriptedSeal::Refusal(message) => Err(StikkError::Refusal { message }),
            ScriptedSeal::CrossRef(message) => Err(StikkError::CrossRef { message }),
            ScriptedSeal::NotReady(detail) => Err(StikkError::NotReady { detail }),
        }
    }
}

#[cfg(test)]
mod tests;
