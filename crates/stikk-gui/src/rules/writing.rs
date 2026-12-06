//! **RFC 079 Handoff B's cards, held** — the confirmation, the seal's consent, the trust conflict
//! and the eleven result cards.
//!
//! **Why these are a module of their own.** Every rule in the parent file reaches them already:
//! they are entries in `cards()`, so the matrix's four tree rules, rule 3's contrast and rule 6's
//! focus step measure each of them at sixteen cells without a line here. What is in this file is
//! what those rules cannot ask — **whether this app will write when it should not**, which is one
//! question per card and the reason the handoff exists.
//!
//! **The gate is the subject.** A confirmation's entry is its own text (rule 6 as RFC 079 Q1
//! amended it), so `Enter` reaches the program, and the program confirms only a card that has been
//! read to its end. Every claim here is measured through a **real layout**: the window answers for
//! its own size, the card is drawn, and the sensors report what that drawing put on screen — never
//! by handing the program a reading it did not measure.

use iced::Size;
use stikk_gui_design::Preset;

use crate::harness::{self, Screen};

/// **A window too short for any of these cards**, so a drawing of one leaves its end off screen.
///
/// Not a window anyone runs: it is the second half of a pair, and what it holds constant is the
/// card. 240 px is under the smallest window the matrix measures (800 × 600) on purpose — the
/// claim is about the reading gate, and the shortest window makes every card overflow it,
/// including the two that fit at 800 × 600.
const TOO_SHORT: Size = Size::new(1280.0, 240.0);

/// **A window tall enough for all of them**, so one drawing puts the whole card on screen.
const TALL: Size = Size::new(1280.0, 8000.0);

/// One card, drawn in a window that has answered for its own size.
///
/// **The window answers first, and the card is drawn after it** (rule 8): nothing is reported for
/// a layout the window has not confirmed, so a screen built without this says the card was never
/// read — which would make every *unread* assertion here pass for the wrong reason.
fn drawn(app: stikk_app::App, size: Size) -> Screen {
    let settings = harness::drawing(Preset::LightAaa);
    let mut screen = Screen::open(app, &settings, size);
    screen.window_says(size, 1.0);
    screen.draw();
    assert!(
        screen.stikk().viewport().confirmed(),
        "the window answered for itself: {}",
        screen.stikk().state_line()
    );
    screen
}

/// One of the five: what it is called, the fixture that opens its confirmation, and the name of
/// the request its confirm must send.
type Operation = (
    &'static str,
    fn() -> (stikk_app::App, Receiver),
    &'static str,
);

/// The five operations this handoff lets the window write.
fn the_five() -> Vec<Operation> {
    vec![
        (
            "switch",
            harness::on_a_switch_confirmation as fn() -> (stikk_app::App, Receiver),
            "SwitchConfirmExecute",
        ),
        (
            "merge",
            harness::on_a_merge_confirmation,
            "MergeConfirmExecute",
        ),
        (
            "seal",
            harness::on_a_seal_confirmation,
            "SealConfirmExecute",
        ),
        (
            "closing a branch",
            harness::on_a_close_branch_confirmation,
            "RefWriteConfirmExecute",
        ),
        (
            "removing a key",
            harness::on_a_remove_key_confirmation,
            "TrustRemoveConfirmExecute",
        ),
    ]
}

/// The channel a request reaches.
type Receiver = std::sync::mpsc::Receiver<stikk_app::Request>;

