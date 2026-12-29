//! Tests for the orientation operation (design TS-01/TS-02), driven by the scripted backend so no
//! prikk binary or repository is needed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::Path;

use stikk_model::{Binding, Capability, Readiness, RoleReadiness};
use stikk_prikk::{NullBackend, Orientation};

use super::*;

/// **The retirement is said, beside the role's own claim and not instead of it** (RFC 090 decision
/// 2, §2.4), and the id it names is the one prikk gave.
#[test]
fn a_retired_author_key_is_claimed_with_the_id_prikk_gave() {
    let backend = NullBackend::supported().with_readiness(stikk_prikk::ReadinessReport {
        readiness: Readiness {
            author: RoleReadiness::Known(Binding::Matches),
            maintainer: RoleReadiness::Known(Binding::Matches),
            read_only: false,
            author_retired: true,
        },
        author: stikk_prikk::RoleDetail {
            key_id: Some("ed25519-f9351bae8e9296a5".to_string()),
            ..stikk_prikk::RoleDetail::default()
        },
        maintainer: stikk_prikk::RoleDetail::default(),
    });
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert_eq!(
        view.retired_author_key_id.as_deref(),
        Some("ed25519-f9351bae8e9296a5")
    );
    let claims = view.signing_claims();
    assert!(claims.contains(&SigningClaim::AuthorRetired));
    // The author's own row is unchanged: the key material is fine, and saying it is "not ready"
    // would be false.
    assert!(claims.contains(&SigningClaim::Author(SigningWords::Ready)));
}

/// **The id is carried only when there is something to say.** The same session with nothing
/// retired makes no claim and keeps no id -- an id held for a key that was not retired is one a
/// front end could draw by mistake.
#[test]
fn nothing_retired_carries_no_id_and_makes_no_claim() {
    let backend = NullBackend::supported().with_readiness(stikk_prikk::ReadinessReport {
        readiness: Readiness {
            author: RoleReadiness::Known(Binding::Matches),
            maintainer: RoleReadiness::Known(Binding::Matches),
            read_only: false,
            author_retired: false,
        },
        author: stikk_prikk::RoleDetail {
            key_id: Some("ed25519-f9351bae8e9296a5".to_string()),
            ..stikk_prikk::RoleDetail::default()
        },
        maintainer: stikk_prikk::RoleDetail::default(),
    });
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert_eq!(view.retired_author_key_id, None);
    assert!(!view.signing_claims().contains(&SigningClaim::AuthorRetired));
}

/// **RFC 090 decision 2's sentence, word for word**, with the id as a name and prikk's own steps
/// left to prikk.
#[test]
fn the_retirement_sentence_is_decision_twos_words_and_points_at_prikk() {
    let pieces = author_retired_sentence("ed25519-f9351bae8e9296a5");
    assert_eq!(
        crate::flatten(&pieces),
        "Your author key ed25519-f9351bae8e9296a5 was retired in this repository, so prikk won't \
         sign a commit with it. prikk makes a new one, outside stikk: `prikk key status` says how."
    );
    // The id is a name, so each front end renders it under its own identifier rule.
    assert!(pieces.contains(&Piece::name("ed25519-f9351bae8e9296a5")));
    // **Nothing of prikk's key-making steps is repeated** (`ASM-3`, `DM-N1`): prikk's own refusal
    // names a seed path and `prikk key generate`, and both are prikk's to print.
    let said = crate::flatten(&pieces);
    assert!(!said.contains(".seed"), "{said}");
    assert!(!said.contains("key generate"), "{said}");
}

#[test]
fn orients_a_clean_repo_as_viewer_by_default() {
    // With no signing readiness in this test's environment, the session is a Viewer.
    let backend = NullBackend::supported();
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert!(view.prikk_supported);
    assert_eq!(view.queued_patches, 0);
    // The environment of the test host may or may not have PRIKK_* set; the capability is whatever
    // the readiness derives to, and it must be internally consistent.
    assert_eq!(view.capability, Capability::derive(view.readiness));
}

