# Handoff B — RFC 070: the reading screens, and zoom (v1)

**Companion to:** [RFC 070](../../accepted/070-stikk-gui-the-crate-and-its-reading-screens.md), building
[RFC 069](../../accepted/069-the-desktop-apps-design-rules.md)'s rules.
**Issued** 2026-11-29, with Handoff A's approval. **0.23.0 increment 2, the second of three handoffs.** C is issued
after this one is reviewed.

> **What this is:**
> - **first, five items carried from Handoff A's review** (§1);
> - **zoom,** and where the desktop's choices are kept (§2, §3);
> - **the nine reading screens** RFC 070 decision 9 gives B (§4).
>
> **Every RFC 069 rule A's suite checks extends to every new screen.** Each new test that should fail today is shown
> failing first.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step, from the
> start.
>
> **Sanctioned:**
> - `crates/stikk-gui/`, `crates/stikk-gui-design/`;
> - `crates/stikk-core`, only for:
>   - §1.1's text module;
>   - §1.2's test helper;
>   - §2's three catalog entries and the mark that keeps them out of the terminal;
> - `crates/stikk-tui`, only for §1.1's re-exports, and for §2 if the terminal needs a line to skip the desktop's
>   entries;
> - `crates/stikk-prikk`, only for §1.2's test helper;
> - `crates/stikk-state`, only for §3's key and writer;
> - `.github/workflows/ci.yml`, only for §1.4's step;
> - `CHANGELOG.md`, `docs/src/contributing/`, and `.git-exclude/reports/070-stikk-gui/`.
>
> **Not sanctioned:**
> - `stikk-app`. **If a screen can't be drawn without changing it, stop and ask:** the program is shared;
> - any writing card. An action that opens one keeps A's behaviour;
> - the release workflows.

## 0. Read first

- **Handoff A's two review results,** `.git-exclude/reviewed/070-stikk-gui-the-crate-and-its-reading-screens-a/`.
  §3 of v1 is this handoff's §1.
- **RFC 069 rules 5 and 8,** and A's request v1 §1, *"What 250 % actually measured"*: iced multiplies the launch size
  by the app's scale.
- **RFC 036** (the two text rules) and **RFC 067 decision 6** (why ratatui stays in `stikk-tui`).
- **`stikk-state/src/config.rs`:**
  - the file is user-authored;
  - an unknown key is kept and warned about;
  - nothing writes it today.

## 1. Carried from Handoff A's review (first, one commit each)

### 1.1 The two text rules, in one place

- **Move** `inert`, `identifier` and `compose` from `stikk-tui/src/text.rs` into **`stikk_core::text`**, beside
  `Piece`, with their tests.
- **`stikk-tui`** keeps them as `pub use stikk_core::text::{inert, identifier, compose}`, so its public API doesn't
  change. Its wrapping functions stay where they are.
- **`stikk-gui`** calls `stikk_core::text`, and its own `text.rs` keeps only what's the window's: the isolates, through
  the design crate.
- **Tests:**
  - the moved tests pass in their new home;
  - `stikk-tui`'s 447 tests and golden frames are unchanged;
  - `cargo public-api diff` shows `stikk-tui`'s API unchanged and `stikk-core`'s grown.

### 1.2 The `ETXTBSY` flake

- **One helper per crate,** `stikk-core` and `stikk-prikk`, for every test that writes a fake prikk and then runs it.
  It retries the start on `ETXTBSY`, a bounded number of times.
- **The sites I found:**
  - `stikk-core/src/changes/tests.rs:131` and `:789`;
  - `stikk-prikk/src/cli_backend/tests.rs:124`, `:179` and `:274`.

  **Grep for others, and list every site you changed.**
- **Tests (unit), on the helper:** a start that fails with `ETXTBSY` twice then succeeds is retried. One that always
  fails gives up at the bound, with the error.

### 1.3 The effects loop: woken, not beaten

- **Replace `iced::time::every(50 ms)`** with a stream subscription that bridges `stikk_app::run`'s channel: one
  bridging thread, and a message only when an answer arrives.
- **`App::tick`'s five-second change check keeps a five-second timer.**
- **Tests:**
  - **(H)** a worker answer reaches the program with no beat running;
  - **measured, in §5's real-window session:** the state log's updates over **30 s with the window idle**. v1's 50 ms
    beat is the run that fails it: about 600 updates. After the change, there should be about 6. Record both.

### 1.4 The macOS font: is the system face there under another name?

**One step in the `macos-latest` job** prints the font database's families whose names contain `SF` or `System`.
- If one is honoured, it goes ahead of Helvetica Neue in `MACOS_CANDIDATES`, and the test prints which face drew.
- If none is, say so. Helvetica Neue stays, and I'll amend RFC 069 rule 2 from the record.

### 1.5 The thumb's length

On A's 200 % Glossary, the thumb was a 10-pixel square.
- **Read iced 0.14's scrollable for a minimum scroller length.**
- **If one can be set,** set it to 44 logical pixels, which is rule 5's number, and test it at 200 % on the Glossary.
- **If none can,** record where you looked, and leave it. It's iced's, not stikk's to fork.

## 2. Zoom (RFC 069 rule 5)

- **Four steps: 100, 115, 130 and 150 %,** through iced's `scale_factor`. 200 % isn't offered (rule 5). The
  `STIKK_GUI_SCALE` instrument stays an instrument.
