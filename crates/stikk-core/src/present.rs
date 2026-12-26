//! The one class → presentation mapping (design ER-03/OP-03; RFC 007).
//!
//! Every fallible path in stikk returns a [`stikk_model::StikkError`] (ER-01). This module is the
//! **single** place that turns one into a [`Presentation`] — where and how it is shown — so the TUI and
//! the future GUI render from one decision and cannot diverge (ER-03, tested in isolation TS-05).
//!
//! Two invariants are load-bearing:
//! - **Verbatim truth** (ER-02/NFR-I03/C-T4c): a [`RefusalCard`]'s `verbatim` is prikk's message
//!   unchanged; the `gloss` is stikk's own voice, additive and separate — never a rewrite.
//! - **Next-steps are stikk-authored** (C-T2b): they come from `(class, operation)`, never parsed from
//!   the refusal text, so a hostile message cannot forge an action the user could take.

use stikk_model::StikkError;

use crate::glossary;

/// What was attempted, so the same error class yields next-steps fit for the surface it came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OperationContext {
    /// Opening a repository / the initial orientation.
    Orient,
    /// Loading a ref's history.
    LoadHistory,
    /// Loading a block's replayed state.
    LoadBlockState,
    /// Loading worktree-vs-baseline changes.
    LoadChanges,
    /// Listing refs (the ref picker).
    ListRefs,
    /// Reading the active queue (the Queue view; RFC 028).
    LoadQueue,
    /// Reading one patch's content (Patch detail; `FR-030`, RFC 035).
    LoadPatch,
    /// Comparing two points, or the worktree with its baseline (Compare; `FR-033`, RFC 038).
    Compare,
    /// Reading prikk's merge plan for two branches (the Merge plan view; `FR-080`, RFC 047).
    /// **Nothing is merged here**: the plan is read-only, and a refusal of it wrote nothing.
    MergePlan,
    /// Reading what a bundle file is and what it would change (the Bundle view; `FR-091`,
    /// RFC 050). **Nothing is imported here**: both reads are read-only, and a refusal of
    /// either wrote nothing.
    Bundle,
    /// Running prikk's repository verification (Verify; `FR-100`, RFC 040). **A damaged
    /// repository is not a refusal** and never reaches here (RFC 040 decision 1); what does is an
    /// exit 1 that carried no report at all.
    Verify,
    /// Adopting or removing a maintainer key (RFC 056 decision 5). **stikk parses none of
    /// prikk's prose** — the one refusal it cannot see coming is a removed id re-adopted under
    /// another key (F2), and prikk's own words already say exactly that, so stikk gives them a
    /// heading and shows them.
    Trust,
    /// Committing worktree changes (RFC 014). Prevention handles the common cases (F2/F6)
    /// client-side; a refusal reaching here is the race, or something neither prevention check saw.
    Commit,
    /// Anything not otherwise distinguished.
    Other,
}

/// A navigation target both frontends understand. Read/help targets have renderers now; the mutation
/// and diagnostic targets are defined so the mapping is complete, and gain renderers with their views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Target {
    /// The Orientation view.
    Orientation,
    /// The History view.
    History,
    /// The ref picker overlay.
    RefPicker,
    /// The Changes (worktree-vs-baseline) view.
    Changes,
    /// The Queue view (`FR-051`; RFC 028) — the patches the next seal would freeze.
    Queue,
    /// The glossary / help browser.
    Glossary,
    /// The lock inspector (FR-102) — renderer lands with recovery.
    LockInspector,
    /// Trust &amp; Keys (FR-104) — renderer lands with trust.
    TrustKeys,
    /// prikk itself is too old for the operation attempted (RFC 012 F-b) — distinct from
    /// [`Target::TrustKeys`], which is about signing readiness, not the prikk binary's version. A user
    /// on prikk 0.27 opening Changes was previously told to check their signing keys; their keys were
    /// never the problem.
    PrikkVersion,
    /// The Verify report (FR-100) — renderer lands with integrity.
    Verify,
    /// The Doctor view (FR-101) — renderer lands with recovery.
    Doctor,
    /// The seal ceremony (`FR-052`; RFC 016) — begins `FL-06` from wherever a next-step opens it (the
    /// full-queue refusal's own "run `prikk seal`" among them), the same tier-3, fully-confirmed
    /// operation the palette's `op.seal` entry starts. Never a retry of the refusal itself (`NFR-S04`):
    /// this is navigation to a separate operation that happens to resolve the same condition.
    Seal,
}

/// What activating a next-step does. Increment 4's set is **navigational only** (NFR-S04): open a
/// view, re-run a read, or dismiss with a "resolve it yourself, then retry" — never a mutation, never
/// an auto-retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum NextTarget {
    /// Move to a view/overlay.
    OpenView(Target),
    /// Re-run the read that failed (a read, at the user's explicit request — not an auto-retry).
    Refresh,
    /// Close the explanation; the condition is the user's to resolve outside stikk.
    DismissAndResolveExternally,
}

/// **What a background operation is doing** (Handoff D §3.3).
///
/// The program says *running*, or *finished* with whether it went well; the word for each is a
/// claim about what happened, and **both front ends wrote the same three for themselves**. The
/// state is `stikk_app`'s, so the fact comes in as it is held there and the claim is made here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationWord {
    /// prikk has been asked, and has not answered yet.
    Running,
    /// It finished, and prikk answered.
    Done,
    /// It finished, and prikk refused or the seam failed.
    Failed,
}

