# RFC 084 — The prikk 0.66.0 and 0.67.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-13,** with **Q1 answered A: stikk adopts a key under one id**
(*"Yes. Accepted."*; the recommendation was the architect's). The owner approved sending letter 032 with it.
[Handoff A](../handoffs/084-prikk-0-67-rebaseline/a-the-0-67-rebaseline-handoff-v1.md), issued 2026-12-13.
**Handoff A approved 2026-12-14 (v2): RFC 084 is complete for 0.24.0,** and moves to `done/` with it. Decision 5 is
built as amended. Both of its sentences were measured at 0.66 and 0.67 before they shipped: what the removed id
signed fails the verdict, and a block sealed afterwards under the surviving id counts.
**Amended 2026-12-14** by the architect, from Handoff A v1's evidence
(`.git-exclude/reports/084-prikk-0-67-rebaseline/`, the suite's `section 5 RECORD` at 0.66 and 0.67):
- **F4 was wrong as written, and decision 5's second half with it.** A signature names the id it was made under, so
  removing an id stops what was signed under it, even while the same key stays trusted under another id. My own
  measurement removed an id that had signed nothing, and I read its `verify` exit 0 as the key staying trusted. F4,
  decision 5 and the changelog now say what is true: **the key stays trusted under its other id and can go on
  signing there; what was signed under the removed id stops counting.** Letter 032, sent 2026-12-13, reported F4 to
  prikk; the correction, 033, was sent 2026-12-14.
- **F2:** `tag create --target` refuses at 0.66 too. The `note:` line reaches the reader on the refusal path, because
  stikk keeps stderr there; only the success path drops it.
- **Decision 7:** a set-aside row shows prikk's sentence, which already names the record, the key and the branch.
**Proposed 2026-12-13** by the architect, after prikk 0.66.0 (released 2026-12-10, letter 046) and 0.67.0
(released 2026-12-12, letter 048; the owner installed it the same day). One RFC covers both: neither re-baseline had
started when 0.67.0 came out.
**Read** against:
- letters 044 to 048 (`.git-exclude/upstream/prikk/receive/`);
- prikk's `CHANGELOG.md` for 0.66.0 and 0.67.0, at the `0.67.0` tag of the read-only clone;
- prikk's source at that tag, where a finding names a file;
- stikk's code on `main` at `bf71f58`.

**Checked on the binary**, prikk 0.67.0 only, in a scratch repository with its own `HOME`. The script and its record are
in `.git-exclude/reports/084-prikk-0-67-rebaseline/architect/`.
- **One key adopted under a second id:** `trust maintainer add` exits 0, and the list then holds both ids.
  - Removing one of the two prints *"everything it signed stops verifying"*. **`verify` then exits 0.** (Amended: the
    removed id had signed nothing; the block was sealed under the id that stayed. See the status.)
- **Ids prikk refuses** (`maintainer-key-id-malformed`): `a.b`, `café`, `CON`, and a 129-byte id.
- **An id shaped like a fingerprint** that isn't the key's own is refused as `maintainer-key-id-not-the-keys`.
- **`heads/main` closed and current:**
  - `status --format json` says `"current_branch": "heads/main"`;
  - `branch list --all --format json` marks its row `"closed": true, "current": true`;
  - a bare `diff --format json` exits 0.
- **`trust maintainer remove --plan-only` on a key that sealed history** prints what it stops verifying, by kind. It
  names the branches *"writers will then refuse to build on"*. It has no `--format json`.
- **A `.prikk` that is a regular file:** `status --format json` exits 1 with `refusal-v1`, id `refused`: *"precondition
  not met: .prikk is not a directory (it is a regular file); …"*.

**Every 0.66.0 behaviour below comes from letter 046 or the changelog,** not from a run of mine. The handoff measures
both versions.
**Tracks.**
- RFC 083, the 0.65 re-baseline, whose order and method this follows;
- RFC 063's rule, *every live statement of the range*;
- RFC 056 (adopting and removing a key);
- RFC 076 F2 (Verify shows what prikk reports as information);
- RFC 079 decision 9 (a refusal stikk can foresee is decided in core, before prikk is asked, at every version).

**Touches.**
- `stikk-model`: the current branch, closed;
- `stikk-prikk`: the ceiling, the orientation read, the verify reader, one classifier clause;
- `stikk-core`: the adopt and remove previews, the key-id check, and the closed current branch's sentence;
- the front ends, to draw them;
- `stikk-real-binary`, the documents that state the range, and `CHANGELOG.md`.

## Summary

**Two themes: *a closed current branch is a branch*, and *nothing is built on history the repository no longer
trusts*.** Neither breaks stikk. Reading what stikk does at both versions found six places where it says less than
prikk does, or something untrue:

- **A key removed under one of its two ids is still trusted, and can still sign. stikk's card says prikk will no
  longer accept its signatures** (F4, amended). This is the most serious finding.
- **A removal now stops writers too,** and the card mentions only Verify (F3).
- **The adopt card lets through ids prikk refuses,** and calls one of them *"allowed"* (F5).
- **Verify drops what prikk now sets aside** (F6).
- **Orientation names a closed current branch without saying it's closed** (F1).
- **A `.prikk` that is a file is classed as a refusal** (F7).

## Findings

### F1 — Orientation names a closed current branch without saying it's closed

- **From 0.66,** `current_branch` names a closed current branch, where it was `null` (letter 044). stikk reads it as an
  ordinary branch (`CurrentBranch::Branch`). Orientation then draws *"heads/main — prikk's current branch"*, and the
  status bar draws it the same way.
- **The writers are still safe.** RFC 083's guards read the list's `closed` flag. Commit, Seal and Undo answer with
  *"heads/main is closed, and stikk writes nothing onto a closed branch …"*. At 0.65, Undo said *"prikk doesn't say
  which branch that is"*; it now reaches that sentence.
- **But the reader learns the branch is closed only by trying to write,** and the screen that says where they are
  never says it.
- **At 0.67 the reads work too.** stikk always passes `--ref`, and the bare `diff` that Changes runs exits 0 (measured).
  At 0.66 that `diff` refuses with prikk's sentence.

### F2 — Writers refuse history the repository no longer trusts

- **From 0.66,** `seal`, `merge`, `branch create --from` and `tag create --target` refuse, before writing, when a
  record behind what they build on is signed by a key that no longer counts. (Amended: this RFC first said `tag create`
  joined at 0.67. Handoff A measured it refusing at 0.66.)
- **All four are stikk actions.** Each is offered, confirmed, and then refused with prikk's sentence. Nothing is
  written.
- **The `note:` line prikk prints on a write that judges the whole history never reaches the reader.** It goes to
  stderr, and `CliBackend::run` keeps only stdout on exit 0 (`cli_backend.rs:186`). Seal's own notes are read from
  stdout (`parse.rs:769`).

### F3 — The remove card doesn't say what a removal stops

- **The card says:**
  - *"prikk will no longer accept this key's signatures in this repository"* (`REMOVE_CONSEQUENCE`, `trust.rs:513`);
  - *"If this key sealed blocks in this repository, Verify will fail them …"* (`REMOVE_MAY_FAIL_VERIFY`, `:538`).
- **From 0.66, writers refuse to build on what the key signed** (F2), so removing a key that sealed `heads/main` stops
  every seal, merge, branch and tag from it.
- **prikk's own plan already says so.** `trust maintainer remove --plan-only` (from 0.61) counts what stops verifying
  and names the branches writers will refuse to build on. It also names `retire` as the way that keeps what the key
  signed. stikk doesn't run it.

### F4 — One key, two ids: a removal stikk says stops a key that it doesn't stop (amended 2026-12-14)

- **prikk accepts a public key it already trusts under another id** (measured at 0.67; prikk's notes to 048 say 0.66
  too). stikk's adopt preview checks the **id** against the list (`trust.rs:908`), but not the **key**.
- **Removing either id leaves the key trusted under the other.** A signature names the id it was made under, so
  what was signed under the removed id stops verifying (Handoff A measured `verify` exiting 1 over it, at 0.66 and
  0.67). **What the key signs under the other id still counts.**
- **What a reader is told:**
  - before: stikk's *"prikk will no longer accept this key's signatures"*. **That is untrue here:** prikk goes on
    accepting them under the other id;
  - after: prikk's *"everything it signed stops verifying"*. That is true of the removed id. It doesn't say the key
    is still trusted.
- **A reader who removed a key because they no longer trust its holder** is left believing the key is gone. That's the
  confusion this project exists to prevent, and here it touches security.
- **Such a repository can come from prikk's command line, or from stikk itself today.**

### F5 — The adopt card lets through ids prikk refuses

- **stikk refuses only an empty id, whitespace and control characters** (`check_key_id`, `trust.rs:652`). **prikk
  accepts only:**
  - ASCII letters, digits, `-` and `_`;
  - at most 128 bytes;
  - and not a Windows device name (`CON`, `PRN`, `AUX`, `NUL`, `COM1`…).

  The rule is `Signature::key_id_problem` and `validate_maintainer_key_id_storage_safety`. I read the character rule in
  the source at 0.28, 0.45, 0.56, 0.65 and 0.67, and the device names at 0.54, 0.56, 0.60 and 0.67 (stikk adopts
  from 0.54).
- **From 0.61, prikk also refuses an id shaped like a fingerprint** (`ed25519-` and 16 hex digits) **that isn't the
  key's own.** stikk's notice for an id other than the default says *"That is allowed"* (`not_the_default_id`).
- **Every such id is refused after the typed confirmation,** with prikk's sentence.

### F6 — Verify drops what prikk now sets aside

- **From 0.66,** a record only closed branches reach, signed by a key that doesn't count, leaves
  `publication_trust_issues[]`. It goes to a new, always-present `closed_branch_set_aside[]`, and `verify` exits 0.
- **stikk reads the first list and not the second** (`parse_json.rs:490`), so its Verify shows a sound verdict with
  nothing said. **That is RFC 076 F2's shape exactly** (*"a sound verdict over unverified history, shown without it"*),
  which stikk fixed for `received_unadopted[]`.

### F7 — A `.prikk` that is a regular file is classed as a refusal

- **0.66 words it:** *"precondition not met: .prikk is not a directory (it is a regular file); prikk keeps a repository
  in a directory named .prikk: …"*. Below 0.66 it was *"i/o error: Not a directory (os error 20)"*.
- **No environment clause matches either,** so both are refusals (`is_environment`, `classify.rs:158`). It's the same
  fact as a symbolic-link `.prikk` (RFC 083 decision 5): where the repository is.

### F8 — The rest, which stikk meets without a change

- **0.67's import refusal `signature-created-at-not-zero`** (`bundle preview`, `bundle import`). prikk prints the
  document on stdout and its sentence on stderr. stikk prefers stderr (`classify.rs:93`), so the reader gets prikk's
  sentence as a refusal, before anything is written.
- **0.67 reads a closed current branch without `--ref`.** stikk passes `--ref` everywhere except Changes' bare `diff`
  (F1).
- **A second merge into one branch succeeds at 0.67** where 0.66 refused it as malformed evidence.
- **Four refusals get their own id.** stikk keys on the trust-add conflict ids only, and reads every other refusal by its
  words.
- **The false *"the trust chain is damaged"*** while a trust change runs is fixed in 0.67. stikk shows it at 0.62 to
  0.66, as prikk printed it. No band: nobody is on those versions.
- **Seal's *"note: audit plugins remain later PRs"* is gone.** stikk collected it as a note, and now there's one note
  fewer.
- **`trust maintainer remove` reads the history** (2.4 s at 10,000 blocks).
- **stikk runs neither `--adopt` import nor `doctor`.**

## Decisions

### 1. The ceiling: 0.67, and every live statement of the range

- **`VALIDATED_MAX_MINOR` from 65 to 67,** first, so the suite reports what it costs.
- **The suite runs at 0.67 and 0.66,** with the floor as always. `ceiling-0.66` and `ceiling-0.67` come from prikk's
  published Linux archives, each checked against its `.sha256`.
- **Every live statement of the range moves with it** (RFC 063's rule), with the grep for `0\.65` as evidence. A
  released version's record isn't touched.

### 2. A closed current branch is said to be closed, where the branch is named

- **`stikk_model::CurrentBranch` gains `Closed(RefName)`.** The other variants keep their meanings.
- **The seam reports it** from the same row prikk designed for it (letter 044). At prikk 0.66 and above, when `status`
  names a branch, `orientation` also reads `branch list --all --format json` and takes that branch's `closed`. Below
  0.66, prikk reports a closed current branch as `null`, which stays `Unresolved`.
  - **One read more per orientation.** The handoff measures what it costs.
- **Every match on `CurrentBranch` lists its arms** (no `_`), so each place that reads the current branch is made to
  decide what *closed* means there. That includes `undo::not_on_this_branch`, the carried item.
- **What the reader sees:**
  - Orientation's branch row names the branch. Below it goes core's sentence: the one Commit, Seal and Undo already
    give (`refs::no_write_onto_a_closed_branch`), naming stikk's Switch and prikk's `branch reopen`.
  - The status bar says *closed* beside the name.
  - One sentence, in one place.
- **RFC 083's guards keep reading the list's flag:** they act on the focused ref, which needn't be the current branch.
  The suite shows the two answers agree.

### 3. A write over untrusted history is left to prikk's refusal

- **stikk doesn't foresee it.** prikk decides it by judging the whole history behind the write, and keeps a cache of
  that judgement. stikk doing the same would be a second trust decision, and trust is the one decision stikk must not
  own. `verify` isn't the same question either: what only closed branches reach, it sets aside.
- **The reader gets prikk's sentence whole, after the confirmation,** and nothing is written. That is measured for seal,
  merge, branch create and tag create, at 0.66 and 0.67. The queue stays as it was.
- **The success-path `note:` line is measured as never shown.**

### 4. The remove card says what the removal stops, in prikk's words

- **At prikk 0.61 and above, the remove preview runs `trust maintainer remove --plan-only`** and shows its lines
  verbatim, as an aside under the card's consequence. That's what stops verifying, and from 0.66 which branches
  writers will refuse to build on, with prikk's way out, `retire`.
  - **It replaces `REMOVE_MAY_FAIL_VERIFY` there.** Below 0.61 that sentence stays.
- **The consequence names writers at 0.66 and above:** *"prikk will no longer accept this key's signatures here, and
  will refuse to build on history it signed."*
- **If the plan is refused, the card shows prikk's words and offers no Confirm.** A removal prikk can't plan is one stikk
  can't describe.
- **Cost:** a preview read with no lock. prikk gives `remove` itself as 2.4 s at 10,000 blocks, and the plan reads the
  same history. The handoff measures it at the fixture's size, and names it if it's over a second.

### 5. One key has one id in stikk (Q1)

- **Adopting a key this repository already trusts under another id is unavailable.** The card names that id: *"This
  repository already trusts this key, as <id>. stikk adopts a key under one id: under two, removing one would leave it
  trusted under the other."* That is Q1's option A.
- **The remove card, for an id whose key is also trusted under another id** (amended 2026-12-14):
  - **the consequence is about the id,** not the key: *"prikk will no longer accept what was signed under this id
    here"*, with decision 4's clause at 0.66 and above: *", and will refuse to build on history signed under it."*
  - **a notice names the other id:** *"This key is also trusted here as <other id>, and stays trusted: what it signs
    under <other id> still counts."* prikk's plan (decision 4) counts what stops verifying, as for any removal.
- **The result screen puts the notice's sentence above prikk's lines,** decided from the list re-read after the
  write. prikk's lines stay whole (`ER-02`), and they are true of the removed id.
- **What the notice states is measured first:** after the removal, a seal made with the key under the other id
  verifies.
- **At every version:** the list stikk already reads holds both keys.

### 6. The ids stikk accepts are the ids prikk accepts

- **`check_key_id` takes prikk's rule:**
  - ASCII letters, digits, `-` and `_`;
  - at most 128 bytes;
  - not a Windows device name.

  The words are stikk's. The prompt stays open, as it does today.
- **At 0.61 and above, an id shaped like a fingerprint that isn't this key's own is unavailable.** The sentence names
  the key's own id (`default_key_id`).
  - The *"That is allowed"* notice is shown only for an id prikk allows.
- **The rule is a copy of prikk's, so each half is tested against prikk:** the suite adopts each refused shape through
  prikk directly, at 0.67 and 0.66, and expects the refusal stikk's check predicts. A prikk that loosens the rule fails
  that test, and stikk follows.

### 7. Verify shows what prikk sets aside

- **At 0.66 and above,** stikk reads `closed_branch_set_aside[]` as required (the band decides, never absence). Below,
  it's empty.
- **Each item is drawn as information,** as `received_unadopted[]` is: **prikk's sentence**, which names the record,
  the key that signed it and the closed branch that reaches it (amended 2026-12-14: the first text drew those three
  again beside it, so a 64-character id appeared twice). It goes under a heading that says what the list is: records
  only closed branches reach, signed by a key that doesn't count here. **The verdict is prikk's, unchanged.**

### 8. A `.prikk` that is not a directory is an environment fault

- **Add `.prikk is not a directory` to `is_environment`,** beside the symbolic-link clause. prikk's words stay whole.
- **`extract`'s path already routes `not-a-repository` to the environment** (RFC 083 decision 5). It's measured with a
  regular file too.
- **Tests:**
  - **(unit)** 0.66's message;
  - **(suite, at 0.67 and 0.66)** what stikk shows when opened there;
  - **the run that fails it:** without the clause, the class is `refusal`.

### 9. Measured, no change expected

At 0.67 and 0.66, in the suite:
- **a closed current branch read:** Orientation, Changes (including the bare `diff`), History and the trust list;
- **a second merge into one branch,** through stikk's Merge;
- **the import refusal `signature-created-at-not-zero`,** for preview and import, from a bundle whose signature carries
  `created_at` 7.
  - **If the fixture can't be built without writing prikk's envelope format by hand, stop and report:** stikk must not
    carry a second encoder of prikk's objects. The unit test on prikk's captured words then stands alone, and the
    report says so.

**A finding is anything stikk shows that misleads,** reported for the architect, not fixed in the handoff.

## Q1 — A key already trusted under another id

prikk accepts it. Its notes to 048 call that a roadmap candidate, not a change.

- **A. stikk doesn't offer it (recommended).** One key has one id in stikk, and the remove card covers a repository
  that already holds two. If a holder really does sign under a new id, prikk's command line does it, and stikk then
  reads what it made.
- **B. stikk offers it, with the warning as a notice.** It follows prikk exactly, but leaves a reader to weigh a trap
  they have no reason to know about.

## What this RFC does not do

- **No retire action.** prikk's plan names `retire`, and stikk shows prikk's words. Retiring is a gated operation with
  its own refusals, and it needs its own RFC, as reopen does (RFC 083 decision 7).
- **No band of 0.62 to 0.66's false *"damaged"* read:** no user is on those versions.

## Letter

**A short letter, approved by the owner with this RFC and sent 2026-12-13**
(`.git-exclude/upstream/prikk/send/032-stikk-runs-verify-and-one-key-two-ids.md`). **Amended 2026-12-14:** its second
item was F4's error. The correction was sent 2026-12-14 (`.git-exclude/upstream/prikk/send/033-a-correction-to-032.md`).
The first item stands.
- **stikk does run `verify`.** Our 024 lists what we read from `verify-report-v1`. The notes to 046 and 048 cite our 019
  (*"we never run `verify`"*), which 024 superseded. Changes to `verify` reach us.
- ~~**`remove`'s result line over a key adopted under a second id says what doesn't happen.**~~ Wrong: the line is
  true of the removed id (F4, amended). Letter 033 says so.

**No question.** No answer is due.

## Evidence plan

**One handoff, after this RFC is accepted.** Nothing else is open.
- **The suite at 0.67 and 0.66,** with decisions 2 to 9's states as fixtures, and each decision's failing run.
- **(unit, core)** each new guard and sentence, with its band.
- **(H, window, and golden frames)** a closed current branch on Orientation and in the status bar, the remove card with
  prikk's plan, the two-ids cards, the key-id sentences, and Verify's set-aside list.
- **The range grep** (decision 1), every hit named.
- **The time of one orientation read and of the remove preview,** before and after.
- **`cargo public-api diff` against 0.23.0** for every published crate. Breaking rows are named from the diff:
  `CurrentBranch::Closed` is one.

## Changelog

**For 0.24.0:**
- the validated ceiling is 0.67;
- **fixed: removing one of two ids a key is trusted under no longer claims to stop the key.** stikk now says what
  stops (what was signed under that id), that the key stays trusted under the other, and won't adopt a key under a
  second id;
- **the remove card says what a removal stops,** in prikk's words, including the branches prikk will refuse to build on;
- **the adopt card accepts only ids prikk accepts,** and says so before you confirm;
- **Orientation says when the branch you're on is closed;**
- **Verify shows the records prikk sets aside** because only closed branches reach them;
- a `.prikk` that is a file is reported as a problem with where the repository is.
