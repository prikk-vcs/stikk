# RFC 083 — The prikk 0.65.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-07,** with **Q1 answered A: after RFC 081's Handoff A is
approved** (*"Your recommendation is accepted."*; the recommendation was the architect's). Its handoff is issued
then, from 081-A's ceiling; RFC 082's follows it.
[Handoff A](../handoffs/083-prikk-0-65-rebaseline/a-the-0-65-rebaseline-handoff-v1.md), issued 2026-12-08.
**Handoff A approved 2026-12-08: RFC 083 is complete for 0.24.0,** and moves to `done/` with it. The guard is
unbanded on measured grounds: at 0.64 prikk's own seal over a closed branch exited 0 and reopened it. Over a closed
*current* branch prikk's `status` names no branch, so stikk's Orientation says *unresolved*, as prikk's own text
does; that's letter 030's question, drafted for the owner.
**Amended 2026-12-08** by the architect, from RFC 081 Handoff A's evidence: F2's Switch row was wrong. **Switch
already refuses a closed branch**, in the program (`stikk-app/src/app.rs:2141`, RFC 045 decision 6). Decision 3 now
moves that guard into core beside the new ones, and decision 6 no longer measures it.
**Amended 2026-12-07** by the architect, after prikk's letter 043
(`.git-exclude/upstream/prikk/receive/043-a-correction-to-042-extract-keeps-its-id.md`): `extract` answers a
symbolic-link `.prikk` with its own id, `not-a-repository`, at 0.64 and 0.65, and stikk reads that document without
the classifier. Decision 5 now covers that path too, so one fact gets one class.
**Proposed 2026-12-07** by the architect, after prikk 0.65.0's release (published 2026-12-07; the owner
installed it the same day) and prikk's letter 042 (`.git-exclude/upstream/prikk/receive/042-0-65-0-is-out-what-a-reader-sees.md`).
**Read** against letter 042, prikk's release notes for 0.65.0 (GitHub release), and stikk's code on `main` at
`b6004ad`.
**Checked on the binary, in a fresh scratch repository only** (prikk 0.65.0, its own `HOME`; nothing of a real
repository touched):
- **`branch close heads/side`** exits 0, ending *"…; `prikk branch reopen heads/side` opens it again"*.
  **`branch create heads/side`** then exits 1: *"precondition not met: heads/side is closed; `prikk branch reopen
  heads/side` opens it again"*.
- **With the current branch `heads/main` closed** and a file edited, **`commit -m three` and `seal --allow-no-audit`**
  each exit 1, before any write: *"precondition not met: heads/main is closed; `prikk branch reopen heads/main` opens
  it again; or, to work on another branch, run `prikk branch switch heads/<name>` …"*.
  - **`worktree-status --format json` with no `--ref`** refuses there with `refusal-v1`, id `refused`. It ends
    *"`--ref` given explicitly still works meanwhile"*.
- **A `.prikk` that is a symbolic link** to that repository: **`status --format json`** exits 1 with
  `refusal-v1`, id `refused`, message *"precondition not met: .prikk is a symbolic link (to ../repo/.prikk); prikk
  does not follow one for its repository directory: use the directory itself (run prikk where it is, or move it
  here)"*.

**Every other "to measure" below is the handoff's.**
**Tracks.**
- RFC 081, the 0.64 re-baseline, whose order and method this follows;
- RFC 063's rule, *every live statement of the range*;
- RFC 056 decision 2 (the adopt card's consequence);
- RFC 044 decision 7 (stikk doesn't close the current branch);
- RFC 047 decision 5 (stikk doesn't merge a closed branch);
- RFC 079 decision 9 (a refusal stikk can foresee is decided in core, before prikk is asked, at every version).

**Touches.**
- `stikk-prikk`: the ceiling, and one classifier clause;
- `stikk-core`: the trust sentences, three writers' guards, and Branch close's consequence;
- the front ends only to draw them;
- `stikk-real-binary`, `docs/src/guide/getting-started.md`, the documents that state the range, and `CHANGELOG.md`.

## Summary

**0.65.0's theme is *a closed branch stays closed*.**
- **Every writer onto a closed branch now refuses, before it writes.** Up to 0.64, a seal onto one reopened it
  without a word. Letter 042 says stikk *"runs no writer, so it will not see one"*. **That's prikk misreading our
  letter 028**, which said only that stikk never runs `init`. **stikk runs commit, seal, undo, merge and branch
  create.** Today it would offer each of them over a closed branch, then show prikk's refusal after the reader
  confirmed.
- **The release notes also correct a sentence stikk has said since 0.18.0.**
  - **stikk's adopt card says an adopted key *"cannot move one of your branches"*.** prikk now says that, from
    adoption on, a repository **accepts what that key signs, its seals, branch changes and closures included**. It
    also says the behaviour is unchanged, measured on 0.64.0.
  - **The sentence came from prikk's own earlier note** (RFC 016 §3, amended on prikk's reply).
  - **On a confirmation, where a reader decides whether to trust a key, it understates what they grant.** This is
    the most serious finding here.

## Findings

### F1 — stikk understates what adopting a key allows

**What stikk says:**

| Where | What it says | Shown |
|---|---|---|
| `trust.rs:487` `ADOPT_CONSEQUENCE`, the adopt card | *"Work this key sealed will verify here. It cannot move one of your branches."* | every version, since 0.18.0 |
| `glossary.rs:282`, the trust refusal's entry | *"This is object trust, not ref authority: … adopting a key never lets it move a ref"* | every version |
| `present.rs:561` `trust_gloss` | *"… object trust, not ref authority …"* | below prikk 0.45 |
| `docs/src/guide/getting-started.md:373` | *"… it never lets the key move one of your branches"* | the guide |
| `trust.rs:7`, `stikk-prikk/src/lib.rs:1252` | the same claim, in doc comments | the API docs |

**What prikk 0.65's notes say:** *"adopting a key moves no ref by itself; from then on this repository accepts what
that key signs, its seals, branch changes and closures included."* **And:** *"The behaviour is unchanged (measured on
0.64.0: a key adopted by `trust maintainer add` seals and closes branches from then on)."*
- **prikk withdrew the wording, not a behaviour:** stikk's sentence was wrong at every version.

### F2 — stikk's writers over a closed branch

**How stikk reaches one:** stikk never closes the current branch (RFC 044 decision 7), but `prikk branch close` on
the command line does. Commit, Undo and Seal act on the current branch.

| stikk's action | Today in stikk | prikk 0.65 | prikk 0.64 |
|---|---|---|---|
| Commit (and Undo, which ends in one) | offered | refuses at the write, **after the reader confirmed** | queued the work |
| Seal | offered | refuses at the write, after confirming | **published, and reopened the branch without a word** |
| Merge into, or from, a closed branch | refused by stikk (`merge.rs:566`) | refuses *into*; allows *from* | published |
| Branch create over a closed name | offered; prikk's refusal verbatim | *"… is closed; `prikk branch reopen …` opens it again"* | *"already exists"* |
| Switch to a closed branch | refused by stikk, in the program (`app.rs:2141`, RFC 045 decision 6) | not asked: stikk refuses first | not asked |
| Branch close's card | *"… and the branch is recoverable."* | prikk's result names `branch reopen` | no `reopen` exists |

**Not measured yet: what stikk shows over a closed current branch at all.** Orientation and Changes read with or
without `--ref`. At 0.65 a read with no `--ref` refuses there, as it did at 0.64.

### F3 — a `.prikk` that is a symbolic link is classed as a refusal, at both versions

- **At 0.64,** prikk said *"i/o error: Not a directory (os error 20)"*. **At 0.65,** it says *"precondition not met:
  .prikk is a symbolic link …"*.
- **No environment clause matches either** (`is_environment`, `classify.rs:158`), so both fall to the default, **a
  refusal** (`classify.rs:88`). 0.65 doesn't change the class; it gives a clause stikk can key on.

**It's a fact about where the repository is,** like *"no prikk repository at <path>"*, which stikk already counts as
environment (`classify.rs:162`).

### F4 — the rest of 0.65, which stikk doesn't meet

- **`branch reopen`** is new. stikk doesn't offer it (decision 6).
- **The trust list's text note** changed words. stikk reads the list as JSON.
- **Seals over history whose signer was removed** still succeed. Verify reports them, as at 0.64.
- **`refusal-v1`'s new id `branch-closed`** is typed but printed by no command yet. stikk reads refusals by their
  words (`ER-02`).

## Decisions

### 1. The ceiling: 0.65, and every live statement of the range

- **`VALIDATED_MAX_MINOR` from 64 to 65,** first, so the suite reports what it costs. **The suite runs at 0.65 and
  0.64.** `ceiling-0.65` comes from prikk's published Linux archive, checked against its `.sha256`.
- **Every live statement of the range moves with it** (RFC 063's rule), with the grep for `0\.64` as evidence. A
  released version's record isn't touched.

### 2. stikk says what adopting a key allows, at every version

- **The adopt card's consequence becomes:** *"From now on this repository accepts what this key signs: its seals,
  and its changes to branches, closing them included. Adopt only a key whose holder you trust with that."*
  - **The second sentence is the decision the card asks for,** said plainly: a reader can't weigh a grant the card
    doesn't name.
- **The glossary's trust entry, `trust_gloss`, the guide and both doc comments** lose *"object trust, not ref
  authority"* and *"never lets it move"*. They say what the card says, in their own form.
- **Measured before it ships, at 0.65 and 0.64:** a key adopted in a fixture seals onto a branch, and closes one.
  **If either is refused, stop and report:** the sentence would then claim more than prikk does.
- **The changelog names it as a correction:** stikk said, since 0.18.0, that an adopted key couldn't move a branch,
  and that was never true.

### 3. stikk doesn't offer a write onto a closed branch, at every version

- **Commit, Undo and Seal are unavailable over a closed current branch,** with a reason, before any token exists
  (the `Blocked` posture, `C-T4d`).
  - **Decided in core,** from the ref list's `closed` flag, which Commit's preview already reads (`commit.rs:395`).
    Seal and Undo read it the same way.
- **Branch create is unavailable over a closed branch's name,** with its own sentence.
- **At every prikk version, not only from 0.65:** below 0.65 a seal reopened the branch without a word. A branch
  the reader closed, reopened by an ordinary seal, is the confusion 0.65 removes. stikk removes it at every version
  it runs.
- **The sentences are core's, and name the ways out:**
  - **over a closed current branch:** it's closed, and stikk's own Switch goes to an open one (named as
    `commits_to_the_current_branch` names it). **At 0.65 and above, also prikk's command to reopen it,**
    `prikk branch reopen <name>`, since stikk doesn't offer it;
  - **over a closed name:** a closed branch already has this name, with the same reopen clause at 0.65 and above.
  - **Names reach the card as repository text,** never inside a consequence (`refs.rs`' rule).
- **Merge stays as it is** (RFC 047 decision 5: stikk merges open branches only).
- **Switch's guard moves into core** beside these (amended 2026-12-08). It refuses a closed branch today, from the
  list's flag, but in the program (`app.rs:2141`). Its sentence stays: *"this branch is closed; switch to an open
  one."* Every closed-branch decision is then made in one place.

### 4. Branch close's card names the way back, at 0.65 and above

- **At 0.65 and above, the consequence says** *"… every object remain; `prikk branch reopen` opens it again."* The
  name stays in the target row.
- **Below 0.65 it stays as it is.** There's no reopen command there.

### 5. A symbolic-link `.prikk` is an environment fault

- **Add the clause `.prikk is a symbolic link` to `is_environment`,** beside *"no prikk repository at"*. prikk's
  words stay whole.
- **`extract`'s own path, too** (amended after letter 043). `extract_report` (`cli_backend.rs:217`) reads a
  `refusal-v1` document without the classifier, and makes every one a refusal. **`extract` and `cat` answer
  `not-a-repository` for every repository they can't open**, at 0.64 and 0.65 alike (letter 043, measured by prikk).
  - **That id becomes an environment fault,** with prikk's message whole, so `extract` says what every other read
    says about the same folder. Every other id keeps today's path.
  - **It's reached only if `.prikk` changes while stikk is open,** since Orientation reads first. It's still one
    fact, and gets one class.
- **Tests:**
  - **(unit)** 0.65's message; and an `extract` document with `not-a-repository`, at 0.64's and 0.65's words;
  - **(suite, at 0.65, Unix only:** a symbolic link on Windows needs a privilege the runner may not have**)** what
    stikk shows when opened there;
  - **the run that fails it:** without the clause, or without the id's route, the class is `refusal`.

### 6. Measured, no change expected

**At 0.65, in the suite:**
- **what stikk shows over a closed current branch:** Orientation, Changes, History, and each of decision 3's guards;
- **Merge from a closed branch:** still refused by stikk.

**A finding is anything stikk shows that misleads,** reported for the architect, not fixed in the handoff.

### 7. What waits for the features batch

- **Reopen, as stikk's own action.** It's a gated operation (a maintainer's), with its own refusals for untrusted
  history. It needs its own RFC, and stikk names prikk's command until then.

## Q1 — The order

**0.24.0 carries this,** as the authorized scope says: a new prikk release gets its own re-baseline RFC first.
**RFC 081's Handoff A was issued today** and runs at 0.64.
- **A. After RFC 081's Handoff A is approved (recommended).** 081-A isn't changed in flight. Its 0.64 measurements
  are 0.64's record, and this handoff starts from its ceiling. Then RFC 082's handoff, if it's accepted.
- **B. Fold into RFC 081's handoff,** as a v2 going straight to 0.65. It saves one suite run, but it changes a
  handoff the dev team may have started, and one handoff would carry two releases' records.

## What this RFC does not do

- **No reopen action** (decision 7).
- **No band of 0.64's behaviour:** no user is on it, and the guards hold at every version anyway.

## Letter

**A reply to 042, drafted for the owner** (`.git-exclude/upstream/prikk/send/draft/029-stikk-runs-writers.md`). It
corrects 042 §2's reading of our 028: stikk runs commit, seal, merge and branch create, and from this RFC on it
refuses them over a closed branch itself. **No question:** 0.65's notes answered what stikk needed.

## Evidence plan

**One handoff, in Q1's order.**
- **The suite at 0.65 and 0.64,** with decisions 2 to 6's states as fixtures, and each decision's failing run.
- **(unit, core)** each guard over a closed branch, at 0.64 and 0.65 (the reopen clause's band).
- **(H, window, and golden frames)** the new adopt card, and each guard's sentence.
- **The range grep** (decision 1), every hit named.
- **`cargo public-api diff`** against 0.23.0 for every published crate. Breaking rows are named from the diff.

## Changelog

**For 0.24.0:**
- the validated ceiling is 0.65;
- **corrected: adopting a key lets its holder seal onto and close this repository's branches.** stikk said
  otherwise since 0.18.0;
- Commit, Undo, Seal and Branch create aren't offered over a closed branch.
