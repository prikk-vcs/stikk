//! The commit operation (design `FR-050`/`FL-05`; RFC 014) — **the first operation that writes**.
//!
//! `FL-05`'s order is normative and built exactly as specified: a message step happens before any
//! confirmation exists to restate (`crate::confirm`'s [`Intent`]/[`ConfirmationSummary`]), the preview
//! re-reads the worktree and the queue fresh (RFC 013's ruling on this increment: reusing an on-screen
//! [`ChangesView`] would let the change token assert freshness the view does not have), and execution
//! is the one and only seam call that writes ([`stikk_prikk::Prikk::commit`]).
//!
//! Three refusals prikk would otherwise give are **prevented**, not merely classified (RFC 014 F2/F6,
//! decisions 1/5b; RFC 027 decision 5): a cross-ref commit (the focused ref is not the active WAL's
//! queue target) and a clean-worktree commit (nothing to author) both make commit **unavailable with a
//! reason** ([`CommitPreviewOutcome::Blocked`], `C-T4d`), and at prikk ≥ 0.39 a worktree holding an
//! entry prikk's own verdict says `commit` would refuse makes it unavailable **with those entries and
//! prikk's reasons** ([`CommitPreviewOutcome::WouldRefuse`]) — all before any [`PreviewToken`] exists,
//! never offered and then refused. Below 0.39 prikk states no verdict, and stikk infers none. Both reads (`orientation`, `worktree-status`) happen inside [`crate::confirm::preview`]'s
//! `compute` closure, i.e. **after** the change token is stamped, so the token and the blocking decision
//! describe the same instant.

use std::path::Path;

use stikk_model::{Capability, RequestCategory, Result, StaleCause, StikkError, Tier};
use stikk_prikk::{CommitResult, Prikk};

use crate::changes::{self, ChangeKind, ChangesView, DeclarationState};
use crate::confirm::{self, ConfirmationSummary, Evidence, Intent, Outcome, PreviewToken};

/// stikk's own short name for this operation — used verbatim in [`stikk_model::StikkError::Stale`]/
/// [`stikk_model::StikkError::Declined`] messages (never prikk's words) and as the palette/`Intent` operation id.
pub const COMMIT_OPERATION: &str = "commit";

/// **Why stikk commits only to prikk's current branch** (RFC 063 decision 4, F4).
///
/// A commit here is the whole worktree (`UD-06`: there is no staging), so the files it authors are
/// the files prikk last wrote into the folder — which is the current branch's. From prikk **0.56** a
/// commit to another ref is refused when that ref's files differ from the folder's; when they match,
/// it goes through, and the current branch's next commit is refused instead. Before 0.56 nothing was
/// refused: the commit went through, and the current branch's next commit **silently carried the
/// same files** into it as well (measured at 0.55 and 0.58,
/// `.git-exclude/reports/rebaseline-0-58/commit-off-current-branch-*.txt`).
///
/// **So the rule is the same at every version from 0.42**, where prikk first reports a current
/// branch: stikk does not offer it, and the sentence names the switch instead. The keys are the ref
/// picker's own — `b` opens it, and `s` switches — so a reader who wants that branch's files has
/// one route and it is the route that works.
///
/// Both names are repository text and reach the terminal through `inert` (`C-T2a`).
#[must_use]
pub fn commits_to_the_current_branch(current: &str, target: &str) -> String {
    format!(
        "This commits the files in your folder, and your folder is on {current}. To commit to \
         {target}, switch to it first: b, then the branch, then s."
    )
}

/// The commit preview (design `FL-05` step 3; RFC 014 F3) — the Changes view, **labelled as stikk's own
/// derivation**, since prikk has no commit dry-run. Well-founded, not a guess: prikk's own guide states
/// `worktree-status` "answers 'what would the next commit author?', not merely 'what differs from the
/// last seal.'" — the same replay baseline `commit` authors against.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitPreview {
    /// The whole-worktree capture this commit would author (`UD-06`): there is no staging, so this is
    /// every difference against the baseline, not a selection.
    pub changes: ChangesView,
    /// The active-patch threshold warning, when the queue is near or at a limit (`C-D2a`;
    /// RFC 014 F5) — surfaced here, in the preview, before any refusal.
    ///
    /// **One sentence, built by [`crate::active_patch_sentence`]**: prikk's own words below the
    /// JSON band, and stikk's around prikk's numbers at or above it (RFC 057 decision 2).
    pub active_patch_notice: Option<String>,
}

