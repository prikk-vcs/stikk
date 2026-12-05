//! **The body: one screen at a time** (RFC 070 §4.4).
//!
//! **Every screen `stikk_app::Focus` can hold is drawn** (RFC 070 decision 9): Handoff A drew
//! Orientation and History, and Handoff B §4 draws the nine reading screens beside them. A screen
//! that is loading says so, from the template table, rather than drawing nothing — a screen that
//! is blank for a reason nobody states is the confusion rule 9 exists to prevent.
//!
//! **Every fact in them is the program's** (rule 11): each screen draws the strings its view-model
//! supplies, in the view's order, and computes none of its own. What they have in common — the
//! shape of a fact, which rule a value is rendered under — is [`facts`].

pub mod block;
pub mod bundle;
pub mod changes;
pub mod compare;
pub mod facts;
pub mod history;
pub mod merge;
pub mod orientation;
pub mod patch;
pub mod queue;
pub mod trust;
pub mod verify;

use iced::Element;
use stikk_app::Focus;
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use crate::words::Say;
use crate::{Message, Stikk, shell};

/// The screen the program has focused.
pub fn body<'a>(stikk: &'a Stikk, tokens: &Tokens, draws: shell::Draws) -> Element<'a, Message> {
    let content: Element<'a, Message> = match stikk.app().focus() {
        Focus::Orientation(state) => orientation::view(state, stikk, tokens),
        Focus::History(view, cursor) => history::view(view, cursor, stikk, tokens, draws),
        Focus::BlockDetail(view, cursor, _) => block::view(view, cursor, stikk, tokens),
        Focus::PatchDetail(view, raw, _) => patch::view(view, raw, stikk, tokens),
        Focus::Changes(view, hide_untracked, history, _) => {
            changes::view(view, hide_untracked, history, stikk, tokens, draws)
        }
        Focus::Queue(view, _, cursor) => queue::view(view, cursor, stikk, tokens),
        Focus::Compare(focus) => compare::view(focus, stikk, tokens),
        Focus::MergePlan(view, _) => merge::view(view, stikk, tokens),
        Focus::Bundle(opened, _) => bundle::view(opened, stikk, tokens),
        Focus::Trust(view, cursor, _) => trust::view(view, cursor, stikk, tokens),
        Focus::Verify(view, raw, rerunning, _) => verify::view(view, raw, rerunning, stikk, tokens),
        // **A screen that has been asked for and not yet arrived** — the one state that is not a
        // screen, and the one that has to say so (rule 9).
        Focus::Loading(what) => {
            design::body(tokens, Say::LoadingScreen.fill(&[("screen", what)])).into()
        }
    };
    // **The page's padding is outside the scrollable, and the scrollable's content fills it.**
    //
    // The other way round — a padded container inside the scrollable — insets the content by the
    // page's own padding and so hides whether the bar's room was reserved at all: the bar would
    // be painted over 16 px of empty margin and rule 4's guard would never fire. With the padding
    // outside, the bar sits at the panel's own edge, which is where it belongs, and
    // `Scrollbar::spacing` is what keeps text out from under it (RFC 065 M5).
    iced::widget::container(shell::scrollable(
        design::start(content),
        crate::BODY_SCROLL,
        stikk,
        tokens,
        iced::Length::Fill,
        // The body reports no reading of its own; the screen's own sensors do that.
        None::<fn(iced::widget::scrollable::Viewport) -> Message>,
    ))
    .padding(tokens.spacing.md)
    .into()
}

/// A `label  value` row, the shape both screens lay their facts out in.
///
/// **The label is above its value when space is short** (rule 4), which is what a `Column` of
/// `Row`s cannot do and `iced`'s own wrapping does not reach — so the row is built as two
/// elements in a column whose first is the label, and the layout is the same at every width. No
/// layout here depends on English text length.
pub fn row<'a>(
    tokens: &Tokens,
    label: &'a str,
    value: Element<'a, Message>,
) -> Element<'a, Message> {
    iced::widget::column![design::meta(tokens, label), value]
        .spacing(tokens.spacing.xs)
        .into()
}

/// **The same row, where the label is a sentence this view composed** — a template with a name
/// filled into it (rule 13), which is a `String` and not a `&'a str` borrowed from the program.
///
/// Two functions rather than `impl Into<Cow<'a, str>>`, because the two cases are not the same
/// thing: [`row`] labels a fact with a word the catalog owns, and this labels one with a sentence
/// a template produced. Which of the two a row uses says where its words came from.
pub fn row_owned<'a>(
    tokens: &Tokens,
    label: String,
    value: Element<'a, Message>,
) -> Element<'a, Message> {
    iced::widget::column![design::meta(tokens, label), value]
        .spacing(tokens.spacing.xs)
        .into()
}
