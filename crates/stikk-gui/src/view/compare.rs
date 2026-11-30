//! **The Compare screen** (design VW-07, FR-060; RFC 038, RFC 041), drawn to RFC 069's rules.
//!
//! Two points of the repository, and what differs between them. **The heading is core's pieces**,
//! and which side is which is the entry point's own sentence: prikk's report names two points and
//! says nothing about why they were chosen, so only the key that opened the screen knows (RFC 038
//! decision 3).
//!
//! **A hunk's lines are repository content** and are drawn with `Wrapping::None`, for the reason
//! Patch detail gives: a space the layout collapsed would render an edit invisible.

use iced::Element;
use stikk_app::CompareFocus;
use stikk_core::{ComparedHeading, HunkRow};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{
    content, fact, facts, inside, instead, lines, pieces, pieces_selected, said, sentences,
};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    focus: CompareFocus<'a>,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    let Some(compared) = focus.view.listed() else {
        // Below the band: stikk's own voice about stikk's own limit (`C-T4d`), from the view.
        if let Some(reason) = focus.view.unreported_reason() {
            rows = rows.push(instead(tokens, Label::Unreported, &reason));
        }
        return rows.into();
    };

    // **A pair of refs gets two rows rather than one heading** (RFC 041 decision 3): each ref with
    // the block prikk resolved it to, under the label that says which of the two the reader chose.
    //
    // The terminal appends `  (marked)` to core's pieces, which is a fragment of a sentence — and
    // rule 13 keeps whole sentences. In a window the role **is** a label, so it is one: the names
    // stay core's pieces, and this is still the one layer that knows which key chose which side.
    //
    // **Which heading this gets is core's claim** (Handoff D §1.1), and the fact it is computed
    // from is the source — `stikk-app`'s, so read here, exhaustively.
    let both_sides_chosen = match focus.opened {
        stikk_app::CompareSource::RefPair { .. } => true,
        stikk_app::CompareSource::MarkedPair
        | stikk_app::CompareSource::PreviousInHistory
        | stikk_app::CompareSource::WorktreeAgainstBaseline => false,
    };
    match ComparedHeading::of(both_sides_chosen) {
        ComparedHeading::APairTheReaderChose => {
            rows = rows.push(fact(
                tokens,
                Label::Marked,
                pieces(tokens, &compared.from.label_with_block()),
            ));
            rows = rows.push(fact(
                tokens,
                Label::Selected,
                pieces(tokens, &compared.to.label_with_block()),
            ));
        }
        ComparedHeading::WhatWasCompared => {
            rows = rows.push(design::heading(
                tokens,
                crate::text::composed(&compared.heading()),
            ));
        }
    }
    rows = rows.push(design::meta(tokens, focus.opened.describe()));
    rows = rows.push(design::line(tokens));

    // **Core's own question** (Handoff C §3, A7): this screen spelled the condition out again,
    // which was right only while the copy matched `Compared::is_empty`.
    if compared.is_empty() {
        // **stikk's words, and true only here**: prikk listed no entry and no unsupported path.
        rows = rows.push(design::body(tokens, Say::CompareNoDifferences.template()));
        return rows.into();
    }

    for (at, entry) in compared.entries.iter().enumerate() {
        let mut body = lines(tokens);
        body = body.push(design::meta(
            tokens,
            Say::CompareEntry.fill(&[("status", &inside(&entry.status))]),
        ));
        body = body.push(if at == focus.cursor {
            pieces_selected(tokens, &entry.title)
        } else {
            pieces(tokens, &entry.title)
        });
        for row in &entry.facts {
            body = body.push(pieces(tokens, row));
        }
        if let Some(note) = &entry.minimal_note {
            body = body.push(said(tokens, note));
        }
        for row in &entry.rows {
            body = body.push(match row {
                // prikk's own `@@` line — **prose, not content**, so it is not quoted (§7 trap 4).
                HunkRow::Header(text) => said(tokens, text),
                // One body line: prikk's marker, then the line itself as repository content.
                HunkRow::Line {
                    marker,
                    content: line,
                } => content(
                    tokens,
                    &Say::CompareHunkLine
                        .fill(&[("marker", &marker.to_string()), ("content", line)]),
                ),
                // stikk's own words about the hunk, and prikk's about what it withheld.
                HunkRow::Note(text) | HunkRow::Withheld(text) => said(tokens, text),
            });
        }
        if focus.raw
            && let Some(fields) = sentences(tokens, Label::Raw, &entry.raw)
        {
            body = body.push(fields);
        }
        rows = rows.push(body);
    }

    if !compared.unsupported.is_empty() {
        rows = rows.push(design::line(tokens));
        rows = rows.push(design::body(
            tokens,
            Say::CompareUnsupportedHeading.template(),
        ));
        for path in &compared.unsupported {
            rows = rows.push(design::body(
                tokens,
                Say::CompareUnsupported.fill(&[
                    ("path", &inside(&path.path)),
                    // prikk's refusal, verbatim and as prose (`ER-02`).
                    ("refusal", &stikk_core::text::inert(&path.refusal)),
                ]),
            ));
        }
    }
    rows.into()
}
