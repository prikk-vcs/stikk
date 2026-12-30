# RFC 091 — Undo and Compare take the block a block was made from

**Status.** **Accepted by the project owner 2026-12-30** (*"Yes. Accepted."*). The decisions are the architect's
recommendations. Scheduled for 0.24.0.
[Handoff A](../handoffs/091-undo-takes-the-blocks-own-parent/a-made-from-handoff-v1.md), issued 2026-12-30, is taken
after RFC 087's Handoff A.
**Found by** prikk's letter 056 and measured for stikk's answer 036. Measured by
`.git-exclude/reports/prikk-letter-056/architect/m56.sh` (`m56.txt`) and, for the band, by this RFC's `m91.sh`
(`m91.txt`). Both are the scripts' output only.

## Summary

stikk takes **the row below a block in `prikk log`** to be the block it was made from, in two places: undo, and
History's `d` (*"this block, against the previous block in this ref's history"*). prikk's letter 056 shows the list
can leave blocks out. When it does, the row below isn't the parent, and **undo puts back more than the one block its
card names.**

prikk has printed each block's own parents, `parent_block_ids`, since 0.57 (measured). stikk reads them and asks one
question in one place: *which block was this one made from?* Undo and Compare both take that answer, never the row
below, at every prikk version.

## Findings

### F1 — Undo reverts three blocks under a card that names one

`m56.txt`, prikk 0.72.0, letter 056's case 3:
- Bob's `log` is `Z3, M, Y1, W`.
- **The row below Z3 is M, and Z3's parent is Z2.** Alice's list has `Z3, Z2, Z1, M, X, W`.
- From M to Z3, the difference is `Z1.txt`, `Z2.txt`, `Z3.txt`. From Z2 to Z3, it's `Z3.txt`.

`undo.rs:1061–1074` takes `lineage.blocks.get(at + 1)` as the parent. None of the seven guards compares it with the
block's own parents:
- guard 3 refuses a merge, and Z3 isn't one;
- guard 4 needs a row below, and there is one.

So undoing Z3 in Bob's copy plans the inverse of three blocks. The card shows Z3's message and a plan that names
three files. The module doc already says *"prikk 0.57.0 reports `parent_block_ids` itself; a later re-baseline
reads it from there"* (`undo.rs:29–31`). None did.

### F2 — Compare says *"the previous block"*, and shows three blocks' changes

`app.rs:4150–4157` compares a block with the next older row in the loaded list. Its label (`app.rs:470`) is true by
its words, but in Bob's copy *"the previous block in this ref's history"* is M, and the comparison holds Z1 and Z2
too. No reader asks for that comparison.

### F3 — The band

`m91.txt`:
- 0.55.0 prints `parent_count` and **no `parent_block_ids`**;
- 0.57.0 and 0.58.0 print both, and the one id is the row below in a list with no gap.

There's no 0.56 binary in the suite. prikk's letter 056 says 0.56. The band is set at the version measured, **57**,
so at 0.56 stikk declines where it could have answered. That's the safe direction.

### F4 — What prikk 0.73 changes (letter 057), and what this RFC leaves to its re-baseline

prikk 0.73 lists the history itself (`log-report-v2`). Its new `mainline_parent_id` is *"the state a block was made
from, for a merge too"*. `log --positions` keeps v1.

This RFC works on v1, at every version up to the ceiling. **The 0.73 re-baseline reads v2.** There, a merge's
`made_from` becomes its `mainline_parent_id`, and the re-baseline settles the rest of v2:
- `#n` and the marked pair's order, since v2 has no `update_seq` on an entry;
- `position`;
- the merged side, from `log --ref <block-id>`.

## Decisions

### 1. One question, at the seam and in core: *which block was this one made from?*

- **`stikk_prikk::BlockRow` gains `parent_block_ids`,** as a closed answer, not an `Option`:
  - `ParentsNamed::Named(Vec<String>)` at or above **`PARENT_BLOCK_IDS_FROM_MINOR = 57`**, where the key is
    **required**;
  - `ParentsNamed::NotReported` below it.

  The band decides, never the key's absence. Each id is read as an object id. **The seam checks that the list's
  length equals `parent_count`,** and fails the read naming both when it doesn't.
