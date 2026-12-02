//! **The Trust screen** (design FR-090; RFC 054), drawn to RFC 069's rules.
//!
//! The keys this repository has adopted, in prikk's order, with **your own marked only when both
//! halves match** — an id is a label anyone can choose, so a row carrying your id under someone
//! else's public key is not yours, and marking it so would be the one mistake this view exists to
//! prevent (RFC 054 decision 2, §7 trap 3).
//!
//! The adopt and remove cards are writing cards, which the desktop app does not open yet.

use iced::Element;
use stikk_core::{KeySoundness, TrustView, TrustWriting};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{facts, failed, heading, inside, instead, lines, named, said};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a TrustView,
    cursor: usize,
    _stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);
    // **Whether this list can be written to is core's claim** (Handoff C §3, B9), and this screen
    // made none: it understates today, since the desktop app has no writing card at all, and
    // would misstate the first time one lands. Said above whatever follows, as the terminal's
    // title says it above the rows. No `_` arm.
    match view.writing() {
        TrustWriting::ReadOnly => {
            rows = rows.push(design::meta(tokens, Say::TrustReadOnly.template()));
        }
        TrustWriting::Possible => {}
    }
    match view {
        TrustView::Listed {
            rows: keys,
            own_key_unknown,
        } => {
            rows = rows.push(heading(tokens, Say::TrustHeading, &[]));
            // **A failed `key status` costs the marking and nothing else** (RFC 035 A3's rule):
            // the list is prikk's and does not depend on it, so one line says why no row is marked.
            if let Some(unknown) = own_key_unknown {
                rows = rows.push(design::body(tokens, stikk_core::text::inert(unknown)));
            }
            rows = rows.push(design::line(tokens));
            if keys.is_empty() {
                rows = rows.push(design::body(tokens, Say::ScreenEmpty.template()));
                return rows.into();
            }
            for (at, key) in keys.iter().enumerate() {
                let mut body = lines(tokens);
                let id = Say::TrustKey.fill(&[("id", &inside(&key.key_id))]);
                body = body.push(if at == cursor {
                    design::strong(tokens, id)
                } else {
                    design::body(tokens, id)
                });
                body = body.push(named(tokens, &key.public_key));
                if key.yours {
                    body = body.push(design::meta(tokens, Say::TrustYours.template()));
                }
                // **And prikk's own sentence where prikk marks the binding** (RFC 077 decision
                // 2): prikk 0.61 refuses two bindings it used to store and marks the ones an
                // earlier prikk stored, so a row drawn with the id alone would let a reader take
                // that id for a fingerprint of the key beside it. The claim is core's, the
                // sentence is prikk's, drawn verbatim. **The key stays listed.** No `_` arm.
                match &key.soundness {
                    KeySoundness::Sound => {}
                    KeySoundness::Defective(message) => {
                        body = body.push(said(tokens, message));
                    }
                }
                rows = rows.push(body);
            }
            rows.into()
        }
        // Below the band: stikk's own sentence, and nothing was spawned.
        TrustView::Unavailable(sentence) => {
            rows = rows.push(instead(tokens, Label::Unreported, sentence));
            rows.into()
        }
        // prikk refused the list. **Its words, verbatim** (`ER-02`), and nothing else is shown.
        TrustView::Failed(sentence) => {
            rows = rows.push(failed(tokens, Label::Unreported, sentence));
            rows.into()
        }
    }
}
