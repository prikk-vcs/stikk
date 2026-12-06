# Handoff C — RFC 079: the text prompts, and every card drawn (v1)

**Companion to:** [RFC 079](../../accepted/079-the-desktop-app-writes.md). Handoff B was approved 2026-12-06.
**Issued** 2026-12-06.

> **What this is.** Decision 7's nine text prompts, so that **all 14 operations write from the window**, and decision
> 1's end state: every card drawn, and the compiler holding it. First, §0 carries what Handoff B's review left open
> (`.git-exclude/reviewed/079-the-desktop-app-writes-b/review-result-v1.md`, §1 and §2 (d), (e)).
>
> **prikk 0.63 is the ceiling for this handoff.** 0.64.0 is out, and its re-baseline is its own RFC (081, proposed).
> Every suite run and every real-window pass here uses 0.63 and 0.62, as Handoff B did.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-gui`: the nine prompts, decision 1's end state, and their tests;
> - **`crates/stikk-app`, for §0.4 only;**
> - `crates/stikk-core`: §0.4's judgment and §0.5's count kind;
> - `crates/stikk-tui`: drawing §0.4's sentence and §0.5's kind, and nothing else;
> - `crates/stikk-gui-design`: **only if a prompt can't be drawn without it.** Say which function, and why, in §9 of
>   the request;
> - `crates/stikk-real-binary`: §3's Japanese commit leg;
> - `CHANGELOG.md`;
> - a new `.git-exclude/reports/079-the-desktop-app-writes-c/`.
>
> **Not sanctioned:**
> - any other change to `stikk-app`. **If a prompt can't be drawn without one, stop and ask;**
> - anything prikk 0.64 changes (RFC 081's);
> - the release workflows, and `.git-exclude/projects/prikk` (read-only).

## 0. First: what Handoff B's review carried

### 0.1 The entry-and-focus test asserts where focus is

`every_writing_cards_entry_and_focus_return` passes any card that draws a control, whatever has focus (the
`|| !controls.is_empty()` half).
- **Assert that focus is on the entry** where the entry names a control, and **on nothing** where it names none.
- **The run that fails it:** `entry_of` answering a different control for one card, and the window not focusing the
  entry at all.
- The nine prompts join it in §2.

### 0.2 §3's record, recorded

- **Before `Enter`, assert that focus is on the checkbox.** Otherwise the test measures `Enter` with focus elsewhere.
- **Put the `§3 RECORD` line in the request verbatim,** from a run with `--nocapture`, kept in `evidence/`.

### 0.3 `Enter` and `Space` on each focused control

**Measure, at H, what each key does with focus on each kind of control the cards draw:**
- Back, on a confirmation;
- Confirm, unread (nothing to press) and read;
- the checkbox (0.2's record);
- Close (`CARD_EXIT`), on a result card;
- Close, on the trust conflict;
- the field, on a prompt and on the typed confirmation.

**A table in the request:** the control, the key, what reached the program, what reached the worker, and the card on
top afterwards.

**What must hold:**
- **Confirm writes only under the program's gate.**
- **Nothing on the trust conflict closes it on `Enter`.** The program decided that once for both front ends. **If the
  focused Close takes `Enter`, that's a finding: stop and report it.**
- **Whatever Back does, it's the same on every confirmation.** If `Enter` doesn't press it, correct `card.rs`'s comment
  (*"iced's own button behaviour"*) to say what was measured.

**And one row in the R pass:** `Enter` on Back, and on a result card's Close, in the real window.

### 0.4 A mistyped name keeps the card open, and says why

**Today:** each `submit_*_confirmation` pops the card, then sends the request. Core declines a wrong name in the
worker, and there's no card left to show it on. RFC 013 §4 and the `error` field's own doc say it is shown in place.
Both front ends have the defect.

**The shape:**
- **Core's judgment of the evidence becomes one public function,** and `confirm` (`confirm.rs:715`) calls it, so
  there's still one judgment. It answers with the `Declined` sentence core already writes.
- **The program asks it before the token leaves,** in every submit whose tier can be `ThreeTyped`. On a decline:
  - the card stays open;
  - what was typed stays in the field;
  - `error` holds core's sentence;
  - **nothing is sent.**
- **`confirm` still judges in the worker,** so the gate doesn't depend on a front end asking first.
- **Unread is unchanged:** the program's latch already stops `Enter` there.

**If this needs more than that** (a token the program can't keep, for example), **stop and ask.**

**Tests:**
- **(unit, core)** the function's cases (an empty name, a wrong name, the right one), and `confirm` declining through
  it;
- **(program)** for each category that takes a typed name: a wrong name keeps the card with core's sentence and sends
  nothing; correcting it then sends the request;
- **(terminal)** the sentence drawn in the card. Name each golden frame that changes;
- **(H)** the same in the window, at the matrix's sizes;
- **the run that fails it:** today's pop-then-send.

**Changelog, Fixed:** *"A confirmation that asks you to type a name no longer closes when the name is wrong: it stays
open, keeps what you typed, and says why."*

### 0.5 A count says *1 patch*

`confirm::Summary::counts` is `Vec<(&'static str, u64)>`, and both front ends write `{count} {label}`. The seal's
card says *1 patches*.
- **Core answers with a kind:** patches, written, deleted. That's every label it hands out today.
- **Each front end words the kind with its number,** with no `_` arm: *1 patch*, *2 patches*. The window's words go
  through `Say`, as rule 13 requires.
- **Tests:**
  - **(unit, core)** each operation's kinds;
  - **(terminal)** 1 and 2 of each kind;
  - **(H)** the same through `Say`;
  - **the run that fails it:** a count of 1 drawn with the plural.
- **The Breaking row is computed from the diff.**
- **Changelog, Fixed:** the terminal's seal card.

## 1. The nine prompts (decision 7)

**The prompts:** CommitMessage, UndoMessage, TagMessage, RefName, BundlePath, ExportPath, SavePath, TrustPublicKey
and TrustKeyId. **Each uses the one field Handoff B built.** The field's own defect (characters lost between messages)
is fixed and guarded, so keep its character-by-character test running over every prompt.
- **The field is the card's entry.**
  - `Enter` submits, through the program.
  - Escape closes the card, **except during an IME composition** (rule 6).
  - **A letter never acts as a key while the field has focus.**
- **A ref name's prefix is drawn beside the field and can't be edited,** as in the terminal.
- **A prefilled prompt opens with its suggestion, with the cursor at its end:** every prompt the program prefills,
  the key id prefilled from the public key among them.
- **Pasting goes through the same path,** so a pasted public key is checked exactly as a typed one is.
- **Every claim a prompt makes is the program's or core's,** matched with no `_` arm and worded through `Say` in the
  terminal's words (rule 11):
  - `MessageFate`;
  - `RefNameKind`;
  - `SavePathKind`;
  - `KeyIdTyped`;
  - `RefWriteKind`;
  - anything else Handoff A's survey listed for these cards.
- **Every value is an isolated piece** (rule 12), and wraps (`card::id_text`).

## 2. Decision 1's end state

- **`card::body` and `card::entry_of` match `Overlay` with no `_` arm, and no `NotDrawnYet` arm.**
- **`Say::NotDrawnYet` is removed,** and so is the crate documentation's sentence about cards not drawn.
- **Decision 2 goes with the last such card:** the `drawn` flag and its two tests. Say in the request what replaced
  their guarantee: the compiler.
- **The run that fails it:** a variant added to `Overlay` with no drawing doesn't build. Show the compiler's message.

## 3. Tests, and where each runs

- **(H) the matrix** over the nine: four presets × 100 % and 150 % × 1280×720 and 800×600, in Liberation Sans and DejaVu
  Sans. Rules 3, 4 and 5, and the guards Handoff B added (no placeholder drawn, nothing labelled with nothing, every
  value wraps).
- **(H) rule 6** for each prompt:
  - the entry and focus return (0.1's stronger form);
  - Escape from the field;
  - Escape during a composition, which doesn't close the card;
  - the letter rule;
  - a held `Enter` submits once.
- **(H) rules 11, 12 and 13** over the nine.
- **(H) Japanese:** a Japanese commit message reaches the program whole.
- **(suite, at 0.63 and 0.62) the same message reaches prikk whole:** committed through stikk, then read back from
  prikk's own history, byte for byte.
- **(H) end to end, all 14 operations,** on the fixture backend: opened from its screen, typed where it takes text,
  read to its end, confirmed, the worker answered, and **its result card drawn.** The five from Handoff B stay in it.
- **(R)** in the nested compositor (copy RFC 070's session scripts into this report), on a scratch repository with
  prikk 0.63. **Never a repository of the owner's.**
  - **each of the 14 once,** by keyboard;
  - **one IME pass:** a Japanese commit message composed, committed, and **shown in History.** RFC 065 M6 is the
    method on Linux. Say which input method ran, and read the capture for its words;
  - **rule 8's reading sequence on the commit confirmation,** carried from Handoff B: longer than the window at 150 %;
  - **0.3's row,** and **0.4's decline**: a wrong name typed, the card still open with core's sentence, then the right
    name.

## 4. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The suite at 0.63 and 0.62, green.**
- **`cargo public-api diff`** against 0.23.0 for every published crate, with this handoff's rows kept apart. **Compute
  the Breaking rows from the diff.**
- **Watch CI with `gh run watch <id> -i 60`,** one watcher at a time.

## 5. Submit

`.git-exclude/review-request/079-the-desktop-app-writes-c/review-request-v1.md`, with:
- **§0, each item with its failing run,** and 0.3's table;
- each prompt's tests, and decision 1's compiler message;
- the R pass, the IME pass and the reading sequence, with their captures, **read for their words;**
- the public-API diff;
- **every commit in the table,** checked against `git log`;
- **anything outside the sanctioned list, raised in §9** (a manifest feature included);
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If your session refuses a push, say so, and don't commit on top of
it.