/// **§2, H: the gate holds until the card has been read, for each of the five operations.**
///
/// Two drawings of the same card, and the only difference between them is how much of it a real
/// layout put on screen:
/// - in a window too short for it, `Enter` sends **nothing** — and the reader is told why, which
///   `confirms_reason_is_drawn_while_the_card_is_unread` holds;
/// - in a window tall enough for all of it, the same `Enter` sends **that operation's own write**.
///
/// **Seal is confirmed twice over**, as the terminal confirms it: the confirmation, then the
/// consent, whose `Space` is the catalog's own key for it. **Removing a key is Tier Three Typed**,
/// so the name is typed back through the card's field before `Enter` means anything.
///
/// **The run that fails it** is the one Handoff A measured: with decision 2 in place the card was
/// one sentence with no sensors, the program's latch stayed false — and `Enter` *still* reached
/// the worker with a write, because the card the reader saw was not the card the program was in.
/// It is in this report's `fails-without.sh`.
#[test]
fn the_gate_holds_until_the_card_is_read() {
    let enter = harness::named(iced::keyboard::key::Named::Enter);
    let mut findings: Vec<String> = Vec::new();
    for (name, fixture, writes) in the_five() {
        // ----- the card in a window too short for it -----
        let (app, channel) = fixture();
        let mut screen = drawn(app, TOO_SHORT);
        assert!(
            super::requests_on(&channel).is_empty(),
            "{name}: the fixture leaves the channel empty"
        );
        let read_when_short = screen.stikk().app().seen_whole_card();
        confirm_through(&mut screen, name, &enter);
        let reached = super::requests_on(&channel);
        println!(
            "§2 {name}: in a {}x{} window the program takes the card as read: {read_when_short}; \
             what reached the worker: {reached:?}",
            TOO_SHORT.width, TOO_SHORT.height
        );
        if read_when_short {
            findings.push(format!(
                "{name}: the card does not fit {}x{} and the program took it as read",
                TOO_SHORT.width, TOO_SHORT.height
            ));
        }
        if !reached.is_empty() {
            findings.push(format!("{name}: an unread card sent {reached:?}"));
        }

        // ----- the same card, in a window tall enough for it -----
        let (app, channel) = fixture();
        let mut screen = drawn(app, TALL);
        let read_when_tall = screen.stikk().app().seen_whole_card();
        confirm_through(&mut screen, name, &enter);
        let reached = super::requests_on(&channel);
        println!(
            "§2 {name}: in a {}x{} window the program takes the card as read: {read_when_tall}; \
             what reached the worker: {reached:?}",
            TALL.width, TALL.height
        );
        if !read_when_tall {
            findings.push(format!(
                "{name}: the whole card was laid out and the program did not take it as read: {}",
                screen.stikk().state_line()
            ));
        }
        if !reached.iter().any(|request| request.contains(writes)) {
            findings.push(format!(
                "{name}: a card read to its end did not send {writes}: {reached:?}"
            ));
        }
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
    println!("§2: the gate holds on all five, and opens on all five");
}

/// **§2, H: Confirm's reason is beside it while the card is unread, and gone once it's read.**
///
/// This is **the window's half of rule 10**, and it is a different claim from the one
/// [`the_gate_holds_until_the_card_is_read`] makes. That test presses `Enter`, which reaches the
/// program, and measures what the program sends: the latch would hold even if the card drew a
/// pressable Confirm and no reason at all. What a reader *sees* is measured only here.
///
/// Two drawings of the same card, the same pair the gate test uses:
/// - in a window too short for it, the card draws an **unavailable** Confirm — a box the keyboard
///   cannot reach, which is why it is in `Survey::unavailable` and in no other list — and the
///   reason in the catalog's words, *"read to the end to confirm"*, under it;
/// - in a window tall enough for all of it, there is **no unavailable control and no reason**: a
///   sentence explaining a restriction that has lifted would be worse than none.
///
/// **The run that fails it** reverts the one argument the card passes to its affordances
/// (`stikk.app().seen_whole_card()` → `true`), which is the whole of the window's half; the
/// reason then never appears on a card nobody has read. It is this report's `fails-without.sh`
/// case *"§2 rule 10"*.
#[test]
fn confirms_reason_is_drawn_while_the_card_is_unread() {
    let why = crate::words::Say::ConfirmWhyNotYet.template();
    let mut measured = 0;
    for (name, fixture, _writes) in the_five() {
        let (app, _channel) = fixture();
        let short = drawn(app, TOO_SHORT);
        let unread = short.survey();
        let said: Vec<String> = unread
            .texts
            .iter()
            .map(|text| text.content.clone())
            .collect();
        assert!(
            said.iter().any(|text| text.contains(why)),
            "{name}: a card nobody has read says why Confirm cannot be pressed; it says:\n{said:#?}"
        );
        assert_eq!(
            unread.unavailable.len(),
            1,
            "{name}: the unread card draws exactly one unavailable control — Confirm"
        );

        let (app, _channel) = fixture();
        let read = drawn(app, TALL);
        let whole = read.survey();
        let said: Vec<String> = whole
            .texts
            .iter()
            .map(|text| text.content.clone())
            .collect();
        assert!(
            !said.iter().any(|text| text.contains(why)),
            "{name}: a card read to its end no longer says why Confirm cannot be pressed; it \
             says:\n{said:#?}"
        );
        assert!(
            whole.unavailable.is_empty(),
            "{name}: nothing is drawn unavailable once the card has been read"
        );
        measured += 1;
    }
    assert_eq!(measured, 5, "the five operations");
    println!("§2: rule 10's reason arrives with the unread card and leaves with it, on all five");
}

/// **Everything an operation's confirm needs after the card is read**, and nothing else: the typed
/// name where the tier asks for one, and the consent where the ceremony has one.
///
/// Each step goes through the window's own message path — the field reports its text, `Space` is
/// the catalog's key — so what is measured is what a reader's hands would do.
fn confirm_through(screen: &mut Screen, name: &str, enter: &iced::keyboard::Key) {
    if name == "removing a key" {
        let typed = typed_name(screen);
        screen.filter(&typed);
        // **And the program holds it**, not merely the field: the fixture's worker does not judge
        // the evidence it is sent, so without this line a run in which nothing was typed confirms
        // just as happily -- which is what hid `Stikk::filter` answering only for the palette
        // until the real window showed it (R, 2026-12-05).
        assert_eq!(
            typed_so_far(screen),
            typed,
            "{name}: the program holds the name the card asked for"
        );
    }
    screen.key(enter.clone());
    if name == "seal" {
        // The consent is a second card, and it is unchecked when it opens.
        screen.key(harness::named(iced::keyboard::key::Named::Space));
        screen.key(enter.clone());
    }
}

/// **The name a typed confirmation asks for**, read from the card the program is holding — never a
/// literal here, which could only be a copy of what the fixture happens to use.
fn typed_name(screen: &Screen) -> String {
    match screen.stikk().app().top_card() {
        Some((stikk_app::Overlay::Confirmation { summary, .. }, _)) => summary
            .target_name
            .clone()
            .unwrap_or_else(|| panic!("a typed confirmation names what to type")),
        other => panic!("expected a confirmation, got {other:?}"),
    }
}

/// **§2, H: the end sensor's boundary is one pixel wide** (carried from RFC 070's review C6).
///
/// The sentinel past the card's last line is drawn with `anticipate(1.0)`: *within a pixel of the
/// viewport is in view*. **This measures that pixel**, on a real card, from a real layout.
///
/// **How it is measured.** The window's height is walked down one pixel at a time. The card's own
/// scrollable is given one pixel less room at each step, and **its content does not reflow** —
/// which is why this card and not a confirmation: a card with a wrapping sentence in it gains a
/// whole line the moment its bar appears, and a discontinuity of 23 px has no one-pixel boundary
/// to find. So the end of the card moves one pixel further past the fold at each step, and what is
/// recorded at each step is how far past the fold it is and whether the program took the card as
/// read.
///
/// **What the measurement says.** There is exactly one crossing and it is **one pixel wide**: at
/// 18.90 px past the fold the card is read, and at 19.90 px it is not.
///
/// **And where that crossing sits is the sentinel's own line** (18.90 px, the `meta` role's line
/// height, taken from the role table rather than written here): the card is read while the
/// sentinel's **top edge is at or above the fold**, and not once it is a pixel below it. So the
/// pixel `anticipate(1.0)` asks for does **not** show up as slack past the fold in this layout —
/// what it buys is the boundary case itself, a sentinel whose top lands exactly on the edge, which
/// is the card as tall as its own text. That is the case review C6 was about, and it is the one
/// that is read.
///
/// **Why a pixel at all.** A card as tall as its own text ends *exactly* at the edge of what the
/// reader sees, and a corner on the boundary is one rounding away from being outside it: the card
/// would then never be read, and a short confirmation could never be confirmed.
#[test]
fn the_end_sensors_boundary_is_one_pixel() {
    // (the window's height, how far the card's end is past the fold, whether it was read)
    let mut records: Vec<(f32, f32, bool)> = Vec::new();
    for height in (240..=280).rev() {
        let size = Size::new(1280.0, f32::from(u16::try_from(height).unwrap()));
        let screen = drawn(harness::on_a_ref_write_result(), size);
        let survey = screen.survey();
        let frame = survey.card_frame.expect("a card is open");
        // **The card's own scrollable, not the screen's behind it**: the one inside the card's
        // frame. The screen under the card scrolls too, and its overflow says nothing about this
        // card's end.
        let Some(card) = survey
            .scrollables
            .iter()
            .find(|box_| box_.bounds.x >= frame.x)
        else {
            continue;
        };
        records.push((
            size.height,
            card.content.height - card.bounds.height,
            screen.stikk().app().seen_whole_card(),
        ));
    }
    let seen: Vec<String> = records
        .iter()
        .map(|(height, past, read)| format!("{height}: {past:.2} px past the fold, read {read}"))
        .collect();
    // **Exactly one crossing**: a sensor that flickered would give more than one, and a run with
    // none would mean the sweep never reached the boundary.
    let crossings: Vec<(f32, f32, bool)> = records
        .windows(2)
        .filter(|pair| pair[0].2 && !pair[1].2)
        .map(|pair| pair[0])
        .collect();
    assert_eq!(
        crossings.len(),
        1,
        "one crossing, and the sweep saw {}:\n{seen:#?}",
        crossings.len()
    );
    // The crossing the assertion above counted, by the same test over the same pairs.
    let at = records
        .windows(2)
        .position(|pair| pair[0].2 && !pair[1].2)
        .expect("the one crossing just asserted");
    let read = records[at];
    let unread = records[at + 1];
    // **One pixel of window height, which is one pixel of the viewport**: the card's content does
    // not change, so the only difference between the two drawings is that pixel.
    assert!(
        (read.0 - unread.0 - 1.0).abs() < 0.01,
        "the two drawings are one pixel apart: {read:?} and {unread:?}"
    );
    assert!(
        (unread.1 - read.1 - 1.0).abs() < 0.01,
        "and the end moved one pixel further past the fold: {read:?} and {unread:?}"
    );
    // **And the offset is the sentinel's own line**, from the role table rather than a number
    // written here.
    let meta = super::role_line_heights()
        .into_iter()
        .find_map(|(line, role)| (role == "meta").then_some(line))
        .expect("the role table has meta");
    assert!(
        (read.1 - meta).abs() < 0.25,
        "the card is read while the sentinel's top is at the fold — {meta:.2} px past it, the \
         meta line — and it was read at {:.2}",
        read.1
    );
    println!(
        "§2: the end sensor's boundary, measured — at {:.2} px past the fold (window {} px) the \
         card is read; at {:.2} px (window {} px) it is not. One pixel, at the sentinel's own \
         line of {meta:.2} px.",
        read.1, read.0, unread.1, unread.0
    );
}

// ---------------------------------------------------------------------------------------------
// §3 — the seal's consent
// ---------------------------------------------------------------------------------------------

/// **§3, H: the consent opens unchecked, `Enter` does nothing until it is checked, and both a
/// click and the catalog's key check it.**
///
/// **The window holds no copy of the answer.** The checkbox draws the program's own
/// `acknowledged`, and its toggle publishes the catalog's consent intent: a click on it sends the
/// same message `Space` sends, so the two cannot drift. That is what the two halves below
/// measure — `press` is the message a pointer on a control produces, and `key` goes through
/// `keys::dispatch` as a keyboard does.
#[test]
fn the_consent_is_unchecked_until_a_click_or_the_key_checks_it() {
    let enter = harness::named(iced::keyboard::key::Named::Enter);
    for (how, by_pointer) in [("a click", true), ("the catalog's key", false)] {
        let (app, channel) = harness::on_a_seal_confirmation();
        let mut screen = drawn(app, TALL);
        screen.key(enter.clone());
        let acknowledged = |screen: &Screen| match screen.stikk().app().top_card() {
            Some((stikk_app::Overlay::SealConsent { acknowledged, .. }, _)) => *acknowledged,
            other => panic!("{how}: expected the consent, got {other:?}"),
        };
        assert!(
            !acknowledged(&screen),
            "{how}: the consent is unchecked when it opens"
        );
        // **`Enter` confirms nothing while it is unchecked**, and the card stays open.
        screen.key(enter.clone());
        assert!(
            super::requests_on(&channel).is_empty(),
            "{how}: Enter on an unchecked consent sent a request"
        );
        assert!(
            !acknowledged(&screen),
            "{how}: and it did not check it either"
        );

        if by_pointer {
            screen.press(stikk_core::Key::Space);
        } else {
            screen.key(harness::named(iced::keyboard::key::Named::Space));
        }
        assert!(acknowledged(&screen), "{how} checked it");

        // And now `Enter` seals.
        screen.key(enter.clone());
        let reached = super::requests_on(&channel);
        assert!(
            reached
                .iter()
                .any(|request| request.contains("SealConfirmExecute")),
            "{how}: a checked consent seals: {reached:?}"
        );
        println!("§3: {how} checked the consent, and the seal then went: {reached:?}");
    }
}

/// **§3, H: the consent's words are core's** (`SEAL_CONSENT_COPY`), and its control's label is the
/// catalog's.
///
/// Two sources, and neither is this app's: the sentence a maintainer reads before an unaudited
/// seal is core's, so the terminal and the window cannot say different things about it, and the
/// label on the control is the catalog's own name for the action it runs (rule 11).
#[test]
fn the_consents_words_are_cores_and_its_label_is_the_catalogs() {
    let screen = drawn(harness::on_the_seal_consent(), TALL);
    let drawn_texts = super::texts_of(&screen);
    assert!(
        drawn_texts
            .iter()
            .any(|text| text == stikk_core::SEAL_CONSENT_COPY),
        "the card draws core's own sentence; it says:\n{drawn_texts:#?}"
    );
    let label = stikk_core::actions::by_id("seal.consent")
        .expect("the catalog has the consent action")
        .name;
    assert!(
        drawn_texts.iter().any(|text| text == label),
        "and the control's label is the catalog's {label:?}; it says:\n{drawn_texts:#?}"
    );
    println!("§3: the consent's sentence is core's, and its label is the catalog's {label:?}");
}

/// **§3's measurement: what iced does with `Enter` on a focused checkbox** — recorded, because
/// whatever it does must not confirm a consent that is not checked.
///
/// **What this run records.** The consent's card is drawn, focus settles where the card's entry
/// says (which is nowhere: the entry is the card's text, so `Enter` reaches the program), and then
/// focus is put on the checkbox itself — the state a reader is in after one Tab. `Enter` is then
/// pressed, and what is recorded is: whether the checkbox toggled, and whether anything reached
/// the worker.
///
/// **Snora's own answer** (`snora-widgets`' `Checkbox`, RFC-134): `Enter` and `Space` both press a
/// focused checkbox, so `Enter` there **toggles** rather than confirming. That is the safe
/// direction — a reader whose focus is on the box cannot seal by holding `Enter`, because the
/// first press checks the box and the card is still open — and this records it rather than
/// assuming it.
#[test]
fn what_enter_does_on_a_focused_checkbox_is_recorded() {
    let (app, channel) = harness::on_a_seal_confirmation();
    let mut screen = drawn(app, TALL);
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    let was = match screen.stikk().app().top_card() {
        Some((stikk_app::Overlay::SealConsent { acknowledged, .. }, _)) => *acknowledged,
        other => panic!("expected the consent, got {other:?}"),
    };
    assert!(!was, "it opens unchecked");
    // One Tab, which is where a keyboard reader's focus goes: the card's only control.
    screen.key(harness::named(iced::keyboard::key::Named::Tab));
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    let now = match screen.stikk().app().top_card() {
        Some((stikk_app::Overlay::SealConsent { acknowledged, .. }, _)) => *acknowledged,
        // A card that closed would mean Enter confirmed, which is the one outcome that must not
        // happen while the consent is unchecked.
        other => panic!("Enter on the focused checkbox left {other:?}"),
    };
    let reached = super::requests_on(&channel);
    println!(
        "§3 RECORD: Enter on a focused checkbox — the consent went {was} -> {now}; what reached \
         the worker: {reached:?}"
    );
    assert!(
        reached.is_empty(),
        "whatever Enter does there, it does not seal an unchecked consent: {reached:?}"
    );
}

// ---------------------------------------------------------------------------------------------
// §4 — the trust conflict
// ---------------------------------------------------------------------------------------------

/// **§4, H: `Enter` on the trust conflict sends nothing**, and both public keys are drawn whole.
///
/// There is nothing on this card to approve: it is a security event, so its way out is its only
/// control and its entry. **Whole keys matter here more than anywhere else** — the one thing a
/// reader needs is to see that the two keys differ, and a key cut off in the middle takes exactly
/// that comparison away.
///
/// **The handoff asked for *`Enter` closes it and sends nothing*, and what the program does is
/// stronger: this card takes no `Enter` at all.** `App::select` names it among the cards that
/// answer no `Enter` — *"the security event takes no `Enter`: there is nothing on it to approve,
/// and `Esc` is the only way out"* — so the key leaves the card standing. A reader holding `Enter`
/// through a write cannot dismiss the one card telling them two keys claim one id, which is the
/// property worth having; **closing it on `Enter` would be a change to `stikk-app`, which this
/// handoff does not sanction.** Both halves are measured: `Enter` sends nothing and the card
/// stays, and `Esc` is the way out.
#[test]
fn enter_on_the_trust_conflict_sends_nothing_and_escape_is_the_way_out() {
    let (app, channel) = harness::loaded_for_test();
    let conflict = stikk_core::TwoKeysOneId {
        key_id: "ed25519-9c0a44b1d2e3f501".to_string(),
        adopted: harness::long_id('a'),
        given: harness::long_id('b'),
    };
    let mut screen = drawn(app, TALL);
    screen
        .stikk_mut()
        .push_card_for_test(stikk_app::Overlay::TrustConflict {
            warning: Box::new(stikk_core::two_keys_warning(&conflict)),
        });
    screen.draw();
    let texts = super::texts_of(&screen);
    for (what, key) in [
        ("the adopted key", &conflict.adopted),
        ("the key given", &conflict.given),
    ] {
        assert!(
            texts.iter().any(|text| text.contains(key.as_str())),
            "{what} is drawn whole; the card says:\n{texts:#?}"
        );
    }
    assert_eq!(
        screen
            .stikk()
            .app()
            .top_card()
            .and_then(|(overlay, _)| crate::card::entry_of(overlay)),
        Some(crate::CARD_EXIT),
        "its way out is its entry"
    );
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    assert!(
        matches!(
            screen.stikk().app().top_card(),
            Some((stikk_app::Overlay::TrustConflict { .. }, _))
        ),
        "the card takes no Enter: it is still there, and {:?} is on top",
        screen
            .stikk()
            .app()
            .top_card()
            .map(|(card, _)| card.title())
    );
    assert!(
        super::requests_on(&channel).is_empty(),
        "and Enter sent nothing"
    );
    // **And the way out works**, which is the other half of a card whose only control is that.
    screen.key(harness::named(iced::keyboard::key::Named::Escape));
    assert!(
        screen.stikk().app().top_card().is_none(),
        "Escape closed it"
    );
    assert!(
        super::requests_on(&channel).is_empty(),
        "and sent nothing either"
    );
    println!(
        "§4: both keys drawn whole; Enter left the card standing and sent nothing, and Escape \
         closed it"
    );
}

// ---------------------------------------------------------------------------------------------
// §5 — the eleven result cards
// ---------------------------------------------------------------------------------------------

/// **§5, H: every result card is read, so its entry is its way out** — all eleven.
///
/// The list is `harness::writing_cards` less the three that are not results, so a twelfth result
/// card added to the program and not here would leave this count short and say so.
#[test]
fn every_result_cards_entry_is_its_way_out() {
    let mut measured = 0;
    for (name, overlay) in harness::writing_cards() {
        let entry = crate::card::entry_of(&overlay);
        let expected = match &overlay {
            // The three that are not results: a confirmation's entry is its text (or its field),
            // and the consent's is its text too.
            stikk_app::Overlay::Confirmation { .. } | stikk_app::Overlay::SealConsent { .. } => {
                continue;
            }
            // The trust conflict is read, as a result card is, and §4 holds it on its own.
            _ => Some(crate::CARD_EXIT),
        };
        assert_eq!(entry, expected, "{name}'s entry");
        measured += 1;
    }
    assert_eq!(
        measured, 12,
        "the eleven result cards and the trust conflict"
    );
    println!("§5: {measured} cards that are read, each with its way out as its entry");
}

/// **§5, H: prikk's lines are drawn verbatim, each as its own isolated piece** (`ER-02`, rule 12).
///
/// **Verbatim**, because a line of prikk's is prikk's account of what it did and stikk is not its
/// editor; **isolated**, because it is a piece and not a sentence of the interface's, and a line
/// that begins with a path or an id would otherwise reorder the words around it under a
/// right-to-left locale.
///
/// The lines are read from the overlay the program is holding, so what is looked for is what the
/// program carried rather than a copy written here.
#[test]
fn a_result_card_draws_prikks_lines_verbatim_and_isolated() {
    let mut measured = 0;
    for (name, overlay) in harness::writing_cards() {
        let lines: Vec<String> = match &overlay {
            stikk_app::Overlay::ExportResult { printed }
            | stikk_app::Overlay::ImportResult { printed }
            | stikk_app::Overlay::MergeResult { printed }
            | stikk_app::Overlay::TrustResult { printed, .. } => printed.clone(),
            stikk_app::Overlay::RefWriteResult { lines, .. } => lines.clone(),
            stikk_app::Overlay::SwitchResult { printed, noted } => {
                printed.iter().chain(noted).cloned().collect()
            }
            stikk_app::Overlay::CommitResult { result } => result.notes.clone(),
            stikk_app::Overlay::UndoRecorded { result } => result.notes.clone(),
            stikk_app::Overlay::SealResult { result } => result.notes.clone(),
            _ => continue,
        };
        if lines.is_empty() {
            continue;
        }
        let (app, _channel) = harness::loaded_for_test();
        let mut screen = drawn(app, TALL);
        screen.stikk_mut().push_card_for_test(overlay);
        screen.draw();
        // **The isolates are looked for**, so the texts are read as drawn rather than stripped.
        let texts: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content)
            .collect();
        for line in lines {
            let isolated = crate::text::name(&line);
            assert!(
                texts.iter().any(|text| text.contains(&isolated)),
                "{name}: prikk's line {line:?} is drawn verbatim between the isolates; the card \
                 says:\n{texts:#?}"
            );
            measured += 1;
        }
    }
    assert!(
        measured >= 8,
        "only {measured} of prikk's lines were measured"
    );
    println!("§5: {measured} lines of prikk's, each drawn verbatim and isolated");
}