/// What [`commit_preview`] found (RFC 014 decisions 1/5b). `Blocked` carries a reason in stikk's own
/// words — never routed through [`stikk_model::StikkError`] and `present()`, since neither a cross-ref queue target
/// nor a clean worktree is a fault or a refusal: they are ordinary, expected preview outcomes, exactly
/// the way a disabled palette entry is not an error (`C-T4d`).
#[derive(Debug)]
pub enum CommitPreviewOutcome {
    /// Commit is unavailable, with the reason to show (disabled-with-reason, `C-T4d`) — no
    /// [`PreviewToken`] exists for this outcome; nothing was armed.
    Blocked(String),
    /// **Commit is unavailable because prikk reports it would refuse** (RFC 027 decision 5; prikk ≥
    /// 0.39): one or more entries carry prikk's `refused` verdict, and one refused entry refuses the
    /// whole commit (RFC 027 F2). Carries **the refused entries themselves**, never a summary string —
    /// the reasons are prikk's, one per path, and a one-line banner cannot hold them. Like
    /// [`Self::Blocked`], not an error and not routed through `present()`: nothing was armed.
    /// Stikk's own next steps for this outcome come from [`would_refuse_next_steps`].
    WouldRefuse(Vec<RefusedPath>),
    /// **Commit is unavailable because prikk would refuse a rename declaration** (RFC 034 §5; prikk ≥
    /// 0.44). The same posture as [`Self::WouldRefuse`] — nothing armed, not an error — but a different
    /// fact: that one is about a path in the worktree, this one about a declaration, and the two are
    /// measured to occur apart. Each carries prikk's own refusal, which names prikk's ways out.
    WouldRefuseDeclarations(Vec<RefusedDeclaration>),
    /// Commit is available: the preview to show and the token to carry into confirmation. `token` is
    /// boxed only to keep this enum's two variants close in size (`clippy::large_enum_variant`) — no
    /// meaning attaches to the indirection.
    Ready {
        /// The preview to restate to the user before they confirm. Boxed, like `token`, only to keep this
        /// enum's variants close in size (`clippy::large_enum_variant`), since the view gained RFC 032's
        /// declaration analysis.
        preview: Box<CommitPreview>,
        /// Feed this into [`commit_confirm_and_execute`] once the user supplies evidence. It carries the
        /// previewed ref and view with it (RFC 030 decision 3).
        token: Box<CommitToken>,
    },
}

/// Build the commit preview for `reff` (design `FL-05` step 3; RFC 014 §3).
///
/// Reads `orientation` and `worktree-status` **fresh, inside the change-token-gated `compute` step**
/// (RFC 013's ruling for this increment) — never the `ChangesView` already on screen. Two conditions
/// are checked before anything is armed (decisions 1/5b): the active WAL's queue must target `reff`
/// (RFC 014 F2), and the worktree must not be clean (RFC 014 F6). Neither reaches
/// [`stikk_prikk::Prikk::commit`] itself —
/// prevention, not classification.
///
/// # Errors
/// [`stikk_model::StikkError::NotReady`] below prikk 0.28 (`worktree-status` is unreliable, UD-03). Otherwise
/// propagates any [`stikk_model::StikkError`] the seam raises.
pub fn commit_preview(
    prikk: &impl Prikk,
    repo: &Path,
    reff: &str,
    message: &CommitMessage,
) -> Result<CommitPreviewOutcome> {
    let intent = Intent {
        category: RequestCategory::QueueMutation,
        operation: COMMIT_OPERATION,
    };
    let reff_owned = reff.to_string();
    let (view, token) = confirm::preview(prikk, repo, intent, || {
        compute(prikk, repo, &reff_owned, message)
    })?;
    Ok(match view {
        CommitReadView::Blocked(reason) => CommitPreviewOutcome::Blocked(reason),
        CommitReadView::WouldRefuse(paths) => CommitPreviewOutcome::WouldRefuse(paths),
        CommitReadView::WouldRefuseDeclarations(declarations) => {
            CommitPreviewOutcome::WouldRefuseDeclarations(declarations)
        }
        CommitReadView::Ready(preview) => {
            let previewed = preview.changes.clone();
            CommitPreviewOutcome::Ready {
                preview,
                token: Box::new(CommitToken {
                    preview: token,
                    reff: reff.to_string(),
                    previewed,
                    message: message.clone(),
                }),
            }
        }
    })
}