impl OperationWord {
    /// Which it is: `None` is still running, `Some(ok)` has finished.
    #[must_use]
    pub fn of(finished: Option<bool>) -> Self {
        match finished {
            None => Self::Running,
            Some(true) => Self::Done,
            Some(false) => Self::Failed,
        }
    }
}

/// One actionable next-step in a refusal card (FR-110 ③). `label` is stikk's own text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextStep {
    /// The action's label, in stikk's voice.
    pub label: String,
    /// What it does.
    pub target: NextTarget,
}

/// The content of a refusal overlay (FR-110/TU-08). Everything is stikk-owned or verbatim prikk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalCard {
    /// prikk's own stated reason, verbatim and unedited — never rewritten by a layer above (`ER-02`).
    /// Always prikk's words: a condition stikk itself detects (design-review C1, RFC 013) gets its own
    /// [`Presentation`] variant instead of borrowing this one, so this field's invariant never has to
    /// carry an exception.
    pub verbatim: String,
    /// A plain-language explanation in stikk's voice; `None` degrades to verbatim-only (RR-5).
    pub gloss: Option<String>,
    /// Next-steps that exist, from `(class, operation)`.
    ///
    /// **One exception, since RFC 074 decision 4:** where prikk's own refusal names the seal that
    /// keeps the files a switch, merge or import would overwrite, the card offers that seal. The
    /// branch is read from prikk's exact command clause and validated as a ref name
    /// ([`crate::switch::seal_offer`]); every other next-step is still decided by
    /// `(class, operation)` and never by prikk's words (C-T2b).
    pub next_steps: Vec<NextStep>,
    /// Glossary codes named in the message that resolve to an entry (FR-111 links).
    pub glossary_codes: Vec<String>,
}

/// Where and how an error is presented (design OP-03). The frontend switches on this.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Presentation {
    /// A full refusal overlay (TU-08).
    RefusalOverlay(RefusalCard),
    /// A non-modal banner with an optional jump target (lock-conflict → Lock inspector).
    Banner {
        /// The verbatim conflict message.
        message: String,
        /// Where to jump to act on it (renderer lands with the target's view).
        jump: Option<Target>,
    },
    /// Inline guidance toward a surface (not-ready → Trust &amp; Keys). A **one-line, non-wrapping**
    /// presentation (`shell.rs::render_banner`) — reserved for guidance short enough to fit that shape.
    /// The trust-refusal message shape does not fit it (RFC 016 §9, v2 correction) and routes through
    /// [`Presentation::RefusalOverlay`] instead, below, even though its `StikkError` class stays
    /// `NotReady` (RFC 017 decision 7): the presentation varies with what the content needs to say, the
    /// class does not have to.
    InlineGuidance {
        /// What is missing, in stikk's own short words.
        detail: String,
        /// The surface that resolves it.
        toward: Target,
    },
    /// Routed into a content view, never a popup (integrity-finding → Verify/Doctor).
    RoutedIntoView {
        /// The view to route into.
        target: Target,
        /// The verbatim finding text.
        message: String,
    },
    /// Belongs in the pre-execution confirmation, not after failure (limits).
    InConfirmation {
        /// The verbatim limit message.
        message: String,
    },
    /// A plain statement with the failing detail and, if any, the original cause (environment).
    PlainStatement {
        /// stikk's description of what went wrong.
        detail: String,
        /// The underlying cause's text, if any (NFR-I03).
        original: Option<String>,
    },
    /// A fault screen: repository untouched, session preserved, read-only continuation (ER-04).
    FaultScreen {
        /// The internal invariant that was violated.
        detail: String,
    },
    /// The repository changed between a preview and its confirmation, or between confirmation and
    /// execution (`OPL-02`/`CT-05`; RFC 013 decision 3). **Never [`Presentation::RefusalOverlay`]**:
    /// prikk was never asked, so there is no prikk message to show under a "prikk reported" label
    /// (design-review C1) — every string here is stikk's own, and the renderer must say so.
    Stale {
        /// The operation whose preview no longer matches (stikk's own short name, e.g. `"commit"`).
        operation: String,
        /// Which check found the preview stale (RFC 030 amendment A3). The headline and gloss follow it.
        cause: stikk_model::StaleCause,
        /// stikk's headline, rendered after the operation name — from [`stale_headline`], so every
        /// frontend says the same thing and none keeps its own literal.
        headline: String,
        /// stikk's explanation, in its own voice — never attributed to prikk. From [`stale_gloss`].
        gloss: String,
        /// Next-steps that exist, stikk-authored (`C-T2b`) — today always exactly one: re-preview
        /// (`NFR-S04` forbids any that re-runs the execution).
        next_steps: Vec<NextStep>,
    },
}

