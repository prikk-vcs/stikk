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
//! **A card's entry is never a control that starts a change** (rule 6). A card that is read has
//! its way out as its entry; **a confirmation's entry is its own text**, which is not a control at
//! all, so `Enter` there reaches the program and the reading gate decides (RFC 079 decision 4,
//! Q1 answered A, and rule 6 as amended).
//!
//! **Every card the program can open is drawn here** (RFC 079 decision 1, completed in Handoff C):
//! the confirmation, the seal's consent, the trust conflict and the twelve result cards from
//! Handoff B, and Handoff C's nine text prompts. This module's own `body` matches `Overlay` with
//! **no `_` arm**, so a variant added to it does not build until someone draws it — which is what
//! replaced the `drawn` flag that used to tell the frame which cards had no reading sensors.
//! (`body` is private, so it is named here rather than linked: a public doc comment may not link a
//! private item, and gate 5 fails the build when it does.)

use iced::widget::Column;
use iced::{Element, Length};
use stikk_app::{Overlay, Surface};
use stikk_core::text::{identifier, inert};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use crate::words::{Label, Say};
use crate::{
    CARD_BACK, CARD_CONFIRM, CARD_CONFIRM_UNAVAILABLE, CARD_CONSENT, CARD_EXIT, CARD_FILTER,
    CARD_FRAME, CARD_ROW, CARD_ROW_BOX, CARD_SCROLL, Message, Stikk, shell,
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
    // **Every card is drawn** (decision 1, completed in Handoff C §2), so every card gets the
    // reading sensors. There was a `drawn` flag here, set by the one arm in `body` that said a
    // card was not drawn yet and was read by three places — the top sensor, the end sensor and
    // the footer's hint. It is gone with that arm: `body` matches `Overlay` with no `_` arm, and
    // the compiler is what holds this now.
    let text = body(overlay, stikk, tokens);
    let title = design::title(tokens, overlay.title().trim().to_string());
    // **The size this drawing is laid out against** (RFC 087 F13, review v2 §2), read once, here,
    // and carried by every reading this card reports -- the same value `room` below is computed
    // from, so what the sensors claim and what the card was given are one fact.
    //
    // **It is the sensors' key as well as their payload, and that half is not optional.** iced's
    // sensor publishes `on_show` once, when it pops in, and again only after it hides or its key
    // changes (`sensor.rs:200-204`). Keyed by the surface alone, a card that fits on screen pops
    // in on frame 1, its reading is dropped as a reading of an unconfirmed layout -- and nothing
    // ever reports it again, so it could never be confirmed. With the size in the key, the next
    // view is built with the confirmed size, the key changes, and the sensor reads it again.
    let laid_out = stikk.viewport().laid_out;
    let top: Element<'a, Message> = iced::widget::sensor(title)
        .key((surface, laid_out))
        .on_show(move |_| Message::TopShown(surface, laid_out))
        .into();
    let mut lines = Column::new().spacing(tokens.spacing.sm).push(top);
    lines = lines.push(text);
    // A zero-height sentinel past the last line: when it is laid out, the end of the card is in
    // view. `on_hide` is as important as `on_show` — a card scrolled back up is not read.
    let end = iced::widget::sensor(design::meta(tokens, " "))
        .key((surface, laid_out))
        // **Within a pixel of the viewport is in view** (review C6). A card that is as tall as
        // its own text ends *exactly* at the edge of what the reader sees, and a corner on the
        // boundary is one rounding away from being outside it: the card was then never read, and
        // a short confirmation could never be confirmed. Measured by
        // `a_card_drawn_to_its_end_is_read_once_the_window_has_answered` the moment a card
        // stopped filling the window.
        .anticipate(1.0)
        .on_show(move |_| Message::EndVisible(surface, true, laid_out))
        .on_hide(Message::EndVisible(surface, false, laid_out));
    let lines = lines.push(end);
    let scrolling = shell::scrollable(
        lines,
        CARD_SCROLL,
        stikk,
        tokens,
        // **A card is as tall as what is in it** (review C6): the ref picker with one row in it
        // ran the window's full height, so its way out sat some 560 px below its only row.
        iced::Length::Shrink,
        Some(move |viewport| Message::Scrolled(surface, viewport, laid_out)),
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
    let room = laid_out.map_or(f32::INFINITY, |size| size.height - 2.0 * tokens.spacing.lg);
    // **The same question the drawing asks** (`draws_a_way_out`), not a second one that happens to
    // agree. `card_chrome`'s own parameter is named `has_a_way_out`, and this asked
    // `entry_of(..).is_some()` instead -- identical until the trust conflict's entry became its
    // text, after which the card drew a Close and reserved no room for it. The matrix found it as
    // a `Close` laid out 9.5 px high at 150 %, and 0 px at 800 x 600.
    let scrolling = iced::widget::container(scrolling)
        .height(Length::Shrink)
        .max_height((room - design::card_chrome(tokens, draws_a_way_out(overlay))).max(0.0));
    let hint = if overlay.is_a_list() || stikk.app().at_end() {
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
    // **Snora's `Control`**, which registers the focus target iced's own `button` does not
    // (measured, §0.3) — so a card that is *chosen from*
    // must not have a way out as its entry, or `Enter` would close it instead of running the row
    // the cursor is on. Measured in the real window: the first keyboard pass reached the action
    // list, pressed `Enter`, and the card closed (2026-11-28). So a card this handoff does not
    // draw gets its sentence and no control, the catalog's keys keep reaching the program, and
    // Handoff C gives each card the entry it actually has.
    if draws_a_way_out(overlay) {
        inside = inside.push(design::button_primary(
            tokens,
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
/// **Every card the program can open is drawn here** (RFC 079 decision 1, completed in Handoff C
/// §2), and the match below has **no `_` arm**: a variant added to `Overlay` does not build until
/// someone draws it and gives it an entry.
///
/// **That is what replaced the guarantee the `drawn` flag carried.** Through Handoffs A and B this
/// function told [`view`] which cards it was not drawing, so the reading sensors could be left off
/// them — a card nothing measured could not be taken as read, and its gate held. The flag was a
/// list of undrawn cards kept in one place instead of two, which was the best that could be done
/// while any were undrawn. There are none now, and the compiler says so at every future change,
/// which a flag could not: a new `Overlay` variant with no drawing is a build error here, not a
/// card that quietly draws one sentence.
fn body<'a>(overlay: &'a Overlay, stikk: &'a Stikk, tokens: &Tokens) -> Element<'a, Message> {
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
        } => actions_list(subject, entries, *cursor, *readiness, *ref_focused, tokens),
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
        Overlay::Refusal { card, cursor } => refusal(card, *cursor, tokens),
        Overlay::Stale {
            headline,
            gloss,
            next_steps,
            cursor,
            ..
        } => stale(headline, gloss, next_steps, *cursor, tokens),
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
        // **The confirmation** (RFC 079 decision 4): everything the terminal's draws, from the
        // same summary, and its two controls reached by Tab.
        Overlay::Confirmation {
            summary,
            tier,
            typed,
            error,
        } => confirmation(summary, *tier, typed, error.as_deref(), stikk, tokens),
        // **The seal's consent** (decision 5).
        Overlay::SealConsent { reff, acknowledged } => seal_consent(reff, *acknowledged, tokens),
        // **The security event** (decision 6): nothing on it to approve.
        Overlay::TrustConflict { warning } => trust_conflict(warning, tokens),
        // **The twelve result cards** (decision 8): each is read, prikk's lines are verbatim and
        // each its own isolated piece, and a switch's two streams stay apart.
        Overlay::CommitResult { result } => commit_result(result, None, tokens),
        Overlay::UndoRecorded { result } => {
            commit_result(result, Some(stikk_core::SEAL_THE_UNDO), tokens)
        }
        Overlay::UndoStopped { changed, text } => undo_stopped(changed, text, tokens),
        Overlay::SealResult { result } => seal_result(result, tokens),
        Overlay::SaveResult { saved } => saved_card(saved, tokens),
        // **The title is `Overlay::title()`'s** (RFC 086 decision 6, point 2), as every card here
        // takes it -- so *" Trust unchanged "* needs nothing of the window's own.
        Overlay::TrustResult {
            printed,
            see_verify,
            stikk_said,
            also_trusted_as,
            ..
        } => trust_result(
            printed,
            *see_verify,
            stikk_said.as_deref(),
            also_trusted_as.as_deref(),
            tokens,
        ),
        Overlay::ExportResult { printed } => {
            prikks_result(Say::ResultExport, printed, None, tokens)
        }
        Overlay::ImportResult { printed } => prikks_result(
            Say::ResultImport,
            printed,
            Some(stikk_core::RECEIVED_IS_READ_ONLY),
            tokens,
        ),
        Overlay::MergeResult { printed } => prikks_result(
            Say::ResultMerge,
            printed,
            Some(stikk_core::SWITCH_TO_SEE_THE_FILES),
            tokens,
        ),
        Overlay::RefWriteResult { kind, lines } => ref_write_result(*kind, lines, tokens),
        Overlay::SwitchResult { printed, noted } => switch_result(printed, noted, tokens),
        // -------------------------------------------------------------------------------------
        // **The nine text prompts** (decision 7, Handoff C §1) — and with them, decision 1's end
        // state: every `Overlay` is drawn, the match has no `_` arm, and the compiler is what
        // holds that now. `Say::NotDrawnYet` and the `drawn` flag are gone with this arm.
        // -------------------------------------------------------------------------------------
        Overlay::CommitMessage {
            reff,
            typed,
            messages_persist,
        } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptCommitTo,
                named: Some(reff.clone()),
                also: None,
                // **The claim is core's and the words are this front end's** (decision 3): which
                // of the two sentences is true says something different about prikk each way, so
                // `message_fate` names which, and this only words it. No `_` arm.
                says: vec![
                    match stikk_core::message_fate(*messages_persist) {
                        stikk_core::MessageFate::Stored => Say::PromptMessageStored,
                        stikk_core::MessageFate::Discarded => Say::PromptMessageDiscarded,
                    }
                    .template()
                    .to_string(),
                ],
                prefix: None,
                declined: None,
                typed,
            },
        ),
        Overlay::UndoMessage { block, typed } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptUndoBlock,
                // **Core's own shortening** of the block id, as the terminal draws it.
                named: Some(stikk_core::block_short(block)),
                also: None,
                says: vec![Say::PromptUndoMessage.template().to_string()],
                prefix: None,
                declined: None,
                typed,
            },
        ),
        Overlay::TagMessage {
            name,
            target,
            typed,
        } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptTagName,
                named: Some(name.clone()),
                also: Some((Say::PromptTagAt, target.clone())),
                says: vec![Say::PromptTagMessage.template().to_string()],
                prefix: None,
                declined: None,
                typed,
            },
        ),
        Overlay::RefName {
            kind,
            source,
            typed,
        } => prompt(
            tokens,
            Prompt {
                // **The program's kind, worded here** (rule 11, no `_` arm): a branch and a tag
                // start in different places and say so.
                heading: match kind {
                    stikk_app::RefNameKind::Branch => Say::PromptBranchFrom,
                    stikk_app::RefNameKind::Tag => Say::PromptTagKind,
                },
                named: Some(source.clone()),
                also: None,
                says: vec![
                    match kind {
                        stikk_app::RefNameKind::Branch => Say::PromptBranchName,
                        stikk_app::RefNameKind::Tag => Say::PromptTagRefName,
                    }
                    .template()
                    .to_string(),
                ],
                // **The prefix prikk will see, beside the field and not in it** — the program's
                // own, so the two front ends cannot show a different one.
                prefix: Some(kind.prefix()),
                declined: None,
                typed,
            },
        ),
        Overlay::BundlePath { typed } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptOpenBundle,
                named: None,
                also: None,
                says: vec![Say::PromptOpenBundleNotice.template().to_string()],
                prefix: None,
                declined: None,
                typed,
            },
        ),
        Overlay::ExportPath { reff, typed } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptExport,
                named: Some(reff.clone()),
                also: None,
                says: vec![Say::PromptExportNotice.template().to_string()],
                prefix: None,
                declined: None,
                typed,
            },
        ),
        Overlay::SavePath {
            what,
            heading,
            typed,
        } => prompt(
            tokens,
            Prompt {
                // **The program's kind again** (no `_` arm): one file, or every file of a block.
                heading: match what {
                    stikk_app::SavePathKind::File { .. } => Say::PromptSaveFile,
                    stikk_app::SavePathKind::All { .. } => Say::PromptSaveAll,
                },
                named: Some(heading.clone()),
                also: None,
                says: vec![
                    match what {
                        stikk_app::SavePathKind::File { .. } => Say::PromptSaveFileNotice,
                        stikk_app::SavePathKind::All { .. } => Say::PromptSaveAllNotice,
                    }
                    .template()
                    .to_string(),
                ],
                prefix: None,
                declined: None,
                typed,
            },
        ),
        Overlay::TrustPublicKey { typed, error } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptPublicKey,
                named: None,
                also: None,
                // **Core's own three sentences**, drawn as themselves: where to get the key, what
                // shape it has, and what adopting it means.
                says: vec![
                    stikk_core::WHERE_TO_GET_THE_KEY.to_string(),
                    stikk_core::PUBLIC_KEY_SHAPE.to_string(),
                    stikk_core::WHAT_TRUST_MEANS.to_string(),
                ],
                prefix: None,
                declined: error.as_deref(),
                typed,
            },
        ),
        Overlay::TrustKeyId {
            public_key,
            typed,
            error,
        } => prompt(
            tokens,
            Prompt {
                heading: Say::PromptKeyId,
                named: Some(public_key.clone()),
                also: None,
                // **The comparison is core's** (decision 3): whether what was typed is the id
                // prikk gives this key is a fact about the key, and both sentences are core's,
                // so the two front ends cannot state the same claim differently. No `_` arm.
                says: vec![match stikk_core::key_id_typed(public_key, typed) {
                    stikk_core::KeyIdTyped::TheDefault => stikk_core::THE_DEFAULT_ID.to_string(),
                    stikk_core::KeyIdTyped::Another => stikk_core::not_the_default_id(public_key),
                }],
                prefix: None,
                declined: error.as_deref(),
                typed,
            },
        ),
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
fn chosen_row<'a>(tokens: &Tokens, text: String, available: bool) -> Element<'a, Message> {
    // **Wrapped, so the row can be measured by its id** (review C2): iced's button reports
    // `container(None, bounds)` and never the id it was given
    // (`iced_widget-0.14.2/src/button.rs:264`). The box has no padding, no style and no size of
    // its own, so nothing about the row is drawn differently.
    iced::widget::container(design::button_secondary(
        tokens,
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
    tokens: &Tokens,
) -> Element<'a, Message> {
    // **Which row the list is about** (RFC 061 decision 3), which the terminal says in the
    // panel's own title. This card's title is *what can be done here*, so the subject is said
    // under it — and rule 11 found it drawn nowhere the moment the cards joined its walk.
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(meta_id_text(tokens, &crate::text::name(subject)));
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
        chosen_row(tokens, label, reason.is_none())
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
    // **The card's entry is its field** (§3): typing goes to it, `↑↓` move the program's cursor
    // under it, and `Enter` runs the row the cursor is on — the ordinary shape of a command
    // palette. It is [`field`], the one text field this app draws (decision 7).
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(field(tokens, Some(Say::PaletteFilter), filter))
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
                chosen_row(tokens, label, true)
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
    rows.push(next_steps(&card.next_steps, cursor, tokens))
        .into()
}

/// **stikk stopped** (RFC 013): every line here is stikk's own voice, so the card says so rather
/// than *"prikk reported"*.
fn stale<'a>(
    headline: &'a str,
    gloss: &'a str,
    steps: &'a [stikk_core::NextStep],
    cursor: usize,
    tokens: &Tokens,
) -> Element<'a, Message> {
    Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::strong(tokens, inert(headline)))
        .push(design::body(tokens, inert(gloss)))
        .push(next_steps(steps, cursor, tokens))
        .into()
}

