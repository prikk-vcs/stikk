//! Lines, the card on its scrim, the start edge, and the two buttons — with the floors Snora's own
//! defaults do not meet (RFC 069 rules 3, 4, 5 and 10).

use iced::widget::{Container, container, rule, scrollable};
use iced::{Element, Length};
use snora::design::{Color, Tokens, contrast::contrast_ratio};

use crate::Overrides;

/// **Content is aligned to the start edge by this crate, and by no view** (rule 4).
///
/// RFC 065's R5 measured that Snora mirrors its regions under `LayoutDirection::Rtl` while the text
/// inside them stays where it was. So alignment is one function: when the right-to-left stage comes,
/// this is the body of code that changes, and no view has to be found.
///
/// **It is `Start`, not `Left`,** in the API and in the one call it makes: the vocabulary is the
/// thing that survives into the mirrored layout.
pub fn start<'a, Message>(content: impl Into<Element<'a, Message>>) -> Container<'a, Message> {
    container(content)
        .align_x(iced::alignment::Horizontal::Left)
        .width(Length::Fill)
}

/// **The writing direction, answered in one place** (RFC 087 decision 2).
///
/// Left-to-right, which is what this interface's language reads. Rule 13 says each line's direction
/// comes from the interface language; when a right-to-left stage comes, **this function and
/// [`start`] are the body of code that changes**, and they are in this one file.
///
/// **Snora asks for it at every control.** From 0.74 `snora::design::control` and `snora::control`
/// take it as a required last argument, `snora::design::checkbox` has always taken one, and
/// `AppLayout` takes one too (Snora asks that the application pass the direction its `AppLayout`
/// has, so one answer serves both). A call that named a direction itself would be a second place to
/// find later, so none does: `stikk-gui`'s source check
/// `rfc087_the_writing_direction_is_named_in_one_place` reads both GUI crates and allows the
/// `LayoutDirection` variants to be named here and nowhere else.
#[must_use]
pub fn direction() -> snora::LayoutDirection {
    snora::LayoutDirection::Ltr
}

/// **A line, not a panel** (rule 4): 1 px in the palette's border colour.
///
/// Lists are separated by lines. A raised surface means only *"this floats above the screen"*,
/// which in this app is a card on a scrim and nothing else (rule 10).
pub fn line<'a, Message: 'a>(tokens: &Tokens) -> Element<'a, Message> {
    let colour = iced_colour(tokens.palette.border);
    iced::widget::rule::horizontal(1)
        .style(move |_theme| rule::Style {
            color: colour,
            radius: 0.0.into(),
            fill_mode: rule::FillMode::Full,
            snap: true,
        })
        .into()
}

/// **The room a scrollable reserves for its own bar** (rule 4), in logical pixels.
///
/// iced's `Scrollbar::default()` has `spacing: None`, and `Scrollable::layout` then falls through
/// to `layout(0.0, 0.0)` and paints the bar **over** the content
/// (`iced_widget-0.14.2/src/scrollable.rs:474-534`). RFC 065's M5 measured it covering the end of a
/// line at 200 %. Every scrollable in the app is given this, so no text is ever drawn under the bar.
///
/// `None` when [`Overrides::scrollbar_spacing`] is off, which is rule 4's failing run.
#[must_use]
pub fn scrollbar_spacing(tokens: &Tokens, overrides: Overrides) -> Option<f32> {
    overrides.scrollbar_spacing.then_some(tokens.spacing.sm)
}

/// **A scrollable's own bar** (rule 3's mark floor, and rule 4's room).
///
/// **The thumb is a mark, not decoration:** it is what tells a reader where they are in a long
/// card and how much is left. iced's own measured **1.45 : 1** against its track and **1.56 : 1**
/// against the card, in `dark_aaa` at 200 %, read off a real capture.
///
/// **The rail is drawn with no background of its own**, so the track *is* the surface behind it.
/// That is one less box on a screen whose rule is *lines, not panels* (rule 4), and it makes the
/// floor one measurement instead of two: the thumb against its track and the thumb against the
/// surface are the same pair.
///
/// **The thumb's colour is chosen from the preset's own palette by measuring**, as the unavailable
/// controls' is, and it must clear the floor against **all three** surfaces it can be drawn on —
/// the page, a card, and a raised one — because one style serves every scrollable in the app.
///
/// With [`Overrides::scrollbar_contrast`] off this is iced's own style, which is rule 3's failing
/// run.
pub fn scrollbar(
    tokens: &Tokens,
    overrides: Overrides,
    theme: &iced::Theme,
    status: scrollable::Status,
) -> scrollable::Style {
    if !overrides.scrollbar_contrast {
        return scrollable::default(theme, status);
    }
    let hovered = matches!(
        status,
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered: true,
            ..
        } | scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged: true,
            ..
        }
    );
    let rail = rail(tokens, hovered);
    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: scrollable::default(theme, status).auto_scroll,
    }
}