/// Map an error to its presentation, given the operation that produced it (design ER-03/OP-03).
#[must_use]
pub fn present(error: &StikkError, op: OperationContext, prikk_minor: Option<u32>) -> Presentation {
    match error {
        StikkError::Refusal { message } => {
            // Envelope-schema skew (RFC 012 F-e) can occur from *any* read — Orient, LoadHistory,
            // LoadChanges, ... — so it is recognized by the message's stable shape and overrides the
            // (class, operation) gloss/next-steps below, rather than being layered onto them the way
            // `.prikkignore`'s next-step (RFC 009 F5) is added unconditionally for one operation only.
            // The next-step's label and target are still entirely stikk-authored (C-T2b) — only the
            // *decision to show this one instead of the generic pair* looks at the message text.
            let is_schema_skew = message.contains(glossary::SCHEMA_SKEW_CODE);
            // The bundle-decode shape (RFC 015 F5) is the same override, kept as a second, distinct
            // flag rather than folded into `is_schema_skew`: the two messages are mutually exclusive
            // in practice, but treating them as one condition would blur two different failure sites
            // (repository-level vs. bundle-decode) the moment one of the two glosses needs to diverge.
            let is_bundle_decode_skew = message.contains(glossary::BUNDLE_DECODE_SKEW_CODE);
            let is_upgrade_skew = is_schema_skew || is_bundle_decode_skew;
            // The full-queue precondition (RFC 017 F4, the live defect this increment fixes): prikk
            // words it as a lock conflict, but nothing is locked and no other writer is active. Before
            // this class was narrowed (RFC 017 decision 4), this message classified as
            // `StikkError::LockConflict` and rendered `FR-106`'s "another writer is active" gloss
            // directly above prikk's own "run `prikk seal`" — a stikk-authored claim contradicting the
            // evidence beside it. It now arrives here as a `Refusal` (narrowed classifier, `classify.rs`)
            // and gets its own honest gloss instead, the same message-shape-recognition pattern as the
            // schema-skew cases above, never a fabricated claim about a writer stikk never saw.
            let is_full_queue = message.contains(glossary::FULL_QUEUE_CODE);
            // A repository path prikk refuses for containing a backslash (RFC 023 F1), captured from
            // the Windows leg of RFC 022's first widened matrix run. The fourth instance of this
            // pattern, and the first whose gloss depends on where stikk is running: the same prikk
            // message has two causes that need opposite responses, and the platform is what separates
            // them (see the two gloss constants). Recognition itself is platform-independent — only the
            // sentence stikk adds differs — and prikk's words are verbatim beside it either way
            // (`ER-02`).
            let is_backslash_path = message.contains(glossary::BACKSLASH_PATH_CODE);
            // **RFC 063 decision 10's three publication sentences** (F8, F9), in the handoff's own
            // order. The first is matched **with its semicolon**: 0.58's stopped-seal sentence
            // opens with the same words and then a colon, and the two need opposite glosses. None
            // of them is a lock, so the classifier is untouched and each arrives here (RFC 017 §3).
            let is_incomplete_publication = message.contains(glossary::INCOMPLETE_PUBLICATION_CODE);
            let is_stopped_seal = message.contains(glossary::STOPPED_SEAL_CODE);
            let is_another_publishing = message.contains(glossary::ANOTHER_COMMAND_PUBLISHING_CODE);
            Presentation::RefusalOverlay(RefusalCard {
                verbatim: message.clone(),
                gloss: if is_schema_skew {
                    Some(SCHEMA_SKEW_GLOSS.to_string())
                } else if is_bundle_decode_skew {
                    Some(BUNDLE_DECODE_SKEW_GLOSS.to_string())
                } else if is_full_queue {
                    Some(FULL_QUEUE_GLOSS.to_string())
                } else if is_backslash_path {
                    Some(
                        backslash_path_advice(cfg!(windows), prikk_minor)
                            .gloss
                            .to_string(),
                    )
                } else if is_incomplete_publication {
                    incomplete_publication_gloss(prikk_minor).map(str::to_string)
                } else if is_stopped_seal {
                    Some(STOPPED_SEAL_GLOSS.to_string())
                } else if is_another_publishing {
                    Some(ANOTHER_COMMAND_PUBLISHING_GLOSS.to_string())
                } else {
                    refusal_gloss(op)
                },
                next_steps: if is_upgrade_skew {
                    vec![NextStep {
                        label: "Upgrade prikk (resolve outside stikk)".to_string(),
                        target: NextTarget::DismissAndResolveExternally,
                    }]
                } else if is_full_queue {
                    // RFC 016 §10 closes this gap: the seal ceremony now exists, and prikk's own words
                    // beside this refusal already say to run it. A navigation to a separate,
                    // fully-confirmed operation — never a retry of this refusal itself (`NFR-S04` is
                    // intact; sealing is its own tier-3 ceremony with its own consent step).
                    vec![
                        NextStep {
                            label: "Seal the active WAL".to_string(),
                            target: NextTarget::OpenView(Target::Seal),
                        },
                        NextStep {
                            label: "Refresh".to_string(),
                            target: NextTarget::Refresh,
                        },
                    ]
                } else if is_backslash_path {
                    // Guidance, not an action, and the same target on both platforms: upgrading prikk
                    // and renaming a file are equally the user's to do outside stikk (`CON-1`). The
                    // label differs because the thing to do differs.
                    vec![NextStep {
                        label: backslash_path_advice(cfg!(windows), prikk_minor)
                            .next_step
                            .to_string(),
                        target: NextTarget::DismissAndResolveExternally,
                    }]
                } else if let Some(reff) = crate::switch::seal_offer(message) {
                    // **prikk named the way out, and it is stikk's own Seal** (RFC 074 decision 4).
                    // Navigation to the ceremony, which restates the ref and takes its own consent
                    // — never a retry of the refused operation itself (`NFR-S04`).
                    let mut steps = vec![NextStep {
                        label: format!("Seal {reff} first, then try again"),
                        target: NextTarget::OpenView(Target::Seal),
                    }];
                    steps.extend(refusal_next_steps(op));
                    steps
                } else {
                    refusal_next_steps(op)
                },
                glossary_codes: glossary::codes_in(message)
                    .into_iter()
                    .map(str::to_string)
                    .collect(),
            })
        }
        StikkError::LockConflict { message } => Presentation::Banner {
            message: message.clone(),
            // A jump to the Lock inspector lands with FR-102; None until then.
            jump: None,
        },
        StikkError::NotReady { detail } => {
            // The trust-refusal shape (RFC 017 F5/F6; RFC 016 §9, corrected in review v2) — matched on
            // the same clauses `classify.rs`'s `is_trust_not_ready` uses, never a new class. **Not**
            // `InlineGuidance`: v1 appended a several-hundred-character gloss to it and
            // `shell.rs::render_banner` is a one-row, non-wrapping banner — the sentence this exists to
            // deliver was off-screen at every realistic terminal width, and the render test that would
            // have caught it never existed (only `app.banner()`, the `String`, was asserted on). This
            // reuses `RefusalOverlay`'s existing wrap-capable, attribution-preserving rendering
            // instead — the same shape `Refusal` already gets, even though the class stays `NotReady`
            // (RFC 017 decision 7): presentation varies with what the content needs to say wrap-wise,
            // not with the class.
            if detail.contains("is not trusted by policy")
                || detail.contains("does not match trusted key")
            {
                return Presentation::RefusalOverlay(RefusalCard {
                    verbatim: detail.clone(),
                    // Admits what stikk cannot do (verify adoption afterwards, on any supported
                    // prikk) — so a user who adopts the key and comes back to an unchanged
                    // `Unknown` badge does not think stikk is broken — and, **below prikk 0.45
                    // only**, says what has to happen, because there prikk's own sentence does
                    // not. The full explanation also lives in `TRUST_REFUSAL_CODE`'s glossary
                    // entry (FR-111), linked below.
                    gloss: Some(trust_gloss(prikk_minor)),
                    // No Trust & Keys view exists to jump to yet (`Target::TrustKeys`'s own doc: the
                    // renderer lands with trust) — a re-check is the one honest, non-mutating action
                    // available today, the same posture the full-queue refusal held before RFC 016
                    // gave it somewhere real to go.
                    next_steps: vec![NextStep {
                        label: "Refresh".to_string(),
                        target: NextTarget::Refresh,
                    }],
                    glossary_codes: glossary::codes_in(detail)
                        .into_iter()
                        .map(str::to_string)
                        .collect(),
                });
            }
            Presentation::InlineGuidance {
                detail: detail.clone(),
                // `NotReady` is overloaded for two unrelated conditions (RFC 012 F-b): absent signing
                // readiness (Trust & Keys is genuinely the fix), and version skew (`changes_view`'s
                // < 0.28 gate, where signing has nothing to do with it). Disambiguated by
                // `OperationContext`, never by the message text (C-T2b) — `LoadChanges` is, today, the
                // only operation that constructs `NotReady` for the version-gate reason; every other
                // `NotReady` still means Trust & Keys.
                toward: match op {
                    OperationContext::LoadChanges => Target::PrikkVersion,
                    _ => Target::TrustKeys,
                },
            }
        }
        StikkError::IntegrityFinding { message } => Presentation::RoutedIntoView {
            target: Target::Verify,
            message: message.clone(),
        },
        StikkError::Limits { message } => Presentation::InConfirmation {
            message: message.clone(),
        },
        StikkError::Environment { detail, source } => Presentation::PlainStatement {
            detail: detail.clone(),
            original: source.as_ref().map(std::string::ToString::to_string),
        },
        StikkError::Internal { detail } => Presentation::FaultScreen {
            detail: detail.clone(),
        },
        StikkError::Stale { operation, cause } => Presentation::Stale {
            operation: operation.clone(),
            cause: *cause,
            headline: stale_headline(*cause).to_string(),
            gloss: stale_gloss(*cause).to_string(),
            // RFC 013 §5 / NFR-S04: the only correct next step re-runs the *preview* (a read), never
            // the execution — `Refresh` already means exactly that everywhere else it is used.
            next_steps: vec![NextStep {
                label: "Preview again".to_string(),
                target: NextTarget::Refresh,
            }],
        },
        StikkError::Declined { detail } => Presentation::InConfirmation {
            message: detail.clone(),
        },
        StikkError::CrossRef { message } => Presentation::RefusalOverlay(RefusalCard {
            // `message` is prikk's own words (RFC 014 F2) — unlike `Stale`, this genuinely satisfies
            // `RefusalCard.verbatim`'s invariant. A fixed override independent of `op` (like the
            // schema-skew shape above): this class only ever comes from a commit, and stikk prevents it
            // client-side (`Orientation::queued_target`) before arming one, so reaching here at all is
            // already the rare race case (RFC 014 decision 2) — the same gloss and next-steps apply
            // regardless of which read happened to be in flight when it hit.
            verbatim: message.clone(),
            gloss: Some(
                "prikk's active queue belongs to a different ref than the one you tried to commit \
                 to. Seal the queue first, or switch focus to the ref it targets."
                    .to_string(),
            ),
            next_steps: vec![
                NextStep {
                    label: "Choose another ref".to_string(),
                    target: NextTarget::OpenView(Target::RefPicker),
                },
                NextStep {
                    label: "Refresh".to_string(),
                    target: NextTarget::Refresh,
                },
            ],
            glossary_codes: Vec::new(),
        }),
        // `StikkError` is `#[non_exhaustive]`: a class added later degrades to an honest plain
        // statement carrying its message, never a panic (RR-5 discipline applied to our own type).
        other => Presentation::PlainStatement {
            detail: other.to_string(),
            original: None,
        },
    }
}