/// **What a reader can do**, under a card that stopped them.
///
/// Each step is a control, reachable by Tab, and **the card's focus does not start on one**
/// (rule 6, §3.1): a key pressed by a startled reader closes the card rather than running a step.
fn next_steps<'a>(
    steps: &'a [stikk_core::NextStep],
    cursor: usize,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::meta(tokens, Say::CardWhatYouCanDo.template()));
    for (at, step) in steps.iter().enumerate() {
        let id = CARD_STEPS.get(at).copied().unwrap_or(CARD_STEP_MORE);
        rows = rows.push(design::button_secondary(
            tokens,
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
                .push(id_text(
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
                .push(id_text(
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
                .push(id_text(tokens, &identifier(entry.code)))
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

/// **One line of prikk's own text**, verbatim and as its own isolated piece (rule 12, `ER-02`).
///
/// Two rules at once, as every other value of prikk's gets: the prose rule first, because it is
/// text stikk did not write, and then the isolates, because a line of prikk's is a piece and not
/// a sentence of the interface's.
fn prikks_line<'a>(tokens: &Tokens, line: &str) -> Element<'a, Message> {
    id_text(tokens, &inert(line)).into()
}

/// **A value from the repository**, drawn so a long one cannot run off the card (rules 4 and 11).
///
/// **The wrapping is the design crate's default now** (RFC 092 decision 3): `stikk_gui_design`'s
/// `role` and `control_label` set `Wrapping::WordOrGlyph` for every text this app draws, so this
/// asks for nothing of its own. It asked for it here from 2026-12-05 to 2026-12-31, because on the
/// card that removes a key, in the real window at 1280x720, the 64-character public key was drawn
/// to the card's right edge and **cut off there** -- the one value on that card a reader may want
/// to compare character by character. iced wraps at word boundaries and a key is one word. The
/// terminal has the same problem and solves it the same way: core puts the key in an aside's body
/// *because* a body "wraps, and hard-splits a word this long" (`stikk-core/src/trust.rs`).
///
/// **Why a default instead of this rule.** The rule held the card's calls and nothing else, and
/// RFC 087 measured the same cut on a *control's label* in the ref picker's cursor row, which no
/// card draws (RFC 092 F3). A text can be drawn by several functions; there are two builders.
///
/// Every id, ref, path, key and line of prikk's text this card draws goes through here.
fn id_text<'a>(tokens: &Tokens, value: &str) -> iced::widget::Text<'a> {
    design::identifier(tokens, value)
}

/// **The same value beside its own words**, at `meta`'s size: [`id_text`]'s rule, one role smaller.
fn meta_id_text<'a>(tokens: &Tokens, value: &str) -> iced::widget::Text<'a> {
    design::meta_identifier(tokens, value)
}

/// prikk's lines under the label that says whose they are (`ER-02`), or nothing where there are
/// none — never an empty band with a heading over it.
fn prikks_lines<'a>(
    tokens: &Tokens,
    label: Label,
    lines: &[String],
) -> Option<Element<'a, Message>> {
    if lines.is_empty() {
        return None;
    }
    let mut rows = Column::new().spacing(tokens.spacing.xs);
    for line in lines {
        rows = rows.push(prikks_line(tokens, line));
    }
    Some(crate::view::row(tokens, label.word(), rows.into()))
}

/// **A result card that is prikk's lines and at most one sentence of stikk's** — the export, the
/// import and the merge (decision 8).
fn prikks_result<'a>(
    heading: Say,
    printed: &[String],
    stikks_own: Option<&'static str>,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(tokens, heading.template()));
    if let Some(lines) = prikks_lines(tokens, Label::PrikkReported, printed) {
        rows = rows.push(lines);
    }
    // **stikk's own sentence, and it is not optional where there is one**: prikk writes no file on
    // a merge, and a reader who goes looking for the merged files in the worktree will not find
    // them. stikk's words, so no prose rule.
    if let Some(sentence) = stikks_own {
        rows = rows.push(design::body(tokens, sentence));
    }
    rows.into()
}

/// **A ref write's result** (decision 8). Which of the three sentences this card says is decided
/// by the program's own `RefWriteKind`, matched with **no `_` arm**: the kind is `stikk-app`'s and
/// each front end words it, which is the shape the review's answer to §2.3 asks for.
fn ref_write_result<'a>(
    kind: stikk_app::RefWriteKind,
    lines: &[String],
    tokens: &Tokens,
) -> Element<'a, Message> {
    let heading = match kind {
        stikk_app::RefWriteKind::CreateBranch => Say::ResultBranchExists,
        stikk_app::RefWriteKind::CreateTag => Say::ResultTagExists,
        stikk_app::RefWriteKind::CloseBranch => Say::ResultBranchClosed,
    };
    prikks_result(heading, lines, None, tokens)
}

/// **A switch's result** (decision 8): prikk's **two streams, apart**. prikk can name a snapshot
/// fallback on stderr at exit 0, and that is a different kind of statement from the counts on
/// stdout — one band each, each labelled with whose words and which stream.
fn switch_result<'a>(
    printed: &[String],
    noted: &[String],
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(tokens, Say::ResultSwitch.template()));
    if let Some(lines) = prikks_lines(tokens, Label::PrikkReported, printed) {
        rows = rows.push(lines);
    }
    if !noted.is_empty() {
        let mut said = Column::new().spacing(tokens.spacing.xs);
        for line in noted {
            said = said.push(prikks_line(tokens, line));
        }
        rows = rows.push(crate::view::row(
            tokens,
            Say::ResultSwitchNoted.template(),
            said.into(),
        ));
    }
    rows.into()
}

