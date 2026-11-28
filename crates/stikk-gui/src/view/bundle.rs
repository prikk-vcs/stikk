//! **The Bundle screen** (design FR-080; RFC 044, RFC 054), drawn to RFC 069's rules.
//!
//! One bundle file: what `bundle verify` said about it, what an import would bring, and who sealed
//! it — with, under the sealer rows, the one sentence that keeps them honest: **naming an adopted
//! key is not a verdict on a signature** (`NAMES_BUT_DOES_NOT_PROVE`, RFC 054 decision 3).
//!
//! **The import itself is a writing card**, which the desktop app does not open yet, so this
//! screen only reads.

use iced::Element;
use stikk_core::{BundleOpened, BundleView, SealerTrust};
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

    // Who sealed it, and what stikk can say about each id — **never a verdict** on the signature.
    rows = rows.push(design::title(tokens, Say::BundleSealers.template()));
    let judged = read.sealers.judged();
    if judged.is_empty() {
        rows = rows.push(design::body(tokens, Say::ScreenEmpty.template()));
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

/// stikk's own sentence for what it can say about a sealer's id — core's, not this view's.
fn trust_sentence(trust: SealerTrust) -> &'static str {
    trust.sentence()
}
