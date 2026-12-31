//! **The Bundle screen** (design FR-080; RFC 044, RFC 054), drawn to RFC 069's rules.
//!
//! One bundle file: what `bundle verify` said about it, what an import would bring, and who sealed
//! it — with, under the sealer rows, the one sentence that keeps them honest: **naming an adopted
//! key is not a verdict on a signature** (`NAMES_BUT_DOES_NOT_PROVE`, RFC 054 decision 3).
//!
//! **The import itself is a writing card**, which the desktop app does not open yet, so this
//! screen only reads.

use iced::Element;
use stikk_core::{BundleOpened, BundleView, EffectCount, ImportOffer, SealerTrust};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{fact, facts, heading, inside, instead, lines, named, said, sentences};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    opened: &'a BundleOpened,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    match opened {
        BundleOpened::Read(read) => read_view(read, tokens),
        // prikk refused the file. **Its words, verbatim** (`ER-02`), and the path beside them.
        BundleOpened::Refused { path, message } => {
            rows = rows.push(heading(
                tokens,
                Say::BundleHeading,
                &[("path", &inside(path))],
            ));
            rows = rows.push(said(tokens, message));
            rows.into()
        }
        // Below the band: stikk's own voice about stikk's own limit (`C-T4d`).
        BundleOpened::Unavailable(sentence) => instead(tokens, Label::Unreported, sentence),
    }
}

/// A bundle prikk read.
fn read_view<'a>(read: &'a BundleView, tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    rows = rows.push(heading(
        tokens,
        Say::BundleHeading,
        &[("path", &inside(&read.path))],
    ));
    // stikk's own sentence for this connectivity and conflict. **No name is in it** (RFC 044 C1):
    // the two refs are drawn beside it, under the identifier rule.
    rows = rows.push(design::body(tokens, read.sentence));
    rows = rows.push(design::title(tokens, Say::BundlePreview.template()));
    rows = rows.push(fact(
        tokens,
        Label::BundleRef,
        named(tokens, &read.preview.bundle_ref),
    ));
    rows = rows.push(fact(
        tokens,
        Label::LocalRef,
        named(tokens, &read.preview.local_ref),
    ));
    rows = rows.push(design::meta(
        tokens,
        Say::BundleConnectivity.fill(&[("word", read.preview.connectivity.name())]),
    ));
    // **`None` is not *applies cleanly*** (`C-T2c′`): prikk did not say, and the detail says why.
    if let Some(conflict) = read.preview.conflict {
        rows = rows.push(design::meta(
            tokens,
            Say::BundleConflict.fill(&[("word", conflict.name())]),
        ));
    }
    if let Some(detail) = &read.preview.conflict_detail {
        rows = rows.push(said(tokens, detail));
    }
    rows = rows.push(design::line(tokens));

    // `bundle verify`'s lines, verbatim and in order — prikk's own caveat among them.
    rows = rows.push(design::title(tokens, Say::BundleVerified.template()));
    match sentences(tokens, Label::Lines, &read.verified) {
        Some(verified) => rows = rows.push(verified),
        None => rows = rows.push(design::body(tokens, Say::ScreenEmpty.template())),
    }
    rows = rows.push(design::line(tokens));

    // **What an import would change, file by file** — and never a silent cut: what is not drawn
    // is counted, with prikk's own rename note under it (a delete and a create in this list may be
    // one move, and prikk says so itself rather than stikk paraphrasing the limit).
    // **How many files would change is core's claim** (Handoff C §3, A8), and the words are the
    // terminal's three — this screen said "0 file(s) would change" where the terminal said "No
    // files would change.". No `_` arm.
    let total = read.preview.effects.len();
    rows = rows.push(design::body(
        tokens,
        match read.effect_count() {
            EffectCount::Nothing => Say::BundleEffectsNone.template().to_string(),
            EffectCount::One => Say::BundleEffectsOne.template().to_string(),
            EffectCount::Many(many) => Say::BundleEffectsMany.fill(&[("count", &many.to_string())]),
        },
    ));
    if total > 0 {
        let mut listed = lines(tokens);
        for effect in read
            .preview
            .effects
            .iter()
            .take(stikk_core::BUNDLE_EFFECTS_SHOWN)
        {
            // **Not through `facts::content`**: this row already carries the path under the
            // identifier rule and between rule 12's isolates, and the prose rule would escape the
            // isolates themselves — they are invisible characters, which is exactly what it is for.
            // The rules go on a value once, and the isolates go on last.
            //
            // **And it wraps, as every text does** (RFC 092 decision 3). It asked for
            // `Wrapping::None` from `7309b3c`, the commit that first drew the row, with no reason
            // of its own recorded — and a path is the one thing that must never be cut, because a
            // cut path reads as a whole path (RFC 092 F3). The design crate's default breaks it
            // inside the word only where the word cannot fit, so the whole path is shown.
            listed = listed.push(design::identifier(tokens, &effect_row(effect)));
        }
        if total > stikk_core::BUNDLE_EFFECTS_SHOWN {
            listed = listed.push(design::meta(
                tokens,
                stikk_core::text::inert(&stikk_core::unshown_effects_line(
                    total - stikk_core::BUNDLE_EFFECTS_SHOWN,
                    total,
                )),
            ));
        }
        listed = listed.push(design::meta(
            tokens,
            stikk_core::text::inert(&read.preview.rename_note),
        ));
        rows = rows.push(fact(tokens, Label::Effects, listed.into()));
    }

    // **Which of the three import claims this bundle makes is core's decision** (Handoff C §3,
    // B3). This screen drew only the first of them, and said nothing in the other two cases —
    // including the one where stikk cannot tell whether the bundle predates work already
    // received, which is a safety claim. No `_` arm.
    rows = rows.push(design::line(tokens));
    match read.import_offer() {
        ImportOffer::WouldRefuse => {
            rows = rows.push(design::body(tokens, Say::BundleWouldRefuse.template()));
            // prikk's own sentences, verbatim, under it (`ER-02`).
            let refusals = read.preview.import_refusals.as_deref().unwrap_or_default();
            let mut said_rows = lines(tokens);
            for refusal in refusals {
                said_rows = said_rows.push(said(tokens, &refusal.message));
            }
            rows = rows.push(fact(tokens, Label::WouldRefuse, said_rows.into()));
        }
        // **The ref is a name**, so it takes the identifier rule and rule 12's isolates.
        ImportOffer::WouldLandAs(reff) => {
            rows = rows.push(design::body(
                tokens,
                Say::BundleWouldLandAs.fill(&[("ref", &inside(&reff))]),
            ));
        }
        ImportOffer::TipUnreadable => {
            rows = rows.push(design::body(tokens, Say::BundleTipUnreadable.template()));
        }
    }
    rows = rows.push(design::line(tokens));

    // Who sealed it, and what stikk can say about each id — **never a verdict** on the signature.
    rows = rows.push(design::title(tokens, Say::BundleSealers.template()));
    let judged = read.sealers.judged();
    if read.preview.sealed_by.is_empty() {
        rows = rows.push(design::body(tokens, Say::BundleNoSealer.template()));
    } else if judged.is_empty() {
        // **Below the band there is no answer**, and prikk's own ids are drawn alone — never with
        // a silence that could read as an assurance.
        let mut ids = lines(tokens);
        for id in &read.preview.sealed_by {
            ids = ids.push(named(tokens, id));
        }
        rows = rows.push(fact(tokens, Label::Sealers, ids.into()));
    } else {
        let mut sealers = lines(tokens);
        for sealer in judged {
            sealers = sealers.push(design::body(
                tokens,
                Say::BundleSealer.fill(&[
                    ("key", &inside(&sealer.key_id)),
                    ("trust", trust_sentence(sealer.trust)),
                ]),
            ));
        }
        rows = rows.push(fact(tokens, Label::Sealers, sealers.into()));
        // **The sentence a reader is owed under those rows** (RFC 054 decision 3).
        rows = rows.push(design::meta(tokens, stikk_core::NAMES_BUT_DOES_NOT_PROVE));
    }
    // prikk's own continuity note still sits beneath them.
    if !read.preview.sealed_by_note.is_empty() {
        rows = rows.push(said(tokens, &read.preview.sealed_by_note));
    }

    if let Some(warning) = &read.warning {
        rows = rows.push(design::line(tokens));
        let mut body = lines(tokens);
        body = body.push(design::strong(tokens, warning.heading));
        for row in &warning.rows {
            body = body.push(design::body(
                tokens,
                Say::WarningRow.fill(&[("label", row.label), ("value", &inside(&row.value))]),
            ));
        }
        for line in &warning.body {
            body = body.push(design::body(tokens, *line));
        }
        if let Some(detail) = &warning.detail {
            body = body.push(said(tokens, detail));
        }
        rows = rows.push(fact(tokens, Label::SecurityWarning, body.into()));
    }
    rows.into()
}