/// **A commit message, as core defines one** (RFC 082 decision 7).
///
/// **The rule was the program's** while core held the message and recorded it: `app.rs` checked
/// that the typed text was not blank, and core, which would pass it to prikk, did not know the
/// rule at all. A second front end could have passed anything, including a message of spaces --
/// and a commit's message is part of the repository's record, not a detail of a screen.
///
/// **Built only from text that is not blank after trimming, and it holds the trimmed text**,
/// which is what the card shows and what prikk records. There is no other way to make one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitMessage(String);

impl CommitMessage {
    /// **The only constructor.** `None` when the text is blank, or nothing but whitespace.
    ///
    /// **Trimmed, not rejected, for surrounding space**: a reader who typed a trailing newline
    /// meant the words, and prikk records what this holds.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        (!trimmed.is_empty()).then(|| Self(trimmed.to_string()))
    }

    /// The trimmed text: what the card shows, and what prikk records.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A commit's armed confirmation (RFC 030 decision 3): the preview's [`PreviewToken`], **the ref the
/// preview was built for, the view it listed, and the message that was confirmed**, all private.
///
/// **Private because a substitute has no correct meaning.** A caller that could name a different ref would
/// commit somewhere the preview never looked; one that could hand in a different view would make the
/// confirmation's re-read compare against something the user never saw; one that could hand in a
/// different message would have prikk record a sentence the card never showed (RFC 082 decision 7,
/// which is why [`commit_confirm_and_execute`] takes no message of its own). The only way to get one
/// is [`commit_preview`], and the only thing that consumes it is [`commit_confirm_and_execute`].
#[derive(Debug)]
pub struct CommitToken {
    preview: PreviewToken,
    reff: String,
    previewed: ChangesView,
    /// **The message that was confirmed** (RFC 082 decision 7), beside the ref and the view and
    /// as private as they are: what is recorded is what the card showed.
    message: CommitMessage,
}

impl CommitToken {
    /// **Core's judgment of the evidence for this confirmation** (RFC 079 Handoff C §0.4), so the
    /// program can ask before the token leaves and get the answer the worker will give.
    ///
    /// Forwards to [`crate::confirm::judge_evidence`] — there is still one judgment, and the inner
    /// preview stays private.
    ///
    /// # Errors
    /// [`stikk_model::StikkError::Declined`] when the evidence does not satisfy this tier.
    pub fn judge_evidence(&self, evidence: &Evidence) -> Result<()> {
        crate::confirm::judge_evidence(&self.preview, evidence)
    }

    /// The tier this commit's confirmation must satisfy.
    #[must_use]
    pub fn tier(&self) -> Tier {
        self.preview.tier()
    }

    /// The fact set the confirmation surface renders, stamped at preview time.
    #[must_use]
    pub fn summary(&self) -> &ConfirmationSummary {
        self.preview.summary()
    }

    /// The ref this commit will be authored onto: the previewed ref, and only that.
    #[must_use]
    pub fn reff(&self) -> &str {
        &self.reff
    }
}

/// The two shapes [`compute`] can produce — never exposed outside this module; [`commit_preview`]
/// unwraps this into [`CommitPreviewOutcome`], attaching the token only to the `Ready` case.
enum CommitReadView {
    Blocked(String),
    WouldRefuse(Vec<RefusedPath>),
    WouldRefuseDeclarations(Vec<RefusedDeclaration>),
    Ready(Box<CommitPreview>),
}

/// One **declaration** prikk reports `commit` would refuse (RFC 034 §5) — a different fact from
/// [`RefusedPath`], which is about a path in the worktree.
///
/// `reason` is prikk's own refusal, verbatim (`ER-02`). It already names prikk's measured ways out, so
/// **stikk adds none of its own** at prikk ≥ 0.44; RFC 032 A3's suffix is for below the band, where
/// prikk says nothing and stikk had measured one itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedDeclaration {
    /// The path the declaration renames from.
    pub old_path: String,
    /// The path it renames to.
    pub new_path: String,
    /// prikk's verbatim refusal for this declaration.
    pub reason: String,
}