/// One rail: no background of its own, and a thumb that clears the mark floor.
fn rail(tokens: &Tokens, hovered: bool) -> scrollable::Rail {
    let p = &tokens.palette;
    let floor = mark_floor(is_high_contrast(tokens));
    // Every surface the bar can be drawn on. The thumb clears the floor against all of them,
    // because one style serves the page, a card and a raised card alike.
    let behind = [p.background, p.surface, p.surface_raised];
    // Idle first, then a stronger one for the hovered and dragged states; a state that finds
    // nothing stronger keeps the idle colour, which still clears the floor.
    let idle = [p.text_muted, p.text_secondary, p.border, p.text_primary];
    let stronger = [p.text_primary, p.text_secondary, p.text_muted, p.border];
    let candidates: &[Color] = if hovered { &stronger } else { &idle };
    let thumb = candidates
        .iter()
        .copied()
        .find(|&c| behind.iter().all(|&b| contrast_ratio(c, b) >= floor))
        .unwrap_or(p.text_primary);
    scrollable::Rail {
        background: None,
        border: iced::Border::default(),
        scroller: scrollable::Scroller {
            background: iced_colour(thumb).into(),
            border: iced::Border::default().rounded(tokens.radius.sm),
        },
    }
}

/// **The shell and the card on its scrim** (rule 10, RFC 070 decision 3).
///
/// Snora's design-path renderer: it centres the dialog, paints the dim backdrop around it, and
/// draws the one card chrome. The backdrop blocks the screen beneath for input and for the
/// pointer, which is knotra's RFC-034 lesson.
///
/// **This app draws no shadow at all.** The sentence here used to say the card carried *"the one
/// shadow this app has"*, under rule 10's exception. It never did: Snora's own dialog card clears
/// the shadow and restores the plain `border` role, at 0.65 as at 0.72 (RFC 085 §2.3 measured
/// both). What the card stands apart by is its border and the scrim behind it, and that is what
/// the rule test measures.
pub fn render<'a, Message: Clone + 'a>(
    layout: snora::AppLayout<Element<'a, Message>, Message>,
    tokens: &Tokens,
) -> Element<'a, Message> {
    snora::design::render(layout, tokens)
}

/// **How much of a card's height is not its text** (RFC 070 Handoff D's review, C6): the gap
/// under the scrolling area, the line that says the way out, and — on a card that has one — the
/// gap above the way out and the way out itself.
///
/// **Why a card needs this at all.** iced's flex lays out a column's children in order, giving
/// each what is left (`iced_core-0.14.0/src/layout/flex.rs:94-140`), so a scrolling area that
/// asks for the height of its own text takes everything and the two rows under it are laid out
/// **0 px high** — measured, on the Glossary. The card gives its scrolling area this much less
/// than the room it has, and then a short card is short and a long one still ends at the window.
///
/// **Every term is a token**, and two tests measure the drawn card against this number rather
/// than trusting it: `a_card_reserves_room_for_the_way_out_it_draws`, over the tightest cell, and
/// `the_tree_rules_over_one_survey_of_each_cell`, over all 768. Until 2026-12-07 this line named
/// `a_cards_chrome_is_what_the_card_says_it_is`, **which was nowhere in the tree** -- so the only
/// check on this arithmetic was the seventeen-minute one, and it caught the same class of defect
/// twice.
#[must_use]
pub fn card_chrome(tokens: &Tokens, has_a_way_out: bool) -> f32 {
    // The frame's own padding, above the list and below the last row.
    let padding = 2.0 * tokens.spacing.md;
    // The gap under the list, and the line that says what `↓` or `Esc` does.
    let line = tokens.typography.body_small.size * tokens.typography.body_small.line_height;
    let hint = tokens.spacing.md + line;
    // The gap under that, and the way out — a control is at least a target's height (rule 5).
    let way_out = if has_a_way_out {
        tokens.spacing.md + tokens.targets.min
    } else {
        0.0
    };
    padding + hint + way_out
}

