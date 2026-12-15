# Handoff A — RFC 085: the desktop app on Snora 0.72 (v1)

**Companion to:** [RFC 085](../../accepted/085-snora-0-72.md), accepted 2026-12-15.
**Issued** 2026-12-15, against `main` at the commit that issues it. **RFC 080's handoff follows this one's approval,**
so RFC 080 measures its renderer on the Snora that ships.

> **What this is.** §0 is what earlier reviews carried here. §1 builds at 0.72 with no other change, so that §2 to §4
> measure Snora's own changes apart from stikk's. §5 is the one change a reader asked for: the desktop's "more
> contrast". §6 measures it on runners.
>
> **Copy the report's scripts** into a new `.git-exclude/reports/085-snora-0-72/`: `gates.sh`, `fonts.sh`,
> `public-api.sh`, `fails-without.sh` and `fresh.sh` from `084-prikk-0-67-rebaseline/`. Keep `fails-without.sh`'s
> shape: each patch's anchor asserted, the `mustfail` wrapper, and the verdict read by `fresh.sh`. Fix every header
> label for this report.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step. The runner
> measurements of §6 go to CI.
>
> **Sanctioned:**
> - the workspace's `snora` line (`Cargo.toml:64`) and `Cargo.lock`;
> - `crates/stikk-gui-design`: what the build at 0.72 needs, and nothing else;
> - `crates/stikk-gui`: what the build needs; `theme.rs`, `lib.rs`'s two desktop reads and `Message`, `log.rs`,
>   `view/orientation.rs` and `words.rs` for §5; the harness and `rules.rs` for §2 to §5's tests;
> - `deny.toml`'s three `zbus` entries (§7);
> - **a new job in `.github/workflows/delivery-probe.yml`** for §6. That workflow is dispatch-only, a measurement, and
>   ships nothing;
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **any crate other than the two above.** stikk's configuration gains no value (RFC 085, *What this RFC does not
>   do*), so `stikk-state` isn't touched. **If a step needs another crate, stop and ask;**
> - **iced's features, and Snora's default features.** Those are RFC 080's;
> - **`snora::list`, `Tokens::with_text_scale` and the soft presets** in anything that ships (decisions 5 and 6).
>   §4 and §5.6 measure; they don't adopt;
> - **any change to `cursor.rs`** before §3's measurement says one is needed. Then stop and report (decision 4);
> - **Snora 0.73 or 0.74.**

## 0. Carried from earlier reviews

1. **`CHANGELOG.md`'s two-ids *Fixed* entry says *"with decision 4's clause from prikk 0.66"*,** RFC jargon a reader
   can't follow (RFC 084 A, review v2). Make it *"and from prikk 0.66"*.
2. **macOS runners give a 1024 × 642 window, not 1280 × 720** (RFC 071 A §5). §6's macOS job records the size it got,
   and no figure there is read as if it were 1280 × 720.

## 1. The build at 0.72, and nothing else (decision 1)

1. **First commit:** `snora = { version = "=0.72.0", features = ["design"] }`, and `cargo update -p snora` alone.
   `system-appearance` waits for §5, so this commit is Snora's change only.
   - **Record `Cargo.lock`'s diff as a list:** each crate added, removed or moved, with its version.
2. **Build, and fix only what the compiler names.** Record every site as a table: file and line, the error, the fix,
   and which of Snora's steps caused it (RFC 085 F1).
   - If no `design::button` or chip call is reached, say so. F1 expects that.
   - **No `_` arm is added** unless a match on a `#[non_exhaustive]` Snora type needs one. Name each such arm, and say
     what it means for stikk.
3. **Run, before any other change:**
   - the whole gate set;
   - **the window suite in both fonts** (`fonts.sh`), verbatim.

   **Every failure is a finding,** reported with its cause, and §2 reads from it. A golden window picture that changes
   is not re-blessed here. §2 names it first.

## 2. Snora's drawing changes, measured (decision 3)

**From §1's run,** one table, a row for each item of RFC 085 F2:

| Snora | what changed | golden pictures it moved | the rule re-run, and its result |
|---|---|---|---|

- **The focus ring's offset (0.68),** against rule 6's ring: the ring still drawn whole, and still clear of the
  card's edge and its neighbours. At RFC 069's theme × size matrix.
