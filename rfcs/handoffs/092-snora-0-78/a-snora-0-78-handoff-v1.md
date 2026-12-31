# Handoff A — RFC 092: the desktop app on Snora 0.78, and what RFC 087 left (v1)

**Companion to:** [RFC 092](../../accepted/092-snora-0-78.md), accepted 2026-12-31.
**Issued** 2026-12-31, against `main` at the commit that issues it.
**Taken after RFC 091's Handoff A** is approved and on `main`. Start from `main` then. Line numbers below are as at
`80370f8`, RFC 087 Handoff A's last commit; the name beside each is what to find.

> **What this is.** Snora 0.78's one change that reaches stikk is Tab going round within a dialog, so a card's text
> is a stop only when the card opens (RFC 092 F2, decision 2). Three findings of RFC 087's Handoff A come with it:
> - a word longer than its line is cut (F3, decision 3);
> - Orientation credits the desktop with a choice (F4, decision 4);
> - CI's two-font step selects no test (F5, decision 5).
>
> **Your report:** `.git-exclude/reports/092-snora-0-78/`. The architect's folder `architect/` holds the RFC's
> draft; never edit it. Copy into the report's root, from `087-snora-0-77/` in its final state, and fix every header
> label:
> - `gates.sh`, `fresh.sh`, `fails-without.sh`, `public-api.sh`, `measure.sh`, `deprecations.sh`;
> - `section6.sh`, `focus-record.sh`, `check-focus.py`, `first-frame.sh`, `first-frame-table.py`, and the nested
>   session scripts they use.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step. **Do §5
> first.** After it, CI measures both fonts, and `fonts.sh` doesn't run here.
>
> **Sanctioned:**
> - `Cargo.toml`'s Snora pin and `Cargo.lock` (§1);
> - `crates/stikk-gui-design`: `text.rs`'s `role` and `control_label` (§3), and their tests;
> - `crates/stikk-gui`: `keys.rs` and `card.rs`'s docs (§2), `card.rs`'s `id_text` and `meta_id_text`, and
>   `view/bundle.rs`'s effect row (§3), `theme.rs`, `words.rs` and the Orientation view (§4), the harness,
>   `rules.rs`, `rules/writing.rs`, and their tests;
> - `.github/workflows/ci.yml`'s two-font step (§5);
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **ellipsis, middle-elision, scrolling a name, or narrowing a control** (decision 3);
> - **a hand-written Tab, or anything that puts the text stop back** (decision 2);
> - a type change in `theme.rs` **before** §4.1 has reported;
> - RFC 080's macOS frame count, menus, selects and lists;
> - `stikk-core`, `stikk-app`, `stikk-prikk`, and `.git-exclude/projects/` (read-only).

## 1. Snora `=0.78.0`, and nothing else (decision 1)

- `Cargo.toml:73` → `=0.78.0`, with `Cargo.lock`. `build(deps)`, on its own.
- **Read the build's warnings.** Expect none, since the two 0.78 removals stikk read are gone (RFC 087 A §7). Show the
  `deprecations.sh` step at that commit.
- **Run the window suite once, on CI after the push** (§5 first). Each red guard is a finding, reported in the
  request, and fixed by its own section or reported as a stop. No guard is loosened to pass.

## 2. Tab goes round (decision 2)

1. **The focus record at both window sizes** (`focus-record.sh`, nested sessions, the size set at launch), on every
   card RFC 087 A §10.4 recorded. The new rings are the table.
2. **`check-focus.py` keeps its four assertions.** Add a fifth: **no ring holds the text stop after the first Tab.**
   Its failing run is the 0.77 record, kept as `evidence/focus-record-0.77/`. Check it against that record: it must
   fail there.
