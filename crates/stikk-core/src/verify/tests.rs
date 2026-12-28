//! Tests for the Verify view-model (RFC 040).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use stikk_prikk::{
    ActiveSessions, FailedCondition, NullBackend, StageStatus, Verdict, Verification, VerifyStage,
};

use super::*;
use crate::flatten;

fn stage(name: &str, status: StageStatus) -> VerifyStage {
    VerifyStage {
        stage: name.to_string(),
        status,
    }
}

fn report(ok: bool, conditions: Vec<(&str, &str)>, stages: Vec<VerifyStage>) -> Verification {
    Verification {
        verdict: Verdict {
            ok,
            failed_conditions: conditions
                .into_iter()
                .map(|(id, message)| FailedCondition {
                    id: id.to_string(),
                    message: message.to_string(),
                })
                .collect(),
        },
        active_sessions: Some(ActiveSessions {
            count: 1,
            verified_count: 1,
        }),
        stages,
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: Vec::new(),
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: r#"{"schema_version": "verify-report-v1"}"#.to_string(),
    }
}

#[test]
fn a_sound_report_says_so_in_stikks_own_words() {
    let view = checked(report(
        true,
        Vec::new(),
        vec![stage("objects", StageStatus::Evaluated)],
    ));
    assert_eq!(view.verdict(), "prikk reports this repository sound");
    assert!(view.conditions.is_empty());
}

#[test]
fn the_verdict_counts_prikks_own_conditions() {
    // One and several. The count comes from the list beneath it, so the two cannot drift.
    let one = checked(report(
        false,
        vec![("item-failure", "see item outcomes above")],
        Vec::new(),
    ));
    assert_eq!(one.verdict(), "prikk reports 1 problem(s)");

    let several = checked(report(
        false,
        vec![
            ("item-failure", "see item outcomes above"),
            ("commit-witness-integrity", "disagrees with the WAL"),
            ("another", "a third"),
        ],
        Vec::new(),
    ));
    assert_eq!(several.verdict(), "prikk reports 3 problem(s)");
    assert_eq!(several.conditions.len(), 3);
}

#[test]
fn a_conditions_id_is_a_name_and_its_message_is_prikks_prose() {
    let view = checked(report(
        false,
        vec![("item-failure", "see item outcomes above")],
        Vec::new(),
    ));
    let pieces = view.conditions[0].row();
    assert_eq!(pieces[0], Piece::name("item-failure"));
    // prikk's sentence arrives verbatim, as its own piece — never folded into the id's.
    assert!(
        pieces
            .iter()
            .any(|p| *p == Piece::said("see item outcomes above")),
        "{pieces:?}"
    );
    assert_eq!(flatten(&pieces), "item-failure  see item outcomes above");
}

#[test]
fn the_standing_sentence_names_the_terminal_and_is_true_either_way() {
    // **Always shown** (decision 3). It is a property of prikk's JSON, not of the verdict, and a
    // sentence that appeared only on failure would read as part of the failure.
    assert!(JSON_OMITS.contains("does not list which objects or refs failed"));
    assert!(JSON_OMITS.contains("count unverifiable signatures"));
    // It names where "above" actually is, which is what makes repeating prikk's pointer honest.
    assert!(JSON_OMITS.contains("Run `prikk verify` in a terminal"));
    // One sentence per claim, and nothing promising stikk will show them later.
    assert!(!JSON_OMITS.contains("yet"), "{JSON_OMITS}");
    assert!(!JSON_OMITS.contains("not yet"), "{JSON_OMITS}");
}

#[test]
fn every_status_prikk_can_report_keeps_its_own_word_and_its_own_field() {
    let view = checked(report(
        false,
        vec![("item-failure", "x")],
        vec![
            stage("objects", StageStatus::Evaluated),
            stage(
                "refs",
                StageStatus::Failed {
                    message: "a ref file did not validate".to_string(),
                },
            ),
            stage(
                "wal-replay",
                StageStatus::NotEvaluated {
                    blocked_by: "refs".to_string(),
                },
            ),
            stage(
                "commit-index",
                StageStatus::Halted {
                    after: "wal-replay".to_string(),
                },
            ),
            stage("brand-new", StageStatus::Other("skipped".to_string())),
        ],
    ));

    let rows: Vec<(&str, &str, Option<&str>)> = view
        .stages
        .iter()
        .map(|s| (s.stage.as_str(), s.status.as_str(), s.detail.as_deref()))
        .collect();
    assert_eq!(
        rows,
        vec![
            ("objects", "evaluated", None),
            ("refs", "failed", Some("a ref file did not validate")),
            ("wal-replay", "not_evaluated", Some("blocked by refs")),
            ("commit-index", "halted", Some("after wal-replay")),
            // **An unmeasured status keeps prikk's word**, and claims no field stikk cannot see.
            ("brand-new", "skipped", None),
        ]
    );
    assert!(view.stages[0].is_evaluated());
    assert!(!view.stages[4].is_evaluated());
}

