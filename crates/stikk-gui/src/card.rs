//! **The generic card frame, and the Glossary drawn through it** (RFC 070 §4.4).
//!
//! One frame for every card: Snora's dialog slot, which the design crate's renderer gives its one
//! card chrome and its scrim. **The scrim blocks the screen beneath for input and for the
//! pointer** (knotra's RFC-034 lesson), so a key cannot reach a screen a card is covering.
//!
//! **Why the Glossary is in this handoff** and not with the rest of the cards: rule 8's
//! real-window reading sequence needs a card longer than the window, and the commit confirmation
//! — the other long card — is a writing card, which the desktop app does not open yet.
//!
//! **A card's entry is never a control that starts a change** (rule 6). Every card here is
//! read-only, so the entry is the way out.

use iced::widget::Column;
use iced::{Element, Length};
use stikk_app::{Overlay, Surface};
use stikk_core::text::{identifier, inert};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use crate::words::{Label, Say};
use crate::{
    CARD_EXIT, CARD_FILTER, CARD_FRAME, CARD_ROW, CARD_ROW_BOX, CARD_SCROLL, Message, Stikk, shell,
};

/// **The ids a card's next steps take**, one per step, so each is a control a reader can Tab to.
const CARD_STEPS: [&str; 6] = [
    "card-step-1",
    "card-step-2",
    "card-step-3",
    "card-step-4",
    "card-step-5",
    "card-step-6",
];

/// The id every step past [`CARD_STEPS`] shares. A card with more than six is one no release has
/// built, and `no_card_offers_more_steps_than_it_has_ids` is where that would be said.
const CARD_STEP_MORE: &str = "card-step-more";

