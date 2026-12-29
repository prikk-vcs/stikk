//! Tests for the trust read and the bundle cards' sealer row (RFC 054).
//!
//! The keys below are prikk 0.54.1's own, from
//! `.git-exclude/reports/054-trust-read/measure054-0.54.txt`: `setup`'s own maintainer key and a
//! collaborator's, adopted after it.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use crate::confirm::Seen;
use stikk_prikk::{NullBackend, TrustedKey};

use super::*;

const MINE_ID: &str = "ed25519-31f369d3abb7f64c";
const MINE_KEY: &str = "31f369d3abb7f64cd2cf70be31158181e361f25444d8de122cdff59389e7e946";
const THEIRS_ID: &str = "ed25519-9c0a44b1d2e3f501";
const THEIRS_KEY: &str = "9c0a44b1d2e3f5012b7c0a4e55d2117ab3340ef6627c118e2b4a9d0cf3e21847";

fn key(id: &str, public: &str) -> TrustedKey {
    TrustedKey {
        key_id: id.to_string(),
        public_key: public.to_string(),
        defect: None,
        defect_message: None,
    }
}

/// The same key, with prikk's defect and prikk's sentence for it (RFC 077 decision 2).
fn defective_key(id: &str, public: &str, defect: &str, message: &str) -> TrustedKey {
    TrustedKey {
        defect: Some(defect.to_string()),
        defect_message: Some(message.to_string()),
        ..key(id, public)
    }
}

/// `key status`'s answer for the MAINTAINER role, with `id` and `public` as prikk reports them.
fn readiness_for(id: &str, public: &str) -> stikk_prikk::ReadinessReport {
    stikk_prikk::ReadinessReport {
        readiness: stikk_model::Readiness::none(),
        author: stikk_prikk::RoleDetail::default(),
        maintainer: stikk_prikk::RoleDetail {
            key_id: Some(id.to_string()),
            public_key: Some(public.to_string()),
            ..stikk_prikk::RoleDetail::default()
        },
    }
}

/// A backend at the ceiling that lists `keys` and reports `MINE_*` as the maintainer role.
fn trusting(keys: Vec<TrustedKey>) -> NullBackend {
    NullBackend::supported()
        .with_version(0, 55, 0)
        .with_trusted_keys(keys)
        .with_readiness(readiness_for(MINE_ID, MINE_KEY))
}

fn rows(backend: &NullBackend) -> Vec<TrustRow> {
    match read(backend, Path::new("/repo")).expect("the read answers") {
        TrustView::Listed { rows, .. } => rows,
        other => panic!("expected a list, got {other:?}"),
    }
}

/// **Yours needs the id *and* the public key** (RFC 054 §7 trap 3).
#[test]
fn yours_is_marked_only_when_both_halves_match() {
    let listed = rows(&trusting(vec![
        key(MINE_ID, MINE_KEY),
        key(THEIRS_ID, THEIRS_KEY),
    ]));
    assert_eq!(listed.len(), 2);
    assert!(listed[0].yours, "setup's own key");
    assert!(!listed[1].yours, "the collaborator's");
    // **Order is prikk's**, which is adoption order.
    assert_eq!(listed[0].key_id, MINE_ID);
    assert_eq!(listed[1].key_id, THEIRS_ID);
}

/// **An id is a label anyone can choose.** A row carrying your id under someone else's public
/// key is not yours, and marking it so would be the one mistake this view exists to prevent.
#[test]
fn your_id_under_another_key_is_not_yours() {
    let listed = rows(&trusting(vec![key(MINE_ID, THEIRS_KEY)]));
    assert!(
        !listed[0].yours,
        "the id matches and the key does not — that is someone else"
    );
    // And the mirror: your key under another id is not yours either.
    let listed = rows(&trusting(vec![key(THEIRS_ID, MINE_KEY)]));
    assert!(!listed[0].yours);
}

/// **A failed `key status` costs the marking and nothing else** (RFC 035 A3's rule).
#[test]
fn an_unreadable_key_status_leaves_the_list_whole_and_unmarked() {
    let backend = NullBackend::supported()
        .with_version(0, 55, 0)
        .with_trusted_keys(vec![key(MINE_ID, MINE_KEY)])
        .with_readiness_refusal("prikk could not read the key directory");
    match read(&backend, Path::new("/repo")).expect("the list still answers") {
        TrustView::Listed {
            rows,
            own_key_unknown,
        } => {
            assert_eq!(
                rows.len(),
                1,
                "the list is prikk's and does not depend on it"
            );
            assert!(!rows[0].yours, "nothing is marked");
            assert_eq!(own_key_unknown.as_deref(), Some(OWN_KEY_UNKNOWN));
        }
        other => panic!("expected a list, got {other:?}"),
    }
}

/// **prikk's defect becomes core's claim, and the key stays listed** (RFC 077 decision 2).
///
/// The sentence is prikk 0.62.0's own, from
/// `.git-exclude/reports/077-prikk-0-62-rebaseline/evidence/defect.txt`.
#[test]
fn a_key_prikk_marks_is_listed_with_prikks_sentence() {
    const PRIKKS_WORDS: &str = "ed25519-d7835618377a6b6b has the shape of a fingerprint but is \
                                not this key's own id, which is ed25519-ba87c2bb58dcf5fd; what it \
                                signed verifies as before, and a reader may take the id for a \
                                fingerprint";
    let listed = rows(&trusting(vec![
        key(MINE_ID, MINE_KEY),
        defective_key(
            THEIRS_ID,
            THEIRS_KEY,
            "id-looks-derived-but-is-not-the-keys",
            PRIKKS_WORDS,
        ),
    ]));
    assert_eq!(
        listed.len(),
        2,
        "**the key is not hidden**: prikk still trusts it, and hiding it would be a second untruth"
    );
    assert_eq!(listed[0].soundness, KeySoundness::Sound);
    assert_eq!(
        listed[1].soundness,
        KeySoundness::Defective(PRIKKS_WORDS.to_string()),
        "prikk's words, verbatim -- stikk writes no sentence of its own here"
    );
}

/// **A defect is not part of *yours***: the two halves still decide that, and a key marked by
/// prikk that is yours is still said to be yours -- with prikk's sentence under it.
#[test]
fn a_defect_changes_nothing_about_whose_key_it_is() {
    let listed = rows(&trusting(vec![defective_key(
        MINE_ID,
        MINE_KEY,
        "id-looks-derived-but-is-not-the-keys",
        "prikk's sentence",
    )]));
    assert!(listed[0].yours, "both halves match: it is still yours");
    assert_eq!(
        listed[0].soundness,
        KeySoundness::Defective("prikk's sentence".to_string())
    );
}

/// **Below 0.61, every key is sound** -- not because stikk checked a version, but because a prikk
/// that says nothing about a defect has said nothing (the reader's own rule).
#[test]
fn a_prikk_that_says_nothing_about_a_defect_leaves_every_key_sound() {
    let listed = rows(&trusting(vec![
        key(MINE_ID, MINE_KEY),
        key(THEIRS_ID, THEIRS_KEY),
    ]));
    assert!(
        listed
            .iter()
            .all(|row| row.soundness == KeySoundness::Sound)
    );
}

/// An empty list is an answer: a repository made with `init` alone.
#[test]
fn a_repository_that_adopted_nothing_lists_nothing() {
    match read(&trusting(Vec::new()), Path::new("/repo")).expect("an empty list answers") {
        TrustView::Listed { rows, .. } => assert!(rows.is_empty()),
        other => panic!("expected a list, got {other:?}"),
    }
}

/// **Below the band, stikk's own sentence**, and the band is named.
#[test]
fn below_the_band_the_view_says_so() {
    let backend = NullBackend::supported().with_version(0, 53, 0);
    match read(&backend, Path::new("/repo")).expect("below the band is an answer") {
        TrustView::Unavailable(reason) => {
            assert_eq!(reason, trust_unavailable(53));
            assert!(reason.contains("0.54"), "{reason}");
        }
        other => panic!("expected unavailable, got {other:?}"),
    }
}

/// **A refused list is prikk's words, and nothing else is shown.**
#[test]
fn a_refused_list_carries_prikks_message_verbatim() {
    let backend = NullBackend::supported()
        .with_version(0, 55, 0)
        .with_trusted_keys_refusal("integrity error: the trust store is unreadable");
    match read(&backend, Path::new("/repo")).expect("a refusal is an answer, not a panic") {
        TrustView::Failed(message) => assert!(
            message.contains("the trust store is unreadable"),
            "prikk's words: {message}"
        ),
        other => panic!("expected a failure, got {other:?}"),
    }
}

// ---------------------------------------------------------------- the sealer row

fn judged(backend: &NullBackend, ids: &[&str]) -> Vec<Sealer> {
    let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
    match sealers(backend, Path::new("/repo"), &ids, None) {
        SealerTrustRead::Judged(sealers) => sealers,
        other => panic!("expected judged sealers, got {other:?}"),
    }
}

