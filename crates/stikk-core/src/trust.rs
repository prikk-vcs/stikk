//! Which maintainer keys this repository trusts, whether a bundle's sealer is one of them
//! (RFC 054), and adopting or removing one (RFC 056).
//!
//! # What trust is here, and what it grants
//!
//! **Adopting a key means this repository accepts what that key signs**: the objects it sealed,
//! and its changes to branches, closing them included. prikk says so in the prose form of
//! `trust maintainer list`, not in the JSON stikk reads (RFC 054 F1), so the sentence a view shows
//! beside the list is stikk's own rather than a second spawn to fetch prikk's.
//!
//! **This module said the opposite until RFC 083**, denying that an adopted key could change a
//! branch of yours, on prikk's own earlier note (RFC 016 §3). prikk 0.65 withdrew that wording
//! as never having been true, and the suite measures the grant at both ceilings before stikk
//! states it ([`ADOPT_CONSEQUENCE`]).
//!
//! # What reads, and what writes
//!
//! **The list is a read** (RFC 054): [`read`] and [`sealers`] ask prikk and change nothing.
//! **Adopting and removing write** (RFC 056), and both are **Tier Three Typed** — confirmed by
//! typing the key id, with every guard inside the preview so `confirm` takes it again at the
//! moment the reader answers, and with a changed key under a known id raised as the security
//! event it is rather than as a confirmation. **An untrusted sealer still does not block an
//! import**: received refs exist precisely so that history you have not vouched for can sit
//! beside your own.
//!
//! # No key material
//!
//! Ids and public keys, and nothing else. Not a seed, not a seed path, and not `key status`'s
//! own `path` field (`NFR-S03`, `C-I1`).

use std::path::Path;

use stikk_model::{RequestCategory, Result};
use stikk_prikk::{Prikk, TrustedKey, TrustedKeys};

use crate::confirm::{self, Evidence, Intent, Outcome, PreviewToken};

/// The first prikk minor that lists them, re-exported so a view says the number the seam gates
/// on — the one-constant rule every other band follows (RFC 054 decision 4).
pub use stikk_prikk::FILES_FROM_MINOR as TRUST_FROM_MINOR;

/// **What adopting a key means**, in stikk's words because prikk's JSON does not carry it
/// (RFC 054 decision 2, F1).
pub const WHAT_TRUST_MEANS: &str = "prikk accepts an adopted key's signatures on what that key signed. Adopting a key never \
     lets it move one of your branches.";

/// Shown where the list is empty.
pub const NONE_ADOPTED: &str = "This repository trusts no maintainer key.";

/// prikk's own command for adopting one, as **text**. stikk does not run it.
pub const HOW_TO_ADOPT: &str = "prikk trust maintainer add --key-id ID --public-key HEX";

/// The caution beside [`HOW_TO_ADOPT`] — the one thing a newcomer gets wrong.
pub const WHERE_TO_GET_THE_KEY: &str =
    "Get the public key from its owner, not from a bundle they sent.";

/// Said once, above the list, when `key status` could not be read.
pub const OWN_KEY_UNKNOWN: &str = "stikk could not read which key is yours, so no row below is marked — the list itself is \
     prikk's and is unaffected.";

/// **stikk's own reason, below the band.**
#[must_use]
pub fn trust_unavailable(minor: u32) -> String {
    format!(
        "Listing the keys this repository trusts needs prikk ≥ 0.{TRUST_FROM_MINOR} — this prikk \
         is 0.{minor}. The rest of stikk works."
    )
}

/// Whether a preview armed, or stikk's own reason not to -- the shape `files.rs` and
/// `bundle.rs` both use.
#[derive(Debug)]
enum ReadView {
    Blocked(String),
    Ready,
}

/// A blocked preview still needs a summary for the token; nothing shows it.
fn blocked(reason: &str, operation: &'static str) -> (ReadView, crate::ConfirmationSummary) {
    (
        ReadView::Blocked(reason.to_string()),
        summary(operation, ""),
    )
}

/// An empty card, filled in by each preview.
fn summary(operation: &'static str, consequence: &str) -> crate::ConfirmationSummary {
    crate::ConfirmationSummary {
        operation: operation.to_string(),
        target_ids: Vec::new(),
        counts: Vec::new(),
        // **Neither write consumes a key** (F1, measured at both versions), so the card claims
        // none: `Trust` is Tier Three Typed, whose ceremony is the typed id.
        capability: None,
        consequence: consequence.to_string(),
        target_name: None,
        signing_key_id: None,
        signing_key_claim: confirm::KeyClaim::None,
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

/// One adopted key, as a view shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustRow {
    /// prikk's own id for the key.
    pub key_id: String,
    /// The public key, as prikk reports it.
    pub public_key: String,
    /// Whether this is the key `key status` says would sign as MAINTAINER here.
    ///
    /// **Both halves must match** (RFC 054 decision 2, §7 trap 3): an id is a label anyone can
    /// choose, so a row carrying your id under someone else's public key is not yours, and
    /// marking it so would be the one mistake this view exists to prevent.
    pub yours: bool,
    /// **Whether prikk vouches for this binding as it stands** (RFC 077 decision 2).
    pub soundness: KeySoundness,
}

/// **Whether prikk vouches for a listed binding as it stands** (RFC 077 decision 2).
///
/// prikk 0.61 began refusing two bindings it used to store — an id of the derived shape
/// (`ed25519-` and 16 hex digits) that is not the key's own, and a public key that can verify
/// nothing — and **marks the ones an earlier prikk stored**. A list that showed only the id and
/// the key would put such a binding beside the sound ones with nothing said, and a reader would
/// take its id for a fingerprint of the key beside it. **stikk says what prikk says.**
///
/// **The key stays listed.** prikk still trusts it, and what it signed verifies as before; hiding
/// it would be a second untruth.
///
/// **Which it is, is decided here**, and each front end only words it, matching both variants
/// with no `_` arm. **prikk's id for the defect is not matched on**: its JSON page calls that set
/// *open*, so stikk carries it (`stikk_prikk::TrustedKey::defect`) and draws prikk's **sentence**,
/// which is what tells a reader what is wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySoundness {
    /// prikk marked nothing: a binding prikk would still make today.
    Sound,
    /// **prikk marks this binding as defective**, and this is prikk's own sentence for it, to be
    /// drawn verbatim beside the key under the prose rule.
    Defective(String),
}

/// What the Trust view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrustView {
    /// prikk answered. The rows are **in prikk's order**, and the list may be empty.
    Listed {
        /// One row per adopted key.
        rows: Vec<TrustRow>,
        /// Set when `key status` could not be read, so no row is marked: [`OWN_KEY_UNKNOWN`].
        own_key_unknown: Option<String>,
    },
    /// Below [`TRUST_FROM_MINOR`]: stikk's own sentence, and nothing was spawned.
    Unavailable(String),
    /// prikk refused the list. **Its words, verbatim** (`ER-02`), and nothing else is shown.
    Failed(String),
}

/// **Whether this repository's trust list can be written to** (Handoff C §3, B9).
///
/// The terminal said so in its title — `Trust` or `Trust · read only` — and the window said
/// nothing. It **understates** today, because the desktop app has no writing card at all; it
/// would **misstate** the first time one lands, which is why the claim moves now rather than with
/// the card.
///
/// A claim about the list, not about a front end's keys: where prikk did not list the policy there
/// is nothing to adopt from or remove, whichever front end is asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrustWriting {
    /// prikk listed this repository's trust policy, so a key can be adopted or removed here.
    Possible,
    /// **Read only**: prikk reported no policy to change, or refused the list.
    ReadOnly,
}

impl TrustView {
    /// **Whether this list can be written to** (Handoff C §3, B9).
    #[must_use]
    pub fn writing(&self) -> TrustWriting {
        match self {
            Self::Listed { .. } => TrustWriting::Possible,
            Self::Unavailable(_) | Self::Failed(_) => TrustWriting::ReadOnly,
        }
    }
}

/// Read the adopted keys, and mark your own.
///
/// **A failed `key status` costs the marking and nothing else** (RFC 035 A3's rule): the list is
/// prikk's and does not depend on it, so it is still shown, with one line saying why no row is
/// marked. A failed *list*, on the other hand, leaves nothing to show.
///
/// # Errors
/// Propagates a [`stikk_model::StikkError`] only from the handshake below the band; a refused
/// list becomes [`TrustView::Failed`], because a repository stikk cannot read the trust of is
/// not a broken session.
pub fn read(prikk: &impl Prikk, repo: &Path) -> Result<TrustView> {
    match prikk.trusted_keys(repo) {
        Ok(listed) => view_of(prikk, repo, listed),
        Err(error) => Ok(TrustView::Failed(error.to_string())),
    }
}

/// The view of a list **already read**, so a caller that needs the list itself as well reads it
/// once (RFC 086 decision 6, third amendment).
///
/// A trust write's result needs both: the view to draw, and the list to compare with the one its
/// card was built from. Two reads would be two spawns and, worse, two answers -- the comparison and
/// the rows beneath it could then disagree on screen.
fn view_of(prikk: &impl Prikk, repo: &Path, listed: TrustedKeys) -> Result<TrustView> {
    let keys = match listed {
        TrustedKeys::Listed(keys) => keys,
        TrustedKeys::Unavailable => {
            let minor = prikk.handshake()?.version.minor;
            return Ok(TrustView::Unavailable(trust_unavailable(minor)));
        }
    };
    // **The marking is a second read, and a failing one is not fatal.** `key status` is how
    // stikk knows which key is yours (RFC 026); the list stands without it.
    let (mine, own_key_unknown) = match prikk.readiness(repo) {
        Ok(report) => (
            report.maintainer.key_id.zip(report.maintainer.public_key),
            None,
        ),
        Err(_) => (None, Some(OWN_KEY_UNKNOWN.to_string())),
    };
    let rows = keys
        .into_iter()
        .map(|key| TrustRow {
            yours: is_yours(&key, mine.as_ref()),
            // **prikk's sentence, or nothing** (RFC 077 decision 2). The reader has already
            // refused a defect without one, so a defect here always has words.
            soundness: match key.defect_message {
                Some(message) => KeySoundness::Defective(message),
                None => KeySoundness::Sound,
            },
            key_id: key.key_id,
            public_key: key.public_key,
        })
        .collect();
    Ok(TrustView::Listed {
        rows,
        own_key_unknown,
    })
}