/// **One card.**
///
/// The two sensors are rule 8's measuring instruments: one on the first line, which says the
/// surface is on screen, and one past the last, which says its end is in view. Each names the
/// surface it was drawn for, so a late event from a card that has closed names a surface that is no
/// longer current and the program ignores it.
///
/// **A card this front end does not draw yet has neither** (RFC 079 decision 2). Its body is one
/// sentence saying the terminal draws it, and a sentence is read to its end the moment it is on
/// screen — so with the sensors on, the program's latch said the reader had read a consequence
/// they were never shown, and `Enter` confirmed it (F3, measured: a switch, a merge and a seal all
/// reached the worker). Nothing is reported for such a card, so the program never takes it as
/// read, and its gate holds. Decision 1 removes the last of them.
pub fn view<'a>(
    overlay: &'a Overlay,
    surface: Surface,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    // **The one match in `body` decides whether this card is drawn at all**, and the sensors
    // follow its answer: there is no second list here of which cards those are.
    let mut drawn = true;
    let text = body(overlay, stikk, tokens, &mut drawn);
    let title = design::title(tokens, overlay.title().trim().to_string());
    let top: Element<'a, Message> = if drawn {
        iced::widget::sensor(title)
            .key(surface)
            .on_show(move |_| Message::TopShown(surface))
            .into()
    } else {
        title.into()
    };
    let mut lines = Column::new().spacing(tokens.spacing.sm).push(top);
    lines = lines.push(text);
    // A zero-height sentinel past the last line: when it is laid out, the end of the card is in
    // view. `on_hide` is as important as `on_show` — a card scrolled back up is not read.
    let end = iced::widget::sensor(design::meta(tokens, " "))
        .key(surface)
        // **Within a pixel of the viewport is in view** (review C6). A card that is as tall as
        // its own text ends *exactly* at the edge of what the reader sees, and a corner on the
        // boundary is one rounding away from being outside it: the card was then never read, and
        // a short confirmation could never be confirmed. Measured by
        // `a_card_drawn_to_its_end_is_read_once_the_window_has_answered` the moment a card
        // stopped filling the window.
        .anticipate(1.0)
        .on_show(move |_| Message::EndVisible(surface, true))
        .on_hide(Message::EndVisible(surface, false));
    let lines = if drawn {
        lines.push(end)
    } else {
        // **No end sensor on a card that is not drawn** (decision 2): nothing measured it, so
        // nothing claims it was read.
        lines
    };
    let scrolling = shell::scrollable(
        lines,
        CARD_SCROLL,
        stikk,
        tokens,
        // **A card is as tall as what is in it** (review C6): the ref picker with one row in it
        // ran the window's full height, so its way out sat some 560 px below its only row.
        iced::Length::Shrink,
        Some(move |viewport| Message::Scrolled(surface, viewport)),
    );
    // **A card only says `↓ scrolls` where `↓` scrolls** (review C2). On a card that is a list
    // `↓` walks the rows and the card follows the cursor, so the sentence would be a claim about
    // stikk that is not true — and the capture of the palette at 150 % showed it being made.
    // The terminal says nothing of the kind on those six cards either: its list panel carries
    // its own `lines X–Y of Z`.
    // **Up to the room left when the two rows under it have theirs** (review C6).
    //
    // **The room is the window's, less what is around the card**: the dialog slot pads the card
    // by `spacing.lg` on each side (Snora's `design::render`), and `card_chrome` is the two rows
    // under the list. A shrinking height clamped to that makes a short card short and leaves a
    // long one ending at the window — and **`responsive` cannot be used for it**, because a
    // widget that measures its room fills it, which is the whole-window card C1 was about.
    //
    // Before the window has answered for its own size there is no number to subtract from, and
    // the card takes the shape it had: as tall as its text, which the first draw corrects.
    let room = stikk
        .viewport()
        .laid_out
        .map_or(f32::INFINITY, |size| size.height - 2.0 * tokens.spacing.lg);
    let scrolling = iced::widget::container(scrolling)
        .height(Length::Shrink)
        .max_height((room - design::card_chrome(tokens, entry_of(overlay).is_some())).max(0.0));
    // **A card not drawn says *Esc closes this***, like a card read to its end: its body is one
    // sentence, so *there is more below* would be a claim about this card that is not true — and
    // with no end sensor the program has no `at_end` of its own to answer from (decision 2).
    let hint = if overlay.is_a_list() || !drawn || stikk.app().at_end() {
        Say::CardWayOut
    } else {
        Say::CardMoreBelow
    };
    let mut inside = Column::new()
        .spacing(tokens.spacing.md)
        .push(scrolling)
        .push(design::meta(tokens, hint.template()));
    // **The way out, and the card's focus entry** (rule 6). One primary action per area (rule 10),
    // and it is the one that changes nothing.
    //
    // **Only on a card that has one.** A control that has focus takes `Enter` for itself — that is
    // iced's own button behaviour, through Snora's `Control` — so a card that is *chosen from*
    // must not have a way out as its entry, or `Enter` would close it instead of running the row
    // the cursor is on. Measured in the real window: the first keyboard pass reached the action
    // list, pressed `Enter`, and the card closed (2026-11-28). So a card this handoff does not
    // draw gets its sentence and no control, the catalog's keys keep reaching the program, and
    // Handoff C gives each card the entry it actually has.
    if entry_of(overlay).is_some() {
        inside = inside.push(design::button_primary(
            tokens,
            stikk.overrides(),
            CARD_EXIT,
            "Close",
            Some(Message::Press(stikk_core::Key::Back)),
        ));
    }
    // **The card's own width, so the card is a card** (rule 10).
    //
    // `Fill` with a maximum is **not** the same thing, and Handoff B's `26ab419` made that
    // mistake: iced clamped this container to 560, so the content kept its column and the guard
    // passed — while **Snora's chrome, which wraps whatever this asks for, filled the window**.
    // Every card's surface and border then ran edge to edge, with no scrim left to show the
    // screen beneath, and a card stopped looking like something above the screen (Handoff D's
    // review, C1, measured at `x = 0` on three captures).
    //
    // A fixed width is clamped into the limits on a window narrower than it
    // (`iced_core-0.14.0/src/layout/limits.rs:54-68`), which is the behaviour this wants: a card
    // can never be wider than the window it is in.
    design::start(inside)
        .id(CARD_FRAME)
        // **And as tall as what is in it** (review C6). Saying so is not a no-op: `container`
        // takes its height from its content's *fluid* size hint
        // (`iced_widget-0.14.2/src/container.rs:97`), and `Length::Shrink.fluid()` is `Fill` — so
        // a card whose content shrinks was still given the window's whole height, and the ref
        // picker's one row sat some 560 px above its own way out.
        .height(Length::Shrink)
        .width(Length::Fixed(design::card_width()))
        .padding(tokens.spacing.md)
        .into()
}

