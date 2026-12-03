# RFC 076 — The prikk 0.60.0 re-baseline

**Status.** **Done: implemented, ships in 0.23.0** (moved 2026-12-03, at the release prep's review). **Accepted by the project owner 2026-12-01** (*"Accepted."*), with **Q1 answered: yes**, decisions 4 and 5
belong in 0.23.0. [Handoff A](../handoffs/076-prikk-0-60-rebaseline/a-the-0-60-rebaseline-handoff-v1.md).
**Proposed 2026-12-01** by the architect, as 0.23.0's second conditional increment, beside RFC 074. **The cut doesn't
wait for it.**
**Amended 2026-12-02** by the architect, from Handoff A's measurement: **a gloss defers from the band where prikk's
sentence began naming the step,** not from 0.60. For *"not trusted by policy"* that's 0.45. The gloss's second half,
which only stikk can say, stays at every version.
**Handoff A approved 2026-12-02: RFC 076 is complete for 0.23.0,** and moves to `done/` with it. The publication-in-flight
state is held at reader level only: a shipped prikk can't reach it.
**Measured** on `main` at `85f587d`, against prikk's 0.60.0 CHANGELOG (`git show 0.60.0:CHANGELOG.md` in
`.git-exclude/projects/prikk`), prikk's letters 037 and 038, and stikk's readers in `stikk-prikk`. The published
binary is installed on the owner's machine (`prikk 0.60.0`).
**Tracks.**
- RFC 074, the 0.59 re-baseline, whose order and method this follows;
- prikk RFC 174 and RFC 172, the two rows in `ROADMAP.md`'s table of prikk designs;
- stikk's letter 025, which asked for `merge-plan` and `bundle verify` in JSON;
- RFC 070 Handoff C's rule, *one decision, one place*: a claim a screen makes is decided in `stikk-core`.

**Touches.**
- `crates/stikk-prikk`: the ceiling and the readers;
- `crates/stikk-core`: Verify's and Merge plan's claims;
- `crates/stikk-tui` and `crates/stikk-gui`: drawing them;
- `crates/stikk-real-binary` and the suite's binaries;
- `CHANGELOG.md`.

## Summary

**prikk 0.60.0 builds most of what stikk asked for,** and changes one behaviour stikk mustn't miss:
1. **`verify` no longer fails on received history signed by a key this repository hasn't adopted,** when only
   `remotes/` reaches it. It exits 0 and lists that history in a new `received_unadopted[]`. **stikk reads `verify`'s
   verdict, failed conditions, sessions and stages, and nothing else.** At 0.60 its Verify screen would say *"prikk
   reports this repository sound"* and *"prikk reported no failed condition"* over history nothing has verified.
   **That's the finding that makes this RFC necessary.**
2. **`merge-plan` and `bundle verify` gain JSON forms,** which stikk reads today by parsing text.
3. **Every command with a JSON form prints `refusal-v1` when it refuses.** stikk already reads a refusal first in
   every reader (RFC 074 decision 5), so nothing breaks. What's left is measuring that what stikk shows is unchanged.
4. **Two exit codes move** (a malformed `--ref` is now exit 2), **and new facts appear:** who first sealed a block,
   the author key of each patch, `truncated`, `log --paths` and `--after`. **The facts wait for the features batch
   after 0.23.0** (decision 7).

## Findings

### F1 — what 0.60 changes in what stikk reads (measured from the CHANGELOG and stikk's readers)