#[test]
fn a_stage_row_renders_its_name_as_a_name() {
    let view = checked(report(
        true,
        Vec::new(),
        vec![stage(
            "wal-replay",
            StageStatus::NotEvaluated {
                blocked_by: "refs".to_string(),
            },
        )],
    ));
    let pieces = view.stages[0].row();
    assert_eq!(pieces[0], Piece::name("wal-replay"));
    assert_eq!(
        flatten(&pieces),
        "wal-replay  not_evaluated  \u{2014}  blocked by refs"
    );
}

#[test]
fn session_coverage_is_prikks_two_numbers_and_silence_when_it_reported_none() {
    let mut r = report(true, Vec::new(), Vec::new());
    r.active_sessions = Some(ActiveSessions {
        count: 3,
        verified_count: 1,
    });
    assert_eq!(
        checked(r).sessions_sentence().as_deref(),
        Some("prikk verified 1 of 3 active session(s)")
    );

    // **Not reported is silence, never `0 of 0`** (`C-T2c'`), which would claim prikk found no
    // sessions at all.
    let mut none = report(true, Vec::new(), Vec::new());
    none.active_sessions = None;
    assert_eq!(checked(none).sessions_sentence(), None);
}

#[test]
fn the_raw_view_is_bounded_by_the_shared_helper() {
    let mut r = report(true, Vec::new(), Vec::new());
    r.raw = "x".repeat(crate::CONTENT_DISPLAY_BYTES + 500);
    let view = checked(r);
    let last = view.raw.last().expect("the raw view has rows");
    assert!(last.contains("more bytes not shown"), "{last}");
}

#[test]
fn below_the_band_stikk_says_it_did_not_check_rather_than_sound() {
    // **The mistake this guards is the mirror of RFC 040 F2's**: never say *refused* when prikk
    // reports damage, and never say *sound* when stikk never asked.
    let backend = NullBackend::supported().with_version(0, 38, 0);
    let view =
        verify(&backend, std::path::Path::new("/repo")).expect("below the band is not an error");
    assert_eq!(view, VerifyView::Unreported(38));
    assert!(view.checked().is_none());
    let reason = view.unreported_reason().expect("a reason in stikk's voice");
    assert!(reason.contains("from prikk 0.39 on"), "{reason}");
    assert!(reason.contains("this is 0.38"), "{reason}");
    // It never reads as a verdict.
    assert!(!reason.contains("sound"), "{reason}");
}

#[test]
fn a_report_above_the_band_arrives_through_the_seam() {
    let backend = NullBackend::supported()
        .with_version(0, 51, 0)
        .with_verification(report(
            false,
            vec![("item-failure", "see item outcomes above")],
            vec![stage("objects", StageStatus::Evaluated)],
        ));
    let view = verify(&backend, std::path::Path::new("/repo")).expect("a report reads");
    let checked = view.checked().expect("a verdict");
    assert_eq!(checked.verdict(), "prikk reports 1 problem(s)");
}

#[test]
fn a_refusal_is_propagated_rather_than_carried() {
    // A Verify screen *is* the report, so there is nothing left to show beside the failure. This
    // is the exit-1-WITHOUT-a-report case; the seam already decided it was a refusal.
    let backend = NullBackend::supported()
        .with_version(0, 51, 0)
        .with_verify_refusal("error: no prikk repository here");
    let err = verify(&backend, std::path::Path::new("/repo")).expect_err("a refusal propagates");
    assert!(
        err.to_string().contains("no prikk repository here"),
        "{err}"
    );
}

// ---------------------------------------------------------------------------------------------
// What the condition list says, and what the reader is looking at (Handoff C §3, B1 and B2)
// ---------------------------------------------------------------------------------------------