/// A card's own text.
///
/// Handoff A draws the **Glossary**; every other card says so in one sentence rather than drawing
/// an empty frame.
///
/// **`drawn` is the one answer to *does this front end draw this card?*** The arm that says a card
/// is not drawn yet sets it to `false`, and [`view`] reads it to decide whether the card gets
/// reading sensors (RFC 079 decision 2). It is carried in rather than returned so that the match
/// below stays the only place that knows which cards those are.
fn body<'a>(
    overlay: &'a Overlay,
    stikk: &'a Stikk,
    tokens: &Tokens,
    drawn: &mut bool,
) -> Element<'a, Message> {
    match overlay {
        Overlay::Glossary => glossary(tokens),
        // **The three cards a reader chooses from** (§3.1): the list is the card, and the cursor
        // is the program's, as on every screen.
        Overlay::ActionList {
            subject,
            entries,
            cursor,
            readiness,
            ref_focused,
        } => actions_list(
            subject,
            entries,
            *cursor,
            *readiness,
            *ref_focused,
            stikk,
            tokens,
        ),
        Overlay::Palette {
            filter,
            cursor,
            readiness,
            ref_focused,
        } => palette(filter, *cursor, *readiness, *ref_focused, stikk, tokens),
        Overlay::RefPicker {
            refs,
            cursor,
            unpublished_main,
            unpublished_current,
        } => ref_picker(
            refs,
            *cursor,
            *unpublished_main,
            *unpublished_current,
            stikk,
            tokens,
        ),
        // **prikk's own words, and stikk's own next steps** (`ER-02`).
        Overlay::Refusal { card, cursor } => refusal(card, *cursor, stikk, tokens),
        Overlay::Stale {
            headline,
            gloss,
            next_steps,
            cursor,
            ..
        } => stale(headline, gloss, next_steps, *cursor, stikk, tokens),
        Overlay::Refusals { records, cursor } => refusals(records, *cursor, tokens),
        // **The read-only cards**: they show, and change nothing.
        Overlay::Loading { what, .. } => {
            design::body(tokens, Say::LoadingCard.fill(&[("what", what)])).into()
        }
        Overlay::Operations { operations } => background(operations, tokens),
        Overlay::CommitWouldRefuse { paths } => would_refuse(paths, tokens),
        Overlay::CommitWouldRefuseDeclarations { declarations } => {
            would_refuse_declarations(declarations, tokens)
        }
        // **A writing card is not this handoff's** (§0): the commit message, a confirmation that
        // changes the repository, the ref-name and path prompts. Each says so in one sentence
        // rather than drawing an empty frame.
        //
        // **And a card not drawn is never read** (RFC 079 decision 2): this is the arm that says
        // so, and `view` takes the reading sensors off the card because of it.
        other => {
            *drawn = false;
            design::body(
                tokens,
                Say::NotDrawnYet.fill(&[("screen", &inert(other.title().trim()))]),
            )
            .into()
        }
    }
}

