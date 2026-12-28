//! Tests for the Verify view (design TS-01; RFC 040).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use stikk_core::{VerifyView, checked};
use stikk_prikk::{
    ActiveSessions, FailedCondition, StageStatus, Verdict, Verification, VerifyStage,
};

use super::*;
use crate::test_util::buffer_text;

fn stage(name: &str, status: StageStatus) -> VerifyStage {
    VerifyStage {
        stage: name.to_string(),
        status,
    }
}

/// The 17 stages prikk 0.51 reports, all `evaluated` -- the measured sound shape.
fn all_evaluated() -> Vec<VerifyStage> {
    [
        "objects",
        "refs",
        "ref-update-schema-trust",
        "wal-replay",
        "wal-persistence",
        "rollback-drafts",
        "wal-record-schema",
        "active-wal-metadata",
        "commit-witness",
        "publication-reclassification",
        "commit-index",
        "lifecycle-cache",
        "wal-ordering",
        "received-refs",
        "local-tag-trust",
        "object-connectivity",
        "appended-file-tails",
    ]
    .into_iter()
    .map(|s| stage(s, StageStatus::Evaluated))
    .collect()
}

fn view(ok: bool, conditions: Vec<(&str, &str)>, stages: Vec<VerifyStage>) -> VerifyView {
    VerifyView::Checked(Box::new(checked(Verification {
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
        raw: "{\n  \"schema_version\": \"verify-report-v1\"\n}".to_string(),
    })))
}

/// **80 columns**, the width every capture in this project is read at.
fn draw(view: &VerifyView, raw: bool) -> String {
    draw_at(view, raw, false, 80, 30)
}