/// Whether `key` is the one `key status` reports for the MAINTAINER role — **id and public key
/// both** (§7 trap 3).
fn is_yours(key: &TrustedKey, mine: Option<&(String, String)>) -> bool {
    mine.is_some_and(|(id, public)| key.key_id == *id && key.public_key == *public)
}

/// **The sentence beneath the sealer rows**, wherever at least one of them names an adopted key
/// (decision 3 as amended, 2026-10-29).
///
/// **Measured, and the reason the rows say *names*.** A sender can adopt its own public key
/// under an id the receiver trusts and seal with it: `bundle preview` then reports that id with
/// exit 0 and `bundle import` exits 0, and only `verify` finds it —
/// `publication-trust`/`PRIKK-TRUST-PUBLICATION-INVALID-SIGNATURE`, *"carries a MAINTAINER
/// signature by adopted key … that does not verify"*
/// (`.git-exclude/reports/054-trust-read/spoof054-0.55.txt`, prikk 0.55.0).
pub const NAMES_BUT_DOES_NOT_PROVE: &str = "A bundle names its sealer but does not prove it. Import it, then Verify checks each \
     signature against the key trusted here.";

/// What a bundle card says beside one sealer (RFC 054 decision 3, as amended).
///
/// **Every name here says *names*, and that is the point.** `sealed_by` is the `key_id` string
/// out of the signature envelope, checked against nothing at preview time; a variant called
/// `Trusted` would be read as a verdict by the next person who matched on it, and it is not one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SealerTrust {
    /// The id names a key this repository has adopted, and it is not the reader's own.
    /// **Not a verdict on the signature** — see [`NAMES_BUT_DOES_NOT_PROVE`].
    NamesATrustedKey,
    /// The id names the reader's own MAINTAINER key. Also not a verdict: anyone can seal under
    /// a name.
    NamesYourKey,
    /// This repository has adopted no key of that name. **Still exact**, and not a refusal:
    /// prikk accepts no seal by an id it has not adopted, and the import runs either way.
    NotTrusted,
    /// The list could not be read. Said plainly rather than guessed either way.
    Unknown,
    /// **prikk checked this signature itself** (prikk ≥ `SEAL_OUTCOMES_FROM_MINOR`; RFC 063
    /// decision 6). Not a name match at all: the id is compared with nothing here, because
    /// prikk compared the signature with the key adopted under that id and answered.
    Checked(stikk_prikk::SealVerdict),
}

impl SealerTrust {
    /// stikk's own words for this answer, shown beside the id.
    #[must_use]
    pub const fn sentence(self) -> &'static str {
        match self {
            Self::NamesATrustedKey => "names a key this repository trusts",
            Self::NamesYourKey => "names your key",
            Self::NotTrusted => "not trusted by this repository",
            Self::Unknown => "whether this repository trusts it could not be read",
            // **RFC 063 decision 6's words**, one per verdict. Each says what prikk did, in the
            // order a reader needs it: whether it checks out, and against what.
            Self::Checked(stikk_prikk::SealVerdict::Sound) => {
                "signed by a key this repository trusts, and the signature checks out"
            }
            Self::Checked(stikk_prikk::SealVerdict::Unverifiable) => {
                "this repository trusts no key under this id, so the signature cannot be checked \
                 here"
            }
            Self::Checked(stikk_prikk::SealVerdict::Invalid) => {
                "a key is trusted under this id, and this signature is not that key's"
            }
        }
    }

    /// Whether this answer is one that [`NAMES_BUT_DOES_NOT_PROVE`] must accompany.
    ///
    /// **False for [`Self::Checked`]** (RFC 063 decision 6): that sentence exists because a name
    /// is not a proof, and where prikk checked the signature itself there is no name being taken
    /// for one. Keeping it would tell the reader to import and run Verify for an answer the card
    /// above it already gives.
    #[must_use]
    pub const fn names_an_adopted_key(self) -> bool {
        matches!(self, Self::NamesATrustedKey | Self::NamesYourKey)
    }

    /// Whether this row is the security event (RFC 063 decision 6): a key *is* trusted under the
    /// id, and the signature does not verify against it.
    #[must_use]
    pub const fn is_the_security_event(self) -> bool {
        matches!(self, Self::Checked(stikk_prikk::SealVerdict::Invalid))
    }
}

/// One sealer id with what this repository says about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sealer {
    /// prikk's recorded key id, verbatim.
    pub key_id: String,
    /// What this repository says about it.
    pub trust: SealerTrust,
    /// The public key adopted **here** under this id, where stikk read the list and found one.
    ///
    /// Read for one thing (RFC 063 decision 8): the security warning for an `invalid` seal shows
    /// the key this repository trusts beside the id, so a reader can see what the signature was
    /// checked against. `None` wherever the list was not read, or the id is not in it.
    pub trusted_here: Option<String>,
}

/// What a card can say about its sealers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SealerTrustRead {
    /// Judged, one per id and **in prikk's order**.
    Judged(Vec<Sealer>),
    /// **Below the band: stikk says nothing extra** (RFC 054 decision 4). The card shows
    /// prikk's ids and prikk's note, exactly as 0.16.0 did — *"could not be read"* would be
    /// stikk reporting a limit of its own as if it had tried and failed.
    Unavailable,
}

impl SealerTrustRead {
    /// The judged rows, or an empty slice below the band.
    #[must_use]
    pub fn judged(&self) -> &[Sealer] {
        match self {
            Self::Judged(sealers) => sealers,
            Self::Unavailable => &[],
        }
    }

    /// Whether [`NAMES_BUT_DOES_NOT_PROVE`] belongs beneath these rows: at least one of them
    /// names a key this repository has adopted.
    ///
    /// **Not shown where every row is `NotTrusted`**: nothing there invites the reader to take
    /// a name for a signature, and a caution about a claim nobody made is noise.
    #[must_use]
    pub fn names_an_adopted_key(&self) -> bool {
        self.judged()
            .iter()
            .any(|sealer| sealer.trust.names_an_adopted_key())
    }
}