/// **One row of a card's list**, with the program's cursor shown by weight — never by colour alone
/// (rule 3), and never by a marker character a screen reader would read aloud as punctuation.
fn row<'a>(tokens: &Tokens, text: String, selected: bool, available: bool) -> Element<'a, Message> {
    if !available {
        // **An entry that cannot be run is still readable** (rule 3's label floor, and the
        // `unavailable` override the design crate measures): dimmed, never hidden, because a
        // reader has to be able to see what they cannot have and read why.
        return design::meta(tokens, text).into();
    }
    if selected {
        design::strong(tokens, text).into()
    } else {
        design::body(tokens, text).into()
    }
}

/// **The row a card's cursor is on, as a control** — the entry of a card chosen from (§3.1).
///
/// `Enter` on it is the catalog's own `Enter`, so a row pressed and a row chosen with the keyboard
/// run by the same path, and focus lands on the list rather than on a way out that would eat the
/// key (Handoff A §4.2).
fn chosen_row<'a>(
    tokens: &Tokens,
    stikk: &'a Stikk,
    text: String,
    available: bool,
) -> Element<'a, Message> {
    // **Wrapped, so the row can be measured by its id** (review C2): iced's button reports
    // `container(None, bounds)` and never the id it was given
    // (`iced_widget-0.14.2/src/button.rs:264`). The box has no padding, no style and no size of
    // its own, so nothing about the row is drawn differently.
    iced::widget::container(design::button_secondary(
        tokens,
        stikk.overrides(),
        CARD_ROW,
        text,
        available.then_some(Message::Press(stikk_core::Key::Enter)),
    ))
    .id(CARD_ROW_BOX)
    .into()
}

/// **The action list** (RFC 061 decision 3): what can be done to the row the cursor is on, with
/// each entry's key beside it and its reason beneath it where it cannot be run.
fn actions_list<'a>(
    subject: &'a str,
    entries: &'a [&'static stikk_core::Action],
    cursor: usize,
    readiness: stikk_model::Readiness,
    ref_focused: bool,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    // **Which row the list is about** (RFC 061 decision 3), which the terminal says in the
    // panel's own title. This card's title is *what can be done here*, so the subject is said
    // under it — and rule 11 found it drawn nowhere the moment the cards joined its walk.
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::meta_identifier(tokens, &crate::text::name(subject)));
    if entries.is_empty() {
        return rows
            .push(design::body(tokens, Say::ScreenEmpty.template()))
            .into();
    }
    for (at, action) in entries.iter().enumerate() {
        rows = rows.push(entry_row(
            action,
            at == cursor,
            readiness,
            ref_focused,
            stikk,
            tokens,
        ));
    }
    rows.into()
}

/// One catalog entry, as the action list and the palette both draw it.
fn entry_row<'a>(
    action: &'static stikk_core::Action,
    selected: bool,
    readiness: stikk_model::Readiness,
    ref_focused: bool,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let reason = action.unavailable_reason(readiness, ref_focused);
    // **The name and its key are one text** (rule 3, measured): a key drawn as a text of its own
    // is one glyph, and a single thin glyph never reaches the coverage its colour promises — the
    // palette's `:` measured **5.14 : 1** against a 7 : 1 floor the moment the cards joined the
    // matrix. The key line has always drawn the pair as one text, for the same reason.
    //
    // **A key only where the catalog binds one** (RFC 061 decision 1): the phantom `g o` the
    // palette used to print is gone, because a key exists only in the catalog.
    let label = match action.key {
        Some(key) => Say::CardEntry.fill(&[("name", action.name), ("key", &key.label())]),
        None => action.name.to_string(),
    };
    let line = if selected {
        // **The row the cursor is on is the card's entry** (§3.1), so it is a control.
        chosen_row(tokens, stikk, label, reason.is_none())
    } else {
        row(tokens, label, false, reason.is_none())
    };
    let mut stack = Column::new().spacing(tokens.spacing.xs).push(line);
    if let Some(reason) = reason {
        // **On the row below it**, as the terminal draws it: an entry's name and its reason both
        // read whole that way, where one row needs the width of both.
        stack = stack.push(design::meta(
            tokens,
            Say::CardUnavailable.fill(&[("reason", &inert(&reason))]),
        ));
    }
    stack.into()
}

