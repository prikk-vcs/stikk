//! **What a repository's name looks like in a window** — the isolates (rule 12).
//!
//! **The two rules themselves are [`stikk_core::text`]** (RFC 070 Handoff B §1.1). Every
//! repository- and prikk-sourced string in this crate goes through one of them: `inert` for prose,
//! `identifier` for a path, a ref, a block id, a key id or prikk's kind word, `compose` for a
//! sentence core returned as pieces. This crate wrote its own copies of all three for one release,
//! over the same escape table as the terminal's, and two copies of one rule is how two spellings
//! drift apart.
//!
//! **What is the window's, and is here:** a name is wrapped in the directional isolates before it
//! is placed in a sentence (rule 12). RFC 065's R4 measured an id inside Arabic text breaking into
//! pieces without them. The terminal does not do this, and does not need to — it is a window's
//! shaper that reorders a run — so this is the one text function the desktop app has of its own.
//!
//! The isolates themselves are `stikk-gui-design`'s, like every other appearance in this crate
//! (rule 1).

/// **A name the repository chose, ready to be placed in a sentence** (rules 12 and 13): the
/// identifier rule, then the isolates.
///
/// For a value drawn on its own, `stikk_gui_design::identifier` and `meta_identifier` isolate it as
/// they draw it. This is for the other case — a name inside a template's sentence, where the
/// template holds the words and this holds the name.
#[must_use]
pub fn name(value: &str) -> String {
    stikk_gui_design::isolate(&stikk_core::text::identifier(value))
}

/// **A sentence core returned as pieces, rendered for a window** (rules 12 and 13): each `Said`
/// piece under the prose rule, each `Name` piece under [`name`] — the identifier rule **and the
/// isolates**.
///
/// **This is not `stikk_core::text::compose`**, and the difference is rule 12. `compose` applies
/// the two text rules and stops, which is all a terminal needs: there is no shaper in a terminal to
/// reorder a run. A window has one, and RFC 065's R4 measured an id inside Arabic text breaking
/// into pieces without the isolates — so a name inside a composed sentence needs them exactly as
/// much as a name drawn on its own does.
#[must_use]
pub fn composed(pieces: &[stikk_core::Piece]) -> String {
    pieces
        .iter()
        .map(|piece| match piece {
            stikk_core::Piece::Said(text) => stikk_core::text::inert(text),
            stikk_core::Piece::Name(value) => name(value),
        })
        .collect()
}

#[cfg(test)]
mod tests;