/// The gloss for an envelope-schema-skew refusal (RFC 012 F-e), shown regardless of which operation
/// triggered it. `FR-003` requires stikk to refuse-and-explain version skew rather than let RR-5's safe
/// verbatim-only degradation stand where a better explanation is actually possible.
const SCHEMA_SKEW_GLOSS: &str = "This repository holds content sealed by a newer prikk than the one \
     currently running here. prikk's compatibility guarantee runs one way — a newer prikk can always \
     read what an older one wrote, not the reverse — so an older prikk cannot read this. stikk cannot \
     translate the schema; upgrading the prikk binary this session uses is the only fix.";

/// The gloss for a bundle-decode-skew refusal (RFC 015 F5) — the same one-way compatibility story as
/// [`SCHEMA_SKEW_GLOSS`], but a bundle fails earlier, while decoding its own canonical form, before any
/// repository is opened.
const BUNDLE_DECODE_SKEW_GLOSS: &str = "This bundle was written by a newer prikk than the one \
     currently running here. prikk's compatibility guarantee runs one way — a newer prikk can always \
     read what an older one wrote, not the reverse — so an older prikk cannot decode this bundle. stikk \
     cannot translate the schema; upgrading the prikk binary this session uses is the only fix.";

/// The gloss for the full-queue precondition (RFC 017 F4). Deliberately does **not** name "another
/// writer" — that claim is exactly what this gloss replaces, since nothing is locked and nobody else is
/// active; prikk's own words beside this gloss already say what to do.
const FULL_QUEUE_GLOSS: &str = "Nothing is locked and no other writer is involved: the active queue \
     already holds as many patches as it is configured to allow. Seal the queue before trying again.";