- **Keys: Ctrl+Plus, Ctrl+Minus, Ctrl+0,** from the catalog (rule 7). **Ctrl+=** also zooms in, for keyboards where
  Plus needs Shift.
  - **The three are catalog entries marked as the desktop's own.** The terminal's key line, action list, palette,
    help and golden frames don't show them. **Test both sides.**
  - `Key` gains what the three need, and the desktop shows them as `Ctrl +`, `Ctrl −` and `Ctrl 0`. **If that needs
    more than a variant and the marking, stop and ask.**
  - They rank low in the key line, so they're the first entries it drops.
- **The window keeps its size at every zoom** (A's warning):
  - at launch with a remembered zoom, the requested logical size is the size divided by the zoom, so the window
    opens at 1280 × 720 physical;
  - a zoom change while open changes the viewport, not the window.
- **Rule 8 through a zoom change:** a zoom changes the viewport, so **no reading is reported** between the change and
  the window's next confirmation. A card already read stays read.
- **Tests:**
  - **(H)** every control's hit area is at least 44 × 44 logical pixels, at every zoom, on every screen;
  - **(H)** a reading offered between a zoom change and the re-confirmation is refused. **The run that fails it:** the
    report without that condition;
  - **(logic)** the zoom persists across a restart, through §3's writer and a fresh read;
  - **(R)** §5's zoom session.

## 3. Where the desktop's choices are kept (ruled)

**One file:** the user's own `stikk-state` config, which both front ends already read. A setting has one place, and a
person who edits the file sees what the app chose.
- **`theme`** stays the one shared key, read as A reads it. **The desktop app gets no theme key of its own.**
- **`zoom = 100 | 115 | 130 | 150`** is a new key. **Both front ends know it,** so the terminal raises no unknown-key
  warning for it. The terminal ignores its value.
- **The writer** (`stikk-state`) changes **one known key's line**, for the app's closed set (`theme`, `zoom`). It
  never writes an arbitrary key:
  - every other line is kept **byte for byte**: comments, blank lines, unknown keys, order;
  - a missing key is appended; a missing file is created with that one line;
  - the file is **re-read just before writing,** so an edit the user made meanwhile isn't lost;
  - the write is **atomic:** a temporary file in the same directory, then a rename.
- **The terminal never writes.** In this handoff the desktop writes only `zoom`. The theme's chooser comes with the
  palette in C, through the same writer.
- **A write that fails:** the zoom still applies for this session, and the status area says, in plain words, that it
  couldn't be remembered (rule 9).
- **Tests (unit):**
  - the round trip keeps a file with comments, an unknown key and odd spacing byte for byte apart from the one line;
  - **the run that fails it:** a naive rewrite from `Config` loses the comment and the unknown key;
  - the user's edit between read and write survives;
  - a missing file is created;
  - a failed write leaves the old file whole.

## 4. The nine reading screens

**Block detail, Patch detail, Changes, Queue, Compare, Merge plan, Bundle, Trust and Verify:** `stikk_app::Screen`'s
variants, drawn from the program's views to RFC 069's rules, as A drew Orientation and History.
- **Rule 11, the same facts as the terminal:** every fact string the program's view supplies appears in the desktop's
  tree, **in the view's order**. No fact is computed in the GUI.
  - **Test (H), per screen.** **The run that fails it:** one fact dropped from one screen's drawing.
- **Each screen's fixture is its worst case:** the longest names, a ref with no word boundary, and its empty state.
  They're drawn from `stikk-app`'s test fixtures where they exist.
- **The matrix grows to every new screen:**
  - rules 1–5 with the marks, rule 12's isolates, rule 13's template scan, and C2's key-line pairs;
  - four presets, 100 % and 150 %, and both window sizes.

  **Report the matrix's size and its time.**
- **Merge plan** is a preview. **Its merge stays a writing card,** so it keeps A's behaviour.
- **Bundle** is reached through the program's intent in the tests. Its path is typed into a text-entry card,
  which RFC 070 doesn't build.

## 5. Real-window checks (R), in the nested compositor

By knotra's method, at an asserted 1280 × 720, with A's session tooling. **One session at a time, closed by pid.**
1. **One keyboard pass over the new screens:**
   - Orientation → History → Block detail → Patch detail → back, back;
   - then Changes, Queue, Trust, Verify, each opened by its key and left by `Esc`;
   - state asserted after every key, and every key accounted for.
2. **One zoom session:**
   - Ctrl+Plus three times, from 100 % to 150 %. The window stays 1280 × 720 (`assert-size.sh`), and the viewport
     reads 853 × 480, confirmed;
   - quit, and relaunch. The zoom is remembered, and **the window is still 1280 × 720**;
   - one capture at 150 %, read.
3. **§1.3's idle count,** in the same session: 30 s, no keys.

**Read the captures, and say what's on them.**

## 6. Gates

- **All of them,** the rustdoc gate included (never exempted), and `cargo test -p stikk-real-binary --test rfc_index`.
- **The full set once before the push,** under the local-machine rule.
- **`cargo public-api diff`** against 0.22.1 for `stikk-core`, `stikk-tui` and `stikk-state`, its output verbatim.
  Any Breaking row is named for the 0.23.0 release proposal.
- **`CHANGELOG.md`:** the published crates' changes (§1.1, §2's entries, §3's key and writer), in the house style,
  under the unreleased heading.
- **CI is green on all three runners** before you submit.

## 7. Submit

`.git-exclude/review-request/070-stikk-gui-the-crate-and-its-reading-screens-b/review-request-v1.md`:
- §1's five items, each with its commit;
- every test with its failing run beside its passing one;
- the public-API diff;
- §5's records, and what the captures show;
- what wasn't done, and why;
- **what it cost the local machine** (the rule's §4).

**Commits pushed and CI green before you submit.** If a push is refused by your session's approval, say so in the
request, and don't commit on top of it.