/// **A trust write's result** (decision 8): prikk's lines, and the pointer a removal carries.
///
/// **RFC 084 decision 5 puts one sentence above them**, in the terminal's order and for its reason:
/// prikk's lines are true about the id and untrue about the key, and the correction comes before
/// what it corrects.
fn trust_result<'a>(
    printed: &[String],
    see_verify: Option<&'static str>,
    stikk_said: Option<&'a str>,
    also_trusted_as: Option<&'a str>,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm);
    // **stikk's own sentence, in stikk's voice** (review v1 C1), in the terminal's order and for
    // its reason: it is not prikk's, and `prikks_lines` below draws nothing at all where prikk
    // answered in JSON, so no `PrikkReported` label stands over an empty band.
    if let Some(said) = stikk_said {
        rows = rows.push(design::body(tokens, said));
    }
    if let Some(said) = also_trusted_as {
        rows = rows.push(design::body(tokens, said));
    }
    if let Some(lines) = prikks_lines(tokens, Label::PrikkReported, printed) {
        rows = rows.push(lines);
    }
    if let Some(pointer) = see_verify {
        rows = rows.push(design::body(tokens, pointer));
    }
    rows.into()
}

/// **A commit's result, and an undo's** (decision 8): prikk's own facts, and stikk's one next step
/// where the commit was half of something larger.
fn commit_result<'a>(
    result: &stikk_prikk::CommitResult,
    next: Option<&'static str>,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(tokens, Say::ResultCommit.template()))
        .push(crate::view::row(
            tokens,
            Label::PatchId.word(),
            id_text(tokens, &identifier(&result.patch_id)).into(),
        ))
        .push(design::body(
            tokens,
            Say::ResultCommitCounts.fill(&[
                ("operations", &result.operations.to_string()),
                ("blobs", &result.referenced_blobs.to_string()),
                ("edits", &result.text_edits.to_string()),
            ]),
        ));
    for change in &result.changes {
        // The operation word is prikk's and the path is the repository's: both are pieces, so the
        // row is one template with two isolated values in it (rules 12 and 13).
        rows = rows.push(design::body(
            tokens,
            Say::ResultCommitChange.fill(&[
                ("operation", &crate::text::name(&change.operation)),
                ("path", &crate::text::name(&change.path)),
            ]),
        ));
    }
    if let Some(notes) = prikks_lines(tokens, Label::Foot, &result.notes) {
        rows = rows.push(notes);
    }
    if let Some(next) = next {
        rows = rows.push(design::body(tokens, next));
    }
    rows.into()
}

