# RFC 079 — The desktop app writes

**Status.** **Accepted 2026-12-05,** with **Q1, its one question, answered by the project owner: A** (*"A"*), as the
architect recommended. Rule 6 of RFC 069 is amended to match.
[Handoff A](../handoffs/079-the-desktop-app-writes/a-measure-survey-and-merge-handoff-v1.md).
**Handoff A approved 2026-12-05.** F3 was measured as real: a switch, a merge and a seal reached the worker from cards drawn as *"not drawn yet"*, and decision 2 closed it. Decision 9's rule is what the four writers share: stikk refuses, over a stopped run, every write that records the worktree or writes it. Seal does neither, and goes to prikk, on two measurements in Handoff B. [Handoff B](../handoffs/079-the-desktop-app-writes/b-confirm-consent-and-results-handoff-v1.md).
**Handoff B approved 2026-12-06.** Every operation that takes no prompt writes from the window. Both of §0's legs held,
so Seal goes to prikk: a seal over a stopped run leaves the marker and prikk's route as they were, at 0.63 and 0.62.
**The real window found four defects no H test could see,** among them a typed confirmation that couldn't be typed
into. Each now has an H guard with a run that fails it. Decision 6 is amended (below).
[Handoff C](../handoffs/079-the-desktop-app-writes/c-the-text-prompts-handoff-v1.md).
**Handoff C approved 2026-12-07 (v2): RFC 079 is complete for 0.24.0,** and moves to `done/` with it. All 14
operations that write do so from the desktop app, every card is drawn, and the compiler holds it. Two fixes reached the
terminal too: a mistyped name keeps the confirmation open and says why (labelled *declined*, under the field), and a
count says *1 patch*. The trust conflict's entry is its text, so `Enter` does nothing there in either front end.
**Raised by Handoff C, outside this RFC:** a commit's confirmation names neither the files it records (an untracked
file is recorded, and the card says only *"1 untracked"*) nor the message. That's a question for the owner.
**Proposed 2026-12-05** by the architect, as 0.24.0's theme (`.git-exclude/release/0-24-0-scope.md`, revision 2,
authorized by the project owner 2026-12-05: *"Authorized."*).
**Read** on `main` at `a30c1cb`.
**Tracks.**
- RFC 070, which drew the reading screens and the read-only cards, and left the writing cards to this RFC;
- RFC 069, whose rules every card here keeps, with the tests each rule names;
- RFC 067, the program (`stikk-app`) both front ends draw;
- RFC 065, whose M6 and W3 measured Japanese input in the toolkit;
- RFC 078, whose decision 3 is the rule decision 9 extends to Merge.

**Touches.**
- `crates/stikk-gui`: every card;
- `crates/stikk-core`: Merge's guard (decision 9), and any decision Handoff A finds made in a front end (decision 3);
- `crates/stikk-tui`: only to draw core's decisions;
- `crates/stikk-real-binary`: decision 9's legs, and the stopped-run table;
- `CHANGELOG.md`: decision 9 changes the terminal.

