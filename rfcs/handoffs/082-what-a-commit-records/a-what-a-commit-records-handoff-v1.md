# Handoff A — RFC 082: what a commit records, on its confirmation (v1)

**Companion to:** [RFC 082](../../accepted/082-what-a-commit-records.md), accepted 2026-12-07 as revised, issued after
RFC 083's handoff (approved 2026-12-08).
**Issued** 2026-12-08, against `main` at the commit that issues it. The ceiling is prikk 0.65.

> **What this is.** §0 is what RFC 083's review carried here. §1 measures what the RFC needs measured before anything
> is drawn. §2 to §8 are its decisions.
>
> **Copy the report's scripts from `.git-exclude/reports/083-prikk-0-65-rebaseline/`,** the newest, never from an
> earlier report.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-core`: the commit's summary, token and message (`commit.rs`, `confirm.rs`), `CountKind`, and §0's
>   Undo sentence (`undo.rs`);
> - `crates/stikk-app`: the commit flow (`PendingCommit`, the message prompt, the worker's two calls);
> - `crates/stikk-tui` and `crates/stikk-gui`: drawing the list and the message;
> - `crates/stikk-real-binary`;
> - `docs/src/reference/external-design.md` (`FL-05` step 5), and `CHANGELOG.md`;
> - a new `.git-exclude/reports/082-what-a-commit-records/`.
>
> **Not sanctioned:**
> - `stikk-prikk` and `stikk-state`. **If a decision needs either, stop and ask;**
> - the Changes view's own words (RFC 082, *What this RFC does not do*);
> - how seal, switch and merge clip their lists in the terminal (RFC 082 F5).

## 0. Carried from RFC 083 Handoff A's review

From `.git-exclude/reviewed/083-prikk-0-65-rebaseline-a/review-result-v1.md` §3:
1. **Undo when prikk names no current branch.** `undo_preview` answers `NOT_THE_CURRENT_BRANCH` (*"Undo works on the
   branch you are on. Switch to it first."*) when `orientation.current_branch` isn't a branch (`undo.rs:981`). The
   reader may be on a closed branch, which prikk reports as no branch at all, so *"switch to it"* sends them in a
   circle.
   - **That case gets its own sentence in core:** *"Undo works on the branch you are on, and prikk doesn't say which
     branch that is."*
   - The two other uses (`:1004`, `:1007`: the block isn't in this branch's history) keep today's sentence.
   - **Tests:** (unit) each of the three cases; **the run that fails it:** the old sentence over an unresolved
     current branch. **(suite, at 0.65)** RFC 083's closed-current-branch leg now records the new sentence.
2. **`CHANGELOG.md:114`** reads as a fragment (*"From 0.64: Three of 0.64's changes reach what you see"*). Make it
   one sentence.

## 1. Measured first, at 0.65, before anything is drawn

**In the suite, each case recording prikk's `worktree-status` entries and declarations, then the operations prikk's
own `commit` printed.**
1. **Every declaration resolution prikk reports** (`DeclarationResolution`: `rename`, `deletion`,
   `deletion-ignored`, `never-tracked`; `refused` blocks before any card, RFC 034 §5): build each the way the suite's
   RFC 034 legs do, then commit.
   - **The RFC's expectation:** `rename` is recorded as one `rename-path`, and every other resolution's entries are
     recorded as decision 1 maps them (`untracked` as new, `missing` as deleted).
2. **An `unsupported` entry prikk marks `authored`:** what `commit` records for it. Build it the way the suite's RFC
   027 legs do.
   - **If it's recorded,** it takes the word for what is recorded.
   - **If it isn't,** it goes under *"Not recorded:"* (§2).
3. **A mode-only change** (`chmod +x`, Unix only), and a file that's edited and has its mode changed: both
   `modified`, both recorded (`change-perm`, `edit-text`). One row, *changed*.

**If any measurement disagrees with RFC 082's decisions 1 to 3, stop and report** before drawing anything: the
heading *"Records"* would then be wrong for that row.

## 2. What the commit records, in core (decisions 1 to 3)

- **A typed kind for one recorded change,** with four cases: **new**, **changed**, **deleted**, and **renamed** (from
  a path). The type's and the field's names are yours.
- **Built from the previewed view, in prikk's order:**
  - `untracked` → new; `modified` → changed; `missing` → deleted;
  - **a declaration prikk will author as a rename** (resolution `rename`) → one renamed row, its two entries not
    listed again. Its RFC 034 §4 sentence (content or mode also changes) stays among `declaration_notices`;
  - **any other resolution:** prikk's notice stays (RFC 034 §3), and its entries are rows by the mapping above,
    **as §1 measured**.
- **Two labelled lists apart from it,** each `None` or empty when there's nothing to say, and never mixed into the
  recorded rows (RFC 050 C1):
  - **"Not recorded:"**, for `unsupported`, only if §1.2 measured it isn't recorded, each with prikk's detail;
  - **"stikk hasn't measured what a commit records for these:"**, for `ChangeKind::Other(word)`, with prikk's word
    verbatim. **It doesn't block the commit** (RFC 027 Q1 (b)).
- **On the commit's `ConfirmationSummary`,** `None` for every other operation.
- **Every path, and prikk's word and detail, is repository text:** each front end draws it through `inert` or
  `identifier`, as it draws a switch's files.

## 3. Drawn in both front ends (decisions 1 and 5)

- **The label carries the total:** *"Records 4 changes:"*, *"Records 1 change:"*. The plural is each front end's,
  as `CountKind` already does for *"1 patch"*.
- **Each row is the word, then the path,** and a rename reads `old → new`. **Each front end words the four kinds
  itself** (`Say` in the window), with no `_` arm.
- **Placed where the counts were,** after the target rows.
- **Drawn whole, in both:** no row clipped, and no unshown-rows line. **The card scrolls, and the reading gate both
  front ends share holds Confirm** until the last row has been on screen.
- **At scale:** a worktree of **10,000 untracked files**, measured in both front ends:
  - the time to build and draw the card (H, and the terminal's render);
  - that the last row can be reached with the keys each card already offers, and Confirm then works.

  **Report both numbers.** If either front end is too slow to use, stop and report: that's a design question, not
  yours to solve by clipping.

## 4. The count line leaves the commit's card (decision 4)

- **Commit sets `counts` empty.**
- **Remove `CountKind`'s five commit-only kinds:** `Renames`, `Modified`, `Missing`, `Untracked`, `Unsupported`.
  Check first that commit is still their only user.
- **Remove `ConfirmationSummary::rename_note`,** which only commit sets.
- **`RENAMES_ALSO_COUNTED` stays only if the Changes view still uses it.** Say which.
- **Breaking or not against 0.23.0 is read from `cargo public-api diff`:** `CountKind` is new in 0.24.0.

## 5. The message (decisions 6 and 7)

- **A commit message type in core:** built only from text that isn't blank after trimming, and holding the trimmed
  text. The name is yours.
- **`commit_preview` takes one.** `CommitToken` keeps it private, beside the ref and the view, and the summary's
  `message_note` carries it.
- **`commit_confirm_and_execute` takes no message,** and records the token's.
- **The program** builds the message from the prompt. On a blank one `Enter` does nothing, as today.
  `PendingCommit::AwaitingPreview` holds the message type, and `PendingCommit::Confirming` holds none. Update the
  worker's two calls (`stikk-app/src/worker.rs:570`, `:577`).
- **Both front ends already draw `message_note`** (RFC 044's tag card). Confirm the commit card draws it in the same
  place, under the consequence. Update `message_note`'s doc to name commit.

## 6. `FL-05` step 5 (decision 8)

In `docs/src/reference/external-design.md`, step 5 becomes RFC 082 decision 8's sentence word for word, with an
*Amended 2026-12-08 (RFC 082)* note after it, in the file's style.

## 7. Tests

- **(unit, core)**
  - every mapping; a rename as one row; each labelled list;
  - the message type: blank, spaces only, trimmed, and an inner newline if the prompt can hold one;
  - the token's message is the one recorded (a fake seam that records what `commit` received);
  - **the run that fails it:** today's summary, with counts and `message_note: None`.
- **(H, window)** the commit card across the theme × size matrix: one change, many, a rename, each labelled list, a
  long message, and 10,000 changes. The gate over a list taller than the card.
- **(golden frames, terminal)** the same cases, at 80 × 24 and 60 × 15.
- **(suite, at 0.65 and 0.64)** a commit over an edit, a deletion, a mode change (Unix), a new file and a declared
  rename. **The card's rows match prikk's printed operations, one for one.** **The run that fails it:** today's
  card.

## 8. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), `rfc_index`, and the records' freshness. **The full set
  once before the push.**
- **The window suite in both fonts** (DejaVu Sans and Noto Sans).
- **The suite at 0.65 and 0.64, green,** with `suite.sh`'s own exit status shown.
- **`cargo public-api diff`** against 0.23.0, and a second pass over this handoff's base, so its rows stand apart.
  **Name its Breaking rows from the diff.**
- **`CHANGELOG.md`:** RFC 082's *Changelog*, under `## Unreleased`, with the Breaking rows the diff names.

## 9. Submit

`.git-exclude/review-request/082-what-a-commit-records-a/review-request-v1.md`:
- §0's two items;
- §1's measurements, as a table: state, what `worktree-status` listed, what `commit` recorded;
- §2 to §5, each with its failing run;
- §3's two numbers at 10,000 changes;
- the public-API rows of this handoff;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.
