# Handoff B — RFC 079: the confirmation, the consent, and the results (v1)

**Companion to:** [RFC 079](../../accepted/079-the-desktop-app-writes.md). Handoff A was approved 2026-12-05.
**Issued** 2026-12-05.

> **What this is.** Decisions 4, 5, 6 and 8, so that **every operation that takes no prompt writes from the window**:
> switch, merge, seal, branch close, and removing a key. It also carries Handoff A's review §8: two measurements, and
> three small changes. The text prompts are Handoff C's.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-gui`: the cards below, the one text field (decision 7's, first used here), and their tests;
> - **`crates/stikk-app`, for §1 only;**
> - `crates/stikk-core`: §1's typed answer for the Saved card;
> - `crates/stikk-tui`: §1's two changes, and drawing core's type;
> - `crates/stikk-real-binary`: §0's two legs;
> - `CHANGELOG.md`;
> - a new `.git-exclude/reports/079-the-desktop-app-writes-b/`.
>
> **Not sanctioned:**
> - the text prompts (Handoff C);
> - any other change to `stikk-app`. **If a card can't be drawn without one, stop and ask;**
> - the release workflows, and `.git-exclude/projects/prikk` (read-only).

## 0. Read first, and measure first

- **RFC 079,** and **Handoff A's review result**
  (`.git-exclude/reviewed/079-the-desktop-app-writes-a/review-result-v1.md`), §8.