/// **How wide a card is drawn, at most**, in logical pixels: wide enough for a line of prikk's
/// text to wrap rather than be clipped, and narrow enough to stay a card rather than a screen.
///
/// **At most, not exactly.** A fixed width is a layout that depends on the window being big
/// enough for it, and rule 4 forbids that: at 800 × 600 at 150 % the viewport is 533 logical
/// pixels wide, which is narrower than this.
///
/// **What a fixed width actually did** (measured both ways round, 2026-11-29, after RFC 070
/// Handoff A's request claimed otherwise): nothing. iced clamps a `Length::Fixed` into the limits
/// it was given — `amount.min(self.max.width).max(self.min.width)`
/// (`iced_core-0.14.0/src/layout/limits.rs:54-68`) — so the card came out 501 logical pixels at
/// that cell either way. The card says `Fill` with this as its maximum because that is the layout
/// anyone reading it should see, not because the other one hung off the end.
#[must_use]
pub fn card_width() -> f32 {
    560.0
}

/// **The id the label of every control this crate draws carries** (RFC 087, review v1 ruling 2).
///
/// A control draws two kinds of text: the label this app gave it, and a mark the control itself
/// draws to say what state it is in -- Snora 0.77's slash across an unavailable button, cut out of
/// the edge's colour (`snora-interaction-0.77.0/src/slash_face.rs`). The two answer to different
/// rules: a label is a word someone wrote, held to rule 3's label floor and to a role of rule 2's
/// table; a mark is a glyph of the control's own, held to the mark floor and belonging to no role.
///
/// **So the drawing says which is which, and the measurement reads it** -- the same arrangement
/// the card makes for an unavailable control's own box (`stikk_gui::CARD_CONFIRM_UNAVAILABLE`).
/// The alternative is to know the mark by the character it draws, which would mean a `/` this app
/// writes in a card's body was passed over too, and that is a weaker rule for everything else to
/// buy one glyph an exception.
pub const CONTROL_LABEL: &str = "control-label";

/// **The label a control is given, named in the rendered tree** by [`CONTROL_LABEL`].
///
/// A container shrinks to its child, so this adds a name and no layout.
fn labelled<'a, Message: 'a>(label: iced::widget::Text<'a>) -> Element<'a, Message> {
    container(label)
        .id(iced::widget::Id::from(CONTROL_LABEL))
        .into()
}

/// **The primary control: filled, and the strongest call to action on a surface** (rule 10's *one
/// primary action per area*).
///
/// `on_press` of `None` draws it unavailable — **readable, and the same shape** (rule 3). `id` is
/// what a focus step names when it puts focus here (rule 6).
///
/// **Snora's own style, at every status** (RFC 087 decision 3, from 0.77). stikk drew its own
/// unavailable look from RFC 065, which measured Snora 0.65's faded one at 1.48–2.90 : 1. Snora
/// 0.74 stopped fading: a disabled button is one look for every variant -- no fill, the palette's
/// `border` as a 1 px edge, a `text_muted` label, every colour at full strength
/// (`snora-style-0.77.0/src/button.rs:79`) -- and rule 3 says stikk's own style stands only until
/// Snora's own meets the floors. It does, in all 80 cells of
/// `stikk_gui::rules::rfc087_snoras_disabled_buttons_meet_stikks_floors`: label, edge and slash,
/// both kinds, on every surface a button of this app is drawn on, in all four presets. The
/// tightest is 3.12 : 1 against a 3 : 1 mark floor.
pub fn button_primary<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    id: &'static str,
    label: impl iced::widget::text::IntoFragment<'a>,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let styling = tokens.clone();
    snora::design::control(
        tokens,
        labelled(crate::control_label(tokens, label)),
        direction(),
    )
    .id(id)
    .on_press_maybe(on_press)
    .style(move |_theme, status| snora::design::style::button::primary(&styling, status))
    .into()
}

/// **The secondary control: outlined.** The way out of a card, and never the control that acts.
///
/// **Snora's own style at every status**, for the reason [`button_primary`] gives.
pub fn button_secondary<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    id: &'static str,
    label: impl iced::widget::text::IntoFragment<'a>,
    on_press: Option<Message>,
) -> Element<'a, Message> {
    let styling = tokens.clone();
    snora::design::control(
        tokens,
        labelled(crate::control_label(tokens, label)),
        direction(),
    )
    .id(id)
    .on_press_maybe(on_press)
    .style(move |_theme, status| snora::design::style::button::secondary(&styling, status))
    .into()
}