/// **No failing condition is a claim**, not an empty list — silence under a verdict can read as
/// *nothing was checked*.
#[test]
fn a_run_with_nothing_failing_claims_so() {
    let checked = Checked {
        ok: true,
        conditions: Vec::new(),
        stages: Vec::new(),
        sessions: None,
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: stikk_prikk::TempFiles::default(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        trust_issues: Vec::new(),
        raw: Vec::new(),
    };
    assert_eq!(checked.condition_claim(), Conditions::NoneFailed);
}

/// A run with failing conditions carries their count, which cannot drift from what is listed.
#[test]
fn a_run_with_conditions_claims_their_count() {
    let checked = Checked {
        ok: false,
        conditions: vec![
            ConditionRow {
                id: "item-failure".to_string(),
                message: "see item outcomes above".to_string(),
            },
            ConditionRow {
                id: "wal-torn".to_string(),
                message: "the active WAL has a torn tail".to_string(),
            },
        ],
        stages: Vec::new(),
        sessions: None,
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: stikk_prikk::TempFiles::default(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        trust_issues: Vec::new(),
        raw: Vec::new(),
    };
    assert_eq!(checked.condition_claim(), Conditions::Failed(2));
    assert!(
        checked.verdict().contains('2'),
        "and the verdict counts the same conditions"
    );
}

/// **A run in flight means the verdict on screen is the previous one**, which is a claim about
/// what the reader is looking at rather than about the repository.
#[test]
fn a_run_in_flight_is_showing_the_previous_verdict() {
    assert_eq!(Showing::of(true), Showing::ThePreviousVerdict);
    assert_eq!(Showing::of(false), Showing::ThisRun);
    assert_ne!(Showing::of(true), Showing::of(false));
}

/// **RFC 076 decision 3: what prikk attached to the verdict, every variant.**
///
/// prikk 0.60 stopped failing a verdict over received history signed by a key this repository has
/// not adopted. The claim is decided here so both front ends word the same one; this drives all
/// four of it.
#[test]
fn what_prikk_attached_to_the_verdict_is_one_of_four_claims() {
    let received = |n: usize| {
        (0..n)
            .map(|i| ReceivedRow {
                message: format!("received history signed by key-{i}, which this repository has not adopted, is not verified"),
                key_id: format!("key-{i}"),
            })
            .collect::<Vec<_>>()
    };
    let publications = |n: usize| {
        (0..n)
            .map(|i| PublicationRow {
                message: format!("publication of heads/{i} is still in flight"),
                reff: Some(format!("heads/{i}")),
            })
            .collect::<Vec<_>>()
    };
    let checked = |r: Vec<ReceivedRow>, p: Vec<PublicationRow>| Checked {
        ok: true,
        conditions: Vec::new(),
        stages: Vec::new(),
        sessions: None,
        received: r,
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: p,
        temps: stikk_prikk::TempFiles::default(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        trust_issues: Vec::new(),
        raw: Vec::new(),
    };

    assert_eq!(
        checked(Vec::new(), Vec::new()).attached(),
        Attached::Nothing,
        "a verdict with nothing attached to it"
    );
    assert_eq!(
        checked(received(2), Vec::new()).attached(),
        Attached::ReceivedHistory(2)
    );
    assert_eq!(
        checked(Vec::new(), publications(1)).attached(),
        Attached::Publications(1)
    );
    assert_eq!(
        checked(received(3), publications(2)).attached(),
        Attached::Both(3, 2),
        "both, each with its own count"
    );
}

/// **RFC 077 §4 (F-A): prikk's publication-trust findings reach the view, whole.**
///
/// prikk's own condition for them says *"repository has publication-trust issues"* and nothing
/// else, so a view built from the verdict and the conditions alone told a reader that their
/// repository failed and not what failed. The rows carry prikk's code, prikk's sentence, and what
/// prikk named the finding about.
#[test]
fn prikks_publication_trust_findings_reach_the_view() {
    let report = Verification {
        verdict: Verdict {
            ok: false,
            failed_conditions: vec![FailedCondition {
                id: "publication-trust".to_string(),
                message: "repository has publication-trust issues".to_string(),
            }],
        },
        active_sessions: None,
        stages: Vec::new(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: vec![
            stikk_prikk::PublicationTrustIssue {
                code: "PRIKK-TRUST-CHAIN-BROKEN".to_string(),
                message: "the trust chain is damaged".to_string(),
                object_id: None,
                object_type: None,
                key_id: None,
            },
            stikk_prikk::PublicationTrustIssue {
                code: "PRIKK-TRUST-SIGNED-AFTER-RETIREMENT".to_string(),
                message: "a block was signed after its signer was retired".to_string(),
                object_id: Some("a".repeat(64)),
                object_type: Some("block".to_string()),
                key_id: Some("ed25519-0f1e2d3c4b5a6978".to_string()),
            },
        ],
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: "{}".to_string(),
    };
    let checked = checked(report);
    assert_eq!(checked.trust_issues.len(), 2, "both, in prikk's order");
    assert_eq!(checked.trust_issues[0].code, "PRIKK-TRUST-CHAIN-BROKEN");
    assert_eq!(
        checked.trust_issues[0].message,
        "the trust chain is damaged"
    );
    assert_eq!(
        checked.trust_issues[0].object_id, None,
        "a repository-wide finding is about no one object"
    );
    assert_eq!(
        checked.trust_issues[1].key_id.as_deref(),
        Some("ed25519-0f1e2d3c4b5a6978"),
        "and a per-object one keeps what prikk named"
    );
    // The condition is still what it was: these rows are its detail, not a second finding.
    assert_eq!(checked.condition_claim(), Conditions::Failed(1));
}

/// **RFC 077 decision 3: the temporary files prikk warned about, every variant.**
///
/// A claim of its own, beside RFC 076's: `Attached`'s four variants are already two counts, and a
/// third would make eight. This drives all four of this one.
#[test]
fn the_temporary_files_prikk_warned_about_are_one_of_four_claims() {
    let stale = |n: usize| {
        (0..n)
            .map(|i| stikk_prikk::StaleTemp {
                path: format!(".prikk/cache/c.v1.tmp.99999{i}.b4d031bf6b03caa6.0d0d"),
                pid: 999_990 + u64::try_from(i).expect("a small count"),
            })
            .collect::<Vec<_>>()
    };
    let cannot = |n: usize| {
        (0..n)
            .map(|i| stikk_prikk::UnjudgeableTemp {
                path: format!(".prikk/containers/i.container.tmp.42424{i}.beef"),
                pid: 424_240 + u64::try_from(i).expect("a small count"),
                reason: stikk_prikk::UnjudgeableReason::OldStyleName,
            })
            .collect::<Vec<_>>()
    };
    let checked = |s: Vec<stikk_prikk::StaleTemp>, c: Vec<stikk_prikk::UnjudgeableTemp>| Checked {
        ok: true,
        conditions: Vec::new(),
        stages: Vec::new(),
        sessions: None,
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: stikk_prikk::TempFiles {
            stale: s,
            unjudgeable: c,
        },
        trust_issues: Vec::new(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        raw: Vec::new(),
    };

    assert_eq!(
        checked(Vec::new(), Vec::new()).temps_found(),
        TempsFound::Nothing,
        "prikk warned about none"
    );
    assert_eq!(
        checked(stale(2), Vec::new()).temps_found(),
        TempsFound::Stale(2)
    );
    assert_eq!(
        checked(Vec::new(), cannot(1)).temps_found(),
        TempsFound::CannotJudge(1)
    );
    assert_eq!(
        checked(stale(1), cannot(2)).temps_found(),
        TempsFound::Both(1, 2),
        "both, each with its own count -- as prikk 0.62.0 reported for the planted three"
    );
}

/// **The two claims are independent, and a sound verdict does not silence this one** (RFC 077
/// decision 3): prikk leaves the verdict sound over these warnings, which is the whole reason
/// stikk has to say them -- and it reports them beside a failed verdict too, where hiding them
/// would be the same defect in the other direction.
#[test]
fn the_temporary_files_are_claimed_beside_the_verdict_whichever_way_it_went() {
    let temps = stikk_prikk::TempFiles {
        stale: vec![stikk_prikk::StaleTemp {
            path: ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.0d0d".to_string(),
            pid: 999_999,
        }],
        unjudgeable: Vec::new(),
    };
    let sound = Checked {
        ok: true,
        conditions: Vec::new(),
        stages: Vec::new(),
        sessions: None,
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: temps.clone(),
        warnings: stikk_prikk::WarningCounts::not_reported(),
        trust_issues: Vec::new(),
        raw: Vec::new(),
    };
    assert_eq!(sound.condition_claim(), Conditions::NoneFailed);
    assert_eq!(
        sound.temps_found(),
        TempsFound::Stale(1),
        "**B1's sentence stays true, and is never shown alone over such warnings**"
    );
    let failed = Checked {
        ok: false,
        conditions: vec![ConditionRow {
            id: "item-failure".to_string(),
            message: "see item outcomes above".to_string(),
        }],
        temps,
        ..sound
    };
    assert_eq!(failed.temps_found(), TempsFound::Stale(1));
    assert_eq!(failed.condition_claim(), Conditions::Failed(1));
}

/// **prikk's way out is named, and never run.** The two constants are prikk's own command, and
/// the planned form is the one prikk's warning line itself names.
#[test]
fn prikks_way_out_of_a_stale_temporary_is_prikks_own_command_planned_first() {
    assert_eq!(
        crate::REMOVE_STALE_TEMPS_PLAN,
        format!("{} --plan-only", crate::REMOVE_STALE_TEMPS),
        "the planned form is the same command, planned -- not a second one"
    );
    assert!(
        crate::REMOVE_STALE_TEMPS.starts_with("prikk doctor"),
        "prikk's own words: {}",
        crate::REMOVE_STALE_TEMPS
    );
}

/// **A blocking publication is not attached to the verdict** (RFC 076 decision 3): it already
/// failed it, and listing it twice would read as two findings.
#[test]
fn a_blocking_publication_is_a_failed_condition_and_not_also_an_attachment() {
    let report = Verification {
        verdict: Verdict {
            ok: false,
            failed_conditions: vec![FailedCondition {
                id: "blocking-ref-publication".to_string(),
                message: "publication of heads/main is incomplete".to_string(),
            }],
        },
        active_sessions: None,
        stages: Vec::new(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: Vec::new(),
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: vec![
            stikk_prikk::RefPublicationIssue {
                code: "PRIKK-VERIFY-REF-INCOMPLETE".to_string(),
                ref_name: Some("heads/main".to_string()),
                message: "publication of heads/main is incomplete".to_string(),
                blocking: true,
            },
            stikk_prikk::RefPublicationIssue {
                code: "PRIKK-VERIFY-REF-PUBLICATION-IN-FLIGHT".to_string(),
                ref_name: Some("heads/other".to_string()),
                message: "publication of heads/other is still in flight".to_string(),
                blocking: false,
            },
        ],
        raw: "{}".to_string(),
    };
    let checked = checked(report);
    assert_eq!(
        checked.attached(),
        Attached::Publications(1),
        "only the one prikk did not fail the verdict over"
    );
    assert_eq!(checked.publications.len(), 1);
    assert!(
        checked.publications[0].message.contains("in flight"),
        "{:?}",
        checked.publications
    );
}

/// **What prikk warned about that stikk does not draw, as a count** (RFC 078 decision 4).
///
/// prikk prints a `warning:` line for each kind and leaves the verdict **sound**, so Verify said
/// *"prikk reports this repository sound"* over everything prikk had just named. RFC 077 fixed
/// that for the two kinds of temporary file; this is the same defect for **every other kind at
/// once** — 19 of them at 0.63, and more later, because the keys are open.
///
/// **The claim is the sum, less the two kinds stikk already says in prikk's words.** A reader must
/// not be told *"1 other warning"* about the temporary file listed directly above it.
///
/// **The run that fails it:** before this, Verify had no claim here at all — a 0.63 report
/// carrying `anchor_not_read: 1` drew a sound verdict and nothing else (measured in the report's
/// `warnings.txt`).
#[test]
fn rfc078_verify_says_how_many_warnings_it_does_not_draw() {
    let with = |counts: Vec<(&str, u64)>| Checked {
        ok: true,
        conditions: Vec::new(),
        stages: Vec::new(),
        sessions: None,
        received: Vec::new(),
        set_aside: Vec::new(),
        not_replayed: Vec::new(),
        publications: Vec::new(),
        temps: stikk_prikk::TempFiles::default(),
        trust_issues: Vec::new(),
        warnings: stikk_prikk::WarningCounts::reported(
            counts
                .into_iter()
                .map(|(kind, count)| (kind.to_string(), count)),
        ),
        raw: Vec::new(),
    };

    // **Below prikk 0.60 there is no object**, and nothing is claimed: *no count of warnings* is
    // not *warnings stikk is hiding*.
    let mut unreported = with(Vec::new());
    unreported.warnings = stikk_prikk::WarningCounts::not_reported();
    assert!(!unreported.warnings.is_reported());
    assert_eq!(unreported.other_warnings(), OtherWarnings::Nothing);

    // **Reported, and every kind zero** — prikk's own answer for a repository with no warning.
    assert_eq!(
        with(vec![("anchor_not_read", 0), ("stale_temp_files", 0)]).other_warnings(),
        OtherWarnings::Nothing
    );

    // **One**, the kind 0.63 added.
    assert_eq!(
        with(vec![("anchor_not_read", 1), ("stale_temp_files", 0)]).other_warnings(),
        OtherWarnings::Printed(1)
    );

    // **Several, across kinds**, including one key stikk has never heard of: the keys are open,
    // and an unknown kind is still a warning prikk printed.
    assert_eq!(
        with(vec![
            ("anchor_not_read", 1),
            ("signature_envelope", 2),
            ("a_kind_stikk_has_never_heard_of", 3),
        ])
        .other_warnings(),
        OtherWarnings::Printed(6)
    );

    // **The sum includes the temporary-file kinds, and they are not counted twice:** stikk draws
    // those two itself, in prikk's words, right above this claim.
    let both = with(vec![
        ("stale_temp_files", 1),
        ("unjudgeable_temp_files", 2),
        ("anchor_not_read", 1),
    ]);
    assert_eq!(both.warnings.total(), 4, "prikk's sum, whole");
    assert_eq!(
        both.other_warnings(),
        OtherWarnings::Printed(1),
        "only the kind stikk does not draw"
    );

    // **The two kinds alone say nothing here** — they are already drawn by `temps_found`.
    assert_eq!(
        with(vec![("stale_temp_files", 3), ("unjudgeable_temp_files", 4)]).other_warnings(),
        OtherWarnings::Nothing
    );

    // **A report whose counts are smaller than what stikk draws cannot make this larger**: the
    // subtraction saturates rather than wrapping to an enormous number.
    let disagreeing = with(vec![("stale_temp_files", 0)]);
    assert_eq!(disagreeing.other_warnings(), OtherWarnings::Nothing);

    // **`of` answers 0 for a key prikk did not send**, which is prikk's own answer for a kind
    // with no warning — so a missing key and a zero key cannot say different things.
    assert_eq!(both.warnings.of("object_temp_files"), 0);
    assert_eq!(both.warnings.kinds(), 3);
}

// --------------------------------------- RFC 084 §7: what prikk set aside becomes rows

/// **prikk's own sentence for such a record**, in the shape the suite measured at 0.66 and 0.67
/// (`rfc084_a_closed_branchs_record_is_set_aside_and_shown`): it names the record, the key that
/// signed it and the closed branch that reaches it, which is why the row drawn beside it was
/// dropped (RFC 084 decision 7, amended 2026-12-14).
fn rfc084_set_aside_sentence() -> String {
    format!(
        "block {}, signed by ed25519-0f1e2d3c4b5a6978, which does not count here, is reached only \
         by closed branches (heads/old): set aside, still readable (`prikk extract --ref heads/old \
         <dir>`); writers refuse to build on it",
        "c".repeat(64)
    )
}

/// One record only a closed branch reaches, as prikk 0.66 reports it.
fn rfc084_set_aside_item() -> stikk_prikk::ClosedBranchSetAside {
    stikk_prikk::ClosedBranchSetAside {
        code: "PRIKK-TRUST-CLOSED-BRANCH-SET-ASIDE".to_string(),
        object_type: "block".to_string(),
        object_id: "c".repeat(64),
        key_id: "ed25519-0f1e2d3c4b5a6978".to_string(),
        ref_name: "heads/old".to_string(),
        message: rfc084_set_aside_sentence(),
    }
}

/// **Every item becomes a row, in prikk's order, and nothing is filtered** (RFC 084 decision 7):
/// prikk already decided that only closed branches reach each of these, and that is not a
/// judgement stikk makes again.
///
/// **The run that fails it:** the same report through the reader before this handoff, where the
/// array was not read at all and the screen said *sound* with nothing beside it -- which is what
/// `a_sound_verdict_says_what_prikk_attached_to_it` still draws, over the other two arrays.
#[test]
fn rfc084_what_prikk_set_aside_becomes_rows() {
    let mut report = report(true, Vec::new(), Vec::new());
    report.closed_branch_set_aside = vec![rfc084_set_aside_item()];
    let checked = checked(report);
    assert_eq!(checked.set_aside.len(), 1);
    let row = &checked.set_aside[0];
    // **The row is prikk's sentence, and nothing of stikk's** (amended 2026-12-14).
    assert_eq!(row.message, rfc084_set_aside_sentence());
    // **The shape prikk promised is still read**, which is what keeps the seam honest: every field
    // of the item is carried, and the one that is drawn is the sentence.
    let item = rfc084_set_aside_item();
    assert_eq!(item.ref_name, "heads/old");
    assert_eq!(item.object_type, "block");
    assert_eq!(item.object_id, "c".repeat(64));
    assert_eq!(item.key_id, "ed25519-0f1e2d3c4b5a6978");
    assert_eq!(item.code, "PRIKK-TRUST-CLOSED-BRANCH-SET-ASIDE");
    assert!(
        row.message.contains(&item.object_id) && row.message.contains(&item.key_id),
        "prikk's sentence names the record and the key, which is why stikk draws no row beside \
         it: {}",
        row.message
    );
    // **The verdict is prikk's, unchanged.**
    assert!(
        checked.ok,
        "prikk did not fail this verdict, and stikk does not"
    );
}

/// **The heading is core's, and says what the list is** (RFC 084 decision 7) -- *set aside, still
/// readable*, with prikk's own count, and nothing about soundness.
#[test]
fn rfc084_the_set_aside_heading_counts_and_claims_nothing_about_soundness() {
    let mut report = report(true, Vec::new(), Vec::new());
    assert_eq!(
        checked(report.clone()).set_aside_claim(),
        None,
        "nothing set aside, nothing said"
    );
    report.closed_branch_set_aside = vec![rfc084_set_aside_item(), rfc084_set_aside_item()];
    let said = checked(report)
        .set_aside_claim()
        .expect("two set aside, so a heading");
    assert!(
        said.starts_with("2 record(s) only closed branches reach"),
        "{said}"
    );
    assert!(said.contains("set aside, still readable"), "{said}");
    assert!(
        !said.contains("sound") && !said.contains("problem"),
        "the verdict is prikk's, and this heading does not touch it: {said}"
    );
}

// ------------------- RFC 089 §3: what prikk notes about a block that does not replay

/// **prikk's own reason for such a block**, verbatim from the architect's measurement
/// (`.git-exclude/reports/089-prikk-0-71-rebaseline/architect/m71.txt`, M4). prikk writes no
/// sentence for a note, which is why this is the only part of the row that is prikk's words.
fn rfc089_reason() -> String {
    format!(
        "integrity error: format-2 Block {} state root does not match authoritative replay",
        rfc089_block()
    )
}

/// The block prikk noted, as M4 measured it.
fn rfc089_block() -> String {
    "072ff21772df37f5ee451ad934ffbfd34aa1f625bfd0edc66771cbe305d337fa".to_string()
}

/// One note, as prikk 0.71 writes it.
fn rfc089_note(reached_by: stikk_prikk::ReachedBy) -> stikk_prikk::NotReplayedNote {
    stikk_prikk::NotReplayedNote {
        object_id: rfc089_block(),
        object_type: stikk_prikk::NotReplayedObject::Block,
        reached_by,
        reason: rfc089_reason(),
    }
}

/// **Each note becomes a row, in prikk's order, and nothing is filtered** (RFC 089 decision 3):
/// prikk already decided that nothing local reaches each of these, which is why it passed the
/// repository, and that is not a judgement stikk makes again.
#[test]
fn rfc089_what_prikk_noted_becomes_rows() {
    let mut report = report(true, Vec::new(), Vec::new());
    report.not_replayed_notes = vec![
        rfc089_note(stikk_prikk::ReachedBy::Received),
        rfc089_note(stikk_prikk::ReachedBy::Nothing),
    ];
    let checked = checked(report);
    assert_eq!(checked.not_replayed.len(), 2);
    assert_eq!(
        checked.not_replayed[0].reach,
        stikk_prikk::ReachedBy::Received
    );
    assert_eq!(
        checked.not_replayed[1].reach,
        stikk_prikk::ReachedBy::Nothing
    );
    // **The verdict is prikk's, unchanged**: prikk passed this repository, and so does stikk.
    assert!(checked.ok, "prikk did not fail this verdict");
}

/// **stikk's sentence is chosen by what reaches the block, and names it short** (RFC 089
/// decision 3).
///
/// prikk's reason names the whole id, so the row does not repeat it -- the short id is what
/// History, every preview and every confirmation shorten an id to.
#[test]
fn rfc089_the_sentence_says_what_reaches_the_block() {
    let mut report = report(true, Vec::new(), Vec::new());
    report.not_replayed_notes = vec![
        rfc089_note(stikk_prikk::ReachedBy::Received),
        rfc089_note(stikk_prikk::ReachedBy::Nothing),
    ];
    let checked = checked(report);
    let short: String = rfc089_block()
        .chars()
        .take(crate::confirm::SHORT_ID_CHARS)
        .collect();
    assert_eq!(
        checked.not_replayed[0].claim(),
        format!("Block {short} doesn't replay. Only received history reaches it.")
    );
    assert_eq!(
        checked.not_replayed[1].claim(),
        format!("Block {short} doesn't replay. Nothing reaches it.")
    );
    // **The short id is a name, not prose** (RFC 036): the pieces say which rule draws it, so two
    // ids that differ only in a repeated character can never look alike.
    let pieces = checked.not_replayed[0].claim_row();
    assert_eq!(
        pieces
            .iter()
            .filter(|piece| matches!(piece, Piece::Name(_)))
            .map(Piece::text)
            .collect::<Vec<_>>(),
        vec![short.as_str()],
        "the block's id is the row's one name: {pieces:?}"
    );
    assert_eq!(flatten(&pieces), checked.not_replayed[0].claim());
}

/// **The two voices are held apart** (RFC 089 decision 3): stikk's sentence and prikk's reason are
/// separate fields, and neither carries the other's words.
///
/// **The run that fails it:** stikk's sentence drawn under prikk's label, which is a front end's
/// mistake to make -- each front end's own guard is what catches it (`fails-without.sh`, §3).
#[test]
fn rfc089_stikks_sentence_and_prikks_reason_are_two_things() {
    let mut report = report(true, Vec::new(), Vec::new());
    report.not_replayed_notes = vec![rfc089_note(stikk_prikk::ReachedBy::Received)];
    let checked = checked(report);
    let row = &checked.not_replayed[0];
    assert_eq!(row.reason, rfc089_reason(), "prikk's reason, whole");
    assert!(
        !row.reason.contains("Only received history reaches it"),
        "prikk's reason carries none of stikk's words: {}",
        row.reason
    );
    assert!(
        !row.claim().contains("integrity error"),
        "and stikk's sentence carries none of prikk's: {}",
        row.claim()
    );
    // **The whole id is prikk's to name, and stikk's sentence does not repeat it.**
    assert!(row.reason.contains(&rfc089_block()));
    assert!(!row.claim().contains(&rfc089_block()));
}

/// **The heading is core's, counts prikk's notes, and claims nothing about soundness** (RFC 089
/// decision 3) -- prikk passed the repository, and the verdict above it is prikk's.
#[test]
fn rfc089_the_heading_counts_and_leaves_the_verdict_alone() {
    let mut report = report(true, Vec::new(), Vec::new());
    assert_eq!(
        checked(report.clone()).not_replayed_claim(),
        None,
        "nothing noted, nothing said"
    );
    report.not_replayed_notes = vec![rfc089_note(stikk_prikk::ReachedBy::Received)];
    let one = checked(report.clone())
        .not_replayed_claim()
        .expect("one note, so a heading");
    assert_eq!(
        one,
        "1 block(s) that don't replay, which nothing local reaches. prikk notes them and doesn't \
         count them against the verdict."
    );
    report.not_replayed_notes = vec![
        rfc089_note(stikk_prikk::ReachedBy::Received),
        rfc089_note(stikk_prikk::ReachedBy::Nothing),
        rfc089_note(stikk_prikk::ReachedBy::Nothing),
    ];
    let three = checked(report)
        .not_replayed_claim()
        .expect("three notes, so a heading");
    assert!(three.starts_with("3 block(s) that don't replay"), "{three}");
    assert!(
        !three.contains("sound") && !three.contains("problem"),
        "the verdict is prikk's, and this heading does not touch it: {three}"
    );
}

/// **A failed verdict shows its notes too** (RFC 089 decision 3, `Checked::attached`'s rule).
///
/// prikk can attach a note to a verdict that fails for another reason -- a stopped WAL, a missing
/// object -- and hiding the notes under the failure would be the same defect in the other
/// direction: a reader told about one finding and not the other.
#[test]
fn rfc089_a_failed_verdict_keeps_its_notes() {
    let mut report = report(
        false,
        vec![(
            "wal-replay",
            "the active WAL does not replay to the ref's tip",
        )],
        Vec::new(),
    );
    report.not_replayed_notes = vec![rfc089_note(stikk_prikk::ReachedBy::Nothing)];
    let checked = checked(report);
    assert!(!checked.ok, "the verdict failed, as prikk said");
    assert_eq!(checked.not_replayed.len(), 1, "and the note is still a row");
    assert!(
        checked.not_replayed_claim().is_some(),
        "and the heading over it is still said"
    );
}
