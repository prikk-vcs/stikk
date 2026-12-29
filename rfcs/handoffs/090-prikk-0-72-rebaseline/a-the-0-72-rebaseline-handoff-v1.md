# Handoff A — RFC 090: the prikk 0.72.0 re-baseline (v1)

**Companion to:** [RFC 090](../../accepted/090-prikk-0-72-rebaseline.md), accepted 2026-12-29.
**Issued** 2026-12-29, against `main` at the commit that issues it.
**Taken after RFC 087 Handoff A's review v2** (the read latch's fix ruling), **and before the rest of that handoff.**
RFC 087's work stays on `wip/087-snora-0-77`. This handoff starts from `main`, and the two meet when RFC 087's branch
is rebased onto it. Line numbers below are as at issue; the name beside each is what to find.

> **What this is.** At format 10 nothing stikk reads changes shape (RFC 090 F1, F2). At format 12, which brings
> retired author keys, stikk is wrong twice:
> - it offers a commit prikk will refuse (F3);
> - it lists a retired key's queued work on the seal's confirmation card exactly as it lists sound work (F4).
>
> §1 moves the ceiling, §2 withholds the author's writes while that key is retired, §3 puts prikk's author word on
> the seal's confirmation card, and §4 makes the suite meet format 12.
>
> **Your report:** `.git-exclude/reports/090-prikk-0-72-rebaseline/`. The architect's folder `architect/` is already
> there: read `m72.sh` and `m72.txt`, and never edit them. Copy into the report's root:
> - `gates.sh`, `fonts.sh`, `fonts-verdict.sh`, `fails-without.sh`, `fresh.sh` and `public-api.sh` from
>   `086-prikk-0-69-rebaseline-b/`, in their v3 state;
> - `suite.sh` and `install-ceiling.sh` from `089-prikk-0-71-rebaseline/`.
>
> Fix every header label. `fonts-verdict.sh` and `fresh.sh` accept the whole suite (no filter), as RFC 087's copies
> do.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-prikk`: `version.rs`; the `key status` reader and the `status` queue reader
>   (`cli_backend/parse_json.rs`); `RoleDetail`, `RoleFacts`, `QueuedPatch` and a new author-outcome type (`lib.rs`);
>   the backend's author check (`cli_backend.rs`); their tests;
> - `crates/stikk-model`: the author readiness the gate reads, and only if §2 needs a field there;
> - `crates/stikk-core`: `confirm.rs`'s signing gate, `orient.rs`'s author words, `seal.rs`'s frozen list, and their
>   tests;
> - `crates/stikk-tui` and `crates/stikk-gui`: where each draws the author key's state, and the seal's confirmation
>   card; `words.rs` and its tests; the harness, `rules.rs`, the golden frames and their fixtures;
> - `crates/stikk-real-binary`;
> - every live statement of the range (§1);
> - `CHANGELOG.md`.
>
> **Not sanctioned:**
> - **any key command, and any seed path in stikk's words.** stikk manages no key material (`ASM-3`, `DM-N1`);
> - **blocking a seal on an author word.** prikk refuses nothing, and the card's reading gate and confirmation are
>   unchanged (decision 3);
> - **`format upgrade` run by stikk,** or any write that moves a repository's format. Only the suite's setup runs it;
> - **`sync`, `unaccept` and `acceptance_note`** (RFC 090 F5);
> - `stikk-app` (unless a field a front end needs passes through it, and then say so), `stikk-state`, the Snora pin,
>   anything on `wip/087-snora-0-77`, and `.git-exclude/projects/prikk` (read-only).

## 0. Carried

1. **The two `stikk_said` fields in `CHANGELOG.md`'s `### Breaking` list.** This was RFC 087 Handoff A §0.6. This
   handoff reaches `CHANGELOG.md` first, so it's done here. The *"Three structs gained a field each"* bullet (at issue,
   `CHANGELOG.md:104`) also names `stikk_core::trust::TrustWriteResult::stikk_said` and
   `stikk_app::Overlay::TrustResult::stikk_said`, each in one clause: stikk's own sentence about a trust write, drawn
   in stikk's voice, never under prikk's label. Fix the bullet's count, and say in your request that §0.6 is done.