/// **A seal's result** (decision 8): the block, the patches it carried, the ref's new state, and
/// every note prikk printed.
fn seal_result<'a>(result: &stikk_prikk::SealResult, tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(tokens, Say::ResultSeal.template()))
        .push(crate::view::row(
            tokens,
            Label::BlockId.word(),
            id_text(tokens, &identifier(&result.block_id)).into(),
        ))
        .push(design::body(
            tokens,
            Say::ResultSealPatches.fill(&[("count", &result.patches.to_string())]),
        ))
        .push(crate::view::row_owned(
            tokens,
            Say::ResultSealRefState.fill(&[("ref", &crate::text::name(&result.reff))]),
            id_text(tokens, &identifier(&result.ref_state)).into(),
        ));
    if let Some(notes) = prikks_lines(tokens, Label::Foot, &result.notes) {
        rows = rows.push(notes);
    }
    rows.into()
}

/// **An undo that stopped part-way** (decision 8).
///
/// **The claim is core's and the words are this front end's** (decision 3): *no file had been
/// changed* and *these were changed* are two different claims about the worktree, and
/// `changed_before_the_stop` is where the choice is made. No `_` arm.
fn undo_stopped<'a>(changed: &'a [String], text: &'a str, tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(tokens, Say::ResultUndoStopped.template()));
    match stikk_core::changed_before_the_stop(changed) {
        stikk_core::ChangedBeforeTheStop::Nothing => {
            rows = rows.push(design::body(
                tokens,
                Say::ResultUndoChangedNothing.template(),
            ));
        }
        stikk_core::ChangedBeforeTheStop::Changed(paths) => {
            let mut listed = Column::new().spacing(tokens.spacing.xs);
            for path in paths {
                listed = listed.push(id_text(tokens, &crate::text::name(path)));
            }
            rows = rows.push(crate::view::row(
                tokens,
                Say::ResultUndoChanged.template(),
                listed.into(),
            ));
        }
    }
    rows = rows.push(design::body(tokens, stikk_core::NOTHING_WAS_COMMITTED));
    // The cause: prikk's words where they are prikk's, which is why it goes through both rules.
    if !text.is_empty() {
        rows = rows.push(prikks_line(tokens, text));
    }
    rows.into()
}

/// **The Saved card** (decision 8, and §1.2's type): what stikk wrote, and the cautions beside it.
///
/// **Every line says which kind it is** (`stikk_core::SavedLine`), matched with no `_` arm. The
/// terminal decided that from a line's position in a flat list, and this card would have had to
/// guess the same way (RFC 079 Handoff A §2.4); here a caution is drawn under the label that says
/// it is one, which is how this app marks a caution — never by colour alone (rule 3).
fn saved_card<'a>(saved: &'a stikk_core::Saved, tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.sm);
    for (kind, line) in saved.rows() {
        rows = rows.push(match kind {
            // stikk's own sentence about what it wrote: it names a path, so it is a piece.
            stikk_core::SavedLine::Result => design::body(tokens, crate::text::name(line)).into(),
            stikk_core::SavedLine::Caution => {
                let said: Element<'a, Message> = design::body(tokens, line).into();
                crate::view::row(tokens, Label::Warning.word(), said)
            }
        });
    }
    rows.into()
}

/// **The security event** (decision 6): there is nothing on it to approve, so its way out is its
/// **only control** — and not its entry.
///
/// **Its entry is its text** (Handoff C review, finding 1): [`entry_of`] answers `None` for this
/// card, nothing is focused when it opens, and `Enter` there reaches the program, which takes no
/// `Enter` on a security event. Close is reached by Tab and pressed deliberately, as Escape is.
/// The older wording here called Close *its entry*, which is what the window once did and what
/// that finding corrected; from Snora 0.78 the ring also goes round, so a reader who Tabs is on
/// Close and stays there (RFC 092 decision 2).
///
/// Both public keys are **drawn whole, as isolated pieces** (rule 12): the one thing a reader
/// needs from this card is to see that the two keys differ, and a key cut off in the middle is
/// exactly the comparison it takes away.
fn trust_conflict<'a>(
    warning: &'a stikk_core::SecurityWarning,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(tokens, warning.heading));
    for row in &warning.rows {
        rows = rows.push(crate::view::row(
            tokens,
            row.label,
            id_text(tokens, &crate::text::name(&row.value)).into(),
        ));
    }
    for paragraph in &warning.body {
        rows = rows.push(design::body(tokens, *paragraph));
    }
    // **prikk's own sentence, verbatim and labelled as prikk's** (`ER-02`), where prikk refused.
    if let Some(detail) = &warning.detail {
        rows = rows.push(crate::view::row(
            tokens,
            Label::PrikkReported.word(),
            prikks_line(tokens, detail),
        ));
    }
    rows.into()
}

/// **The seal's consent** (decision 5): the second act, after the confirmation's evidence and
/// before an irreversible write.
///
/// - **unchecked when it opens**, as in the terminal, and the window holds no copy of the answer:
///   the checkbox draws the program's own `acknowledged`, and its toggle is the catalog's own
///   consent intent, so a click and the key run by one path;
/// - **the words are core's** (`SEAL_CONSENT_COPY`);
/// - **`Enter` confirms nothing while it is unchecked** — which is the program's rule, held in
///   `App::select`, and the card says why Confirm cannot be pressed (rule 10).
fn seal_consent<'a>(reff: &'a str, acknowledged: bool, tokens: &Tokens) -> Element<'a, Message> {
    let consent = stikk_core::actions::by_id("seal.consent");
    let rows = Column::new()
        .spacing(tokens.spacing.sm)
        .push(design::title(
            tokens,
            Say::ConsentHeading.fill(&[("ref", &crate::text::name(reff))]),
        ))
        .push(design::body(tokens, stikk_core::SEAL_CONSENT_COPY))
        // **The checkbox is a control**, reached by Tab, and its label is the catalog's own words
        // for the action it runs (rule 11). A click sends the very intent the key sends.
        .push(consent_control(consent, acknowledged, tokens));
    // Back and Confirm, as the confirmation's: Confirm is unavailable while the consent is
    // unchecked, with the reason beside it.
    rows.push(affordances(tokens, acknowledged, Say::ConsentWhyNotYet))
        .into()
}

