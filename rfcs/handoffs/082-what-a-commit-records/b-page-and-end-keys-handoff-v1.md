# Handoff B — RFC 082: page and end keys, and a window that answers at scale (v1)

**Companion to:** [RFC 082](../../accepted/082-what-a-commit-records.md), decision 5 as amended 2026-12-10. The
architect recommended it, and the owner approved it (*"Yes."*).
**Issued** 2026-12-11, with Handoff A v2's approval, against `main` at the commit that issues it. The ceiling is prikk
0.65.

> **What this is.** Handoff A measured the end of a 10,000-row commit card as 9,994 presses away: 179 s in the
> terminal, and 0.97 s a press in the window, about 2.7 hours (v2's figures, at `aecd62c`). §1 measures where the
> window's time goes, before anything is built. §2 to §4 add the keys. §5 brings the window under its bound.
>
> **Copy the report's scripts from `.git-exclude/reports/082-what-a-commit-records/`,** v2's, the newest. Keep
> `fails-without.sh`'s shape: each patch's anchor asserted, the `mustfail` wrapper, and the verdict read by
> `fresh.sh`. **The verdict is the part that matters.** In Handoff A, cases went stale three ways: a revert that no
> longer compiled, a revert of the wrong layer, and a `grep` whose output never arrived. Only the per-case verdict
> noticed.
>
> **New items beside old ones:** run Handoff A v2's doc sweep (a doc block that opens mid-sentence) before you
> submit. Inserting above the last line of another item's doc happened five times in Handoff A.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-core`: `actions.rs`, for the catalog's two new entries and their `Key`s;
> - `crates/stikk-app`: `Intent`, `Effect::Scroll` and the program's choice between scrolling and moving;
> - `crates/stikk-tui`: `keys.rs`, `viewports.rs`, the help sheet, and the golden frames these move;
> - `crates/stikk-gui`: `keys.rs`, `lib.rs` (`act_on`), the card's drawing where §5 needs it, the harness, and
>   `rules.rs`;
> - `CHANGELOG.md`, and a new `.git-exclude/reports/082-page-and-end-keys/`.
>
> **Not sanctioned:**
> - `stikk-prikk`, `stikk-state` and `stikk-model`. **If a step needs one, stop and ask;**
> - **any change to the reading latch** (`stikk_app::Reading`) or to what counts as read. These keys change how
>   quickly a reader reaches the end, never what reaching it means;
> - **the terminal's clipping of seal, switch and merge lists** (RFC 082 F5, carried to a later RFC).

## 1. Measured first: where the window's 0.97 s goes

**Before anything is built,** at Handoff A's 10,000-row card in `records-at-scale.sh`, for one `↓`:
- the time in the program's `handle`, in `view`, and in layout. If the harness can't separate layout from drawing,
  say what it can separate;
- **whether `view` rebuilds the card's 10,000 rows on every key,** and whether iced lays all of them out again;
- **the same for one scroll event,** which §4 adds to the harness.

**Record it as a table in the report.** If the time is in rebuilding and laying out rows nobody changed, §5 has a
target. If it's somewhere else, say where.

## 2. The keys, in the catalog (core)

- **Two catalog entries beside `app.move`** (`actions.rs:372`): `app.page` (Page Up, Page Down) and `app.ends`
  (Home, End), each with a `Key` variant, as `Key::Move` is one entry for two keys. The names are the dev team's if
  better ones exist.
- **Both shortcuts sheets list them,** from the catalog, as they list every key (RFC 069 rule 7). No front end
  writes its own row.
- **The words are the catalog's:** *"Page Up, Page Down: a page at a time"*, *"Home, End: to the start, to the end"*,
  or shorter. Show them in the request.

## 3. The program (stikk-app)

- **`Intent` gains the four keys,** or two variants with a direction, the dev team's choice.
- **`Effect::Scroll` gains how far:** a row (today), a page, or to the edge. For example `by: Step::{Row, Page,
  Edge}`, with `Direction` unchanged. **The program doesn't know a page's height.** The front end turns `Page` into
  rows or pixels, as it already turns `Row` into them.
- **Where these keys scroll:** exactly where the program answers `↑` or `↓` with `Effect::Scroll`, on a card or on a
  screen's text.
  - **Where `↑` and `↓` move a selection** (a list's rows), the four keys do nothing in this handoff. **List each such
    place in the request.** Whether a page key moves a selection by a page is a later decision, not this one.
- **End stops at the last row of the text.** Moving from the end into a card's actions stays `↓`'s, as today. End
  never moves focus into the actions.
- **A text field that has focus keeps Home and End** for its own text: the commit message, a typed confirmation, and
  every other text prompt. **Page Up and Page Down still scroll the card** around a typed confirmation's field.
  - Say which prompts exist, and what each one does with Home and End today in each front end. If a terminal prompt
    ignores them today, it still keeps them: this handoff doesn't teach a prompt new editing keys.

## 4. The front ends

**Terminal** (`viewports.rs`, `keys.rs`):
- **A page is the visible height less one row,** so one row of context stays on screen. It's clamped by the next
  draw, as a row is today.
- **End sets the offset past the end,** and the next draw clamps it to the last row. The draw then reports the
  reading as usual. **Home sets it to 0.**
- `keys.rs` maps crossterm's `PageUp`, `PageDown`, `Home` and `End`.

**Window** (`lib.rs` `act_on`, `keys.rs`):
- **A page is the scrollable's visible height less one line height.** Take the height from the viewport iced reports
  for that scrollable, never from the window's size.
- **End and Home use iced's own snap to the end and to the start** of the card's or body's scrollable (`CARD_SCROLL`,
  `BODY_SCROLL`).
- **Say what Snora's or iced's scrollable already does with these keys** when it has focus. If it handles them
  itself, the window must not scroll twice for one press.
- **The harness gains a scroll event** (a wheel step), so §5's bound covers the pointer and §1 can measure it.

## 5. The window within 100 ms per event at 10,000 rows

**The bound:** each key or scroll event on Handoff A's 10,000-row commit card is answered within **100 ms**, in the
debug build `records-at-scale.sh` uses, measured by that script.
- **First, from §1's table,** propose the change in the request's draft or in a short note to the architect before
  building it, **if it changes how the card is built**: for example, rows laid out lazily, or a cached element. A
  change that only stops rebuilding what didn't change can go ahead.
- **Nothing the reader sees may change:** every row is still drawn whole, in order, through the same treatment.
  Handoff A's window rules over the card must pass unchanged.
- **If 100 ms can't be met** without dropping rows or weakening the gate, stop and report the best measured figure
  and why. The bound is the architect's proposal, not a measurement, and a measured reason can move it.
- **Opening the card** (1.08 s in Handoff A v2) is measured again and reported. It isn't bound here.

## 6. Tests

- **(unit, program)** each key's `Effect` on a card, on a screen's text, and none on a selectable list. Home and End
  inside a focused text field reach the field, not the card. **The run that fails it:** End mapped to `Row`.
- **(unit, terminal)** a page moves the visible height less one. End then a draw reports the end. Home returns to 0.
- **(H, window)** across the theme × size matrix: End on a card taller than the window makes Confirm available after
  one press. Page Down moves one visible height less one line. Home returns.
  - **The run that fails it:** End sent as one line.
- **(H, window)** a 10,000-row card: End, Page Down and one scroll event, each within §5's bound, printed by
  `records-at-scale.sh`.
- **(H, both)** a typed confirmation's field keeps Home and End.
- **(golden frames, terminal)** the help sheet, at the four sizes and five palettes. Name the frames that moved.
- **`fails-without.sh`** covers each of the above, in the v1 shape.

## 7. Gates

- **The full set once before the push**, as Handoff A's review v1 §2.5 set it:
  - gate 3 excludes `stikk-gui`;
  - the Noto Sans run tests `stikk-gui` at +1.88 with no `--lib`;
  - the DejaVu Sans run is unchanged.
- **The rustdoc gate, never exempted.** Read `cargo doc` for every item whose doc you touch.
- **The suite at 0.65 and 0.64, green.** These keys don't touch prikk, so a change in the suite is a finding.
- **`cargo public-api diff`** over this handoff's base. **Name its Breaking rows from the diff:** `Effect::Scroll`
  and `Intent` are `stikk-app`'s public types.
- **`CHANGELOG.md`:** the keys, under `## Unreleased`, with the Breaking rows the diff names.

## 8. Submit

`.git-exclude/review-request/082-page-and-end-keys-b/review-request-v1.md`:
- §1's table;
- where the four keys do nothing (§3);
- each text prompt's Home and End (§3);
- what iced or Snora already did with the keys (§4);
- §5's numbers before and after, and opening the card;
- the public-API rows;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from `gh run view`'s conclusions. If your session
refuses a push, say so, and don't commit on top of it.