/// Whether stikk still has anything to add to prikk's generic incomplete-publication refusal, and
/// what (RFC 074 decision 3).
///
/// **`None` from 0.59**, because there prikk's own sentence names the command. The gloss existed to
/// send a reader to Verify, and 0.59's sentence for the one state that still prints this text says
/// exactly that itself:
///
/// ```text
/// 0.58  repository mutation is blocked by incomplete ref publication; run verify/doctor and use signer-backed seal retry
/// 0.59  repository mutation is blocked by incomplete ref publication; run `prikk verify`, which names the way out of this state
/// ```
///
/// (prikk's `refs.rs`, at each tag. 0.59 split the other states onto a **colon** — *"…incomplete ref
/// publication: the ref pointer index has a damaged record; run …"* — which this code never matched
/// and does not start matching: each of those names its own command, and prikk's words stand alone.)
/// Keeping the gloss at 0.59 would paraphrase a sentence that already says what to do, which is what
/// `ER-02` forbids.
///
/// **Below 0.59 it stays**, because there prikk's sentence names no command: *"signer-backed seal
/// retry"* is not one, which is the gap RFC 063 F9 found and this gloss was written for.
fn incomplete_publication_gloss(prikk_minor: Option<u32>) -> Option<&'static str> {
    /// The first prikk whose generic incomplete-publication sentence names the command that
    /// resolves the state (prikk 0.59.0's `### Output changes`; RFC 074 F3).
    const NAMES_ITS_WAY_OUT_FROM: u32 = 59;

    match prikk_minor {
        Some(minor) if minor >= NAMES_ITS_WAY_OUT_FROM => None,
        // An unknown version keeps the gloss. It is additive and never contradicts prikk: on 0.59 a
        // reader would see "open Verify" beside prikk's own "run `prikk verify`", which is a
        // repetition; dropping it on an unknown version would instead leave a 0.58 reader with the
        // sentence that names no command at all, which is the worse of the two.
        _ => Some(INCOMPLETE_PUBLICATION_GLOSS),
    }
}