/// **Back and Confirm** (decisions 4 and 5), and the reason Confirm cannot be pressed yet.
///
/// Two controls, each reached by Tab, and **neither is the card's entry**: `Enter` on the card's
/// text is the program's confirm, held by the reading gate, and `Enter` on Back goes back —
/// which is **Snora's `Control`**, not iced's button: iced 0.14's `button` registers no focus
/// target, so only Snora's adds the focus the key needs (measured, RFC 079 Handoff C §0.3).
///
/// **The reason is drawn beside the control, not on hover** (rule 10). It is there while Confirm
/// is unavailable and gone once it is not, so a reader who cannot press it is told why in words
/// rather than left with a control that does nothing.
/// **The control that confirms, and the box it occupies while it cannot be pressed.**
///
/// A control the keyboard cannot reach reports no box of its own (see
/// [`crate::CARD_CONFIRM_UNAVAILABLE`]), and rule 3 reads which floor a text is held to from the
/// tree: a label is a text inside a control. So an unavailable Confirm is drawn inside one
/// container that says what it is, and the same drawing goes to the reader and to what measures it.
fn confirm_control<'a>(tokens: &Tokens, may_confirm: bool) -> Element<'a, Message> {
    let control = design::button_primary(
        tokens,
        CARD_CONFIRM,
        Say::ConfirmConfirm.template(),
        may_confirm.then_some(Message::Press(stikk_core::Key::Enter)),
    );
    if may_confirm {
        return control;
    }
    iced::widget::container(control)
        .id(iced::widget::Id::from(CARD_CONFIRM_UNAVAILABLE))
        .into()
}

fn affordances<'a>(tokens: &Tokens, may_confirm: bool, why_not: Say) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.xs).push(
        iced::widget::Row::new()
            .spacing(tokens.spacing.sm)
            .push(design::button_secondary(
                tokens,
                CARD_BACK,
                Say::ConfirmBack.template(),
                Some(Message::Press(stikk_core::Key::Back)),
            ))
            .push(confirm_control(tokens, may_confirm))
            .wrap(),
    );
    if !may_confirm {
        rows = rows.push(design::meta(tokens, why_not.template()));
    }
    rows.into()
}

/// **The confirmation** (decision 4): everything the terminal's card draws, from the same summary,
/// and nothing of its own.
///
/// **Its entry is its text** (Q1, answered A), so nothing here has focus when the card opens,
/// `Enter` reaches the program, and the program confirms only when the card has been read to its
/// end — the terminal's own gate, held in `App::select` by `Seen::WholeCard`. Back and Confirm are
/// each a control reached by Tab.
///
/// **The text is a stop when the card opens, and not again** (RFC 092 decision 2): from Snora 0.78
/// the ring goes round within the card, so Tab walks Back and Confirm and comes back to Back. A
/// reader who has pressed Tab is on a control, and `Enter` presses that control; the `Enter` the
/// program answers is the one pressed before any Tab, which is the gate this card is built on.
///
/// **Tier Three Typed** takes the one text field (decision 7): the field is the entry, the text to
/// type is shown as an isolated piece, and whether what was typed matches is the program's check.
fn confirmation<'a>(
    summary: &'a stikk_core::ConfirmationSummary,
    tier: stikk_model::Tier,
    typed: &'a str,
    error: Option<&'a str>,
    stikk: &'a Stikk,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut rows = Column::new()
        .spacing(tokens.spacing.sm)
        // What the operation is, in stikk's own word for it.
        .push(design::title(tokens, summary.operation.clone()));
    // stikk's own words about what this operation is, above what it names (RFC 058 decision 5).
    if let Some(preamble) = &summary.preamble {
        rows = rows.push(design::body(tokens, preamble.clone()));
    }
    // **What it acts on.** The role is stikk's chrome and the id is repository text, drawn as two
    // texts so the isolates go round the id and not round the label.
    if !summary.target_ids.is_empty() {
        let mut targets = Column::new().spacing(tokens.spacing.xs);
        for target in &summary.target_ids {
            let value: Element<'a, Message> = id_text(tokens, &identifier(&target.id)).into();
            targets = targets.push(match target.role {
                Some(role) => crate::view::row(tokens, role, value),
                None => value,
            });
        }
        rows = rows.push(crate::view::row(
            tokens,
            Say::ConfirmTargets.template(),
            targets.into(),
        ));
    }
    // Where the change goes, and what it does to history: both about the write's destination, so
    // both sit directly under the targets, as the terminal draws them.
    for notice in [&summary.branch_notice, &summary.history_notice]
        .into_iter()
        .flatten()
    {
        rows = rows.push(crate::view::row(
            tokens,
            Label::Warning.word(),
            prikks_line(tokens, notice),
        ));
    }
    // **Labelled asides, outside the targets** (RFC 050 review v1 C1): facts about something the
    // operation does not touch, each in its own block with its own label.
    for aside in &summary.asides {
        let mut body = Column::new().spacing(tokens.spacing.xs);
        for sentence in &aside.body {
            body = body.push(prikks_line(tokens, sentence));
        }
        // **An aside with no name is labelled by its label alone** (rule 11): the terminal writes
        // the name only when there is one (`stikk-tui/src/overlay.rs`, `if !aside.name.is_empty()`),
        // and the window wrote `the public key: ""` instead -- the identifier rule quotes an empty
        // value, and the template has nowhere to put nothing. Measured on the real window, on the
        // card that removes a key (2026-12-05), where every aside core builds for a key has an
        // empty name and the key itself in the body.
        let label = if aside.name.is_empty() {
            Say::WarningRowUnnamed.fill(&[("label", aside.before)])
        } else {
            Say::WarningRow.fill(&[
                ("label", aside.before),
                ("value", &crate::text::name(&aside.name)),
            ])
        };
        rows = rows.push(crate::view::row_owned(
            tokens,
            label,
            Column::new()
                .spacing(tokens.spacing.xs)
                .push(design::meta(tokens, aside.after))
                .push(body)
                .into(),
        ));
    }
    if !summary.counts.is_empty() {
        let mut counted = iced::widget::Row::new().spacing(tokens.spacing.xs);
        for (kind, count) in &summary.counts {
            // A count and its number are one unbreakable text, as every other count row in this
            // app is (C2's lesson): the row breaks between two counts and never inside one.
            //
            // **The word comes from the kind and the number** (§0.5): `{what}` was core's label
            // until this release, which is how the seal's card said *"1 patches"*.
            let what = Say::count_word(*kind, *count).template();
            counted = counted.push(
                design::body(
                    tokens,
                    Say::ConfirmCount.fill(&[("count", &count.to_string()), ("what", what)]),
                )
                .wrapping(iced::widget::text::Wrapping::None),
            );
        }
        rows = rows.push(counted.wrap());
    }
    // **RFC 082: what the commit records, where the counts used to be.** `None` for every other
    // operation, so no other card moves.
    if let Some(records) = &summary.records {
        for row in records_rows(records, tokens) {
            rows = rows.push(row);
        }
    }
    // **RFC 034 §3 and §4, out from under the counts** (RFC 082): a commit fills `counts` no
    // longer, and these were drawn inside that block -- so the card that needs them most would
    // have drawn none of them.
    for notice in &summary.declaration_notices {
        rows = rows.push(crate::view::row(
            tokens,
            Label::Warning.word(),
            prikks_line(tokens, notice),
        ));
    }
    // **What the seal freezes, what a switch will write, what an undo will put back, and prikk's
    // own merge plan** — each a list this card carries whole. **Nothing is clipped here**: the
    // card scrolls, and rule 8's gate makes reading to the end the condition of confirming, so a
    // list cut short would be a list the reader was told they had read.
    // **RFC 090 decision 3, above the inventory**: what prikk does not call sound comes before
    // what is frozen, so a reader meets the doubt before the list.
    if let Some(unsound) = &summary.unsound {
        rows = rows.push(unsound_patches(unsound, tokens));
    }
    if let Some(freezes) = &summary.freezes {
        rows = rows.push(frozen(freezes, tokens));
    }
    if let Some(plan) = &summary.materializes {
        rows = rows.push(file_plan(plan, tokens));
    }
    if let Some(plan) = &summary.undo_plan {
        rows = rows.push(undo_plan(plan, tokens));
    }
    if let Some(plan) = &summary.merge_plan {
        rows = rows.push(
            prikks_lines(tokens, Label::Lines, plan)
                .unwrap_or_else(|| design::meta(tokens, Say::ScreenEmpty.template()).into()),
        );
    }
    // **What confirming consumes**, and an operation that consumes nothing says so: an absent row
    // would read as an omission, and a capability named where prikk needs none would be stikk
    // inventing a requirement.
    rows = rows.push(design::meta(
        tokens,
        match summary.capability {
            // **The capability's own name**, as Orientation draws it: `Capability::name` is the
            // program's word, so this card and that row cannot disagree.
            Some(capability) => Say::ConfirmConsumes.fill(&[("capability", capability.name())]),
            None => Say::ConfirmConsumesNoKey.template().to_string(),
        },
    ));
    // **Which key will sign**, and what can be claimed about it.
    if let Some(id) = &summary.signing_key_id {
        rows = rows.push(crate::view::row(
            tokens,
            Say::ConfirmSigningKey.template(),
            id_text(tokens, &identifier(id)).into(),
        ));
        // **The id alone is not a statement** (RFC 026 §5): what can be claimed about the key is
        // core's `KeyClaim`, and each front end words it. No `_` arm.
        if let Some(claim) = claim_sentence(summary.signing_key_claim) {
            rows = rows.push(design::meta(tokens, claim.template()));
        }
        if summary.signing_key_is_published_example {
            rows = rows.push(crate::view::row(
                tokens,
                Label::Warning.word(),
                design::body(tokens, Say::ConfirmPublishedExample.template()).into(),
            ));
        }
    }
    // Cautions about what confirming will produce, above the consequence.
    for notice in &summary.notices {
        rows = rows.push(crate::view::row(
            tokens,
            Label::Warning.word(),
            design::body(tokens, notice.clone()).into(),
        ));
    }
    // **The consequence**: stikk's own words, and the last thing before the affordances.
    rows = rows.push(design::body(tokens, summary.consequence.clone()));
    // The message this write will carry -- a tag's (RFC 044 decision 6) or a commit's (RFC 082
    // decision 6). Text the reader wrote, about to become repository content, so it is drawn as
    // content and not as the interface's own words.
    if let Some(message) = &summary.message_note {
        rows = rows.push(crate::view::row(
            tokens,
            Say::ConfirmMessage.template(),
            prikks_line(tokens, message),
        ));
    }
    // **The typed tier's field** (decision 7), where the reader must type the name back.
    if tier == stikk_model::Tier::ThreeTyped {
        rows = rows.push(crate::view::row(
            tokens,
            Say::ConfirmTypeThis.template(),
            id_text(
                tokens,
                &identifier(summary.target_name.as_deref().unwrap_or("")),
            )
            .into(),
        ));
        rows = rows.push(field(tokens, Some(Say::ConfirmTypedField), typed));
    }
    // **A declined attempt's sentence, in the card** (decision 4) — never a second card: the
    // reader is still mid-confirmation, and this is the reason they are being asked again.
    //
    // **Under its own label** (Handoff C review, finding 3), directly after the field it judges.
    // It was drawn under `Warning` until then, which is the class the card's own cautions about
    // the operation are in — two of them, a few rows above it on the adoption's card. *"Adopt key
    // was not confirmed as this tier requires"* is not a property of the operation; it is the
    // program telling the reader that what **they** typed was wrong and the card is waiting for
    // them. In the same class a reader scanning the card has no cue which of the lines is
    // addressed to them, which is what the real-window capture showed.
    if let Some(error) = error {
        rows = rows.push(crate::view::row(
            tokens,
            Label::Declined.word(),
            design::body(
                tokens,
                Say::ConfirmDeclined.fill(&[("reason", &inert(error))]),
            )
            .into(),
        ));
    }
    // **The reading gate decides whether Confirm can be pressed** (rule 8): the program's own
    // latch, which this reads and never computes.
    rows.push(affordances(
        tokens,
        stikk.app().seen_whole_card(),
        Say::ConfirmWhyNotYet,
    ))
    .into()
}