#[test]
fn surfaces_queue_depth_and_partial_tail() {
    let backend = NullBackend::supported().with_orientation(Orientation {
        interrupted_materialization: None,
        queued_patches: 5,
        queued_target: Some("heads/main".to_string()),
        main_ref_state: Some("abc".to_string()),
        trailing_partial_wal_bytes: 12,
        active_patch_warning: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    });
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert_eq!(view.queued_patches, 5);
    assert_eq!(view.queued_target.as_deref(), Some("heads/main"));
    assert_eq!(view.trailing_partial_wal_bytes, 12);
    assert_eq!(view.main_ref_state.as_deref(), Some("abc"));
}

#[test]
fn a_retired_format_refusal_propagates_with_its_class() {
    let backend =
        NullBackend::supported().with_orientation_refusal("repository is retired format 3");
    let err = orient(&backend, Path::new("/repo")).expect_err("refusal propagates");
    assert_eq!(err.class(), "refusal");
    assert!(err.to_string().contains("retired format 3"));
}

#[test]
fn an_unsupported_prikk_is_flagged_not_hidden() {
    let backend = NullBackend::supported().unsupported();
    let view = orient(&backend, Path::new("/repo")).expect("still orients read-only");
    assert!(!view.prikk_supported);
}

#[test]
fn validated_through_reflects_the_real_ceiling_never_a_hardcoded_copy() {
    // RFC 015: a hardcoded copy of this number in a renderer is exactly the staleness this field
    // exists to prevent (stikk-tui's Orientation view once said "0.30" after the real ceiling had
    // already moved to 31 — see stikk_prikk::version's own doc). Assert it comes from the shared
    // source, not a value this test also guesses.
    let backend = NullBackend::supported();
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert_eq!(
        view.validated_through,
        stikk_prikk::validated_ceiling_display()
    );
}

#[test]
fn a_prikk_below_0_32_does_not_persist_messages() {
    // `NullBackend::supported()`'s default (0.30.0) is deliberately below the boundary (RFC 015 F2).
    let backend = NullBackend::supported();
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert!(!view.prikk_persists_messages);
}

#[test]
fn a_prikk_at_or_above_0_32_persists_messages() {
    let backend = NullBackend::supported().with_version(0, 32, 0);
    let view = orient(&backend, Path::new("/repo")).expect("orients");
    assert!(view.prikk_persists_messages);
    let newer = NullBackend::supported().with_version(0, 33, 1);
    let view = orient(&newer, Path::new("/repo")).expect("orients");
    assert!(view.prikk_persists_messages);
}

// ---------------------------------------------------------------------------------------------
// The signing line's claims (Handoff C §3, A1)
// ---------------------------------------------------------------------------------------------

/// An Orientation view with a given readiness and no stale seed variable, for the claim tests.
fn with_readiness(readiness: stikk_model::Readiness) -> OrientationView {
    let backend = NullBackend::supported();
    let mut view = orient(&backend, Path::new("/repo")).expect("orients");
    view.readiness = readiness;
    view.stale_seed_variables = stikk_prikk::env::StaleSeedVariables {
        author: false,
        maintainer: false,
    };
    view
}

/// **Every state of [`RoleReadiness`] maps to a claim, for both roles** — and the two roles
/// differ in exactly one state, which is the whole reason the role is a parameter.
#[test]
fn every_readiness_has_a_claim_for_each_role() {
    use SigningWords as W;
    let every = [
        (RoleReadiness::NotReady, W::NotReady, W::NotReady),
        (
            RoleReadiness::Unknown,
            W::PresentUnverified,
            W::PresentAdoptionUnknown,
        ),
        (RoleReadiness::Unverifiable, W::CannotTell, W::CannotTell),
        (RoleReadiness::Known(Binding::Matches), W::Ready, W::Ready),
        (
            RoleReadiness::Known(Binding::Unrecorded),
            W::ReadyNotYetBound,
            W::ReadyNotYetBound,
        ),
        (
            RoleReadiness::Known(Binding::NotAdopted),
            W::PresentNotAdopted,
            W::PresentNotAdopted,
        ),
        (
            RoleReadiness::Known(Binding::Mismatch),
            W::PresentMismatch,
            W::PresentMismatch,
        ),
        (
            RoleReadiness::Known(Binding::Absent),
            W::NotReady,
            W::NotReady,
        ),
    ];
    let mut differ = 0;
    for (readiness, author, maintainer) in every {
        assert_eq!(
            SigningWords::of(readiness, SigningRole::Author),
            author,
            "the AUTHOR claim for {readiness:?}"
        );
        assert_eq!(
            SigningWords::of(readiness, SigningRole::Maintainer),
            maintainer,
            "the MAINTAINER claim for {readiness:?}"
        );
        if author != maintainer {
            differ += 1;
        }
    }
    assert_eq!(
        differ, 1,
        "the two roles differ in exactly one state, and it is prikk <= 0.39's `Unknown`"
    );
}