## 1. The ceiling to 0.72 (decision 1)

1. **`VALIDATED_MAX_MINOR` 71 → 72,** with the raise recorded in its doc comment and no new per-version paragraph.
2. **`ceiling-0.72`** by `install-ceiling.sh 0.72.0`: the release's own `.sha256` against `sha256sum`, `-c`, and
   `--version`.
3. **Every live statement of the range,** by `grep -rn '0\.71'` over the **whole tracked tree**. RFC 089 Handoff A
   found two outside `README.md` and `docs/src/`: `ROADMAP.md`'s `NFR-R03` and `crates/stikk/README.md`. **Never
   touch a released version's record:** no *Shipped* line, no *"0.X works with"*, no RFC 089 raise sentence. List
   every hit, before and after, with the reason each one left stays.
4. **`ASM-2`'s raise chain** gains its RFC 090 clause: what 0.72 changed, what reaches stikk (F3, F4), and the suite's
   count at both ceilings.

## 2. A retired author key withholds the author's writes (decision 2)

1. **Two band constants** in `version.rs`, each with its measurement in its doc:
   - `AUTHOR_RETIRED_FROM_MINOR = 72`, for `key status`'s `roles[].retired`;
   - `PATCH_AUTHOR_FROM_MINOR = 60`, for §3. Measure it, don't take it from prikk's source comment: run `status
     --format json` on a repository with one queued commit at `ceiling-0.60` and at `floor`, and record whether
     `queue.patches[].author` is there. If it first appears at another version, use that one and say so.
2. **The `key status` reader.** At and above the band, `retired` is required. The author's must be `true` or `false`,
   the maintainer's `null`. Anything else, including a missing field, is an environment error that names the field and
   the value, escaped (`escape::quoted`). Below the band it isn't looked for.
3. **The gate reads the author role itself.** Every write whose `SigningRequirement` is `Author` (`confirm.rs:853`) and
   the backend's own check (`cli_backend.rs:1008`) refuse while the author key is retired, **whatever `Capability`
   says**. `Capability`'s ladder lets a maintainer author (`capability.rs:165`), and in RFC 090 F3's measured case
   both keys are usable. So a fold into the ladder alone would still offer Commit. Find every caller that decides
   whether Commit, or stikk's undo of one block, is offered, and name each one in your request.
4. **The sentence,** RFC 090 decision 2's words exactly, where stikk says today that the author key can't be used, in
   both front ends:
   > Your author key `<key id>` was retired in this repository, so prikk won't sign a commit with it. prikk makes a new
   > one, outside stikk: `prikk key status` says how.

   The id under the identifier rule. **No seed path, and no `key generate`,** even though prikk's own text has both:
   the steps are prikk's to print.
5. **Tests:** both closed fields (each value read, each wrong one refused); the band (absent below, required at);
   **a maintainer-capable repository with the author key retired offers no Commit,** in core and in both front ends.

## 3. The seal's confirmation card names the work prikk doesn't call sound (decision 3)

1. **`QueuedPatch` gains the author's outcome,** read from `queue.patches[].author` from `PATCH_AUTHOR_FROM_MINOR`:
   - `author` is required there and may be `null`;
   - `outcome` is a closed set, `sound`, `unverifiable`, `invalid`, `unreadable` and `retired`, with `as_id()` and
     `parse()` like `UnjudgeableReason`;
   - a word outside it is an environment error that names it, escaped.

   This is the one queue read the seal's count and list come from (RFC 028 decision 4), so a word stikk doesn't know
   fails that read, as an unknown `authoring` already does (`parse_json.rs:1216`). Below the band, no outcome.