/// **The palette** (RFC 013): the filter a reader types, and every action whose name matches it.
fn palette<'a>(
    filter: &'a str,
    cursor: usize,
    readiness: stikk_model::Readiness,
    ref_focused: bool,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    // **The program's list, catalog and window's own together** (review C3): what is drawn, how
    // far the cursor goes and what `Enter` chose all come from `App::palette_matching`.
    let hits = stikk.app().palette_matching(filter);
    // **The one text field this app draws** (§3), and the card's entry: typing goes to it, `↑↓`
    // move the program's cursor under it, and `Enter` runs the row the cursor is on — the
    // ordinary shape of a command palette.
    //
    // **The filter is the program's**, as it is in the terminal. What the field reports becomes
    // the intents the program already answers (`Message::Filter`), so one state is the filter and
    // the window never holds a second copy of it to drift from.
    //
    // **Its own 44 px** (rule 5): a field is a control a pointer must hit, and iced's own is as
    // tall as its text and its padding — 36.8 px with the spacing a row would take, which rule
    // 5's guard measured the moment the palette joined the matrix. The padding is the difference,
    // so the field is at least the floor at every zoom.
    let text = tokens.typography.body;
    // **From the font's own size, not the line box.** iced lays a field's text out at its own
    // metric, which is smaller than `size × line_height`: padding computed from the line box came
    // out **42.4 px**, 1.6 short of the floor, and rule 5's guard said so the moment the palette
    // joined the matrix. Taller than the floor is no fault; shorter is.
    let padding = ((tokens.targets.min - text.size) / 2.0).max(tokens.spacing.sm);
    let typed = iced::widget::text_input(Say::PaletteFilter.template(), filter)
        .id(CARD_FILTER)
        .on_input(Message::Filter)
        .size(text.size)
        .font(design::interface_font())
        .padding(padding);
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(typed)
        .push(design::line(tokens));
    if hits.is_empty() {
        return rows
            .push(design::body(tokens, Say::PaletteNoMatch.template()))
            .into();
    }
    for (at, action) in hits.iter().enumerate() {
        rows = rows.push(entry_row(
            action,
            at == cursor,
            readiness,
            ref_focused,
            stikk,
            tokens,
        ));
    }
    rows.into()
}

/// **The ref picker** (RFC 037): every ref prikk reported, and the branch the repository is on
/// before its first seal — which prikk does not report, and which stikk names in its own words.
fn ref_picker<'a>(
    refs: &'a [String],
    cursor: usize,
    unpublished_main: bool,
    unpublished_current: bool,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm);
    // **What this picker is looking at is core's claim** (§3.3): both front ends read the same two
    // flags and decided it for themselves. No `_` arm.
    let shape = stikk_core::PickerShape::of(unpublished_main, unpublished_current);
    // **Nothing named `heads/main` is published** (RFC 029 Handoff B §4): the card is one row that
    // states that fact, and makes no claim about what prikk would do there.
    if shape == stikk_core::PickerShape::NothingPublished {
        return rows
            .push(design::meta(
                tokens,
                Say::CardListEmpty.fill(&[("what", Say::RefPickerNonePublished.template())]),
            ))
            .push(chosen_row(
                tokens,
                stikk,
                Say::RefPickerUnpublished.fill(&[("ref", &crate::text::name("heads/main"))]),
                true,
            ))
            .into();
    }
    // **The sentence goes above, the tag on the row** (RFC 037 decision 4): a name with prose
    // appended is prose a narrow card cuts, and the note is said once, in full.
    if shape == stikk_core::PickerShape::ListedWithTheCurrentBranch {
        rows = rows.push(design::meta(tokens, Say::RefPickerNote.template()));
    }
    if refs.is_empty() {
        return rows
            .push(design::body(
                tokens,
                Say::CardListEmpty.fill(&[("what", Say::RefPickerEmpty.template())]),
            ))
            .into();
    }
    let marked = stikk.app().marked_ref();
    for (at, reff) in refs.iter().enumerate() {
        // **The tag is stikk's own words; the name is the repository's** (RFC 037 decision 4).
        let label = if shape == stikk_core::PickerShape::ListedWithTheCurrentBranch && at == 0 {
            Say::RefPickerUnpublished.fill(&[("ref", &crate::text::name(reff))])
        } else {
            crate::text::name(reff)
        };
        let mut line = iced::widget::Row::new()
            .spacing(tokens.spacing.sm)
            .push(if cursor == at {
                chosen_row(tokens, stikk, label, true)
            } else {
                row(tokens, label, false, true)
            });
        // **A mark is what you set, the cursor is where you are**, and one row can be both.
        if marked == Some(reff.as_str()) {
            line = line.push(design::meta(tokens, Say::HistoryTheMark.template()));
        }
        rows = rows.push(line.wrap());
    }
    rows.into()
}