**The desktop app stays unpublished** (the scope's decision 1). 0.25.0 publishes it.

## Summary

**The desktop app draws every card the terminal has that writes,** so a reader can commit, seal, merge, switch,
create and close branches, create tags, undo a block, import, export, adopt and remove keys, and save files, from the
window. Every decision these cards make is already in `stikk-core`, so the work is drawing and keys, under RFC 069's
rules.

**Two things come first:**
- **today's build may write behind a card it doesn't draw** (F3). Handoff A measures it, and decision 2 closes it;
- **a decision taken in the terminal's renderer** is moved into core before the desktop app draws it twice
  (decision 3), as RFC 070's Handoff C did for the reading screens.

**And one rule changes for both front ends:** Merge refuses over a checkout or switch that stopped part-way, at every
prikk version (decision 9).

## Findings

### F1 — what is left to draw (`stikk-app/src/overlay.rs`)

`Overlay` has 34 cards. The desktop app draws 11. **The other 23:**
- **3 that ask for a decision:** the confirmation (Tiers Two, Three and Three Typed), the seal's consent, and the
  trust conflict (the security event, which has no confirm at all);
- **9 text prompts:** the commit message, the undo message, the tag message, a ref name (after a fixed prefix), the
  bundle path, the export path, the save path, a public key and a key id;
- **11 result cards:** commit, seal, undo (recorded and stopped), save, trust, export, import, a ref write, switch and
  merge.

**10 of them take typed text:** the 9 prompts, and the confirmation at Tier Three Typed (`App::wants_text_input`,
`app.rs:4163`).

### F2 — the terminal's renderer hasn't been surveyed for decisions

The terminal draws every card in `stikk-tui/src/overlay.rs` (4,160 lines, the read-only cards included). **RFC 070's
Handoff B inventory found claims made in one front end only**, and Handoff C moved them into core before the next card
was built on them. **The writing cards' half of that renderer has never been read for them.**

### F3 — today's build may write behind a card it doesn't draw (unmeasured)

- **The desktop app opens writing cards.** Its keys reach the whole catalog (`keys.rs:154`, `actions::by_letter`),
  and nothing filters the actions that write.
- **It draws each one as a single sentence** (`card.rs:220`, `Say::NotDrawnYet`), **inside the same frame as every
  other card,** with its two reading sensors (`card.rs:52` and `:59`).
- **The program confirms on `Enter` once a confirmation has been read to its end** (`app.rs:1816`), and a one-line
  card is read to its end as soon as it's drawn.

**So a reader may be able to confirm a switch, a merge or a commit they were shown as *"not drawn yet"*.** That's
unmeasured, and the crate's own documentation says the opposite (`lib.rs:20`: *"It opens no card that writes."*). The
app is unpublished and runs only from source, so it has reached no user.

### F4 — `Enter` on a confirmation: two accepted rules disagree

- **RFC 069 rule 6:** *"A card's entry is never a control that starts a change. … On a confirmation, it's 'Back', and
  the confirming control is reached deliberately."*
- **RFC 069 rule 7:** *"The desktop app binds exactly the terminal's keys."* The terminal confirms on `Enter`, once
  the card is read to its end (RFC 013; the reading gate, RFC 067).
- **In iced, a focused button takes `Enter` for itself** (measured in the real window, 2026-11-28: `Enter` on the
  action list closed it, because its way out had focus; `card.rs:114`).

**With "Back" as the entry, `Enter` goes back in the desktop app and confirms in the terminal.** The key sheet, which
both front ends build from one catalog, can't say both. That's Q1.

### F5 — how a card takes text, and one thing to ask about

- **The palette shows the model.** The program holds the text. The field's reports become the program's own
  `Backspace` and `Input` intents, after the prefix they share (`lib.rs:544`), so there is never a second copy of the
  text to drift from.
- **Japanese input works in the toolkit:** RFC 065's M6 (Linux) and W3 (Windows) showed the preedit in the field and
  the committed text reaching the program.
- **`SaveResult` is listed as a text card** (`app.rs:4174`) **but holds no text,** and no typed character changes it
  (`input_char`, `app.rs:4107`). Its commit (`003e126`) doesn't say why. It's `stikk-app`'s, so Handoff A asks
  rather than changes it.

### F6 — Merge doesn't check for a stopped run

- **Commit** (`commit.rs:295`), **Undo** (`undo.rs:964`) **and Switch** (`switch.rs:148`, RFC 078) refuse over a
  checkout or switch that stopped part-way, with prikk's route.
- **Merge doesn't.** `merge_preview` reads the orientation for its guards (`merge.rs:549`), and never reads
  `interrupted_materialization`.
- **prikk's answer** (letter 040 §3.3, 2026-12-05):
  - at 0.63, a merge into the current branch over that branch's stopped switch is meant: it finishes the switch, and
    refuses over a changed file;
  - onto another branch's stopped run, it refuses;
  - below 0.63, a merge over a stopped run cleared its marker and left its files to be committed (0.63's *Fixed*).

## Decisions

### 1. Every card is drawn, and the compiler holds it

- **`card::body` and `card::entry_of` match `Overlay` with no `_` arm.** A card added to the program without a drawing
  then fails to build.
- **`Say::NotDrawnYet` is removed,** and so is the crate documentation's *"It opens no card that writes."*

### 2. A card not drawn is never read

**The first commit, before any card is drawn,** and it holds between the handoffs:
- **a card the desktop app draws as `NotDrawnYet` has no reading sensors,** so the program never takes it as read,
  and `Enter` can't confirm it;
- **the run that fails it is F3's measurement:** at H, open Switch from History, press `Enter` on the card drawn as
  *"not drawn yet"*, and record whether the switch request reaches the worker. **If it does, that's the failing run.
  If it doesn't, record what stopped it,** and keep the test.

It goes when decision 1 removes the last such card.

### 3. One decision, one place, for the writing cards

**Handoff A reads the terminal's renderer for every writing card** (F1's 23) and lists each choice between sentences
that make different claims, or each fact derived in the renderer.
- Each one moves into `stikk-core` as a decision the view carries, and both front ends word it, as RFC 070's Handoff C
  did.
- **The terminal's changed golden frames are named,** each one.
- **A choice that needs `stikk-app` stops and asks,** because the program is shared.

### 4. The confirmation

- **Its entry is its text, not a control** (Q1, answered A). `Enter` there is the program's confirm, held by the
  reading gate as in the terminal. Back and Confirm are each a control reached by Tab, and `Enter` on Back goes back.
- **The reading gate is the terminal's:** nothing confirms until the card is read to its end (rule 8). **RFC 069's
  real-window reading sequence moves here,** onto the commit confirmation at 150 %, as RFC 070 planned.
- **The end sensor's tolerance gets its boundary test** (carried from RFC 070): an end 1 px outside the viewport is
  read, and one 2 px outside isn't.
- **Tiers Two and Three:** a Back control and a Confirm control. **Until the card is read, Confirm says why it can't
  be pressed, beside it** (rule 10: no meaning by hover alone).
- **Tier Three Typed:** the field is the entry. The text to type is shown as an isolated piece (rule 12). Whether what
  was typed matches is the program's check. A declined attempt's sentence is shown in the card, never as a second
  card.

### 5. The seal's consent

- **Unchecked when it opens,** as in the terminal.
- **A checkbox,** whose toggle is the program's own consent intent, by click or by its key.
- **`Enter` confirms nothing while it's unchecked.**
- **The consent's words are core's** (`SEAL_CONSENT_COPY`).

### 6. The trust conflict

**There is nothing on it to approve.** Its way out is its only control, and its entry. Both public keys are isolated
pieces (rule 12), drawn whole.

**Amended 2026-12-06** by the architect, from Handoff B §9 (b): **`Enter` does nothing on it,** and Escape is the way
out. That's the program's decision for both front ends (`App::select`: *"the security event takes no `Enter`"*), and
Handoff B's *"`Enter` closes it"* asked for something else.

### 7. The text prompts

- **One field, for all ten text cards,** built on the palette's model (F5): the program holds the text, and the field
  reports become intents. **Handoff B builds it** for Tier Three Typed, and Handoff C's prompts use it.
- **The field is the card's entry.**
  - `Enter` submits, through the program.
  - Escape closes the card, except during an IME composition (rule 6).
  - A letter never acts as a key while the field has focus.
- **A ref name's prefix is drawn beside the field, and can't be edited,** as in the terminal.
- **A prefilled prompt opens with its suggestion,** with the cursor at its end.
- **Pasting goes through the same path,** so a pasted public key is checked as a typed one is.

**Tests:**
- **(H)** a Japanese commit message reaches the program whole, and reaches prikk whole in the suite;
- **(R)** one IME pass in the real window: a Japanese commit message composed, committed, and shown in History.

### 8. The result cards

- **They're read, so their entry is the way out.**
- **prikk's lines are shown verbatim, each an isolated piece** (rule 12).
- **A switch's two streams stay apart,** as in the terminal.

### 9. Merge refuses over a stopped run, at every prikk version

- **In `merge_preview`, checked first,** as `switch_preview` does since RFC 078: over a stopped run, the card is
  blocked with `interrupted_sentence(routes)`.
- **For every `into`:** the current branch and any other.
- **Why at 0.63 too** (the scope's Q2, authorized):
  - **one rule:** Commit, Undo, Switch and Merge all say the stopped run and give prikk's route;
  - **the card confirms what happens:** at 0.63 the merge would also finish the switch, and the plan the card shows
    may not say so;
  - **below 0.63 the merge is unsafe** (F6);
  - **nothing is lost:** prikk's route finishes the run, and the merge follows.

**Tests:**
- **(unit, core)** into the current branch and into another, over a stopped run;
- **(suite, at 0.63)** prikk's 040 §3.3 state: stikk blocks, and nothing is written;
- **the run that fails it:** today's merge card arms there.

**The other writing cards over a stopped run are measured, not changed.** Handoff A makes a table at 0.63 of what prikk
does with each card's command over a stopped switch: it refuses, or it writes. **A command that writes the worktree,
or the stopped run's ref, without refusing is a finding.** It's reported for the architect's decision, and not fixed
in the handoff.

### 10. Tests, and where each runs

**RFC 070's levels:**
- **H:** headless, every CI run, on all three platforms;
- **R:** the nested compositor, run by the dev team when the code it covers changes;
- **C:** a CI job on a named runner.

**Over every new card:**
- **the H matrix:** four presets, 100 % and 150 %, 1280×720 and 800×600, with Liberation Sans and DejaVu Sans named;
- rule 4's label-fit guard, rule 5's 44 px targets, and rule 3's contrast;
- **rule 6:** each card's entry, focus returning when it closes, Escape from a field, the letter rule, and a held
  `Enter` acting once;
- **rules 11, 12 and 13:** catalog labels, isolates and templates.

**And end to end:**
- **(H)** each of the 14 operations through the desktop app's message path, on the fixture backend: opened, typed
  where it takes text, confirmed, and its result card drawn;
- **(R)** each of the 14 once in the real window, on a scratch repository with prikk 0.63. **Never in a repository of
  the owner's.**

## Q1 — `Enter` on a confirmation (F4): answered A, 2026-12-05

- **A — the terminal's key (recommended).**
  - The confirmation's entry is its text, not a control, so `Enter` there is the program's confirm, held by the
    reading gate exactly as in the terminal.
  - **Back and Confirm are each a control reached by Tab.** `Enter` on Back goes back.
  - **Rule 6's sentence is amended to say so.** A confirmation's entry still starts no change: its text is not a
    control, and the gate decides.
  - **Why:**
    - one key means one thing in both front ends, and in the one key sheet;
    - the terminal has confirmed this way since RFC 013;
    - a startled `Enter` meets the reading gate, and a held one acts once (rule 6).
- **B — rule 6 as written.**
  - The entry is Back, so `Enter` goes back.
  - Confirming is Tab to Confirm and then `Enter`, or a click.
  - **Stricter against a stray `Enter`.** But on this one card the desktop app's `Enter` does the opposite of the
    terminal's, and the key sheet has to say so.

## What this RFC does not do

- **No publishing, packaging or installer:** that's 0.25.0, with RFC 071.
- **No second language.** The multilingual RFC is written during 0.24.0. Rule 13's constraints keep the way open.
- **No new operation,** and none of prikk's new features: they wait until after publishing (the scope's decision 7).
- **No change to `stikk-app`** unless a handoff finds a card can't be drawn without one. Then it stops and asks.

## Evidence plan

| Question | Level | Where |
|---|---|---|
| Can today's build confirm a card it doesn't draw? (F3) | H, first | Handoff A |
| Which writing-card claims are decided in the terminal's renderer? (F2) | reading, with a list | Handoff A |
| What prikk does with each writing card's command over a stopped switch, at 0.63 | suite | Handoff A |
| Why `SaveResult` takes text (F5) | reading, then asked | Handoff A |
| Every RFC 069 rule over every new card | H, R or C, as above | Handoffs B and C |
| Japanese typed through the IME into a commit | R | Handoff C |
| Each of the 14 operations, end to end | H, then R | Handoff C |
| The terminal is unchanged, apart from decisions 3 and 9 | its golden frames and the whole suite | every handoff |

## Delivery

**Three handoffs, each reviewed before the next is issued:**

| Handoff | Delivers |
|---|---|
| **A** | decision 2, with F3's measurement; decision 3's survey and its moves; decision 9, with the stopped-run table; F5's question |
| **B** | decisions 4, 5, 6 and 8: the confirmation, the consent, the trust conflict and the result cards. **Every operation that takes no prompt** (switch, merge, seal, branch close, and removing a key) **then writes from the window** |
| **C** | decision 7, the text prompts and the IME pass; decision 1's end state; the end-to-end passes |

Handoff A is issued when this RFC is accepted.

## Changelog

**For the terminal (0.24.0, Changed):** *"Merge refuses while a checkout or branch switch has stopped part-way, as
Commit, Undo and Switch do, and names prikk's command that finishes it."*

The desktop app is unpublished, so its cards have no changelog entry until 0.25.0.