| prikk 0.60 change | What stikk reads | Effect on stikk |
|---|---|---|
| `verify`: received, unadopted history is information, exit 0, `received_unadopted[]` | `verdict.ok`, `failed_conditions`, `active_sessions` and `stages` (`parse_json.rs:419-520`) | **a sound verdict over unverified history,** shown without it (F2) |
| `verify-report-v1` gains `ref_publication_issues[]` (a publication in flight is `blocking: false`, verdict still ok), `ways_out[]`, `warning_counts`, `trailing_partial_bytes[]` and `unreached_withheld` | none of them | the same shape: a sound verdict with information beside it that stikk doesn't show |
| `merge-plan --format json`: `merge-plan-v1`, closed `status`, `outcome` and `action`, and `action_message` | text, through `evidence_outcome` (`cli_backend.rs:965-985`) | nothing breaks, since the text is unchanged. The JSON is what stikk asked for |
| `bundle verify --format json`: `bundle-verify-v1`, and its `note` (structure only, no signature verified) | text | likewise |
| `refusal-v1` on stdout for twelve more commands, and a `details` field | read first by every JSON reader since RFC 074 | **to measure:** that the message stikk shows, and its classification, are what 0.59's stderr gave |
| `log --ref` and `worktree-status --ref` with a malformed value: exit 2 | stikk passes `--ref` from a parsed `RefName` or from prikk's own block ids | **to measure:** that stikk can't pass a malformed value |
| a block id of the wrong kind is `point-not-found` (it was `refused`) | stikk keys on neither id (`grep`: no reader matches `"refused"` or `"point-not-found"` as a refusal id) | none |
| *"not trusted by policy"* ends `(adopted here: <ids>)`; an author-only machine is told the first step | stikk's glosses on prikk's trust sentences | **to measure:** a gloss that now repeats prikk's own next step defers at 0.60, as RFC 074 decision 3 did |
| `recognized_by[]`, `author`, `truncated`, `log --paths` and `--after`; JSON for `sync accept`, `doctor` and `unlock` | none | new facts and forms (decision 7) |

### F2 — the Verify screen at 0.60

**Measured from the reader and Handoff C's decisions,** for a repository whose only finding is received history
signed by an unadopted key:
- **at 0.59,** prikk fails: `publication-trust`, an item of `failed_conditions`. Verify shows the failure;
- **at 0.60,** `verdict.ok` is true and `failed_conditions` is empty. Verify shows `Checked::condition_claim()`'s
  *"prikk reported no failed condition."* (B1), and nothing about the history.

**Both statements are true, and together they mislead.** prikk's own text prints *"received history signed by
unadopted keys: N"* and a line each. stikk must say what prikk says.

### F3 — prikk's two new forms carry their own words

- **`merge-plan-v1`'s `action_message`** is prikk's sentence for the next step. **Its wording isn't promised.** It's
  shown verbatim, never matched on.
- **`bundle-verify-v1`'s `note`** is prikk's sentence that a verified bundle is not a trusted one. That's a safety
  claim stikk should show where it shows the verification.

## Decisions

### 1. The ceiling: 0.60

`VALIDATED_MAX_MINOR` goes from 59 to 60, first, so the suite reports what it costs. **The suite runs at 0.60 and at
0.59.** `ceiling-0.60` comes from prikk's published release, checked against its `.sha256`.

### 2. Refusals on stdout: measured, not changed

**For every reader whose command now prints `refusal-v1`,** the suite shows that at 0.60:
- the message stikk shows is the sentence 0.59 printed on stderr;
- its classification is unchanged.

**The expectation is no change, and why:**
- a failed run is classified by `classify`, which reads **stderr first** (`pick_message`, `classify.rs:83-90`);
- 0.60 keeps the prose on stderr. The `refusal-v1` on stdout is what the classifier would fall back to only when
  stderr is empty.

**So the measurement is the guard,** not a fix in advance. **`details` is read nowhere yet,** and that's stated.
Where the two disagree, it's a finding, fixed in this RFC.

### 3. Verify says what prikk attached to a sound verdict

- **At 0.60, stikk reads `received_unadopted[]` and the non-blocking `ref_publication_issues[]`.**
- **Core decides the claim** (Handoff C's rule): a sound verdict is shown with *"received history signed by keys this
  repository hasn't adopted isn't verified"*, and its count, and each item's message **verbatim**, under the prose
  rule.
  - No `argv` is offered and no adoption is offered from Verify: adopting a key is a person's decision (prikk's own
    words).
  - **Both front ends draw it.**