/// Judge each of `sealed_by` — **by prikk's own check where prikk made one, and by name below
/// that version** (RFC 054 decision 3 as amended; RFC 063 decision 6).
///
/// **Two bands, and they answer different questions.**
///
/// **From prikk 0.56** (`outcomes` is `Some`; [`stikk_prikk::SEAL_OUTCOMES_FROM_MINOR`]) the
/// bundle preview carries prikk's own verdict per signature, checked against the key this
/// repository has adopted under that id. That verdict **is** the judgement: the ids come from
/// prikk's own entries, in prikk's order, and stikk's name match is not consulted at all —
/// it answers the weaker question, and two answers on one row would eventually disagree. The
/// trust list is read for one thing only, [`Sealer::trusted_here`]: the public key the security
/// warning shows beside an `invalid` row. **A list stikk cannot read does not cost prikk's
/// answer** (review v1 D1): the rows still carry prikk's verdicts and `trusted_here` is `None`.
///
/// **Below 0.56** (`outcomes` is `None`) a bundle records a name, so a name is what is matched.
/// `bundle-preview-v1`'s `sealed_by` is the `key_id` string out of the signature envelope —
/// ids, no public keys, and nothing checked against anything at preview time. The id is compared
/// with the adopted keys' ids and the sentence says what it found: this id **names** a key this
/// repository trusts. It does not say the signature is that key's, because the preview there
/// cannot know, and a sender who adopts its own key under a name the receiver trusts gets a
/// clean preview and a clean import (measured — see [`NAMES_BUT_DOES_NOT_PROVE`]). **Verify
/// after import is where prikk checks it**, on that band. Three outcomes there, and they are not
/// the same thing:
/// - the list read → each id judged;
/// - the list **refused** → [`SealerTrust::Unknown`] for every id, so the card says what it does
///   not know and nothing else about it changes (RFC 035 A3's rule);
/// - **below the trust band** → [`SealerTrustRead::Unavailable`], and the card says nothing extra
///   at all (decision 4).
#[must_use]
pub fn sealers(
    prikk: &impl Prikk,
    repo: &Path,
    sealed_by: &[String],
    outcomes: Option<&[stikk_prikk::SealOutcome]>,
) -> SealerTrustRead {
    let unknown = || {
        SealerTrustRead::Judged(
            sealed_by
                .iter()
                .map(|key_id| Sealer {
                    key_id: key_id.clone(),
                    trust: SealerTrust::Unknown,
                    trusted_here: None,
                })
                .collect(),
        )
    };
    // **The list is read for the key a warning shows, not for the verdict** (review v1 D1).
    //
    // Where prikk gave outcomes, a list stikk cannot read must not cost them: throwing them away
    // made every row `Unknown`, which lost the security warning on the card and — at 0.56–0.57,
    // where `import_refusals` is not read — **offered an import of a bundle prikk had itself
    // called invalid**. That is a security path failing open, so the read's failure now costs
    // exactly one thing: the public key shown beside the id.
    let listed = match read(prikk, repo) {
        Ok(TrustView::Listed { rows, .. }) => Some(rows),
        // Below the trust band, or refused, or the handshake failed. Each is answered below for
        // the name-match band, and none of them changes prikk's own verdicts.
        Ok(TrustView::Unavailable(_)) if outcomes.is_none() => {
            return SealerTrustRead::Unavailable;
        }
        Ok(TrustView::Unavailable(_) | TrustView::Failed(_)) | Err(_) => None,
    };
    let adopted_key = |rows: Option<&Vec<TrustRow>>, key_id: &str| {
        rows.and_then(|rows| {
            rows.iter()
                .find(|row| row.key_id == key_id)
                .map(|row| row.public_key.clone())
        })
    };
    // **prikk's answer wins wherever prikk gave one** (RFC 063 decision 6). The ids come from
    // prikk's own outcome entries, in prikk's order, for the same reason.
    if let Some(outcomes) = outcomes {
        return SealerTrustRead::Judged(
            outcomes
                .iter()
                .map(|outcome| Sealer {
                    key_id: outcome.key_id.clone(),
                    trust: SealerTrust::Checked(outcome.outcome),
                    trusted_here: adopted_key(listed.as_ref(), &outcome.key_id),
                })
                .collect(),
        );
    }
    // Below the band, a list stikk could not read is `Unknown` for every id, exactly as before.
    let Some(rows) = listed else {
        return unknown();
    };
    SealerTrustRead::Judged(
        sealed_by
            .iter()
            .map(|key_id| Sealer {
                key_id: key_id.clone(),
                trust: match rows.iter().find(|row| row.key_id == *key_id) {
                    Some(row) if row.yours => SealerTrust::NamesYourKey,
                    Some(_) => SealerTrust::NamesATrustedKey,
                    None => SealerTrust::NotTrusted,
                },
                trusted_here: adopted_key(Some(&rows), key_id),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests;

// ============================================================ RFC 056: adopt and remove

/// **What adopting does**, as the adopt card's consequence (RFC 056 decision 2; corrected by
/// RFC 083 decision 2).
///
/// **No name in it** (RFC 044 C1): the key id and the public key are drawn as the card's own
/// rows, so this sentence stays stikk's chrome and the repository's text stays apart.
///
/// **What this said until RFC 083, and why it was wrong.** From 0.18.0 to 0.23.0 the card's
/// second sentence **denied that an adopted key could change a branch of yours**. It came from
/// prikk's own note (RFC 016 §3), and **prikk withdrew that wording in 0.65 as never having been
/// true**: from adoption on, a repository accepts what that key signs, its
/// seals and its changes to branches included. Measured here, at both ceilings, before this
/// sentence shipped: a second maintainer key adopted in a fixture sealed onto a branch and closed
/// one, exit 0 at 0.64 and 0.65 alike
/// (`rfc083_an_adopted_key_seals_onto_and_closes_this_repositorys_branches`).
///
/// **The second sentence is the decision the card asks for.** This is a Tier Three Typed
/// confirmation, where a reader decides whether to trust a key; a grant the card does not name is
/// a grant they cannot weigh.
pub const ADOPT_CONSEQUENCE: &str = "From now on this repository accepts what this key signs: its seals, and its changes to \
     branches, closing them included. Adopt only a key whose holder you trust with that.";

/// **What removing does**, as the remove card's consequence (decision 3), **below prikk
/// [`stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`]**.
///
/// At or above it the card says [`REMOVE_REFUSES_HISTORY`] instead, because from there removing a
/// key does a second thing.
pub const REMOVE_CONSEQUENCE: &str =
    "prikk will no longer accept this key's signatures in this repository.";

/// **What removing does from prikk 0.66** (RFC 084 decision 4), as the remove card's consequence.
///
/// **The second clause is a new fact, not a restatement.** Up to 0.65 a removal stopped signatures
/// counting: what the key signed no longer verified, and a reader could still build on top of it.
/// From [`stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`] every writer judges the whole
/// history behind what it builds on and **refuses before writing** when a record there is signed by
/// a key that no longer counts -- so a removal does not only mark history, it closes it to further
/// work. Measured at both ceilings, over four writers
/// (`rfc084_a_write_over_untrusted_history_is_prikks_refusal`).
///
/// **It says *here*, as the card's other sentences do,** because the removal is of this
/// repository's trust and nothing else: the key keeps working wherever else it is adopted.
pub const REMOVE_REFUSES_HISTORY: &str = "prikk will no longer accept this key's signatures here, and will refuse to build on history \
     it signed.";

/// **What removing one of two ids does** (RFC 084 decision 5, amended 2026-12-14), below prikk
/// [`stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`].
///
/// **It is about the id, because that is what a signature names.** Where this repository holds the
/// same public key under another id too, [`REMOVE_CONSEQUENCE`]'s *this key's signatures* is false:
/// prikk goes on accepting what the key signs under the id that stays. What stops is what was
/// signed under **this** id, which the suite measured at both ceilings
/// (`rfc084_one_key_under_two_ids_is_said_to_stay_trusted`): prikk's plan counts those objects,
/// `verify` faults them, and a block sealed afterwards under the surviving id is counted as sound.
pub const REMOVE_CONSEQUENCE_THIS_ID: &str =
    "prikk will no longer accept what was signed under this id here.";

/// **What removing one of two ids does from prikk 0.66** (RFC 084 decision 5, amended
/// 2026-12-14), as [`REMOVE_REFUSES_HISTORY`] is for a key held under one id.
///
/// The second clause is decision 4's, narrowed the same way: from
/// [`stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`] a writer refuses to build on
/// history **signed under this id**, and not on history the key signed under the id that stays --
/// measured by sealing a branch forked before the removed id's own seal, which prikk accepted and
/// counted.
pub const REMOVE_REFUSES_HISTORY_THIS_ID: &str = "prikk will no longer accept what was signed under this id here, and will refuse to build on \
     history signed under it.";

/// stikk's words over prikk's own plan, on the remove card (RFC 084 decision 4).
///
/// **It names who is speaking.** What follows is prikk's prose, counted by prikk, and stikk
/// promises nothing about its wording -- the label is the whole of stikk's claim about it.
pub const REMOVE_PLAN_LABEL: &str = "What prikk says this would stop";

/// stikk's heading over prikk's own words when the **plan** is refused (RFC 084 decision 4).
///
/// **A removal prikk cannot plan is one stikk will not describe.** The card shows this, prikk's
/// refusal under it, and no Confirm: a reader asked to weigh a removal is owed what it would cost,
/// and a card that cannot say has nothing to ask.
pub const PRIKK_REFUSED_REMOVE_PLAN: &str = "prikk could not say what removing this key would stop";

/// The guard for an id already adopted **with this very key** (decision 2). Not a refusal of
/// prikk's: stikk answers it from the list it just read, and spawns no `add`.
pub const ALREADY_TRUSTED: &str = "This repository already trusts this key.";

/// The guard for removing an id that is not adopted (decision 3). prikk exits 0 for this and
/// says *"maintainer key was not trusted"* (F1); stikk says it without the spawn.
pub const NO_LONGER_TRUSTED: &str = "This repository no longer trusts this key.";

/// The guard for removing the only adopted key — prikk refuses it, *"cannot remove the last
/// trusted maintainer key; a repository policy must not be explicitly empty"* (F4), and stikk
/// says what to do instead before asking.
pub const LAST_KEY: &str =
    "prikk keeps at least one trusted key; adopt another before removing this one.";

/// **On the remove card below prikk [`stikk_prikk::REMOVAL_PLAN_FROM_MINOR`]** (decision 3), above
/// the consequence.
///
/// **It says *if*, because stikk cannot count.** `log-report-v1` does not say which key sealed
/// each block (F4), so the blocks a removal would un-verify are not knowable from JSON. The
/// measured worst case is the whole sealed history: removing the key that sealed it makes every
/// block, its ref-state and its ref-update read *"has no trusted MAINTAINER signature"* and the
/// verdict fail `publication-trust` — and adopting the same key under the same id again repairs
/// it.
///
/// **From prikk 0.61 the card says prikk's count instead** (RFC 084 decision 4): `trust maintainer
/// remove --plan-only` names, by object kind and by ref, what the removal would stop verifying, and
/// those lines go on the card verbatim under [`REMOVE_PLAN_LABEL`]. A hedge beside a count would
/// say less about more, so this sentence is **not shown there**. It stays, word for word, below the
/// band, where it is still the whole of what stikk can say.
pub const REMOVE_MAY_FAIL_VERIFY: &str = "If this key sealed blocks in this repository, Verify will fail them until the same key is \
     adopted again under the same id.";

/// Added to the remove card where the row is the reader's own key (decision 3).
pub const REMOVE_YOUR_OWN: &str =
    "This is your own key. After removing it, you cannot seal here until it is adopted again.";

/// Added after a removal: stikk points at Verify rather than running it (decision 7).
///
/// **It names the view, not a key** (RFC 061 decision 5): it said `V`, which is `v` now, and the
/// key line is the one place a key is named.
pub const REMOVED_SEE_VERIFY: &str = "Open Verify to see what it says now.";

/// **The security event** (decision 4), shown where an id is adopted under a *different* key.
///
/// **No id in the sentence** (`C-T2a`, RFC 044 C1): the id and both public keys are the card's
/// own rows, each repository text, so stikk's words stay stikk's.
pub const TWO_KEYS_ONE_ID: &str = "This repository already trusts a different key under that id. Two keys cannot share an id: \
     an id travels in every signature. If its owner really has a new key, they must sign under \
     a new id, and you adopt it under that one. If they did not tell you they changed keys, \
     treat this key as someone else's.";

/// **One key has one id here** (RFC 084 decision 5), where the list already holds the given public
/// key under a different id.
///
/// **Not the security event.** [`TWO_KEYS_ONE_ID`] is one id over two keys, which is someone else's
/// key arriving under a name you trust; this is one key under two ids, which is ordinary confusion
/// and prikk allows it (measured: `prikk trust maintainer add` accepts a second id for a key it
/// already trusts, at every version in band). What it costs is told rather than guarded against by
/// prikk: **removing one of the two left stikk saying the key was gone when it was still trusted**
/// under the other, and `verify` passing said so. stikk adopts a key under one id, and says why.
///
/// **The id is in the sentence**, unlike [`TWO_KEYS_ONE_ID`]'s: this is a block, not a card, so
/// there is no row to put it in, and the id is the one thing a reader needs in order to go and look
/// at it. Every front end draws a blocked sentence through `inert`, as it draws prikk's own prose.
#[must_use]
pub fn already_trusted_as(other_id: &str) -> String {
    format!(
        "This repository already trusts this key, as {other_id}. stikk adopts a key under one id: \
         under two, removing one would leave it trusted under the other."
    )
}

/// **What a removal of one of two ids leaves behind** (RFC 084 decision 5, amended 2026-12-14):
/// the notice on the remove card, and the sentence above prikk's lines on the result.
///
/// **One sentence in both places, because it is one fact.** The card says it before the reader
/// decides and the result says it after, and a reader who reads only the second is owed the same
/// words as one who read the first.
///
/// **What it claims is prikk's, and was measured before it shipped** (both ceilings,
/// `rfc084_one_key_under_two_ids_is_said_to_stay_trusted`): after `sealer` was removed, the same
/// public key sealed a block under `sealer-again`, prikk's own report counted it
/// (`sealed-block <id>: sealer-again`), and no publication-trust finding named it. What stopped
/// is what the removed id signed, which the card's consequence says in its own words.
///
/// **The id is in the sentence**, as [`already_trusted_as`]'s is: it is the one thing a reader
/// needs in order to go and look, and a notice has no row to put it in.
///
/// **Shown below prikk 0.68 only** (RFC 086 decision 4;
/// [`stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR`]). At 0.68 prikk's own remove plan says
/// this, in its own words, among the lines the card already shows — measured at 0.68 and 0.70
/// (`m68.txt` T3) — so adding the sentence beside them would say one fact twice, which is what
/// decision 4 is about. 0.67's plan says nothing about the other id, so the sentence is still
/// stikk's there. **The consequence sentence above is unchanged at every version**: it says what
/// the removal *stops*, which prikk's plan does not.
#[must_use]
pub fn stays_trusted_as(other_id: &str) -> String {
    format!(
        "This key is also trusted here as {other_id}, and stays trusted: what it signs under \
         {other_id} still counts."
    )
}

/// stikk's heading over prikk's own words when an adopt is refused (decision 5).
pub const PRIKK_REFUSED_ADOPT: &str = "prikk refused to adopt this key";

/// The checks stikk makes on what was typed, before prikk is asked (decision 2).
pub const PUBLIC_KEY_SHAPE: &str =
    "A public key is exactly 64 characters, 0-9 and a-f. Ask its owner for the key prikk printed.";

/// Said where the id is empty or carries whitespace or a control character.
///
/// **The check every id must pass, including one being removed** (RFC 084 decision 6): an id stikk
/// cannot read at all is one it cannot pass to prikk either. [`KEY_ID_CHARACTERS`] and
/// [`KEY_ID_LENGTH`] and [`KEY_ID_DEVICE_NAME`] are the adopt-only half, because an id adopted
/// before a rule existed must stay removable.
pub const KEY_ID_SHAPE: &str =
    "A key id cannot be empty and cannot contain spaces or control characters.";

/// **prikk's own character rule for a key id**, said in stikk's words (RFC 084 decision 6).
///
/// Read at the `0.67.0` tag, in `validate_maintainer_key_id_storage_safety`
/// (`crates/prikk-store/src/foundation/layout.rs`): a key id must be non-empty and every byte must
/// be ASCII alphanumeric, `-` or `_`. prikk refuses the rest as *"maintainer key id is not
/// storage-safe"*, and stikk refuses it before asking, in a sentence a reader can act on.
///
/// The same bytes are [`KEY_ID_LENGTH`]'s rule's, which prikk asks first.
pub const KEY_ID_CHARACTERS: &str = "A key id can hold only letters a-z and A-Z, digits, `-` and `_`. prikk refuses anything else, \
     because it stores the id as a name.";

/// **prikk's length limit for a key id**, said in stikk's words (RFC 084 decision 6).
///
/// Read at the `0.67.0` tag, in `Signature::key_id_problem`
/// (`crates/prikk-object/src/signature.rs`), against `SIGNATURE_KEY_ID_MAX_LEN = 128` -- **present
/// since 0.55.0 at least**, and asked of every signature, not only of an argument: a longer id
/// could not be signed under even if it were stored. prikk's own words are *"a key id must be at
/// most 128 bytes"*.
///
/// **The suite is what found it.** The first reading of prikk's source for this decision looked only
/// at `validate_maintainer_key_id_storage_safety`, found no cap there, and concluded prikk had none
/// -- so stikk offered a 129-byte id that prikk then refused
/// (`rfc084_the_ids_stikk_takes_are_the_ids_prikk_takes`, which is the run that failed it). The
/// handoff's *at most 128 bytes* was right.
pub const KEY_ID_LENGTH: &str = "A key id can be at most 128 bytes. prikk refuses a longer one, because the id travels inside \
     every signature made under it.";

/// **prikk's device-name rule for a key id**, said in stikk's words (RFC 084 decision 6).
///
/// Read at the `0.67.0` tag, in `is_windows_reserved_name`
/// (`crates/prikk-object/src/path.rs`), which `validate_maintainer_key_id_storage_safety` calls:
/// the name is upper-cased and compared against `CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9` and
/// `LPT1`-`LPT9`. **Checked whatever system prikk runs on**, so a repository stays portable.
///
/// **Two rows of prikk's rule cannot be reached through a key id**, and stikk does not repeat them:
/// the comparison is made on the part before the first `.`, and the list also holds `COM` and `LPT`
/// with superscript digits -- but [`KEY_ID_CHARACTERS`] has already refused a `.` and every
/// non-ASCII byte by the time this is asked.
pub const KEY_ID_DEVICE_NAME: &str = "That is a device name on Windows (CON, PRN, AUX, NUL, COM1 to COM9, LPT1 to LPT9). prikk \
     refuses it as a key id on every system, so that a repository stays portable. Ask its owner \
     for another id.";

/// **The id prikk itself would give this key** — `ed25519-` and the first 16 characters of the
/// public key (prikk 0.45.0's rule, the one `setup` and `key generate --out` follow).
///
/// Used twice: to prefill the id prompt, and to decide whether the adopt card carries
/// [`not_the_default_id`]'s notice. **prikk does not tie an id to its key** (RFC 056 F3) — it
/// accepted `ed25519-2222222222222222` for a key whose default id is quite different — so a
/// mismatch is legitimate when the owner signs under a chosen id, and is also what a mix-up
/// looks like. stikk says which it is looking at and lets the reader decide.
///
/// A key shorter than 16 characters cannot be prikk's, and gets whatever it has: this is a
/// suggestion, and [`check_public_key`] is what refuses a malformed one.
#[must_use]
pub fn default_key_id(public_key: &str) -> String {
    let head: String = public_key.chars().take(16).collect();
    format!("ed25519-{head}")
}

/// **Whether the id typed is the one prikk gives this key** (RFC 079 decision 3).
///
/// The prompt says one of two things that are not the same claim: that this is the key's own
/// default id, or that it is another one, which is allowed and must be the id its owner signs
/// with. **The comparison is here rather than in a renderer** — the terminal was making it by
/// comparing the typed text with [`default_key_id`] (`stikk-tui`'s `render_trust_key_id`), so a
/// change to how the default is formed would have left that claim behind, and the desktop app
/// would have compared a second time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyIdTyped {
    /// The id prikk gives this key.
    TheDefault,
    /// Another id. prikk does not tie an id to its key (RFC 056 F3), so this is legitimate.
    Another,
}

/// [`KeyIdTyped`], for `typed` beside the key it is being adopted for.
#[must_use]
pub fn key_id_typed(public_key: &str, typed: &str) -> KeyIdTyped {
    if typed == default_key_id(public_key) {
        KeyIdTyped::TheDefault
    } else {
        KeyIdTyped::Another
    }
}

/// The notice for [`KeyIdTyped::TheDefault`] — the other half of [`not_the_default_id`], moved
/// here beside it (RFC 079 decision 3) so both front ends state the same two claims.
pub const THE_DEFAULT_ID: &str = "This is the id prikk gives this key. If its owner signs under a different one, type that \
     instead.";

/// The notice for an id that is not [`default_key_id`] (decision 2).
#[must_use]
pub fn not_the_default_id(public_key: &str) -> String {
    format!(
        "This id is not this key's default ({}). That is allowed, but it must be the id its \
         owner signs with: ask them.",
        default_key_id(public_key)
    )
}

/// What stikk checks about a typed public key, before prikk is asked (decision 2).
///
/// **Trimmed first**, because a pasted key carries whatever the terminal added around it. The
/// shape is prikk's own: *"maintainer public key must be 64 lowercase hex characters"* (F1).
/// Returning stikk's sentence rather than an error is what lets the prompt stay open.
pub fn check_public_key(typed: &str) -> std::result::Result<String, String> {
    let trimmed = typed.trim();
    if trimmed.chars().count() == 64
        && trimmed
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    {
        Ok(trimmed.to_string())
    } else {
        Err(PUBLIC_KEY_SHAPE.to_string())
    }
}

/// What stikk checks about a typed key id (decision 2).
///
/// **Not emptiness alone.** An id travels in every signature and is drawn in every card, so a
/// control character or a space in one would be a value stikk cannot show faithfully and prikk
/// would carry anyway.
pub fn check_key_id(typed: &str) -> std::result::Result<String, String> {
    let trimmed = typed.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_whitespace() || c.is_control()) {
        Err(KEY_ID_SHAPE.to_string())
    } else {
        Ok(trimmed.to_string())
    }
}

/// **The id an adopt may ask prikk for** (RFC 084 decision 6): [`check_key_id`]'s check, and then
/// prikk's own rule.
///
/// **Split from [`check_key_id`] on purpose.** A removal's id comes from prikk's own list, and an id
/// adopted before a rule existed must stay removable -- so `remove_preview` keeps the older, thinner
/// check and this one is asked only where a reader is typing an id for prikk to accept. An id prikk
/// lists that this function refuses would be a defect, which is why the two are not one.
///
/// **Each refusal is one sentence of stikk's**, naming the rule rather than echoing prikk's
/// `maintainer key id is not storage-safe`: the prompt stays open, and a reader can fix what they
/// typed without running anything.
///
/// # Errors
/// The sentence to show: [`KEY_ID_SHAPE`], [`KEY_ID_LENGTH`], [`KEY_ID_CHARACTERS`] or
/// [`KEY_ID_DEVICE_NAME`].
pub fn check_key_id_to_adopt(typed: &str) -> std::result::Result<String, String> {
    let id = check_key_id(typed)?;
    // **In prikk's own order** (`Signature::key_id_problem`, then
    // `validate_maintainer_key_id_storage_safety`): length before bytes, so that a long id gets the
    // sentence prikk's own refusal would give it rather than a character complaint.
    if id.len() > 128 {
        return Err(KEY_ID_LENGTH.to_string());
    }
    if !id
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err(KEY_ID_CHARACTERS.to_string());
    }
    if is_a_windows_device_name(&id) {
        return Err(KEY_ID_DEVICE_NAME.to_string());
    }
    Ok(id)
}

/// prikk's `is_windows_reserved_name`, for the ids that can reach it (RFC 084 decision 6).
fn is_a_windows_device_name(id: &str) -> bool {
    const STEMS: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    let upper = id.to_ascii_uppercase();
    STEMS.contains(&upper.as_str())
}

/// **Whether an id is shaped like a key's own derived id** (RFC 084 decision 6): `ed25519-` and
/// exactly 16 lowercase hex digits, which is [`default_key_id`]'s shape.
///
/// From [`stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR`] prikk accepts an id of this shape
/// **only** when it is that key's own, and refuses the rest as `maintainer-key-id-not-the-keys`.
#[must_use]
pub fn looks_like_a_fingerprint(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("ed25519-") else {
        return false;
    };
    rest.len() == 16 && rest.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// **Said where a fingerprint-shaped id is not this key's own** (RFC 084 decision 6), at prikk
/// [`stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR`] and above.
///
/// **It names the id prikk would accept**, because that is the only thing a reader can do about it
/// besides choosing a label of their own.
#[must_use]
pub fn not_this_keys_fingerprint(public_key: &str) -> String {
    format!(
        "An id of this shape is a key's own fingerprint, and prikk accepts it only for the key it \
         belongs to. This key's own is {}. Any other label is fine.",
        default_key_id(public_key)
    )
}

/// The two keys that cannot share an id (decision 4), for the card that says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoKeysOneId {
    /// The id both claim. Repository text.
    pub key_id: String,
    /// The public key this repository has already adopted under it.
    pub adopted: String,
    /// The public key that was offered for it.
    pub given: String,
}

/// The heading today's two-keys card carries (RFC 056 decision 4), now one of two headings the
/// same card renders (RFC 063 decision 8).
pub const TWO_KEYS_ONE_ID_HEADING: &str =
    "This repository already trusts a different key under that id";

/// The line a **removed** id's conflict adds beneath [`TWO_KEYS_ONE_ID`] (RFC 063 decision 7).
///
/// It is the whole difference between prikk's two conflicts: the id is not in the trust list, and
/// a reader who just looked at that list would otherwise have no way to make sense of the
/// refusal.
pub const ID_REMOVED_BUT_BOUND: &str =
    "This id was removed here, but stays bound to the key it was first adopted with.";

/// The heading for a seal that does not verify against the key trusted under its id (RFC 063
/// decision 8).
pub const INVALID_SEAL_HEADING: &str =
    "A seal in this bundle does not match the key you trust under its id";

/// The line the `invalid`-seal warning adds **when stikk has no key to show** beside the id
/// (review v1 D1).
///
/// The `trusted here` row is left out rather than filled with a placeholder — a row's value is
/// repository text, and stikk inventing one would be stikk claiming a key it never read — so the
/// absence is explained here instead. **What prikk found is unaffected**: prikk checked the
/// signature against the adopted key whether or not stikk could list it.
pub const KEY_TRUSTED_HERE_UNREAD: &str = "stikk could not read the key this repository trusts under that id, so it is not shown here. \
     prikk checked the signature against it all the same.";

/// The body beneath [`INVALID_SEAL_HEADING`] (RFC 063 decision 8), continuing its sentence.
pub const INVALID_SEAL: &str = "it may be forged, or another person signs under the same id. Do not import it until you have \
     asked the sender. If it is theirs, they must sign under a distinct id, and you adopt that \
     one.";

/// One labelled row of a [`SecurityWarning`]: stikk's label, and repository text beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarningRow {
    /// stikk's own label — never repository text.
    pub label: &'static str,
    /// The value, which **is** repository text and reaches the terminal through `inert`
    /// (`C-T2a`).
    pub value: String,
}