- **The checkbox's tick in Snora's own font (0.69):** the consent checkbox, in both fonts. Say whether the tick now
  draws the same in both.
- **No shadow under the high-contrast presets (0.69):** rule 3's pixel check (`rules.rs:608`) on both high-contrast
  presets. Name any surface that relied on its shadow to stand apart, with its border's contrast as measured.
- **Form-control labels wrapping at their own edge (0.71):** at the smallest size in the matrix.
- **Anything else that moved,** not explained by F2, is a finding of its own.

**Then re-bless** the pictures, in one commit of their own, each named with its row above.

**Focus kept by id (0.70).** An H test for each of:
- a card whose rows refresh while a button in it has focus;
- a view whose rows refresh while a control in it has focus.

The control keeps focus. stikk's ids are `&'static str`, so Snora 0.70 says it should.
- **The run that fails it:** the same test with the control's id made in `view` from a `String`. Focus is lost, so
  the test is shown to see the difference.

## 3. One mechanism keeps the cursor's row in view (decision 4)

**Measured, not changed.** On the action list, the palette and the ref picker, with enough rows to scroll:
- `↓` from the top, from the middle, and past the fold; `↑` back past the top of the view;
- **for each, record:** the `Follow` message `cursor.rs` sends (its row and offset), the scrollable's offset after
  the key, and **whether Snora's focus-into-view acted too.** If the harness can't tell them apart, say how you told
  them apart, or that you couldn't.

**Three outcomes, and what follows:**
- **Only `cursor.rs` acts:** record it as a table, and nothing changes.
- **Both act, and the offsets agree:** record it, then stop and report. Two scrollers that agree today can drift.
- **Both act, and the offsets differ:** stop and report the two offsets. The architect amends decision 4.

## 4. `snora::list`, measured (decision 5)

**Measured in the window, at 0.72, without `snora::list`:**
- History, refreshed by a seal while the cursor is on a row below the fold;
- Changes, refreshed by a save while the cursor is on a row below the fold;
- a card list whose rows change while it is open (the ref picker after a branch is created elsewhere is enough).

**For each:** the cursor's row, the scroll offset and the focus, before and after the refresh. **Record whether
each stayed where it was.**
- **Nothing lost:** `snora::list` isn't taken. Say so in the request.
- **Something lost:** report it, and change nothing. The architect decides in an amendment.

## 5. The window follows the desktop's "more contrast" (decision 2)

1. **Second commit:** add `system-appearance` to Snora's features. Record `cargo tree -i mundy` before and after: one
   `mundy`, now reached through Snora as well as `iced_winit`.
2. **One source for the desktop's answer.** `snora::system::appearance_changes()` replaces both iced reads:
   - `iced::system::theme()` in the launch task (`lib.rs:434`). Snora's subscription gives the current value first,
     so nothing replaces it;
   - `iced::system::theme_changes()` in `subscription` (`lib.rs:916`).

   `Message::SystemTheme(iced::theme::Mode)` becomes a message carrying both values. **They're converted to stikk's
   own type in one place:**
   - `Scheme`: `Light`, `Dark`, or `None` for no preference. `Scheme` isn't `#[non_exhaustive]`, so this match has no
     `_` arm.
   - **`SystemContrast` is `#[non_exhaustive]`, so its match needs a `_` arm.** It means *no preference*: a value
     Snora adds later raises nothing, and can't lower what the configuration chose. Say so in a comment there.
3. **`theme.rs` stays the one place that decides,** and the change is small. `Choice` keeps what the desktop said
   about contrast beside what it said about the mode, and `preset()` uses it where the configuration left the level
   open (`high_contrast` is `None`, that is `system` or `plain`).
   - **A level the configuration chose is never moved by the desktop,** in either direction: `light` and `dark` keep
     the AAA pair, and `high-contrast` keeps high contrast.
   - `chose` keeps both of the desktop's values, as it keeps the mode today.
   - `desktop_says` takes both values, and returns whether the preset changed.
4. **Orientation's theme row names the desktop's contrast request when that is what chose the preset.**
   - A new sentence in `words.rs`, beside `DrawingFollows`: *"following this desktop's own setting, which asks for
     more contrast"*.
   - `Source` carries it: `Desktop { more_contrast: bool }`, matched without a `_` arm. The other two rows are
     unchanged.
5. **The record.** `log.rs` records both values with every answer. **The first answer's line carries the time since
   the app started.** §6 reads it there.