/// The last screenful: the renderer clamps any offset to the end, so `u16::MAX` lands there.
fn draw_scrolled_to_end(view: &VerifyView, raw: bool) -> String {
    let backend = TestBackend::new(80, 30);
    let mut terminal = Terminal::new(backend).unwrap();
    let scrolled = crate::test_util::scrolled_to(usize::MAX);
    terminal
        .draw(|f| {
            render(
                view,
                raw,
                false,
                &scrolled,
                &Palette::default(),
                f,
                f.area(),
            )
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

fn draw_at(view: &VerifyView, raw: bool, refreshing: bool, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).unwrap();
    let scrolled = crate::overlay::Scroll::default();
    terminal
        .draw(|f| {
            render(
                view,
                raw,
                refreshing,
                &scrolled,
                &Palette::default(),
                f,
                f.area(),
            );
        })
        .unwrap();
    buffer_text(terminal.backend().buffer())
}

/// The drawn buffer with the borders removed and whitespace collapsed, for asserting on a
/// sentence that wraps.
fn prose(text: &str) -> String {
    text.replace('\u{2502}', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// **RFC 040 §6's capture: a sound repository at 80 columns.**
#[test]
fn a_sound_repository_reads_as_sound_with_every_stage() {
    let text = draw(&view(true, Vec::new(), all_evaluated()), false);
    println!("--- RFC 040 §6: Verify, sound, at 80 columns\n{text}");
    assert!(
        prose(&text).contains("prikk reports this repository sound"),
        "{text}"
    );
    // Every stage prikk listed, by prikk's own count.
    assert!(
        prose(&text).contains("stages \u{2014} 17 reported by prikk"),
        "{text}"
    );
    assert!(text.contains("appended-file-tails"), "{text}");
    // prikk's session coverage, both numbers.
    assert!(
        prose(&text).contains("prikk verified 1 of 1 active session(s)"),
        "{text}"
    );
    // Nothing claims a problem.
    assert!(!prose(&text).contains("problem(s)"), "{text}");
}

/// **RFC 040 §6's capture: the `item-failure` case, with the standing sentence directly under it.**
#[test]
fn a_damaged_repository_shows_prikks_condition_with_the_standing_sentence_under_it() {
    let text = draw(
        &view(
            false,
            vec![(
                "item-failure",
                "repository verification found at least one failed object, block, or ref; see \
                 item outcomes above",
            )],
            all_evaluated(),
        ),
        false,
    );
    println!("--- RFC 040 §6: Verify, item-failure, at 80 columns\n{text}");
    let flat = prose(&text);

    // The verdict, in stikk's words, counting prikk's own conditions.
    assert!(flat.contains("prikk reports 1 problem(s)"), "{text}");
    // prikk's id and prikk's sentence, verbatim.
    assert!(flat.contains("item-failure"), "{text}");
    assert!(
        flat.contains("repository verification found at least one failed object, block, or ref; see item outcomes above"),
        "{text}"
    );
    // **And stikk naming where \"above\" actually is**, which is what makes repeating prikk's
    // pointer honest instead of a dead end.
    assert!(
        flat.contains("Run `prikk verify` in a terminal for those"),
        "{text}"
    );
    // **Never \"refused\"**: a damaged repository is a verdict, not a refusal (RFC 040 F2).
    assert!(!flat.contains("refused"), "{text}");
    assert!(!flat.contains("declined"), "{text}");
}

#[test]
fn the_standing_sentence_is_on_a_sound_report_too() {
    // It is a property of prikk's JSON, not of the verdict. A sentence that appeared only on
    // failure would read as part of the failure (RFC 040 decision 3).
    for ok in [true, false] {
        let conditions = if ok {
            Vec::new()
        } else {
            vec![("item-failure", "see item outcomes above")]
        };
        let text = draw(&view(ok, conditions, all_evaluated()), false);
        let flat = prose(&text);
        assert!(
            flat.contains("does not list which objects or refs failed"),
            "ok={ok}: {text}"
        );
        assert!(
            flat.contains("count unverifiable signatures"),
            "ok={ok}: {text}"
        );
    }
}

#[test]
fn several_conditions_are_each_on_their_own_row_in_prikks_order() {
    let text = draw(
        &view(
            false,
            vec![
                ("item-failure", "the first one"),
                ("commit-witness-integrity", "the second one"),
            ],
            Vec::new(),
        ),
        false,
    );
    let flat = prose(&text);
    assert!(flat.contains("prikk reports 2 problem(s)"), "{text}");
    let first = flat.find("item-failure").expect("the first condition");
    let second = flat
        .find("commit-witness-integrity")
        .expect("the second condition");
    assert!(first < second, "prikk's order is kept: {text}");
}

#[test]
fn each_status_prikk_can_report_is_shown_with_its_own_field() {
    let text = draw(
        &view(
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
                // **A status stikk has not measured**, kept as prikk's word rather than shown as
                // `evaluated` -- which would be stikk inventing a clean result.
                stage("brand-new", StageStatus::Other("skipped".to_string())),
            ],
        ),
        false,
    );
    let flat = prose(&text);
    assert!(flat.contains("objects evaluated"), "{text}");
    assert!(
        flat.contains("refs failed \u{2014} a ref file did not validate"),
        "{text}"
    );
    assert!(
        flat.contains("wal-replay not_evaluated \u{2014} blocked by refs"),
        "{text}"
    );
    assert!(
        flat.contains("commit-index halted \u{2014} after wal-replay"),
        "{text}"
    );
    assert!(flat.contains("brand-new skipped"), "{text}");
    assert!(!flat.contains("brand-new evaluated"), "{text}");
}

/// **RFC 040 §6's capture: the raw view.**
#[test]
fn the_raw_view_shows_prikks_own_report() {
    let v = view(
        true,
        Vec::new(),
        vec![stage("objects", StageStatus::Evaluated)],
    );
    let plain = draw(&v, false);
    assert!(!plain.contains("schema_version"), "{plain}");

    let text = draw(&v, true);
    println!("--- RFC 040 §6: Verify, the raw view, at 80 columns\n{text}");
    assert!(text.contains("prikk's own report:"), "{text}");
    assert!(text.contains("schema_version"), "{text}");
    // The verdict is still above it: `v` adds prikk's report, it does not replace the reading.
    assert!(
        prose(&text).contains("prikk reports this repository sound"),
        "{text}"
    );
}

#[test]
fn the_raw_view_is_bounded_and_says_what_it_withheld() {
    // `v` must not be the way around a bound that keeps a large report off the screen.
    let mut report = Verification {
        verdict: Verdict {
            ok: true,
            failed_conditions: Vec::new(),
        },
        active_sessions: None,
        stages: Vec::new(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: Vec::new(),
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: String::new(),
    };
    report.raw = "y".repeat(stikk_core::CONTENT_DISPLAY_BYTES + 400);
    // Scrolled to the bottom, where the withheld count is: the point is that the cut is **said**,
    // not silently made.
    let text = draw_scrolled_to_end(&VerifyView::Checked(Box::new(checked(report))), true);
    assert!(prose(&text).contains("more bytes not shown"), "{text}");
}

#[test]
fn below_the_band_the_view_says_stikk_did_not_check_never_that_it_is_sound() {
    let text = draw(&VerifyView::Unreported(38), false);
    println!("--- RFC 040: Verify below the band, at 80 columns\n{text}");
    let flat = prose(&text);
    assert!(
        flat.contains("stikk reads prikk's verify report from prikk 0.39 on"),
        "{text}"
    );
    assert!(flat.contains("this is 0.38"), "{text}");
    // **Never a verdict.** A repository nobody checked is not a repository found sound.
    assert!(!flat.contains("sound"), "{text}");
    assert!(!flat.contains("problem(s)"), "{text}");
    // And no stage list invented to fill the space.
    assert!(!flat.contains("stages"), "{text}");
}

#[test]
fn the_heading_says_the_verdict_is_from_this_run() {
    // A verdict is about the moment it was taken (RFC 040 decision 4), and nothing is cached
    // across runs -- so the heading says which run this is, and says when a new one is working.
    let v = view(true, Vec::new(), all_evaluated());
    // **Shortened to fit 80 columns** (RFC 042 review v1 §2); the claim is unchanged -- the
    // verdict on screen is this run's.
    assert!(draw(&v, false).contains("this run"), "{}", draw(&v, false));

    let running = draw_at(&v, false, true, 80, 30);
    assert!(running.contains("re-running"), "{running}");
    assert!(running.contains("the previous verdict"), "{running}");
}

#[test]
fn a_hostile_condition_id_and_stage_name_render_as_identifiers() {
    // prikk's ids and stage names are names the repository's tooling chose, and reach the screen
    // under the identifier rule (RFC 036) -- never raw.
    let text = draw(
        &view(
            false,
            vec![("item\u{202e}failure", "a message")],
            vec![stage("two  spaces", StageStatus::Evaluated)],
        ),
        false,
    );
    assert!(!text.contains('\u{202e}'), "{text}");
    assert!(text.contains("\\u202e"), "{text}");
    // The double space is spelled, so the wrap cannot collapse it into one.
    assert!(!text.contains("two  spaces"), "{text}");
    assert!(text.contains("\\u0020\\u0020"), "{text}");
}

/// **A title must not be cut off at 80 columns** (RFC 042 review v1 §2).
///
/// ratatui truncates a title that will not fit the top border, silently -- so a reader at 80
/// columns sees the view's name and loses the keys at the end of it. The end of a title is the
/// half a reader needs most: what `v` and `r` do, and where in the content they are. This asserts
/// those last characters survive, which is the half that goes first.
fn assert_title_is_whole(screen: &str, tail: &str) {
    let top = screen.lines().next().unwrap_or_default();
    assert!(
        top.contains(tail),
        "the title is cut off at 80 columns -- {tail:?} is missing from:\n{top}"
    );
}

#[test]
fn the_verify_title_is_whole_at_80_columns_in_every_state() {
    // Seventeen stages overflow 24 rows, so every one of these carries the scroll indicator --
    // which is the case that used to cut the title in half.
    let v = view(true, Vec::new(), all_evaluated());
    // **The name and the position**, which is all a title carries (RFC 061 decision 5).
    for (raw, refreshing, tail) in [
        (false, false, "Verify \u{00b7} this run"),
        (true, false, "Verify \u{00b7} this run"),
        (false, true, "the previous verdict"),
    ] {
        let text = draw_at(&v, raw, refreshing, 80, 24);
        assert!(text.contains("lines 1"), "it must be scrolling: {text}");
        assert_title_is_whole(&text, tail);
        assert_title_is_whole(&text, " of ");
    }
}

/// **RFC 076 decision 3: a sound verdict says what prikk attached to it.**
///
/// prikk 0.60 reports received history signed by a key this repository has not adopted as
/// information beside a sound verdict, where 0.59 failed the verdict over it. A screen that drew
/// only the verdict and the conditions would say *sound* and *no failed condition* over history
/// nothing has verified.
///
/// **The run that fails it** is the screen as it was: with the two arms removed, the same report
/// draws the verdict and nothing else, which the last assertion here is.
#[test]
fn a_sound_verdict_says_what_prikk_attached_to_it() {
    let report = Verification {
        verdict: Verdict {
            ok: true,
            failed_conditions: Vec::new(),
        },
        active_sessions: Some(ActiveSessions {
            count: 1,
            verified_count: 1,
        }),
        stages: all_evaluated(),
        received_unadopted: vec![stikk_prikk::ReceivedUnadopted {
            code: "PRIKK-TRUST-RECEIVED-UNADOPTED".to_string(),
            key_id: "ed25519-0f1e2d3c4b5a6978".to_string(),
            message: "received history signed by ed25519-0f1e2d3c4b5a6978, which this repository \
                      has not adopted, is not verified"
                .to_string(),
            object_id: "b".repeat(64),
            object_type: "block".to_string(),
        }],
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: Vec::new(),
        ref_publication_issues: vec![stikk_prikk::RefPublicationIssue {
            code: "PRIKK-VERIFY-REF-PUBLICATION-IN-FLIGHT".to_string(),
            ref_name: Some("heads/main".to_string()),
            message: "publication of heads/main is still in flight".to_string(),
            blocking: false,
        }],
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        raw: "{}".to_string(),
    };
    let text = draw(&VerifyView::Checked(Box::new(checked(report))), false);

    assert!(
        text.contains("prikk reports this repository sound"),
        "prikk's verdict is still what it is:\n{text}"
    );
    // The count heads them, and both kinds are named.
    assert!(
        text.contains("1 object(s) of received history") && text.contains("not verified"),
        "the count and the claim:\n{text}"
    );
    assert!(
        text.contains("1 ref publication(s) still in flight"),
        "and the publication in flight:\n{text}"
    );
    // **prikk's own sentence, verbatim.**
    assert!(
        text.contains("received history signed by ed25519-0f1e2d3c4b5a6978, which this"),
        "prikk's words, not stikk's:\n{text}"
    );
    assert!(
        text.contains("publication of heads/main is still in flight"),
        "likewise:\n{text}"
    );
    // **And B1's sentence is never shown alone over such history.**
    assert!(
        text.contains("prikk reported no failed condition."),
        "B1's sentence is still true, and still said:\n{text}"
    );
}

/// **Below 0.60 nothing changes**: a report with neither array draws exactly what it drew.
#[test]
fn a_sound_verdict_with_nothing_attached_says_nothing_more() {
    let text = draw(&view(true, Vec::new(), all_evaluated()), false);
    assert!(
        text.contains("prikk reports this repository sound"),
        "{text}"
    );
    assert!(
        !text.contains("received history") && !text.contains("in flight"),
        "nothing is attached, so nothing is said about it:\n{text}"
    );
}

// ---------------------------------------------------------------------------------------------
// RFC 077 decision 3: the temporary files prikk warned about
// ---------------------------------------------------------------------------------------------

/// prikk 0.62.0's own three, from
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/temp-files-ceiling-0.62.txt`.
const STALE_PATH: &str =
    ".prikk/cache/commit-index.v1.tmp.999999.b4d031bf6b03caa6.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";
const OTHER_MACHINE_PATH: &str =
    ".prikk/FORMAT.tmp.999999.1234567890abcdef.0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d0d";
const OLD_STYLE_PATH: &str =
    ".prikk/containers/index.container.tmp.424242.beefbeefbeefbeefbeefbeefbeefbeef";

/// The screen with **every** space gone, for a value the view hard-split across two rows: a path
/// is one thing, and the split is the view's, not prikk's.
fn squeezed(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{2502}')
        .collect()
}

/// A sound report with prikk's temporary files on it.
fn with_temps(ok: bool, temps: stikk_prikk::TempFiles) -> VerifyView {
    VerifyView::Checked(Box::new(checked(Verification {
        verdict: Verdict {
            ok,
            failed_conditions: if ok {
                Vec::new()
            } else {
                vec![FailedCondition {
                    id: "item-failure".to_string(),
                    message: "see item outcomes above".to_string(),
                }]
            },
        },
        active_sessions: Some(ActiveSessions {
            count: 1,
            verified_count: 1,
        }),
        stages: all_evaluated(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: Vec::new(),
        temp_files: temps,
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: "{}".to_string(),
    })))
}

/// prikk's measured three: one stale, two it cannot judge.
fn prikks_three() -> stikk_prikk::TempFiles {
    stikk_prikk::TempFiles {
        stale: vec![stikk_prikk::StaleTemp {
            path: STALE_PATH.to_string(),
            pid: 999_999,
        }],
        unjudgeable: vec![
            stikk_prikk::UnjudgeableTemp {
                path: OTHER_MACHINE_PATH.to_string(),
                pid: 999_999,
                reason: stikk_prikk::UnjudgeableReason::OtherMachineOrNamespace,
            },
            stikk_prikk::UnjudgeableTemp {
                path: OLD_STYLE_PATH.to_string(),
                pid: 424_242,
                reason: stikk_prikk::UnjudgeableReason::OldStyleName,
            },
        ],
    }
}

/// **Capture: a sound verdict, and the files prikk warned about under it** (RFC 077 decision 3).
///
/// **The run that fails it** is the screen as it was: with the block removed, this same report
/// draws *"prikk reports this repository sound"* and *"no failed condition"* over three files
/// prikk had just named -- RFC 076's F2 again, smaller.
#[test]
fn a_sound_verdict_says_what_else_prikk_warned_about() {
    let text = draw(&with_temps(true, prikks_three()), false);
    println!("--- RFC 077 decision 3: Verify, sound, with prikk's warnings, at 80 columns\n{text}");
    let flat = prose(&text);

    // prikk's verdict is still prikk's verdict.
    assert!(
        flat.contains("prikk reports this repository sound"),
        "{text}"
    );
    assert!(
        flat.contains("prikk reported no failed condition."),
        "**B1's sentence stays true, and is never shown alone over these warnings**: {text}"
    );
    // The counts, each of its own kind.
    assert!(
        flat.contains(
            "1 temporary file(s) left by a writer that is gone, and 2 whose writer cannot be \
             judged"
        ),
        "the two counts, in one sentence: {text}"
    );
    // **Nothing is lost** -- the reader's first question, answered where it is asked.
    assert!(flat.contains("nothing is lost"), "{text}");
    // prikk's paths, each one of them, and why prikk could not judge the two. **A path is one
    // value**, so the view hard-splits it rather than wrapping it on nothing (as Block detail
    // splits a 64-hex id) -- which is why this reads the screen with the whitespace gone.
    let joined = squeezed(&text);
    for path in [STALE_PATH, OTHER_MACHINE_PATH, OLD_STYLE_PATH] {
        assert!(joined.contains(path), "prikk's path {path}: {text}");
    }
    assert!(
        flat.contains("its name says another machine, or another pid namespace, wrote it"),
        "{text}"
    );
    assert!(
        flat.contains("its name does not say which machine wrote it"),
        "{text}"
    );
    // **prikk's way out, as words, planned first -- and no action offered.**
    assert!(
        flat.contains("prikk doctor --remove-stale-temps --plan-only")
            && flat.contains("then `prikk doctor --remove-stale-temps`"),
        "prikk's command, planned first: {text}"
    );
}

/// **Each kind alone says only what it is** -- a count of one kind must not name the other.
#[test]
fn one_kind_of_temporary_file_names_only_that_kind() {
    let stale_only = stikk_prikk::TempFiles {
        unjudgeable: Vec::new(),
        ..prikks_three()
    };
    let flat = prose(&draw(&with_temps(true, stale_only), false));
    assert!(
        flat.contains("1 temporary file(s) left by a writer that is gone"),
        "{flat}"
    );
    assert!(
        !flat.contains("cannot be judged"),
        "nothing is said about a kind prikk did not report: {flat}"
    );

    let cannot_only = stikk_prikk::TempFiles {
        stale: Vec::new(),
        ..prikks_three()
    };
    let flat = prose(&draw(&with_temps(true, cannot_only), false));
    assert!(
        flat.contains("2 temporary file(s) whose writer cannot be judged"),
        "{flat}"
    );
    assert!(
        !flat.contains("left by a writer that is gone"),
        "likewise: {flat}"
    );
}

/// **A report with none says nothing**, which is what makes the heading mean something when it
/// appears -- and is every prikk below 0.61.
#[test]
fn a_report_with_no_temporary_files_says_nothing_about_them() {
    let flat = prose(&draw(&view(true, Vec::new(), all_evaluated()), false));
    assert!(!flat.contains("temporary file"), "{flat}");
    assert!(!flat.contains("remove-stale-temps"), "{flat}");
}

/// **A failed verdict says them too** (RFC 077 decision 3): prikk reports these beside a failure
/// as well, and hiding them under one would be the same defect in the other direction.
#[test]
fn a_failed_verdict_still_says_what_prikk_warned_about() {
    let text = draw(&with_temps(false, prikks_three()), false);
    let flat = prose(&text);
    assert!(flat.contains("prikk reports"), "{flat}");
    assert!(
        flat.contains("1 temporary file(s) left by a writer"),
        "{flat}"
    );
    assert!(squeezed(&text).contains(STALE_PATH), "{text}");
}

/// **stikk offers no action**: the way out is prikk's command as text, and no key acts on it.
/// The Verify view's own keys are unchanged, so this asserts the one thing that could have
/// slipped -- a sentence that reads as an offer.
#[test]
fn no_action_is_offered_for_a_temporary_file() {
    let flat = prose(&draw(&with_temps(true, prikks_three()), false));
    for offer in ["press", "remove them now", "stikk will remove", "[r]"] {
        assert!(
            !flat.to_lowercase().contains(offer),
            "no offer to act: {offer} in {flat}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 077 §4 (F-A): what prikk found wrong with publication trust
// ---------------------------------------------------------------------------------------------

/// **Capture: prikk's own words for a damaged trust chain** (RFC 077 §4, finding F-A), measured
/// at 0.62 in `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/chain.txt`.
///
/// **The run that fails it** is the screen as it was: with the block removed, this same report
/// says `publication-trust: repository has publication-trust issues` and nothing more, so the
/// reader is told their repository failed and not what failed -- while prikk's own `verify`
/// named the damaged chain and the way out of it.
#[test]
fn a_publication_trust_failure_says_what_prikk_found() {
    let report = Verification {
        verdict: Verdict {
            ok: false,
            failed_conditions: vec![FailedCondition {
                id: "publication-trust".to_string(),
                message: "repository has publication-trust issues".to_string(),
            }],
        },
        active_sessions: Some(ActiveSessions {
            count: 1,
            verified_count: 1,
        }),
        stages: all_evaluated(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: vec![stikk_prikk::PublicationTrustIssue {
            code: "PRIKK-TRUST-CHAIN-BROKEN".to_string(),
            message: "the trust chain is damaged (the chain holds 0 record(s) and its witness \
                      (outside the chain file) records 1: the chain file was lost or cut); no \
                      writer trusts a damaged chain"
                .to_string(),
            object_id: None,
            object_type: None,
            key_id: None,
        }],
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: "{}".to_string(),
    };
    let text = draw(&VerifyView::Checked(Box::new(checked(report))), false);
    println!("--- RFC 077 §4: Verify, a damaged trust chain, at 80 columns\n{text}");
    let flat = prose(&text);

    // prikk's condition, as before.
    assert!(
        flat.contains("publication-trust") && flat.contains("repository has publication-trust"),
        "{text}"
    );
    // **And what it is**: prikk's code, and prikk's sentence, whole.
    assert!(
        flat.contains("publication trust \u{2014} 1 reported by prikk"),
        "a heading with prikk's count: {text}"
    );
    assert!(flat.contains("PRIKK-TRUST-CHAIN-BROKEN"), "{text}");
    assert!(
        flat.contains("the trust chain is damaged (the chain holds 0 record(s)"),
        "prikk's words, verbatim: {text}"
    );
    assert!(
        flat.contains("no writer trusts a damaged chain"),
        "to the end of the sentence: {text}"
    );
}

/// **A per-object finding says which object and which key** -- prikk names them, so the screen
/// does.
#[test]
fn a_per_object_publication_trust_failure_names_the_object_and_the_key() {
    let report = Verification {
        verdict: Verdict {
            ok: false,
            failed_conditions: vec![FailedCondition {
                id: "publication-trust".to_string(),
                message: "repository has publication-trust issues".to_string(),
            }],
        },
        active_sessions: None,
        stages: all_evaluated(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: vec![stikk_prikk::PublicationTrustIssue {
            code: "PRIKK-TRUST-SIGNED-AFTER-RETIREMENT".to_string(),
            message: "a block was signed after its signer was retired".to_string(),
            object_id: Some("b".repeat(64)),
            object_type: Some("block".to_string()),
            key_id: Some("ed25519-0f1e2d3c4b5a6978".to_string()),
        }],
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: "{}".to_string(),
    };
    let text = draw(&VerifyView::Checked(Box::new(checked(report))), false);
    let flat = prose(&text);
    assert!(
        flat.contains("PRIKK-TRUST-SIGNED-AFTER-RETIREMENT"),
        "{text}"
    );
    assert!(
        flat.contains("a block was signed after its signer was retired"),
        "{text}"
    );
    assert!(flat.contains("ed25519-0f1e2d3c4b5a6978"), "the key: {text}");
    assert!(
        squeezed(&text).contains(&"b".repeat(64)),
        "and the block, hard-split as an id is: {text}"
    );
}

/// **A sound repository says nothing about publication trust**, which is what makes the heading
/// mean something when it appears.
#[test]
fn a_sound_report_says_nothing_about_publication_trust() {
    let flat = prose(&draw(&view(true, Vec::new(), all_evaluated()), false));
    assert!(!flat.contains("publication trust \u{2014}"), "{flat}");
}

/// **How many warnings prikk printed that this view does not draw** (RFC 078 decision 4).
///
/// prikk 0.63 counts 21 kinds in `warning_counts` and prints a `warning:` line for each, leaving
/// the verdict **sound** — so this view said *"prikk reports this repository sound"* over 19 kinds
/// it never mentioned. The two kinds it does draw (above) are **not** counted twice: a reader must
/// not be told *"3 other warnings"* about the temporary files listed directly above them.
///
/// **The run that fails it:** before this, the same report drew the verdict, the conditions and
/// the temporaries, and nothing else.
#[test]
fn rfc078_verify_says_how_many_warnings_it_does_not_draw() {
    let with = |counts: Vec<(&str, u64)>, temps: stikk_prikk::TempFiles| {
        let mut view = with_temps(true, temps);
        let VerifyView::Checked(checked) = &mut view else {
            panic!("a checked verdict")
        };
        checked.warnings = stikk_prikk::WarningCounts::reported(
            counts
                .into_iter()
                .map(|(kind, count)| (kind.to_string(), count)),
        );
        view
    };

    // **prikk's three temporaries, and three other warnings of two kinds.**
    let text = draw(
        &with(
            vec![
                ("anchor_not_read", 1),
                ("signature_envelope", 2),
                ("stale_temp_files", 1),
                ("unjudgeable_temp_files", 2),
            ],
            prikks_three(),
        ),
        false,
    );
    let flat = prose(&text);
    assert!(
        flat.contains("prikk printed 3 other warning(s) that stikk doesn't show."),
        "prikk's number, less the two kinds drawn above: {text}"
    );
    assert!(
        flat.contains("`prikk verify` shows them."),
        "prikk's own command: {text}"
    );
    // **stikk words no kind of prikk's**, and never claims to know what the warnings were.
    assert!(!flat.contains("anchor_not_read"), "{text}");
    assert!(!flat.contains("signature_envelope"), "{text}");

    // **Nothing is said where the only counts are the kinds this view draws itself.**
    let only_temps = prose(&draw(
        &with(
            vec![("stale_temp_files", 1), ("unjudgeable_temp_files", 2)],
            prikks_three(),
        ),
        false,
    ));
    assert!(
        !only_temps.contains("other warning(s)"),
        "the three above are not also *other*: {only_temps}"
    );

    // **And nothing below prikk 0.60**, where the object does not exist: not reported is not zero.
    let unreported = prose(&draw(&with_temps(true, prikks_three()), false));
    assert!(!unreported.contains("other warning(s)"), "{unreported}");
}

/// **RFC 084 §7: what prikk set aside is drawn as information, under a heading that says what the
/// list is** -- and the verdict above it stays prikk's.
///
/// Four facts per row, in the order a reader needs them: the closed branch that reaches the record,
/// what the record is, the key that signed it, and prikk's own sentence whole.
///
/// **The run that fails it:** a report whose array stikk did not read, which is every test above --
/// `a_sound_verdict_with_nothing_attached_says_nothing_more` draws *sound* and nothing else.
#[test]
fn rfc084_a_sound_verdict_says_what_prikk_set_aside() {
    let mut report = Verification {
        verdict: Verdict {
            ok: true,
            failed_conditions: Vec::new(),
        },
        active_sessions: None,
        stages: all_evaluated(),
        received_unadopted: Vec::new(),
        closed_branch_set_aside: Vec::new(),
        not_replayed_notes: Vec::new(),
        publication_trust_issues: Vec::new(),
        temp_files: stikk_prikk::TempFiles::default(),
        warning_counts: stikk_prikk::WarningCounts::not_reported(),
        ref_publication_issues: Vec::new(),
        raw: "{}".to_string(),
    };
    // **prikk's own sentence, in the shape the suite measured** (RFC 084 decision 7, amended
    // 2026-12-14): it names the record, the key that signed it and the closed branch that reaches
    // it, which is why the row stikk drew beside it was dropped -- the three were on screen twice.
    report.closed_branch_set_aside = vec![stikk_prikk::ClosedBranchSetAside {
        code: "PRIKK-TRUST-CLOSED-BRANCH-SET-ASIDE".to_string(),
        object_type: "block".to_string(),
        object_id: "c".repeat(64),
        key_id: "ed25519-0f1e2d3c4b5a6978".to_string(),
        ref_name: "heads/old".to_string(),
        message: format!(
            "block {}, signed by ed25519-0f1e2d3c4b5a6978, which does not count here, is reached \
             only by closed branches (heads/old): set aside, still readable (`prikk extract --ref \
             heads/old <dir>`); writers refuse to build on it",
            "c".repeat(64)
        ),
    }];
    let text = draw(&VerifyView::Checked(Box::new(checked(report))), false);
    assert!(
        text.contains("prikk reports this repository sound"),
        "the verdict is prikk's, unchanged:\n{text}"
    );
    assert!(
        text.contains("1 record(s) only closed branches reach"),
        "the heading counts them:\n{text}"
    );
    assert!(
        text.contains("set aside, still readable"),
        "and says what the list is:\n{text}"
    );
    let folded = text.replace('\n', "");
    assert!(folded.contains("heads/old"), "the closed branch:\n{text}");
    assert!(
        folded.contains("ed25519-0f1e2d3c4b5a6978"),
        "the key that signed it:\n{text}"
    );
    assert!(
        folded.contains(&"c".repeat(32)),
        "the object itself:\n{text}"
    );
    assert!(
        folded.contains("prikk extract --ref heads/old"),
        "prikk's own sentence, whole:\n{text}"
    );
    // **Once, not twice** (amended 2026-12-14): the row stikk drew above prikk's sentence named
    // the same three things, so the object id was on screen twice. The sentence is now the row.
    let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    assert_eq!(
        squeezed.matches(&"c".repeat(64)).count(),
        1,
        "the 64-character id appears once:\n{text}"
    );
}

/// **One note, as prikk 0.71 writes it** (RFC 089 F1, `m71.txt` M4) -- prikk's own reason, whole,
/// and the block it is about.
fn rfc089_note(reached_by: stikk_prikk::ReachedBy) -> stikk_prikk::NotReplayedNote {
    stikk_prikk::NotReplayedNote {
        object_id: "072ff21772df37f5ee451ad934ffbfd34aa1f625bfd0edc66771cbe305d337fa".to_string(),
        object_type: stikk_prikk::NotReplayedObject::Block,
        reached_by,
        reason: "integrity error: format-2 Block \
                 072ff21772df37f5ee451ad934ffbfd34aa1f625bfd0edc66771cbe305d337fa state root does \
                 not match authoritative replay"
            .to_string(),
    }
}

/// A report carrying `notes`, sound unless `ok` says otherwise.
fn rfc089_view(ok: bool, notes: Vec<stikk_prikk::NotReplayedNote>) -> VerifyView {
    let conditions = if ok {
        Vec::new()
    } else {
        vec![("object-connectivity", "an object is referenced and absent")]
    };
    let VerifyView::Checked(mut view) = view(ok, conditions, all_evaluated()) else {
        unreachable!("the helper builds a checked verdict")
    };
    view.not_replayed = notes
        .iter()
        .map(|note| stikk_core::NotReplayedRow {
            reach: note.reached_by,
            short_id: note.object_id.chars().take(12).collect(),
            reason: note.reason.clone(),
        })
        .collect();
    VerifyView::Checked(view)
}

/// **RFC 089 §3: what prikk noted is drawn -- stikk's sentence, then prikk's reason** -- and the
/// verdict above it stays prikk's.
///
/// **The run that fails it:** the same report before the reader read the array, where
/// `not_replayed` is empty and this view draws the verdict alone -- which is what
/// `a_sound_repository_reads_as_sound_with_every_stage` still draws.
#[test]
fn rfc089_a_sound_verdict_says_what_prikk_noted() {
    let text = draw(
        &rfc089_view(
            true,
            vec![
                rfc089_note(stikk_prikk::ReachedBy::Received),
                rfc089_note(stikk_prikk::ReachedBy::Nothing),
            ],
        ),
        false,
    );
    let folded = prose(&text);
    assert!(
        folded.contains("prikk reports this repository sound"),
        "the verdict is prikk's, unchanged:\n{text}"
    );
    assert!(
        folded.contains("2 block(s) that don't replay, which nothing local reaches."),
        "the heading counts them:\n{text}"
    );
    assert!(
        folded.contains("prikk notes them and doesn't count them against the verdict."),
        "and says what prikk did with them:\n{text}"
    );
    assert!(
        folded.contains("Block 072ff21772df doesn't replay. Only received history reaches it."),
        "stikk's sentence for a received block:\n{text}"
    );
    assert!(
        folded.contains("Block 072ff21772df doesn't replay. Nothing reaches it."),
        "and for one nothing reaches:\n{text}"
    );
    assert!(
        folded.contains("integrity error: format-2 Block"),
        "prikk's reason, whole:\n{text}"
    );
    assert!(
        folded.contains("state root does not match authoritative replay"),
        "to its last word:\n{text}"
    );
}

/// **RFC 089 §3, the voice guard: prikk's reason is under prikk's label and stikk's sentence is
/// not** (`ER-02`, `C-T2b`).
///
/// prikk writes no sentence for a note, so stikk has one of its own here -- which is exactly the
/// shape that goes wrong if the two are run together or drawn under one label. **The run that
/// fails it:** stikk's sentence put under `prikk reported —` (`fails-without.sh`, §3's terminal
/// case).
#[test]
fn rfc089_the_notes_two_voices_are_labelled_in_the_terminal() {
    let text = draw(
        &rfc089_view(true, vec![rfc089_note(stikk_prikk::ReachedBy::Received)]),
        false,
    );
    let rows: Vec<&str> = text.lines().collect();
    let at = |needle: &str| {
        rows.iter()
            .position(|row| row.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is drawn:\n{text}"))
    };
    let claim = at("Only received history reaches it");
    // **The label itself, not the condition line.** `prikk reported no failed condition.` is drawn
    // above this one, and a search for *prikk reported* found that instead -- which is how this
    // assertion first failed, on a drawing that was right.
    let label = at(PRIKK_REPORTED);
    let reason = at("integrity error: format-2 Block");
    assert!(
        claim < label,
        "stikk's sentence comes first, above the label:\n{text}"
    );
    assert!(
        label < reason,
        "and prikk's reason is under the label that says whose words follow:\n{text}"
    );
    // **Never run together**: no row holds both voices.
    assert!(
        !rows
            .iter()
            .any(|row| row.contains("doesn't replay") && row.contains("integrity error")),
        "the two voices are two rows:\n{text}"
    );
}

/// **RFC 089 §3: a failed verdict keeps its notes** (`Checked::attached`'s rule).
///
/// prikk can note a block while failing the verdict for another reason; hiding the note under the
/// failure would be the same defect in the other direction.
#[test]
fn rfc089_a_failed_verdict_still_draws_its_notes() {
    let text = draw(
        &rfc089_view(false, vec![rfc089_note(stikk_prikk::ReachedBy::Nothing)]),
        false,
    );
    let folded = prose(&text);
    assert!(
        folded.contains("prikk reports 1 problem(s)"),
        "the verdict is prikk's:\n{text}"
    );
    assert!(
        folded.contains("1 block(s) that don't replay"),
        "and the note is still drawn:\n{text}"
    );
    assert!(
        folded.contains("Block 072ff21772df doesn't replay. Nothing reaches it."),
        "with its sentence:\n{text}"
    );
}