/// **A security warning's content: one type, three callers** (RFC 063 decision 8).
///
/// *"Security warning" means this card's form* — its title, its heading, its labelled rows and
/// its **Esc-only** actions. There is deliberately no second overlay that looks the same: a twin
/// would drift, and the one thing every caller here needs is that the card looks identical
/// wherever it comes from, because that is what makes it recognizable as the event it is.
///
/// Its three callers:
/// - stikk's own guard, from the trust list, for an id adopted under a different key (RFC 056
///   decision 4) — the only one that can show **both** public keys;
/// - prikk's two typed key-id conflicts on an adopt (RFC 063 decision 7), where prikk's own
///   sentence travels as [`Self::detail`];
/// - a bundle whose seal does not verify against the key trusted under its id (decision 6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecurityWarning {
    /// The heading, in stikk's own words.
    pub heading: &'static str,
    /// Labelled rows, in the order they are drawn.
    pub rows: Vec<WarningRow>,
    /// The body, as paragraphs in stikk's own words.
    pub body: Vec<&'static str>,
    /// prikk's own sentence, where there is one, shown verbatim beneath the body (`ER-02`).
    pub detail: Option<String>,
}

/// stikk's own guard: the id is adopted here, under a different key (RFC 056 decision 4).
///
/// **The only caller with both public keys**, because it answered from the list rather than from
/// a refusal — and seeing that the two differ is the whole of what this card is for.
#[must_use]
pub fn two_keys_warning(conflict: &TwoKeysOneId) -> SecurityWarning {
    SecurityWarning {
        heading: TWO_KEYS_ONE_ID_HEADING,
        rows: vec![
            WarningRow {
                label: "key id",
                value: conflict.key_id.clone(),
            },
            WarningRow {
                label: "already trusted",
                value: conflict.adopted.clone(),
            },
            WarningRow {
                label: "offered now",
                value: conflict.given.clone(),
            },
        ],
        body: vec![TWO_KEYS_ONE_ID],
        detail: None,
    }
}