/// **The three answers**, from one read (RFC 054 decision 3, as amended) — and each says what
/// the id *names*, because that is all a bundle records.
#[test]
fn a_sealer_names_your_key_a_trusted_key_or_nothing_this_repository_adopted() {
    let backend = trusting(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let out = judged(&backend, &[MINE_ID, THEIRS_ID, "ed25519-0000000000000000"]);
    assert_eq!(out[0].trust, SealerTrust::NamesYourKey);
    assert_eq!(out[1].trust, SealerTrust::NamesATrustedKey);
    assert_eq!(out[2].trust, SealerTrust::NotTrusted);
    // prikk's ids, in prikk's order, unrewritten.
    assert_eq!(out[0].key_id, MINE_ID);
    assert_eq!(out[2].key_id, "ed25519-0000000000000000");
    for sealer in &out {
        assert!(!sealer.trust.sentence().is_empty());
    }
}

/// **A failed read says so for every id**, and says nothing else.
#[test]
fn a_failed_trust_read_leaves_every_sealer_unknown() {
    let backend = NullBackend::supported()
        .with_version(0, 55, 0)
        .with_trusted_keys_refusal("integrity error: the trust store is unreadable");
    let out = judged(&backend, &[MINE_ID, THEIRS_ID]);
    assert!(out.iter().all(|s| s.trust == SealerTrust::Unknown));
    assert_eq!(
        out[0].trust.sentence(),
        "whether this repository trusts it could not be read"
    );
}

/// **Below the band the card says nothing extra at all** (decision 4) — not *could not be read*,
/// which would report a limit of stikk's own as if it had tried and failed.
#[test]
fn below_the_band_the_sealer_row_is_0_16_0s() {
    let backend = NullBackend::supported().with_version(0, 53, 0);
    let ids = vec![MINE_ID.to_string()];
    assert_eq!(
        sealers(&backend, Path::new("/repo"), &ids, None),
        SealerTrustRead::Unavailable
    );
    assert!(
        SealerTrustRead::Unavailable.judged().is_empty(),
        "nothing is added beside prikk's id and note"
    );
}

/// **No guard**: an untrusted sealer does not stop anything (decision 3). This is the shape of
/// that promise — `sealers` returns an answer and never an error, and nothing in it is a block.
#[test]
fn an_untrusted_sealer_is_an_answer_and_not_a_refusal() {
    let backend = trusting(Vec::new());
    let out = judged(&backend, &[THEIRS_ID]);
    assert_eq!(out[0].trust, SealerTrust::NotTrusted);
    assert_eq!(
        out[0].trust.sentence(),
        "not trusted by this repository",
        "a statement, not a reason to decline"
    );
}

/// **Which answers oblige the card to say what a name is worth.** The sentence follows the
/// rows wherever one of them names an adopted key, and not where none does: an id nobody has
/// adopted makes no claim for it to qualify.
#[test]
fn the_sentence_follows_the_rows_that_name_an_adopted_key() {
    let backend = trusting(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    for (tag, ids, want) in [
        ("yours", vec![MINE_ID], true),
        ("theirs", vec![THEIRS_ID], true),
        (
            "one of each",
            vec!["ed25519-0000000000000000", THEIRS_ID],
            true,
        ),
        ("none adopted", vec!["ed25519-0000000000000000"], false),
    ] {
        let ids: Vec<String> = ids.iter().map(ToString::to_string).collect();
        assert_eq!(
            sealers(&backend, Path::new("/repo"), &ids, None).names_an_adopted_key(),
            want,
            "{tag}"
        );
    }
    // Below the band and after a failed read there are no claims either.
    assert!(!SealerTrustRead::Unavailable.names_an_adopted_key());
    let refused = NullBackend::supported()
        .with_version(0, 55, 0)
        .with_trusted_keys_refusal("integrity error: the trust store is unreadable");
    let ids = vec![MINE_ID.to_string()];
    assert!(!sealers(&refused, Path::new("/repo"), &ids, None).names_an_adopted_key());
    // The sentence itself names no repository text, and says where the check happens.
    assert!(NAMES_BUT_DOES_NOT_PROVE.contains("Verify"));
}

/// **No key material anywhere in what this module produces** (`NFR-S03`, §7 trap 1).
#[test]
fn nothing_here_carries_a_seed_or_a_path() {
    let backend = trusting(vec![key(MINE_ID, MINE_KEY)]);
    let view = read(&backend, Path::new("/repo")).expect("the read answers");
    let rendered = format!("{view:?}");
    for forbidden in ["seed", "Seed", "SEED", ".config", "/home/", "path"] {
        assert!(
            !rendered.contains(forbidden),
            "the view must carry no {forbidden}: {rendered}"
        );
    }
}

// ============================================================ RFC 056: adopt and remove

/// A third key, neither yours nor the collaborator's — the one an adopt brings in.
const NEW_ID: &str = "ed25519-6762b6359a650c0a";
const NEW_KEY: &str = "6762b6359a650c0a5acaa723a5fc2ad78b354fcac296495b9cbf46c0d32a3f7f";

/// A backend that lists `keys`, reports `MINE_*` as the maintainer role, and answers both
/// writes with prikk's own lines.
fn writing(keys: Vec<TrustedKey>) -> NullBackend {
    trusting(keys).with_trust_write(vec![
        "trusted maintainer key: ed25519-6762b6359a650c0a".to_string(),
        "adopted maintainer keys: 2".to_string(),
    ])
}

/// An operator who may write. Every guard below must decline on its own terms, not on this.
fn operator() -> stikk_model::Readiness {
    stikk_model::Readiness {
        read_only: false,
        author_retired: false,
        ..stikk_model::Readiness::none()
    }
}

fn adopt(backend: &NullBackend, id: &str, key: &str) -> AdoptPreview {
    adopt_preview(backend, Path::new("/repo"), operator(), id, key).expect("the preview answers")
}

fn remove(backend: &NullBackend, id: &str) -> RemovePreview {
    remove_preview(backend, Path::new("/repo"), operator(), id).expect("the preview answers")
}

fn armed_adopt(backend: &NullBackend, id: &str, key: &str) -> crate::TrustToken {
    match adopt(backend, id, key) {
        AdoptPreview::Ready { token } => *token,
        other => panic!("expected an armed adopt, got {other:?}"),
    }
}

fn armed_remove(backend: &NullBackend, id: &str) -> crate::TrustToken {
    match remove(backend, id) {
        RemovePreview::Ready { token } => *token,
        other => panic!("expected an armed removal, got {other:?}"),
    }
}

// ---------------------------------------------------------------- what stikk checks itself

/// **The input checks are stikk's own sentences**, so a prompt can stay open (decision 2) — and
/// **nothing is spawned** for any of them.
#[test]
fn a_malformed_key_or_id_is_declined_before_prikk_is_asked() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    for (what, id, public, want) in [
        ("short", NEW_ID, &NEW_KEY[..63], PUBLIC_KEY_SHAPE),
        ("long", NEW_ID, &format!("{NEW_KEY}a")[..], PUBLIC_KEY_SHAPE),
        ("not hex", NEW_ID, &"z".repeat(64)[..], PUBLIC_KEY_SHAPE),
        (
            "upper case",
            NEW_ID,
            &NEW_KEY.to_uppercase()[..],
            PUBLIC_KEY_SHAPE,
        ),
        ("empty id", "", NEW_KEY, KEY_ID_SHAPE),
        ("a space in the id", "ed25519 6762", NEW_KEY, KEY_ID_SHAPE),
        (
            "a control character",
            "ed25519-\u{7}x",
            NEW_KEY,
            KEY_ID_SHAPE,
        ),
    ] {
        match adopt(&backend, id, public) {
            AdoptPreview::Blocked(said) => assert_eq!(said, want, "{what}"),
            other => panic!("{what}: expected a block, got {other:?}"),
        }
    }
    assert_eq!(backend.trust_add_calls(), 0);
    assert_eq!(backend.trust_remove_calls(), 0);
}

/// **A pasted key carries whatever the terminal put around it**, and that is not a malformed
/// key: the check trims first (decision 2).
#[test]
fn a_pasted_key_is_trimmed_rather_than_refused() {
    assert_eq!(
        check_public_key(&format!("  {NEW_KEY}\n")).expect("trimmed"),
        NEW_KEY
    );
    assert_eq!(
        check_key_id("  ed25519-abc  ").expect("trimmed"),
        "ed25519-abc"
    );
}

/// **prikk's own default id, which stikk computes** (F3): `ed25519-` and the first 16 characters
/// of the public key — checked against the measured pairs.
#[test]
fn the_default_id_is_prikks_own_rule() {
    for (public, id) in [
        (MINE_KEY, MINE_ID),
        (THEIRS_KEY, THEIRS_ID),
        (NEW_KEY, NEW_ID),
    ] {
        assert_eq!(default_key_id(public), id, "{public}");
    }
}

// ---------------------------------------------------------------- the adopt guards

/// **An id adopted with this very key** declines, and spawns no `add` (decision 2).
#[test]
fn adopting_a_key_this_repository_already_trusts_is_declined_without_writing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    match adopt(&backend, THEIRS_ID, THEIRS_KEY) {
        AdoptPreview::Blocked(said) => assert_eq!(said, ALREADY_TRUSTED),
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_add_calls(), 0);
}

/// The shared card's heading for a key-id conflict, named rather than transcribed.
fn stikk_core_two_keys_heading() -> &'static str {
    super::TWO_KEYS_ONE_ID_HEADING
}