6. **Tests:**
   - **(unit)** the preset for each configuration value (`system`, `plain`, `light`, `dark`, `high-contrast`) × each
     scheme (light, dark, none) × each contrast (more, none). That's 30 rows, as one table-driven test whose table is
     the specification. And a chosen level never lowered or raised;
   - **(H)** Orientation's theme row for each source, the new sentence included;
   - **(H)** rule 3's pixel check with the desktop asking for more contrast under `system`: the high-contrast preset
     draws, and passes;
   - **the run that fails it:** `preset()` with the desktop's contrast ignored, which is today's behaviour. The unit
     table and the H test both fail, with `fresh.sh`'s verdict.
7. **The soft presets, measured only (decision 6).** In a test, not in anything that ships: `Tokens::soft_light()` and
   `soft_dark()`, read with the design crate's own contrast functions (`text_floor`, `label_floor`), over the same
   pairs rule 3 holds stikk's presets to. **Record each pair's ratio, and the worst against 7 : 1.** Nothing more:
   offering one is its own RFC.

## 6. The desktop's answer, measured on runners (decision 2)

**A new job in `delivery-probe.yml`,** on `ubuntu-latest`, `windows-latest` and `macos-latest`, running stikk's own
window on a small fixture repository with `STIKK_GUI_LOG` set.
- **The method for setting the preference on each runner is Snora's:** its
  `.github/workflows/system-appearance-probe.yaml` at tag `0.72.0` (public, in Snora's GitHub repository). On Ubuntu,
  a real `xdg-desktop-portal` with its GTK backend, on a private session bus under `xvfb-run`, and `gsettings`. On
  macOS, `osascript` for the scheme and `defaults write` for the contrast. Read it, and say what you took and what you
  changed.

**For each runner, record as a table:**
- **set before start:** dark, and more contrast. What the app's first answer said, and the preset it drew;
- **changed while running:** the scheme, then the contrast. Whether each was heard, and the preset after;
- **the time to the first answer,** from the log's line (§5.5), in at least five starts. **Report every figure, not
  only the median;**
- **what drew before the first answer,** and whether a reader would see it change. **Snora measured 0.1 to 3.4 s and
  0.5 to 0.8 s on a settled macOS,** and Snora's RFC during 0.74 is what fixes it. Here it's recorded, not hidden.
- **A cell that doesn't answer is recorded as such.** Snora's own table says a live change of *Increase contrast* on
  macOS was *"not heard"* in five runs. Expect the same, and record what you see.
- **The window size each runner gave** (§0.2).

**The run that fails it:** the same job on `main` before this handoff. The contrast request is never heard, and the
preset stays AAA.

## 7. The record follows the tree (decision 7)

- **`deny.toml`'s three entries,** RUSTSEC-2026-0370, -0371 and -0372 (`deny.toml:78-93`). Their paths name both
  routes to `mundy`: through `iced_winit`, and through Snora's `system-appearance`. The comment says that when RFC 080
  removes iced's route, Snora's remains.
- **`cargo deny check`,** licences included, verbatim. `mundy` is `Apache-2.0` (`mundy-0.2.3/Cargo.toml:43`).
- **Any other advisory or licence the new tree brings** is a finding, reported before it's entered.

## 8. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **The window suite in both fonts.**
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **No published crate is touched,**
  so this handoff adds no rows, and the run says so.
- **`CHANGELOG.md`:** RFC 085's *Changelog*, under `## Unreleased`, and §0.1. Every released version keeps its
  heading: `git diff` the file's `^## ` lines against `main`, and show the result.

## 9. Submit

`.git-exclude/review-request/085-snora-0-72-a/review-request-v1.md`:
- §0's two items;
- §1's lock diff, the site table, and the suite before any other change;
- §2's table, the pictures re-blessed and why, and the focus tests;
- §3's and §4's measurements as tables, with the outcome each one leads to;
- §5's tests, the 30-row table, and the soft presets' ratios;
- §6's table for each runner, and the run on `main` that fails it;
- §7's `cargo deny` and the three paths;
- every failing run, with its verdict from `fresh.sh`;
- `cargo public-api`;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion, and §6's dispatched
runs named by id. **If §3 or §4 stops you,** submit what you have, with the stop said first. If your session refuses
a push, say so, and don't commit on top of it.
