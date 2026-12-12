# RFC 082 — What a commit records, on its confirmation

**Status.** **Accepted by the project owner 2026-12-07** (*"Yes."*), as revised. **Its handoff is issued after RFC
083's**, one handoff open at a time (RFC 083 Q1, answered A).
[Handoff A](../handoffs/082-what-a-commit-records/a-what-a-commit-records-handoff-v1.md), issued 2026-12-08.
**Handoff A v1 reviewed 2026-12-10: changes requested.** v2 puts the rename's sentence on its row (decision 2) and
restores three doc comments the handoff spliced into other items' docs. **Handoff A v2 approved 2026-12-11.**
[Handoff B](../handoffs/082-what-a-commit-records/b-page-and-end-keys-handoff-v1.md), issued 2026-12-11.
**Handoff B v3 approved 2026-12-12: RFC 082 is complete for 0.24.0,** and moves to `done/` with it. B also found and
fixed a terminal defect older than this RFC: past 65,535 rows its row counts saturated, so a card could be confirmed
before its last rows were drawn (an undo, in 0.23.0).
**Amended 2026-12-10, decision 5:** v1 measured the end of a 10,000-row card as 9,994 presses (223 s) away in the
terminal, and about 3.3 hours away in the window. (The window's figure was the test harness rebuilding its widget
tree for every press; Handoff B measured the window itself at about 20 ms a key. Decision 5 says so.) The architect recommended page and end keys, and a bound on the
window's time per key. The owner approved it (*"Yes."*). That work is Handoff B.
**Revised 2026-12-07** by the architect, after the owner's reading (*"Almost accepted. Consider carefully
on it again with my fundamental philosophy."*). The first draft is in this file's history (`c11d11a`). What changed
was the vocabulary, a declared rename, the count line, clipping, and where the message's rule lives:
- **The rows said each file's state, not what the commit records.** *"untracked"* and *"missing"* under *"Records
  these changes"* contradict the heading, so the card now uses stikk's words for what is recorded (decision 1).
- **A declared rename would have been two rows** where prikk records one (measured below; decision 2).
- **The count line stayed beside the list,** in other words than the list, and it counts a rename three times. It
  goes (decision 4).
- **The terminal would have clipped the list** the RFC exists to show, while the window made the reader scroll to
  its end. The two front ends now treat it alike: drawn whole (decision 5).
- **The message's rule was the program's** while core held the message. It's now a type core owns (decision 7).