- **B1's sentence stays true** (*no failed condition*), and is never shown alone over such history.
- **Below 0.60** nothing changes: prikk fails the verdict, and stikk shows the failure.

### 4. `merge-plan-v1` at 0.60

- **At 0.60 and above, stikk reads the JSON:**
  - `status`, `outcome` and `action` are **closed** sets. A value outside them is an environment error, never a
    guess;
  - `action_message` is drawn verbatim as prikk's next step, under the prose rule.
- **Below 0.60, the text reader stays.**
- **The two readings agree:** for every plan state the suite reaches, the JSON's outcome equals the text's.

### 5. `bundle-verify-v1` at 0.60

- **At 0.60 and above, stikk reads the JSON,** and shows prikk's `note` verbatim wherever it shows the verification.
- A bundle that doesn't decode is `refusal-v1`, `input-undecodable`, shown as prikk's refusal.
- **Below 0.60, the text reader stays.**

### 6. Exit codes and ids: measured, no change expected

- **Show that every `--ref` stikk passes is a parsed ref name or a block id prikk gave it.** A malformed value
  can't reach `log` or `worktree-status`.
- **Show that no reader keys on `refused` against `point-not-found`.**

### 7. What waits for the features batch

`recognized_by[]`, each patch's `author`, `truncated`, `log --paths` and `--after`, and the JSON of `sync accept`,
`doctor` and `unlock` are **new facts**, not changes to what stikk already says.
- **They join prikk 0.57 and 0.58's features after 0.23.0,** when both front ends gain them together (`ROADMAP.md`).
- `ROADMAP.md`'s RFC 174 and RFC 172 rows are updated to say what 0.60 built and what this RFC adopted.

### 8. prikk 0.61's notice (letters 037 §5 and 038)

**Nothing changes now.** In 0.61 `trust maintainer add` refuses two more cases, each with its own id. **stikk shows
prikk's refusal verbatim** (decision 2's path), and the two key-id conflict ids it reads keep their spelling. The 0.61
re-baseline measures them.

## Open question (answered)

**Answered by the owner 2026-12-01: yes.**

**Q1 — Do decisions 4 and 5 (the two JSON forms) belong in 0.23.0?**
- **Yes (recommended):**
  - they replace text parsing, the fragile path, with the forms stikk asked for in 025;
  - prikk asked to be told when they're read, and 0.23.0's release letter can say so;
  - both front ends already draw these screens, so the only new thing on screen is prikk's own next-step sentence.
- **No:** they move to the features batch, and 0.23.0's RFC 076 is decisions 1–3 and 6. **Decision 3 is in 0.23.0
  either way:** without it, stikk's Verify screen at 0.60 says less than prikk does.

## What this RFC does not do

- **No new screen,** and no new fact beyond prikk's sentences on Verify, Merge plan and Bundle.
- **No change below 0.60,** apart from shared code paths.
- **No reading of `details`.** It's a candidate for RFC 074's open lock question, in its own time.

## Evidence plan

**Handoff A, on acceptance.**
- **The suite at 0.60 and 0.59,** with one fixture per new state:
  - received history signed by an unadopted key, through a bundle import;
  - a plan for every `merge-plan` status the suite can reach;
  - a damaged bundle.
- **Each refusal reader at both versions** (decision 2).
- **Both front ends' drawing of decision 3,** with the run that fails it: today's Verify at 0.60, saying sound alone.
- **The local-machine rule** governs every local step.

## Changelog

**For 0.23.0:**
- the validated ceiling is 0.60;
- Verify shows the received history prikk hasn't verified, in prikk's words;
- Merge plan shows prikk's next step, and Bundle prikk's note.