/// **The gloss on prikk's trust refusal, banded where prikk's own sentence changed** (RFC 076
/// decision 6, amended at Handoff A's review; RFC 074 decision 3's rule).
///
/// The rule is that stikk does not repeat a step prikk's own sentence names. prikk's
/// *"not trusted by policy"* refusal has named the command **since 0.45** — measured from its
/// source at eight tags (`trust-sentences.txt`), and not at 0.60, which is where this handoff
/// first looked:
///
/// ```text
/// 0.28, 0.33  maintainer signer key id <id> is not trusted by policy
/// 0.45 … 0.59 …; run `prikk trust maintainer add` for it, or export a key id this repository already trusts
/// 0.60        … already trusts (adopted here: <ids>)
/// ```
///
/// So **the half that names the command is shown below 0.45 and nowhere above it**, and **the
/// half only stikk can say is shown at every version**: prikk cannot tell a reader that stikk is
/// unable to verify adoption afterwards, and a reader who adopts the key and comes back to an
/// unchanged `Unknown` badge needs to be told it is not a failure.
///
/// **An unknown version keeps both halves**, for `incomplete_publication_gloss`'s reason: the
/// cost of repeating prikk at 0.45 and above is a duplicated sentence, and the cost of dropping
/// it below 0.45 is a reader with no step at all.
fn trust_gloss(prikk_minor: Option<u32>) -> String {
    /// The first prikk whose *"not trusted by policy"* refusal names the command that resolves
    /// the state (prikk 0.45.0's `prikk-store/src/trust.rs`).
    const NAMES_THE_STEP_FROM: u32 = 45;

    let mine = "stikk cannot verify adoption afterwards on any supported prikk: the badge may \
                still read \"adoption unknown\" once the key genuinely is trusted.";
    match prikk_minor {
        Some(minor) if minor >= NAMES_THE_STEP_FROM => mine.to_string(),
        _ => format!(
            "The MAINTAINER key named above must be adopted in this repository's trust policy, \
             which is done outside stikk (`prikk trust maintainer add`) — and from then on this \
             repository accepts what that key signs, its changes to branches included. {mine}"
        ),
    }
}

/// The gloss for prikk's **generic** incomplete-publication refusal (RFC 063 decision 10, F9), shown
/// below prikk 0.59 only — see [`incomplete_publication_gloss`].
///
/// prikk asks outright that this not be shown as damage: it can reach a healthy repository while
/// another command publishes a tag (its letter 031 §4). It can also come from a publication that
/// stopped part-way — so the gloss claims neither cause, and sends a reader who keeps meeting it to
/// the one surface that tells them apart.
const INCOMPLETE_PUBLICATION_GLOSS: &str = "This can happen while another prikk command is publishing, and it is not damage. Try again. If \
     it keeps happening, open Verify.";

/// The gloss for prikk's **stopped-seal** refusal (RFC 063 decision 10, F8).
///
/// Two sentences, because there is nothing else to say: the block is already in the history, and
/// stikk's own Seal is the route prikk names.
const STOPPED_SEAL_GLOSS: &str = "A seal was interrupted after it published. Seal finishes it.";

/// The gloss for prikk's in-flight publication refusal (RFC 063 decision 10, F9).
const ANOTHER_COMMAND_PUBLISHING_GLOSS: &str = "Another prikk command is publishing right now. Nothing was changed. Try again when it \
     finishes.";

/// The gloss for prikk's backslash-path refusal **on Windows** (RFC 023 F1).
///
/// The whole reason this gloss exists is that prikk's message is true and reads like an accusation: a
/// Windows user on prikk 0.28 — a **supported** configuration — commits an ordinary project with a
/// subdirectory in it and is told about a backslash they never typed. prikk built that path itself.
///
/// **It does not claim the commit is impossible**, because it is not: only paths inside a subdirectory
/// are affected, and a top-level file commits normally at 0.28 on Windows. RFC 022's suite skips
/// exactly that half of one test for the same reason, and a gloss that overstated the limitation would
/// be the same wrong-picture failure pointing the other way.
///
/// It names **0.28** and **0.29** rather than saying "an old prikk", so a reader on 0.29 or newer can
/// see immediately that this sentence is not about them — which matters, because on that prikk the
/// message can only mean the other thing.
const BACKSLASH_PATH_WINDOWS_GLOSS: &str = "This prikk builds repository paths with Windows' own \
     separator during a commit and then refuses its own output, so you may have typed no backslash \
     at all and nothing be wrong with your file names. prikk fixed that in 0.29.0 — upgrading the \
     prikk binary this session uses is the fix. Only files inside a subdirectory are affected; a \
     file at the top level of the worktree commits normally. The other possibility is that a file \
     in the worktree really does have a backslash in its name, which no prikk accepts.";

/// The same, for Windows on a prikk whose version stikk could not read.
///
/// **The only difference is the hedge**, and it is present here for the one reason F7 accepts: stikk
/// genuinely does not know. Where it does know (the constant above, shown only below 0.29) it asserts,
/// because hedging about a fact stikk holds is the defect this increment closes.
const BACKSLASH_PATH_WINDOWS_UNKNOWN_VERSION_GLOSS: &str = "If this repository is on prikk 0.28, you \
     may have typed no backslash at all: that version builds repository paths with Windows' own \
     separator during a commit and then refuses its own output, and prikk fixed it in 0.29.0. Only \
     files inside a subdirectory are affected. Otherwise a file in the worktree really does have a \
     backslash in its name, which no prikk accepts.";

/// The gloss for prikk's backslash-path refusal **anywhere but Windows** (RFC 023 F1).
///
/// prikk 0.28's defect is Windows-only — it is the platform path separator leaking into a repository
/// path — so off Windows this message has exactly one cause: a file whose *name* contains a backslash,
/// which is legal on Unix filesystems and not legal as a prikk repository path. Telling that user to
/// upgrade prikk would be a stikk-authored claim contradicting the evidence beside it, which is the
/// failure RFC 017 F4 fixed; this gloss says the true thing for where it is running instead.
const BACKSLASH_PATH_UNIX_GLOSS: &str = "A file in the worktree has a backslash in its name. prikk \
     stores repository paths with forward slashes on every platform and refuses any path containing a \
     backslash, so this file cannot be committed under that name. Rename it outside stikk — stikk \
     never edits a repository file (`CON-1`) — then retry.";

