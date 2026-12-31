//! **RFC 079 Handoff B's cards, held** — the confirmation, the seal's consent, the trust conflict
//! and the twelve result cards.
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
    // **Every typed confirmation is typed into, read from the card's own tier** -- not from a
    // list of names here. Adopting a key is `Tier::ThreeTyped` as removing one is (both are
    // `RequestCategory::Trust`), and a run that typed only for the name it knew sent nothing at
    // all for the other: §0.4's own guard refused the empty name and left the card standing,
    // which is the behaviour this handoff added (measured, §3).
    if is_typed(screen) {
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

/// **Whether the card on top asks for a name typed back** — the card's own tier, which is core's
/// answer and not a guess from the operation's name.
fn is_typed(screen: &Screen) -> bool {
    matches!(
        screen.stikk().app().top_card(),
        Some((
            stikk_app::Overlay::Confirmation {
                tier: stikk_model::Tier::ThreeTyped,
                ..
            },
            _
        ))
    )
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
        // **The card's own scroll area, by the name the card gave it** (RFC 087 §3). The screen
        // under the card scrolls too, and from Snora 0.77 the dialog holding the card has a scroll
        // area of its own at the card frame's exact position -- so *"the first area at or past the
        // frame's edge"*, which this read before, was Snora's: 560 x 246 holding 560 x 246, and
        // **0.00 px past the fold at every window height in the sweep**
        // (`the_cards_scroll_area_is_named_not_guessed`).
        let Some(card) = survey.scroll_area(crate::CARD_SCROLL) else {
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
    let meta = super::role_line_heights(&super::app_tokens(Preset::LightAaa))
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

/// **The run that fails the guard above by where it looked** (RFC 087 §3).
///
/// A drawing with a card open holds three scroll areas, and from Snora 0.77 the middle one is
/// **the dialog's**, at the card frame's exact position: `560 x 246` holding `560 x 246`, because
/// the dialog lays the card out at its full height and scrolls it (its RFC-159 R-1). So a
/// measurement that took *"the first area at or past the frame's edge"* read the dialog's -- and a
/// dialog area whose content is its own size is **0.00 px past the fold** whatever the card holds,
/// at every window height in the sweep. That is one number for forty-one drawings, which is the
/// shape of a measurement that is measuring nothing.
///
/// **This is why the card's area is asked for by name**: `card-scroll` is the id the card gave it,
/// and the dialog has none to give.
#[test]
fn the_cards_scroll_area_is_named_not_guessed() {
    // The window height at which the card above is read, so this measures the same drawing.
    let size = Size::new(1280.0, 259.0);
    let screen = drawn(harness::on_a_ref_write_result(), size);
    let survey = screen.survey();
    let frame = survey.card_frame.expect("a card is open");

    let named = survey
        .scroll_area(crate::CARD_SCROLL)
        .expect("the card names its own scroll area");
    let by_name = named.content.height - named.bounds.height;

    // **Where the guard used to look**: the first area at or past the frame's edge.
    let guessed = survey
        .scrollables
        .iter()
        .find(|box_| box_.bounds.x >= frame.x)
        .expect("a drawing with a card open holds one");
    let by_position = guessed.content.height - guessed.bounds.height;

    assert_ne!(
        guessed.id, named.id,
        "0.77 puts another area at the frame's edge, and this measures the difference \
         between them: by name {named:?}, by position {guessed:?}"
    );
    assert!(
        guessed.id.is_none(),
        "the area at the frame's edge is nobody's: {guessed:?}"
    );
    assert!(
        by_position.abs() < 0.01,
        "the dialog's own area holds exactly itself, so it is 0.00 px past the fold: \
         {by_position:.2}"
    );
    assert!(
        by_name > 1.0,
        "and the card's own area holds more than it shows: {by_name:.2} px past the fold"
    );
    println!(
        "§3: the card's scroll area by name is {by_name:.2} px past the fold; the area at the \
         frame's edge, which the guard read before, is {by_position:.2} px past it (ids {:?} and \
         {:?})",
        named.id, guessed.id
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
/// **The window draws core's own rows for what prikk does not call sound** (RFC 090 decision 3,
/// §3.3/§3.4), above the frozen list.
///
/// The words are core's and the label is the band's; the row with no word of prikk's carries
/// stikk's sentence alone. **The run that fails it**: the ordinary seal card, whose queue prikk
/// calls sound, draws none of it.
#[test]
fn the_windows_seal_card_draws_what_prikk_does_not_call_sound() {
    let (app, _channel) = harness::on_a_seal_confirmation_over_unsound_patches();
    let mut screen = drawn(app, TALL);
    screen.draw();
    let texts = super::texts_of(&screen);
    let said = |needle: &str| texts.iter().any(|text| text.contains(needle));
    assert!(
        said("prikk doesn't call the author's signature sound on 2 change(s) here."),
        "core's heading: {texts:#?}"
    );
    assert!(said("prikk reported: retired"), "prikk's word: {texts:#?}");
    assert!(
        said("It verifies, but the key that signed it was retired in this repository."),
        "stikk's sentence: {texts:#?}"
    );
    assert!(said("It names no author key."), "the null row: {texts:#?}");
    assert_eq!(
        texts
            .iter()
            .filter(|text| text.contains("prikk reported:"))
            .count(),
        1,
        "no label over nothing: {texts:#?}"
    );

    let (app, _channel) = harness::on_a_seal_confirmation();
    let mut sound = drawn(app, TALL);
    sound.draw();
    let texts = super::texts_of(&sound);
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("prikk doesn't call the author's signature sound")),
        "a card with nothing to doubt says nothing: {texts:#?}"
    );
}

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

/// **§3's measurement: what `Enter` does on a focused checkbox** — recorded, because whatever it
/// does must not confirm a consent that is not checked.
///
/// **Rewritten for Handoff C §0.2, and the first form was measuring the wrong thing.** It moved
/// focus with `screen.key(Tab)` and then pressed `Enter`. Tab moved focus **outside this
/// harness's reach**: it was a `Task` the window answered with (`snora::keyboard::traverse` issued
/// `sequential_focus`) and this harness drops the tasks an update returns -- and from Snora 0.77 it
/// is answered inside the view, before the key is a message at all (RFC 087 decision 11), which
/// this level does not draw through. Either way focus never moved, and the run recorded `Enter`
/// **with focus nowhere**: *"the consent went false -> false"*. True, and not an answer to the
/// question asked.
///
/// **Focus is asserted before the key is pressed**, by the runtime's own `find_focused`
/// (`harness::on_focused`), and the run fails rather than measures if focus is anywhere else.
///
/// **What this records**: where focus is, what the view published, whether the control captured
/// the key, whether the box toggled, and what reached the worker — for `Enter` and for `Space`.
#[test]
fn what_enter_does_on_a_focused_checkbox_is_recorded() {
    for key in [
        iced::keyboard::key::Named::Enter,
        iced::keyboard::key::Named::Space,
    ] {
        let (app, channel) = harness::on_a_seal_confirmation();
        let mut screen = drawn(app, TALL);
        screen.key(harness::named(iced::keyboard::key::Named::Enter));
        let was = acknowledged(&screen);
        assert!(!was, "it opens unchecked");
        // **Focus on the box itself**, where one Tab puts a keyboard reader — run as the app's
        // own focus task runs it, and asserted inside `key_on_focused`.
        let run = screen.key_on_focused(crate::CARD_CONSENT, harness::named(key));
        let said: Vec<String> = run.published.iter().map(|m| format!("{m:?}")).collect();
        for message in run.published {
            drop(screen.stikk_mut().update(message));
        }
        screen.draw();
        let now = acknowledged(&screen);
        let reached = super::requests_on(&channel);
        println!(
            "§3 RECORD: {key:?} on a focused checkbox — focus {}, captured {}, the view said \
             {said:?}, the consent went {was} -> {now}; what reached the worker: {reached:?}",
            run.focused.as_deref().unwrap_or("nowhere"),
            run.captured,
        );
        assert!(
            run.captured,
            "{key:?}: the focused checkbox takes the key for itself"
        );
        assert_eq!(
            said,
            vec!["Press(Space)".to_string()],
            "{key:?}: it publishes the consent intent, the same one a click publishes"
        );
        assert!(now, "{key:?}: and the box is checked afterwards");
        assert!(
            reached.is_empty(),
            "{key:?}: whatever it does there, it does not seal an unchecked consent: {reached:?}"
        );
    }
}

/// Whether the consent on top is checked.
fn acknowledged(screen: &Screen) -> bool {
    match screen.stikk().app().top_card() {
        Some((stikk_app::Overlay::SealConsent { acknowledged, .. }, _)) => *acknowledged,
        other => panic!("expected the consent, got {other:?}"),
    }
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
/// **This measures the program's answer, not the window's focus** — which is the distinction it
/// was missing, and the reason it passed while the window did the opposite (Handoff C review,
/// finding 1).
///
/// `screen.key` is the key as it arrives with **nothing focused**: it reaches `keys::dispatch`
/// and then the program. `App::select` names this card among those that answer no `Enter` —
/// *"the security event takes no `Enter`: there is nothing on it to approve, and `Esc` is the
/// only way out"* — so the key leaves the card standing. A reader holding `Enter` through a write
/// cannot dismiss the one card telling them two keys claim one id, which is the property worth
/// having.
///
/// **What it does not measure is a focused control**, and that is where the window diverged: the
/// card's entry used to be its Close, so Close had focus the moment it opened and Snora's
/// `Control` answered `Enter` by closing it. This test never reached that path, so it went on
/// passing. The entry is the card's text now, and
/// [`the_trust_conflict_takes_no_enter_until_its_close_is_reached`] measures the focused path
/// beside this one.
///
/// Both halves here: `Enter` with nothing focused sends nothing and the card stays, and `Esc` is
/// the way out.
/// **The window offers no Commit while this repository's author key is retired** (RFC 090
/// decision 2, §2.5), with core's own reason under the entry.
///
/// The fixture is the measured case: both keys usable, the capability **Maintainer**, and a
/// Maintainer may author. The window withholds it because the catalog asks `capability_gate`,
/// which asks the author role itself.
///
/// **The run that fails it**: the same palette with nothing retired draws no such reason, and the
/// entry is available.
#[test]
fn the_window_offers_no_commit_while_the_author_key_is_retired() {
    let reason = "commit is not available: this repository retired the author key";
    let mut screen = drawn(harness::on_palette_with_a_retired_author_key(), TALL);
    for ch in "commit".chars() {
        screen.type_char(ch);
    }
    screen.draw();
    let texts = super::texts_of(&screen);
    assert!(
        texts
            .iter()
            .any(|text| text.contains("Commit worktree changes")),
        "the entry stays visible: {texts:#?}"
    );
    assert!(
        texts.iter().any(|text| text.contains(reason)),
        "core's reason is drawn under it: {texts:#?}"
    );

    let mut offered = drawn(harness::on_palette(), TALL);
    for ch in "commit".chars() {
        offered.type_char(ch);
    }
    offered.draw();
    let texts = super::texts_of(&offered);
    assert!(
        texts
            .iter()
            .any(|text| text.contains("Commit worktree changes")),
        "{texts:#?}"
    );
    assert!(
        !texts
            .iter()
            .any(|text| text.contains("retired the author key")),
        "a session with nothing retired is offered the commit: {texts:#?}"
    );
}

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
        None,
        "its entry is its text, so nothing is focused and Enter reaches the program"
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

/// **The trust conflict takes no `Enter` until its Close is reached** (Handoff C review, finding
/// 1), measured through the runtime's own focus path as §0.3's rig does.
///
/// **Why a second test for one card.** The program decided once, for both front ends, that this
/// card answers no `Enter`. The terminal kept that. The window did not: the card's entry was its
/// Close, so Close held focus the moment the card opened, and Snora's `Control` answers `Enter`
/// while focused by publishing what a click publishes. The window closed the security event on
/// the one key the program had decided it would not take — and
/// [`enter_on_the_trust_conflict_sends_nothing_and_escape_is_the_way_out`] went on passing,
/// because `screen.key` never reaches a focused control.
///
/// **So the entry is the card's text now, and this measures the two halves of that.**
///
/// 1. nothing is focused when it opens, and `Enter` leaves the card standing;
/// 2. **Close is still a control**, and reaching it deliberately — which is what Tab is for, and
///    what `key_on_focused` stands in for here, since Tab's move is a `Task` this harness drops
///    (§0.2) — and pressing `Enter` there does close the card.
///
/// The second half is the point of the ruling rather than an afterthought: the way out is not
/// taken away, it is moved behind a deliberate act, exactly as Escape is.
///
/// **The run that fails this**: put the card's entry back to `CARD_EXIT` in `card::entry_of` and
/// the first half fails at once — the assertion on the entry, and then `Enter` closing the card.
#[test]
fn the_trust_conflict_takes_no_enter_until_its_close_is_reached() {
    let conflict = stikk_core::TwoKeysOneId {
        key_id: "ed25519-9c0a44b1d2e3f501".to_string(),
        adopted: harness::long_id('a'),
        given: harness::long_id('b'),
    };
    let open = |screen: &mut Screen| {
        screen
            .stikk_mut()
            .push_card_for_test(stikk_app::Overlay::TrustConflict {
                warning: Box::new(stikk_core::two_keys_warning(&conflict)),
            });
        screen.draw();
    };

    // ----- 1. nothing focused, and `Enter` leaves it standing -----
    let (app, channel) = harness::loaded_for_test();
    let mut screen = drawn(app, TALL);
    open(&mut screen);
    let entry = screen
        .stikk()
        .app()
        .top_card()
        .and_then(|(overlay, _)| crate::card::entry_of(overlay));
    assert_eq!(
        entry, None,
        "the conflict's entry is its text, so nothing is focused when it opens"
    );
    assert!(
        screen.survey().named(crate::CARD_EXIT).is_some(),
        "and Close is still drawn, as a control to be reached"
    );
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    assert!(
        matches!(
            screen.stikk().app().top_card(),
            Some((stikk_app::Overlay::TrustConflict { .. }, _))
        ),
        "with nothing focused, Enter reaches the program, which does nothing: the card stands"
    );
    assert!(
        super::requests_on(&channel).is_empty(),
        "and nothing was sent"
    );

    // ----- 2. Close reached deliberately, and `Enter` there closes it -----
    let (app, channel) = harness::loaded_for_test();
    let mut screen = drawn(app, TALL);
    open(&mut screen);
    let run = screen.key_on_focused(
        crate::CARD_EXIT,
        harness::named(iced::keyboard::key::Named::Enter),
    );
    assert!(
        run.captured,
        "a focused control captures the key rather than letting it fall through"
    );
    let said: Vec<String> = run.published.iter().map(|m| format!("{m:?}")).collect();
    for message in run.published {
        drop(screen.stikk_mut().update(message));
    }
    screen.draw();
    assert!(
        screen.stikk().app().top_card().is_none(),
        "Enter on the focused Close closes it, as pressing Close does"
    );
    assert!(
        super::requests_on(&channel).is_empty(),
        "and closing the security event sends nothing either"
    );
    println!(
        "§finding 1 RECORD — the trust conflict: entry {entry:?}; Enter with nothing focused left \
         the card standing and sent nothing; Enter on the focused Close said {said:?} and closed it"
    );
}

/// **The trust conflict's ring holds Close alone, and `Enter` there closes the card** — the same
/// ruling, measured with a **real Tab** instead of the stand-in above (RFC 092 decision 2).
///
/// **Why this can be asked now.** Until Snora 0.77 a Tab's move was a `Task` the `Screen` level
/// dropped, so the test above reached Close with `key_on_focused` and said so. RFC 087 A built
/// [`harness::Reader::key_as_the_window_hears_it`], which does what the window loop does — builds
/// the interface from the kept tree, gives it the press and the release, feeds back what the
/// widgets published, and hands the program the key only when nothing captured it. So the walk a
/// reader takes can be walked.
///
/// **What 0.78 changes here, and what it does not.** The ring goes round within a dialog now, so
/// the card's own text — focus on nothing, where `Enter` reaches the program — is a stop **only
/// when the card opens**. On this card that costs nothing: its ring is one control, and a reader
/// who Tabs is on Close and stays there however long they press. `Enter` there closes the card,
/// as deliberate an act as Escape, and **no `Enter` reaches the program after the first Tab**,
/// which is the one thing this card's ruling is about.
///
/// **The run that fails it**: give the card a second control, or put its entry back to
/// `CARD_EXIT`, and the first Tab lands somewhere this asserts it does not.
#[test]
fn the_trust_conflicts_ring_holds_close_alone_at_0_78() {
    let conflict = stikk_core::TwoKeysOneId {
        key_id: "ed25519-9c0a44b1d2e3f501".to_string(),
        adopted: harness::long_id('a'),
        given: harness::long_id('b'),
    };
    let settings = harness::drawing(Preset::LightAaa);
    for size in [harness::SMALL, harness::WINDOW] {
        let (app, channel) = harness::loaded_for_test();
        let mut reader = harness::Reader::open(app, &settings, size);
        reader
            .stikk_mut()
            .push_card_for_test(stikk_app::Overlay::TrustConflict {
                warning: Box::new(stikk_core::two_keys_warning(&conflict)),
            });
        reader.draw();
        let at = format!("the trust conflict at {}x{}", size.width, size.height);

        // Nothing focused when it opens, and the program is the one given `Enter`.
        assert!(
            super::focused_controls(&mut reader).is_empty(),
            "{at}: focus is on {:?} when the card opens",
            super::focused_controls(&mut reader)
        );
        let opening =
            reader.key_as_the_window_hears_it(harness::named(iced::keyboard::key::Named::Enter));
        assert!(
            opening.given && !opening.captured,
            "{at}: at opening the key is the program's, not a control's: {opening:?}"
        );
        assert!(
            matches!(
                reader.stikk().app().top_card(),
                Some((stikk_app::Overlay::TrustConflict { .. }, _))
            ),
            "{at}: and the program does nothing with it, so the card stands"
        );

        // Three Tabs: Close, and Close, and Close. A ring of one turns on the spot.
        for press in 1..=3 {
            reader.key_as_the_window_hears_it(harness::named(iced::keyboard::key::Named::Tab));
            assert_eq!(
                super::focused_controls(&mut reader),
                vec![super::id_of(crate::CARD_EXIT)],
                "{at}: after Tab {press} the ring holds something other than Close"
            );
        }
        assert!(
            super::requests_on(&channel).is_empty(),
            "{at}: and nothing has been sent while walking it"
        );

        // `Enter` on the focused Close: captured by the control, never given to the program.
        let pressed =
            reader.key_as_the_window_hears_it(harness::named(iced::keyboard::key::Named::Enter));
        assert!(
            pressed.captured && !pressed.given,
            "{at}: Enter on a focused Close is the control's: {pressed:?}"
        );
        assert!(
            reader.stikk().app().top_card().is_none(),
            "{at}: and pressing Close closes the card"
        );
        assert!(
            super::requests_on(&channel).is_empty(),
            "{at}: closing the security event sends nothing"
        );
        println!(
            "{at}: opened with nothing focused, three Tabs stayed on Close, and Enter there \
             closed it with nothing sent"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// §5 — the twelve result cards
// ---------------------------------------------------------------------------------------------

/// **§5, H: every result card is read, so its entry is its way out** — all twelve.
///
/// The list is `harness::writing_cards` less the three that are not results, so a result card added
/// to the program and not here would leave this count short and say so. The twelfth is RFC 084
/// decision 5's: a trust write's result that names the id a removed key is still trusted under. The
/// thirteenth is RFC 086 decision 6's: a trust write that changed nothing, under *Trust
/// unchanged* -- a heading with its own words needs its own card here, or no rule would ever draw
/// one.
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
            // **The trust conflict is not a result card** (Handoff C review, finding 1): it is
            // the security event, it takes no `Enter`, and its entry is its text so that `Enter`
            // reaches the program rather than its focused Close. `§4` holds it on its own.
            stikk_app::Overlay::TrustConflict { .. } => None,
            _ => Some(crate::CARD_EXIT),
        };
        assert_eq!(entry, expected, "{name}'s entry");
        measured += 1;
    }
    // **Fifteen since review v1 C1**, which added the adopt prikk answers in JSON: a result card
    // whose only sentence is stikk's own.
    assert_eq!(
        measured, 15,
        "the fourteen result cards and the trust conflict"
    );
    println!("§5: {measured} cards that are read, each with its way out as its entry");
}

/// **RFC 086 §2: the window draws the heading the program chose, for both outcomes.**
///
/// The card's heading is `Overlay::title()`'s (`card.rs`, the panel's one `design::title`), so the
/// window needs nothing of its own for a second heading -- which is exactly the claim that wants a
/// run behind it. **Both words are drawn here**, in a real window: *Trust changed* over the writes
/// that moved the list, *Trust unchanged* over the one that did not.
///
/// **Why the drawn texts and not the overlay's.** `each_of_the_fourteen_draws_its_result` reads the
/// title off the program and records it, which says what the program chose and not what the window
/// put on screen. A window that drew a heading of its own -- as the terminal's panel did until this
/// handoff -- would pass that rule and fail this one.
#[test]
fn rfc086_both_trust_headings_are_the_programs_own_in_the_window() {
    let mut drawn_headings = Vec::new();
    for (name, overlay) in harness::writing_cards() {
        if !matches!(overlay, stikk_app::Overlay::TrustResult { .. }) {
            continue;
        }
        let heading = overlay.title().trim().to_string();
        let (app, _channel) = harness::loaded_for_test();
        let mut screen = drawn(app, TALL);
        screen.stikk_mut().push_card_for_test(overlay);
        screen.draw();
        let texts = super::texts_of(&screen);
        assert!(
            texts.iter().any(|text| text.trim() == heading),
            "{name}: the window draws the program's heading {heading:?}; it says:\n{texts:#?}"
        );
        drawn_headings.push((name, heading));
    }
    println!("RFC 086 §2 RECORD -- the headings this window drew:");
    for (name, heading) in &drawn_headings {
        println!("  {name} -> {heading:?}");
    }
    // **Both words, not one of them three times.**
    let mut words: Vec<&str> = drawn_headings
        .iter()
        .map(|(_, heading)| heading.as_str())
        .collect();
    words.sort_unstable();
    words.dedup();
    assert_eq!(
        words,
        vec!["Trust changed", "Trust unchanged"],
        "both outcomes reach the window: {drawn_headings:?}"
    );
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
            // **The trust conflict's entry is its text too** (Handoff C review, finding 1), and
            // unlike the two above it **still draws a Close** — reached by Tab, not by opening.
            // That is the case `draws_a_way_out` exists for, and the `None` branch below asserts
            // the half that matters here: focus lands nowhere, whatever the card draws.
            stikk_app::Overlay::TrustConflict { .. } => None,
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
        // **Where focus actually is** (Handoff C §0.1). The first form of this asserted
        // `focus() == Some(entry) || !controls.is_empty()`, and the second half is true of every
        // card that draws any control — so a card whose focus went somewhere else, or nowhere,
        // passed. Two things are asserted instead, and each can fail on its own:
        //
        //   1. **the window put focus where the entry says**, which is `Stikk::focus`;
        //   2. **the control the entry names is in the drawing, by its id** — not *some* control.
        assert_eq!(
            screen.stikk().focus(),
            expected,
            "{name}: the window put focus where the entry names"
        );
        match expected {
            Some(entry) => assert!(
                screen.survey().named(entry).is_some(),
                "{name}: the drawing holds the control its entry names ({entry}); it draws {:?}",
                screen.survey().control_ids()
            ),
            // **And a card whose entry names none leaves focus nowhere**, so every catalog key
            // keeps reaching the program. The consent is the one such card that still draws a
            // control (its checkbox), which is why this is about focus and not about controls.
            None => assert!(
                screen.stikk().focus().is_none(),
                "{name}: its entry names no control, so focus settles nowhere"
            ),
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
    // Seventeen since review v1 C1's adopt card joined the list.
    assert_eq!(measured, 17, "the seventeen cards these handoffs draw");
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
                changed_the_list: true,
                see_verify: Some(stikk_core::REMOVED_SEE_VERIFY),
                stikk_said: None,
                also_trusted_as: None,
                warning: None,
            },
        ))),
        // ----- RFC 079 Handoff C §3: the nine Handoff B did not take -----
        "a commit" => stikk_app::ResponseKind::CommitConfirmExecute(Ok(outcome(
            stikk_core::COMMIT_OPERATION,
            a_commit_result(),
        ))),
        "an undo" => stikk_app::ResponseKind::UndoConfirmExecute(Ok(outcome(
            stikk_core::UNDO_OPERATION,
            stikk_core::UndoResult::Done(Box::new(a_commit_result())),
        ))),
        "a new branch" => stikk_app::ResponseKind::RefWriteConfirmExecute {
            kind: stikk_app::RefWriteKind::CreateBranch,
            result: Ok(outcome(
                stikk_core::CREATE_BRANCH_OPERATION,
                stikk_prikk::RefWrite::Done(vec!["created heads/topic".to_string()]),
            )),
        },
        "a new tag" => stikk_app::ResponseKind::RefWriteConfirmExecute {
            kind: stikk_app::RefWriteKind::CreateTag,
            result: Ok(outcome(
                stikk_core::CREATE_TAG_OPERATION,
                stikk_prikk::RefWrite::Done(vec!["created tags/v1".to_string()]),
            )),
        },
        "an export" => stikk_app::ResponseKind::ExportConfirmExecute(Ok(outcome(
            stikk_core::EXPORT_OPERATION,
            stikk_prikk::BundleExport::Done(vec![
                "wrote /elsewhere/heads-main.prikkbundle".to_string(),
            ]),
        ))),
        "saving one file" => stikk_app::ResponseKind::SaveFileConfirmExecute(Ok(outcome(
            stikk_core::SAVE_FILE_OPERATION,
            stikk_prikk::FileSaved::Done,
        ))),
        "saving a block" => stikk_app::ResponseKind::SaveAllConfirmExecute(Ok(outcome(
            stikk_core::SAVE_ALL_OPERATION,
            stikk_prikk::Extracted::Read(stikk_prikk::ExtractReport {
                target_block_id: harness::long_id('b'),
                provisional: false,
                written: true,
                file_count: 4,
                total_bytes: 30,
                largest_file_bytes: 18,
            }),
        ))),
        "an import" => stikk_app::ResponseKind::ImportConfirmExecute(Ok(outcome(
            stikk_core::IMPORT_OPERATION,
            stikk_prikk::BundleImport::Done(vec!["imported heads/feature".to_string()]),
        ))),
        "adopting a key" => stikk_app::ResponseKind::TrustWrite(Ok(outcome(
            stikk_core::ADOPT_OPERATION,
            stikk_core::TrustWriteResult {
                // **prikk printed nothing for an adopt from 0.56** (review v1 C1), and the
                // sentence stikk counted travels in its own field, so the writing rules see it
                // drawn in stikk's voice rather than inside prikk's band.
                printed: Vec::new(),
                view: harness::trust_view(),
                changed_the_list: true,
                see_verify: None,
                stikk_said: Some(stikk_core::adopted_line(&stikk_prikk::TrustAdded {
                    key_id: "someone-else".to_string(),
                    public_key: "b".repeat(64),
                    newly_added: true,
                    adopted_count: 2,
                })),
                also_trusted_as: None,
                warning: None,
            },
        ))),
        other => panic!("{other} is not one of the fourteen"),
    }
}