/// prikk's own key-id conflict on an adopt (RFC 063 decision 7).
///
/// **Two rows, not three**: a removed id is not in the trust list, so stikk cannot show the key
/// it stays bound to — and inventing a row for it would be stikk claiming a key it never read.
/// prikk's sentence carries the rest, verbatim.
#[must_use]
pub fn key_id_conflict_warning(
    conflict: stikk_prikk::KeyIdConflict,
    key_id: &str,
    offered: &str,
    message: String,
) -> SecurityWarning {
    let mut body = vec![TWO_KEYS_ONE_ID];
    if conflict == stikk_prikk::KeyIdConflict::BoundToRemovedKey {
        body.push(ID_REMOVED_BUT_BOUND);
    }
    SecurityWarning {
        heading: TWO_KEYS_ONE_ID_HEADING,
        rows: vec![
            WarningRow {
                label: "key id",
                value: key_id.to_string(),
            },
            WarningRow {
                label: "offered now",
                value: offered.to_string(),
            },
        ],
        body,
        detail: Some(message),
    }
}

/// A seal that does not verify against the key trusted under its id (RFC 063 decisions 6 and 8).
///
/// `trusted_here` is the public key adopted under that id, where stikk read the list — the thing
/// the signature was checked against. Where the list was not read, the row is left out rather
/// than filled with a placeholder.
#[must_use]
pub fn invalid_seal_warning(key_id: &str, trusted_here: Option<&str>) -> SecurityWarning {
    let mut rows = vec![WarningRow {
        label: "key id",
        value: key_id.to_string(),
    }];
    let mut body = vec![INVALID_SEAL];
    match trusted_here {
        Some(public_key) => rows.push(WarningRow {
            label: "trusted here",
            value: public_key.to_string(),
        }),
        // **The row is left out and its absence is said** (review v1 D1): the warning itself is
        // prikk's finding and does not depend on stikk reading the list.
        None => body.push(KEY_TRUSTED_HERE_UNREAD),
    }
    SecurityWarning {
        heading: INVALID_SEAL_HEADING,
        rows,
        body,
        detail: None,
    }
}

/// **What a trust confirmation was armed with** (RFC 086 decision 6, third amendment): the
/// preview it was built for, and **the trusted keys the card was drawn from**, both private.
///
/// **Commit's [`crate::CommitToken`] is the shape** (RFC 030): a confirmation that re-reads what
/// its card described needs the card's own reading to compare against, and a caller able to hand in
/// a different one would make that comparison meaningless. The only way to get one is
/// [`adopt_preview`] or [`remove_preview`], and the only things that consume one are
/// [`adopt_confirm_and_execute`] and [`remove_confirm_and_execute`].
///
/// **Why the list and not `trust_tip`** (decision 6, point 1): the list is what the card was built
/// from, and every write prikk makes changes it -- an adopt adds a row, a remove and a retire take
/// one away (`m70-trust.txt` T2, T6). A tip is a second fact to keep reading.
#[derive(Debug)]
pub struct TrustToken {
    preview: PreviewToken,
    /// The answer `trusted_keys` gave while this card was built -- `TrustedKeys` whole, so
    /// `Unavailable` compares as itself rather than as an empty list.
    keys: TrustedKeys,
}

impl TrustToken {
    /// **Core's judgment of the evidence for this confirmation** (RFC 079 Handoff C §0.4), so the
    /// program can ask before the token leaves and get the answer the worker will give.
    ///
    /// Forwards to [`crate::confirm::judge_evidence`], as [`crate::CommitToken`] does -- there is
    /// still one judgment, and the inner preview stays private.
    ///
    /// # Errors
    /// [`stikk_model::StikkError::Declined`] when the evidence does not satisfy this tier.
    pub fn judge_evidence(&self, evidence: &Evidence) -> Result<()> {
        crate::confirm::judge_evidence(&self.preview, evidence)
    }

    /// The tier this trust write's confirmation must satisfy.
    #[must_use]
    pub fn tier(&self) -> stikk_model::Tier {
        self.preview.tier()
    }

    /// The fact set the confirmation surface renders, stamped at preview time.
    #[must_use]
    pub fn summary(&self) -> &crate::ConfirmationSummary {
        self.preview.summary()
    }
}