**Proposed 2026-12-07** by the architect. RFC 079's Handoff C review (v2 §3) found that the commit confirmation
names neither the files it records nor the message. The owner agreed to an RFC for 0.24.0 (*"Both your
recommendations are accepted."*, 2026-12-07; the recommendation was the architect's).
**Read** against stikk's code on `main` at `c11d11a`.
**Checked on the binary, in fresh scratch repositories only** (prikk 0.64.0, their own `HOME`; nothing of a real
repository touched):
- **Over a committed baseline,** one file edited, one deleted, one file's mode changed, and one new file:
  - `worktree-status --format json` lists `modified keep.txt`, `modified mode.txt` (*"tracked file mode differs
    from the baseline (no longer executable)"*), `missing new.txt` and `untracked another.txt`, every entry
    `authoring: authored`;
  - **`commit` recorded each one:** `edit-text keep.txt`, `change-perm mode.txt`, `delete-file new.txt`,
    `create-file another.txt`. The worktree was clean afterwards. A new file in a new folder is recorded the same
    way (`create-file sub/inner.txt`).
- **After `prikk mv old.txt new.txt`:**
  - `worktree-status` lists **two** entries, `untracked new.txt` and `missing old.txt`, beside one declaration
    (`resolution: "rename"`, `content_changed: false`, `mode_changed: false`);
  - **`commit` recorded one operation:** `rename-path old.txt -> new.txt`.

**Tracks.**
- `FL-05` step 5 (*"Confirmation summarizes the whole-worktree capture (file counts)"*), which this amends;
- `FR-056`'s rule: *"the commit view must make 'commits are whole-worktree' explicit"*;
- RFC 058 decision 5 (an undo's card says what will happen, file by file, in stikk's verbs);
- RFC 044 decision 6 (a tag's message restated on its card, `message_note`);
- RFC 034 §3 and §4 (what prikk does with a declaration, and what else a rename carries);
- RFC 030 decision 3 (the token owns what was previewed);
- RFC 050 review v1 C1 (a different fact gets its own label, not a place among other rows);
- the reading gate both front ends share (`stikk_app::Reading`; RFC 069 rule 8 in the window).

**Touches.**
- `stikk-core`: the commit's summary, its token, its message, and `CountKind`;
- `stikk-app`: the commit flow;
- `stikk-tui` and `stikk-gui`: drawing the list and the message;
- `stikk-real-binary`, `docs/src/reference/external-design.md` (`FL-05`), and `CHANGELOG.md`.

## Summary

**A commit's confirmation shows only counts, in prikk's words:** *"1 modified, 0 missing, 1 untracked"*. It doesn't
say which files, it doesn't show the message just typed, and *untracked* reads as "not part of this" when it means a
file the commit adds. **This RFC makes the card say what confirming does:**
- **every change the commit records, file by file, in stikk's plain words:** *new*, *changed*, *deleted*,
  *renamed*. A declared rename is one row, as prikk records it;
- **apart, under their own labels, anything the commit won't record or stikk hasn't measured,** so nothing
  under *"Records"* is a guess;
- **the message,** as a tag's card already shows it.

**What's on the card is what is recorded:**
- the list is drawn whole and must be read to its end, in both front ends;
- the token carries the message, and core alone decides what a message is.

## Findings

### F1 — the card lists no file (`commit.rs:397`, `app.rs:5541`)

**Core builds the card's facts from counts alone.** The preview's own list (`CommitPreview::changes`) reaches the
program, which drops it: `CommitPreviewOutcome::Ready { preview: _, token }`.
- **Commit is offered from every screen** (`op.commit`, `c`). It's one of the Changes view's own actions too, but
  from History or Queue no list of files is on screen.
- **The Changes view can hide untracked files** (`u`, display only), and says a commit still takes them
  (`COMMITS_ARE_WHOLE_WORKTREE`, `HiddenUntracked`, `changes.rs:310` and `:370`). **The card doesn't.**

### F2 — the counts are in prikk's words for the folder, not for the commit (`confirm.rs:94`)

**`modified`, `missing` and `untracked` describe the folder against the baseline.** They are `worktree-status`'s
words, and right on the Changes view, which shows exactly that. **On a confirmation they answer the wrong question:**
the reader is deciding what to record.
- *"untracked"* is a file the commit adds, and *"missing"* a file it records as deleted (measured above).
- **A declared rename is counted three times:** once as a rename, and again as one missing and one untracked path
  (`RENAMES_ALSO_COUNTED`, a sentence that exists only to explain that). prikk records one rename.
- **The counts include zeros:** *"0 missing"*.

### F3 — the card doesn't show the message (`app.rs:1812`)

**The message is asked before the preview** (`FL-05`'s order, rightly: a confirmation restates a finished intent).
The program then keeps it beside the token (`PendingCommit::Confirming { token, message }`), and the card never
shows it. A tag's card already shows its message (`message_note`), drawn through `inert` by both front ends
(`overlay.rs:1474`, `card.rs:1517`). Commit sets it to `None`.

### F4 — nothing ties the confirmed message to the recorded one (`commit.rs:532`)

**`commit_confirm_and_execute` takes the message as a parameter.** The token fixes the ref and the previewed view
(RFC 030 decision 3), but any message may be passed beside it. **The rule that a message isn't blank is the
program's** (`app.rs:1814`), while core, which would hold the message, doesn't know it.

### F5 — the front ends treat a confirmation's long list differently

**Both front ends' cards scroll, and both hold the confirm until the last row has been on screen.** But the
terminal still clips three lists to fit (seal's frozen patches, a switch's files and a merge's plan, `overlay.rs:1561`
to `:1594`), with a line saying how many it left out. The window draws all three whole (`card.rs:1454`). **An
undo's plan is drawn whole in both** (RFC 058 §4.3), because it's the card's whole content.

## Decisions

### 1. The card says what the commit records, file by file, in stikk's words

- **Core turns each entry into what the commit records,** a typed kind with four cases: **new**, **changed**,
  **deleted**, and **renamed** (from a path). The mapping is core's, from the measurement above:
  - `untracked` → new;
  - `modified` → changed (bytes, mode or both: each is recorded, and the Changes view shows prikk's detail);
  - `missing` → deleted.
- **Each front end words the kind** through its own words (`Say` in the window), with no `_` arm. Each row is
  the word, then the path. A rename reads `old → new`.
- **Labelled with the total:** *"Records 4 changes:"*. The plural is each front end's, as *"1 patch"* is
  (`CountKind`).
- **Every path is repository text,** drawn through `inert` (`C-T2a`).
- **Why not the Changes view's words:** that view describes the folder, in the words `prikk worktree-status` uses,
  and it stays as it is. A confirmation describes what confirming does, as an undo's card does (*put back*,
  *remove*, RFC 058 decision 5).

### 2. A declared rename is one row

- **A declaration prikk will author as a rename** is one `renamed` row. Its two entries aren't listed again. Its
  RFC 034 §4 sentence (*the content also changes*, *the mode also changes*) stays beside it, **on the row itself**:
  *"renamed a.txt → b.txt — its content changed too"*.
  - *Clarified 2026-12-10* (Handoff A review v1 §2.2): v1 drew the sentence in a separate group, which the window
    labels *Warning*. A content change is part of what the commit records (measured at 0.64 and 0.65: `rename-path`
    and `edit-text`), not a caution, so it belongs on its row.
  - **Where prikk doesn't report it** (below 0.44, or `null`), the row says nothing more. Silence claims nothing
    (`C-T2c′`).
- **A declaration prikk won't author as a rename** keeps prikk's notice (RFC 034 §3). Its entries are rows by
  decision 1.
- **The handoff measures each `resolution` prikk 0.64 reports, and what `commit` records for it.** If any
  disagrees with this decision, it stops and reports.

### 3. Nothing under *"Records"* is a guess

- **`unsupported`:** `CountKind`'s own doc says prikk won't take such a path. **The handoff measures it at 0.64
  first.**
  - If it isn't recorded, it's listed under its own label, ***"Not recorded:"***, with prikk's detail through
    `inert`.
  - If it is recorded, it takes the word for what is recorded.
- **A kind stikk hasn't measured** (`ChangeKind::Other`, which appears only past the validated ceiling) is listed
  under its own label: ***"stikk hasn't measured what a commit records for these:"***, with prikk's word verbatim and
  the path.
  - **It doesn't block the commit.** Whether prikk refuses is prikk's verdict (RFC 027 Q1 (b)).
- **Each label is a separate list,** never rows among the recorded ones (RFC 050 C1's rule).
- **Measured** (Handoff A §1.2): at 0.39 and later, prikk marks an `unsupported` path `Refused` and refuses the whole
  commit. stikk prevents that before any card is built, so *"Not recorded:"* is reached only from 0.28 to 0.38. It
  stays implemented and tested, because that band is supported.

### 4. The count line leaves the commit's card

- **The list's label carries the total,** so the counts would say the same thing twice, in other words.
- **`CountKind`'s five commit-only kinds go:** `Renames`, `Modified`, `Missing`, `Untracked` and `Unsupported`.
  Commit was their only user.
- **`ConfirmationSummary::rename_note` goes too:** commit is the only operation that sets it, and it exists only to
  explain the triple count. `RENAMES_ALSO_COUNTED` stays if the Changes view still uses it; the handoff names what
  it finds.
- **Whether that's Breaking against 0.23.0 is read from `cargo public-api diff`,** since `CountKind` itself is new
  in 0.24.0.

### 5. The list is drawn whole, in both front ends

- **No row is clipped.** The card scrolls. **The reading gate both front ends already share holds the confirm until
  the last row has been on screen.** A list cut short on this card would be F1 again.
- **Robust at scale:** a worktree of **10,000 changes**, for example a build folder `.prikkignore` doesn't cover,
  is measured in both front ends:
  - the time to draw the card;
  - that the end is reachable by the keys each card already offers.

  **The label's total says it first:** *"Records 10000 changes:"*.
- **Amended 2026-12-10, after Handoff A measured it.** The end was reachable, but only one row per key: 9,994
  presses and 223 s in the terminal, and 1.18 s a press in the window, about 3.3 hours for the whole walk. That
  isn't robust at scale. So:
  - **Corrected 2026-12-12, after Handoff B measured it:** the window's 1.18 s was the test harness rebuilding its
    widget tree for every press, not the window. With the tree kept, as the window keeps it, a key on the
    10,000-row card costs about 20 ms, and the first layout of the card about 0.9 s (debug build, emulator). The
    terminal's figures stand. The keys below were still the fix: row by row is about 10,000 presses in either
    front end.

  - **Page Up, Page Down, Home and End scroll every card that scrolls, in both front ends.** These are the keys
    readers already know. A page is the visible height less one row, so one row of context stays on screen.
  - **End lays the last row out in a viewport the front end has confirmed,** so the front end reports the reading
    exactly as it does after a pointer drag (`stikk_app::Reading`; RFC 069 rule 8). The gate and its rule don't
    change: only the number of presses it takes to meet them.
  - **A text field that has focus keeps Home and End** for its own text: a typed confirmation's input, and the
    commit message.
  - **End stops at the last row of text.** Moving into the card's actions stays `↓`'s, from the end, as today.
  - **The window answers each key or scroll event on a 10,000-row card within 100 ms,** in the debug build the
    at-scale measurement uses. Where the time goes is measured first. If meeting the bound needs a change in how
    the card is built, the handoff stops and reports before building it.
  - **The pointer route is measured,** not reasoned: the window's harness gains a scroll event.
  - **Why not a shorter card or a weaker gate:** a card that shows some rows and puts the rest behind a second
    view is F1 again, and a gate that asks for less than the whole list weakens rule 8 for every card.
- **F5's other three lists aren't changed here.** That difference is recorded for a later RFC.

### 6. The card shows the message

- **Core sets `message_note` to the commit's message,** so both front ends draw it as they draw a tag's: labelled
  *Message:*, under the consequence, through `inert`.
- **`message_note`'s doc** says it serves commit as well as tag.

### 7. The message is a type core owns, and the token carries it

- **A commit message type in core,** whose name is the dev team's:
  - built only from text that isn't blank after trimming;
  - **holding the trimmed text,** which is what the card shows and prikk records.
- **`commit_preview` takes one; `CommitToken` keeps it private,** beside the ref and the view.
- **`commit_confirm_and_execute` takes no message,** and records the token's.
- **The program builds one from the prompt.** On a blank message `Enter` does nothing, as today, under the prompt's
  line that says a message is required. `PendingCommit::Confirming` no longer holds one.
- **`PendingCommit::AwaitingPreview` holds nothing either** (Handoff A, F-d). The preview request carries the
  message, and the token carries it back. A copy kept in the program would be read by nothing, and would be a second
  place a message could come from.
- **Breaking:** two signatures change. RFC 011 allows it before 1.0, and the changelog names the rows from
  `cargo public-api diff`.

### 8. `FL-05` step 5 is amended

*"Confirmation shows what the commit records: every change, file by file, in stikk's words (new, changed, deleted,
renamed), apart from anything it won't record or stikk hasn't measured; the message; and the AUTHOR key id to be
used (FR-121 tier 2)."* `FR-056`'s rule is met by the list.

## What this RFC does not do

- **No selection of files.** A commit still records the whole worktree (`UD-06`, `OS-3`).
- **No change to the Changes view's words.** They're prikk's, for the folder. Whether stikk words them more plainly
  is a question for the multilingual RFC, which words every label anyway.
- **No change to the result card,** which already lists prikk's recorded operations verbatim.
- **No change to how seal, switch and merge clip in the terminal** (F5).

## Evidence plan

**One handoff, after RFC 081's Handoff A is approved:** one handoff open at a time. **Handoff B** (decision 5's
amendment) follows Handoff A's approval, with its own evidence plan.
- **Measured first, at 0.64:** decision 2's resolutions, and decision 3's `unsupported`, each with what `commit`
  records.
- **(unit, core)**
  - every mapping, a rename as one row, and both labelled lists;
  - the message type: blank, spaces only, trimmed;
  - the token's message is the one recorded;
  - **the run that fails it:** today's summary, with counts and `message_note: None`.
- **(H, window)** across the theme × size matrix: one change, many, a rename, a long message, and 10,000 changes.
  The gate over a list taller than the card.
- **(golden frames, terminal)** the same.
- **(suite, at 0.64)** a commit over an edit, a deletion, a mode change, a new file and a declared rename:
  - the card's rows match prikk's result, operation for operation;
  - **the run that fails it:** today's card.
- **`cargo public-api diff`** against 0.23.0 for every published crate, Breaking rows from the diff.

## Changelog

**For 0.24.0:** a commit's confirmation says what it records, file by file (new, changed, deleted, renamed), and
shows its message. Page Up, Page Down, Home and End scroll every card that scrolls, in both front ends.
**Breaking:** `commit_preview` takes a commit message, and `commit_confirm_and_execute` no longer
does; `CountKind` loses the kinds only a commit used (named from the diff).