/// **Both roles are always claimed, in that order, and nothing else is claimed by default.**
#[test]
fn the_signing_line_always_claims_both_roles_and_no_more() {
    let view = with_readiness(stikk_model::Readiness {
        author: RoleReadiness::Known(Binding::Matches),
        maintainer: RoleReadiness::Known(Binding::Matches),
        read_only: false,
        author_retired: false,
    });
    assert_eq!(
        view.signing_claims(),
        vec![
            SigningClaim::Author(SigningWords::Ready),
            SigningClaim::Maintainer(SigningWords::Ready),
        ]
    );
}

/// A read-only session says so, after both roles.
#[test]
fn a_read_only_session_is_claimed_after_the_roles() {
    let view = with_readiness(stikk_model::Readiness {
        author: RoleReadiness::NotReady,
        maintainer: RoleReadiness::NotReady,
        read_only: true,
        author_retired: false,
    });
    assert_eq!(view.signing_claims().last(), Some(&SigningClaim::ReadOnly));
}

/// **`CannotTell` on either role carries its cause and its fix** — once, not twice.
#[test]
fn an_unverifiable_role_claims_why_once() {
    for readiness in [
        stikk_model::Readiness {
            author: RoleReadiness::Unverifiable,
            maintainer: RoleReadiness::NotReady,
            read_only: false,
            author_retired: false,
        },
        stikk_model::Readiness {
            author: RoleReadiness::NotReady,
            maintainer: RoleReadiness::Unverifiable,
            read_only: false,
            author_retired: false,
        },
        stikk_model::Readiness {
            author: RoleReadiness::Unverifiable,
            maintainer: RoleReadiness::Unverifiable,
            read_only: false,
            author_retired: false,
        },
    ] {
        let claims = with_readiness(readiness).signing_claims();
        assert_eq!(
            claims
                .iter()
                .filter(|claim| **claim == SigningClaim::WhyUnknown)
                .count(),
            1,
            "{readiness:?} claims the cause exactly once"
        );
    }
}

/// A readiness neither role can tell about claims no cause: there is nothing to explain.
#[test]
fn a_readiness_that_can_be_told_claims_no_cause() {
    let claims = with_readiness(stikk_model::Readiness {
        author: RoleReadiness::Known(Binding::Matches),
        maintainer: RoleReadiness::Unknown,
        read_only: false,
        author_retired: false,
    })
    .signing_claims();
    assert!(!claims.contains(&SigningClaim::WhyUnknown));
}

/// **A stale seed variable is claimed last**, after the roles and any cause.
#[test]
fn a_stale_seed_variable_is_claimed_last() {
    let mut view = with_readiness(stikk_model::Readiness {
        author: RoleReadiness::Unverifiable,
        maintainer: RoleReadiness::Unverifiable,
        read_only: true,
        author_retired: false,
    });
    view.stale_seed_variables = stikk_prikk::env::StaleSeedVariables {
        author: true,
        maintainer: false,
    };
    assert_eq!(
        view.signing_claims(),
        vec![
            SigningClaim::Author(SigningWords::CannotTell),
            SigningClaim::Maintainer(SigningWords::CannotTell),
            SigningClaim::ReadOnly,
            SigningClaim::WhyUnknown,
            SigningClaim::StaleSeed,
        ]
    );
}