/// One commit prikk made, as prikk reports one — the shape both a commit's result card and an
/// undo's are drawn from.
fn a_commit_result() -> stikk_prikk::CommitResult {
    stikk_prikk::CommitResult {
        baseline_ref: "heads/main".to_string(),
        patch_id: harness::long_id('7'),
        wal_sequence: 1,
        operations: 1,
        referenced_blobs: 0,
        text_edits: 1,
        changes: Vec::new(),
        notes: Vec::new(),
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

/// **No text asks for a wrapping of its own, but the few that must not break at all** (RFC 092
/// decision 3) -- the source rule behind the design crate's default.
///
/// **What it is for.** `stikk_gui_design`'s `role` and `control_label` set
/// `Wrapping::WordOrGlyph` for every text this app draws, so a word longer than its line is broken
/// inside the word and shown whole. A call site that sets a wrapping of its own takes that away
/// again for the one text it draws, which is how F3's cut name came about: the rule this replaces
/// held `card.rs`'s identifier calls and nothing else, while the cut was measured on a control's
/// label in the ref picker's cursor row, which no card draws.
///
/// **So the rule is now the other way round**: nothing asks, and the only wrapping a site may set
/// is `Wrapping::None` -- a short unit that must not split at all, listed below with its reason.
///
/// **Why this is a source check and not a measurement.** The headless tree cannot see it: iced
/// gives a text node the width its container allows and models **clipping, not overflow**, so a
/// line that runs past the card's edge has the same rectangle as one that fits, and
/// `visible_bounds` matches `bounds` either way (measured over every writing card at 1280 and 800
/// px wide, 2026-12-05). What sees it is ink on pixels in a real window -- RFC 092's `section6.sh`
/// -- and what a test can hold is that no call site asks for the default again.
///
/// **The three sites this list holds that RFC 092 decision 3 does not name.** The decision read
/// `card.rs`'s count, `shell.rs`'s key pairs and `view/bundle.rs`'s path, and ruled on those
/// three. The crates hold three more, each with its reason in its own doc, and all three are in
/// files this handoff may not change: they are listed here as found, with the reason each gives,
/// for the architect to prune rather than for this test to decide. A *new* `Wrapping::None`
/// anywhere still fails.
#[test]
fn no_text_asks_for_a_wrapping_but_the_sites_decision_3_names() {
    // (file, the function it is in, why it may not break at all)
    const KEEPS_IT_WHOLE: &[(&str, &str, &str)] = &[
        // RFC 092 decision 3 names these two.
        (
            "src/card.rs",
            "confirmation",
            "a count and its word are one text; the row breaks between counts, never inside one",
        ),
        (
            "src/shell.rs",
            "key_line",
            "a key and its action are one pair; the line breaks between pairs (C2's lesson)",
        ),
        // Found by this check, and not read by decision 3.
        (
            "src/view/history.rs",
            "view",
            "the block row's own template, kept whole beside the facts drawn next to it (rule 13)",
        ),
        (
            "src/view/facts.rs",
            "content",
            "repository content: a space the layout collapsed would draw an edit as no change \
             at all (T-T4)",
        ),
        (
            "src/view/facts.rs",
            "counts",
            "a count and its word again, in the facts row",
        ),
    ];

    // **Where the default itself is set**, and the only two calls that may name a wrapping other
    // than `None`. Held by this rule rather than passed over: a default nothing sets is a default
    // nothing has, and this check would then pass over an app whose every text wraps as iced
    // pleases.
    const THE_DEFAULT: &[(&str, &str)] = &[
        ("design/src/text.rs", "role"),
        ("design/src/text.rs", "control_label"),
    ];

    let mut asked: Vec<String> = Vec::new();
    let mut unnamed: Vec<String> = Vec::new();
    let mut defaults = 0;
    let mut kept = 0;
    let mut files = 0;
    for (file, source) in super::every_gui_source() {
        files += 1;
        for (at, in_fn, line) in wrapping_sites(&source) {
            if THE_DEFAULT
                .iter()
                .any(|(f, name)| *f == file && *name == in_fn)
            {
                assert!(
                    line.contains("Wrapping::WordOrGlyph"),
                    "{file}:{at} (fn {in_fn}) is where the default is set, and it sets {line}"
                );
                defaults += 1;
                continue;
            }
            if !line.contains("Wrapping::None") {
                asked.push(format!("{file}:{at} (fn {in_fn}): {line}"));
                continue;
            }
            if KEEPS_IT_WHOLE
                .iter()
                .any(|(f, name, _)| *f == file && *name == in_fn)
            {
                kept += 1;
            } else {
                unnamed.push(format!("{file}:{at} (fn {in_fn}): {line}"));
            }
        }
    }
    assert!(
        asked.is_empty(),
        "a text sets a wrapping of its own, which takes the design crate's WordOrGlyph away from \
         it (RFC 092 decision 3):\n{}",
        asked.join("\n")
    );
    assert!(
        unnamed.is_empty(),
        "a text asks not to break at all, at a site this rule does not list with a reason:\n{}",
        unnamed.join("\n")
    );
    assert_eq!(
        kept,
        KEEPS_IT_WHOLE.len(),
        "every listed site is still there; a reason kept for a call that is gone is a stale rule"
    );
    assert_eq!(
        defaults,
        THE_DEFAULT.len(),
        "both builders still set the default: without it there is nothing for this rule to hold"
    );
    assert!(files >= 20, "the scan read the crates: {files} files");
    println!(
        "§3: {files} sources read, {defaults} builders set WordOrGlyph, no text asks for a \
         wrapping of its own, and {kept} ask not to break at all"
    );
}

/// **Every `.wrapping(` call in a source, with the function it sits in.**
///
/// Comments and string literals are already gone ([`super::code_lines`]), so a doc comment naming
/// the call and a test that builds one in a string are both passed over -- which is what lets this
/// read the rule modules as well as the views.
fn wrapping_sites(source: &str) -> Vec<(usize, String, String)> {
    let code = super::code_lines(source);
    let mut out = Vec::new();
    for (at, line) in &code {
        if !line.contains(".wrapping(") {
            continue;
        }
        let in_fn = code
            .iter()
            .filter(|(before, _)| before <= at)
            .rev()
            .find_map(|(_, candidate)| {
                let text = candidate.trim_start();
                let text = text.strip_prefix("pub ").unwrap_or(text);
                text.strip_prefix("fn ")
                    .map(|rest| rest.split(['(', '<']).next().unwrap_or(rest).to_string())
            })
            .unwrap_or_else(|| "?".to_string());
        out.push((*at, in_fn, line.trim().to_string()));
    }
    out
}

/// **The run that fails it**, in the shape rule 1's own check uses: the same scan over a source
/// that asks for a wrapping, and over one whose `Wrapping::None` is at no listed site.
///
/// **The fabricated sources below are indented with two spaces, not four**, and that is
/// `literal_guard`'s doing rather than a style choice: a run of four or more spaces inside a
/// string literal is what a lost `\` line-continuation leaves behind, and the gate cannot tell a
/// fabricated Rust source from a sentence that lost its continuation. Exempting this file would
/// turn the gate off for every literal in it, so the fixture gives up the indentation instead --
/// `wrapping_sites` reads the call and the `fn` line, and never the whitespace before them.
#[test]
fn the_wrapping_check_catches_a_text_that_asks_for_one() {
    let asks = "fn id_text() {\n  design::identifier(tokens, value).wrapping(Wrapping::Word)\n}\n";
    let sites = wrapping_sites(asks);
    assert_eq!(sites.len(), 1, "the call is found: {sites:?}");
    assert_eq!(sites[0].1, "id_text", "and the function it is in is named");
    assert!(
        !sites[0].2.contains("Wrapping::None"),
        "and it is read as asking for a wrapping, which is what fails the rule"
    );

    let whole = "fn somewhere_new() {\n  design::meta(tokens, text).wrapping(Wrapping::None)\n}\n";
    let sites = wrapping_sites(whole);
    assert_eq!(
        sites[0].1, "somewhere_new",
        "a new site is named by its own function"
    );

    let innocent = "// design::identifier(tokens, id).wrapping(Wrapping::Word) is the old rule\n\
                    let c = \"design::identifier(tokens, id).wrapping(Wrapping::Word)\";\n";
    assert!(
        wrapping_sites(innocent).is_empty(),
        "a comment and a string literal are not call sites"
    );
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

/// **§0.3's cases**: one per kind of control the cards draw, with each key that could act on it.
///
/// `Enter` and `Space` both, because those are the two keys Snora's `Control` answers while
/// focused (`snora_interaction::press::is_press`) and the two a reader would try.
///
/// **Reached as a reader reaches them, wherever that is possible.** A confirmation comes from its
/// own preview fixture — the same five `the_five()` uses — so that *what reached the worker* is a
/// real answer and not an artefact of a card pushed into place with no operation armed behind it.
/// The three cards with no such fixture (the consent as a card of its own, a result card, and the
/// trust conflict) are pushed, and nothing in those rows claims anything about the worker.
type Case = (&'static str, &'static str, iced::keyboard::key::Named, Open);

/// How a case's card is put on screen.
enum Open {
    /// Through its own preview fixture, as a reader reaches it.
    Fixture(fn() -> (stikk_app::App, Receiver)),
    /// Pushed, for a card no read-only fixture reaches.
    Pushed(fn() -> stikk_app::Overlay),
}

fn key_cases() -> Vec<Case> {
    use iced::keyboard::key::Named;
    fn result() -> stikk_app::Overlay {
        stikk_app::Overlay::SwitchResult {
            printed: vec!["wrote notes.txt".to_string()],
            noted: Vec::new(),
        }
    }
    // **Core's own warning**, from the type core stamps for two keys under one id — never a
    // hand-written one, which could claim something no read produced.
    fn conflict() -> stikk_app::Overlay {
        stikk_app::Overlay::TrustConflict {
            warning: Box::new(stikk_core::two_keys_warning(&stikk_core::TwoKeysOneId {
                key_id: "ed25519-9c0a44b1d2e3f501".to_string(),
                adopted: "ed25519:AAAA".to_string(),
                given: "ed25519:BBBB".to_string(),
            })),
        }
    }
    fn consent() -> stikk_app::Overlay {
        stikk_app::Overlay::SealConsent {
            reff: "heads/main".to_string(),
            acknowledged: false,
        }
    }
    let mut cases = Vec::new();
    for key in [Named::Enter, Named::Space] {
        cases.push((
            "Back, on a switch confirmation",
            crate::CARD_BACK,
            key,
            Open::Fixture(harness::on_a_switch_confirmation),
        ));
        cases.push((
            "Confirm, on a switch confirmation read to its end",
            crate::CARD_CONFIRM,
            key,
            Open::Fixture(harness::on_a_switch_confirmation),
        ));
        cases.push((
            "the checkbox, unchecked",
            crate::CARD_CONSENT,
            key,
            Open::Pushed(consent),
        ));
        cases.push((
            "Close, on a result card",
            crate::CARD_EXIT,
            key,
            Open::Pushed(result),
        ));
        cases.push((
            "Close, on the trust conflict",
            crate::CARD_EXIT,
            key,
            Open::Pushed(conflict),
        ));
    }
    cases
}

/// **§0.3, H: what `Enter` and `Space` do with focus on each kind of control the cards draw.**
///
/// Handoff B's review asked for this because two claims in the code did not fit together: a
/// comment in `card.rs` said `Enter` on Back goes back, *"which is iced's own button behaviour"*,
/// while the trust conflict's entry is its Close button and `Enter` there was said to leave the
/// card standing. Both cannot be true of the same widget, and until now no test pressed either
/// key.
///
/// **Two paths, measured apart.** Snora's `Control` *presses on a click and does not focus*
/// (snora-interaction's RFC-121, in `control.rs`), so a click and a key are different readings:
/// `Screen::clicked_on` is the pointer's, and `Screen::key_on_focused` puts focus where the
/// app's own focus task puts it and then presses the key. A single run that clicked and then
/// pressed would report the click's message as the key's — the first form of this test did, and
/// that is why there are two.
///
/// **Every card here is read to its end first** (`TALL`), because the reading gate is not what
/// any of these rows is about; the unread Confirm has its own test
/// (`confirms_reason_is_drawn_while_the_card_is_unread`), and nothing reaches the worker from it.
///
/// **The table this prints is the request's** (§0.3), one row per control and key.
#[test]
fn enter_and_space_on_each_focused_control() {
    let mut rows: Vec<String> = Vec::new();
    for (what, control, key, open) in key_cases() {
        let (mut screen, channel) = open_for(open);
        let before = title_of(&screen);
        assert!(
            screen.survey().named(control).is_some(),
            "{what}: the drawing holds no control named {control}; it draws {:?}",
            screen.survey().control_ids()
        );
        // **The keyboard path**: focus where the app's own task puts it, then the key.
        let run = screen.key_on_focused(control, harness::named(key));
        let said: Vec<String> = run.published.iter().map(|m| format!("{m:?}")).collect();
        for message in run.published {
            drop(screen.stikk_mut().update(message));
        }
        screen.draw();
        let after = title_of(&screen);
        let requests: Vec<String> = std::iter::from_fn(|| channel.try_recv().ok())
            .map(|request| format!("{:?}", request.kind))
            .collect();
        let card = match (&before, &after) {
            (Some(b), Some(a)) if b == a => format!("{a}, unchanged"),
            (_, Some(a)) => format!("now {a}"),
            (_, None) => "closed".to_string(),
        };
        rows.push(format!(
            "| {what} | {key:?} | captured: {} | the view said: {} | the worker got: {} | the card: {card} |",
            run.captured,
            if said.is_empty() {
                "nothing".to_string()
            } else {
                said.join(", ")
            },
            if requests.is_empty() {
                "nothing".to_string()
            } else {
                requests.join(", ")
            },
        ));
    }
    println!("§0.3 RECORD — the keyboard path: focus on the control, then the key");
    for row in &rows {
        println!("{row}");
    }
    assert_eq!(rows.len(), 10, "five controls, two keys each");
}

/// **§0.3, H: the pointer path, beside the keyboard's.**
///
/// A click on each of the same controls, and **where focus is afterwards**. Snora's answer is
/// *nowhere* by design (RFC-121: a pointer user's keyboard starting point is the application's to
/// give with a focus task), and this records it rather than taking it on trust — because if a
/// click ever did focus, `Enter` would then press the control a reader had only clicked.
#[test]
fn a_click_presses_each_control_and_focuses_nothing() {
    let mut rows: Vec<String> = Vec::new();
    for (what, control, _, open) in key_cases().into_iter().take(5) {
        let (mut screen, _channel) = open_for(open);
        let focused = screen.focused_after_clicking(control);
        let published = screen.clicked_on(control);
        let said: Vec<String> = published.iter().map(|m| format!("{m:?}")).collect();
        rows.push(format!(
            "| {what} | a click | focus after it: {} | the view said: {} |",
            focused.as_deref().unwrap_or("nowhere"),
            if said.is_empty() {
                "nothing".to_string()
            } else {
                said.join(", ")
            },
        ));
    }
    println!("§0.3 RECORD — the pointer path: a click, and where focus is left");
    for row in &rows {
        println!("{row}");
    }
    assert_eq!(rows.len(), 5, "each control clicked once");
}

/// **The card on screen, in a window tall enough to read it whole**, and the worker's channel.
///
/// `TALL` on purpose: the reading gate is measured by its own tests, and a row here that found an
/// unread card would be measuring the gate instead of the key.
fn open_for(open: Open) -> (Screen, Receiver) {
    match open {
        Open::Fixture(fixture) => {
            let (app, channel) = fixture();
            (drawn(app, TALL), channel)
        }
        Open::Pushed(overlay) => {
            let (app, channel) = harness::loaded_for_test();
            let mut screen = drawn(app, TALL);
            screen.stikk_mut().push_card_for_test(overlay());
            screen.draw();
            (screen, channel)
        }
    }
}

/// The card on top, by the title it draws, for §0.3's table.
fn title_of(screen: &Screen) -> Option<String> {
    screen
        .stikk()
        .app()
        .top_card()
        .map(|(overlay, _)| overlay.title().trim().to_string())
}

// ---------------------------------------------------------------------------------------------
// §0.5 — a count says *1 patch*
// ---------------------------------------------------------------------------------------------

/// **Every count word the window writes is the terminal's, kind by kind and number by number**
/// (§0.5, rule 11).
///
/// **Read out of the terminal's own `count_word`, arm by arm**, not compared as loose fragments.
/// Rule 11's general guard skips a fragment shorter than eight characters with no space in it,
/// which is six of these eight words — so *patch* and *patches* could have drifted between the
/// two front ends without that guard noticing. This reads the terminal's match arms and holds the
/// window's `Say::count_word` to them.
#[test]
fn every_count_word_is_the_terminals_arm_for_arm() {
    // The terminal's arms, as its source writes them: `CountKind::Patches if one => "patch",`
    // and `CountKind::Patches => "patches",`.
    let mut one = std::collections::BTreeMap::new();
    let mut more = std::collections::BTreeMap::new();
    for (_, source) in super::sources("stikk-tui") {
        for line in source.lines() {
            let line = line.trim();
            let Some(rest) = line.strip_prefix("CountKind::") else {
                continue;
            };
            let Some((head, word)) = rest.split_once("=> \"") else {
                continue;
            };
            let Some((word, _)) = word.split_once('"') else {
                continue;
            };
            let head = head.trim();
            match head.strip_suffix("if one") {
                Some(kind) => one.insert(kind.trim().to_string(), word.to_string()),
                None => more.insert(head.to_string(), word.to_string()),
            };
        }
    }
    // **Three kinds, not eight** (RFC 082 decision 4): the five a commit produced are gone from
    // the enum, with the count line they served.
    assert_eq!(
        more.len(),
        3,
        "the terminal's own arms were read; found {more:?}"
    );
    assert_eq!(
        one.len(),
        1,
        "one kind takes a different word at one; found {one:?}"
    );

    let kinds = [
        ("Patches", stikk_core::CountKind::Patches),
        ("Written", stikk_core::CountKind::Written),
        ("Deleted", stikk_core::CountKind::Deleted),
    ];
    let mut rows = Vec::new();
    for (name, kind) in kinds {
        let terminal_more = more.get(name).unwrap_or_else(|| {
            panic!("the terminal has an arm for {name}; it has {more:?}");
        });
        let terminal_one = one.get(name).unwrap_or(terminal_more);
        for (count, want) in [(1_u64, terminal_one), (2, terminal_more)] {
            let said = crate::words::Say::count_word(kind, count).template();
            assert_eq!(
                said, want,
                "{name} at {count}: the window says {said:?}, the terminal {want:?}"
            );
        }
        rows.push(format!("| {name} | 1 {terminal_one} | 2 {terminal_more} |"));
    }
    println!("§0.5 RECORD — the window's count words, held to the terminal's:");
    for row in rows {
        println!("{row}");
    }
}

/// **The window's card draws *1 patch***, measured in a window, not in the helper (§0.5).
#[test]
fn a_seal_card_with_one_queued_patch_says_one_patch_in_the_window() {
    for (count, want, wrong) in [
        (1_u64, "1 patch", "1 patches"),
        (2, "2 patches", "2 patch "),
    ] {
        let (app, _channel) = harness::on_a_seal_confirmation();
        let mut screen = drawn(app, TALL);
        let mut summary = harness::a_confirmation_summary();
        summary.counts = vec![(stikk_core::CountKind::Patches, count)];
        screen
            .stikk_mut()
            .push_card_for_test(stikk_app::Overlay::Confirmation {
                summary: Box::new(summary),
                tier: stikk_model::Tier::Three,
                typed: String::new(),
                error: None,
            });
        screen.draw();
        let texts = screen.survey().texts;
        let drawn_texts: Vec<&str> = texts.iter().map(|text| text.content.as_str()).collect();
        assert!(
            drawn_texts.contains(&want),
            "the card draws {want:?} as one unbreakable text; it draws:\n{drawn_texts:#?}"
        );
        assert!(
            !drawn_texts.iter().any(|text| text.contains(wrong)),
            "and never {wrong:?}; it draws:\n{drawn_texts:#?}"
        );
    }
}

// ---------------------------------------------------------------------------------------------
// §0.4 — a mistyped name keeps the card open, and says why
// ---------------------------------------------------------------------------------------------

/// **In the window, over the matrix: a wrong name keeps the card, and says why where it can**
/// (§0.4).
///
/// **A declined attempt is drawn under the field it judges, by its own name** (Handoff C review,
/// finding 3), in every cell of the matrix that reaches a decline at all.
///
/// **Why this is a rule and not a preference.** The sentence was drawn under `Label::Warning` —
/// the class the card's own cautions about the operation are in, and on the adoption's card two
/// of those stand a few rows above it. *"Adopt key was not confirmed as this tier requires"* is
/// not a property of the operation; it is the program telling the reader that what **they** typed
/// was wrong and the card is waiting for them. Drawn in the same class there is no cue which of
/// the lines is addressed to them, and the real-window capture is what showed it.
///
/// **Two things are measured, and both can regress on their own:**
///
/// 1. **the order** — the sentence is below the field, because it belongs to the field;
/// 2. **the label** — the word beside it is `Label::Declined`'s, and the row it is on carries no
///    `Label::Warning`.
///
/// **Over the matrix**, because both facts are facts about a layout: a card that fits at
/// 1280 × 720 and reflows at 800 × 600 or 150 % could put them in either order, and the label is
/// drawn text subject to every rule drawn text is under.
///
/// **The run that fails it**: put `Label::Warning.word()` back in `card::confirmation`'s declined
/// row, and the label half fails in every cell that reaches the decline; move that row back above
/// the field and the order half fails.
#[test]
fn a_declined_attempt_is_drawn_under_the_field_by_its_own_name() {
    let declined = crate::words::Label::Declined.word();
    let warning = crate::words::Label::Warning.word();
    assert_ne!(
        declined, warning,
        "the whole point is that these are two different classes"
    );
    let mut measured = Vec::new();
    let mut gated = 0;
    for (preset, zoom, window) in harness::matrix() {
        let (app, channel) = harness::on_a_remove_key_confirmation();
        let mut screen = harness::Screen::opened_knowing(
            app,
            &harness::drawing(preset),
            harness::logical(window, zoom),
            harness::desktop_of(preset),
        );
        screen.draw();
        let at = format!(
            "{} at {zoom}x {}x{}",
            preset.name(),
            window.width,
            window.height
        );
        let right = typed_name(&screen);
        screen.filter(&format!("{right}-not"));
        let read = screen.stikk().app().seen_whole_card();
        screen.key(harness::named(iced::keyboard::key::Named::Enter));
        screen.draw();
        assert!(
            super::requests_on(&channel).is_empty(),
            "{at}: nothing reaches the worker"
        );
        if !read {
            // The reading gate held `Enter`, so no submit ran and there is no decline to place.
            // §0.4's own test asserts that split; this one only skips those cells.
            gated += 1;
            continue;
        }

        let survey = screen.survey();
        let sentence = survey
            .texts
            .iter()
            .find(|text| {
                text.content
                    .contains("was not confirmed as this tier requires")
            })
            .unwrap_or_else(|| {
                panic!(
                    "{at}: the card was read, so it says why; it draws:\n{:#?}",
                    survey
                        .texts
                        .iter()
                        .map(|text| text.content.as_str())
                        .collect::<Vec<_>>()
                )
            });
        let field = survey
            .named(crate::CARD_FILTER)
            .unwrap_or_else(|| panic!("{at}: the typed tier draws a field"));

        // ----- 1. the order -----
        assert!(
            sentence.bounds.y > field.bounds.y,
            "{at}: the sentence belongs to the field, so it is drawn below it \
             (sentence at y {}, field at y {})",
            sentence.bounds.y,
            field.bounds.y
        );

        // ----- 2. the label, which this design draws directly above its value -----
        //
        // `view::row` is a label over its value, not beside it — the Orientation screen's
        // *prikk* / *prikk 0.63.0* shape. So the label is the nearest text above the sentence,
        // and naming it that way is what makes the assertion say something: a test that looked
        // for the word anywhere on the card would pass while the word sat on another row.
        let label = survey
            .texts
            .iter()
            .filter(|text| text.bounds.y < sentence.bounds.y)
            .max_by(|a, b| {
                a.bounds
                    .y
                    .partial_cmp(&b.bounds.y)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .map(|text| text.content.as_str())
            .unwrap_or("nothing at all");
        assert_eq!(
            label, declined,
            "{at}: the sentence's own label is the text directly above it, and it is {declined:?}"
        );
        assert_ne!(
            label, warning,
            "{at}: never {warning:?}, which is the class the operation's own cautions are in"
        );
        measured.push(at);
    }
    assert_eq!(
        measured.len() + gated,
        16,
        "four presets x two zooms x two windows"
    );
    assert!(
        !measured.is_empty(),
        "at least one cell reached a decline; otherwise this asserts nothing"
    );
    println!(
        "§finding 3 RECORD — the declined sentence, under the field and labelled {declined:?}, \
         in {} of 16 cells ({gated} gated unread):",
        measured.len()
    );
    for at in &measured {
        println!("| {at} | below the field | labelled {declined} |");
    }
}

/// **Every cell**, because the sentence is drawn text and so subject to every rule that holds for
/// drawn text: it must fit the card at 800 × 600 and at 150 %, and be legible in each preset.
/// Rules 2, 3, 4 and 5 are measured over the whole matrix by `rules.rs`; what this adds is that
/// the sentence is *there*, and that the typed name is still in the field, in every cell that can
/// reach the decline at all.
///
/// **Two outcomes, and the cell decides which.** A remove-key confirmation is taller than
/// 800 × 600 and taller than 1280 × 720 at 150 %, so in those cells the reading gate holds `Enter`
/// before any submit runs — the card has not been read to its end, and that is the gate working.
/// **Both outcomes are asserted**, and the split is printed, so a cell that silently stopped
/// measuring anything would show up as a changed count rather than as a pass:
///
/// - **read to its end** → nothing is sent, the card stays, what was typed is kept, and core's
///   sentence is drawn on it;
/// - **not read** → nothing is sent and the card stays, and no sentence is expected: the submit
///   was never reached.
#[test]
fn a_wrong_typed_name_keeps_the_card_in_the_window() {
    let mut said = Vec::new();
    let mut gated = Vec::new();
    for (preset, zoom, window) in harness::matrix() {
        let (app, channel) = harness::on_a_remove_key_confirmation();
        // The matrix's own cell: the preset's settings, the zoom folded into the logical size,
        // and the desktop mode the high-contrast pair needs — `rules::scene`'s shape.
        let mut screen = harness::Screen::opened_knowing(
            app,
            &harness::drawing(preset),
            harness::logical(window, zoom),
            harness::desktop_of(preset),
        );
        screen.draw();
        let at = format!(
            "{} at {zoom}x {}x{}",
            preset.name(),
            window.width,
            window.height
        );

        // The name the card asks for, with one character changed: typed character by character,
        // as a reader types.
        let right = typed_name(&screen);
        let wrong = format!("{right}-not");
        screen.filter(&wrong);
        assert_eq!(
            typed_so_far(&screen),
            wrong,
            "{at}: every character reached the field"
        );
        let read = screen.stikk().app().seen_whole_card();
        screen.key(harness::named(iced::keyboard::key::Named::Enter));
        screen.draw();

        // **Nothing was sent**, whichever of the two held it.
        assert!(
            super::requests_on(&channel).is_empty(),
            "{at}: nothing reaches the worker"
        );
        // **The card is still the card, and still holds what was typed.**
        assert_eq!(typed_so_far(&screen), wrong, "{at}: what was typed is kept");

        let texts = screen.survey().texts;
        let drawn_texts: Vec<&str> = texts.iter().map(|text| text.content.as_str()).collect();
        let sentence = drawn_texts
            .iter()
            .any(|text| text.contains("was not confirmed as this tier requires"));
        if read {
            assert!(
                sentence,
                "{at}: the card was read to its end, so it says why; it draws:\n{drawn_texts:#?}"
            );
            said.push(at);
        } else {
            assert!(
                !sentence,
                "{at}: the card was not read, so the gate held `Enter` and no submit ran — \
                 nothing should have declined anything; it draws:\n{drawn_texts:#?}"
            );
            gated.push(at);
        }
    }
    assert_eq!(
        said.len() + gated.len(),
        16,
        "four presets x two zooms x two windows"
    );
    // **Both outcomes happened.** A run where every cell was gated would assert nothing about the
    // sentence, and a run where none was would mean the gate stopped holding an unread card.
    assert!(
        !said.is_empty() && !gated.is_empty(),
        "both outcomes are measured: {} said why, {} were gated",
        said.len(),
        gated.len()
    );
    println!(
        "§0.4 RECORD — a wrong name in the window, over the matrix:\n\
         - said why ({}): {said:?}\n\
         - gated unread ({}): {gated:?}",
        said.len(),
        gated.len()
    );
}

/// **Corrected, it goes** (§0.4): the same card, the right name, and the request dispatched.
#[test]
fn correcting_the_typed_name_sends_the_request() {
    let (app, channel) = harness::on_a_remove_key_confirmation();
    let mut screen = drawn(app, TALL);
    let right = typed_name(&screen);

    screen.filter(&format!("{right}-not"));
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    screen.draw();
    assert!(
        super::requests_on(&channel).is_empty(),
        "the wrong name sent nothing"
    );

    // **Corrected in place**: the field is cleared to the end and retyped, as a reader corrects it.
    while !typed_so_far(&screen).is_empty() {
        screen.key(harness::named(iced::keyboard::key::Named::Backspace));
    }
    screen.filter(&right);
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    screen.draw();
    let sent = super::requests_on(&channel);
    assert!(
        sent.iter()
            .any(|request| request.contains("TrustRemoveConfirmExecute")),
        "the right name dispatched the remove: {sent:?}"
    );
    println!(
        "§0.4: the corrected name dispatched {} request(s)",
        sent.len()
    );
}

// ---------------------------------------------------------------------------------------------
// §1 and §3 — the nine text prompts
// ---------------------------------------------------------------------------------------------

/// **What a prompt holds, whichever of the nine it is.**
fn typed_on_the_prompt(screen: &Screen) -> String {
    use stikk_app::Overlay;
    match screen.stikk().app().top_card() {
        Some((
            Overlay::CommitMessage { typed, .. }
            | Overlay::UndoMessage { typed, .. }
            | Overlay::TagMessage { typed, .. }
            | Overlay::RefName { typed, .. }
            | Overlay::BundlePath { typed }
            | Overlay::ExportPath { typed, .. }
            | Overlay::SavePath { typed, .. }
            | Overlay::TrustPublicKey { typed, .. }
            | Overlay::TrustKeyId { typed, .. },
            _,
        )) => typed.clone(),
        other => panic!("expected one of the nine prompts, got {other:?}"),
    }
}

/// **A prompt on screen, with nothing typed into it yet.**
fn on_a_prompt(overlay: stikk_app::Overlay) -> (Screen, Receiver) {
    let (app, channel) = harness::loaded_for_test();
    let mut screen = drawn(app, TALL);
    screen.stikk_mut().push_card_for_test(overlay);
    screen.draw();
    (screen, channel)
}

/// **Rule 6 on each of the nine prompts** (§3): the entry, Escape, Escape mid-composition, the
/// letter rule, and a held `Enter`.
///
/// **One run over all nine**, with every finding collected before anything is asserted, so a
/// failure names every prompt it applies to rather than only the first.
#[test]
fn rule_6_holds_on_each_of_the_nine_prompts() {
    let escape = harness::named(iced::keyboard::key::Named::Escape);
    let enter = harness::named(iced::keyboard::key::Named::Enter);
    let mut findings: Vec<String> = Vec::new();
    let mut rows = Vec::new();

    for (name, overlay) in harness::the_nine_prompts() {
        // ---- the entry, and focus in the field (§0.1's stronger form) ----
        let (mut screen, channel) = on_a_prompt(overlay.clone());
        let entry = crate::card::entry_of(&overlay);
        if entry != Some(crate::CARD_FILTER) {
            findings.push(format!("{name}: its entry is its field, not {entry:?}"));
        }
        if screen.stikk().focus() != Some(crate::CARD_FILTER) {
            findings.push(format!(
                "{name}: the window put focus at {:?}, not in the field",
                screen.stikk().focus()
            ));
        }
        if screen.survey().named(crate::CARD_FILTER).is_none()
            && !screen
                .survey()
                .control_ids()
                .iter()
                .any(|id| id.contains(crate::CARD_FILTER))
        {
            // A field is a focusable, not a `Control`: the id is read from the focus the runtime
            // reports above, and this only records what was drawn for the message.
            rows.push(format!(
                "| {name} | drawn: {:?} |",
                screen.survey().control_ids()
            ));
        }

        // ---- a letter is a letter (rule 6) ----
        let acted = crate::keys::dispatch(
            &harness::character("v"),
            iced::keyboard::Modifiers::empty(),
            screen.stikk().app().wants_text_input(),
        );
        if acted != stikk_app::Intent::None {
            findings.push(format!(
                "{name}: `v` acted as a key while the field has focus: {acted:?}"
            ));
        }
        screen.filter("verse");
        if typed_on_the_prompt(&screen) != "verse" {
            findings.push(format!(
                "{name}: typing reached the program as {:?}",
                typed_on_the_prompt(&screen)
            ));
        }

        // ---- Escape during a composition does not close the card ----
        screen.composing(true);
        screen.key(escape.clone());
        let held = screen.stikk().app().top_card().is_some();
        if !held {
            findings.push(format!(
                "{name}: Escape closed the card while an input method was composing"
            ));
        }
        screen.composing(false);

        // ---- a held `Enter` submits once ----
        let (mut held_screen, held_channel) = on_a_prompt(overlay.clone());
        held_screen.filter("verse");
        held_screen.key(enter.clone());
        let after_one = super::requests_on(&held_channel).len();
        held_screen.key_held(enter.clone());
        held_screen.key_held(enter.clone());
        let after_three = after_one + super::requests_on(&held_channel).len();
        if after_three != after_one {
            findings.push(format!(
                "{name}: a held `Enter` submitted again — {after_one} then {after_three}"
            ));
        }

        // ---- Escape closes the card ----
        screen.key(escape.clone());
        if screen.stikk().app().top_card().is_some() {
            findings.push(format!("{name}: Escape left the card standing"));
        }
        // And nothing was sent by Escape or by a letter.
        let stray = super::requests_on(&channel);
        if !stray.is_empty() {
            findings.push(format!("{name}: typing and Escape sent {stray:?}"));
        }
        rows.push(format!(
            "| {name} | entry: the field | a letter types | Escape mid-composition: held | \
             Escape: closed | held Enter: {after_one} request(s) |"
        ));
    }
    println!("§3 RECORD — rule 6 on the nine prompts:");
    for row in &rows {
        println!("{row}");
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
    assert_eq!(
        harness::the_nine_prompts().len(),
        9,
        "the nine prompts decision 7 names"
    );
}

/// **A prefilled prompt opens with its suggestion, and the cursor at its end** (§1).
///
/// **Measured, not assumed.** iced's `text_input::focus` ends with `move_cursor_to_end`
/// (`iced_widget-0.14.2/src/text_input.rs:1520`), so the claim ought to hold for free — but
/// *ought to* is not a measurement, and reading the source of a dependency says what it does
/// today. **The observable fact is where the next character lands**: with the cursor at the end a
/// typed `x` arrives after the suggestion, and with it at the front it arrives before. This runs
/// the app's own view through the runtime, moves focus as the window moves it, sends one
/// character, and reads the text the field publishes.
///
/// **The four prompts the program prefills** are the export path, the save path for one file and
/// for a whole block, and the key id (prefilled from the public key just typed). The other five
/// open empty, and are included so a prompt that started prefilling by accident would show up.
#[test]
fn a_prefilled_prompt_puts_the_cursor_at_the_end() {
    let mut rows = Vec::new();
    let mut findings = Vec::new();
    let mut prefilled = 0;
    for (name, overlay) in harness::the_nine_prompts() {
        let (screen, _channel) = on_a_prompt(overlay);
        let opens_with = typed_on_the_prompt(&screen);

        // One character, typed into the field the runtime has focused.
        let run = screen.key_on_focused(crate::CARD_FILTER, harness::character("x"));
        let published: Vec<String> = run
            .published
            .iter()
            .filter_map(|message| match message {
                crate::Message::Filter(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        let Some(after) = published.first() else {
            findings.push(format!(
                "{name}: the field published no text for a typed character; it published {:?}",
                run.published
            ));
            continue;
        };
        if opens_with.is_empty() {
            if after != "x" {
                findings.push(format!("{name}: opens empty, and a typed x gave {after:?}"));
            }
            rows.push(format!("| {name} | opens empty | typed x -> {after:?} |"));
        } else {
            prefilled += 1;
            let at_the_end = format!("{opens_with}x");
            if after != &at_the_end {
                findings.push(format!(
                    "{name}: prefilled {opens_with:?}, and a typed x gave {after:?} — the cursor \
                     was not at the end"
                ));
            }
            rows.push(format!(
                "| {name} | prefilled {opens_with:?} | typed x -> {after:?} |"
            ));
        }
    }
    // **A prompt the program actually prefilled**, reached as a reader reaches it: a public key
    // typed, `Enter`, and the id prompt opens with the key's own default id in it.
    //
    // **The nine fixtures above all open empty**, because `the_nine_prompts` builds each by hand
    // with nothing typed — so without this the run would assert nothing about a cursor at all.
    // They stay as the counter-case: a prompt that started prefilling by accident shows up there.
    let key = "9c0a44b1d2e3f5067890abcdef1234567890abcdef1234567890abcdef123456";
    let (mut screen, _channel) = on_a_prompt(stikk_app::Overlay::TrustPublicKey {
        typed: String::new(),
        error: None,
    });
    screen.paste(key);
    screen.key(harness::named(iced::keyboard::key::Named::Enter));
    screen.draw();
    let suggestion = typed_on_the_prompt(&screen);
    assert!(
        !suggestion.is_empty(),
        "the id prompt opened with the key's own default id; it holds {suggestion:?}"
    );
    prefilled += 1;

    let run = screen.key_on_focused(crate::CARD_FILTER, harness::character("x"));
    let after = run
        .published
        .iter()
        .find_map(|message| match message {
            crate::Message::Filter(text) => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!(
                "the field published text for a typed character; it published {:?}",
                run.published
            )
        });
    rows.push(format!(
        "| the key id, prefilled | prefilled {suggestion:?} | typed x -> {after:?} |"
    ));
    if after != format!("{suggestion}x") {
        findings.push(format!(
            "the key id: prefilled {suggestion:?}, and a typed x gave {after:?} — the cursor was \
             not at the end"
        ));
    }

    println!("§1 RECORD — where a typed character lands in each prompt:");
    for row in &rows {
        println!("{row}");
    }
    assert!(findings.is_empty(), "{}", findings.join("\n"));
    // **At least one prompt is prefilled**, or this measured nothing about the cursor at all.
    assert!(
        prefilled > 0,
        "some prompt opens with a suggestion: {rows:?}"
    );
}

/// **Pasting goes through the same path as typing** (§1), so a pasted public key is checked
/// exactly as a typed one is.
///
/// **One path, because the field has one message.** `field` wires `on_input(Message::Filter)`, and
/// iced publishes that for a paste as for a keystroke — there is no separate paste handler to
/// diverge. This measures it: a 64-character key pasted into the field reaches the program whole,
/// and the program's own check answers the same way for it as for the same key typed.
#[test]
fn a_pasted_key_is_checked_as_a_typed_one_is() {
    // A real 64-character lowercase-hex key, which is the shape core requires.
    let key = "9c0a44b1d2e3f5067890abcdef1234567890abcdef1234567890abcdef123456";
    assert_eq!(key.len(), 64, "the shape core asks for");

    let (mut pasted, _a) = on_a_prompt(stikk_app::Overlay::TrustPublicKey {
        typed: String::new(),
        error: None,
    });
    // **A paste is one `Filter`**, which is what iced publishes for `Ctrl+V` in a `text_input`.
    pasted.paste(key);
    assert_eq!(
        typed_on_the_prompt(&pasted),
        key,
        "the pasted key reached the program whole"
    );

    let (mut typed, _b) = on_a_prompt(stikk_app::Overlay::TrustPublicKey {
        typed: String::new(),
        error: None,
    });
    // **The same key, character by character**, which is the path Handoff B's R pass found losing
    // characters when the window held its own copy.
    for ch in key.chars() {
        typed.type_char(ch);
    }
    assert_eq!(
        typed_on_the_prompt(&typed),
        key,
        "and so did the key typed one character at a time"
    );

    // **And the program answers the same way for both**: `Enter` on each moves to the key-id
    // prompt, prefilled with the same default id.
    let enter = harness::named(iced::keyboard::key::Named::Enter);
    let mut ids = Vec::new();
    for mut screen in [pasted, typed] {
        screen.key(enter.clone());
        screen.draw();
        match screen.stikk().app().top_card() {
            Some((
                stikk_app::Overlay::TrustKeyId {
                    public_key, typed, ..
                },
                _,
            )) => {
                ids.push((public_key.clone(), typed.clone()));
            }
            other => panic!("the key was accepted and the id asked for; got {other:?}"),
        }
    }
    assert_eq!(
        ids[0], ids[1],
        "pasted and typed are the same key to the program"
    );
    println!(
        "§1: a pasted key and a typed one both reached the id prompt as {:?}",
        ids[0]
    );
}

/// **Every card the program says takes text has a field the window can answer for** (§1).
///
/// **Two lists of the same thing is how the defect got in.** `App::wants_text_input` names the
/// cards whose keys carry characters; `Stikk::filter` names the cards `Message::Filter` can be
/// answered from. A card in the first and not the second keeps **only the last character typed**:
/// the field publishes what it now holds, the program's copy never moves, and the next draw puts
/// the field back to that copy. That is exactly what the real window found on the typed
/// confirmation (Handoff B, R, 2026-12-05), and what §1's own run found again on all nine prompts
/// before this guard existed.
///
/// **Held against the program's answer, card by card**, over the nine prompts, the typed
/// confirmation, the palette, and — as the counter-case — the cards that take no text at all.
#[test]
fn every_card_that_wants_text_has_a_field_the_window_answers_for() {
    let mut takes_text = Vec::new();
    let mut takes_none = Vec::new();
    let mut findings = Vec::new();

    let mut cards: Vec<(&'static str, stikk_app::Overlay)> = harness::the_nine_prompts();
    cards.extend(harness::writing_cards());
    for (name, overlay) in cards {
        let (mut screen, _channel) = on_a_prompt(overlay);
        let wants = screen.stikk().app().wants_text_input();
        let has_field = screen.stikk().filter().is_some();
        if wants != has_field {
            findings.push(format!(
                "{name}: the program says it takes text ({wants}), the window can answer for a \
                 field ({has_field})"
            ));
        }
        if wants {
            // **And a character typed into it reaches the program**, which is the fact the two
            // lists exist to make true. Two characters, because the defect kept only the last.
            screen.type_char('a');
            screen.type_char('b');
            let held = screen.stikk().filter().unwrap_or("").to_string();
            if !held.ends_with("ab") {
                findings.push(format!(
                    "{name}: two characters typed, and the program holds {held:?}"
                ));
            }
            takes_text.push(name);
        } else {
            takes_none.push(name);
        }
    }
    // **And the typed confirmation**, which is not in either list above: `writing_cards`'s
    // confirmation fixture is tier Three, and only `ThreeTyped` takes a name. It comes from its
    // own preview fixture, as a reader reaches it.
    let (app, _channel) = harness::on_a_remove_key_confirmation();
    let mut screen = drawn(app, TALL);
    if !screen.stikk().app().wants_text_input() {
        findings.push("the typed confirmation: the program says it takes no text".to_string());
    }
    screen.type_char('a');
    screen.type_char('b');
    let held = screen.stikk().filter().unwrap_or("").to_string();
    if !held.ends_with("ab") {
        findings.push(format!(
            "the typed confirmation: two characters typed, and the program holds {held:?}"
        ));
    }
    takes_text.push("the typed confirmation");

    println!(
        "§1: {} cards take text and each keeps what is typed into it; {} take none",
        takes_text.len(),
        takes_none.len()
    );
    assert!(findings.is_empty(), "{}", findings.join("\n"));
    // **Both sides are measured**: a run where no card took text would assert nothing, and one
    // where every card did would mean `wants_text_input` had stopped distinguishing them.
    assert_eq!(
        takes_text.len(),
        10,
        "the nine prompts and the typed confirmation: {takes_text:?}"
    );
    assert!(
        !takes_none.is_empty(),
        "and the cards that take none: {takes_none:?}"
    );
}

/// **The fourteen operations that write** — the five Handoff B measured, and the nine this handoff
/// adds, each with the request its confirmation sends.
///
/// **Fourteen, because `RefWriteConfirmExecute` is three operations.** Twelve request kinds carry
/// a write, and a ref write is a new branch, a new tag or a closed branch — told apart by the
/// program's own `RefWriteKind`, which the result card titles itself from.
fn the_fourteen() -> Vec<Operation> {
    let mut all = the_five();
    all.extend([
        (
            "a commit",
            harness::on_a_commit_confirmation as fn() -> (stikk_app::App, Receiver),
            "CommitConfirmExecute",
        ),
        (
            "an undo",
            harness::on_an_undo_confirmation,
            "UndoConfirmExecute",
        ),
        (
            "a new branch",
            harness::on_a_new_branch_confirmation,
            "RefWriteConfirmExecute",
        ),
        (
            "a new tag",
            harness::on_a_new_tag_confirmation,
            "RefWriteConfirmExecute",
        ),
        (
            "an export",
            harness::on_an_export_confirmation,
            "ExportConfirmExecute",
        ),
        (
            "saving one file",
            harness::on_a_save_file_confirmation,
            "SaveFileConfirmExecute",
        ),
        (
            "saving a block",
            harness::on_a_save_all_confirmation,
            "SaveAllConfirmExecute",
        ),
        (
            "adopting a key",
            harness::on_an_adopt_key_confirmation,
            "TrustAdoptConfirmExecute",
        ),
        (
            "an import",
            harness::on_an_import_confirmation,
            "ImportConfirmExecute",
        ),
    ]);
    all
}

/// **§3, H: each of the fourteen operations, end to end on the fixture backend** — from the screen
/// it opens on, through the prompt it asks on, to the result card drawn.
///
/// **What this adds to Handoff B's run over five.** Nine of the fourteen ask for text first, and a
/// prompt is where this handoff's own work is: each fixture reaches its confirmation by opening
/// the prompt from its screen, typing into it **character by character**, and submitting — so a
/// prompt that lost characters, prefilled nothing, or sent the wrong request would show up here
/// rather than in a test of the prompt alone.
///
/// The five steps, in order: open it from its screen, read the card to its end, confirm (typed for
/// removing a key, with the consent for seal), answer the worker, and **the result card is drawn**.
/// The worker's answer is the shape the real worker sends, built from prikk's own result types.
#[test]
fn each_of_the_fourteen_draws_its_result() {
    let enter = harness::named(iced::keyboard::key::Named::Enter);
    let mut rows = Vec::new();
    for (name, fixture, expected) in the_fourteen() {
        let (app, channel) = fixture();
        let mut screen = drawn(app, TALL);
        assert!(
            screen.stikk().app().seen_whole_card(),
            "{name}: the card was read to its end"
        );
        confirm_through(&mut screen, name, &enter);
        // **The request that left is this operation's own**, named rather than counted: a
        // confirmation that sent some other write would still have emptied the channel.
        let sent = harness::requests(&channel);
        let kinds: Vec<String> = sent.iter().map(|r| format!("{:?}", r.kind)).collect();
        assert!(
            kinds.iter().any(|kind| kind.starts_with(expected)),
            "{name}: the confirmation sent {expected}; it sent {kinds:?}"
        );
        assert!(
            matches!(
                screen.stikk().app().top_card(),
                Some((stikk_app::Overlay::Loading { .. }, _))
            ),
            "{name}: the program waits for the worker: {:?}",
            screen.stikk().app().top_card()
        );
        harness::apply(
            screen.stikk_mut().app_mut_for_test(),
            &sent,
            answer_for(name),
        );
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
        rows.push(format!("| {name} | {expected} | {title:?} |"));
    }
    println!("§3 RECORD — the fourteen, end to end:");
    for row in &rows {
        println!("{row}");
    }
    assert_eq!(rows.len(), 14, "all fourteen ran");
}

/// **A Japanese commit message reaches the program whole** (§3).
///
/// **Why this and not a wider alphabet test.** The window's field is iced's `text_input`, and its
/// own copy of the text is the one the program never sees; what the program gets is whatever
/// `Message::Filter` carries. A message typed in a script whose characters are **three bytes
/// each** is the case where a path that counted bytes where it meant characters, or truncated on a
/// byte boundary, would lose or mangle the text — and `Stikk::filter` does count, because it keeps
/// the common prefix and re-types the rest.
///
/// **Characters, not bytes, and both ways round.** The message is typed one character at a time,
/// and then one character is deleted from the end and retyped — which is the path the prefix
/// arithmetic takes. A run that only set the whole string at once would not touch it.
///
/// The same message reaching **prikk** whole is the real-binary suite's leg, at 0.63 and 0.62,
/// read back from prikk's own history.
#[test]
fn a_japanese_commit_message_reaches_the_program_whole() {
    // **One sentence a reader might actually write**, in three scripts at once: kanji, hiragana,
    // and a halfwidth digit — because a mixed-width line is where a column count drifts.
    let message = "設定ファイルを3つ直しました。";
    assert_eq!(message.chars().count(), 15, "characters a reader counts");
    assert_eq!(message.len(), 43, "bytes the field carries");

    let mut screen = drawn(harness::on_the_commit_message_prompt(), TALL);
    for ch in message.chars() {
        screen.type_char(ch);
    }
    assert_eq!(
        typed_on_the_prompt(&screen),
        message,
        "the message reached the program whole, character by character"
    );

    // **One character off the end and back on**, which is what `Stikk::filter`'s common-prefix
    // arithmetic does on every keystroke: a run that never shortened the text would not exercise
    // the backspace side of it at all.
    let shorter: String = message.chars().take(message.chars().count() - 1).collect();
    let _ = screen
        .stikk_mut()
        .update(crate::Message::Filter(shorter.clone()));
    screen.draw();
    assert_eq!(
        typed_on_the_prompt(&screen),
        shorter,
        "one character deleted leaves the rest whole"
    );
    screen.type_char('。');
    assert_eq!(
        typed_on_the_prompt(&screen),
        message,
        "and retyping it gives the message back"
    );
    println!("§3: {message} reached the program whole, 15 characters in 43 bytes");
}

/// **RFC 086 Handoff B's review v1, C1: stikk's adopt sentence is never drawn under prikk's label.**
///
/// From prikk 0.56 an adopt answers `trust-add-v1` and prints nothing (RFC 063 decision 7). The
/// sentence core counts from that answer -- *"Adopted <id>. This repository now trusts <n>
/// maintainer keys."* -- used to travel in `printed`, and this window draws `printed` under
/// `Label::PrikkReported`. So the reader was told prikk had said what stikk wrote, which is what
/// `C-T2b` and `ER-02` forbid.
///
/// **The drawn texts, not the overlay's**: the claim is about what the window put on screen. The
/// card is read from `harness::writing_cards()`, the one list every guard here reads, so the
/// fixture cannot drift from the matrix's.
///
/// **The run that fails it** is `fails-without.sh`'s C1 case: the sentence put back into `printed`,
/// where this rule finds prikk's label standing over it.
#[test]
fn rfc086c1_the_adopt_stikk_counted_is_drawn_in_stikks_own_voice() {
    let (_, overlay) = harness::writing_cards()
        .into_iter()
        .find(|(name, _)| *name == "a trust write's result, the adopt counted")
        .expect("the adopt card is in the list every guard reads");
    let stikk_app::Overlay::TrustResult {
        printed,
        stikk_said,
        ..
    } = &overlay
    else {
        panic!("the fixture is a trust result");
    };
    assert!(
        printed.is_empty(),
        "prikk printed nothing for this adopt: {printed:?}"
    );
    let said = stikk_said
        .clone()
        .expect("the fixture carries the sentence stikk counted");

    let (app, _channel) = harness::loaded_for_test();
    let mut screen = drawn(app, TALL);
    screen.stikk_mut().push_card_for_test(overlay);
    screen.draw();
    let texts = super::texts_of(&screen);
    // **The wrap collapsed**, as the other drawn-text rules read it: a text's content carries the
    // layout's own line breaks as runs of spaces, and this rule is not about where this font broke.
    let collapse = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    let drawn_texts: Vec<String> = texts.iter().map(|text| collapse(text)).collect();
    assert!(
        drawn_texts.iter().any(|text| text == &collapse(&said)),
        "stikk's sentence is drawn: {drawn_texts:#?}"
    );
    // **And prikk's label is nowhere on this card**: there is nothing of prikk's to head.
    assert!(
        !drawn_texts
            .iter()
            .any(|text| text == crate::words::Label::PrikkReported.word()),
        "no label says prikk reported it: {drawn_texts:#?}"
    );
    println!(
        "review v1 C1 RECORD -- the adopt card's texts: {:?}",
        drawn_texts
            .iter()
            .filter(|text| !text.is_empty())
            .collect::<Vec<_>>()
    );
}