/// **An id adopted with a *different* key is the security event** (decision 4), carrying both
/// public keys so a reader can see they differ — and it is **not a confirmation**: no token
/// comes back, and no `add` was spawned.
#[test]
fn a_different_key_under_a_known_id_is_the_security_event_with_both_keys() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    match adopt(&backend, THEIRS_ID, NEW_KEY) {
        AdoptPreview::TwoKeys(warning) => {
            // **The shared card's rows** (RFC 063 decision 8), which this caller is the only
            // one able to fill with both public keys.
            assert_eq!(warning.heading, stikk_core_two_keys_heading());
            let rows: Vec<(&str, &str)> = warning
                .rows
                .iter()
                .map(|row| (row.label, row.value.as_str()))
                .collect();
            assert_eq!(
                rows,
                vec![
                    ("key id", THEIRS_ID),
                    ("already trusted", THEIRS_KEY),
                    ("offered now", NEW_KEY),
                ]
            );
            assert_ne!(THEIRS_KEY, NEW_KEY, "the whole point of the card");
            assert_eq!(warning.body, vec![TWO_KEYS_ONE_ID]);
            assert_eq!(warning.detail, None, "stikk answered this one itself");
        }
        other => panic!("expected the security event, got {other:?}"),
    }
    assert_eq!(backend.trust_add_calls(), 0);
    // stikk's own words, and no id inside them: the card draws the id as its own row.
    assert!(TWO_KEYS_ONE_ID.contains("Two keys cannot share an id"));
    assert!(!TWO_KEYS_ONE_ID.contains("ed25519-"));
}

/// **Below the band, nothing is offered and nothing is spawned** (decision 1).
#[test]
fn below_the_band_both_previews_decline_and_spawn_nothing() {
    let backend = NullBackend::supported().with_version(0, 53, 0);
    let minor_said = trust_unavailable(53);
    match adopt(&backend, NEW_ID, NEW_KEY) {
        AdoptPreview::Blocked(said) => assert_eq!(said, minor_said),
        other => panic!("expected a block, got {other:?}"),
    }
    match remove(&backend, MINE_ID) {
        RemovePreview::Blocked(said) => assert_eq!(said, minor_said),
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_add_calls(), 0);
    assert_eq!(backend.trust_remove_calls(), 0);
}

/// **Read-only declines both**, in the gate's own words and before anything is read.
#[test]
fn read_only_declines_both_previews() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let read_only = stikk_model::Readiness {
        read_only: true,
        author_retired: false,
        ..stikk_model::Readiness::none()
    };
    let said = match adopt_preview(&backend, Path::new("/repo"), read_only, NEW_ID, NEW_KEY)
        .expect("a decline is an answer")
    {
        AdoptPreview::Blocked(said) => said,
        other => panic!("expected a block, got {other:?}"),
    };
    assert!(said.contains("read-only"), "{said}");
    match remove_preview(&backend, Path::new("/repo"), read_only, THEIRS_ID)
        .expect("a decline is an answer")
    {
        RemovePreview::Blocked(said) => assert!(said.contains("read-only"), "{said}"),
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_add_calls(), 0);
    assert_eq!(backend.trust_remove_calls(), 0);
}

// ---------------------------------------------------------------- the adopt card

/// **The card says what adopting means, where the key came from, and what follows** — with the
/// typed evidence being the key id (§7 trap 1).
#[test]
fn the_adopt_card_carries_both_values_the_two_sentences_and_the_consequence() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let summary = token.summary();
    assert_eq!(summary.operation, ADOPT_OPERATION);
    assert_eq!(summary.capability, None, "neither write consumes a key");
    assert_eq!(summary.target_name.as_deref(), Some(NEW_ID));
    let rows: Vec<(Option<&str>, &str)> = summary
        .target_ids
        .iter()
        .map(|row| (row.role, row.id.as_str()))
        .collect();
    assert_eq!(rows, vec![(Some("key id"), NEW_ID)]);
    assert_eq!(summary.consequence, ADOPT_CONSEQUENCE);
    // **The public key is an aside's body**, because that is what wraps: measured at 80
    // columns, a target row drawn unwrapped clipped a 64-character key mid-value.
    assert_eq!(summary.asides[0].before, "the public key");
    assert_eq!(
        summary.asides[0].body,
        vec![
            NEW_KEY.to_string(),
            WHAT_TRUST_MEANS.to_string(),
            WHERE_TO_GET_THE_KEY.to_string()
        ]
    );
    // The id is this key's own default, so no notice.
    assert!(summary.notices.is_empty(), "{:?}", summary.notices);
    // And the consequence names nothing (RFC 044 C1).
    assert!(!summary.consequence.contains("ed25519-"));
}

/// **The notice appears exactly when the id is not the key's default** (F3).
#[test]
fn the_default_id_notice_appears_only_for_an_id_the_key_did_not_derive() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    let chosen = "ed25519-2222222222222222";
    let token = armed_adopt(&backend, chosen, NEW_KEY);
    let summary = token.summary();
    assert_eq!(summary.notices.len(), 1, "{:?}", summary.notices);
    assert!(summary.notices[0].contains(NEW_ID), "it names the default");
    assert!(
        summary.notices[0].contains("ask them"),
        "{:?}",
        summary.notices
    );
    // And the default-id case has none, which the test above also pins.
    let plain_token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let plain = plain_token.summary();
    assert!(plain.notices.is_empty());
}

// ---------------------------------------------------------------- the remove guards and card

/// **An id that is not adopted** declines, and spawns no `remove` (decision 3).
#[test]
fn removing_a_key_that_is_not_adopted_is_declined_without_writing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    match remove(&backend, NEW_ID) {
        RemovePreview::Blocked(said) => assert_eq!(said, NO_LONGER_TRUSTED),
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_remove_calls(), 0);
}

/// **A list of one** declines with what to do instead — prikk refuses it (F4), and stikk says so
/// before asking.
#[test]
fn removing_the_only_key_is_declined_without_writing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    match remove(&backend, MINE_ID) {
        RemovePreview::Blocked(said) => assert_eq!(said, LAST_KEY),
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_remove_calls(), 0);
}

/// **The Verify notice is always there, and the "yours" notice only for your own key** — which
/// needs id **and** public key to match (RFC 054's rule).
#[test]
fn the_remove_card_warns_about_verify_and_marks_your_own_key() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let theirs_token = armed_remove(&backend, THEIRS_ID);
    let theirs = theirs_token.summary();
    assert_eq!(theirs.notices, vec![REMOVE_MAY_FAIL_VERIFY.to_string()]);
    assert_eq!(theirs.consequence, REMOVE_CONSEQUENCE);
    assert_eq!(theirs.target_name.as_deref(), Some(THEIRS_ID));

    let mine_token = armed_remove(&backend, MINE_ID);
    let mine = mine_token.summary();
    assert_eq!(
        mine.notices,
        vec![
            REMOVE_MAY_FAIL_VERIFY.to_string(),
            REMOVE_YOUR_OWN.to_string()
        ]
    );
}

/// **A failed `key status` costs only the "yours" notice** (RFC 035 A3's rule): the removal
/// itself does not depend on knowing whose key this is.
#[test]
fn a_failed_key_status_costs_only_the_your_own_key_notice() {
    let backend = trusting(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)])
        .with_readiness_refusal("integrity error: the key directory is unreadable");
    let token = armed_remove(&backend, MINE_ID);
    let summary = token.summary();
    assert_eq!(
        summary.notices,
        vec![REMOVE_MAY_FAIL_VERIFY.to_string()],
        "the card still warns about Verify"
    );
}

// ---------------------------------------------------------------- the typed evidence

/// **Typed evidence is the key id, matched exactly** (§7 trap 1): an explicit yes, a near miss
/// and empty input are all refused, and **no write is spawned** by any of them.
#[test]
fn only_the_typed_key_id_confirms_either_write() {
    for near in [
        Evidence::ExplicitYes(Seen::WholeCard),
        Evidence::TypedName(String::new(), Seen::WholeCard),
        Evidence::TypedName("ed25519-6762b6359a650c0".to_string(), Seen::WholeCard),
        Evidence::TypedName(format!("{NEW_ID} "), Seen::WholeCard),
        Evidence::TypedName(MINE_ID.to_string(), Seen::WholeCard),
    ] {
        let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
        let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
        let err = adopt_confirm_and_execute(
            &backend,
            Path::new("/repo"),
            token,
            operator(),
            near.clone(),
            NEW_ID,
            NEW_KEY,
        )
        .expect_err("not the typed id");
        assert_eq!(err.class(), "declined", "{near:?}: {err}");
        assert_eq!(backend.trust_add_calls(), 0, "{near:?}");

        let token = armed_remove(&backend, THEIRS_ID);
        let err = remove_confirm_and_execute(
            &backend,
            Path::new("/repo"),
            token,
            operator(),
            near.clone(),
            THEIRS_ID,
        )
        .expect_err("not the typed id");
        assert_eq!(err.class(), "declined", "{near:?}: {err}");
        assert_eq!(backend.trust_remove_calls(), 0, "{near:?}");
    }
}

/// **A stale change token refuses**, as every other confirmation does.
#[test]
fn a_stale_preview_refuses_and_writes_nothing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let moved = backend
        .clone()
        .with_change_token(stikk_model::ChangeToken::compose(
            [("heads/main", "1".repeat(64).as_str())],
            0,
            None,
            &stikk_model::CurrentBranch::NotReported,
        ));
    let err = adopt_confirm_and_execute(
        &moved,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
        NEW_ID,
        NEW_KEY,
    )
    .expect_err("the repository moved under the preview");
    assert_eq!(err.class(), "stale");
    assert_eq!(moved.trust_add_calls(), 0);
}

// ---------------------------------------------------------------- what a write leaves

