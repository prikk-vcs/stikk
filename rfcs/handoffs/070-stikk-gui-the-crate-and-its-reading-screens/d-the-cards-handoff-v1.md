# Handoff D — RFC 070: the cards (v1)

**Companion to:** [RFC 070](../../accepted/070-stikk-gui-the-crate-and-its-reading-screens.md), building
[RFC 069](../../accepted/069-the-desktop-apps-design-rules.md)'s rules.
**Issued** 2026-11-30, with Handoff C's approval. **0.23.0 increment 2, the last of four handoffs.**

> **What this is:**
> - five items carried from Handoff C's review (§1);
> - the theme's chooser and F6 as the desktop's own catalog entries (§2);
> - **the cards RFC 070 decision 9 planned:** the action list, the palette with the first text field, help and the
>   glossary's navigation, Refusal, Refusals, Stale, the ref picker, and the read-only cards (§3).
>
> **Every claim a new card makes follows C's rule** (`docs/src/contributing/development.md`, *One decision, one
> place*). A card that chooses between claims asks core.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-gui/`, `crates/stikk-gui-design/`;
> - `crates/stikk-core`, only for:
>   - §1.1's decision;
>   - §2's catalog entries;
>   - any claim a new card needs decided once;
> - `crates/stikk-tui`, only for §1.1–§1.3;
> - `CHANGELOG.md`;
> - the docs a change or a test forces: `docs/src/contributing/`, `docs/src/guide/`, `docs/assets/readme/`;
> - `.git-exclude/reports/070-stikk-gui/`.
>
> **Not sanctioned:**
> - `stikk-app` and `stikk-state`. **If a card can't be drawn without changing either, stop and ask;**
> - any writing card: the commit message, a confirmation that changes the repository, the ref-name and path prompts;
> - the release workflows.

## 0. Read first

- **Handoff C's review result,** §3: this handoff's §1.
- **RFC 069 rules 6, 7, 11 and 13,** whole. Rule 6's Escape-from-a-field case and rule 7's sheet test are built here.
- **Handoff A's request, §4.2's finding:** a control with focus takes `Enter` for itself, so the Glossary's first
  keyboard pass closed the card instead of running a row. `card::entry_of` records it.
- **RFC 065's M6 and W3,** for what an input method sends: `Named(Process)`, and the first Escape taken by a field.

## 1. Carried from Handoff C's review (first)

1. **Compare's heading, the 23rd decision.**
   - Each front end passes a `bool`, *the reader chose both sides*, from its exhaustive match on `CompareSource`.
   - Core decides the heading beside `Compared`, in `renames_claim`'s shape.
   - **Test:** both variants, in both front ends.
2. **The Trust heading is *"Keys this repository trusts"*,** in both front ends: the catalog's label for the key that
   opens it (rule 11). *Adopted* stays in the rows and the glossary. Name the frames that change.
3. **`SealerTrust`'s colour** (`stikk-tui/src/view/bundle.rs:373`): an exhaustive match, with no `_` arm.
4. **B4 and B5 in `body`,** not `meta`: they're read to understand what a commit takes (rule 2). The count rows stay
   `meta`.

## 2. The desktop's own entries: the theme's chooser, and F6

- **The theme's chooser,** as four `desktops_own()` entries found by name in the palette:
  - *"Follow the desktop's light or dark setting"*;
  - *"Use the light theme"*;
  - *"Use the dark theme"*;
  - *"Use high contrast"*.
  - They write `theme` through B's writer (`system`, `light`, `dark`, `high-contrast`), which already holds `theme`
    in its closed set. **No `stikk-state` change.**
  - **The choice takes effect at once,** and Orientation's `drawing` row says who decided it.
  - Once a preset is chosen, the desktop's changes no longer override it (rule 3). *Follow the desktop* gives the
    decision back.
- **F6,** Snora's zone key, as a `desktops_own()` entry, so the shortcuts sheet lists it (rule 7: *"Desktop-only keys
  (zoom, F6) are added to the catalog as GUI-scoped entries"*). It's still Snora that handles it. The entry
  describes the key; it doesn't route it.
- **Tests:**
  - **(H)** each chooser entry writes its value, draws its preset, and survives a restart;
  - **(H)** a desktop change after a choice draws nothing new;
  - **(H)** *Follow the desktop* restores following;
  - **the run that fails it:** a chooser that sets the preset without writing it, meeting a restart;
  - **(H)** the terminal shows none of the five entries (C's `no_terminal_surface_lists_the_desktops_own_entries`
    covers them).

## 3. The cards

**Each is drawn from `stikk_app::Overlay`'s variant through A's card frame, to RFC 069's rules:**
- **the action list;**
- **the palette** and its filter, the first text field;
- **help, and the glossary's navigation** (A drew its text, and D completes it);
- **Refusal, Refusals, Stale;**
- **the ref picker;**
- **the read-only cards:** Loading, Operations, *What commit would refuse* and its declarations card. These are the
  overlays that show and change nothing.

### 3.1 Focus and keys on a card (rule 6)

- **A card's entry is what the card is for:**
  - **a card chosen from** (the action list, the palette, the ref picker): its list, at its cursor. **Never its way
    out,** or `Enter` will never reach the list (A's finding);
  - **a card read** (Refusal, Stale, the read-only cards): its way out;
  - a card never starts a change from its entry (rule 6, as written).
- **The palette's filter:**
  - **a letter never acts while it has focus;**
  - **one Escape closes the palette, even from the field, but never during an input-method composition.** RFC 065
    found the field takes the first Escape. **That's the run that fails it;**
  - `Named(Process)` is no action, as A built.
- **A held key repeats only an intent that moves** (rule 6, amended at B). In the field, a held letter types, which
  is the field's own behaviour.
- **I'll amend RFC 069 rule 6** with *"a card chosen from has its list as its entry"* when this is reviewed.

### 3.2 The catalog draws them (rules 7 and 11)

- **The action list, the palette and help** come from `stikk_core::actions`, plus `desktops_own()` in the window, and
  nothing else.
- **Rule 7, the sheet test (H):** help's shortcuts sheet is built from the function the keys use, and **every row's
  key performs its row's action.** The run that fails it is a sheet row whose key is unbound.
- **Rule 11 (H):** every label the window draws for an action is the catalog's label. Refusal text is prikk's,
  verbatim, through the prose rule.

### 3.3 Claims on the cards

- **Refusal, Refusals and Stale** say what the program decides. **Where a card would choose between claims itself,
  that choice goes to core first,** by C's rule. List each one you find, as C's §7.1 did.
- **The read-only cards' text** comes from core's sentences where core has them.

### 3.4 Tests

- **The matrix grows to every card:** rules 1–5 with the marks, 12 and 13, C2's key line, and rule 11's facts, at
  four presets, two zooms and two window sizes.
  - **The palette is drawn twice:** empty, and with a filter that leaves a few rows.
  - **Report the matrix's size and its local time.**
- **Rule 8 on the cards that scroll:** Refusals and help are long, and the reading report's four cases hold on them
  as on the Glossary.
- **The Escape, letter, `Process` and held-key cases (H)** on the palette's field, each with its failing run.

## 4. Real-window checks (R), in the nested compositor

By knotra's method, at an asserted 1280 × 720, with the session tooling. **One session, closed by pid.**
1. **The action list:** `Enter` on History opens it, `↓` moves, and `Enter` runs the row at the cursor. That's A's
   finding, proved in the real window.
2. **The palette:**
   - `:` opens it;
   - type `ver`, and the list narrows;
   - `Enter` opens Verify;
   - `:` again, type a letter, then **one Escape** closes it.
3. **The ref picker:** `b`, `↓`, `Enter`. The heading names the ref chosen.
4. **Help:** `?`, then its navigation to the glossary's end. The reading sequence turns `seen` only at the end.
5. **The theme's chooser:**
   - *Use high contrast* from the palette, read back from the config file;
   - relaunch: still high contrast.

**State asserted after every key, every key accounted for, and the captures read.** The input-method case isn't run
here: a composition can't be driven in the nested compositor. It stays at H, and **its real-window check is carried
to the multilingual work,** before the app is published.

## 5. Gates

- **All of them,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **`cargo public-api diff`** against 0.22.1 for `stikk-core` and `stikk-tui`, verbatim, with any Breaking row
  named, including one the tool doesn't call one.
- **The terminal's golden frames:** only §1.2's heading, and anything §1.1 changes, each named.
- **`CHANGELOG.md`,** in the house style.
- **CI green on all three runners** before you submit.

## 6. Submit

`.git-exclude/review-request/070-stikk-gui-the-crate-and-its-reading-screens-d/review-request-v1.md`:
- §1 and §2, each with its commit;
- each card, with its tests and failing runs;
- the claims §3.3 found;
- the public-API diff and the frames;
- §4's record and captures, read;
- what wasn't done, and why;
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If a push is refused by your session's approval, say so, and don't
commit on top of it.