/// Whether adopting is offered, and the token that arms it (RFC 056 decision 2).
#[derive(Debug)]
pub enum AdoptPreview {
    /// stikk will not: its own sentence. **Nothing was spawned.**
    Blocked(String),
    /// The id is adopted under a different key. **Not a confirmation** (decision 4): the card
    /// has no confirm key, and no `add` was spawned.
    ///
    /// Carries the shared [`SecurityWarning`] (RFC 063 decision 8), so this card and the two the
    /// RFC adds are one renderer with three callers.
    TwoKeys(Box<SecurityWarning>),
    /// Armed. Confirm by typing the key id.
    Ready {
        /// Single-use, step-scoped, and carrying the list this card was drawn from.
        token: Box<TrustToken>,
    },
}

/// Whether removing is offered, and the token that arms it (decision 3).
#[derive(Debug)]
pub enum RemovePreview {
    /// stikk will not: its own sentence. **Nothing was spawned.**
    Blocked(String),
    /// Armed. Confirm by typing the key id.
    Ready {
        /// Single-use, step-scoped, and carrying the list this card was drawn from.
        token: Box<TrustToken>,
    },
}

/// stikk's own name for each operation, on the card and in every error.
pub const ADOPT_OPERATION: &str = "Adopt key";
/// As [`ADOPT_OPERATION`].
pub const REMOVE_OPERATION: &str = "Remove key";

/// Preview adopting `public_key` under `key_id` (RFC 056 decision 2).
///
/// **Both guards live here**, inside `confirm::preview`, so `confirm` takes them again at the
/// moment the user answers — the shape `import_preview` uses. Each declines with **no `add`
/// spawned**: a guard that declined after the write would be no guard.
///
/// The inputs are checked before prikk is asked at all, and a failure is stikk's sentence, not
/// an error: the frontend keeps its prompt open and says it.
///
/// # Errors
/// Propagates a [`stikk_model::StikkError`] from the reads this preview makes.
pub fn adopt_preview(
    prikk: &impl Prikk,
    repo: &Path,
    readiness: stikk_model::Readiness,
    key_id: &str,
    public_key: &str,
) -> Result<AdoptPreview> {
    let (key_id, public_key) = match (check_key_id_to_adopt(key_id), check_public_key(public_key)) {
        (Ok(id), Ok(key)) => (id, key),
        (Err(said), _) | (_, Err(said)) => return Ok(AdoptPreview::Blocked(said)),
    };
    // **Read-only is declined before anything is read**, in the gate's own words. The gate runs
    // again inside `confirm`, which is the rule this preview follows throughout.
    if let Err(error) = confirm::capability_gate(ADOPT_OPERATION, RequestCategory::Trust, readiness)
    {
        return Ok(AdoptPreview::Blocked(error.to_string()));
    }
    let mut conflict = None;
    // **The list this card is built from, kept for the token** (RFC 086 decision 6, point 1).
    // Taken here rather than read again at Confirm: the card's rows and the comparison must be the
    // same reading, or the check would compare two answers neither of which the reader saw.
    let mut card_keys = None;
    let (view, token): (ReadView, _) = confirm::preview(
        prikk,
        repo,
        Intent {
            category: RequestCategory::Trust,
            operation: ADOPT_OPERATION,
        },
        || {
            let listed = prikk.trusted_keys(repo)?;
            card_keys = Some(listed.clone());
            let keys = match listed {
                TrustedKeys::Listed(keys) => keys,
                TrustedKeys::Unavailable => {
                    let minor = prikk.handshake()?.version.minor;
                    return Ok(blocked(&trust_unavailable(minor), ADOPT_OPERATION));
                }
            };
            // **One key, one id** (RFC 084 decision 5). Checked before the id's own row, because
            // an id that is not adopted at all is the case this catches: prikk would accept the
            // second id, and removing either would then leave stikk saying the key was gone.
            if !keys.iter().any(|key| key.key_id == key_id)
                && let Some(other) = keys.iter().find(|key| key.public_key == public_key)
            {
                return Ok(blocked(&already_trusted_as(&other.key_id), ADOPT_OPERATION));
            }
            if let Some(adopted) = keys.iter().find(|key| key.key_id == key_id) {
                if adopted.public_key == public_key {
                    return Ok(blocked(ALREADY_TRUSTED, ADOPT_OPERATION));
                }
                // **The security event** (decision 4). It is not a confirmation, so the card is
                // carried out of here rather than armed.
                conflict = Some(TwoKeysOneId {
                    key_id: key_id.clone(),
                    adopted: adopted.public_key.clone(),
                    given: public_key.clone(),
                });
                return Ok(blocked(TWO_KEYS_ONE_ID, ADOPT_OPERATION));
            }
            // **A fingerprint-shaped id must be this key's own** (RFC 084 decision 6), from the
            // version prikk began refusing anything else. Decided here rather than in
            // `check_key_id_to_adopt`, because it is the only part of the rule that depends on the
            // key and on prikk's version, and neither reaches a check on what was typed.
            //
            // **Last of the four, and the suite is what put it here.** An id of another key's
            // shape may also be an id this repository already trusts, and then the reader is owed
            // the security event above and not this: *Two keys, one id* names both public keys,
            // where this sentence names only the label to pick instead. RFC 056's adopt leg
            // measures that case, and failed when this check ran first.
            let minor = prikk.handshake()?.version.minor;
            if minor >= stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR
                && looks_like_a_fingerprint(&key_id)
                && key_id != default_key_id(&public_key)
            {
                return Ok(blocked(
                    &not_this_keys_fingerprint(&public_key),
                    ADOPT_OPERATION,
                ));
            }
            let mut summary = summary(ADOPT_OPERATION, ADOPT_CONSEQUENCE);
            // **The id is the target row; the key is an aside's body.** Measured at 80
            // columns: a target row and an aside's *name* are each drawn unwrapped, and a
            // 64-character public key does not fit on either -- it was clipped mid-key, which
            // is the one value on this card a reader may want to compare character by
            // character. An aside's body wraps, and hard-splits a word this long.
            summary.target_ids = vec![confirm::TargetId::named("key id", key_id.clone())];
            // **The typed evidence is the key id** (§7 trap 1), matched exactly by `confirm`.
            summary.target_name = Some(key_id.clone());
            summary.notices = Vec::new();
            // **Only for an id prikk allows** (RFC 084 decision 6): a fingerprint-shaped id of
            // another key is refused above from
            // `stikk_prikk::KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR`, so *"That is allowed"* is said
            // only where it is -- below that version, where prikk really does accept it.
            if key_id != default_key_id(&public_key) {
                summary.notices.push(not_the_default_id(&public_key));
            }
            summary.asides = vec![confirm::Aside {
                before: "the public key",
                name: String::new(),
                after: "",
                body: vec![
                    public_key.clone(),
                    WHAT_TRUST_MEANS.to_string(),
                    WHERE_TO_GET_THE_KEY.to_string(),
                ],
            }];
            Ok((ReadView::Ready, summary))
        },
    )?;
    if let Some(conflict) = conflict {
        return Ok(AdoptPreview::TwoKeys(Box::new(two_keys_warning(&conflict))));
    }
    Ok(match view {
        ReadView::Blocked(reason) => AdoptPreview::Blocked(reason),
        // **`Ready` is reached only through the closure above**, which sets `card_keys` before
        // anything else -- so the `unwrap_or` is a shape the compiler asks for and not a case:
        // an armed card without a list it was drawn from cannot exist. `Unavailable` is the one
        // value that can never be wrong here, because a list stikk never got is blocked above.
        ReadView::Ready => AdoptPreview::Ready {
            token: Box::new(TrustToken {
                preview: token,
                keys: card_keys.unwrap_or(TrustedKeys::Unavailable),
            }),
        },
    })
}

