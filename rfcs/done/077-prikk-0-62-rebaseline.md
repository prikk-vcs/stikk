# RFC 077 — The prikk 0.62.0 re-baseline

**Status.** **Done: implemented, ships in 0.23.0** (moved 2026-12-03, at the release prep's review). **Accepted by the project owner 2026-12-02,** with **Q1 answered: yes** (*"Yes."*): RFC 077 belongs in
0.23.0. [Handoff A](../handoffs/077-prikk-0-62-rebaseline/a-the-0-62-rebaseline-handoff-v1.md).
**Handoff A approved 2026-12-03: RFC 077 is complete for 0.23.0,** and moves to `done/` with it. Two findings were
fixed in it. **F-A:** a failed verdict now carries `publication_trust_issues[]` in prikk's words. **F-B:** a format
the prikk in use doesn't read is said so, with no claim about the repository either way.
**Amended 2026-12-02** by the architect, from Handoff A's reading of prikk's page: decision 2 said `defect` was a
closed set without reading the page. It's open, and stikk carries it without matching on it.
**Proposed 2026-12-02** by the architect, after prikk's letter 039 (*0.61.0 and 0.62.0 are out*).
**Read** against prikk's published release notes for 0.61.0 and 0.62.0 (GitHub releases), letter 039, and stikk's
readers in `stikk-prikk` on `main` at `77651f6`.
**Checked on the binary, a fresh repository only** (prikk 0.62.0, installed by the owner 2026-12-02; isolated `HOME`):
- `init --format json` gives `{"schema_version": "init-v1", "format": 9}`, and `format show` agrees;
- `trust-list-v1` carries `trust_tip`, `chain` and `for_a_statement`, with `keys` empty;
- `verify-report-v1` carries `temp_files` (`stale` and `unjudgeable`, both empty) and
  `warning_counts.stale_temp_files`, `unjudgeable_temp_files` and `object_temp_files` (all 0).

**Every other "to measure" below is Handoff A's,** including `defect`'s set of values, which needs a key with one.
**Tracks.**
- RFC 076, the 0.60 re-baseline, whose order and method this follows;
- prikk RFC 172 (the trust chain), the row in `ROADMAP.md`'s table of prikk designs;
- RFC 070 Handoff C's rule, *one decision, one place*.

**Touches.**
- `crates/stikk-prikk`: the ceiling, the trust-list reader and the verify reader;
- `crates/stikk-core`: the Trust screen's and Verify's claims;
- `crates/stikk-tui` and `crates/stikk-gui`: drawing them;
- `crates/stikk-real-binary` and the suite's binaries;
- `CHANGELOG.md`, `ROADMAP.md`.

## Summary

**0.61.0 makes the trust list a chain, and a new repository format 9. 0.62.0 lets `init` choose the format.** No
field stikk reads was removed or renamed. **Two things stikk shows would mislead at 0.62 without this RFC:**
1. **A trusted key prikk marks as defective is shown as plainly trusted.** `trust-list-v1` gains `keys[].defect` and
   `defect_message`. prikk sets them on a key that an earlier prikk adopted under an id that isn't the key's own:
   0.61 now refuses that adoption, and marks the old ones. stikk's reader takes `key_id` and `public_key` only
   (`parse_json.rs:1893`), so the Trust screen lists such a key beside the sound ones, with nothing said.
2. **Verify says sound over files prikk warns about.** `verify-report-v1` gains `temp_files.stale[]` and
   `unjudgeable[]`: the temporary files an interrupted write left. prikk prints a `warning:` line for each. stikk
   shows the sound verdict alone. **This is RFC 076's F2 again, smaller:** debris, not integrity, but prikk says it
   and stikk doesn't.

**And one thing stikk must keep doing right:** three new blocking verify findings (`PRIKK-TRUST-CHAIN-BROKEN`,
`-TRANSITION-INVALID` and `-SIGNED-AFTER-RETIREMENT`) fail the verdict. A broken chain also makes every reader of
the adopted set refuse. stikk reads failed conditions and refusals generically, so it should show both. **To
measure.**

**And one more, and every new user meets it:** stikk 0.23.0 validated only to 0.60 would tell everyone who installs
prikk today that their prikk isn't validated.

## Findings

### F1 — what 0.61 and 0.62 change in what stikk reads (from the release notes and stikk's readers)

| prikk change | What stikk reads | Effect on stikk |
|---|---|---|
| `trust-list-v1`: `keys[].defect` and `defect_message` (0.61) | `key_id`, `public_key` | **a defective key shown as trusted** (Summary 1) |
| `trust-list-v1`: `trust_tip`, `chain[]` and `for_a_statement` (format 9) | none | new facts. **To measure:** whether a retired key stays in `keys[]` (stikk can't retire one, but a repository can hold one) |
| `verify-report-v1`: `temp_files`, `warning_counts.stale_temp_files` and `unjudgeable_temp_files`; `object_temp_files` stays at 0 | none of them | **sound alone over prikk's warnings** (Summary 2) |
| verify: three blocking trust findings in `publication_trust_issues[]` | `verdict.ok`, `failed_conditions` | **to measure:** a broken chain shows as a failure in prikk's words |
| a broken chain: every reader and writer of the adopted set refuses | the Trust screen's list; `trust maintainer add` and `remove` | **to measure:** shown as prikk's refusal, never as an empty list |
| `trust maintainer add`: `maintainer-key-id-not-the-keys`, `maintainer-public-key-unusable` | `KeyIdConflict::parse` knows two other ids; the rest take the refusal path | **to measure:** shown verbatim (RFC 076 decision 8) |
| `trust maintainer remove` of the last key: `precondition not met` (it was `integrity error`) | stderr, through `classify` | **to measure, at 0.60 and 0.62:** what stikk said at 0.60 may have read as a damaged repository |
| a new repository is format 9; 0.60 and earlier refuse it at open (`unsupported format version: 9`) | `classify`'s *binary too old* arm (`classify.rs:110-125`) | **to measure:** a 0.60 prikk on a format-9 repository is told its prikk is too old |
| bundles from a format-9 repository declare format 8 | the bundle readers | none expected |
| `log --after`: `refused` → `point-not-found` | stikk doesn't run `log --after` | none |
| `format show` (`format-show-v1`), `init --repository-format` (`init-v1`); `trust maintainer retire` and `rotate`, `trust statement`, `apply`, `export` and `import`; `doctor --remove-stale-temps` | none | new facts and commands (decision 6) |

## Decisions

### 1. The ceiling: 0.62

`VALIDATED_MAX_MINOR` goes from 60 to 62, first, so the suite reports what it costs. **The suite runs at 0.62 and
0.60.** 0.61 isn't a suite binary: nothing it does that matters to stikk is missing from 0.62. `ceiling-0.62` comes
from prikk's published release, checked against its `.sha256`, never built locally.

### 2. A defective key is said to be one

- **At 0.61 and above, the trust-list reader takes `defect` and `defect_message`.**
  - Both are always present.
  - **A missing field is an environment error,** as for the other required fields.
- **Core decides the claim:** a key with a defect is shown with prikk's `defect_message` **verbatim** under the prose
  rule, beside the key. **The key isn't hidden:** prikk still trusts it, and hiding it would be a second untruth.
  - **`defect`'s value is carried as prikk's string and never matched on** (amended 2026-12-02). prikk's JSON page
    calls it **open** (*"open: id-looks-derived-but-is-not-the-keys, public-key-cannot-verify"*), so a closed
    parse would turn a later prikk's defect into an error instead of showing it. **The closed claim is core's**
    (sound, or defective with prikk's sentence), matched with no `_` arm.
  - **Both front ends draw it.**
- **Below 0.61 nothing changes:** the fields don't exist.

### 3. Verify says what else prikk warned about

- **At 0.61 and above, stikk reads `temp_files.stale[]` and `unjudgeable[]`.**
- **Core decides the claim,** as in RFC 076 decision 3:
  - a sound verdict is shown with the count of each kind and prikk's words for each item;
  - prikk's way out is named as words (`prikk doctor --remove-stale-temps`, planned first). **stikk offers no action:**
    removing files in `.prikk/` isn't stikk's to do.
- **B1's sentence stays true** (*no failed condition*), and is never shown alone over such warnings.
- **`warning_counts.object_temp_files` isn't read.** It's always 0 now.

### 4. The trust chain's failures: measured, no change expected

- **A broken chain:** Verify shows a failure in prikk's words, and the Trust screen shows prikk's refusal, never an
  empty list.
- **A retired key** (made with prikk's own `retire` in a fixture): **the Trust screen says what prikk says about it.**
  If `keys[]` still lists a retired key as adopted, that's a finding for this RFC, fixed here.
- **A key signed after its retirement:** Verify fails, in prikk's words.

### 5. Refusals and formats: measured, no change expected

- The two new `trust maintainer add` ids, shown verbatim.
- **Removing the last key, at 0.60 and 0.62:** say what stikk shows at each. **If 0.60's reads as a damaged
  repository, it's a finding,** fixed here.
- **A format-9 repository under prikk 0.60:** stikk says the prikk is too old, never that the repository is
  damaged.
- **The whole suite at 0.62 runs on format-9 repositories,** since `init` makes them. That's the measurement that
  stikk's own commits, merges and bundles work there.

### 6. What waits for the features batch

The trust chain, the trust tip, statements, `retire` and `rotate`, `export` and `import`, `format show`, and
`init --repository-format` are **new facts and commands**, not changes to what stikk already says. They join the
features batch after 0.23.0. `ROADMAP.md`'s RFC 172 row says what 0.61 built and what this RFC adopted.

## Open question (answered)

**Answered by the owner 2026-12-02: yes.** The recommendation was the architect's.

**Q1 — Does RFC 077 belong in 0.23.0?**
- **Yes (recommended):**
  - Everyone who installs prikk today gets 0.62. A stikk 0.23.0 validated to 0.60 tells each of them their prikk
    isn't validated, and its Trust screen can show a defective key as plainly trusted.
  - Decisions 2 and 3 are two small readers and one claim each in core. The rest is measurement.
  - 0.23.0 hasn't been cut. The cost is one handoff, measured mostly on the suite.
- **No:** 0.23.0 ships at 0.60, and RFC 077 starts the next release.

## What this RFC does not do

- **No new screen,** and no new fact beyond a key's defect and prikk's temporary-file warnings.
- **No change below 0.61,** apart from shared code paths.
- **No reply letter.** 0.23.0's release letter says what stikk read.

## Evidence plan

**Handoff A, on acceptance.**
- **The suite at 0.62 and 0.60,** with one fixture per new state:
  - a key adopted with a defect (made by prikk 0.60, then read at 0.62);
  - a stale temporary file;
  - a broken chain;
  - a retired key;
  - a block signed after retirement;
  - removing the last key;
  - a format-9 repository opened by 0.60.
- **Both front ends drawing decisions 2 and 3,** each with the run that fails it: today's Trust screen and Verify at
  0.62, saying less than prikk does.
- **The local-machine rule** governs every local step.

## Changelog

**For 0.23.0:**
- the validated ceiling is 0.62;
- the Trust screen says when prikk marks a trusted key as defective, in prikk's words;
- Verify shows the temporary files prikk warns about.