3. **Unchanged, and asserted:**
   - a confirmation and the trust conflict open with nothing focused, and `Enter` at opening reaches the program
     (`rules/writing.rs`'s *"its entry is its text"* guard, unchanged);
   - on the trust conflict, `Enter` after a Tab presses Close and nothing else.
4. **The words** (RFC 092 decision 2):
   - `keys.rs`'s module doc, and `card.rs`'s docs where they say the text is a Tab stop, say what's true at 0.78;
   - `trust_conflict`'s doc (`card.rs:1215`) stops calling Close its entry.
5. **A foreign key in a session** (RFC 087 A v5 §5.3): the guard refuses the run, as it did. Run again once. If it's
   refused twice, say so and keep both records.

## 3. A word is broken only where it can't fit (decision 3)

1. **The default:** `stikk-gui-design/src/text.rs`'s `role` (at `80370f8`, `:132`) and `control_label` (`:88`) set
   `Wrapping::WordOrGlyph`.
2. **The per-site calls go:** `card.rs`'s `id_text` and `meta_id_text` (`:965–972`) drop their `.wrapping(…)`, and
   their docs point to the default. `every_value_a_card_draws_asks_to_be_wrapped` (`rules/writing.rs:1727`) is
   replaced by decision 3's check:
   - **no `.wrapping(` in either GUI crate except `Wrapping::None`;**
   - each `Wrapping::None` is at a site RFC 092 decision 3 names: `card.rs:1426`'s count and `shell.rs:147`'s key
     pairs.
3. **`view/bundle.rs:118`, a path with `Wrapping::None`:** read why it was set (`git log -L`). Report it, then let it
   take the default, unless the reason is a measurement that still holds. In that case stop that item and report.
4. **The checks' failing runs** (in `fails-without.sh`):
   - a `.wrapping(Wrapping::Word)` added to `card.rs`'s `id_text`;
   - a `Wrapping::None` added to a site the decision doesn't name.
5. **Measured:**
   - `section6.sh`: ink past the edge 0 in all six drawings;
   - the cut name's capture, read: is it whole?
   - a bundle preview with a path longer than its row, in a capture, read;
   - rule 4's label fit and rule 5's targets on every cell, by the suite.
6. **The run that fails it:** `section6.sh` with `role` and `control_label` at `Wrapping::Word`. Four of six must
   show ink past the edge, as at 0.77. Add it to `fails-without.sh`.

## 4. Orientation says what the desktop said (decision 4)

1. **Measure first, and report before any type change:** what `theme::Desktop` holds, and what mundy reports, in
   each of these cases:
   - the portal unreachable (RFC 087 A's withheld run);
   - this desktop's real answer.

   Say whether mundy tells *no preference* apart from *no answer*, from its source, the crate in the registry, read
   only.
2. **The row's words:**
   - answered dark or light: `DrawingFollows`, as today (`words.rs:657`);
   - anything else: a new phrase, *"because this desktop hasn't asked for light or dark"*, after the preset as the
     row draws it today. `theme::Choice::source` stops answering `Desktop` for it. The phrase is one `words.rs`
     entry, chosen by a closed match.
3. **The run that fails it:** the withheld-portal run with the old words. Today's row is the finding, and the new
   test must fail on it.
4. **If §4.1 finds mundy does tell them apart,** report it and stop that item. The architect decides whether the
   reader gains from two sentences.

## 5. CI measures both fonts again (decision 5)

1. `ci.yml:146`: the filter becomes `rules::the_tree_rules_over_one_survey_of_each_cell`.
2. **Before it runs anything,** the step counts the tests its filter selects (`--list --lib`) and fails if there are
   none, saying so in one line.
3. **Its failing run:** the old filter, run through the same step in `bash` on this machine. It must refuse. Then the
   new filter, which must count 1. Record both.
4. **Push it on its own commit first,** read the job's two font lines, and use that run as §1's and §3's window
   evidence.

## 6. Evidence and gates

- **All gates once, after the commits:** the rustdoc gate (never exempted), `cargo +1.88 test -p stikk-real-binary
  --test rfc_index`, `literal_guard` as its own step, `deprecations.sh`, and the records' freshness.
- **The window suite in both fonts, on CI** (§5). Name the run and each font's `test result` line.
- **`fails-without.sh`:** §2's fifth assertion, §3's source check and wrapping, §4's words, and §5's filter.
- **`cargo public-api diff`** for `stikk-gui-design`, against `main` at issue. State each row from the diff.
- **`CHANGELOG.md`:** RFC 092's change under `## Unreleased`, including that Tab goes round within a card. `git diff`
  the file's `^## ` and `^### ` lines against `main`, and show the result.

## 7. Submit

`.git-exclude/review-request/092-snora-0-78-a/review-request-v1.md`:
- §1's build and the suite's first red guards, if any;
- §2's rings at both sizes, and the fifth assertion's failing run;
- §3's six drawings, before and after, and the capture read;
- §4.1's report, and the row's words verbatim;
- §5's step refusing the old filter, and CI's two font lines;
- every failing run, with its verdict and `fresh.sh`'s;
- the public-API rows;
- what it cost the local machine.

**Commits pushed to `main`, and CI green, before you submit:** every job, read from the run's own conclusion. If your
session refuses a push, say so, and don't commit on top of it.