/// Preview removing `key_id` (RFC 056 decision 3).
///
/// **Two guards, both inside the preview**: an id that is no longer adopted, and a list of one,
/// which prikk refuses (F4) and stikk declines without asking. Neither spawns `remove`.
///
/// # Errors
/// Propagates a [`stikk_model::StikkError`] from the reads this preview makes.
pub fn remove_preview(
    prikk: &impl Prikk,
    repo: &Path,
    readiness: stikk_model::Readiness,
    key_id: &str,
) -> Result<RemovePreview> {
    let key_id = match check_key_id(key_id) {
        Ok(id) => id,
        Err(said) => return Ok(RemovePreview::Blocked(said)),
    };
    if let Err(error) =
        confirm::capability_gate(REMOVE_OPERATION, RequestCategory::Trust, readiness)
    {
        return Ok(RemovePreview::Blocked(error.to_string()));
    }
    // As the adopt card's: the list this one is drawn from, kept for the token.
    let mut card_keys = None;
    let (view, token): (ReadView, _) = confirm::preview(
        prikk,
        repo,
        Intent {
            category: RequestCategory::Trust,
            operation: REMOVE_OPERATION,
        },
        || {
            let listed = prikk.trusted_keys(repo)?;
            card_keys = Some(listed.clone());
            let keys = match listed {
                TrustedKeys::Listed(keys) => keys,
                TrustedKeys::Unavailable => {
                    let minor = prikk.handshake()?.version.minor;
                    return Ok(blocked(&trust_unavailable(minor), REMOVE_OPERATION));
                }
            };
            let Some(row) = keys.iter().find(|key| key.key_id == key_id) else {
                return Ok(blocked(NO_LONGER_TRUSTED, REMOVE_OPERATION));
            };
            if keys.len() == 1 {
                return Ok(blocked(LAST_KEY, REMOVE_OPERATION));
            }
            // **prikk's own count, where prikk can give one** (RFC 084 decision 4). Asked after
            // both guards, so a removal stikk declines costs no spawn.
            let minor = prikk.handshake()?.version.minor;
            let plan = if minor < stikk_prikk::REMOVAL_PLAN_FROM_MINOR {
                None
            } else {
                match prikk.trust_remove_plan(repo, &key_id) {
                    Ok(stikk_prikk::RemovalPlan::Read(lines)) => Some(lines),
                    // **Above the band and unavailable is not a card** -- the seam answers
                    // `Unavailable` only below it, so this is stikk asking at the wrong version.
                    Ok(stikk_prikk::RemovalPlan::Unavailable) => None,
                    // **A removal prikk cannot plan is one stikk will not describe**: prikk's
                    // words, under stikk's heading, and no Confirm.
                    Err(error) => {
                        return Ok(blocked(
                            &format!("{PRIKK_REFUSED_REMOVE_PLAN}: {error}"),
                            REMOVE_OPERATION,
                        ));
                    }
                }
            };
            // **The same public key under another id** (RFC 084 decision 5, amended
            // 2026-12-14). prikk accepts one key under two ids, and **a signature names the id it
            // was made under** -- so what this removal stops is what *this id* signed, and the key
            // stays trusted under the other. Both halves were measured at both ceilings before
            // either sentence shipped (`rfc084_one_key_under_two_ids_is_said_to_stay_trusted`):
            // prikk's plan counts what the removed id signed and `verify` faults exactly those
            // objects, while a block sealed afterwards under the surviving id is counted sound by
            // prikk's own report. The list stikk has already read holds both rows, so this costs
            // no spawn.
            let also_trusted_as = keys
                .iter()
                .find(|key| key.public_key == row.public_key && key.key_id != key_id)
                .map(|key| key.key_id.clone());
            let consequence = match (
                also_trusted_as.is_some(),
                minor < stikk_prikk::WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR,
            ) {
                (false, true) => REMOVE_CONSEQUENCE,
                (false, false) => REMOVE_REFUSES_HISTORY,
                (true, true) => REMOVE_CONSEQUENCE_THIS_ID,
                (true, false) => REMOVE_REFUSES_HISTORY_THIS_ID,
            };
            let mut summary = summary(REMOVE_OPERATION, consequence);
            // As the adopt card: the id is the target row, the key is an aside's body, which
            // is the only one of the two that wraps a 64-character value.
            summary.target_ids = vec![confirm::TargetId::named("key id", key_id.clone())];
            summary.target_name = Some(key_id.clone());
            summary.asides = vec![confirm::Aside {
                before: "the public key",
                name: String::new(),
                after: "",
                body: vec![row.public_key.clone()],
            }];
            // **prikk's lines verbatim where there are any, and stikk's hedge where there are
            // not** (RFC 084 decision 4). The two never appear together: a count and an *if* about
            // the same blocks would say less about more.
            if let Some(lines) = plan {
                summary.asides.push(confirm::Aside {
                    before: REMOVE_PLAN_LABEL,
                    name: String::new(),
                    after: "",
                    body: lines,
                });
                summary.notices = Vec::new();
            } else {
                summary.notices = vec![REMOVE_MAY_FAIL_VERIFY.to_string()];
            }
            // **And where the key is held twice, what stays** (RFC 084 decision 5, amended) --
            // **below prikk 0.68 only** (RFC 086 decision 4). From 0.68 prikk's own remove plan
            // says it, in the lines just above this notice, and the card would then say one fact
            // twice. 0.67's plan says nothing about the other id, so there the notice stays.
            //
            // **Decided by the band, not by reading prikk's lines for a note** (`C-T2b`): a plan
            // searched for a sentence would stop saying it the day prikk rewords one.
            if let Some(other_id) = &also_trusted_as
                && minor < stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR
            {
                summary.notices.push(stays_trusted_as(other_id));
            }
            // **And a failed `key status` costs only this notice** (RFC 035 A3's rule): the
            // removal itself does not depend on knowing whose key this is.
            let mine = prikk
                .readiness(repo)
                .ok()
                .and_then(|report| report.maintainer.key_id.zip(report.maintainer.public_key));
            if is_yours(
                &TrustedKey {
                    key_id: key_id.clone(),
                    public_key: row.public_key.clone(),
                    // **Not part of *yours***: a defect is prikk's judgement of the binding, and
                    // `is_yours` compares the id and the key, which is the whole of it.
                    defect: None,
                    defect_message: None,
                },
                mine.as_ref(),
            ) {
                summary.notices.push(REMOVE_YOUR_OWN.to_string());
            }
            Ok((ReadView::Ready, summary))
        },
    )?;
    Ok(match view {
        ReadView::Blocked(reason) => RemovePreview::Blocked(reason),
        ReadView::Ready => RemovePreview::Ready {
            token: Box::new(TrustToken {
                preview: token,
                keys: card_keys.unwrap_or(TrustedKeys::Unavailable),
            }),
        },
    })
}

/// What a finished trust write leaves on screen (decision 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustWriteResult {
    /// prikk's own printed lines, verbatim -- **and nothing else** (RFC 086 Handoff B's review v1,
    /// C1).
    ///
    /// **Empty where prikk answered in JSON**, which an adopt does from prikk 0.56 (RFC 063
    /// decision 7). What stikk counted from that answer is [`Self::stikk_said`], and it is drawn
    /// in stikk's voice: both front ends draw this field under prikk's label, so a sentence of
    /// stikk's placed here is a sentence a reader is told prikk said (`C-T2b`, `ER-02`).
    pub printed: Vec<String>,
    /// **stikk's own sentence about this write**, where prikk left none to carry. Drawn **in
    /// stikk's voice**, above prikk's band, as [`Self::also_trusted_as`] is.
    ///
    /// Two writes reach it, and they never arrive together:
    /// - **an adopt from prikk 0.56**, which answers in JSON and prints nothing (RFC 063
    ///   decision 7): [`adopted_line`]'s words, counted from prikk's `key_id` and `adopted_count`
    ///   -- which is why they are stikk's and not prikk's, for prikk wrote neither sentence.
    /// - **a write below the band**, an adopt's or a removal's, where nothing was spawned at all:
    ///   [`trust_unavailable`]'s reason. **No reader reaches this one**: both previews refuse
    ///   below the band ([`adopt_preview`], [`remove_preview`]), so there is no confirmation to
    ///   finish, and the arm is answered rather than guessed. Its words are the trust list's --
    ///   on a write they would say *"Listing the keys"*, which is wrong -- and they get a sentence
    ///   of their own if it ever becomes reachable.
    ///
    /// **`None` wherever prikk has words of its own here**: an adopt below prikk 0.56 answers in
    /// prose and a removal always does, so both are in [`Self::printed`]; and an adopt prikk
    /// refused carries its sentence in [`Self::warning`], which is where a refusal belongs.
    ///
    /// **Named for the voice, not the write** (RFC 086 Handoff B's review v2, C2): `adopted` was
    /// true of the first case only, and a reader of the second was told the field held something
    /// it does not.
    pub stikk_said: Option<String>,
    /// The list as it is **now**, re-read through `trusted_keys` — the answer, where prikk's
    /// prose is its account of it.
    pub view: TrustView,
    /// **Whether this write changed the list** (RFC 086 decision 6, point 2, third amendment):
    /// [`Self::view`]'s reading compared with the one the confirmation checked against, which is
    /// the card's own. The heading is drawn from this and from nothing prikk said.
    ///
    /// **It is stikk's reads that answer it, not prikk's words** (`C-T2b`). prikk exits 0 whether
    /// it wrote or not -- *"nothing to do: doomed is not adopted any more"* for a second removal,
    /// `newly_added` `false` for a second adopt -- and F10 is what reading its heading off the
    /// assumption cost: *" Trust changed "* over *"nothing to do: …"*.
    ///
    /// **`false` is the measured claim**, so it is said only where the list really was read twice
    /// and found equal. A re-read that fails is `true`: stikk cannot say the list stood still when
    /// it could not read it.
    pub changed_the_list: bool,
    /// After a removal, [`REMOVED_SEE_VERIFY`]. stikk points at Verify and does not run it
    /// (decision 7): Verify can be slow on a large repository.
    pub see_verify: Option<&'static str>,
    /// **The security warning prikk's own refusal carried** (RFC 063 decision 7), where there is
    /// one: an adopt refused for a key-id conflict.
    ///
    /// It reaches the reader **here rather than from the preview** for the removed-id case,
    /// which the preview cannot see: a removed id is not in the trust list, so stikk's own guard
    /// finds nothing and prikk is the only one who knows (F7). Where this is `Some`, nothing was
    /// written and the list beneath is unchanged.
    pub warning: Option<Box<SecurityWarning>>,
    /// **Where a removed id's key is still adopted under another id**, the sentence to draw
    /// **above** `printed` -- which stays whole either way (`ER-02`).
    ///
    /// [`stays_trusted_as`]'s words, and the same ones the card carried before the reader
    /// confirmed (RFC 084 decision 5, amended 2026-12-14). **Decided from the list re-read after
    /// the write**, so it describes what this repository holds *now*: prikk's own lines above it
    /// are true of the removed id, and this is what they do not say.
    ///
    /// `None` where the key was held under one id -- there prikk's lines are the whole truth --
    /// and `None` after an adopt, which removes nothing.
    pub also_trusted_as: Option<String>,
}

/// Adopt the key this token was previewed for, then re-read the list (decision 1).
///
/// # Errors
/// As [`adopt_preview`], plus every refusal prikk raises — the one decision 5 shows under
/// [`PRIKK_REFUSED_ADOPT`], verbatim and matched on by nothing.
pub fn adopt_confirm_and_execute(
    prikk: &impl Prikk,
    repo: &Path,
    token: TrustToken,
    readiness: stikk_model::Readiness,
    evidence: Evidence,
    key_id: &str,
    public_key: &str,
) -> Result<Outcome<TrustWriteResult>> {
    let TrustToken {
        preview,
        keys: previewed,
    } = token;
    let confirmed = confirm::confirm(prikk, repo, preview, readiness, evidence)?;
    // **The list as it is at Confirm** (RFC 086 decision 6, point 1), read inside `execute` just
    // before the write, as commit re-reads the worktree (`commit.rs`). Carried back out because
    // the result's heading is decided by comparing it with the list read after the write, and a
    // third read would be a third answer.
    let mut at_confirm = None;
    let outcome = confirm::execute(prikk, repo, confirmed, || {
        let now = trust_now(prikk, repo, &previewed, ADOPT_OPERATION)?;
        let written = prikk.trust_add(repo, key_id, public_key);
        at_confirm = Some(now);
        written
    })?;
    let at_confirm = at_confirm.unwrap_or(previewed);
    // **prikk's own key-id conflict, as the security event it is** (RFC 063 decision 7). It
    // arrives *here* and not from the preview for the removed-id case: that id is not in the
    // trust list, so stikk's guard finds nothing and prikk is the only one who knows (F7).
    // Nothing was written, and the list is re-read all the same so the screen beneath says what
    // is true now.
    if let stikk_prikk::TrustWritten::KeyIdConflict { conflict, message } = &outcome.result {
        let (view, changed_the_list) = list_now(prikk, repo, &at_confirm)?;
        return Ok(Outcome {
            operation: outcome.operation,
            result: TrustWriteResult {
                printed: Vec::new(),
                // **Nothing was adopted**, so there is nothing for stikk to say: the card here
                // is prikk's refusal, carried as the security event it is.
                stikk_said: None,
                view,
                // **Measured, not assumed.** Nothing was written here, so the list is expected to
                // be the one Confirm read -- and it is still read and compared, because *expected*
                // is what the heading used to say and F10 is what that cost.
                changed_the_list,
                see_verify: None,
                // **An adopt never carries it** (RFC 084 decision 5): the sentence is about a
                // removal, and nothing was removed here.
                also_trusted_as: None,
                warning: Some(Box::new(key_id_conflict_warning(
                    *conflict,
                    key_id,
                    public_key,
                    message.clone(),
                ))),
            },
        });
    }
    written(prikk, repo, outcome, None, None, &at_confirm)
}