/// **What a text prompt is made of** (RFC 079 decision 7, Handoff C §1).
///
/// **Nine prompts, one shape.** Every one of them is a heading, an optional value beside it, the
/// sentences that say what typing here does, a declined attempt where there is one, and the field
/// with its footer. Nine functions would be nine chances for one of them to grow a different
/// order; this is the shape, and [`prompt`] draws it.
struct Prompt<'a> {
    /// The heading's own words.
    heading: Say,
    /// The value the heading names — an id, a ref, a path — drawn as its own isolated piece
    /// (rule 12), never interpolated into the heading (rule 13).
    named: Option<String>,
    /// A second label-and-value pair under the heading, which only the tag-message prompt has
    /// (*"Tag v1 · at heads/main"*).
    also: Option<(Say, String)>,
    /// The sentences under it: what is required, what it will do, and who judges it. Each is this
    /// front end's wording of a claim the program or core made, or one of core's own sentences
    /// drawn as itself.
    says: Vec<String>,
    /// Drawn **beside** the field and not editable, as the terminal draws it: a ref name's
    /// `heads/` or `tags/`.
    prefix: Option<&'static str>,
    /// A declined attempt, shown in place (RFC 013 §4) — the trust prompts' own `error`.
    declined: Option<&'a str>,
    /// What has been typed so far. The program's copy; the field never holds a second one.
    typed: &'a str,
}

/// **A text prompt** (§1): the heading, what it says, the field, and the footer.
///
/// **The field is the card's entry** (`entry_of`), so focus settles there when the card opens:
/// `Enter` submits through the program, `Escape` closes the card unless an input method is
/// composing, and a letter typed here is a letter and never a key (rule 6).
fn prompt<'a>(tokens: &Tokens, parts: Prompt<'a>) -> Element<'a, Message> {
    let Prompt {
        heading,
        named,
        also,
        says,
        prefix,
        declined,
        typed,
    } = parts;

    let mut rows = Column::new().spacing(tokens.spacing.sm);
    // **The heading and its value are two pieces** (rules 12 and 13): the words are this app's,
    // the value is the repository's, and no `format!` joins them in a view.
    rows = rows.push(match named {
        Some(value) => crate::view::row(
            tokens,
            heading.template(),
            id_text(tokens, &crate::text::name(&value)).into(),
        ),
        None => design::heading(tokens, heading.template()).into(),
    });
    if let Some((label, value)) = also {
        rows = rows.push(crate::view::row(
            tokens,
            label.template(),
            meta_id_text(tokens, &crate::text::name(&value)).into(),
        ));
    }
    for sentence in says {
        rows = rows.push(design::meta(tokens, sentence));
    }
    // **The prefix is beside the field, and is not in it** (§1), as the terminal draws it: it is
    // part of the name prikk will see and no part of what the reader may edit.
    rows = rows.push(match prefix {
        Some(fixed) => iced::widget::Row::new()
            .spacing(tokens.spacing.xs)
            .align_y(iced::Alignment::Center)
            .push(design::meta(tokens, fixed))
            // **A prompt's field takes no placeholder** (§1). Handoff B's guard holds that
            // nothing is labelled with nothing and no placeholder is drawn as text, and a
            // prompt's own sentence above the field already says what to type — a grey example
            // inside it would be a second claim, and one a reader could mistake for what they
            // had typed.
            .push(field(tokens, None, typed))
            .into(),
        None => field(tokens, None, typed),
    });
    // **A declined attempt, directly after the field it judges, under its own label** (Handoff C
    // review, finding 3). It was drawn above the field, unlabelled, so that the reason to type
    // again was read before the thing being typed again — which put the program's judgement of
    // the reader's last attempt among the sentences saying what typing here does, with nothing to
    // tell them apart. It belongs to the field, so it is drawn with it.
    if let Some(sentence) = declined {
        rows = rows.push(crate::view::row(
            tokens,
            Label::Declined.word(),
            design::body(tokens, sentence.to_string()).into(),
        ));
    }
    rows.push(design::meta(tokens, Say::PromptEnterOrEsc.template()))
        .into()
}