/// One entry prikk reports `commit` would refuse (RFC 027 decision 5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedPath {
    /// The entry's change kind — kept, because refused is orthogonal to kind (RFC 027 F1).
    pub kind: ChangeKind,
    /// The path as prikk reported it; render inert.
    pub path: String,
    /// prikk's reason, verbatim — the string `commit` itself prints (RFC 027 F1). Never classified.
    pub reason: String,
}

/// **stikk's own next steps** for [`CommitPreviewOutcome::WouldRefuse`] — the measured ways out (RFC
/// 027 F3), in stikk's words (`C-T2b`). stikk never edits `.prikkignore` itself (`CON-1`, `C-E2`).
///
/// - Remove or replace the path.
/// - Or list it in `.prikkignore` — **and that file is then part of the commit** (F3: prikk authors
///   `.prikkignore` as an untracked entry in the same commit). A step that said "ignore it" without that
///   clause would not be true.
/// - **Only when a shown name contains `U+FFFD`**: prikk substituted that character for bytes it could
///   not show, so the displayed name is not the file's real name, and typing it into `.prikkignore`
///   would not match.
#[must_use]
pub fn would_refuse_next_steps(paths: &[RefusedPath]) -> Vec<String> {
    let mut steps = vec![
        "Remove or replace each path above, then preview the commit again.".to_string(),
        "Or list it in .prikkignore — that file is then part of this commit too.".to_string(),
    ];
    if paths.iter().any(|path| path.path.contains('\u{FFFD}')) {
        steps.push(
            "A name shown with \u{FFFD} is not the file's real name: prikk replaced bytes it could not \
             show, so typing that name into .prikkignore will not match the file."
                .to_string(),
        );
    }
    steps
}

