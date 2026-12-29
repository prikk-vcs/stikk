# RFC 090 — The prikk 0.72.0 re-baseline

**Status.** **Accepted by the project owner 2026-12-29** (*"Yes. Accepted."*). The decisions are the architect's
recommendations. Scheduled for 0.24.0.
[Handoff A](../handoffs/090-prikk-0-72-rebaseline/a-the-0-72-rebaseline-handoff-v1.md), issued 2026-12-29, is taken
after RFC 087 Handoff A's diagnosis and fix ruling (its review v2), and before the rest of that handoff.
**Handoff A v2 was approved 2026-12-30** (`2208dfa..751f4ed`); the real-binary suite ran it on Linux, macOS and
Windows (run `52544964250`).
**Proposed and accepted 2026-12-29** by the architect, after prikk 0.72.0 (released 2026-12-29, letter 055). It was
written and accepted as a draft, while the shared `main` held RFC 087 Handoff A's unpushed commits, and committed once
`main` was free.
**Corrected at acceptance, 2026-12-29,** after the owner asked for a check against the philosophy: decision 2's gate
and sentence, and decision 3's place, heading and per-patch sentences. Each is marked where it stands.

**Measured by** `.git-exclude/reports/090-prikk-0-72-rebaseline/architect/m72.sh`. Its record, `m72.txt`, is the
script's output only. The published 0.71.0 binary is the suite's (`ceiling-0.71`); 0.72.0 is `~/.cargo/bin/prikk`.

## Summary

At format 10, which every new repository still gets, nothing stikk reads changes shape. One verdict changes: a
tracked file replaced by a folder no longer fails `verify`.

**Format 12 is where 0.72 reaches stikk.** It's an explicit, one-way upgrade that brings retired author keys, and
stikk is wrong there in two places today:
- **it offers a commit that prikk will refuse,** because prikk still calls a retired author key `usable`;
- **it seals a retired key's work without saying so,** because stikk reads no patch's author at all.

This RFC raises the ceiling to 0.72 and fixes both.

## Findings

### F1 — At format 10, two documents gain a key, and stikk reads neither

Key paths, 0.71 against 0.72, on repositories each binary made (both format 10), `m72.txt` M1:

| document | change |
| --- | --- |
| `status`, `log`, `verify`, `diff`, `trust maintainer list`, `worktree-status` | identical |
| `show` (a block, a patch) | `+ .patches[].acceptance_note`, `null` |
| `key status` | `+ .roles[].retired`: `false` for the author, `null` for the maintainer |