2. **`seal.rs`'s frozen list** carries each row's outcome. Core builds the heading and each row's sentence. The
   heading appears only when at least one patch isn't `sound`:
   > prikk doesn't call the author's signature sound on `<n>` change(s) here. It seals them anyway; you decide.

   Each such patch keeps its row (short id and message, as now). Under it: prikk's word under prikk's label, then
   stikk's sentence, RFC 090 decision 3's table exactly:

   | prikk's word | stikk says |
   | --- | --- |
   | `retired` | It verifies, but the key that signed it was retired in this repository. |
   | `invalid` | It doesn't verify against the key recorded here for its id, or two keys are recorded for that id. |
   | `unverifiable` | No key is recorded here for its id, so prikk can't check it. |
   | `unreadable` | prikk couldn't read the keys recorded here, so it didn't check it. |
   | `null` | It names no author key. |

   `null` has no word of prikk's to draw, so its row has stikk's sentence alone, and no prikk label over nothing.
3. **Both front ends draw it,** before the frozen list, in the order above. The card's reading gate, its
   confirmation and the no-audit acknowledgement after it are unchanged. **The window's words are core's,** held equal
   by a test, the way RFC 089 Handoff A's `the_windows_words_for_a_note_are_cores_own_words` holds the note's. Every
   new sentence reaches every theme-by-size cell, drawn whole.
4. **Tests:** each of the five outcomes and `null` read; an unknown word refused, naming it; a card with only sound
   patches draws no heading (the common case must not change); a card with one patch of each kind draws all five
   rows in stikk's words and prikk's, each under its own label. The golden frames gain the scenes they need, and
   no existing frame moves: say so from `git diff --numstat` on `frames.txt`.

## 4. The suite meets format 12 (decision 4)

All at the 0.72 ceiling. Each leg says what it claims below the band.

1. **A retired author key.** A repository the ceiling made, `format upgrade --to 12`, and `trust author retire` of its
   own author key. Then:
   - `key status` reads `retired: true`;
   - stikk offers no Commit, and says decision 2's sentence.

   **Both keys stay usable, as in F3,** so this leg is the one the ladder would pass. At 0.71 the same repository is
   refused at open (`unsupported-repository-format`, `PRIKK_TOO_OLD`), and the leg records that.
2. **A retired key's queued patch.** Commit, then retire, as `m72.sh` M3 does. Then:
   - the seal's confirmation card names the patch with `retired` and stikk's sentence;
   - confirming it seals, exit 0, as prikk does.
3. **F2's folder.** A tracked file replaced by a folder. The leg records `verify`'s verdict and `worktree-status`'s
   entry for it at both ceilings, and asserts only prikk's own answer at each.

Print each leg's facts as a `RFC090-…` line in the suite's record, as RFC 089's legs do.

## 5. Gates, and the public API

- **All gates once, after the commits**, as records are written against `HEAD`. That includes the rustdoc gate
  (never exempted), `rfc_index`, `literal_guard` as its own step, and the records' freshness.
- **The window suite in both fonts,** because the window says new words.
- **The suite at 0.72 and 0.71,** green, with RFC 089's forging sender set, so that no leg skips.
- **The runs that fail it,** one per decision at least:
  - the band ignored;
  - `retired` read as open text;
  - the gate reading `Capability` instead of the author role (leg 1 must fail);
  - an outcome read as open text;
  - the heading drawn for sound patches;
  - prikk's label dropped in each front end.
- **`cargo public-api diff`** for every published crate, against `main` at issue and against 0.23.0. **State each
  Breaking row from the diff,** not from this list.
- **`CHANGELOG.md`:** RFC 090's change under `## Unreleased`, and §0.1. `git diff` the file's `^## ` lines against
  `main`, and show the result.

## 6. Submit

`.git-exclude/review-request/090-prikk-0-72-rebaseline-a/review-request-v1.md`:
- §0.1, and that RFC 087 Handoff A §0.6 is done;
- §1's checksum record, the range grep before and after, and the suite at both ceilings;
- §2's band measurement at 0.60 and below, the readers and their tests, and every caller §2.3 found;
- §3's words in both front ends, verbatim, and the equality test;
- §4's legs, verbatim from `suite.sh`'s records;
- every failing run, with its verdict and `fresh.sh`'s;
- the public-API rows;
- what it cost the local machine.

**Commits pushed to `main`, and CI green, before you submit:** every job, read from the run's own conclusion. If your
session refuses a push, say so, and don't commit on top of it.