/// What stikk adds to prikk's backslash refusal: the gloss, and the one next-step's label.
pub(crate) struct BackslashAdvice {
    pub(crate) gloss: &'static str,
    pub(crate) next_step: &'static str,
}

/// Which backslash gloss applies, given where stikk is running **and which prikk it is talking to**.
///
/// # The narrowing, and its limit
///
/// prikk's `backslashes are not allowed in repository paths` is its **generic** path validator,
/// byte-identical from 0.28 through 0.41 (RFC 023 F1, re-verified at three tags). Two different
/// situations reach it:
///
/// 1. **prikk 0.28 on Windows** built the path itself, with the platform separator, and then refused
///    its own output. The user typed no backslash; the fix is a prikk upgrade.
/// 2. **Anywhere else**, a worktree file really does have a backslash in its name; the fix is to
///    rename it.
///
/// The gloss used to explain **both** to every reader and let them work out which was theirs — using
/// facts stikk holds. It holds the platform at compile time and the prikk version from the handshake,
/// so:
///
/// | platform | prikk | shown |
/// |---|---|---|
/// | not Windows | any | (2) only — (1) is a separator defect and cannot happen where the separator is `/` |
/// | Windows | ≥ 0.29 | (2) only — prikk fixed (1) in 0.29.0 |
/// | Windows | 0.28, or unknown | **both**, in that order |
///
/// **`None` shows both**, deliberately: an unknown version cannot exclude 0.28, and a reader who is
/// on 0.29 can see the first half names a version that is not theirs. Guessing the other way would
/// hide the explanation from exactly the user it was written for.
///
/// **It is not narrowed to a single verdict**, and that is the point RFC 023 F1 paid for: a lone
/// *"prikk 0.28 built this path, upgrade"* would contradict the evidence in front of a Linux user
/// whose file genuinely is named `foo\bar`.
pub(crate) fn backslash_path_advice(windows: bool, prikk_minor: Option<u32>) -> BackslashAdvice {
    /// The first prikk that builds repository paths with a separator-safe converter on every
    /// platform (prikk's own RFC 124 follow-up).
    const SEPARATOR_FIXED_IN: u32 = 29;

    match prikk_minor {
        // Known, and below the fix: assert it. stikk holds the version, so "if this repository is on
        // prikk 0.28" in front of a user who *is* on 0.28 is the hedge F7 names.
        Some(minor) if windows && minor < SEPARATOR_FIXED_IN => {
            return BackslashAdvice {
                gloss: BACKSLASH_PATH_WINDOWS_GLOSS,
                next_step: "Upgrade prikk to 0.29 or newer (resolve outside stikk)",
            };
        }
        // Unknown, on Windows: 0.28 cannot be excluded, so both stay — hedged, because here the
        // hedge is true.
        None if windows => {
            return BackslashAdvice {
                gloss: BACKSLASH_PATH_WINDOWS_UNKNOWN_VERSION_GLOSS,
                next_step: "Upgrade prikk to 0.29 or newer (resolve outside stikk)",
            };
        }
        _ => {}
    }
    {
        BackslashAdvice {
            gloss: BACKSLASH_PATH_UNIX_GLOSS,
            next_step: "Rename the offending path (resolve outside stikk)",
        }
    }
}

/// The plain-language gloss for a refusal, chosen by the surface it came from. Additive to prikk's
/// message, never a replacement (ER-02). `None` where stikk has nothing honest to add (verbatim-only).
fn refusal_gloss(op: OperationContext) -> Option<String> {
    let text = match op {
        OperationContext::LoadHistory => {
            "prikk declined to read this ref's history. The ref may not exist, or its name may be \
             mistyped. stikk cannot override prikk's decision."
        }
        OperationContext::ListRefs => {
            "prikk declined to list refs for this repository. stikk shows prikk's reason above."
        }
        OperationContext::LoadQueue => {
            "prikk declined to report the queue for this repository. stikk shows prikk's reason above."
        }
        OperationContext::LoadPatch => {
            "prikk declined to show this patch. A patch sealed since the list was read is still in \
             history, under the block that sealed it; stikk shows prikk's reason above."
        }
        // **Its own sentence, not Patch detail's.** A comparison can be refused for reasons a
        // patch read never has — a ref that has gone, or a live `prikk mv` that `commit` would
        // refuse, which makes the worktree side unauthorable (RFC 038 decision 6).
        OperationContext::Compare => {
            "prikk declined to compare these two points. stikk computes no comparison of its own; \
             it shows prikk's reason above."
        }
        // **Its own sentence.** A plan is refused for reasons no other read has -- a baseline
        // that is not an ancestor of both tips, or a block no longer in the repository (F2) --
        // and the reader needs to know the refusal cost them nothing.
        OperationContext::MergePlan => {
            "prikk declined to plan this merge. Nothing was merged and nothing was written; \
             stikk shows prikk's reason above."
        }
        // **Its own sentence.** The failure here is about a *file*, not the repository, which
        // is the distinction a reader needs before they go looking for damage they do not have.
        OperationContext::Bundle => {
            "stikk could not read this bundle. **Nothing was imported and nothing was written** — \
             opening a bundle only reads it. stikk shows prikk's reason above."
        }
        // **Decision 5's heading.** prikk's own refusal is shown above it, verbatim.
        OperationContext::Trust => {
            "prikk refused to adopt this key. **Nothing was adopted and nothing was removed**; \
             stikk shows prikk's reason above, and matches on none of it."
        }
        OperationContext::Verify => {
            "prikk declined to verify this repository. **This is not a verdict on the repository** \
             — prikk reports damage with a complete report, not a refusal; something stopped it \
             running at all. stikk shows prikk's reason above."
        }
        OperationContext::LoadBlockState => {
            "prikk declined to replay this ref's state. stikk shows prikk's reason above."
        }
        OperationContext::LoadChanges => {
            "prikk declined to report worktree changes for this ref. stikk shows prikk's reason above."
        }
        OperationContext::Orient => {
            "prikk declined to open this repository. Its message above is the authoritative reason."
        }
        OperationContext::Commit => {
            "prikk declined this commit. stikk shows prikk's reason above; the usual preconditions \
             (a matching queue target, a non-empty worktree) were already checked before this was \
             attempted."
        }
        OperationContext::Other => return None,
    };
    Some(text.to_string())
}