/// **prikk's lines verbatim, then the list as it is now** (decision 1) — and a removal adds
/// stikk's pointer at Verify, which an adopt does not.
#[test]
fn a_write_shows_prikks_lines_and_the_list_it_re_reads() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let outcome = adopt_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
        NEW_ID,
        NEW_KEY,
    )
    .expect("the adopt runs");
    assert_eq!(outcome.operation, ADOPT_OPERATION);
    assert_eq!(
        outcome.result.printed,
        vec![
            "trusted maintainer key: ed25519-6762b6359a650c0a".to_string(),
            "adopted maintainer keys: 2".to_string(),
        ],
        "prikk's own words, parsed by nothing"
    );
    assert!(
        matches!(outcome.result.view, TrustView::Listed { .. }),
        "the list is re-read: {:?}",
        outcome.result.view
    );
    assert_eq!(
        outcome.result.see_verify, None,
        "an adopt un-verifies nothing"
    );
    assert_eq!(backend.trust_add_calls(), 1);

    // **A removal, on a list with something left after it**, and **the list it leaves** (RFC 086
    // decision 6, point 2): the row this removal takes away is gone from the read that follows the
    // write, which is what makes the pointer at Verify true. Until that amendment this backend
    // answered the same two rows before and after -- a removal that removed nothing -- and the
    // pointer was carried on the strength of the operation's name alone.
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)])
        .with_trusted_keys_after_a_write(vec![key(THEIRS_ID, THEIRS_KEY)]);
    let token = armed_remove(&backend, MINE_ID);
    let outcome = remove_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(MINE_ID.to_string(), Seen::WholeCard),
        MINE_ID,
    )
    .expect("the removal runs");
    assert_eq!(outcome.result.see_verify, Some(REMOVED_SEE_VERIFY));
    assert_eq!(backend.trust_remove_calls(), 1);
}

/// **A refused adopt is prikk's words, and stikk matches on none of them** (decision 5).
#[test]
fn a_refused_adopt_carries_prikks_own_sentence() {
    let said = "precondition not met: maintainer key id ed25519-6762b6359a650c0a is already \
                adopted with a different public key";
    let backend = trusting(vec![key(MINE_ID, MINE_KEY)]).with_trust_write_refusal(said);
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let err = adopt_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
        NEW_ID,
        NEW_KEY,
    )
    .expect_err("prikk refused");
    assert!(
        err.to_string()
            .contains("already adopted with a different public key")
    );
    assert_eq!(PRIKK_REFUSED_ADOPT, "prikk refused to adopt this key");
}

/// **No key material in anything this module produces** — the cards included (`NFR-S03`).
#[test]
fn no_card_carries_a_seed_or_a_path() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let adopt_token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let remove_token = armed_remove(&backend, THEIRS_ID);
    for card in [adopt_token.summary(), remove_token.summary()] {
        let text = format!("{card:?}");
        for forbidden in ["seed", "SEED", "/home/", ".local/share", "private"] {
            assert!(!text.contains(forbidden), "{forbidden} in {text}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// RFC 063 Handoff B: prikk's own answers on an adopt (decisions 7 and 8).
// ---------------------------------------------------------------------------------------------

/// **From 0.56 the adopt result is prikk's counted answer**, not printed lines: a JSON reply has
/// none to carry (RFC 063 decision 7, §E0).
///
/// **And the sentence stikk counts from it is stikk's** (RFC 086 Handoff B's review v1, C1). This
/// test asserted it in `printed`, which is where it was until now -- and `printed` is what both
/// front ends draw under prikk's label, so prikk was credited with a sentence it never printed.
#[test]
fn an_adopt_at_0_56_says_what_prikk_counted() {
    let backend = trusting(vec![key(MINE_ID, MINE_KEY)])
        .with_version(0, 56, 0)
        .with_trust_added(stikk_prikk::TrustAdded {
            key_id: NEW_ID.to_string(),
            public_key: NEW_KEY.to_string(),
            newly_added: true,
            adopted_count: 2,
        });
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let outcome = adopt_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
        NEW_ID,
        NEW_KEY,
    )
    .expect("the adopt runs");
    assert!(
        outcome.result.printed.is_empty(),
        "prikk printed nothing: {:?}",
        outcome.result.printed
    );
    assert_eq!(
        outcome.result.stikk_said,
        Some(format!(
            "Adopted {NEW_ID}. This repository now trusts 2 maintainer keys."
        )),
        "and stikk's count is stikk's own, in its own field"
    );
    assert_eq!(outcome.result.warning, None, "nothing is wrong here");
}

/// **Both of prikk's key-id conflicts come back as the security warning** (decision 7), with
/// prikk's own sentence as the card's detail — and the removed-id one adds the line that says
/// why the id is not in the list the reader just looked at.
#[test]
fn prikks_key_id_conflicts_become_the_security_warning() {
    for (conflict, extra_line) in [
        (stikk_prikk::KeyIdConflict::AdoptedWithDifferentKey, false),
        (stikk_prikk::KeyIdConflict::BoundToRemovedKey, true),
    ] {
        let said = "precondition not met: maintainer key id friend is not currently adopted (it \
                    was removed), but it stays bound to the public key it was first adopted with";
        let backend = trusting(vec![key(MINE_ID, MINE_KEY)])
            .with_version(0, 56, 0)
            .with_trust_write_conflict(conflict, said);
        let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
        let outcome = adopt_confirm_and_execute(
            &backend,
            Path::new("/repo"),
            token,
            operator(),
            Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
            NEW_ID,
            NEW_KEY,
        )
        .expect("a refusal prikk typed is an answer");
        let warning = outcome
            .result
            .warning
            .as_deref()
            .unwrap_or_else(|| panic!("{conflict:?}: expected the warning"));
        assert_eq!(warning.heading, TWO_KEYS_ONE_ID_HEADING);
        let rows: Vec<(&str, &str)> = warning
            .rows
            .iter()
            .map(|row| (row.label, row.value.as_str()))
            .collect();
        assert_eq!(
            rows,
            vec![("key id", NEW_ID), ("offered now", NEW_KEY)],
            "{conflict:?}: two rows -- a removed id's trusted key is not in the list to show"
        );
        assert_eq!(
            warning.detail.as_deref(),
            Some(said),
            "prikk's own sentence"
        );
        assert_eq!(
            warning.body.contains(&ID_REMOVED_BUT_BOUND),
            extra_line,
            "{conflict:?}: the removed-id line belongs to one of the two"
        );
        assert!(warning.body.contains(&TWO_KEYS_ONE_ID));
        assert!(
            outcome.result.printed.is_empty(),
            "nothing was written, so there is nothing to print"
        );
    }
}

/// **One renderer, three callers** (decision 8): every warning has a heading, labelled rows and
/// a body, and only prikk's own refusal carries a detail.
#[test]
fn the_three_warnings_share_one_shape() {
    let from_the_list = two_keys_warning(&TwoKeysOneId {
        key_id: THEIRS_ID.to_string(),
        adopted: THEIRS_KEY.to_string(),
        given: NEW_KEY.to_string(),
    });
    let from_prikk = key_id_conflict_warning(
        stikk_prikk::KeyIdConflict::AdoptedWithDifferentKey,
        THEIRS_ID,
        NEW_KEY,
        "precondition not met: something prikk said".to_string(),
    );
    let from_a_bundle = invalid_seal_warning(THEIRS_ID, Some(THEIRS_KEY));
    for warning in [&from_the_list, &from_prikk, &from_a_bundle] {
        assert!(!warning.heading.is_empty());
        assert!(!warning.rows.is_empty());
        assert!(!warning.body.is_empty());
        assert_eq!(warning.rows[0].label, "key id", "the id is always first");
        assert_eq!(warning.rows[0].value, THEIRS_ID);
    }
    assert_eq!(
        from_the_list.rows.len(),
        3,
        "the only caller with both keys"
    );
    assert_eq!(from_prikk.rows.len(), 2);
    assert_eq!(from_a_bundle.rows.len(), 2);
    assert!(from_prikk.detail.is_some(), "prikk's words travel with it");
    assert_eq!(from_the_list.detail, None);
    assert_eq!(from_a_bundle.detail, None);
    assert_eq!(from_a_bundle.heading, INVALID_SEAL_HEADING);
    // **A list that was never read leaves the row out** rather than inventing one.
    assert_eq!(invalid_seal_warning(THEIRS_ID, None).rows.len(), 1);
}

// ---------------------------------------------------------------------------------------------
// Whether a trust list can be written to (Handoff C §3, B9)
// ---------------------------------------------------------------------------------------------

/// **A listed policy can be adopted from or removed from**, whichever front end is asking; a
/// policy prikk did not report, or refused, cannot.
#[test]
fn whether_a_trust_list_can_be_written_follows_the_view() {
    assert_eq!(
        TrustView::Listed {
            rows: Vec::new(),
            own_key_unknown: None,
        }
        .writing(),
        TrustWriting::Possible,
        "an empty policy is still a policy to adopt into"
    );
    assert_eq!(
        TrustView::Unavailable("below the band".to_string()).writing(),
        TrustWriting::ReadOnly
    );
    assert_eq!(
        TrustView::Failed("refusal: prikk refused the list".to_string()).writing(),
        TrustWriting::ReadOnly
    );
}

/// **RFC 079 decision 3: whether the typed id is the key's own default is core's comparison** —
/// and both notices are core's sentences, so the two front ends cannot state them differently.
#[test]
fn rfc079_whether_the_typed_id_is_the_default_is_core_s_answer() {
    let key = "a".repeat(64);
    let default = default_key_id(&key);
    assert_eq!(key_id_typed(&key, &default), KeyIdTyped::TheDefault);
    assert_eq!(
        key_id_typed(&key, "ed25519-something-else"),
        KeyIdTyped::Another
    );
    // **The comparison is the whole id, not its head**: an id that merely starts like the default
    // is another id.
    let nearly = format!("{default}x");
    assert_eq!(key_id_typed(&key, &nearly), KeyIdTyped::Another);
    // The two sentences the prompt draws, both from here.
    assert!(THE_DEFAULT_ID.starts_with("This is the id prikk gives this key."));
    assert!(not_the_default_id(&key).contains(&default));
}

// ============================================================ RFC 083 decision 2

#[test]
fn the_adopt_sentence_says_what_adopting_grants() {
    // **What the sentence must say**, not merely that something is drawn (RFC 083 decision 2).
    //
    // **Why this test exists at all.** The window and terminal matrix tests read the sentence
    // *from this constant* and check that every word of it reaches the drawing -- so reverting
    // the constant moves both sides of their assertion and they pass on the withdrawn words.
    // They answer *can a reader reach the sentence*; this one answers *is it the right
    // sentence*, and the two are not the same question (found by the handoff's own
    // `fails-without.sh`, whose first attempt at a failing run for decision 2 passed).
    let sentence = ADOPT_CONSEQUENCE;
    assert!(
        sentence.contains("accepts what this key signs"),
        "the grant, in the card's own words: {sentence}"
    );
    assert!(
        sentence.contains("changes to branches"),
        "and that it reaches branches, which is what prikk withdrew its denial of: {sentence}"
    );
    assert!(
        sentence.contains("closing them included"),
        "closures included, as prikk's 0.65 notes say: {sentence}"
    );
    assert!(
        sentence.contains("Adopt only a key whose holder you trust"),
        "the decision the card asks for, said plainly: {sentence}"
    );
    // **The withdrawn claim, in any of its forms.** prikk 0.65 withdrew the wording as never
    // having been true, so the card must not deny the grant anywhere in it.
    let lowered = sentence.to_ascii_lowercase();
    for denial in [
        "cannot move",
        "never lets",
        "object trust",
        "not ref authority",
    ] {
        assert!(
            !lowered.contains(denial),
            "the withdrawn claim {denial:?} is back in the card: {sentence}"
        );
    }
    // **No name in it** (RFC 044 C1): the key id and the public key are the card's own rows.
    assert!(
        !sentence.contains("maintainer-"),
        "names belong to the rows, not the consequence: {sentence}"
    );
}

// ------------------------------------------- RFC 084 §4: the card says what prikk says it stops

/// prikk's plan, as `trust maintainer remove --plan-only` prints it at 0.66 and above.
fn a_plan() -> Vec<String> {
    vec![
        "plan: removing ed25519-1111111111111111 (its signatures never count) stops 7 object(s) \
         verifying, by kind:"
            .to_string(),
        "  block: 3".to_string(),
        "  ref-state: 2".to_string(),
        "  ref-update: 2".to_string(),
        "of these, 2 only closed branches reach: `prikk verify` will list them as set aside and \
         not fail on them"
            .to_string(),
        "refs that hold them: heads/main, heads/old".to_string(),
        "writers will then refuse to build on: heads/main, heads/old".to_string(),
        "`prikk trust maintainer retire --key-id ed25519-1111111111111111` instead keeps what \
         ed25519-1111111111111111 signed and refuses what it signs next"
            .to_string(),
        "nothing was written".to_string(),
    ]
}

/// A repository whose prikk is `minor` and whose removal plan is `plan`.
fn planning(
    minor: u32,
    plan: std::result::Result<stikk_prikk::RemovalPlan, String>,
) -> NullBackend {
    writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)])
        .with_version(0, minor, 0)
        .with_trust_remove_plan(plan)
}