/// **Whether stikk validated this prikk, and the order the two flags are asked in** (Handoff C
/// §3, A3).
///
/// Asking `prikk_validated` first would report a prikk below the floor as merely unvalidated,
/// which is the order both front ends wrote out for themselves.
#[test]
fn the_support_claim_asks_the_floor_before_the_ceiling() {
    let backend = NullBackend::supported();
    let mut view = orient(&backend, Path::new("/repo")).expect("orients");
    view.prikk_supported = true;
    view.prikk_validated = true;
    assert_eq!(view.support(), PrikkSupport::Supported);

    view.prikk_validated = false;
    view.validated_through = "0.59".to_string();
    assert_eq!(
        view.support(),
        PrikkSupport::NotValidated("0.59".to_string()),
        "above the ceiling it runs, and carries the ceiling it did validate through"
    );

    // **Below the floor it is unsupported, whatever the other flag says.**
    view.prikk_supported = false;
    assert_eq!(view.support(), PrikkSupport::OutsideTheRange);
    view.prikk_validated = true;
    assert_eq!(view.support(), PrikkSupport::OutsideTheRange);
}

/// **The lead-in fits the number of routes** (RFC 078 decision 2).
///
/// prikk 0.63 made `interrupted_materialization.routes` hold **the one command the marker names**,
/// where it held two on the current branch. *"… then run one of:"* over a single command asks the
/// reader to choose between one thing; and the one-route form over two would hide the second.
///
/// **The count decides it, not the version**, which is why there is no band here: 0.63 still sends
/// two where the marker names no target, and every prikk from 0.43 sends two on the current
/// branch.
///
/// **The run that fails it:** before this, one constant answered both — *"run one of:"* — so the
/// first assertion below failed at 0.63 with prikk's single route beneath it (measured in the
/// report's `lead-in.txt`).
#[test]
fn rfc078_the_lead_in_fits_the_number_of_routes() {
    let one = vec!["prikk branch switch heads/main".to_string()];
    let two = vec![
        "prikk checkout --patch-materialize --ref heads/main".to_string(),
        "prikk branch switch heads/main".to_string(),
    ];

    assert_eq!(
        interrupted_lead_in(&one),
        "A checkout or branch switch stopped part-way. Move aside any file it named, then run:",
        "one route: `run:`, and nothing to choose between"
    );
    assert_eq!(
        interrupted_lead_in(&two),
        "A checkout or branch switch stopped part-way. Move aside any file it named, then run one \
         of:",
        "two routes: `run one of:`"
    );
    // **Three or more is the same form as two** — prikk has never sent three, and the plural form
    // is right for any number above one, so a longer list needs no third wording.
    let three = vec![
        "prikk a".to_string(),
        "prikk b".to_string(),
        "prikk c".to_string(),
    ];
    assert_eq!(interrupted_lead_in(&three), interrupted_lead_in(&two));

    // **Both forms open with the same clause**, so the two are one fact worded for its list and
    // never two accounts of what happened. The clause is the sentence form's too
    // (`interrupted_sentence`), which is what the commit card shows.
    let opening = "A checkout or branch switch stopped part-way. Move aside any file it named,";
    assert!(interrupted_lead_in(&one).starts_with(opening));
    assert!(interrupted_lead_in(&two).starts_with(opening));
    assert!(interrupted_sentence(&one).starts_with(opening));
}

/// **RFC 079 decision 3: what this prikk does with a commit message is core's claim**, not a
/// renderer's reading of a flag — both variants, from the flag the view carries.
#[test]
fn rfc079_the_message_fate_is_a_claim_core_names() {
    assert_eq!(message_fate(true), MessageFate::Stored);
    assert_eq!(message_fate(false), MessageFate::Discarded);
    // The flag itself comes from the band, so the two agree by construction: a prikk at or above
    // `MESSAGES_PERSIST_MIN` keeps the message.
    assert_eq!(MESSAGES_PERSIST_MIN, (0, 32, 0));
}