/// **A refusal** (`ER-02`): prikk's own message, verbatim, then stikk's gloss, then what a reader
/// can do about it — each step a control, because **a step may start a change and the card's
/// entry may not** (rule 6, §3.1).
fn refusal<'a>(
    card: &'a stikk_core::RefusalCard,
    cursor: usize,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        // **Whose words these are, said before them** (`ER-02`), as the terminal's quote band says
        // it. The message itself is prikk's, under the prose rule.
        .push(design::meta(tokens, Label::PrikkReported.word()))
        .push(design::body(tokens, inert(&card.verbatim)));
    if let Some(gloss) = &card.gloss {
        rows = rows.push(design::body(tokens, inert(gloss)));
    }
    if !card.glossary_codes.is_empty() {
        rows = rows.push(design::meta(
            tokens,
            Say::CardGlossaryCodes.fill(&[("codes", &card.glossary_codes.join(", "))]),
        ));
    }
    rows.push(next_steps(&card.next_steps, cursor, stikk, tokens))
        .into()
}

/// **stikk stopped** (RFC 013): every line here is stikk's own voice, so the card says so rather
/// than *"prikk reported"*.
fn stale<'a>(
    headline: &'a str,
    gloss: &'a str,
    steps: &'a [stikk_core::NextStep],
    cursor: usize,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::strong(tokens, inert(headline)))
        .push(design::body(tokens, inert(gloss)))
        .push(next_steps(steps, cursor, stikk, tokens))
        .into()
}

/// **What a reader can do**, under a card that stopped them.
///
/// Each step is a control, reachable by Tab, and **the card's focus does not start on one**
/// (rule 6, §3.1): a key pressed by a startled reader closes the card rather than running a step.
fn next_steps<'a>(
    steps: &'a [stikk_core::NextStep],
    cursor: usize,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::meta(tokens, Say::CardWhatYouCanDo.template()));
    for (at, step) in steps.iter().enumerate() {
        let id = CARD_STEPS.get(at).copied().unwrap_or(CARD_STEP_MORE);
        rows = rows.push(design::button_secondary(
            tokens,
            stikk.overrides(),
            id,
            &step.label,
            Some(Message::RunStep(at)),
        ));
    }
    let _ = cursor;
    rows.into()
}

/// **The session's refusals** (RFC 024): the first line of each, newest first.
fn refusals<'a>(
    records: &'a [stikk_core::RefusalRecord],
    cursor: usize,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm);
    if records.is_empty() {
        return rows
            .push(design::body(
                tokens,
                Say::CardListEmpty.fill(&[("what", Say::RefusalsEmpty.template())]),
            ))
            .into();
    }
    for (at, record) in records.iter().enumerate() {
        // **The first line only**, as the terminal lists them: the whole message is one Enter
        // away, and a list of paragraphs is not a list.
        let head = record.verbatim.lines().next().unwrap_or_default();
        rows = rows.push(row(tokens, inert(head), at == cursor, true));
    }
    rows.into()
}