/// **The card shows prikk's lines verbatim, and drops stikk's hedge** (RFC 084 decision 4).
///
/// Every line prikk printed is on the card, in prikk's order, under
/// [`stikk_core::REMOVE_PLAN_LABEL`] -- and [`REMOVE_MAY_FAIL_VERIFY`] is **not**, because a count
/// and an *if* about the same blocks would say less about more.
///
/// **The run that fails it:** the same card below the band, which is
/// `the_remove_card_warns_about_verify_and_marks_your_own_key` -- still green, still hedging.
#[test]
fn rfc084_the_remove_card_shows_prikks_own_plan_from_0_61() {
    let backend = planning(67, Ok(stikk_prikk::RemovalPlan::Read(a_plan())));
    let token = armed_remove(&backend, THEIRS_ID);
    let summary = token.summary();
    let plan_aside = summary
        .asides
        .iter()
        .find(|aside| aside.before == stikk_core_remove_plan_label())
        .expect("the card carries prikk's plan");
    assert_eq!(plan_aside.body, a_plan(), "verbatim, and in prikk's order");
    assert!(
        summary.notices.is_empty(),
        "the hedge is not shown beside a count: {:?}",
        summary.notices
    );
    assert_eq!(backend.trust_remove_plan_calls(), 1, "one plan, one spawn");
    assert_eq!(backend.trust_remove_calls(), 0, "nothing was removed");
}

/// The label, so the test reads it from the one place it is written.
fn stikk_core_remove_plan_label() -> &'static str {
    crate::REMOVE_PLAN_LABEL
}

/// **A removal prikk cannot plan is one stikk will not describe** (RFC 084 decision 4): prikk's
/// words under stikk's heading, and **no Confirm**.
#[test]
fn rfc084_a_refused_plan_leaves_no_confirm() {
    // A refusal as the seam delivers one: prikk's own words, whole.
    let backend = planning(
        67,
        Err("error: the trust policy could not be read".to_string()),
    );
    match remove(&backend, THEIRS_ID) {
        RemovePreview::Blocked(said) => {
            assert!(
                said.starts_with(crate::PRIKK_REFUSED_REMOVE_PLAN),
                "stikk's heading first: {said}"
            );
            assert!(
                said.contains("the trust policy could not be read"),
                "prikk's own words, whole: {said}"
            );
        }
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_remove_calls(), 0, "nothing was removed");
}

/// **Below 0.61 nothing is spawned for a plan, and the card is exactly today's** (RFC 084
/// decision 4): the hedge, and no plan aside.
#[test]
fn rfc084_below_0_61_the_card_hedges_and_asks_for_no_plan() {
    let backend = planning(60, Ok(stikk_prikk::RemovalPlan::Read(a_plan())));
    let token = armed_remove(&backend, THEIRS_ID);
    let summary = token.summary();
    assert_eq!(
        summary.notices,
        vec![REMOVE_MAY_FAIL_VERIFY.to_string()],
        "the sentence that is still the whole of what stikk can say there"
    );
    assert!(
        !summary
            .asides
            .iter()
            .any(|aside| aside.before == stikk_core_remove_plan_label()),
        "no plan on the card"
    );
    assert_eq!(
        backend.trust_remove_plan_calls(),
        0,
        "below the band nothing is spawned"
    );
}

/// **The consequence turns at 0.66** (RFC 084 decision 4), because from there removing a key does a
/// second thing: every writer refuses to build on what it signed.
///
/// **Both sides of the band**, and the words checked against the constants rather than retyped.
#[test]
fn rfc084_the_removes_consequence_says_writers_refuse_from_0_66() {
    for (minor, expected) in [
        (65_u32, REMOVE_CONSEQUENCE),
        (66, crate::REMOVE_REFUSES_HISTORY),
        (67, crate::REMOVE_REFUSES_HISTORY),
    ] {
        let backend = planning(minor, Ok(stikk_prikk::RemovalPlan::Read(a_plan())));
        let token = armed_remove(&backend, THEIRS_ID);
        assert_eq!(
            token.summary().consequence,
            expected,
            "the consequence at 0.{minor}"
        );
    }
    assert!(
        crate::REMOVE_REFUSES_HISTORY.contains("refuse to build on history it signed"),
        "the clause the band is about"
    );
}

// --------------------------------------------- RFC 084 §5: one key has one id in stikk

/// The same public key as `THEIRS_KEY`, adopted here under a second id.
const THEIRS_SECOND_ID: &str = "their-other-name";

/// A repository that already trusts one key under **two** ids, which prikk allows.
fn two_ids_for_one_key() -> NullBackend {
    writing(vec![
        key(MINE_ID, MINE_KEY),
        key(THEIRS_ID, THEIRS_KEY),
        key(THEIRS_SECOND_ID, THEIRS_KEY),
    ])
    // **And the list after a removal, which is the list without the row it took away** (RFC 086
    // decision 6, point 2). A fixture that answered the same three rows before and after would be
    // a removal that removed nothing -- and from this amendment on, a result built from it would
    // rightly say *Trust unchanged* and carry no sentence about the id that stays.
    .with_trusted_keys_after_a_write(vec![
        key(MINE_ID, MINE_KEY),
        key(THEIRS_SECOND_ID, THEIRS_KEY),
    ])
}