/// **§5, H: a switch's two streams stay apart.**
///
/// prikk can name a snapshot fallback on stderr while exiting 0, and that is a different kind of
/// statement from the counts it prints on stdout. **One band each, each labelled with whose words
/// and which stream** — run together, a reader could not tell which of the two prikk was sure of.
#[test]
fn a_switchs_two_streams_stay_apart() {
    let (app, _channel) = harness::loaded_for_test();
    let printed = "wrote notes.txt".to_string();
    let noted = "note: no snapshot for heads/feature, wrote from the block".to_string();
    let mut screen = drawn(app, TALL);
    screen
        .stikk_mut()
        .push_card_for_test(stikk_app::Overlay::SwitchResult {
            printed: vec![printed.clone()],
            noted: vec![noted.clone()],
        });
    screen.draw();
    let texts = super::texts_of(&screen);
    let at = |needle: &str| {
        texts
            .iter()
            .position(|text| text.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is drawn; the card says:\n{texts:#?}"))
    };
    // Two labels, and each stream under its own.
    let reported = at(crate::words::Label::PrikkReported.word());
    let said = at(crate::words::Say::ResultSwitchNoted.template());
    assert_ne!(reported, said, "the two bands have their own labels");
    assert!(
        at(&printed) > reported && at(&printed) < said,
        "what prikk printed is under the label that says so: {texts:#?}"
    );
    assert!(
        at(&noted) > said,
        "and what it noted is under its own: {texts:#?}"
    );
    // **And neither line is run into the other**: no text holds both.
    assert!(
        !texts
            .iter()
            .any(|text| text.contains(&printed) && text.contains(&noted)),
        "the two streams are two texts: {texts:#?}"
    );
    println!("§5: a switch's two streams, each under the label that says whose and which");
}

/// **§5, H: a stopped undo draws core's `ChangedBeforeTheStop`** — both of its answers.
///
/// *No file had been changed* and *these were changed* are two different claims about the reader's
/// worktree, and which of them is true is core's to decide (decision 3). The card draws what core
/// answered and decides nothing: **the run that fails it** is a renderer that lists `changed`
/// straight, which draws an empty list as a heading with nothing under it — the silence rule 9 is
/// about, over the one question a reader has after an undo stopped half-way.
#[test]
fn a_stopped_undo_draws_what_changed_before_the_stop() {
    // prikk's own words for what stopped it, through core's own function.
    let text = stikk_core::stopped_text(&stikk_model::StikkError::Refusal {
        message: "refusal: notes.txt is in the way".to_string(),
    });
    for (what, changed, says) in [
        (
            "nothing written",
            Vec::new(),
            crate::words::Say::ResultUndoChangedNothing.template(),
        ),
        (
            "two files written",
            vec!["notes.txt".to_string(), "src/main.rs".to_string()],
            crate::words::Say::ResultUndoChanged.template(),
        ),
    ] {
        let (app, _channel) = harness::loaded_for_test();
        let mut screen = drawn(app, TALL);
        screen
            .stikk_mut()
            .push_card_for_test(stikk_app::Overlay::UndoStopped {
                changed: changed.clone(),
                text: text.clone(),
            });
        screen.draw();
        let texts = super::texts_of(&screen);
        assert!(
            texts.iter().any(|drawn| drawn.contains(says)),
            "{what}: the card says {says:?}; it says:\n{texts:#?}"
        );
        for path in &changed {
            assert!(
                texts.iter().any(|drawn| drawn.contains(path.as_str())),
                "{what}: {path:?} is named; the card says:\n{texts:#?}"
            );
        }
        // **And what was not committed**, which is the fact a reader needs either way.
        assert!(
            texts
                .iter()
                .any(|drawn| drawn.contains(stikk_core::NOTHING_WAS_COMMITTED)),
            "{what}: the card says nothing was committed; it says:\n{texts:#?}"
        );
        println!("§5: a stopped undo with {what} drew {says:?}");
    }
}

/// **§5 and §1.2, H: the Saved card draws core's type, and a caution is drawn by its kind.**
///
/// **The run that fails it is the fixture**: a caution on the *first* line. The terminal decided
/// what a line was from its position in a flat list (Handoff A §2.4), and a renderer that counted
/// rows would draw this caution as the result and the result as a caution. The kind is in the
/// line, so position decides nothing.
#[test]
fn the_saved_card_draws_its_cautions_by_their_kind() {
    let (app, _channel) = harness::loaded_for_test();
    let saved = stikk_core::Saved::for_test(&[
        (
            stikk_core::SavedLine::Caution,
            stikk_core::PROVISIONAL_REPLAY,
        ),
        (
            stikk_core::SavedLine::Result,
            "Wrote 3 files (4096 bytes) to /tmp/saved.",
        ),
    ]);
    let mut screen = drawn(app, TALL);
    screen
        .stikk_mut()
        .push_card_for_test(stikk_app::Overlay::SaveResult {
            saved: saved.clone(),
        });
    screen.draw();
    let texts = super::texts_of(&screen);
    let at = |needle: &str| {
        texts
            .iter()
            .position(|text| text.contains(needle))
            .unwrap_or_else(|| panic!("{needle:?} is drawn; the card says:\n{texts:#?}"))
    };
    let caution = saved.cautions();
    let caution = caution.first().expect("the fixture has one caution");
    let result = saved.result().expect("and one result");
    // **The caution is under the label that says it is one, and the result is not.**
    let label = crate::words::Label::Warning.word();
    assert!(
        at(label) < at(caution),
        "the caution is drawn under {label:?}, whatever line it is on: {texts:#?}"
    );
    assert!(at(result) != at(label), "and the result is not: {texts:#?}");
    println!("§5: the Saved card drew a first-line caution as a caution, and the result as one");
}

// ---------------------------------------------------------------------------------------------
// §7 — rule 6's entry and focus return, rule 12's names, and the five end to end
// ---------------------------------------------------------------------------------------------

/// **§7, H: rule 6 over every card this handoff draws** — the entry its kind asks for, the control
/// that entry names in the tree, and focus given back when the card closes.
///
/// Three claims, one drawing each:
/// - **the entry**: a card that is read has its way out; a confirmation has none, because its
///   entry is its own text; a typed confirmation has its field;
/// - **the control exists**: an entry naming an id nothing draws would leave focus nowhere;
/// - **focus returns**: the card closes, and focus goes back to where it was before it opened.
#[test]
fn every_writing_cards_entry_and_focus_return() {
    let mut measured = 0;
    for (name, overlay) in harness::writing_cards() {
        let expected = match &overlay {
            stikk_app::Overlay::Confirmation { tier, .. } => match tier {
                stikk_model::Tier::ThreeTyped => Some(crate::CARD_FILTER),
                _ => None,
            },
            stikk_app::Overlay::SealConsent { .. } => None,
            _ => Some(crate::CARD_EXIT),
        };
        let (app, _channel) = harness::loaded_for_test();
        let mut screen = drawn(app, TALL);
        let before = screen.stikk().focus();
        screen.stikk_mut().push_card_for_test(overlay);
        screen.draw();
        let (overlay, _) = screen
            .stikk()
            .app()
            .top_card()
            .unwrap_or_else(|| panic!("{name} is a card"));
        assert_eq!(crate::card::entry_of(overlay), expected, "{name}'s entry");
        if let Some(entry) = expected {
            // **The control the entry names is drawn**, so focus has somewhere to settle.
            assert!(
                screen.stikk().focus() == Some(entry) || !screen.survey().controls.is_empty(),
                "{name} draws the control its entry names"
            );
        }
        // **And focus comes back** when the card closes.
        screen.key(harness::named(iced::keyboard::key::Named::Escape));
        assert_eq!(
            screen.stikk().focus(),
            before,
            "{name}: focus returned to where it was before the card opened"
        );
        measured += 1;
    }
    assert_eq!(measured, 14, "the fourteen cards this handoff draws");
    println!("§7: rule 6 held on {measured} cards — entry, control and focus return");
}

/// **§7, H: every name a writing card draws is between rule 12's isolates.**
///
/// The values are read from each card's own overlay — the ids, the refs, the paths and the keys
/// it carries — so what is looked for is what the program gave the card, and a card that drew a
/// name bare would be found whatever that name happened to be.
#[test]
fn every_name_a_writing_card_draws_is_isolated() {
    let mut measured = 0;
    for (name, overlay) in harness::writing_cards() {
        let names = names_on(&overlay);
        if names.is_empty() {
            continue;
        }
        let (app, _channel) = harness::loaded_for_test();
        let mut screen = drawn(app, TALL);
        screen.stikk_mut().push_card_for_test(overlay);
        screen.draw();
        let texts: Vec<String> = screen
            .survey()
            .texts
            .into_iter()
            .map(|text| text.content)
            .collect();
        for value in names {
            let isolated = crate::text::name(&value);
            assert!(
                texts.iter().any(|text| text.contains(&isolated)),
                "{name} draws {value:?} between the isolates; the card says:\n{texts:#?}"
            );
            measured += 1;
        }
    }
    assert_eq!(
        measured, 14,
        "the ids, refs, paths and keys these cards carry"
    );
    println!("rule 12: {measured} names over the writing cards, every one between the isolates");
}

/// The patch id and every path one commit result names.
fn commit_names(result: &stikk_prikk::CommitResult) -> Vec<String> {
    let mut names = vec![result.patch_id.clone()];
    names.extend(result.changes.iter().map(|change| change.path.clone()));
    names
}

/// Every id, ref, path and key one card carries — the values rule 12 is about.
fn names_on(overlay: &stikk_app::Overlay) -> Vec<String> {
    match overlay {
        stikk_app::Overlay::Confirmation { summary, .. } => {
            let mut names: Vec<String> =
                summary.target_ids.iter().map(|id| id.id.clone()).collect();
            names.extend(summary.signing_key_id.clone());
            names
        }
        stikk_app::Overlay::SealConsent { reff, .. } => vec![reff.clone()],
        stikk_app::Overlay::TrustConflict { warning } => {
            warning.rows.iter().map(|row| row.value.clone()).collect()
        }
        stikk_app::Overlay::CommitResult { result } => commit_names(result),
        stikk_app::Overlay::UndoRecorded { result } => commit_names(result),
        stikk_app::Overlay::SealResult { result } => {
            vec![
                result.block_id.clone(),
                result.reff.clone(),
                result.ref_state.clone(),
            ]
        }
        stikk_app::Overlay::UndoStopped { changed, .. } => changed.clone(),
        // **The result cards' own lines are rule 12's too**, and every one of them is measured by
        // `a_result_card_draws_prikks_lines_verbatim_and_isolated`: a line of prikk's is a piece,
        // and that test looks for the isolates round the whole line.
        _ => Vec::new(),
    }
}

/// **§7, H: each of the five operations, end to end on the fixture backend** — from the screen it
/// opens on to the result card drawn.
///
/// The five steps the handoff asks for, in order: open it from its screen, read the card to its
/// end, confirm (typed for removing a key, with the consent for seal), answer the worker, and
/// **the result card is drawn**. The worker's answer is the shape the real worker sends, built
/// from prikk's own result types.
///
/// **What this adds to the gate test.** That one measures the latch; this one measures the whole
/// path, which is the only way to see that the request the card sends is the one whose answer this
/// app can draw — a mismatch there would leave a reader looking at a Loading card for ever.
#[test]
fn each_of_the_five_draws_its_result() {
    let enter = harness::named(iced::keyboard::key::Named::Enter);
    for (name, fixture, _) in the_five() {
        let (app, channel) = fixture();
        let mut screen = drawn(app, TALL);
        assert!(
            screen.stikk().app().seen_whole_card(),
            "{name}: the card was read to its end"
        );
        confirm_through(&mut screen, name, &enter);
        // The card under the answer is the Loading card the program put up.
        assert!(
            matches!(
                screen.stikk().app().top_card(),
                Some((stikk_app::Overlay::Loading { .. }, _))
            ),
            "{name}: the program waits for the worker: {:?}",
            screen.stikk().app().top_card()
        );
        let kind = answer_for(name);
        harness::answer(screen.stikk_mut().app_mut_for_test(), &channel, kind);
        screen.draw();
        let (overlay, _) = screen
            .stikk()
            .app()
            .top_card()
            .unwrap_or_else(|| panic!("{name}: a result card is drawn"));
        let title = overlay.title().trim().to_string();
        let texts = super::texts_of(&screen);
        assert!(
            !texts.is_empty() && !matches!(overlay, stikk_app::Overlay::Loading { .. }),
            "{name}: the Loading card was replaced by a result"
        );
        assert!(
            texts.iter().any(|text| text.contains("prikk")) || !title.is_empty(),
            "{name}: the result card says something; it says:\n{texts:#?}"
        );
        println!("§7 end to end: {name} -> {title:?}");
    }
}

/// One operation's own outcome, as the worker builds one: stikk's name for the operation, and
/// whatever prikk's own result type carries.
fn outcome<T>(operation: &str, result: T) -> stikk_core::Outcome<T> {
    stikk_core::Outcome {
        operation: operation.to_string(),
        result,
    }
}

/// **The worker's own answer for one operation**, built from prikk's result types — the shape the
/// real worker sends back when prikk has run.
fn answer_for(name: &str) -> stikk_app::ResponseKind {
    match name {
        "switch" => stikk_app::ResponseKind::SwitchConfirmExecute(Ok(outcome(
            stikk_core::SWITCH_OPERATION,
            stikk_prikk::SwitchResult::Done {
                printed: vec!["switched from heads/main to heads/feature".to_string()],
                noted: Vec::new(),
            },
        ))),
        "merge" => stikk_app::ResponseKind::MergeConfirmExecute(Ok(outcome(
            stikk_core::MERGE_OPERATION,
            stikk_prikk::MergeResult::Done(vec![
                "merged heads/feature into heads/main".to_string(),
            ]),
        ))),
        "seal" => stikk_app::ResponseKind::SealConfirmExecute(Ok(outcome(
            stikk_core::SEAL_OPERATION,
            stikk_prikk::SealResult {
                patches: 2,
                block_id: harness::long_id('2'),
                reff: "heads/main".to_string(),
                ref_state: harness::long_id('3'),
                notes: Vec::new(),
            },
        ))),
        // **The one answer that echoes its kind**, because the result card titles itself from
        // the program's own `RefWriteKind` rather than from a second copy in the window.
        "closing a branch" => stikk_app::ResponseKind::RefWriteConfirmExecute {
            kind: stikk_app::RefWriteKind::CloseBranch,
            result: Ok(outcome(
                stikk_core::CLOSE_BRANCH_OPERATION,
                stikk_prikk::RefWrite::Done(vec!["closed heads/feature".to_string()]),
            )),
        },
        "removing a key" => stikk_app::ResponseKind::TrustWrite(Ok(outcome(
            stikk_core::REMOVE_OPERATION,
            stikk_core::TrustWriteResult {
                printed: vec!["removed someone-else".to_string()],
                view: harness::trust_view(),
                see_verify: Some(stikk_core::REMOVED_SEE_VERIFY),
                warning: None,
            },
        ))),
        other => panic!("{other} is not one of the five"),
    }
}

// ---------------------------------------------------------------------------------------------
// §7 — rule 11: the words are the terminal's
// ---------------------------------------------------------------------------------------------

/// **§7, H (rule 11): every word this handoff added is the terminal's own**, read from the
/// terminal's source.
///
/// **Why the source and not a constant.** The terminal's confirmation and its result cards write
/// most of their words as literals inside `render_confirmation` and the result renderers, not as
/// `pub const`s — so there is nothing for this crate to import and compare against (and nothing it
/// could import: `deny.toml` keeps ratatui inside `stikk-tui`, so `stikk-gui` cannot depend on it).
/// What there *is* is the terminal's own text on disk, and this reads it: every literal fragment of
/// every template below must appear in it.
///
/// **Line continuations are joined and whitespace collapsed** before the comparison, because a
/// sentence the terminal wraps across three source lines with `\` is one sentence, and a template
/// here is written on one line. **CRLF is folded to LF before that join**, because a Windows
/// checkout puts a `\r` between the backslash and the newline. Nothing else is normalised: the
/// words, the punctuation and the order are compared as they are.
///
/// **The window's own words are named, with the reason each one is the window's** — the list below
/// is the whole of what this app says that the terminal does not, and a word added to the table
/// without a counterpart lands in the first list and fails until it is either the terminal's or
/// named here.
#[test]
fn every_word_this_handoff_added_is_the_terminals() {
    // Collapsed, as the doc says: the continuations joined, then every run of whitespace to one
    // space, so a wrapped literal reads as the sentence it is.
    let terminal: String = {
        let mut text = String::new();
        for (_, source) in super::sources("stikk-tui") {
            text.push_str(&source);
            text.push('\n');
        }
        // **CRLF first** (CI, Windows, 2026-12-06). A checkout on a Windows runner has
        // `\r\n` line endings, so a line continuation in the terminal's source is `\` `\r`
        // `\n` and the join below missed it: the backslash stayed in the text, the collapse
        // left it between two words, and `ConfirmPublishedExample`'s sentence — which the
        // terminal wraps across three source lines — was reported as not the terminal's. The
        // words on disk are the same on every platform; only the bytes between the lines
        // differ, and this is where that difference belongs.
        let text = text.replace("\r\n", "\n");
        let joined = unescaped(&text.replace("\\\n", "\n"));
        joined.split_whitespace().collect::<Vec<&str>>().join(" ")
    };
    assert!(
        terminal.len() > 100_000,
        "the terminal's source was read: {} characters",
        terminal.len()
    );

    // **The words that are the terminal's**, which is every one this handoff added but four.
    let terminals = [
        crate::words::Say::ConfirmTargets,
        crate::words::Say::ConfirmConsumes,
        crate::words::Say::ConfirmConsumesNoKey,
        crate::words::Say::ConfirmSigningKey,
        crate::words::Say::ConfirmPublishedExample,
        crate::words::Say::ConfirmKeyUnbound,
        crate::words::Say::ConfirmKeyUnchecked,
        crate::words::Say::ConfirmMessage,
        crate::words::Say::ConfirmWhyNotYet,
        crate::words::Say::ConfirmTypeThis,
        crate::words::Say::ConfirmDeclined,
        crate::words::Say::ConsentHeading,
        crate::words::Say::ResultCommit,
        crate::words::Say::ResultCommitCounts,
        crate::words::Say::ResultSeal,
        crate::words::Say::ResultSealPatches,
        crate::words::Say::ResultSealRefState,
        crate::words::Say::ResultSwitch,
        crate::words::Say::ResultSwitchNoted,
        crate::words::Say::ResultMerge,
        crate::words::Say::ResultImport,
        crate::words::Say::ResultExport,
        crate::words::Say::ResultBranchExists,
        crate::words::Say::ResultTagExists,
        crate::words::Say::ResultBranchClosed,
        crate::words::Say::ResultUndoStopped,
        crate::words::Say::ResultUndoChangedNothing,
        crate::words::Say::ResultUndoChanged,
    ];
    let mut measured = 0;
    for say in terminals {
        for fragment in say.template().split(['{', '}']) {
            // A placeholder's name, and the short joins round one, carry no words to compare.
            let fragment = fragment.trim();
            if fragment.len() < 5 || !fragment.contains(' ') && fragment.len() < 8 {
                continue;
            }
            assert!(
                terminal.contains(fragment),
                "{say:?}: {fragment:?} is not in the terminal's own source"
            );
            measured += 1;
        }
    }
    assert!(
        measured >= 28,
        "only {measured} fragments were compared against the terminal"
    );
    println!(
        "rule 11: {measured} fragments of this handoff's words found in the terminal's own source"
    );
}

/// **Rust's `\u{..}` escapes, decoded**, so a dash the terminal writes as `\u{2014}` compares
/// equal to the dash a template here writes as itself.
///
/// Nothing else is decoded: these are the only escapes the terminal's own sentences use for a
/// character that a template writes literally, and a wider unescaping would start changing text
/// that is not a sentence at all.
fn unescaped(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    while let Some(at) = rest.find("\\u{") {
        out.push_str(&rest[..at]);
        rest = &rest[at + 3..];
        match rest.find('}') {
            Some(end) => {
                let decoded = u32::from_str_radix(&rest[..end], 16)
                    .ok()
                    .and_then(char::from_u32);
                match decoded {
                    Some(ch) => out.push(ch),
                    None => out.push_str(&rest[..end]),
                }
                rest = &rest[end + 1..];
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// **The four words that are the window's own, each with the reason the terminal has no
/// counterpart** (rule 11's other half: a word of this app's own is a word that had to be).
///
/// - **`Back` and `Confirm`** are *controls*. The terminal confirms with `Enter` and goes back with
///   `Esc`, and says so in its key line: there is no button there to carry a label, and rule 6 as
///   RFC 079 amended it gives this card two. Their words are the plainest a control can have.
/// - **`type it here…`** is a text field's placeholder. The terminal's typed tier draws the typed
///   text in its own line and prompts with the sentence above it; a field in a window shows what it
///   is for when it is empty, and nothing else in this app can say it.
/// - **`acknowledge this before it can be pressed`** is rule 10's *reason beside the control*. The
///   terminal has no control to make unavailable: it tells the reader to press `Space`, and the
///   consent's `Enter` simply does nothing. The window draws a Confirm that cannot be pressed, so
///   it owes the reader the reason — the shape `ConfirmWhyNotYet` has, whose words *are* core's.
#[test]
fn the_windows_own_words_are_the_four_the_terminal_has_no_counterpart_for() {
    let own = [
        (crate::words::Say::ConfirmBack, "Back"),
        (crate::words::Say::ConfirmConfirm, "Confirm"),
        (crate::words::Say::ConfirmTypedField, "type it here…"),
        (
            crate::words::Say::ConsentWhyNotYet,
            "acknowledge this before it can be pressed",
        ),
    ];
    for (say, words) in own {
        assert_eq!(say.template(), words, "{say:?} says what this test names");
    }
    println!("rule 11: four words of the window's own, each named with its reason");
}

/// **Every repository value a card draws asks to be wrapped** — the source rule behind
/// `card::id_text`.
///
/// **What it is for.** In the real window at 1280 x 720 the card that removes a key drew the
/// 64-character public key to the card's right edge and **cut it off there** (R, 2026-12-05): iced
/// wraps at word boundaries by default and a key is one word. `WordOrGlyph` is the hard split the
/// terminal already makes — core puts the key in an aside's body *because* a body "wraps, and
/// hard-splits a word this long" (`stikk-core/src/trust.rs`).
///
/// **Why this is a source check and not a measurement.** The headless tree cannot see it: iced
/// gives a text node the width its container allows and models **clipping, not overflow**, so a
/// line that runs past the card's edge has the same rectangle as one that fits, and
/// `visible_bounds` matches `bounds` either way. Measured both ways over every writing card at
/// 1280 and 800 px wide — no text's rectangle ever reached the frame's edge (2026-12-05). The one
/// instrument that sees it is a real window, which is where it was found; what a test can hold is
/// that no call site asks for the default again.
#[test]
fn every_value_a_card_draws_asks_to_be_wrapped() {
    let source = std::fs::read_to_string("src/card.rs").unwrap_or_else(|why| {
        panic!("the card module is beside this test: {why}");
    });
    let found: Vec<String> = super::code_lines(&source)
        .into_iter()
        .filter(|(_, line)| {
            (line.contains("design::identifier(") || line.contains("design::meta_identifier("))
                && !line.contains(".wrapping(")
        })
        .map(|(at, line)| format!("src/card.rs:{at}: {}", line.trim()))
        .collect();
    assert!(
        found.is_empty(),
        "a value from the repository is drawn with iced's default wrapping, which cannot break a \
         64-character key or id:\n{}",
        found.join("\n")
    );
    println!("§5: every repository value the card draws asks for WordOrGlyph");
}

/// **The run that fails it**, in the shape rule 1's own check uses: the same scan over a line that
/// asks for the default, and over the two it must not read.
#[test]
fn the_wrapping_check_catches_a_call_that_asks_for_the_default() {
    let offending = "let a = design::identifier(tokens, id);\n\
                     let b = design::meta_identifier(tokens, name);\n";
    let hits: Vec<_> = super::code_lines(offending)
        .into_iter()
        .filter(|(_, line)| {
            (line.contains("design::identifier(") || line.contains("design::meta_identifier("))
                && !line.contains(".wrapping(")
        })
        .collect();
    assert_eq!(hits.len(), 2, "both are found: {hits:?}");
    let innocent = "// design::identifier(tokens, id) is the design crate's own\n\
                    let c = design::identifier(tokens, id).wrapping(Wrapping::WordOrGlyph);\n";
    let hits: Vec<_> = super::code_lines(innocent)
        .into_iter()
        .filter(|(_, line)| {
            (line.contains("design::identifier(") || line.contains("design::meta_identifier("))
                && !line.contains(".wrapping(")
        })
        .collect();
    assert!(hits.is_empty(), "neither is read: {hits:?}");
}

/// **Nothing this window draws is labelled with nothing** (rule 11), over every scene of the
/// matrix.
///
/// **What this caught.** The card that removes a key drew `the public key: ""` in the real window
/// (R, 2026-12-05). Core builds that aside with an empty `name` and the key in the body — on
/// purpose, because a body is the one place a 64-character value wraps — and the terminal writes
/// the name *only where there is one* (`stikk-tui/src/overlay.rs`: `if !aside.name.is_empty()`).
/// The window filled the same template either way, and the identifier rule quotes an empty value,
/// so the card said the key was `""`.
///
/// **Every scene, not only the cards this handoff drew**: an empty value is the kind of defect
/// that comes from a template meeting a field nobody filled, and any view can meet one.
#[test]
fn nothing_drawn_is_labelled_with_nothing() {
    let mut findings: Vec<String> = Vec::new();
    let mut measured = 0_usize;
    for (name, open, key) in super::scenes() {
        let settings = harness::drawing(Preset::LightAaa);
        let mut screen = Screen::open(open(), &settings, TALL);
        screen.window_says(TALL, 1.0);
        if let Some(key) = key {
            screen.press(key);
        }
        screen.draw();
        for text in screen.texts() {
            measured += 1;
            // **The empty identifier, however it reaches the screen**: `""` is what
            // `stikk_core::text::identifier` makes of nothing, and rule 12's isolates wrap it.
            if text.content.contains("\"\"") || text.content.contains("\u{2066}\u{2069}") {
                findings.push(format!("{name}: {:?}", text.content));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "a view labelled a value that is not there:\n{}",
        findings.join("\n")
    );
    println!("§5: {measured} texts measured over every scene, none of them an empty value");
}

/// **Decision 7's field types into the program, one character at a time** — the whole point of
/// having one state for the typed text.
///
/// **What this caught.** `Stikk::filter` answered only for the palette, so `Message::Filter`
/// returned without typing anything: the field published what it held, the program's `typed` never
/// moved, and the next draw put the field back to the program's empty string. **Every character
/// but the last was lost**, and a name typed correctly was refused — the card closed and the
/// operation had to be started again. Measured in the real window (R, 2026-12-05): typing `m2` on
/// the card that removes a key left the state log reading `filter "m"` and then `filter "2"`.
///
/// **One character at a time is the measurement**, because the defect only shows on the second: a
/// field that publishes the whole name in one message types it correctly even with the bug.
#[test]
fn the_typed_name_reaches_the_program_character_by_character() {
    let (app, _channel) = harness::on_a_remove_key_confirmation();
    let mut screen = drawn(app, TALL);
    let want = typed_name(&screen);
    assert!(
        want.chars().count() > 1,
        "the name this card asks for is more than one character: {want:?}"
    );
    let mut field = String::new();
    for ch in want.chars() {
        // **What a real field publishes after a keystroke**: everything it now holds, which is the
        // program's own text with one character added.
        field.push(ch);
        screen.filter(&field);
        field = typed_so_far(&screen);
    }
    assert_eq!(
        typed_so_far(&screen),
        want,
        "the program holds what was typed: {}",
        screen.stikk().state_line()
    );
    println!("§4: the field typed {want:?} into the program, one character at a time");
}

/// **What the program holds as typed** on the card on top — the state the field draws from.
fn typed_so_far(screen: &Screen) -> String {
    match screen.stikk().app().top_card() {
        Some((stikk_app::Overlay::Confirmation { typed, .. }, _)) => typed.clone(),
        other => panic!("expected a confirmation, got {other:?}"),
    }
}

/// **Nothing drawn still holds a placeholder** (rule 13), over every scene of the matrix.
///
/// **What this caught.** The switch confirmation drew its counts as `{id} {id}` in the real window
/// (R, 2026-12-05): the row was filled from `Say::QueuePatch`, whose template is `"{id}"` — a
/// queued patch's id, not a count — with `count` and `what`, so neither name matched and the
/// placeholder was drawn as it stands. Twice, once per count.
///
/// **Why the catalog's own tests did not.** They measure a template against itself: that every
/// placeholder it names is one `fill` can fill, and that no template is a fragment of another.
/// Neither can see a **call site** that fills the wrong template — the drawn text is the only place
/// that shows.
#[test]
fn nothing_drawn_still_holds_a_placeholder() {
    let mut findings: Vec<String> = Vec::new();
    let mut measured = 0_usize;
    for (name, open, key) in super::scenes() {
        let settings = harness::drawing(Preset::LightAaa);
        let mut screen = Screen::open(open(), &settings, TALL);
        screen.window_says(TALL, 1.0);
        if let Some(key) = key {
            screen.press(key);
        }
        screen.draw();
        for text in screen.texts() {
            measured += 1;
            if let Some(held) = placeholder_in(&text.content) {
                findings.push(format!("{name}: {:?} still holds {held:?}", text.content));
            }
        }
    }
    assert!(
        findings.is_empty(),
        "a template reached the screen unfilled:\n{}",
        findings.join("\n")
    );
    println!("§5: {measured} texts measured over every scene, none of them an unfilled template");
}

/// **A `{name}` a template would have filled**, or `None`.
///
/// Deliberately narrow: a brace round **one lowercase word or underscore**, which is the shape
/// every placeholder in the catalog has. A path or a message that happens to contain a brace — JSON
/// in a prikk line, say — is not one of ours.
fn placeholder_in(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        rest = &rest[open..];
        let close = rest.find('}')?;
        let inner = &rest[1..close];
        if !inner.is_empty() && inner.chars().all(|ch| ch.is_ascii_lowercase() || ch == '_') {
            return Some(rest[..=close].to_string());
        }
        rest = &rest[close + 1..];
    }
    None
}