/// The `compute` closure `preview()` runs after stamping the change token (RFC 013 `OPL-02`).
fn compute(
    prikk: &impl Prikk,
    repo: &Path,
    reff: &str,
    message: &CommitMessage,
) -> Result<(CommitReadView, ConfirmationSummary)> {
    let handshake = prikk.handshake()?;
    changes::ensure_worktree_status_supported(&handshake)?;

    // RFC 014 decision 1 / F2: prevent a cross-ref commit before arming anything. Both ref names are
    // stikk's own authoritative sources (the intent's `reff`, and `Orientation::queued_target`) —
    // never parsed from a prikk refusal (`C-T2b`).
    let orientation = prikk.orientation(repo)?;
    if let Some(target) = orientation.queued_target.as_deref()
        && target != reff
    {
        let reason = format!(
            "the active queue belongs to {target}, but you are focused on {reff} — seal {target} \
             first, or choose {target} to continue its queue"
        );
        return Ok((CommitReadView::Blocked(reason), placeholder_summary()));
    }

    // **RFC 063 decision 4: a commit goes to prikk's current branch, and nowhere else** (F4).
    //
    // Before the worktree is read at all, and before any token exists: a refusal after the
    // confirmation would tell the reader too late, and prikk's own refusal at 0.56 arrives after
    // they have typed a message. The focused ref is stikk's own (`app.rs`'s `require_focus`), and
    // picking another ref in the ref picker focuses it — so this is one keypress away.
    //
    // **`Unresolved` and `NotReported` are allowed through**, with `branch_notice`'s own words:
    // stikk infers no current branch prikk did not name (`C-T2c′`), and below 0.42 prikk names
    // none at all.
    //
    // **A closed current branch is still the branch prikk commits to** (RFC 084 decision 2), so it
    // answers here exactly as an open one does: a commit aimed anywhere else is still aimed away
    // from where prikk would put it. The write onto the closed branch itself is refused by the
    // next guard, which reads the list's flag for the focused ref -- so the reader meets *you are
    // not on that branch* when that is the fact, and *stikk writes nothing onto a closed branch*
    // when that is, and never one standing in for the other.
    //
    // **A `match` with every arm, and no `_`** (RFC 084 decision 2, for every reader of the current
    // branch): a `let ... else` would send the next variant silently to *no current branch*, which
    // is how `Closed` would have arrived here as *prikk named none* had this stayed as it was.
    let names_a_branch = match &orientation.current_branch {
        stikk_model::CurrentBranch::Branch(current)
        | stikk_model::CurrentBranch::Closed(current) => Some(current.as_str()),
        stikk_model::CurrentBranch::NotReported | stikk_model::CurrentBranch::Unresolved(_) => None,
    };
    if handshake.version.minor >= stikk_prikk::CURRENT_BRANCH_FROM_MINOR
        && let Some(current) = names_a_branch
        && current != reff
    {
        return Ok((
            CommitReadView::Blocked(commits_to_the_current_branch(current, reff)),
            placeholder_summary(),
        ));
    }

    // **RFC 083 decision 3: no write onto a closed branch, at every prikk version.**
    //
    // **Before the worktree checks**, so a closed branch is the reason the card gives and not
    // *nothing to commit* -- which would be true, useless, and would send the reader to make an
    // edit that cannot be committed either. The ref list is read here rather than reused from
    // the later read at the summary, because a guard that decides whether to arm anything must
    // see the list as it is now.
    if crate::refs::is_a_closed_branch(&prikk.refs(repo)?.refs, reff) {
        return Ok((
            CommitReadView::Blocked(crate::refs::no_write_onto_a_closed_branch(
                reff,
                handshake.version.minor,
            )),
            placeholder_summary(),
        ));
    }

    // RFC 034 §7.2: a checkout or branch switch that stopped part-way leaves the worktree unverified,
    // and prikk's own `commit` and `doctor` both say commit refuses. **Reads are not blocked** —
    // Changes and History keep working, measured with the marker set.
    //
    // **The lead-in is stikk's and the routes are prikk's** (RFC 057 decision 2): the JSON names
    // the ways out as commands, with no sentence around them, so there is no *"prikk reports:"*
    // to write any more. Each route is carried exactly as prikk wrote it, **in backticks**: a
    // card's text wraps on whitespace, so two commands run together here would leave no way to
    // see where the first ends (review v1).
    if let Some(routes) = orientation.interrupted_materialization.as_deref() {
        return Ok((
            CommitReadView::Blocked(crate::interrupted_sentence(routes)),
            placeholder_summary(),
        ));
    }

    let view = changes::from_status(prikk.worktree_status(repo, reff)?);

    // RFC 034 §5: a declaration prikk itself would refuse makes commit unavailable — RFC 027's rule
    // (prevention only on prikk's own verdict) finally applied to declarations, which is why RFC 032
    // could only warn. **Before the clean check**, because the measured row that provokes it reports
    // `clean: true` and exits 0: checking clean first would hide prikk's verdict behind stikk's own
    // "nothing to commit". Each reason is prikk's verbatim refusal, which already names its ways out.
    let refused_declarations: Vec<RefusedDeclaration> = view
        .declared_renames
        .iter()
        .filter_map(|declaration| {
            declaration
                .refusal
                .as_ref()
                .map(|reason| RefusedDeclaration {
                    old_path: declaration.old_path.clone(),
                    new_path: declaration.new_path.clone(),
                    reason: reason.clone(),
                })
        })
        .collect();
    if !refused_declarations.is_empty() {
        return Ok((
            CommitReadView::WouldRefuseDeclarations(refused_declarations),
            placeholder_summary(),
        ));
    }

    if view.clean {
        // RFC 032 A3: prikk reports a declaration whose source is back as `clean: true` (row 5) while
        // `commit` refuses it, so "nothing to commit" alone is not the whole reason. The analysis runs on
        // clean reports too, and the reason carries its notice.
        let mut reason =
            "the worktree matches this ref's replay baseline — there is nothing to commit"
                .to_string();
        for notice in view
            .declared_renames
            .iter()
            .filter(|d| matches!(d.state, DeclarationState::SourcePresent { .. }))
            .filter_map(changes::DeclaredRename::notice)
        {
            reason.push_str("; ");
            reason.push_str(&notice);
        }
        return Ok((CommitReadView::Blocked(reason), placeholder_summary()));
    }

    // RFC 027 decision 5: prevent a commit prikk has already said it would refuse. After the two
    // checks above — a clean tree has no entries, and a cross-ref commit is refused whatever the
    // entries say. **Only prikk's `Refused` verdict blocks**: `Unreported` (below 0.39) offers commit
    // exactly as before, and an `unsupported-path` entry prikk marks `Authored` does not block either
    // (Q1 ruled (b)) — stikk infers no refusal prikk has not stated.
    let refused: Vec<RefusedPath> = view
        .entries
        .iter()
        .filter_map(|entry| match &entry.authoring {
            changes::Authoring::Refused(reason) => Some(RefusedPath {
                kind: entry.kind.clone(),
                path: entry.path.clone(),
                reason: reason.clone(),
            }),
            changes::Authoring::Authored | changes::Authoring::Unreported => None,
        })
        .collect();
    if !refused.is_empty() {
        return Ok((CommitReadView::WouldRefuse(refused), placeholder_summary()));
    }
    // RFC 026 §5: the id and how firmly it may be claimed, decided in one place for both ceremonies.
    let report = prikk.readiness(repo)?;
    let (signing_key_id, claim) = crate::confirm::signing_key_claim(
        report.readiness.author,
        &report.author,
        stikk_prikk::key_id::author_key_id(),
    );
    // RFC 032 decision 5, A2: after the worktree report. **Only the words go on the summary**:
    // `CommitPreview::changes` and the view the token owns carry nothing from this read, so the re-read at
    // Enter still builds an equal view (handoff §4, trap 1). A failed read fails the preview. The race over
    // these reads is the one `changes::changes_view` documents.
    // `.refs` alone: membership in the list is the published test, unchanged by RFC 037.
    let refs = prikk.refs(repo)?.refs;
    let history = changes::history_from(reff, &refs, &orientation);
    // **RFC 082 decision 4: the counts leave this card.** The list's own label carries the total,
    // so counts beside it would say the same thing twice, in prikk's words for the folder rather
    // than stikk's for what is recorded -- and they counted a declared rename three times.
    let records = changes::what_a_commit_records(&view);
    let summary = ConfirmationSummary {
        operation: "Commit worktree changes".to_string(),
        target_ids: vec![crate::confirm::TargetId::bare(reff)],
        counts: Vec::new(),
        records: Some(records),
        capability: Some(Capability::Author),
        consequence: consequence(
            orientation
                .active_patch_warning
                .as_ref()
                .map(crate::active_patch_sentence)
                .as_deref(),
        ),
        target_name: None,
        signing_key_id: signing_key_id.clone(),
        signing_key_claim: claim,
        // `C-S2`: computed from the key actually in effect, every time a confirmation is built.
        signing_key_is_published_example: report
            .author
            .public_key
            .as_deref()
            .and_then(stikk_model::published_example)
            .is_some(),
        // Safeguard 3, from this preview's own Orientation read above.
        branch_notice: crate::confirm::branch_notice(reff, &orientation.current_branch),
        unsound: None,
        freezes: None,
        history_notice: history.card_line(reff),
        // **RFC 082 decision 4:** `rename_note` existed only to explain the triple count, and
        // the count is gone.
        //
        // **RFC 034 §3 only: what prikk will *not* author as a rename.** That is a warning, and
        // the window labels these *Warning*. What a rename **also does** is not a warning -- it
        // is part of what the commit records, prikk's `edit-text` beside its `rename-path` -- so
        // it rides on the rename's own row instead (decision 2; review §2.2). It was here, two
        // removes from the row it belongs to, and read as a caution about something else.
        // `content_sentence` keeps its other caller: the Changes view, which has no rows to put
        // it on.
        declaration_notices: view
            .declared_renames
            .iter()
            .filter_map(changes::DeclaredRename::notice)
            .collect(),
        notices: Vec::new(),
        // **RFC 082 decision 6: the message the reader just typed, restated** -- the same field
        // a tag's card uses, drawn in the same place by both front ends.
        message_note: Some(message.as_str().to_string()),
        materializes: None,
        merge_plan: None,
        preamble: None,
        undo_plan: None,
        asides: Vec::new(),
    };
    let preview = CommitPreview {
        changes: view,
        active_patch_notice: orientation
            .active_patch_warning
            .as_ref()
            .map(crate::active_patch_sentence),
    };
    Ok((CommitReadView::Ready(Box::new(preview)), summary))
}