/// **A key this repository already trusts is not adopted again under a second id** (RFC 084
/// decision 5).
///
/// prikk accepts it; stikk does not, and says why, naming the id it is already trusted as.
///
/// **The run that fails it:** the same preview before this guard, which armed the card and let the
/// second id through -- `adopting_a_key_under_a_new_id_is_offered` is that path, over a key the
/// list does not hold.
#[test]
fn rfc084_a_key_already_trusted_is_not_adopted_under_a_second_id() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    match adopt(&backend, "a-second-name", THEIRS_KEY) {
        AdoptPreview::Blocked(said) => {
            assert_eq!(said, crate::already_trusted_as(THEIRS_ID));
            assert!(
                said.contains(THEIRS_ID),
                "the id it is already trusted as is in the sentence: {said}"
            );
        }
        other => panic!("expected a block, got {other:?}"),
    }
    assert_eq!(backend.trust_add_calls(), 0, "nothing was adopted");
}

/// **The same id with the same key is still *already trusted*, and a different key is still the
/// security event** (RFC 056 decisions 2 and 4): the new guard sits beside those, not over them.
#[test]
fn rfc084_the_two_older_key_id_answers_are_unchanged() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    match adopt(&backend, THEIRS_ID, THEIRS_KEY) {
        AdoptPreview::Blocked(said) => assert_eq!(said, ALREADY_TRUSTED),
        other => panic!("expected the already-trusted block, got {other:?}"),
    }
    match adopt(&backend, THEIRS_ID, NEW_KEY) {
        AdoptPreview::TwoKeys(_) => {}
        other => panic!("expected the security event, got {other:?}"),
    }
}

/// **A repository that holds one key under two ids, at a given prikk**, with prikk's own plan on
/// the card.
fn two_ids_planning(minor: u32) -> NullBackend {
    two_ids_for_one_key()
        .with_version(0, minor, 0)
        .with_trust_remove_plan(Ok(stikk_prikk::RemovalPlan::Read(a_plan())))
}

/// **The remove card names the id, not the key, where the key is held twice** (RFC 084 decision 5,
/// amended 2026-12-14), and a notice names the id that stays.
///
/// **Both sides of decision 4's band**, because the second clause is narrowed the same way: what a
/// writer refuses to build on is history signed **under this id**.
///
/// **What the sentences claim was measured first**
/// (`rfc084_one_key_under_two_ids_is_said_to_stay_trusted`, both ceilings): after the removal the
/// same key sealed a block under the surviving id and prikk counted it, with no publication-trust
/// finding against it.
///
/// **The run that fails it:** the card over a list holding the key once, below, which says *this
/// key's signatures* and is right to.
#[test]
fn rfc084_the_remove_card_names_the_id_where_the_key_is_held_twice() {
    for (minor, expected) in [
        (65_u32, crate::REMOVE_CONSEQUENCE_THIS_ID),
        (66, crate::REMOVE_REFUSES_HISTORY_THIS_ID),
        (67, crate::REMOVE_REFUSES_HISTORY_THIS_ID),
    ] {
        let backend = two_ids_planning(minor);
        let token = armed_remove(&backend, THEIRS_ID);
        let summary = token.summary();
        assert_eq!(
            summary.consequence, expected,
            "the consequence at 0.{minor} is about the id"
        );
        assert!(
            summary
                .notices
                .contains(&crate::stays_trusted_as(THEIRS_SECOND_ID)),
            "the notice names the id that stays, at 0.{minor}: {:?}",
            summary.notices
        );
    }
    assert!(
        crate::REMOVE_REFUSES_HISTORY_THIS_ID.contains("history signed under it"),
        "the clause the band is about"
    );
}

/// **A key held once keeps the sentence about the key** (RFC 084 decision 5, amended): the narrowed
/// words are for the two-id list alone, and nothing else moved.
#[test]
fn rfc084_a_key_held_once_still_hears_about_the_key() {
    for (minor, expected) in [
        (65_u32, REMOVE_CONSEQUENCE),
        (67, crate::REMOVE_REFUSES_HISTORY),
    ] {
        let backend = planning(minor, Ok(stikk_prikk::RemovalPlan::Read(a_plan())));
        let token = armed_remove(&backend, THEIRS_ID);
        let summary = token.summary();
        assert_eq!(
            summary.consequence, expected,
            "one id, so the claim is about the key, at 0.{minor}"
        );
        assert!(
            !summary
                .notices
                .iter()
                .any(|notice| notice.contains("also trusted here")),
            "nothing to say about a second id: {:?}",
            summary.notices
        );
    }
}

/// **A removal of one of two ids says which id stays, above prikk's lines** (RFC 084 decision 5,
/// amended 2026-12-14).
///
/// The sentence is the card's own, so a reader who read only the result is told the same thing as
/// one who read the card -- and it is decided from the list **re-read after the write**, never from
/// the list the card was drawn from.
///
/// **The run that fails it:** the same removal over a list holding the key once, in the same loop,
/// which carries nothing.
#[test]
fn rfc084_a_removal_of_one_of_two_ids_says_which_id_stays() {
    for (backend, expected) in [
        (
            two_ids_for_one_key(),
            Some(crate::stays_trusted_as(THEIRS_SECOND_ID)),
        ),
        (
            writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]),
            None,
        ),
    ] {
        let token = armed_remove(&backend, THEIRS_ID);
        let outcome = crate::remove_confirm_and_execute(
            &backend,
            Path::new("/repo"),
            token,
            operator(),
            Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
            THEIRS_ID,
        )
        .expect("the removal answers");
        assert_eq!(outcome.result.also_trusted_as, expected);
        assert!(
            !outcome.result.printed.is_empty(),
            "prikk's own lines stay whole"
        );
    }
}

/// **From prikk 0.68 the card says it once, in prikk's words** (RFC 086 decision 4): stikk's notice
/// is not added to the plan or to the result, because prikk's own remove plan says the same thing
/// among the lines the card already shows.
///
/// **Both places, from the one band**, and both the card and the result: a reader who reads only
/// the second is owed what the first showed, and at 0.68 that is prikk's sentence, once.
///
/// **The consequence sentence is unchanged** at every version — it says what the removal *stops*,
/// which prikk's plan does not — so it is asserted on both sides of the band here.
///
/// **The run that fails it:** the notice at 0.68, which this test reads as the same fact twice.
/// 0.67 in the same loop is that run: there prikk's plan says nothing about the other id, and the
/// notice is the only place the reader hears it.
#[test]
fn rfc086_from_0_68_prikks_own_plan_says_the_key_stays_and_stikk_does_not() {
    for (minor, notice_expected) in [
        (67_u32, true),
        (stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR, false),
        (70, false),
    ] {
        let backend = two_ids_planning(minor);

        // The card.
        let token = armed_remove(&backend, THEIRS_ID);
        let summary = token.summary();
        assert_eq!(
            summary
                .notices
                .contains(&crate::stays_trusted_as(THEIRS_SECOND_ID)),
            notice_expected,
            "the notice at 0.{minor}: {:?}",
            summary.notices
        );
        assert_eq!(
            summary.consequence,
            crate::REMOVE_REFUSES_HISTORY_THIS_ID,
            "the consequence is the same at 0.{minor}, on both sides of the band"
        );
        assert!(
            summary
                .asides
                .iter()
                .any(|aside| aside.before == crate::REMOVE_PLAN_LABEL),
            "prikk's own lines are on the card at 0.{minor}, which is what makes the notice a \
             repetition"
        );

        // And the result, banded with it.
        let token = armed_remove(&backend, THEIRS_ID);
        let outcome = crate::remove_confirm_and_execute(
            &backend,
            Path::new("/repo"),
            token,
            operator(),
            Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
            THEIRS_ID,
        )
        .expect("the removal answers");
        assert_eq!(
            outcome.result.also_trusted_as.is_some(),
            notice_expected,
            "the result's sentence at 0.{minor}"
        );
        assert!(
            !outcome.result.printed.is_empty(),
            "prikk's own lines stay whole at 0.{minor}"
        );
    }
}

/// **An adopt carries no such sentence** (RFC 084 decision 5): it removes nothing, so there is no
/// removed id for another to still hold.
#[test]
fn rfc084_an_adopt_carries_no_second_id_sentence() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    let token = armed_adopt(&backend, THEIRS_ID, THEIRS_KEY);
    let outcome = crate::adopt_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
        THEIRS_ID,
        THEIRS_KEY,
    )
    .expect("the adopt answers");
    assert_eq!(outcome.result.also_trusted_as, None);
}

// ----------------------------------- RFC 084 §6: the ids stikk takes are the ids prikk takes

