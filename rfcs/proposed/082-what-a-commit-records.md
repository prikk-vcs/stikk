# RFC 082 — What a commit records, on its confirmation

**Status.** **Proposed 2026-12-07** by the architect. RFC 079's Handoff C review (v2 §3) found that the commit
confirmation names neither the files it records nor the message. The owner agreed to an RFC for 0.24.0 (*"Both your
recommendations are accepted."*, 2026-12-07; the recommendation was the architect's). **This RFC still needs the
owner's acceptance.**
**Read** against stikk's code on `main` at `ba8601f`.
**Checked on the binary, in a fresh scratch repository only** (prikk 0.64.0, its own `HOME`; nothing of a real
repository touched). Over a committed baseline: one file edited, one deleted, one file's mode changed, and one new
file.
- **`worktree-status --format json`:**
  - `modified keep.txt`;
  - `modified mode.txt` (*"tracked file mode differs from the baseline (no longer executable)"*);
  - `missing new.txt`;
  - `untracked another.txt`.

  Every entry is `authoring: authored`.
- **`commit -m third`** recorded each of them: `edit-text keep.txt`, `change-perm mode.txt`, `delete-file new.txt`,
  `create-file another.txt`. **The worktree was clean afterwards.** An earlier round recorded a new file inside a new
  folder the same way (`create-file sub/inner.txt`).

**Tracks.**
- `FL-05` step 5 (*"Confirmation summarizes the whole-worktree capture (file counts)"*), which this amends;
- `FR-056`'s rule, *"the commit view must make 'commits are whole-worktree' explicit"*;
- RFC 044 decision 6 (a tag's message restated on its card, `message_note`);
- RFC 045 decision 5 (a switch's files on its card, and how the list gives up height);
- RFC 030 decision 3 (the token owns what was previewed);
- RFC 069's rules for the window's cards, rule 8's reading gate among them.

**Touches.**
- `stikk-core`: the commit's summary and its token;
- `stikk-app`: the commit flow;
- `stikk-tui` and `stikk-gui`: drawing the two new parts;
- `stikk-real-binary`, `docs/src/reference/external-design.md` (`FL-05`), and `CHANGELOG.md`.

## Summary

**A commit's confirmation shows counts only:** *"1 modified, 0 missing, 1 untracked"*. It doesn't say which files,
and it doesn't show the message just typed. **A commit records the whole worktree**, untracked files included
(above). So a reader who confirms is agreeing to a list they never see, under a message they can't check.
**This RFC puts both on the card:**
- **the files, by name,** each with the word the Changes view already uses for it;
- **the message,** as a tag's card already shows its message.

**The token carries the message,** so the message on the card is the one prikk records.

## Findings

### F1 — the card lists no file (`commit.rs:397`, `app.rs:5541`)

**Core builds the card's facts from the counts alone.** The preview's own list (`CommitPreview::changes`) reaches
the program, which drops it: `CommitPreviewOutcome::Ready { preview: _, token }`.
- **Commit is offered from every screen** (`op.commit`, `c`). It's also one of the Changes view's own actions, but
  from History or Queue no list of files is on screen at all.
- **The Changes view can hide untracked files** (`u`, display only), and the view says a commit still takes them
  (`COMMITS_ARE_WHOLE_WORKTREE`, `HiddenUntracked`, `changes.rs:310` and `:370`). **The card doesn't**: a reader who
  hid them, then pressed `c`, sees *"1 untracked"* and nothing else.
- **"untracked" alone reads as "not part of this".** Measured above, it means a file the commit creates.

### F2 — the card doesn't show the message (`app.rs:1812`)

**The message is asked before the preview** (`FL-05`'s order, rightly: a confirmation restates a finished
intent). The program then keeps it beside the token (`PendingCommit::Confirming { token, message }`), and the card
never shows it.
- **A tag's card already shows its message** (`message_note`, RFC 044 decision 6), and both front ends draw it
  through `inert` (`overlay.rs:1474`, `card.rs:1517`). Commit sets it to `None`.

### F3 — nothing ties the confirmed message to the recorded one (`commit.rs:532`)

**`commit_confirm_and_execute` takes the message as a parameter.** The token fixes the ref and the previewed view
(RFC 030 decision 3), but any message may be passed beside it. The program passes the right one today. **The type
doesn't hold it**, and once the card shows a message, the card and the record could differ.

## Decisions

### 1. The card names every file the commit records

- **A new part of the commit's `ConfirmationSummary`:** every entry of the previewed view, in prikk's order, each
  as its `ChangeKind` and its path. **`None` for every other operation.** The field's name is the dev team's.
- **Labelled *"Records these changes:"***, so every row reads as part of this commit, whatever its word.
- **Each row is the kind's word, then the path.** The word comes from **the same function each front end's Changes
  view already uses** (`stikk-tui/src/view/changes.rs:368`, `stikk-gui/src/view/changes.rs:239`), so the card and the
  view can't call one file two things. No `_` arm. `ChangeKind::Other` keeps prikk's word verbatim, as the view
  does.
- **Every path is repository text:** drawn through `inert` (`C-T2a`).
- **Placed after the counts,** where a switch's file list sits. The counts stay: they're the facts every tier-2 card
  carries.
- **Declared renames keep their own notices** (RFC 034). A rename's two entries also appear in the list, as the
  counts already say (`RENAMES_ALSO_COUNTED`).

### 2. How the list gives up height: the switch's rule in each front end

- **The terminal:** the list gives up rows, never the counts, the consequence, the message or the affordances (RFC
  045 §3c's rule, `overlay.rs:1571`). **What it gives up, it says:** a line from core, like `unshown_paths_line`,
  that names how many aren't shown and where they're all listed: **the Changes view** (`w`).
- **The window:** the list is drawn whole, and the card scrolls. **Rule 8's reading gate** already makes reading to
  the end the condition of confirming (`card.rs:1454`'s rule for every list).

### 3. The card shows the message

- **Core sets `message_note` to the commit's message,** so both front ends draw it as they draw a tag's: labelled
  *Message:*, under the consequence, through `inert`.
- **The message is what's recorded:** the text after the program's trim, never what was typed before it.

### 4. The token owns the message

- **`commit_preview` takes the message,** and `CommitToken` keeps it private, beside the ref and the view.
- **`commit_confirm_and_execute` no longer takes a message,** and records the token's.
- **`PendingCommit::Confirming` no longer holds one.**
- **This is Breaking** for `stikk-core`'s public API: two signatures change. RFC 011 allows it before 1.0, and the
  changelog names it. **Name the rows from `cargo public-api diff`.**

### 5. `FL-05` step 5 is amended

*"Confirmation summarizes the whole-worktree capture: the counts, every file it records with the Changes view's
word for it, the message, and the AUTHOR key id to be used (FR-121 tier 2)."* `FR-056`'s rule is met by the list.

## What this RFC does not do

- **No selection of files.** A commit still records the whole worktree (`UD-06`, `OS-3`).
- **No new words for a kind.** If *untracked* is the wrong word for users, that's a change to the Changes view and
  the card together, in its own RFC.
- **No change to the result card,** which already lists prikk's recorded operations verbatim.
- **No change at any prikk version's behaviour.** The list is the view the preview already reads.

## Evidence plan

**One handoff, after RFC 081's Handoff A is approved**: one handoff open at a time.
- **(unit, core)** the summary lists every entry, kind and path, and sets the message; the token's message is the
  one recorded. **The run that fails it:** today's summary, with counts only and `message_note: None`.
- **(H, window)** the commit card across the theme × size matrix, with **one file, many files and a long
  message**, and the reading gate over a list taller than the card.
- **(golden frames, terminal)** the same three, and the clipped list with its unshown line at 60 × 15.
- **(suite, at 0.64)** a commit over modified, missing, untracked and a mode change: the card lists all four, and
  each is in prikk's result. **The run that fails it:** today's card.
- **Measured once at 0.64:** what a commit records for an `unsupported` entry prikk marks `authored`. **If it isn't
  recorded, stop and report:** the heading would then be wrong for that row.
- **`cargo public-api diff`** against 0.23.0 for every published crate, Breaking rows from the diff.

## Changelog

**For 0.24.0:** a commit's confirmation names every file it records and shows its message. **Breaking:**
`commit_preview` takes the message, and `commit_confirm_and_execute` no longer does.