/// A [`ConfirmationSummary`] never shown — [`CommitPreviewOutcome::Blocked`] discards it along with the
/// [`PreviewToken`] `preview()` mints for it (harmless: nothing bad happens by minting an unused token,
/// only by *using* one that skipped a step — RFC 013's guarantee is about what `execute` can reach, not
/// about never constructing a value nobody looks at).
fn placeholder_summary() -> ConfirmationSummary {
    ConfirmationSummary {
        operation: String::new(),
        target_ids: Vec::new(),
        counts: Vec::new(),
        capability: Some(Capability::Author),
        consequence: String::new(),
        target_name: None,
        signing_key_id: None,
        signing_key_claim: crate::confirm::KeyClaim::None,
        signing_key_is_published_example: false,
        branch_notice: None,
        unsound: None,
        freezes: None,
        history_notice: None,
        declaration_notices: Vec::new(),
        notices: Vec::new(),
        message_note: None,
        materializes: None,
        merge_plan: None,
        preamble: None,
        undo_plan: None,
        records: None,
        asides: Vec::new(),
    }
}

/// What becomes permanent, in stikk's own words (`TU-09`) — with the active-patch threshold
/// warning appended when present (`C-D2a`; RFC 014 F5): **prikk's own sentence below the JSON
/// band, and stikk's around prikk's numbers at or above it** (RFC 057 decision 2).
fn consequence(active_patch_warning: Option<&str>) -> String {
    const BASE: &str = "Queues this worktree capture as a new patch in the active WAL; nothing is sealed until you \
         run Seal.";
    match active_patch_warning {
        Some(warning) => format!("{BASE} {warning}"),
        None => BASE.to_string(),
    }
}