/// Next-steps for a refusal, from the operation context. Navigational only (NFR-S04); never derived
/// from the message text (C-T2b).
fn refusal_next_steps(op: OperationContext) -> Vec<NextStep> {
    match op {
        OperationContext::LoadHistory | OperationContext::LoadBlockState => vec![
            NextStep {
                label: "Choose another ref".to_string(),
                target: NextTarget::OpenView(Target::RefPicker),
            },
            NextStep {
                label: "Refresh".to_string(),
                target: NextTarget::Refresh,
            },
        ],
        OperationContext::LoadChanges => vec![
            NextStep {
                label: "Choose another ref".to_string(),
                target: NextTarget::OpenView(Target::RefPicker),
            },
            NextStep {
                label: "Refresh".to_string(),
                target: NextTarget::Refresh,
            },
            // RFC 009 F5: a malformed `.prikkignore` is one cause of a Changes refusal that neither of
            // the above resolves. This is offered unconditionally for every LoadChanges refusal — never
            // derived from prikk's message text (C-T2b) — and is guidance, not an action: stikk must
            // not edit a repository file (CON-1, INV-1).
            NextStep {
                label: "Check `.prikkignore` for a malformed rule (edit it outside stikk)"
                    .to_string(),
                target: NextTarget::DismissAndResolveExternally,
            },
        ],
        OperationContext::ListRefs
        | OperationContext::LoadQueue
        | OperationContext::LoadPatch
        | OperationContext::Compare
        | OperationContext::MergePlan
        | OperationContext::Bundle
        | OperationContext::Trust
        | OperationContext::Verify
        | OperationContext::Orient => {
            vec![NextStep {
                label: "Refresh".to_string(),
                target: NextTarget::Refresh,
            }]
        }
        OperationContext::Commit => vec![
            NextStep {
                label: "Back to Changes".to_string(),
                target: NextTarget::OpenView(Target::Changes),
            },
            NextStep {
                label: "Refresh".to_string(),
                target: NextTarget::Refresh,
            },
        ],
        OperationContext::Other => vec![NextStep {
            label: "Dismiss".to_string(),
            target: NextTarget::DismissAndResolveExternally,
        }],
    }
}

/// The stale headline, rendered after the bold operation name (RFC 030 amendment A3).
///
/// **The words differ by cause because the facts do** (`C-T2b`): a worktree change is not a repository
/// change, and the old single wording — *"the repository changed … Another writer moved something in this
/// repository"* — was not true of one.
#[must_use]
pub fn stale_headline(cause: stikk_model::StaleCause) -> &'static str {
    match cause {
        stikk_model::StaleCause::Repository => {
            ": the repository changed since this was last previewed."
        }
        stikk_model::StaleCause::Worktree => {
            ": the worktree changed since this was last previewed."
        }
        // **RFC 086 decision 6, third amendment**, word for word as the decision gives it.
        stikk_model::StaleCause::Trust => {
            ": the trusted keys changed since this was last previewed."
        }
    }
}

/// The stale gloss, stikk's own explanation (RFC 030 amendment A3). It names what the check that failed
/// actually compares, and no writer: the change is most often the user's own.
#[must_use]
pub fn stale_gloss(cause: stikk_model::StaleCause) -> &'static str {
    match cause {
        stikk_model::StaleCause::Repository => {
            "Something in this repository changed between your preview and now: a branch or a tag, the \
             queue, or, on prikk 0.42 and later, prikk's current branch. This is not a retry: previewing \
             again re-reads the repository's current state, which is the only safe way forward."
        }
        stikk_model::StaleCause::Worktree => {
            "What prikk reports about the worktree no longer matches what this preview listed: a path \
             was added or removed, a path's status or prikk's verdict on it changed, or its rename \
             declarations changed. Nothing was committed. Previewing again shows what a commit would \
             author now, which is the only safe way forward."
        }
        stikk_model::StaleCause::Trust => {
            "The keys this repository trusts aren't the ones this preview listed: a key was adopted, \
             removed or retired since. Nothing was written. Previewing again shows what this change \
             would do now, which is the only safe way forward."
        }
    }
}

#[cfg(test)]
mod tests;