/// **Every shape prikk refuses, refused before prikk is asked** (RFC 084 decision 6), each with its
/// own sentence -- and every shape prikk accepts, accepted.
///
/// The refused set is section B of the architect's record, with one id per device-name row of
/// prikk's own list (`CON`, `PRN`, `AUX`, `NUL`, `COM1`..`COM9`, `LPT1`..`LPT9`, read at the
/// `0.67.0` tag), and the accepted set holds **a 129-byte id**, because prikk caps a key id's
/// length nowhere -- a limit of stikk's would refuse an id prikk takes.
///
/// **The run that fails it:** `check_key_id` over the same set, which accepts every one of them
/// (and is still what a removal asks, by design).
#[test]
fn rfc084_the_adopt_check_refuses_what_prikk_refuses() {
    for (id, expected) in [
        ("", crate::KEY_ID_SHAPE),
        ("  ", crate::KEY_ID_SHAPE),
        ("two words", crate::KEY_ID_SHAPE),
        ("a.b", crate::KEY_ID_CHARACTERS),
        ("caf\u{e9}", crate::KEY_ID_CHARACTERS),
        ("a/b", crate::KEY_ID_CHARACTERS),
        ("a:b", crate::KEY_ID_CHARACTERS),
        ("CON", crate::KEY_ID_DEVICE_NAME),
        ("con", crate::KEY_ID_DEVICE_NAME),
        ("PRN", crate::KEY_ID_DEVICE_NAME),
        ("aux", crate::KEY_ID_DEVICE_NAME),
        ("NUL", crate::KEY_ID_DEVICE_NAME),
        ("com1", crate::KEY_ID_DEVICE_NAME),
        ("COM9", crate::KEY_ID_DEVICE_NAME),
        ("lpt1", crate::KEY_ID_DEVICE_NAME),
        ("LPT9", crate::KEY_ID_DEVICE_NAME),
    ] {
        assert_eq!(
            crate::check_key_id_to_adopt(id).unwrap_err(),
            expected,
            "the sentence for {id:?}"
        );
        // **A removal keeps taking it where it is readable at all**: the two checks are split so
        // that an id adopted before a rule existed stays removable.
        if !id.trim().is_empty() && !id.contains(' ') {
            assert!(
                crate::check_key_id(id).is_ok(),
                "a removal can still name {id:?}"
            );
        }
    }
    for id in [
        "sealer",
        "a",
        "A-b_C9",
        "CONS",
        "COM0",
        "COM10",
        "LPT",
        // **128 bytes exactly**, which is prikk's own limit and inside it.
        &"a".repeat(128),
    ] {
        assert_eq!(
            crate::check_key_id_to_adopt(id).as_deref(),
            Ok(id),
            "prikk takes {id:?}, so stikk does"
        );
    }
}

/// **A fingerprint-shaped id must be the key's own, from prikk 0.61** (RFC 084 decision 6).
///
/// Below the band prikk accepts another key's derived id, and stikk says *"That is allowed"* --
/// which it is, there. At and above it prikk refuses, so stikk refuses first and names the id this
/// key's own would be.
#[test]
fn rfc084_a_fingerprint_shaped_id_must_be_this_keys_own() {
    // **A third key's derived id**, so the list holds neither it nor the key offered under it: the
    // two key-id conflicts refuse first, and this is about the shape alone.
    let anothers = crate::default_key_id(THEIRS_KEY);
    assert!(
        crate::looks_like_a_fingerprint(&anothers),
        "the default id is of that shape: {anothers}"
    );
    assert!(!crate::looks_like_a_fingerprint("sealer"), "a label is not");
    assert!(
        !crate::looks_like_a_fingerprint("ed25519-zzzzzzzzzzzzzzzz"),
        "sixteen characters that are not hex are not"
    );

    for (minor, allowed) in [(60_u32, true), (61, false), (67, false)] {
        let backend = writing(vec![key(MINE_ID, MINE_KEY)]).with_version(0, minor, 0);
        match adopt(&backend, &anothers, NEW_KEY) {
            AdoptPreview::Ready { token } => {
                assert!(allowed, "0.{minor} refuses this id");
                assert!(
                    token
                        .summary()
                        .notices
                        .iter()
                        .any(|notice| notice.contains("That is allowed")),
                    "below the band prikk allows it, and the card says so"
                );
            }
            AdoptPreview::Blocked(said) => {
                assert!(!allowed, "0.{minor} allows this id, got {said}");
                assert_eq!(said, crate::not_this_keys_fingerprint(NEW_KEY));
                assert!(
                    said.contains(&crate::default_key_id(NEW_KEY)),
                    "the id prikk would accept is named: {said}"
                );
            }
            other => panic!("0.{minor}: unexpected {other:?}"),
        }
    }

    // **The key's own derived id is accepted at every version**, which is the whole point of the
    // shape.
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]).with_version(0, 67, 0);
    match adopt(&backend, &crate::default_key_id(NEW_KEY), NEW_KEY) {
        AdoptPreview::Ready { token } => assert!(
            token.summary().notices.is_empty(),
            "its own id needs no notice: {:?}",
            token.summary().notices
        ),
        other => panic!("the key's own id is accepted, got {other:?}"),
    }
}

/// **prikk's 128-byte limit, which the suite found and the first source read missed** (RFC 084
/// decision 6; see [`crate::KEY_ID_LENGTH`]'s own doc).
///
/// **The run that fails it:** a 129-byte id through `check_key_id_to_adopt` before this check,
/// which stikk offered and prikk then refused.
#[test]
fn rfc084_an_id_longer_than_prikk_takes_is_refused_before_prikk_sees_it() {
    let longest = "a".repeat(128);
    assert_eq!(
        crate::check_key_id_to_adopt(&longest).as_deref(),
        Ok(longest.as_str()),
        "128 bytes is prikk's own limit, and is allowed"
    );
    let over = "a".repeat(129);
    assert_eq!(
        crate::check_key_id_to_adopt(&over),
        Err(crate::KEY_ID_LENGTH.to_string()),
        "129 is one too many"
    );
    // **And the sentence is about length, not about the bytes**, which are fine.
    assert!(
        crate::KEY_ID_LENGTH.contains("at most 128 bytes"),
        "prikk's own number: {}",
        crate::KEY_ID_LENGTH
    );
    // **A removal is not held to it** (RFC 084 decision 6): an id already adopted stays removable.
    assert!(
        crate::check_key_id(&over).is_ok(),
        "a long id that is somehow adopted can still be removed"
    );
}

// ====================================== RFC 086 decision 6: confirmed against the keys its card showed

/// **The list changed between the card and Confirm: stale, and prikk is never run** (decision 6,
/// point 1) -- for an adopt.
///
/// This is where *"prikk isn't run"* is proved rather than described: the backend counts every
/// `trust_add`, and the count is zero.
#[test]
fn rfc086_an_adopt_whose_list_moved_is_stale_and_writes_nothing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    // Someone else adopted a key in between. The change token is untouched: trust is in none of it,
    // which is the gap this check closes.
    let moved = backend
        .clone()
        .with_trusted_keys(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let err = adopt_confirm_and_execute(
        &moved,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
        NEW_ID,
        NEW_KEY,
    )
    .expect_err("the trusted keys moved under the card");
    assert!(
        matches!(
            err,
            stikk_model::StikkError::Stale {
                cause: stikk_model::StaleCause::Trust,
                ref operation,
            } if operation == ADOPT_OPERATION
        ),
        "stale, with the trust cause and this operation's own name: {err:?}"
    );
    assert_eq!(
        moved.trust_add_calls(),
        0,
        "prikk is not asked to write against a list stikk no longer recognises"
    );
}

/// **The same for a removal** (decision 6, point 1), which is the race F10 measured.
#[test]
fn rfc086_a_removal_whose_list_moved_is_stale_and_writes_nothing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let token = armed_remove(&backend, THEIRS_ID);
    // The id was removed by another process between the card and this Confirm -- prikk's own
    // *"nothing to do: … (it was removed)"* is what used to follow, under *" Trust changed "*.
    let moved = backend
        .clone()
        .with_trusted_keys(vec![key(MINE_ID, MINE_KEY), key(NEW_ID, NEW_KEY)]);
    let err = remove_confirm_and_execute(
        &moved,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
        THEIRS_ID,
    )
    .expect_err("the trusted keys moved under the card");
    assert!(
        matches!(
            err,
            stikk_model::StikkError::Stale {
                cause: stikk_model::StaleCause::Trust,
                ref operation,
            } if operation == REMOVE_OPERATION
        ),
        "stale, with the trust cause: {err:?}"
    );
    assert_eq!(moved.trust_remove_calls(), 0, "nothing was written");
}

/// **A defect prikk marks is part of the comparison** (decision 6, point 1): the same ids and the
/// same keys, and prikk now says one binding is defective.
///
/// The list a reader was shown and the list now are not the same list, and the card said nothing
/// about a defect. `TrustedKeys`'s own equality covers it, which is why the token holds that type
/// whole rather than a list of ids.
#[test]
fn rfc086_a_defect_appearing_under_the_card_is_a_changed_list() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let token = armed_remove(&backend, THEIRS_ID);
    let moved = backend.clone().with_trusted_keys(vec![
        key(MINE_ID, MINE_KEY),
        defective_key(
            THEIRS_ID,
            THEIRS_KEY,
            "public-key-cannot-verify",
            "this public key can verify nothing",
        ),
    ]);
    let err = remove_confirm_and_execute(
        &moved,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
        THEIRS_ID,
    )
    .expect_err("the same ids, and not the same list");
    assert_eq!(err.class(), "stale");
    assert_eq!(moved.trust_remove_calls(), 0);
}

/// **A read that fails at Confirm stops the write** (decision 6, point 1), as commit's worktree
/// read does.
///
/// Before this amendment the only read here was the one that fetched a removed id's public key, and
/// its failure was ignored (`.ok()`) -- correctly, because the sentence it fed is an extra. A check
/// cannot be skipped the same way: a write confirmed against a list stikk could not read is a write
/// confirmed against nothing.
#[test]
fn rfc086_a_failed_read_at_confirm_writes_nothing() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)]);
    let token = armed_remove(&backend, THEIRS_ID);
    let refusing = backend
        .clone()
        .with_trusted_keys_refusal("error: precondition not met: the trust file is unreadable");
    let err = remove_confirm_and_execute(
        &refusing,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
        THEIRS_ID,
    )
    .expect_err("the list could not be read");
    assert_eq!(
        err.class(),
        "refusal",
        "prikk's own words reach the reader, not a stale card: {err}"
    );
    assert_eq!(refusing.trust_remove_calls(), 0, "nothing was written");
}