stikk reads no `acceptance_note` (it isn't read anywhere in `parse_json.rs`), and `key status`'s parser reads
named fields only (`parse_json.rs:959–980`), so an added key passes it. Letter 055 says the same.

### F2 — A tracked file replaced by a folder no longer fails `verify`

`m72.txt` M2: `k.txt` removed and a folder made in its place.

| | `verify` | `worktree-status` for `k.txt` |
| --- | --- | --- |
| 0.71 | exit 1, `ok false`, `stage-failure` | `modified`, *"tracked path is not a regular file"*, `refused` |
| 0.72 | exit 0, `ok true`, no condition | the same |

stikk draws both answers as prikk gives them. Its Verify says *"prikk reports this repository sound"*, and its changes
list still shows the path, with prikk's refusal. Nothing was damaged, and that's what both now say. **0.71's
`stage-failure` is of a repository with work still queued**, as M2's was: with everything sealed, 0.71 called it sound
too (found by Handoff A's leg, `278c913`). **No stikk test asserts the old verdict** (no hit for `stage-failure` or
*"not a regular file"* in the suite). Nothing to change; the suite records the new verdict at 0.72, and the old one
below.

### F3 — Format 12: a retired author key is `usable`, and commit refuses it

`m72.txt` M3, at 0.72, after `format upgrade --to 12` and `trust author retire` of the repository's own author key:

```
key status role author retired = true  usable = true  reason = null
commit with the retired key: exit 1
stderr: error: author key ed25519-… was retired in this repository, so commit will not sign with it; to use a
  new key: move …/author.seed and …/author.key-id out of that folder, then run `prikk key generate --out …`.
  Nothing was written
```

stikk decides it can author from `usable` (`RoleDetail`, `stikk-prikk/src/lib.rs:2424`; the capability half is
`stikk_model::Readiness`). So stikk says the author key is ready, offers Commit, and prikk refuses it after
Confirm. **A user is offered an action stikk could have known would be refused.** prikk's message is right, but it
arrives after a confirmation that should never have been asked for.

### F4 — Format 12: a retired key's queued work is sealed, and stikk says nothing about it

Same repository: the patch queued **before** the retire now reads `author.outcome = "retired"` in `status` and in
`show`. `seal` takes it, exit 0. prikk refuses nothing, by design: *"the person who seals decides"* (letter 055).

**stikk reads no `author` object from any report** (RFC 086 F9 recorded it; `parse_json.rs` has no `author` read).
So stikk's seal confirmation card lists that patch, in its frozen list (`frozen_patches`, `seal.rs`), exactly as it lists the user's own sound work. The person who seals
isn't told the one thing prikk says they decide on. Letter 055 asks *"Please do not show it as sound"*. stikk shows
no verdict at all, but a confirmation card that lists work without one is read as *"this is your work"*. And the case
behind it is a **lost or stolen machine**.

The same gap holds for prikk's other words for an author that isn't `sound`: `unverifiable`, `invalid` and
`unreadable` (prikk's `PatchAuthorOutcome`, `prikk-store-0.72.0/src/author/author_key_index.rs:992–996`). They've been
in `status` since 0.60 (prikk's source: *"0.60.0 J-3d … always written, N"*), and stikk has never shown them.
ROADMAP's *Later* item, *"the three-valued author-signature outcome rendered precisely"*, is that gap, and `FR-035`
says those states are kept distinct and *"never … shown as a pass/green state"*. 0.72 makes it a safety question.

### F5 — What else in 0.72 doesn't reach stikk

- **prikk 0.71 on a format-12 repository** answers `unsupported-repository-format`, *"unsupported format version:
  12"* (M3). stikk already classifies that by the clause (`classify.rs`) and says `PRIKK_TOO_OLD`.
- **`sync unaccept` and `acceptance_note` `taken-back` / `not-known`:** stikk runs no `sync` and reads no
  `acceptance_note`.
- **`commit` has no `--format json`** (M3: *"unknown commit argument: --format"*), so the refusal is text. stikk
  already shows a write's refusal as prikk's text, under prikk's label.
- **`log` after the seal** carries no author field (M3), so a sealed block's view is unchanged.

## Decisions

### 1. The ceiling is 0.72

`VALIDATED_MAX_MINOR` 71 → 72. Every live statement of the range moves to 0.72.0, found by grep over the **whole**
tree, not only `README.md` and `docs/src/` (RFC 089 Handoff A found two outside that). No released version's record is
touched.

### 2. A retired author key can't author, and stikk says so before anything is spawned

- **`key status`'s `roles[].retired` is read from 0.72,** by a band constant (`AUTHOR_RETIRED_FROM_MINOR = 72`). At and
  above it the field is required: a report without it is an environment error. Below it, it isn't looked for.
- **Closed values:** for the author, `true` or `false`; for the maintainer, `null`. Anything else is an environment
  error that names it, escaped.
- **Every write that signs with the author key is withheld while that key is retired,** whatever `usable` says.
  That's each write whose `SigningRequirement` is `Author` (`confirm.rs:853`, and the backend's own check at
  `cli_backend.rs:1008`). **The gate reads the author role itself, not `Capability`.** `Capability`'s ladder lets a
  maintainer author (`capability.rs:165`), and in F3's measured case both keys are usable. So folding the retired key
  into the ladder alone would still offer Commit. *(Corrected at acceptance: the draft said "folds into `Readiness`",
  which is that gap.)* The failing run is a repository where both keys are usable and the author key is retired:
  Commit must not be offered.
- **stikk's sentence,** where it says today that the author key can't be used:
  > Your author key `<key id>` was retired in this repository, so prikk won't sign a commit with it. prikk makes a new
  > one, outside stikk: `prikk key status` says how.

  *(Corrected at acceptance: the draft said only "outside stikk", which leaves a reader with nowhere to go.)*
  `prikk key status`'s text names the steps for a retired key; measured at 0.72, it prints *"retired: yes, in this
  repository … to use a new key: move … then run `prikk key generate --out …`"*. The id is drawn under the identifier
  rule. stikk names no seed path and runs no key command: it manages no key material (`ASM-3`, `DM-N1`).
- **The maintainer's `retired` stays unread** beyond its closed check. Retiring a maintainer key is a trust record that
  stikk already reads through `trust maintainer list`.

### 3. The seal's confirmation card names the work prikk doesn't call sound

- **Read `queue.patches[].author.outcome`** from `status`, from 0.60 by a band constant
  (`PATCH_AUTHOR_FROM_MINOR = 60`). At and above it `author` is required, and may be `null`.
- **Closed set:** `sound`, `unverifiable`, `invalid`, `unreadable`, `retired`. A word outside it is an environment
  error that names it, so stikk never guesses that an unknown word is fine.
- **The seal's confirmation card, before its frozen list of patches,** in stikk's voice, only when there's at least
  one. *(Corrected at acceptance: the draft said "seal consent card". In stikk that's `Overlay::SealConsent`, the
  no-audit acknowledgement, which lists nothing; the list is on the confirmation card before it.)*
  > prikk doesn't call the author's signature sound on `<n>` change(s) here. It seals them anyway; you decide.

  *(Corrected at acceptance: the draft's "`<n>` of these changes aren't" read wrong at one.)*

  Then, for each such patch, its message, and **prikk's word under prikk's label**, with stikk's sentence for it:

  | prikk's word | stikk says | prikk's own definition (`author_key_index.rs:974–983`) |
  | --- | --- | --- |
  | `retired` | It verifies, but the key that signed it was retired in this repository. | *"The signature verifies, and the key was retired here"* |
  | `invalid` | It doesn't verify against the key recorded here for its id, or two keys are recorded for that id. | *"A key is recorded and the signature does not verify against it, or two different keys are recorded for the id"* |
  | `unverifiable` | No key is recorded here for its id, so prikk can't check it. | *"No key is recorded for the id"* |
  | `unreadable` | prikk couldn't read the keys recorded here, so it didn't check it. | *"The recorded keys cannot be read; the signature was not checked"* |
  | `null` | It names no author key. | `author` is `null`: the patch names none |

  *(Corrected at acceptance against prikk's definitions. The draft said "a lost or stolen machine" for `retired`,
  which is prikk's reason for the command and not a fact about any one key. A retire's `--reason` is the user's own,
  and `status` doesn't carry it. The draft's `invalid`, `unverifiable` and `unreadable` sentences were vaguer than
  prikk's.)*
- **An unknown word fails the status read, not only the card.** The seal's count and list come from the one queue
  read (RFC 028 decision 4), and that read already refuses an `authoring` value it doesn't know (`parse_json.rs:1216`).
  The same rule applies here: inside the validated range the set is measured, and above it stikk already says its
  shapes are unchecked.

- **It refuses nothing,** because prikk refuses nothing. The card's reading gate and its confirmation are unchanged.
- **Both front ends draw it,** and the words are core's, held equal by a test, as RFC 089 did.

### 4. The suite meets format 12

Three new legs, each at the 0.72 ceiling and below the band:
- **a retired author key:** `key status` says `retired true`, and stikk offers no Commit and gives decision 2's
  sentence. At 0.71 the repository is refused at open, and the leg records it;
- **a retired key's queued patch:** the seal's confirmation card names it with `retired`. The seal still goes through when
  confirmed;
- **F2's folder:** `verify`'s verdict is recorded at both ceilings, not asserted beyond prikk's own answer.

Each decision gets a run that fails it.

## What this costs a caller

- **Breaking:** whatever field a decision adds to a public struct, read from `cargo public-api diff` (never from
  this list).
- **`Readiness`** gains the retired case; its call sites are compiled, not guessed.

## Order

**Handoff A after RFC 087 Handoff A's diagnosis step** (that handoff's review v1 §2), which is small, and **before
the rest of RFC 087 Handoff A**, which waits on the decision that follows it.

## Not decided here

- **The Queue view** (its list of queued commits) shows no author outcome. The seal's confirmation card is where the
  person decides. The rest of the *Later* item stays later.
- **`sync`, `unaccept` and `acceptance_note`:** stikk runs none of them.