/// Confirm and execute a commit in one step (design `OPL-01…05`; RFC 014 §3 step 4) — there is no user
/// action between confirmation succeeding and execution starting, so this is one seam-worker round
/// trip, not two. `readiness` is taken as an explicit parameter, matching [`confirm::confirm`]'s own
/// signature, rather than read internally: the caller (the worker thread) reads it immediately before
/// this call, and passing it explicitly is what let this function's gate be tested with an arbitrary
/// [`stikk_model::Readiness`] rather than the real process environment (`confirm/tests.rs`'s own
/// precedent, `ready(author, maintainer, read_only)`).
///
///
/// **The commit is authored onto the ref inside `token`**, and there is no parameter naming another
/// (RFC 030 decision 3).
///
/// **The worktree is re-read immediately before `prikk commit`** (RFC 030 decision 3, amendment A1):
/// inside the closure [`confirm::execute`] runs, after its change-token check, `worktree-status` for the
/// previewed ref is built into a view by `changes::from_status` — the preview's own construction — and
/// compared with the view the preview listed, rename declarations included. **Any difference is
/// `Stale { cause: Worktree }`, and `prikk commit` does not run.** What this cannot see is stated, not
/// implied away (RFC 030 F4): a further edit to a file already listed as modified, and anything that
/// changes in the window between this re-read and `prikk commit` itself — prikk authors what is there.
///
/// # Errors
/// [`stikk_model::StikkError::NotReady`] if read-only mode or AUTHOR capability is insufficient;
/// [`stikk_model::StikkError::Stale`] with [`StaleCause::Repository`] if the repository changed since the
/// preview or since confirmation, or [`StaleCause::Worktree`] if the worktree no longer matches the
/// preview; [`stikk_model::StikkError::Declined`] if `evidence` does not satisfy tier 2 (an explicit yes);
/// otherwise whatever the worktree re-read, [`stikk_prikk::Prikk::commit`] or a change-token read raises
/// — including [`stikk_model::StikkError::CrossRef`] for the RFC 014 F2 race.
pub fn commit_confirm_and_execute(
    prikk: &impl Prikk,
    repo: &Path,
    token: CommitToken,
    readiness: stikk_model::Readiness,
    evidence: Evidence,
) -> Result<Outcome<CommitResult>> {
    // **No message parameter** (RFC 082 decision 7): the token fixed the ref and the previewed
    // view already, and the message is the third thing a confirmation promised. Passing one here
    // let a caller record a message the card never showed.
    let CommitToken {
        preview,
        reff,
        previewed,
        message,
    } = token;
    let confirmed = confirm::confirm(prikk, repo, preview, readiness, evidence)?;
    confirm::execute(prikk, repo, confirmed, || {
        let now = changes::from_status(prikk.worktree_status(repo, &reff)?);
        if now != previewed {
            return Err(StikkError::Stale {
                operation: COMMIT_OPERATION.to_string(),
                cause: StaleCause::Worktree,
            });
        }
        prikk.commit(repo, &reff, message.as_str())
    })
}

#[cfg(test)]
mod tests;