/// **The background operations** (RFC 010): what this session has asked prikk for, and where each
/// got to. A listing only — nothing here cancels anything.
fn background<'a>(operations: &'a [stikk_app::Operation], tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm);
    if operations.is_empty() {
        return rows
            .push(design::body(
                tokens,
                Say::CardListEmpty.fill(&[("what", Say::OperationsEmpty.template())]),
            ))
            .into();
    }
    for operation in operations {
        // **What an operation is doing is core's claim** (§3.3), and these are this front end's
        // words for it. The state is the program's, so the fact goes in as the program holds it.
        let finished = match operation.status {
            stikk_app::OperationStatus::Running => None,
            stikk_app::OperationStatus::Finished { ok } => Some(ok),
        };
        let status = match stikk_core::OperationWord::of(finished) {
            stikk_core::OperationWord::Running => Say::OperationRunning,
            stikk_core::OperationWord::Done => Say::OperationDone,
            stikk_core::OperationWord::Failed => Say::OperationFailed,
        };
        rows = rows.push(design::body(
            tokens,
            Say::OperationRow.fill(&[("label", operation.label), ("status", status.template())]),
        ));
    }
    rows.into()
}

/// **What `commit` would refuse** (RFC 027 F2): one refused path refuses the whole commit, so the
/// card says that first and lists prikk's own reason for each.
fn would_refuse<'a>(paths: &'a [stikk_core::RefusedPath], tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::body(tokens, Say::WouldRefuseIntro.template()));
    for path in paths {
        rows = rows.push(
            Column::new()
                .spacing(tokens.spacing.xs)
                .push(design::identifier(
                    tokens,
                    &Say::WouldRefusePath.fill(&[
                        ("kind", &crate::text::name(path.kind.label())),
                        ("path", &crate::text::name(&path.path)),
                    ]),
                ))
                .push(design::meta(tokens, Label::PrikkReported.word()))
                .push(design::body(tokens, inert(&path.reason))),
        );
    }
    rows.into()
}

/// **What `commit` would refuse, where the refusal is a declared rename** (RFC 034 §5).
fn would_refuse_declarations<'a>(
    declarations: &'a [stikk_core::RefusedDeclaration],
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm).push(design::body(
        tokens,
        Say::WouldRefuseDeclarationsIntro.template(),
    ));
    for declaration in declarations {
        rows = rows.push(
            Column::new()
                .spacing(tokens.spacing.xs)
                .push(design::identifier(
                    tokens,
                    &Say::WouldRefuseDeclaration.fill(&[
                        ("old", &crate::text::name(&declaration.old_path)),
                        ("new", &crate::text::name(&declaration.new_path)),
                    ]),
                ))
                .push(design::meta(tokens, Label::PrikkReported.word()))
                .push(design::body(tokens, inert(&declaration.reason))),
        );
    }
    rows.push(design::meta(
        tokens,
        Say::WouldRefuseDeclarationsLook.template(),
    ))
    .into()
}

