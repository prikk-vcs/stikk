# Handoff A — RFC 087: the desktop app on Snora 0.77 (v1)

**Companion to:** [RFC 087](../../accepted/087-snora-0-74.md), accepted 2026-12-22, amended 2026-12-24 and 2026-12-27.
**Issued** 2026-12-27, against `main` at the commit that issues it.
**Taken after RFC 085 Handoff A v2 is approved, after RFC 086 Handoff B v2, and after RFC 089 Handoff A** (the
last added 2026-12-28, when RFC 089 was accepted). The first two are yours already. This handoff
starts from the tree they leave: 085's ring fix in `card.rs` moves lines, so every line number below is as at issue,
and the name beside it is what to find. **RFC 080's handoff follows this one,** so RFC 080 measures the app on the
Snora it ships with.

> **What this is.** §1 builds at 0.77 with no other change, so the rest measures Snora's changes apart from stikk's.
> §2 to §10 are the RFC's decisions, one section each. §11 is the first frame, on the owner's desktop and three
> runners.
>
> **Your report:** `.git-exclude/reports/087-snora-0-77/`.
> - Copy `gates.sh`, `fonts.sh`, `fonts-verdict.sh`, `fails-without.sh`, `fresh.sh` and `public-api.sh` from
>   `086-prikk-0-69-rebaseline-b/`. They have §0's carried shape.
> - Copy `nested.sh`, `probe-session.sh`, `runners.sh` and `measure.sh` from `085-snora-0-72/`.
> - Fix every header label for this report. **Never edit the scripts in another report:** copy them.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step. The window
> suite in both fonts is the heavy part: run it at §1, and once more before the push, and nowhere between unless a
> section asks for it. The runners' measurements go to CI.
>
> **Sanctioned:**
> - the workspace's `snora` line (`Cargo.toml:73`) and `Cargo.lock`;
> - `crates/stikk-gui-design`: `style.rs`, `preset.rs` (only if §3 removes `disabled_contrast`), and the one new
>   function of §2;
> - `crates/stikk-gui`:
>   - `shell.rs`;
>   - `card.rs`: the field (§5), and a card's layout where §4 finds one that no longer fits;
>   - `lib.rs`: the `traverse` call (§10), and the frame record of §11, which is written only when `STIKK_GUI_LOG` is
>     set;
>   - `log.rs`, for §11;
>   - `keys.rs`'s module doc;
>   - the harness, `rules.rs`, `rules/*`, and the golden pictures;
> - `.github/workflows/delivery-probe.yml`'s `appearance` job, for §11. That workflow is dispatch-only, a measurement,
>   and ships nothing;
> - §0's two lines in `aur.yml` and `ci.yml`, and nothing else in those workflows;
> - `deny.toml`: §0.4's one entry, and nothing else;
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **any other crate.** `stikk-core`, `stikk-app`, `stikk-tui`, `stikk-model`, `stikk-state` and `stikk-prikk` don't
>   change. **If a step needs one, stop and ask;**
> - **iced's version or features, and Snora's features.** Those are RFC 080's;
> - **`snora::keyboard::answer_tab`** (RFC 087 F11: stikk's window is `render`);
> - **narrowing a button's padding or the slash's room** (decision 4), **styling the field's text size back**
>   (decision 5), and **working around a key the dialog takes** (decision 9). Each is reported instead;
> - **`Tokens::with_text_scale`** (RFC 085 decision 6 stands);
> - **Snora 0.78 or later.**

## 0. Carried

1. **`gates.sh` runs `literal_guard` as a step of its own, and reads `fonts.sh`'s two records,** green and fresh at
   `HEAD` (RFC 086 B §0). This handoff changes the window, so `fonts.sh` runs.
2. **From RFC 088 A's review (2026-12-27), two lines:**
   - `aur.yml:60`, the `packages` job's comment, still says *"A required reviewer on `aur` is the owner's option (RFC
     051 O2)"*. RFC 088 decision 2 says no reviewer is configured, and why. Keep the comment's point, why the
     environment sits on `push` and not on this job, and drop the reviewer;
   - `ci.yml`'s `scripts` job: delete `/bin/sh --version 2>&1 | head -1 || true`. Dash prints `Illegal option --`, a
     line that looks like an error, and `readlink -f` already answers.
3. **`real-binary.yml`'s two maker binaries:** done in RFC 089 Handoff A. Nothing left to carry.
4. **RUSTSEC-2026-0724, `zbus` 5.19.0** (added 2026-12-28, from RFC 089 A's review §3; **ruled by the owner 2026-12-28**,
   *"Yes. Approved."*, on the architect's recommendation). An `[advisories] ignore` entry in `deny.toml`, beside
   RUSTSEC-2026-0370 to -0372, in their shape: a comment block, then the `{ id, reason }` line. It says:
   - **what it is:** a denial of service. A message whose header carries a field `zbus` doesn't know makes it stop
     reading the connection. Fixed in `zbus` 6.9.0;
   - **the two paths,** as the -0370 entry gives them: through Snora's `system-appearance` to `mundy`, and through
     `iced_winit` to `mundy`. `mundy` 0.2.3 is its newest release, and still on `zbus` 5;
   - **the reach:** only the desktop app, and only on Linux. The `stikk` binary has no `zbus`
     (`cargo tree -p stikk -i zbus`), and the app on Windows and macOS has none either (`cargo tree -p stikk-gui
     --target <triple> -i zbus -e normal` prints nothing for `x86_64-pc-windows-msvc` and `aarch64-apple-darwin`).
     Show all three.
     Only a program in the same desktop session can send the app a message on the session bus, and only a bus that
     passes such a field on lets it through (the advisory names dbus-broker, and dbus-daemon before 1.13);
   - **what it would do to the app, said as reasoned, not measured:** the window stops hearing the desktop's appearance.
     It keeps the preset it has, and **Orientation's theme row would still say it follows the desktop,** which is no
     longer true until the app is restarted. It writes nothing, and reaches no repository. Nobody has sent the app
     such a message, and this handoff doesn't ask for it;
   - **what retires it:** `mundy` or `iced` reaching `zbus` 6.9 or later. And **before the desktop app is published**
     (RFC 075), it's ruled on again: the app isn't published with it unless the owner says so.

   `cargo deny check` is then green, and §13 shows it. If any other advisory appears, report it before entering it.
5. **Two phrases in `CHANGELOG.md`** (RFC 089 A's review §4), replaced word for word:
   - `CHANGELOG.md:226`: *"At prikk 0.70 and below the same repository fails its verdict, as it always did, and there
     is no note to show."* Only 0.70 was measured. It becomes: *"At prikk 0.70 the same repository fails its verdict,
     and there is no note to show."*
   - `CHANGELOG.md:258`–`:259`: *"the refusal ids it renamed are ones stikk never keyed on, and its new
     repository-format sentence is classified by the clause, as every one before it was."* The sentence isn't new (the
     code is; RFC 089's finding), and *"keyed on"* and *"classified by the clause"* are words a reader of the changelog
     doesn't use. It becomes: *"prikk renamed some of its refusal codes, and gave a new code to a repository whose
     format it can't read. Neither changes what you see: stikk shows each refusal's own message, and still knows a
     format your prikk can't read by prikk's sentence, which 0.71 kept, so it still tells you to install a newer
     prikk."*
6. **Moved to RFC 090 Handoff A §0.1** (2026-12-29), which reaches `CHANGELOG.md` first. What it said: **two fields
   missing from `CHANGELOG.md`'s API list** (added 2026-12-29, after §0 was pushed; from RFC 086 Handoff
   B's review v3 §3). The *"Three structs gained a field each"* bullet under `### Breaking` (`CHANGELOG.md:104`) also
   names `stikk_core::trust::TrustWriteResult::stikk_said` and `stikk_app::Overlay::TrustResult::stikk_said`, each in
   one clause: stikk's own sentence about a trust write, drawn in stikk's voice, never under prikk's label. Fix the
   bullet's count too. Do it in this handoff's changelog commit (§13).

## 1. The build at 0.77, and nothing else (decision 1)

1. **First commit:** `snora = { version = "=0.77.0", features = ["design", "system-appearance"] }`, and
   `cargo update -p snora` alone.
   - **Record `Cargo.lock`'s diff as a list.** F12 expects Snora's own six crates and nothing else. Anything more is a
     finding, with `cargo deny check` (licences included) before it's kept.
2. **Build, and fix only what the compiler names.** F1 expects four sites, the direction argument:
   `button_primary` and `button_secondary` (`style.rs:208`, `:230`), and the window tests' two `snora::control` calls
   (`rules.rs:8341`, `:8344`). **Fix them with §2's function from the start,** since the compiler asks for a
   direction anyway, so no call ever names one itself.
   - Record every site as a table: file and line, the error, the fix, and which Snora version caused it.
   - Any site F1 doesn't predict is a finding.
3. **The warnings.** The build compiles with deprecation warnings. RFC 087 expects two:
   - `snora::keyboard::traverse` (`lib.rs:662`, `Stikk::key`);
   - `tokens.focus.ring_color` (`rules.rs:1408`).

   Record every warning verbatim. **They stay through §1's run**: §7 and §10 remove them, and the lint gate won't pass
   until they do.
4. **Run, before any other change:**
   - the window suite in both fonts (`fonts.sh`), verbatim;
   - the other tests, with their failures named.

   **Every failure is a finding,** reported with its cause, and the sections below read from it. A golden picture
   that changes isn't re-blessed here. §12 does that, once, with each one named.

## 2. The writing direction comes from one place (decision 2)

- **`stikk_gui_design::direction() -> snora::LayoutDirection`,** answering left-to-right. Its doc says why it exists:
  rule 13 reads each line's direction from the interface language, and this is the one place that will change.
- **Every call reads it:** both buttons, the checkbox (`style.rs:264`, which names `LayoutDirection::Ltr` today),
  `AppLayout::direction` in `shell.rs`'s `view_with` (`:74`, which sets none today), and the window tests' controls.
- **A source check** (a test, beside `literal_guard`'s kind): no file in `stikk-gui` or `stikk-gui-design` names
  `LayoutDirection::Ltr` or `LayoutDirection::Rtl`, except `direction()` itself.
- **The run that fails it:** the checkbox given `snora::LayoutDirection::Ltr` back at its call.

## 3. Snora's disabled look, if it meets stikk's floors (decision 3)

1. **Measured first, before anything is removed:** Snora 0.77's disabled primary and secondary buttons, drawn with
   `Overrides::without_disabled_contrast()`, on all four presets. Use the design crate's contrast functions, against
   `label_floor` and `mark_floor` (`style.rs:279`, `:285`):
   - the label against the surface it sits on;
   - the edge, against that surface;
   - **the slash,** against that surface, as a mark.

   **One table:** preset × button × part, with the ratio, the floor, and pass or fail.
2. **If every cell passes:** remove `disabled_filled`, `disabled_outlined` (`style.rs:306`, `:323`),
   `Overrides::disabled_contrast` and `without_disabled_contrast` (`preset.rs:97`, `:131`), and the run that used
   them. The buttons' style is Snora's at every status.
   - **Rule 3's guard then guards Snora's look.** Its failing run is a disabled button drawn faded, as 0.72 drew it:
     say how you drew it.
3. **If any cell fails:** stikk's style stays whole, for every preset. Report the table first, and the architect
   writes to Snora.

## 4. The wider buttons, and nothing narrowed (decision 4)

- **Rule 4's label-fit guard and rule 5's target guard,** every card, at 1280 × 720 and 800 × 600, at 100 % and
  150 %, in all four presets, on 0.77.
- **No control under 1 px in any scene** (F10). A debug build names each such control once. Read that notice in the
  matrix's runs, and find none, as well as the guard's own size check. Say how the notice is captured.
  - **The run that fails it:** a card whose rows under the list are given no room, as the 0 px Close once was.
- **A card that no longer fits is a finding.** Fix it by the card's layout, a row that wraps as rule 4 says, and
  never by narrowing a button or the slash's room. Report each such card with its before and after.

## 5. Snora's text input replaces iced's (decision 5)

- **`field`** (`card.rs:1706`) draws `snora::design::text_input(tokens, typed, direction())`, with stikk's id, its
  `on_input`, and the placeholder as `hint`. `font`, `size` and `padding` go.
- **Measured, all four presets, both window sizes, as one table:**
  - the edge, at rest and focused: 3 : 1, and 4.5 : 1 on the high-contrast presets;
  - the hint: 4.5 : 1, and 7 : 1 on the high-contrast presets;
  - the height: 44 px or more, at 100 % and 150 %;
  - **the text size, `label` against today's `body`, in pixels.** If it's below rule 2's 16 px, report it and change
    nothing. The architect decides.
- **The run that fails it:** iced's field as today, drawn in the same matrix. Its edge and hint must fail.
- **The window test's count** (`rules.rs:4090`, now reading `widget::text_input(`) reads `text_input(` in either
  crate, and stays at one.
- **What isn't measured:** an input method (RFC 087 decision 5). Say nothing about it beyond that.

## 6. A long name in a label (decision 6)

- **A ref name and a path,** each one word wider than the card at 800 × 600, as the cursor's row of a picker
  (`chosen_row`).
- **One capture of each,** read: is the word whole?
- **If it's cut,** report it with the capture. Don't fix it here; the architect amends decision 6.

## 7. The focus ring's guard reads what's drawn (decision 8)

- **Rule 3's guard reads `palette.focus`** (`rules.rs:1408` reads `tokens.focus.ring_color` today), against the floor
  for lines, on every preset and every surface it reads now. Afterwards, nothing in the workspace names `ring_color`:
  show the grep.
- **The run that fails it:** a preset whose `palette.focus` is moved below the floor while `ring_color` keeps its
  value. The new guard fails on it. **Also run today's guard on it,** and show that it passes, so the record proves
  why the change was needed.

## 8. A dialog never takes stikk's keys (decision 9)

- **Page Up, Page Down, Home and End, on every card,** at 800 × 600 and 1280 × 720, at 100 % and 150 %. Read each
  from the program's recorded state:
  - on a list card, the cursor moved;
  - on a long card, the card's own scroll area moved;
  - **the dialog's own offset stays at zero.** Say how you read it.
- **stikk hears these keys only when nothing captured them** (`from_event`, `lib.rs:359`). So a key the dialog takes
  is missing from the program's record, and that is what the test looks for.
- **The run that fails it:** a card made taller than its scroll area allows, so that the dialog scrolls it. The key
  must be missing from the record, and the test must fail.
- **If the dialog takes a key or scrolls a card** in the real matrix, report which card, size and zoom, and stop
  there. No workaround.

## 9. A control that loses focus confirms nothing (decision 10)

1. **First:** which of stikk's cards can draw Confirm without a press (`confirm_control`, `card.rs:1306`) while
   focus is on it? List them, with what makes each one unavailable.
2. **On each:** focus on Confirm, the card made unavailable, then the next Enter and the next Tab. Record what the
   program records, and what has focus.
3. **If any Enter reaches anything that writes,** stop at once and report it first. It's a finding of the first
   order.
4. **A press's ring** (0.75): every capture of a pressed control is read before it's replaced (§12).

## 10. Tab is Snora's, and one press moves one stop (decision 11)

1. **Delete the `traverse` call** in `Stikk::key` (`lib.rs:662`), with nothing in its place. No `answer_tab`.
2. **The words that name it:** `keys.rs`'s module doc (lines 17–18) and the note at `rules/writing.rs:483` say that
   `render` answers Tab before the key reaches the window.
3. **RFC 082 B's test** (`rfc082b_where_the_windows_time_goes_on_one_event`, `rules.rs:5900`; its keys at `:5992`)
   sends `Message::Key(Tab)` to `update` and asserts that the window asked the runtime for an operation. With the call
   gone, it asks for nothing. **Keep the test's question with a key stikk still answers with an operation.** F6
   (`cycle_zones`, then `focus_zone`) is the obvious one. Say which key you chose, and why the recorded figures mean
   what they meant.
4. **Measured in the real window,** in the nested session (`nested.sh`), from recorded state, not captures. The focus
   record is one line per key: the key, and the id of the control focused after it.
   - Tab, then Shift+Tab, **through every screen and every card,** at 1280 × 720 and 800 × 600;
   - **each press moves exactly one stop;**
   - **under a card, no Tab reaches a control beneath it;**
   - **Tab leaves the palette's field and the typed confirmation's field,** and a letter typed after it doesn't act.
5. **The run that fails it:** the `traverse` call put back, on a listener that passes a captured Tab on. The record
   then shows two stops for one press, and the test fails.
6. **If Snora's move differs from what stikk measured before** (its order, its ends, a card's first stop), report
   where. The architect decides, or writes to Snora.

## 11. The first frame, measured on screen (decision 7)

- **What's recorded:** with `STIKK_GUI_LOG` set, the app writes one line for each frame it draws, from the first:
  - the time it was drawn;
  - the preset it was drawn in;
  - and, once, the time the desktop's answer arrived.

  `iced::window::frames()` (`iced_runtime-0.14.0/src/window.rs:208`) is one way. Say what you used, and **how the line
  is tied to the frame actually drawn,** not merely to a message. **Without the variable, nothing is subscribed,** so a
  shipped launch costs nothing: show it.
- **Where:**
  - **the owner's desktop,** in the nested session RFC 070's scripts run (copied, never edited), with the desktop set
    to dark. **Five starts.** **One capture** of the first frame, read against the record;
  - **three runners,** by extending the `appearance` job in `delivery-probe.yml`: Linux, Windows and macOS, five starts
    each. **macOS measures behaviour and timing only:** record the window size it gave, and don't fail on it.
- **The table:** machine × start, the first frame's preset, the answer's time, and how many frames were drawn before
  the answer, if any. **Every figure, not only the median.**
- **The run that fails it:** a start where the answer is withheld. The record must say the first frame was light, on
  a dark desktop.
- **If every first frame is right,** say so, and RFC 085's first-frame entry closes. **If any isn't,** report the
  numbers first. The architect writes to Snora, as its letter asked.

## 12. Golden pictures, read and re-blessed once

- **One commit of its own, after §2 to §11.**
- **Every changed picture is named, with the section that changed it:** §1's run, the slash, the wider buttons, the
  field, the press's ring, or a card's layout.
- **Each one is read before it's replaced:** the words in it, whole. A picture whose change isn't explained by a
  section is a finding.

## 13. Gates, and the public API

- **All gates once before the push,** the rustdoc gate included (never exempted), `rfc_index`, and `literal_guard` as
  its own step. **The lint gate passes with no deprecation warning left:** show the grep for `traverse` and
  `ring_color`.
- **The window suite in both fonts,** green and fresh at `HEAD`.
- **`cargo deny check`,** licences included.
- **`cargo public-api diff`** for `stikk-gui-design` and every published crate, against `main` at issue. Expect
  `direction()`, and the removal of `Overrides::disabled_contrast` and `without_disabled_contrast` if §3 removes them.
  **State each row from the diff,** not from this list.
- **`CHANGELOG.md`:** RFC 087's *Changelog*, under `## Unreleased`. If §3 keeps stikk's style, the first line loses
  *"drawn readable"*: say what you wrote. `git diff` the file's `^## ` lines against `main`, and show the result.

## 14. Submit

`.git-exclude/review-request/087-snora-0-77-a/review-request-v1.md`:
- §0's six items;
- §1's lock diff, the site table, the warnings, and the suite before any other change;
- one part per section, §2 to §11, each with its table, its failing run and `fresh.sh`'s verdict;
- §12's pictures, each named with its cause;
- §13's gates, `cargo deny`, and the public-API rows;
- what it cost the local machine.

**Stops come first.** If §3, §4, §6, §8, §9, §10 or §11 stops you, submit what you have, with the stop said first.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion, and §11's
dispatched runs named by id. If your session refuses a push, say so, and don't commit on top of it.