/// **A write after which the list is equal says so** (decision 6, point 2): *Trust unchanged*, and
/// stikk adds nothing of its own.
///
/// prikk's line is the one it really prints for a second removal (`m70-trust.txt` T3): exit 0,
/// nothing written, and the key list and tip untouched.
#[test]
fn rfc086_a_write_that_changed_nothing_says_so_and_adds_nothing() {
    let backend = trusting(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)])
        .with_trust_write(vec![
            "nothing to do: ed25519-9c0a44b1d2e3f501 is not adopted any more (it was removed)"
                .to_string(),
        ]);
    let token = armed_remove(&backend, THEIRS_ID);
    let outcome = remove_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
        THEIRS_ID,
    )
    .expect("the removal runs");
    assert!(
        !outcome.result.changed_the_list,
        "stikk read the list twice and found it the same"
    );
    assert_eq!(
        outcome.result.see_verify, None,
        "there is nothing new for Verify to show"
    );
    assert_eq!(
        outcome.result.also_trusted_as, None,
        "and no sentence about what a removal left behind, because none happened"
    );
    assert_eq!(
        outcome.result.printed,
        vec![
            "nothing to do: ed25519-9c0a44b1d2e3f501 is not adopted any more (it was removed)"
                .to_string(),
        ],
        "prikk's line is shown whole either way (`ER-02`)"
    );
}

/// **A write after which the list differs says *that*** (decision 6, point 2), and a removal keeps
/// its pointer at Verify.
#[test]
fn rfc086_a_write_that_changed_the_list_says_so_and_keeps_its_pointer() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY), key(THEIRS_ID, THEIRS_KEY)])
        // The row this removal takes away, gone from the read that follows the write.
        .with_trusted_keys_after_a_write(vec![key(MINE_ID, MINE_KEY)]);
    let token = armed_remove(&backend, THEIRS_ID);
    let outcome = remove_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(THEIRS_ID.to_string(), Seen::WholeCard),
        THEIRS_ID,
    )
    .expect("the removal runs");
    assert!(
        outcome.result.changed_the_list,
        "the list stikk read after the write is not the one it confirmed against"
    );
    assert_eq!(
        outcome.result.see_verify,
        Some(crate::REMOVED_SEE_VERIFY),
        "a removal that changed the list points at Verify, as it always did"
    );
    assert_eq!(
        outcome.result.view,
        TrustView::Listed {
            rows: vec![crate::TrustRow {
                key_id: MINE_ID.to_string(),
                public_key: MINE_KEY.to_string(),
                yours: true,
                soundness: KeySoundness::Sound,
            }],
            own_key_unknown: None,
        },
        "and the rows beneath are the same reading the heading was decided from"
    );
}

/// **An adopt that added nothing says so** (decision 6, point 3).
///
/// prikk answers `newly_added` `false` with exit 0 when the id was already adopted with the same key
/// (`m70-trust.txt` T5). The card blocks that before Confirm (`ALREADY_TRUSTED`), so only the race
/// reaches this line -- and it used to read *"Adopted …. This repository now trusts 2 maintainer
/// keys."*, which was untrue of the confirmation that produced it.
#[test]
fn rfc086_an_adopt_that_added_nothing_does_not_say_adopted() {
    let added = stikk_prikk::TrustAdded {
        key_id: NEW_ID.to_string(),
        public_key: NEW_KEY.to_string(),
        newly_added: false,
        adopted_count: 2,
    };
    assert_eq!(
        crate::adopted_line(&added),
        "ed25519-6762b6359a650c0a was already adopted. This repository trusts 2 maintainer keys.",
    );
    // **And the one that did add says what it always said**, word for word.
    let first = stikk_prikk::TrustAdded {
        newly_added: true,
        ..added
    };
    assert_eq!(
        crate::adopted_line(&first),
        "Adopted ed25519-6762b6359a650c0a. This repository now trusts 2 maintainer keys.",
    );
}

/// **The three stale causes say three different things** (decision 6, point 1), so the new words
/// cannot drift into another's.
///
/// The headline and the gloss are core's, and both front ends draw them.
#[test]
fn rfc086_each_stale_cause_has_its_own_words() {
    use stikk_model::StaleCause::{Repository, Trust, Worktree};
    let headlines = [
        crate::stale_headline(Repository),
        crate::stale_headline(Worktree),
        crate::stale_headline(Trust),
    ];
    let glosses = [
        crate::stale_gloss(Repository),
        crate::stale_gloss(Worktree),
        crate::stale_gloss(Trust),
    ];
    for words in [headlines, glosses] {
        for (i, one) in words.iter().enumerate() {
            for (j, other) in words.iter().enumerate() {
                assert!(
                    i == j || one != other,
                    "two causes say the same thing: {one:?}"
                );
            }
        }
    }
    assert_eq!(
        crate::stale_headline(Trust),
        ": the trusted keys changed since this was last previewed.",
        "RFC 086 decision 6's own words"
    );
    assert!(
        crate::stale_gloss(Trust)
            .starts_with("The keys this repository trusts aren't the ones this preview listed:"),
        "{}",
        crate::stale_gloss(Trust)
    );
    assert!(
        crate::stale_gloss(Trust).contains("Nothing was written."),
        "the reader is told that first: {}",
        crate::stale_gloss(Trust)
    );
    // **And the model's own word for the cause**, which is what an error prints.
    assert_eq!(
        stikk_model::StikkError::Stale {
            operation: REMOVE_OPERATION.to_string(),
            cause: Trust,
        }
        .to_string(),
        "stale: Remove key's preview no longer matches the trusted keys",
    );
}

/// **An adopt prikk answered in JSON carries stikk's sentence as stikk's** (RFC 086 Handoff B's
/// review v1, C1).
///
/// From prikk 0.56 an adopt answers `trust-add-v1` and **prints nothing at all** (RFC 063 decision
/// 7). stikk counts that answer into a sentence -- *"Adopted <id>. This repository now trusts <n>
/// maintainer keys."* -- and until now put it in `printed`, whose doc says *"prikk's own printed
/// lines, verbatim"* and which both front ends draw under prikk's label. So a reader was told prikk
/// had said what stikk wrote, which is what `C-T2b` and `ER-02` forbid.
///
/// **This is the test that holds the two apart**: `printed` empty, the sentence in `stikk_said`,
/// for both of prikk's answers.
///
/// **The run that fails it** is `fails-without.sh`'s C1 case: the sentence put back into `printed`.
#[test]
fn rfc086c1_an_adopt_answered_in_json_says_nothing_in_prikks_voice() {
    for (what, newly_added, want) in [
        (
            "the key was added",
            true,
            "Adopted ed25519-6762b6359a650c0a. This repository now trusts 2 maintainer keys.",
        ),
        (
            "the key was already adopted",
            false,
            "ed25519-6762b6359a650c0a was already adopted. This repository trusts 2 maintainer \
             keys.",
        ),
    ] {
        let added = stikk_prikk::TrustAdded {
            key_id: NEW_ID.to_string(),
            public_key: NEW_KEY.to_string(),
            newly_added,
            adopted_count: 2,
        };
        // **`with_trust_added` answers as prikk 0.56 and newer does**: the document, and no lines.
        let backend = trusting(vec![key(MINE_ID, MINE_KEY)]).with_trust_added(added.clone());
        let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
        let outcome = adopt_confirm_and_execute(
            &backend,
            Path::new("/repo"),
            token,
            operator(),
            Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
            NEW_ID,
            NEW_KEY,
        )
        .expect("the adopt runs");
        assert!(
            outcome.result.printed.is_empty(),
            "{what}: prikk printed nothing, so there is nothing to carry as prikk's: {:?}",
            outcome.result.printed
        );
        assert_eq!(
            outcome.result.stikk_said.as_deref(),
            Some(want),
            "{what}: stikk's own sentence, in stikk's own field"
        );
        // **The words are `adopted_line`'s**, so the two cannot drift apart.
        assert_eq!(
            outcome.result.stikk_said.as_deref(),
            Some(crate::adopted_line(&added).as_str()),
            "{what}: and they are the function's, not a second copy"
        );
        // **Nothing a removal carries**: this result is an adopt's.
        assert_eq!(outcome.result.see_verify, None, "{what}: no Verify pointer");
        assert_eq!(
            outcome.result.also_trusted_as, None,
            "{what}: and no sentence about another id"
        );
    }
}

/// **An adopt below prikk 0.56 keeps prikk's own lines in `printed`** (review v1, C1).
///
/// There prikk answers in prose, and those lines are prikk's: they stay where they are, under
/// prikk's label, and stikk's field is `None`. The band is a version fact, not a style.
#[test]
fn rfc086c1_an_adopt_prikk_printed_keeps_prikks_lines() {
    let backend = writing(vec![key(MINE_ID, MINE_KEY)]);
    let token = armed_adopt(&backend, NEW_ID, NEW_KEY);
    let outcome = adopt_confirm_and_execute(
        &backend,
        Path::new("/repo"),
        token,
        operator(),
        Evidence::TypedName(NEW_ID.to_string(), Seen::WholeCard),
        NEW_ID,
        NEW_KEY,
    )
    .expect("the adopt runs");
    assert_eq!(
        outcome.result.printed,
        vec![
            "trusted maintainer key: ed25519-6762b6359a650c0a".to_string(),
            "adopted maintainer keys: 2".to_string(),
        ],
        "prikk's prose is prikk's, and stays whole"
    );
    assert_eq!(
        outcome.result.stikk_said, None,
        "and stikk counted nothing of its own"
    );
}