- **RFC 069 rule 6 as amended** (a confirmation's entry is its text), and **rule 8.**
- **RFC 070 Handoff D**: the card frame, the entries, and the read-only cards this handoff sits beside.

**Two legs in the suite, before any card** (the review's §8.1). Seal goes to prikk only if both hold:
1. **At 0.63, over Handoff A's state 1** (a stopped switch of the current branch, with a queue): seal through stikk,
   then **prikk's route**. Record:
   - the route's exit code;
   - whether the marker is gone;
   - `status`, which should be clean;
   - the branch's state, which should be the same before and after the seal.
2. **At 0.62, the same seal over the same state:** **whether the marker is still there** afterwards.

**If either fails, stop and report it.** That's a finding, and Seal then joins the four, which is the architect's
change to the RFC, not this handoff's.

## 1. Handoff A's review §8: three changes

1. **`SaveResult` leaves `wants_text_input`** (`stikk-app/src/app.rs:4174`).
   - **The run that fails it:** Handoff A's §5.2 table, `q` on the Saved card. Today the card stays open; after the
     change it closes.
2. **The Saved card carries its result and its cautions apart.**
   - Core answers with a type: the result sentence, and its cautions.
   - `Overlay::SaveResult` holds that type, not a flat `Vec<String>`.
   - Both front ends draw from it, and **no line's position decides anything.**
   - **Tests:**
     - **(unit, core)** a save with no caution, and one with a caution;
     - **(terminal)** the caution drawn as one, by its kind;
     - **the run that fails it:** a caution moved to the first line, which today's renderer draws as the result.
   - **The Breaking rows are computed from the diff.**
3. **The terminal's commit and undo result cards take their title from `overlay.title()`.** The next step stays as
   it is.

## 2. The confirmation (decision 4)

- **Its entry is its text, not a control** (Q1). Nothing has focus when it opens, so `Enter` reaches the program, and
  the program confirms only when the card has been read to its end.
- **Back and Confirm are each a control, reached by Tab.** `Enter` on Back goes back, and `Enter` on Confirm is the
  program's confirm, under the same gate.
- **Until the card is read, Confirm can't be pressed, and the reason is written beside it,** in the catalog's words
  (rule 10).
- **Tier Three Typed:**
  - its field is the entry, and it's **decision 7's one field**, built here so Handoff C's prompts use it;
  - the text to type is shown as an isolated piece (rule 12);
  - a declined attempt's sentence is shown in the card.
- **Everything the terminal's confirmation draws is drawn,** from the same summary, through `Say`:
  - the operation;
  - the labelled ids;
  - the counts;
  - the file plan, by `PlanKind`;
  - the capability;
  - the key claim;
  - the consequence;
  - prikk's plan, verbatim.
- **Tests:**
  - **(H) the gate:** for each of the five operations, `Enter` on an unread confirmation sends nothing, and on the
    card read to its end sends that operation's `*ConfirmExecute`;
  - **(H) the end sensor's boundary** (carried from RFC 070): an end 1 px outside the viewport is read, and one 2 px
    outside isn't;
  - **(H)** a held `Enter` confirms once;
  - **(H)** Escape from the typed field closes the card;
  - **(H)** Confirm's reason is beside it while the card is unread, and gone once it's read.
  - **The run that fails the gate:** decision 2 removed, as Handoff A ran it. Keep that case in the report's
    `fails-without.sh`.

## 3. The seal's consent (decision 5)

- **Its entry is its text, as the confirmation's.** The checkbox is a control reached by Tab.
- **The checkbox is unchecked when the card opens.** A click, or the catalog's own consent key from anywhere on the
  card, toggles it through the program's intent. The window holds no copy of it.
- **`Enter` confirms nothing while it's unchecked.**
- **The words are core's** (`SEAL_CONSENT_COPY`).
- **Tests (H):**
  - `Enter` while unchecked sends nothing;
  - checked, then `Enter`, sends `SealConfirmExecute`;
  - a click and the key both toggle it.
  - **Measure what iced does with `Enter` on a focused checkbox,** and record it. Whatever it does, `Enter` there
    must not confirm a consent that isn't checked.

## 4. The trust conflict (decision 6)

- **Its way out is its only control, and its entry.**
- **Both public keys are drawn whole, as isolated pieces.**
- **Test (H):** `Enter` on it closes it and sends nothing.

## 5. The result cards (decision 8)

**All eleven:** commit, seal, undo recorded, undo stopped, save, trust, export, import, a ref write, switch, merge.
- **Each is read, so its entry is its way out.**
- **prikk's lines are shown verbatim,** each as an isolated piece.
- **A switch's two streams stay apart.**
- **The stopped undo** draws core's `ChangedBeforeTheStop`.
- **The Saved card** draws §1.2's type.

## 6. Decision 2, as the cards arrive

- **The list of cards not drawn shrinks** to Handoff C's ten prompts. Decision 2's two tests keep running over what
  is left.
- **Decision 1's two matches keep their `NotDrawnYet` arm** until C.

## 7. Tests, and where each runs

- **(H) the matrix** over every new card: four presets × 100 % and 150 % × 1280×720 and 800×600, with Liberation Sans
  and DejaVu Sans named. Rules 3, 4 and 5 as RFC 070 ran them.
- **(H)** rule 6's entry and focus return for each new card, and rules 11, 12 and 13.
- **(H) end to end,** for each of the five operations on the fixture backend:
  1. open it from its screen;
  2. read the card to its end;
  3. confirm (typed for removing a key, with the consent for seal);
  4. answer the worker;
  5. **its result card is drawn.**
- **(R)** in the nested compositor (copy RFC 070's session scripts into this report), on a scratch repository with
  prikk 0.63, **never a repository of the owner's**:
  - one keyboard pass through the five;
  - **rule 8's reading sequence on a confirmation longer than the window at 150 %:** a switch whose file plan doesn't
    fit. The commit confirmation's pass is Handoff C's, once its prompt is drawn.
- **(C) rule 8's Windows test:** open straight onto that long confirmation at 250 %, log the four sizes, and assert
  that no `seen` arrives before they agree. **If RFC 070 ran it on a read-only card, run it here on the confirmation.**
  If the runner can't do it, say what was measured instead.

## 8. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.63 and 0.62, green.**
- **`cargo public-api diff`** against 0.23.0 for every published crate, with this handoff's rows kept apart from the
  earlier ones. **Compute the Breaking rows from the diff.**

## 9. Submit

`.git-exclude/review-request/079-the-desktop-app-writes-b/review-request-v1.md`, with:
- §0's two legs, verbatim;
- §1's three changes, each with its failing run;
- each card's tests;
- the R pass and the reading sequence, with their captures, **read for their words;**
- the C test, or what stood in for it;
- the public-API diff;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.