/// **One file an import would change**, as prikk reported it: its kind word, its path, and the
/// sizes where prikk gave them.
///
/// Four whole sentences rather than one with a fragment stitched on (rule 13): `None` for a size is
/// *not reported*, and each case is its own row in the template table — which is what the
/// terminal's own `match` produces too.
fn effect_row(effect: &stikk_prikk::BundleEffect) -> String {
    let path = crate::text::name(&effect.path);
    match (effect.current_bytes, effect.after_bytes) {
        (Some(before), Some(after)) => Say::BundleEffectBoth.fill(&[
            ("kind", effect.kind.name()),
            ("path", &path),
            ("before", &before.to_string()),
            ("after", &after.to_string()),
        ]),
        (None, Some(after)) => Say::BundleEffectAfter.fill(&[
            ("kind", effect.kind.name()),
            ("path", &path),
            ("after", &after.to_string()),
        ]),
        (Some(before), None) => Say::BundleEffectBefore.fill(&[
            ("kind", effect.kind.name()),
            ("path", &path),
            ("before", &before.to_string()),
        ]),
        (None, None) => Say::BundleEffect.fill(&[("kind", effect.kind.name()), ("path", &path)]),
    }
}

/// stikk's own sentence for what it can say about a sealer's id — core's, not this view's.
fn trust_sentence(trust: SealerTrust) -> &'static str {
    trust.sentence()
}
