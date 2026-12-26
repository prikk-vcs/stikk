# Handoff B — RFC 086: a trust write is confirmed against the keys its card showed (v1)

**Companion to:** [RFC 086](../../accepted/086-prikk-0-69-rebaseline.md), decision 6, from the **third amendment**
(accepted 2026-12-26), and decision 5's race. Finding F10 is the reason.
**Issued** 2026-12-26, against `main` at the commit that issues it. Handoff A was approved the same day (review
result v2), so the ceiling is prikk 0.70 and the suite's three ceilings are installed.
**Taken after RFC 085 Handoff A v2,** which is yours already. **RFC 087's handoff (Snora 0.76) follows this one, then
RFC 080's.**

> **What this is.** A trust write raced by another process between its card and Confirm runs anyway today. The card
> is headed *" Trust changed "* over prikk's *"nothing to do: …"* (F10). §1 adds the check at Confirm, §2 the heading
> that says what stikk's reads show, §3 the adopt line, and §4 decision 5's race.
>
> **Your report:** `.git-exclude/reports/086-prikk-0-69-rebaseline-b/`. Copy the scripts from Handoff A's report,
> `086-prikk-0-69-rebaseline/`, and fix every header label. §0 says what changes in them.
>
> **The architect's measurement** is `086-prikk-0-69-rebaseline/architect/m70-trust.sh`, with its record
> `m70-trust.txt` (T1 to T6), on prikk 0.70.0. Read it, and never edit it.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-model`: `StaleCause::Trust`, and its `Display` words;
> - `crates/stikk-core`: `trust.rs` (both confirmations, the token, `written`, `adopted_line`), and `present.rs`'s
>   stale headline and explanation;
> - `crates/stikk-app`: `Overlay::TrustResult` and its title, and the trust token's type wherever it's held
>   (`app.rs`'s `PendingTrust`, `worker.rs`);
> - `crates/stikk-tui` and `crates/stikk-gui`: only where §2's title reaches them, and their tests and fixtures;
> - `crates/stikk-real-binary`;
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - the change token (`Prikk::change_token`). RFC 086 decision 6 keeps trust out of it;
> - reading `trust_tip`, or any of prikk's sentences, to decide anything;
> - the cards before Confirm, and what they block;
> - moving the adopt's key id and public key into the token. They're passed as today. If you think they should move,
>   say so in the request, and don't do it here;
> - `stikk-state`, the floor, the workflows, and `.git-exclude/projects/prikk` (read-only).

## 0. Carried from Handoff A's reviews

- **`gates.sh` runs `literal_guard` as a step of its own:**
  `cargo +1.88 test -p stikk-real-binary --test literal_guard`. It costs a second, and it is the one check that sees a
  lost `\` line continuation (review v2 §2). **Any narrowed re-run in this handoff runs it too** whenever a string
  literal changes.
- **`suite.sh` keeps a green run's record** under its own name, as it keeps a failing one (review v1 §3.5).
- **`gates.sh` reads `fonts.sh`'s two records,** green and fresh at `HEAD`, instead of running the window suite twice
  more (review v1 §3.6).
- **`real-binary.yml`'s two maker binaries stay carried.** This handoff doesn't touch that workflow.

## 1. At Confirm, a trust write re-reads the trusted keys (decision 6, point 1)

- **A token of its own,** as commit's `CommitToken` holds its previewed view (`commit.rs:194`). It holds the
  `PreviewToken` and **the `TrustedKeys` the card was built from**, both private. It forwards `judge_evidence` as
  `CommitToken` does. `AdoptPreview::Ready` and `RemovePreview::Ready` carry it, and the two confirmations take it.
  Both previews already read the list (`trusted_keys`), so the card's list is that read, not a second one.
- **Inside `execute`, just before the write,** re-read `trusted_keys` and compare it with the token's list: every
  key's id, public key and defect, in prikk's order (`TrustedKeys`'s own equality).
  - **Different:** `StikkError::Stale` with `StaleCause::Trust`. **prikk's write isn't called.**
  - **The read fails:** its error, and no write. This replaces `remove_confirm_and_execute`'s separate read with
    `.ok()` (`trust.rs:1483`). The removed key's public key now comes from this one read.
- **stikk's words for the new cause,** in `present.rs` beside the other two, exactly as RFC 086 decision 6 gives them:
  - headline: *": the trusted keys changed since this was last previewed."*
  - explanation: *"The keys this repository trusts aren't the ones this preview listed: a key was adopted, removed or
    retired since. Nothing was written. Previewing again shows what this change would do now, which is the only safe
    way forward."*
  - `stikk-model`'s `Display` for the cause: *"the trusted keys"*.
- **The next step is the one the other causes offer:** preview again. Check that it reopens the trust card for the
  same row and doesn't fall back to a generic one. If it doesn't, say so before changing anything.

## 2. The result's heading says what stikk's reads show (decision 6, point 2)

- **Core decides.** `TrustWriteResult` gains a field that says whether the list changed: the read in §1 compared
  with the one `written` already makes after the write (`trust.rs:1531`). Name it for what it is.
- **When nothing changed,** `see_verify` and `also_trusted_as` are `None`. stikk adds nothing of its own, and prikk's
  lines are shown whole, as always.
- **One title,** in `stikk-app`'s `Overlay::title()`: *" Trust changed "* or *" Trust unchanged "*, from the field
  `Overlay::TrustResult` carries.
- **The terminal holds its own copy of the title today** (`stikk-tui/src/overlay.rs:2945`, `title: " Trust changed "`),
  while the window reads `Overlay::title()` (`stikk-gui/src/card.rs:76`). That is the defect Handoff A fixed for the
  left-out heading: **the terminal's panel takes the title from `Overlay::title()`,** and no copy is left. Grep both
  front ends for `Trust changed` and show the result.

## 3. An adopt that added nothing says so (decision 6, point 3)

`adopted_line` (`trust.rs:1458`) reads `TrustAdded::newly_added`:
- `true`: *"Adopted <id>. This repository now trusts <n> maintainer keys."* (unchanged);
- `false`: *"<id> was already adopted. This repository trusts <n> maintainer keys."*

The id is interpolated as the line does today.

## 4. Decision 5's race

Handoff A's adopt-race leg expects prikk's refusal under `PRIKK_REFUSED_ADOPT`. **It now expects stale,** with the
trust cause, and prikk's refusal stays only for the instant between stikk's read and prikk's write. Keep the leg's
record of the key list after Confirm.

## 5. Tests

- **(core, scripted backend):**
  - the list changed between the card and Confirm, for adopt and for remove: stale with the trust cause, and **no
    write asked of the backend**. This is where "prikk isn't run" is proved;
  - the read before the write fails: its error, and no write asked;
  - a write after which the list is equal: unchanged, no Verify pointer, no notice. One after which it differs:
    changed, with the pointer on a removal;
  - an adopt with `newly_added` `false`: §3's line;
  - the stale headline and explanation for each of the three causes, so the new words can't drift into another's.
- **(suite, 0.70, 0.68 and 0.67):**
  - **the remove race:** the id removed in another process between the card and Confirm. Stale, with stikk's words,
    and the key list after Confirm is what the other process left;
  - **the adopt race, same id:** the key adopted under the same id in another process. Stale;
  - **the adopt race, another id:** stale at every version. At 0.67, prikk itself would have adopted a second id, so
    record that the check is what stops it there;
  - **a plain adopt and a plain remove:** *" Trust changed "*, with the pointer on the removal, as today.
- **(both front ends):**
  - the *" Trust unchanged "* card and the trust-cause stale card in the terminal's golden frames;
  - both in the window's fixtures, so every theme-by-size rule draws them, and the sentence rules read their words
    whole. **Each new sentence is drawn by at least one rule;** say which;
  - the terminal's title read from `Overlay::title()` (§2).
- **The runs that fail it,** in `fails-without.sh`:
  - §1's comparison removed: the remove race reaches prikk, and the card reads *" Trust changed "* over *"nothing to
    do: …"*. That's F10's own record;
  - §2's field ignored by the title: the unchanged card reads *" Trust changed "*;
  - §3's branch removed: the line says *"Adopted"* for `newly_added` `false`;
  - the terminal's copy of the title put back with the old words: its test fails.

## 6. Gates, and the public API

- **All gates once before the push,** the rustdoc gate included (never exempted), `rfc_index`, `literal_guard` as its
  own step (§0), and the records' freshness.
- **The window suite in both fonts,** because the window says new words.
- **The suite at 0.70, 0.68 and 0.67, green,** with `suite.sh`'s own exit status shown.
- **`cargo public-api diff`** for every published crate, against `7d4abe9` for this handoff's rows alone, and against
  0.23.0. Expect:
  - `StaleCause::Trust`;
  - `TrustWriteResult`'s new field, and `Overlay::TrustResult`'s;
  - the token type, and the `Ready` variants and confirmation signatures that carry it.

  State each Breaking row from the diff, not from this list.
- **`CHANGELOG.md`:** RFC 086's *Changelog* line for the third amendment, under `## Unreleased`. `git diff` the file's
  `^## ` lines against `main`, and show the result.

## 7. Submit

`.git-exclude/review-request/086-prikk-0-69-rebaseline-b/review-request-v1.md`:
- §1's token and check, and where the next step leads (§1's last point);
- §2's field, the title, and the grep for `Trust changed`;
- the suite's three races and the plain writes at three ceilings, with the cards' words verbatim;
- which rule draws each new sentence, in both front ends;
- every failing run, with its verdict, and `fresh.sh`'s;
- the public-API rows of this handoff;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.