/// **The one text field this app draws** (decision 7): the palette's filter, a typed
/// confirmation's answer, and — from Handoff C — every text prompt.
///
/// **One function, because one field.** The palette's was the first, and a second written beside it
/// would be a second place to keep in step: the id and the one message are decided here, so a card
/// that takes text asks for a field and chooses nothing.
///
/// The text is the **program's**: what the field reports becomes the intents the program already
/// answers (`Message::Filter`), so one state is the typed text and the window never holds a second
/// copy of it to drift from.
///
/// **Snora's field, from 0.77** (RFC 087 decision 5), through the design crate's
/// [`design::field`]. Until then this drew iced's own with a size, the interface font and a padding
/// worked out here so the field would clear rule 5's 44 px -- the second of which had to be
/// measured from the font's own metric rather than the line box, 42.4 px against a 44 px floor.
/// None of that is this card's arithmetic any more: the room, the edge and the hint are Snora's,
/// and rule 5's guard measures what it draws, as it did before. **Nothing here narrows it**
/// (decision 4).
fn field<'a>(tokens: &Tokens, placeholder: Option<Say>, typed: &'a str) -> Element<'a, Message> {
    design::field(
        tokens,
        CARD_FILTER,
        placeholder.map_or("", Say::template),
        typed,
        Message::Filter,
    )
}

/// **The consent's checkbox** (decision 5): the one control on that card, reached by Tab.
///
/// **The design crate's checkbox** (rule 1): Tab lands on it once, `Enter` and `Space` press it,
/// the focus ring shows, and a click and a key publish the same message.
///
/// **Its label is the catalog's own words for the action it runs** (rule 11), so the card, the
/// shortcuts sheet and the terminal name this one act the same way; a label of this app's own
/// invention is what rule 11 exists to prevent.
///
/// **Toggling publishes the program's consent intent, not a boolean.** The catalog's key for it is
/// `Space`, so a click sends the very key a keyboard sends, down the one path through
/// `App::press` — and the window keeps no copy of the answer to disagree with the program's.
fn consent_control<'a>(
    consent: Option<&'static stikk_core::Action>,
    acknowledged: bool,
    tokens: &Tokens,
) -> Element<'a, Message> {
    design::checkbox(
        tokens,
        CARD_CONSENT,
        consent.map_or_else(String::new, |action| action.name.to_string()),
        acknowledged,
        |_| Message::Press(stikk_core::Key::Space),
    )
}

/// **What prikk does not call sound** (RFC 090 decision 3), above the frozen list.
///
/// Core's heading, then one block per patch: its row, prikk's own word under the band's label for
/// whose word it is, and stikk's sentence under that. **Whole, never clipped**, for the reason
/// [`frozen`] gives.
fn unsound_patches<'a>(
    unsound: &'a stikk_core::UnsoundPatches,
    tokens: &Tokens,
) -> Element<'a, Message> {
    let mut listed = Column::new()
        .spacing(tokens.spacing.xs)
        .push(design::body(tokens, inert(&unsound.heading)));
    for patch in &unsound.rows {
        listed = listed.push(prikks_line(tokens, &patch.row));
        if let Some(word) = &patch.word {
            listed = listed.push(design::meta(
                tokens,
                Say::ConfirmUnsoundWord.fill(&[("word", &inert(word))]),
            ));
        }
        listed = listed.push(design::meta(tokens, inert(&patch.says)));
    }
    crate::view::row(tokens, Label::Warning.word(), listed.into())
}

/// **What a seal freezes** (RFC 028 decision 4): every queued patch it will seal, whole.
///
/// **Whole, and never clipped.** The terminal gives this list up row by row when the card is
/// taller than the terminal, and says what it gave up; here the card scrolls and the reading gate
/// makes reaching the end the condition of confirming, so there is nothing to give up and
/// `unshown_patches_line` has no caller in this front end.
///
/// `FrozenPatches` is matched with no `_` arm: below prikk 0.39 it is one sentence saying prikk
/// does not list them, and that is a different card from a list of patches.
fn frozen<'a>(freezes: &'a stikk_core::FrozenPatches, tokens: &Tokens) -> Element<'a, Message> {
    match freezes {
        stikk_core::FrozenPatches::Unlisted(line) => {
            crate::view::row(tokens, Label::Unreported.word(), prikks_line(tokens, line))
        }
        stikk_core::FrozenPatches::Listed { rows, foot } => {
            let mut listed = Column::new().spacing(tokens.spacing.xs);
            for row in rows {
                listed = listed.push(prikks_line(tokens, row));
            }
            if let Some(foot) = foot {
                listed = listed.push(design::meta(tokens, inert(foot)));
            }
            crate::view::row(tokens, Label::Queued.word(), listed.into())
        }
    }
}

/// **What can be claimed about the key that will sign** (RFC 026 §5), in this front end's words.
///
/// `None` renders as nothing at all, which is what `KeyClaim::Bound` and `KeyClaim::None` mean:
/// there is nothing to add to the id.
fn claim_sentence(claim: stikk_core::KeyClaim) -> Option<Say> {
    match claim {
        stikk_core::KeyClaim::Bound | stikk_core::KeyClaim::None => None,
        stikk_core::KeyClaim::Unbound => Some(Say::ConfirmKeyUnbound),
        stikk_core::KeyClaim::Unchecked => Some(Say::ConfirmKeyUnchecked),
    }
}

/// **The files a switch will write** (RFC 045 §3c), each with the kind of change it is.
///
/// **The kind is core's** (`PlanKind`), matched with no `_` arm: the terminal compared its own
/// word with the literal `"deleted"` until RFC 079 decision 3, and a second front end doing the
/// same comparison is exactly the drift that move was for.
fn file_plan<'a>(plan: &'a stikk_core::FilePlan, tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.xs);
    for (kind, path) in plan.rows() {
        let mark = match kind {
            stikk_core::PlanKind::Written => stikk_core::PlanKind::Written.mark(),
            stikk_core::PlanKind::Deleted => stikk_core::PlanKind::Deleted.mark(),
        };
        rows = rows.push(design::body(
            tokens,
            Say::ResultCommitChange
                .fill(&[("operation", mark), ("path", &crate::text::name(path))]),
        ));
    }
    crate::view::row(tokens, Label::Operations.word(), rows.into())
}