/// What an adopt prikk answered in JSON says to the reader (RFC 063 decision 7, §E0).
///
/// **The count is prikk's**, read from `trust-add-v1` rather than counted by stikk: the list is
/// re-read right after, and two numbers from two sources would eventually disagree on screen.
///
/// **And whether anything was adopted is prikk's too** (RFC 086 decision 6, point 3, third
/// amendment): `newly_added` is `false` when the id was already adopted with the same key, which
/// prikk treats as success and answers with exit 0 (`m70-trust.txt` T5). The card blocks that case
/// before Confirm, so only the race reaches here -- and until this amendment it was told *"Adopted
/// third. This repository now trusts 2 maintainer keys."*, a sentence untrue of the confirmation
/// that produced it.
///
/// **A field, not prikk's words.** The count's sentence is stikk's own either way; what changes is
/// which of the two it is.
#[must_use]
pub fn adopted_line(added: &stikk_prikk::TrustAdded) -> String {
    if added.newly_added {
        format!(
            "Adopted {}. This repository now trusts {} maintainer keys.",
            added.key_id, added.adopted_count
        )
    } else {
        format!(
            "{} was already adopted. This repository trusts {} maintainer keys.",
            added.key_id, added.adopted_count
        )
    }
}

/// Remove the key this token was previewed for, then re-read the list (decision 3).
///
/// # Errors
/// As [`remove_preview`], plus every refusal prikk raises.
pub fn remove_confirm_and_execute(
    prikk: &impl Prikk,
    repo: &Path,
    token: TrustToken,
    readiness: stikk_model::Readiness,
    evidence: Evidence,
    key_id: &str,
) -> Result<Outcome<TrustWriteResult>> {
    let TrustToken {
        preview,
        keys: previewed,
    } = token;
    let confirmed = confirm::confirm(prikk, repo, preview, readiness, evidence)?;
    // **One read at Confirm, for both jobs** (RFC 086 decision 6, point 1). It is the check -- the
    // list must still be the card's -- and it is where the removed id's public key comes from, for
    // the sentence naming the other id that still holds it (RFC 084 decision 5, amended). That key
    // used to come from a separate read above this, outside `execute` and with its failure
    // ignored; now a read that fails stops the write, as commit's worktree read does.
    let mut at_confirm = None;
    let mut removed_key = None;
    let outcome = confirm::execute(prikk, repo, confirmed, || {
        let now = trust_now(prikk, repo, &previewed, REMOVE_OPERATION)?;
        removed_key = match &now {
            TrustedKeys::Listed(keys) => keys
                .iter()
                .find(|key| key.key_id == key_id)
                .map(|key| key.public_key.clone()),
            TrustedKeys::Unavailable => None,
        };
        let written = prikk.trust_remove(repo, key_id);
        at_confirm = Some(now);
        written
    })?;
    let at_confirm = at_confirm.unwrap_or(previewed);
    written(
        prikk,
        repo,
        outcome,
        Some(REMOVED_SEE_VERIFY),
        removed_key
            .as_deref()
            .map(|public_key| (key_id, public_key)),
        &at_confirm,
    )
}

/// **The trusted keys at Confirm, or stale** (RFC 086 decision 6, point 1).
///
/// Re-reads the list and compares it with the one the card was built from -- each key's id, public
/// key and defect, in prikk's order, which is `TrustedKeys`'s own equality. **prikk is not run and
/// nothing is written** where they differ: the caller asks this before the write, inside
/// `confirm::execute`, exactly as commit's confirmation re-reads the worktree (RFC 030).
///
/// **A read that fails stops the write too.** The old code read this list with `.ok()` for a
/// sentence it could do without; a check cannot be skipped the same way -- a write confirmed
/// against a list stikk could not read is a write against nothing.
///
/// # Errors
/// [`stikk_model::StikkError::Stale`] with [`stikk_model::StaleCause::Trust`] where the list
/// changed, or whatever `trusted_keys` raises.
fn trust_now(
    prikk: &impl Prikk,
    repo: &Path,
    previewed: &TrustedKeys,
    operation: &'static str,
) -> Result<TrustedKeys> {
    let now = prikk.trusted_keys(repo)?;
    if now != *previewed {
        return Err(stikk_model::StikkError::Stale {
            operation: operation.to_string(),
            cause: stikk_model::StaleCause::Trust,
        });
    }
    Ok(now)
}

/// The list after a write, and **whether it differs from the one Confirm read** (RFC 086 decision
/// 6, point 2).
///
/// One read answers both, through [`view_of`]: the rows the result draws, and the comparison its
/// heading is decided by.
///
/// **A list stikk cannot read afterwards counts as changed.** *Trust unchanged* is the stronger
/// claim of the two -- it says stikk read the list and found it the same -- so it is said only
/// where that happened. prikk was asked to write and did not refuse; what the repository holds now
/// is simply unknown, and the weaker heading is the honest one.
fn list_now(
    prikk: &impl Prikk,
    repo: &Path,
    at_confirm: &TrustedKeys,
) -> Result<(TrustView, bool)> {
    match prikk.trusted_keys(repo) {
        Ok(listed) => {
            let changed = listed != *at_confirm;
            Ok((view_of(prikk, repo, listed)?, changed))
        }
        Err(error) => Ok((TrustView::Failed(error.to_string()), true)),
    }
}

/// Shape what a write left behind: prikk's lines, the list re-read, and the pointer a removal
/// carries.
fn written(
    prikk: &impl Prikk,
    repo: &Path,
    outcome: Outcome<stikk_prikk::TrustWritten>,
    see_verify: Option<&'static str>,
    removed: Option<(&str, &str)>,
    at_confirm: &TrustedKeys,
) -> Result<Outcome<TrustWriteResult>> {
    let (printed, stikk_said) = match outcome.result {
        stikk_prikk::TrustWritten::Done(lines) => (lines, None),
        // **From prikk 0.56 an adopt answers in JSON** (RFC 063 decision 7), so there are no
        // printed lines to carry at all -- and the sentence stikk builds from that answer travels
        // as stikk's own (review v1 C1). It stood in `printed` from `4185b1c`, under prikk's
        // label in both front ends, telling a reader prikk had said what stikk wrote.
        stikk_prikk::TrustWritten::Adopted(added) => (Vec::new(), Some(adopted_line(&added))),
        // **The two key-id conflicts never reach here** (RFC 063 decision 7): `adopt_preview`
        // answers them before a confirmation exists, so there is no result to shape. Carried
        // rather than asserted, and as prikk's own refusal, which is what a reader would have
        // seen before this was typed.
        stikk_prikk::TrustWritten::KeyIdConflict { message, .. } => {
            return Err(stikk_model::StikkError::Refusal { message });
        }
        // Unreachable in practice -- the preview is banded -- and said rather than guessed.
        //
        // **stikk's words, so stikk's field** -- which is what `stikk_said` is named for, the
        // voice rather than the write (review v2 C2). `trust_unavailable` is a sentence about the
        // prikk in use, which prikk never printed; under prikk's label it would read as prikk's.
        stikk_prikk::TrustWritten::Unavailable => (
            Vec::new(),
            Some(trust_unavailable(prikk.handshake()?.version.minor)),
        ),
    };
    let (view, changed_the_list) = list_now(prikk, repo, at_confirm)?;
    // **What the list holds now** (RFC 084 decision 5, amended 2026-12-14): the removed id's key
    // under another id, named from the re-read rather than from the list the card was drawn from.
    // A removal prikk refused leaves the row in place, and the id removed is excluded, so neither
    // case names the id the reader just typed.
    //
    // **Below prikk 0.68 only** (RFC 086 decision 4), for the reason the card gives: from 0.68
    // prikk's own lines, carried in `printed` above, say it. The card and the result are banded
    // together, because a reader who reads only the second is owed what one who read the first
    // was shown -- and at 0.68 that is prikk's sentence, once, in both.
    let also_trusted_as =
        if prikk.handshake()?.version.minor < stikk_prikk::PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR {
            removed.and_then(|(removed_id, public_key)| match &view {
                TrustView::Listed { rows, .. } => rows
                    .iter()
                    .find(|row| row.public_key == public_key && row.key_id != removed_id)
                    .map(|row| stays_trusted_as(&row.key_id)),
                TrustView::Unavailable(_) | TrustView::Failed(_) => None,
            })
        } else {
            None
        };
    Ok(Outcome {
        operation: outcome.operation,
        result: TrustWriteResult {
            printed,
            stikk_said,
            view,
            changed_the_list,
            // **Nothing of stikk's own where nothing changed** (RFC 086 decision 6, point 2):
            // Verify has nothing new to show, and a sentence about what a removal leaves behind
            // describes a removal that did not happen. prikk's lines stay whole either way
            // (`ER-02`) -- they are the only thing on that card with something to say.
            see_verify: see_verify.filter(|_| changed_the_list),
            also_trusted_as: also_trusted_as.filter(|_| changed_the_list),
            // The conflict is answered before this is reached (RFC 063 decision 7), and a
            // removal cannot produce one.
            warning: None,
        },
    })
}