/// **The Glossary**, from the product asset and the action catalog — **never a list of its own**.
///
/// The terminal's Keys section is the list that drifted furthest before RFC 061 (it still taught
/// five keys that had changed), so both front ends build it from `actions`. The terminology, the
/// codes and stikk's own notation come from `stikk_core::glossary`, which is a product asset
/// versioned with the release.
fn glossary<'a>(tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.md)
        .push(design::meta(tokens, Say::GlossaryClaim.template()));

    rows = rows.push(design::title(tokens, Say::GlossaryKeys.template()));
    rows = rows.push(design::meta(tokens, Say::GlossaryLetters.template()));
    // **Every key this window answers to** (rule 7, Handoff D §2): the shared catalog **and the
    // window's own** — the zoom keys and Snora's `F6`. A sheet built from `actions::all()` alone
    // taught a reader three keys the window has and did not name them.
    for action in crate::keys::every_key_here() {
        let Some(key) = action.key else { continue };
        rows = rows.push(design::body(
            tokens,
            Say::GlossaryKeyRow.fill(&[("keys", &key.every()), ("action", action.name)]),
        ));
    }
    rows = rows.push(design::meta(tokens, Say::GlossaryByName.template()));

    rows = rows.push(design::title(tokens, Say::GlossaryTerms.template()));
    for term in stikk_core::glossary::terminology() {
        rows = rows.push(
            Column::new()
                .spacing(tokens.spacing.xs)
                .push(design::body(
                    tokens,
                    Say::GlossaryTermRow.fill(&[("git", term.git), ("prikk", term.prikk)]),
                ))
                .push(design::meta(tokens, term.note)),
        );
    }

    rows = rows.push(design::title(tokens, Say::GlossaryCodes.template()));
    for entry in stikk_core::glossary::code_entries() {
        rows = rows.push(
            Column::new()
                .spacing(tokens.spacing.xs)
                // prikk's own code, isolated: it is a name, not a word (rule 12).
                .push(design::identifier(tokens, &identifier(entry.code)))
                .push(design::strong(tokens, entry.title))
                .push(design::body(tokens, entry.explanation)),
        );
    }

    rows = rows.push(design::title(tokens, Say::GlossaryNotation.template()));
    for notation in stikk_core::glossary::notations() {
        rows = rows.push(
            Column::new()
                .spacing(tokens.spacing.xs)
                .push(design::strong(tokens, notation.title))
                .push(design::body(tokens, notation.note)),
        );
    }
    rows.into()
}

/// **The widget id a card's focus settles on** (rule 6, Handoff D §3.1), or `None` for a card
/// that draws no control.
///
/// Two kinds of card, and they want opposite entries:
///
/// - **a card chosen from** — the action list, the palette, the ref picker — takes its **list, at
///   its cursor**. Never its way out: a control that has focus takes `Enter` for itself, so a way
///   out as the entry would close the card instead of running the row the cursor is on. Measured
///   in the real window, where the first keyboard pass reached the action list, pressed `Enter`,
///   and the card closed (Handoff A §4.2, 2026-11-28);
/// - **a card read** — the Glossary, a refusal, *stikk stopped*, and the read-only cards — takes
///   its **way out**. A refusal appears after something went wrong, and the first key a startled
///   reader presses must not run a step: `Tab` reaches the steps, and each is its own control.
///
/// **A card never starts a change from its entry** (rule 6) either way: focusing a row starts
/// nothing, and running it is a second, deliberate press.
#[must_use]
pub fn entry_of(overlay: &Overlay) -> Option<&'static str> {
    match overlay {
        // **Chosen from**: the row the cursor is on.
        Overlay::ActionList { .. } | Overlay::RefPicker { .. } => Some(CARD_ROW),
        // **The palette is chosen from too, and its entry is its field**: typing is what a reader
        // opens it to do, and `Enter` still reaches the list because the field passes it on
        // (`keys::dispatch`'s text branch). Neither the list nor the way out would take a letter.
        Overlay::Palette { .. } => Some(CARD_FILTER),
        // **Read**: the way out.
        Overlay::Glossary
        | Overlay::Refusal { .. }
        | Overlay::Stale { .. }
        | Overlay::Refusals { .. }
        | Overlay::Loading { .. }
        | Overlay::Operations { .. }
        | Overlay::CommitWouldRefuse { .. }
        | Overlay::CommitWouldRefuseDeclarations { .. } => Some(CARD_EXIT),
        // **A writing card is not this handoff's** (§0), so it draws one sentence and no control:
        // focus settles nowhere and every catalog key still reaches the program.
        _ => None,
    }
}