/// **What a commit records** (RFC 082 decisions 1, 3 and 5), as rows of this card.
///
/// **The label carries the total** and its plural is this front end's, from the number -- the
/// same rule `Say::count_word` follows, and the reason `CountKind` exists at all.
///
/// **Nothing is clipped** (decision 5): the card scrolls, and rule 8's gate makes reading to the
/// end the condition of confirming. Every path is repository text and goes through the same
/// treatment as a switch's files.
fn records_rows<'a>(
    records: &'a stikk_core::RecordedChanges,
    tokens: &Tokens,
) -> Vec<Element<'a, Message>> {
    let mut out: Vec<Element<'a, Message>> = Vec::new();
    if !records.changes.is_empty() {
        let total = records.changes.len();
        let label = if total == 1 {
            Say::RecordsOneChange.template().to_string()
        } else {
            Say::RecordsChanges.fill(&[("count", &total.to_string())])
        };
        let mut list = Column::new().spacing(tokens.spacing.xs);
        for change in &records.changes {
            let path = match change {
                stikk_core::RecordedChange::New(path)
                | stikk_core::RecordedChange::Changed(path)
                | stikk_core::RecordedChange::Deleted(path) => crate::text::name(path),
                // **What the rename also does rides on this row** (decision 2; review §2.2),
                // around the two paths it is about -- not in the notices below, which are
                // labelled *Warning* and are about declarations prikk will **not** author.
                stikk_core::RecordedChange::Renamed { from, to, also } => {
                    let moved = Say::RecordRenamedPaths.fill(&[
                        ("from", &crate::text::name(from)),
                        ("to", &crate::text::name(to)),
                    ]);
                    match Say::record_rename_also(*also) {
                        None => moved,
                        Some(say) => say.fill(&[("moved", &moved)]),
                    }
                }
            };
            list = list.push(design::body(
                tokens,
                Say::ResultCommitChange.fill(&[
                    ("operation", Say::record_word(change).template()),
                    ("path", &path),
                ]),
            ));
        }
        out.push(crate::view::row_owned(tokens, label, list.into()));
    }
    // **Each under its own label** (decision 3): never a row among the recorded changes.
    for (label, paths) in [
        (Say::RecordsNotRecorded, &records.not_recorded),
        (Say::RecordsUnmeasured, &records.unmeasured),
        // **What prikk left out of the report altogether** (RFC 086 decision 8), from core's one
        // builder -- the same rows the Changes screen shows, in the same order.
        (Say::RecordsLeftOut, &records.left_out),
    ] {
        if paths.is_empty() {
            continue;
        }
        let mut list = Column::new().spacing(tokens.spacing.xs);
        for path in paths {
            list = list.push(design::body(
                tokens,
                Say::ResultCommitChange.fill(&[
                    ("operation", &crate::text::name(&path.kind)),
                    ("path", &crate::text::name(&path.path)),
                ]),
            ));
            if !path.detail.is_empty() {
                list = list.push(prikks_line(tokens, &path.detail));
            }
        }
        out.push(crate::view::row_owned(
            tokens,
            label.template().to_string(),
            list.into(),
        ));
    }
    out
}

/// **What an undo will put back** (RFC 058 decision 5), whole: a path dropped from this list is a
/// file the reader would not know was going back.
fn undo_plan<'a>(plan: &'a stikk_core::UndoPlan, tokens: &Tokens) -> Element<'a, Message> {
    let mut rows = Column::new().spacing(tokens.spacing.xs);
    for step in &plan.steps {
        rows = rows.push(design::body(
            tokens,
            Say::ResultCommitChange.fill(&[
                ("operation", step.verb()),
                ("path", &crate::text::name(&step.path)),
            ]),
        ));
    }
    crate::view::row(tokens, Label::Operations.word(), rows.into())
}

/// **Whether a card draws a Close, which is not the same question as where its focus settles.**
///
/// The two coincided until Handoff C's review, so one test served for both: a card with an entry
/// drew a Close, and a card without one (a confirmation's Back and Confirm, the consent's
/// checkbox) drew none. **The trust conflict is the card that separates them** (finding 1). Its
/// entry is its text, so nothing is focused when it opens and `Enter` reaches the program — and
/// it still has a way out, because the ruling moved its Close behind a deliberate act (Tab, then
/// the key) rather than taking it away — and from Snora 0.78 that walk is a ring of one: Tab lands
/// on Close and every further Tab leaves it there (RFC 092 decision 2). Asking `entry_of(..).is_some()` here would have deleted
/// the only control on the security event.
fn draws_a_way_out(overlay: &Overlay) -> bool {
    matches!(overlay, Overlay::TrustConflict { .. }) || entry_of(overlay).is_some()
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
        | Overlay::CommitWouldRefuseDeclarations { .. }
        // **The result cards are read** (decision 8): there is nothing on them to approve, and
        // closing one does nothing to the repository, so `Enter` on their focused Close is the
        // reader getting on with it.
        | Overlay::CommitResult { .. }
        | Overlay::UndoRecorded { .. }
        | Overlay::UndoStopped { .. }
        | Overlay::SealResult { .. }
        | Overlay::SaveResult { .. }
        | Overlay::TrustResult { .. }
        | Overlay::ExportResult { .. }
        | Overlay::ImportResult { .. }
        | Overlay::MergeResult { .. }
        | Overlay::RefWriteResult { .. }
        | Overlay::SwitchResult { .. } => Some(CARD_EXIT),
        // **A confirmation's entry is its own text** (decision 4, Q1 answered A): the text is not
        // a control, so nothing has focus when the card opens, `Enter` reaches the program, and
        // the reading gate holds it until the card has been read to its end. Back and Confirm are
        // each a control reached by Tab, and `Enter` on Back goes back.
        //
        // **That is Snora's `Control`, not iced's button** — measured, after this comment said
        // *"iced's own button behaviour"* and no test pressed the key (RFC 079 Handoff C §0.3).
        // iced 0.14's `button` answers the pointer only: it registers no focus target, so it can
        // neither hold focus nor be sent a key. `snora_widgets::Control` adds the focus target,
        // the ring, and `Enter`/`Space` while focused — and it publishes **the message a click
        // publishes** and captures the event (snora-interaction RFC-121). So `Enter` on a focused
        // Back publishes `Press(Back)`, exactly as clicking it does, and needs nothing here.
        //
        // **Except where the card takes text**: a tier-three-typed confirmation's field *is* its
        // entry (decision 7), as the palette's is, because typing is what the reader must do.
        Overlay::Confirmation { tier, .. } => match tier {
            stikk_model::Tier::ThreeTyped => Some(CARD_FILTER),
            stikk_model::Tier::One | stikk_model::Tier::Two | stikk_model::Tier::Three => None,
        },
        // **And the consent's is its text too** (decision 5): the checkbox is a control reached by
        // Tab, and a focused checkbox would take `Enter` for itself.
        Overlay::SealConsent { .. } => None,
        // **The trust conflict's entry is its text** (RFC 079 Handoff C review, finding 1), and it
        // used to be its Close.
        //
        // The program decided once, for both front ends, that this card takes no `Enter`: it is
        // the security event of two keys under one id (RFC 056 decision 4), and it offers nothing
        // to approve. The terminal keeps that — `screen.key` answers nothing for `Enter` here —
        // but the window gave Close the focus as the card opened, and Snora's `Control` takes
        // `Enter` while focused. So the window closed the card on the one key the program had
        // decided it would not take, and Handoff B's test went on passing because it never
        // reached a focused control. **The window is what a reader gets**, so the window is what
        // was wrong.
        //
        // Nothing is focused when it opens now. `Enter` reaches the program, which does nothing;
        // Escape is the way out; **Close is still a control, reached by Tab**, and pressing it
        // there is as deliberate an act as Escape. This decides nothing for the result cards
        // above, whose entry stays their Close.
        Overlay::TrustConflict { .. } => None,
        // **A text prompt's entry is its field** (decision 7, Handoff C §1): typing is the whole
        // of what the reader is here to do, so focus settles in the field when the card opens and
        // `Enter` submits through the program.
        //
        // **Which is why a letter must not act as a key here** (rule 6): with focus in a field,
        // `v` is a `v` and not *open Verify*. `keys::dispatch` answers `Intent::None` for every
        // letter while a field has focus, and `writing`'s rule 6 run presses one on each of the
        // nine.
        Overlay::CommitMessage { .. }
        | Overlay::UndoMessage { .. }
        | Overlay::RefName { .. }
        | Overlay::ExportPath { .. }
        | Overlay::SavePath { .. }
        | Overlay::TrustPublicKey { .. }
        | Overlay::TrustKeyId { .. }
        | Overlay::BundlePath { .. }
        | Overlay::TagMessage { .. } => Some(CARD_FILTER),
    }
}