- **`stikk_core` gets one function, `made_from(row) -> MadeFrom`,** and nothing else answers the question:
  - `Root`: no parents;
  - `One(block_id)`: exactly one;
  - `Merge(ids)`: more than one. On v1, prikk doesn't say which side the branch was on;
  - `NotReported`: below the band.

### 2. Undo takes `made_from`

- **`One(id)`:** the parent is `id`, whether or not it's in the loaded list. The diff, the earlier bytes and the card
  all use it. The row below is no longer read.
- **`Root`:** guard 4's existing *"nothing before it"* sentence. **Guard 4's other half,** the row missing below
  because of the limit, goes: the parent is known by its id.
- **`Merge`:** guard 3, as today. Its doc says *"`log` names only one of them"* (`undo.rs:138`). It names both, so the
  doc says what's true: prikk's v1 list doesn't say which side the branch was on.
- **`NotReported`:** a new guard, in guard 3's place in the order, with stikk's sentence. The version is built from
  the constant, never written:

  > *"prikk before 0.57 doesn't say which block this one was made from, so stikk can't undo it."*

- `undo.rs`'s module doc says the parent is `made_from`'s, and why: letter 056 and F1.

### 3. Compare (`d`) takes `made_from`

- **`One(id)`:** this block against `id`. `CompareSource::PreviousInHistory` becomes **`MadeFrom`**, and its label
  becomes:

  > *"this block, against the block it was made from"*

  It no longer needs the parent in the loaded list, so the banner *"the previous block is not in the loaded history
  — nothing to compare this block with"* (`app.rs:4172`) goes.
- **`Root`:**

  > *"This is the first block on this branch, so there is nothing before it to compare with."*

  It's undo's guard 4 sentence, with *"to compare with"* in place of *"to go back to"*.

- **`Merge`:** nothing is compared, and the banner says:

  > *"This merge joins two blocks, and this prikk doesn't say which one this branch was on, so there's no one block
  > to compare it with. Mark a block to compare it with this one."*
- **`NotReported`:**

  > *"prikk before 0.57 doesn't say which block this one was made from, so there's nothing to compare it with."*

  The version is built from the constant, as undo's is.
- **The marked pair is unchanged.**

### 4. What a reader sees

| case | undo | `d` |
| --- | --- | --- |
| no gap, ordinary block | unchanged | unchanged comparison, new label |
| Bob's Z3 (a gap below) | **Z3 alone**, from Z2 | Z2 → Z3 |
| a merge | refused, as today | declined, with the sentence |
| the root | refused, as today | the root sentence |
| prikk below 0.57 | refused, with the band's sentence | declined, with it |

## What this RFC does not do

- **No `log-report-v2`.** That's the 0.73 re-baseline's.
- **No *merged side* view.** It needs `log --ref <block-id>`, which arrives in 0.73.
- **No change to the marked pair's order** (`update_seq`). v2 removes that field, and the 0.73 re-baseline decides.
- **No change to `bundle.rs`'s *"older than received"* guard.** It reads the received ref's list to word a refusal
  that prikk's own preview makes anyway (`import_refusals`).

## Evidence plan

- **The suite, at the 0.72 ceiling, on letter 056's case 3,** built as `m56.sh` builds it: two scratch identities,
  an `--adopt` exchange, a merge, then Z1 to Z3 in one delivery.
  - Undo's preview of Z3 in Bob's copy: parent Z2, plan `Z3.txt` alone.
  - `d` on Z3: Z2 → Z3, with the new label.
  - **The run that fails it:** the parent taken from the row below plans `Z1.txt`, `Z2.txt`, `Z3.txt`.
- **Below the band,** with the suite's `ceiling-0.55`: undo declines with the band's sentence, and so does `d`.
- **Unit tests:**
  - `made_from` over its four answers;
  - the seam refuses `parent_block_ids` absent at or above the band, a non-id entry, and a length that disagrees
    with `parent_count`, each naming what it found.
- **Both front ends** draw the new label and sentences: TUI goldens and the window's catalog.
- **`cargo public-api diff`:** `BlockRow`'s new field and `CompareSource`'s rename are breaking. The rows are stated
  from the diff.

## Changelog

- 2026-12-30: drafted after letters 056 and 057, and accepted by the owner the same day. At acceptance, the `d`
  sentences for the root and below the band were written out in full.
