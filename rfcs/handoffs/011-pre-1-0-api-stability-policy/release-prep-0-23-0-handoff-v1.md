# Handoff — 0.23.0 release preparation (v1)

**Companion to:** [RFC 011](../../done/011-pre-1-0-api-stability-policy.md).
**Issued** 2026-12-03. **The project owner authorized the 0.23.0 cut** the same day (*"Yes. Authorized."*). The dev
team prepares it by standing permission. **The tag waits for the owner after review.**

**Follows** [0.22.1's prep handoff](./release-prep-0-22-1-handoff-v1.md) and
[0.22.0's](./release-prep-0-22-0-handoff-v1.md). Their rules hold except where this one says otherwise.

> **What 0.23.0 is.** For a terminal user:
> - stikk is checked against today's prikk, **0.62** (0.22.x: 0.58);
> - Verify, Trust, Merge plan and Bundle show what prikk says, in prikk's words;
> - the "window too small" notice is a stop.
>
> Underneath, the desktop app is built and tested, and **isn't published** (`stikk-gui` and `stikk-gui-design` stay
> `publish = false`).
>
> The architect's proposal is `.git-exclude/release/0-23-0-proposal.md`. **Read its Breaking table first.**
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - the version bump, and `Cargo.lock`'s workspace entries;
> - `CHANGELOG.md`;
> - the status texts, `ROADMAP.md`, and the install guide's transcript;
> - `docs/src/contributing/releasing.md`, only where it names the current line (0.22.x).
>
> **Not this handoff:**
> - the RFC files. **Moving RFCs to `done/` is the architect's,** in the prep's review commit;
> - the workflows, `deny.toml` and any crate's code.
>
> RFC 011's row links this handoff; the architect added it. Anything else: stop and report. **No branch.**

---

## 1. The bump

- **`0.22.1` → `0.23.0`** in `[workspace.package]` and every `0.22.1` pin in the root `Cargo.toml`. There are seven,
  `stikk-gui-design`'s included.
- `cargo update --workspace`: **only `stikk*` lines may move.**
- **No new crate name is published,** so the tag day has no hand publish.

## 2. `CHANGELOG.md`

`## Unreleased` becomes `## 0.23.0 — <the date you push>`.
- **The bold summary** replaces *"stikk reads prikk 0.62"*. Write it for a terminal user, in this shape: *"stikk now
  works with today's prikk (0.62), and shows more of what prikk says, in prikk's own words: on Verify, the Trust
  screen, Merge plan and Bundle. The "window too small" notice is now a stop."* **Promise no desktop app and no date.**
- **`### Breaking`: add RFC 077's rows, which aren't there yet:**
  - `VerifyReport::Listed` holds `Box<Verification>`, and `VerifyView::Checked` holds `Box<Checked>`
    (`clippy::large_enum_variant`);
  - `Verification` gains `temp_files` and `publication_trust_issues`;
  - `TrustedKey` gains `defect` and `defect_message`;
  - `Checked` gains `temps` and `trust_issues`;
  - `TrustRow` gains `soundness`.

  Fold them into the existing bullets where one already names the type (`Verification`, `Checked`), rather than
  adding a second bullet for the same struct.
- **Run `cargo public-api -p <crate> diff 0.22.1` for the six library crates at the prep head,** and check the section
  against it, row by row.
  - **Every removed or changed item is in `### Breaking`.**
  - **So is every new field or variant** on a struct or enum that isn't `#[non_exhaustive]`.
  - **`stikk_tui::text::{compose, identifier, inert}` aren't Breaking:** they're re-exported from their old path. Say
    so in one line, so no reader of the diff thinks they were lost.
  - **If the tool shows anything the proposal's table doesn't,** report it. Don't fold it in silently.

## 3. Text and stamps

- **The three status texts say 0.22.x:**
  - `crates/stikk/README.md:64–65`;
  - `docs/src/index.md:23–24`;
  - `docs/src/contributing/releasing.md:151–157`.

  Make each **0.23.x**. Keep its sentence about what a user gets, and replace the 0.22.0 sentence with one plain
  sentence of what 0.23 adds (the summary's first sentence will do). **No desktop app is promised.**
- **The install guide's transcript** (`docs/src/guide/install.md:70`): 0.22.1 → **0.23.0** (the carried rule).
- **`ROADMAP.md`:** a *Shipped* section for 0.23.0 in the style of 0.22.0's, one bullet per RFC: 069, 070, 072, 073,
  074, 076 and 077.
  - **RFC 071 is listed as designed and measured, not shipped:** the publishing release builds it.
  - **The desktop app is in progress, not shipped.**

## 4. Submit, and the runs before the tag (no branch)

**Before submitting:**
- **all gates, once:**
  - the rustdoc gate (never exempted) and `rfc_index`;
  - **the package gate as** `cargo +stable package --workspace --exclude stikk-real-binary --exclude stikk-gui
    --exclude stikk-gui-design --locked`;
- the **local real-binary suite at 0.28 and 0.62**, `--test-threads=1`;
- `release.yml`'s `awk` for `0.23.0`, printing the section it will publish;
- `cargo public-api`, as in §2, verbatim.

**Package it** to `.git-exclude/review-request/011-release-0-23-0-preparation/review-request-v1.md`.

**After approval:**
1. Push.
2. On `main`, dispatch, at **the SHA to be tagged:**
   - `release-trial.yml`, every leg (RFC 066 decision 4). A red leg stops the cut;
   - the full-matrix suite;
   - **supply chain, even when a dependency push already ran it** (RFC 072);
   - `installers.yml`;
   - `aur.yml` with `push` unchecked.
3. **Report every run and leg at that SHA,** and which jobs failed in any run, and why. Watch with
   `gh run watch <id> -i 60`, one watcher at a time.

## 5. For the tag (the owner's, recorded here so nothing is missed)

- **Every crate is published by its trusted publisher.** Read the crates job's log for each of the seven. If one is
  refused, stop: nothing is published by hand without the owner.
- **Read the AUR push job's log,** not its colour (the carried rule).