/// **The one text field this app draws** (RFC 087 decision 5): Snora's, drawn from the tokens.
///
/// **Why it is Snora's.** Until 0.77 the card drew `iced::widget::text_input` with a size, a font
/// and a padding worked out from the tokens, and nothing else: iced's own field has no edge a
/// reader can see and no hint at all. Snora's takes the field's text from `Typography::label`, its
/// edge from the palette's outline (the accent while it is hovered or focused), and draws the hint
/// in the muted level -- so the three things rule 3 measures about a field come from the preset
/// rather than from this crate.
///
/// **It is this crate's to name** (rule 1): a view names no `snora::design` path, and the reading
/// direction is [`direction`]'s, as every other control's here is.
///
/// - `hint` is **an example of what to type, not a label** (Snora's own words for it): it is drawn
///   in italic while the field is empty and is gone the moment anything is typed, so it can never
///   be the only place a field's purpose is said;
/// - `on_input` carries the whole new value, which the program owns: the window keeps no copy of
///   what was typed to disagree with it.
///
/// **No size, no font and no padding** (decision 5): the field's room is Snora's, and narrowing it
/// is what decision 4 forbids.
pub fn field<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    id: &'static str,
    hint: &str,
    value: &str,
    on_input: impl Fn(String) -> Message + 'a,
) -> Element<'a, Message> {
    snora::design::text_input(tokens, value, direction())
        .id(iced::widget::Id::from(id))
        .hint(hint)
        .on_input(on_input)
        .into()
}

/// **The one checkbox this app draws** (RFC 079 decision 5): the seal's consent.
///
/// **Snora's control, not one drawn here.** It is one control: Tab lands on it once, `Enter` and
/// `Space` press it, the focus ring shows, and a click and a key publish the same message
/// (`snora-widgets`' `Checkbox`, RFC-134). It is here rather than in the card because rule 1 is
/// that a view names no `snora::design` path: **the mark's size, the label's size and the reading
/// direction are this crate's to decide,** once, for whatever else comes to need a checkbox.
///
/// **Its mark is rule 5's target.** Snora's own default is 16 px square, which a pointer must hit,
/// so the mark is given the target floor — and the label beside it is part of the same target,
/// because Snora makes the label a click too.
///
/// **The direction is [`direction`]'s** (RFC 087 decision 2): Snora mirrors its regions under the
/// right-to-left direction while the text inside them stays put, so when that stage comes one
/// function changes. This call named the variant itself until 0.77, which made it a second place to
/// find.
pub fn checkbox<'a, Message: Clone + 'a>(
    tokens: &Tokens,
    id: &'static str,
    label: impl Into<String>,
    checked: bool,
    on_toggle: impl Fn(bool) -> Message + 'a,
) -> Element<'a, Message> {
    snora::design::checkbox(tokens, checked, direction())
        .label(label)
        .id(iced::widget::Id::from(id))
        .on_toggle(on_toggle)
        .into()
}

/// **Rule 3's floor for content text:** 7 : 1 in every preset.
#[must_use]
pub fn text_floor() -> f32 {
    7.0
}

/// **Rule 3's label floor for an unavailable control:** 4.5 : 1, and 7 : 1 in a high-contrast
/// preset.
pub fn label_floor(high_contrast: bool) -> f32 {
    if high_contrast { 7.0 } else { 4.5 }
}

/// **Rule 3's floor for a line, an outline or a badge against the page:** 3 : 1, and 4.5 : 1 in a
/// high-contrast preset.
pub fn mark_floor(high_contrast: bool) -> f32 {
    if high_contrast { 4.5 } else { 3.0 }
}

/// Which pair of presets these tokens belong to, read from the tokens themselves rather than passed
/// in, so a style function can never be given one preset's colours and another's floors.
///
/// The two high-contrast presets are the ones whose declared text level is 7 : 1 **against their own
/// surface** at every role, which is what `text_contrast` records.
pub fn is_high_contrast(tokens: &Tokens) -> bool {
    contrast_ratio(tokens.palette.text_muted, tokens.palette.background) >= 7.0
        && contrast_ratio(tokens.palette.border, tokens.palette.background) >= 4.5
}

/// Snora's colour as iced's. **The one place the two types meet**, which is why no view may name
/// `iced::Color` (rule 1).
fn iced_colour(colour: Color) -> iced::Color {
    iced::Color::from_rgb(colour.r, colour.g, colour.b)
}

#[cfg(test)]
mod tests;
