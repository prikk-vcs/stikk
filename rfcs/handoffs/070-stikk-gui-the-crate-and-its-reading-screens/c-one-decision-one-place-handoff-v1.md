# Handoff C — RFC 070: one decision, one place (v1)

**Companion to:** [RFC 070](../../accepted/070-stikk-gui-the-crate-and-its-reading-screens.md), amended 2026-11-29 to
four handoffs.
**Issued** 2026-11-29, with Handoff B's approval. **0.23.0 increment 2, the third of four.** D, the cards, is issued
after this one is reviewed.

> **What this is.** Handoff B's inventory (`review-request-v2.md` §2) found **22 places where a renderer decides what
> a sentence claims:**
> - ten decided in both front ends, one of which has already drifted;
> - twelve decided in one front end only;
> - and two History facts the window never draws.
>
> **This handoff puts each claim in one place, `stikk-core`, before Handoff D builds new cards on the old pattern.**
>
> **The rule this builds:** when the choice between two sentences changes **what is claimed about the repository,
> prikk or stikk,** the choice is core's. Core computes it from the view, and the view carries it as a decision type.
> **Each front end only words the decision.** Layout, colour, emphasis and a terminal's typographic limits stay the
> front end's.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-core`: the decision types, their computation, and the views that carry them;
> - `crates/stikk-tui`: the renderers of the screens listed below. A golden frame changes **only** where §3 says a
>   claim or its words change, and each one is named;
> - `crates/stikk-gui`, `crates/stikk-gui-design`;
> - `CHANGELOG.md`, and `.git-exclude/reports/070-stikk-gui/`.
>
> **Not sanctioned:**
> - `stikk-app`. **If a decision can't be carried without changing it, stop and ask;**
> - `stikk-state`, the workflows, and any writing card.

## 0. Read first

- **B's request v2 §2, whole.** Its ids (A1–A10, B1–B12, §2.3) are this handoff's ids.
- **RFC 069 rule 11:** *the same facts, in the same order, in the same words*. And rule 13: the window's words live in
  its template table.
- **RFC 032** (`renames 0` is not silence), **RFC 009 decision 3** (which warning is prikk's to decide), and
  **`ER-02`** (whose words a sentence is).

## 1. First: one survey for the suite (B's §7, lever 1)

- **The tree-based rules (2, 4, 5 and C2's key line) share one survey of the matrix,** built once per cell. Today
  each lays the same 208 cells out again.
- **Nothing measured changes:** each rule's record line reports the same counts before and after. Show both.
- **Report the suite's local time before and after,** each on unchanged code, so the two are comparable. Report CI's
  Windows job time too.

## 2. The shape of a decision

- **A decision type per claim,** in `stikk-core`, beside the view that carries it. For example
  `ChangesView::hidden_untracked` returns a value saying how many are hidden and **which caution applies** (none,
  prikk's note, or stikk's queued-work warning), not a sentence.
- **Each front end matches it exhaustively, with no `_` arm.** A new variant then fails to compile in both, which
  is the guarantee two copies never had.
- **A decision core already makes as a sentence** (`verdict()`, `not_confluent`, `SealerTrust::sentence` and the
  others B listed as out of scope) stays as it is.
- **Where both front ends word a claim, they use the same words** (rule 11). Pick the plainer of the two, and say
  which was chosen and why. For example, *"prikk 0.39 or later"* over *"prikk ≥ 0.39"*, and *"No files would
  change."* over *"0 file(s) would change"*.

## 3. The decisions

**In this order, so that what's already drifted and what carries safety lands first.**

| Order | Id | What moves into core | What changes on screen |
|---|---|---|---|
| 1 | **A1** | Orientation's signing line: the ten readiness claims, the three suffixes and their four conditions | nothing: the two copies agree. **This is the largest duplicated claim,** about whether a key can sign |
| 2 | **A6** | whether this prikk reports renames (`bands.renames_reported`) | **the window says `renames 0`** where it said nothing. **The run that fails it:** the window's old guess, on prikk ≥ 0.38 with nothing renamed |
| 3 | **B3** | the bundle's three import claims, chosen from `import_refusals` and `received_branch()` | **the window gains the two it lacked,** including *"cannot tell whether this bundle is older than work you have already received"* |
| 4 | **B8** | whether a block's patch messages show (below prikk's JSON floor, RFC 035 §4.1) | **the window draws them** below the floor |
| 5 | **§2.3** | (no decision: two fields) | **the window's History row draws `[rollback]` and "needs N attestation(s)",** as the terminal does |
| 6 | **A2** | the hidden-untracked claim, with **which** warning | the window names which warning, as the terminal does |
| 7 | **B6** | worktree clean against the list emptied by the filter | **two claims, told apart in both front ends.** The window's *"Nothing to list here."* stops standing in for a clean worktree |
| 8 | **B7** | whose words the queued-elsewhere band is (prikk's note or stikk's warning) | the window attributes it, as the terminal does (`ER-02`) |
| 9 | **B1** | *prikk reported no failed condition* | **the terminal gains it**, under a verdict with no failed condition |
| 10 | **B2** | the verdict on screen is the previous one while a re-run is in flight | **the window says so,** as the terminal does |
| 11 | **B5** | what Compare compares, by band | the window draws it |
| 12 | **B9** | whether the trust list is read-only here | the window draws it. It understates today; it would misstate once a writing card exists |
| 13 | **B10** | a mark is set on History | the window draws it, since the marked row can scroll off |
| 14 | **A3, A4, A5, A7, A8, A9, A10** | each claim as B's table names it. **A7:** the window asks core's `Compared::is_empty()`, and the inline copy goes | only the words, where §2 makes them one |
| 15 | **B4** | *commits are whole-worktree, with no staging* is a constant: it becomes core's sentence | the window draws it on Changes |

**Not moved:**
- **B11** (Patch detail's raw-fields title): the window has no toggle, so it makes no claim;
- **B12** (Merge plan's offer): a key hint for a writing card. It's re-entered when the writing cards come.

Say so in the request.

## 4. Tests

- **(unit, core)** each decision type, every variant, from a fixture that produces it.
- **(H, window)** for each variant's fixture, the window draws that variant's words. **(unit or golden, terminal)**
  the same.
- **Rule 11 over all eleven screens:** `facts_of` grows to Orientation and History. The decisions' words become facts
  in the view's order.
  - **The run that fails it:** §2.3's two fields removed from the window's History row.
- **The failing runs named in §3:** A6's old guess; B3's missing claims; B8's missing messages; and B6's old empty
  sentence on a filtered list whose worktree isn't clean.
- **The suite's matrix is unchanged in size,** and every rule still passes over it.

## 5. Real-window check (R), short

**One session,** in the nested compositor, by knotra's method, under the local-machine rule:
- History, then Changes with the untracked filter on, then Verify, then Trust;
- state asserted after every key, and every key accounted for;
- **a capture of each, read.** Say what each shows of §3's changes.

## 6. Gates

- **All of them,** the rustdoc gate included (never exempted), and `rfc_index`. **The full set once before the push.**
- **`cargo public-api diff`** against 0.22.1 for `stikk-core` and `stikk-tui`, verbatim. **Every Breaking row is
  named** for the 0.23.0 release proposal, including any the tool doesn't call one (a new variant in a public enum
  that isn't `#[non_exhaustive]`).
- **The terminal's golden frames:** list every one that changed, with the claim or words that changed it. **Any
  other change is a defect.**
- **`CHANGELOG.md`:** the terminal's visible changes (B1, and §2's unified words) and the published crates' API, in
  the house style.
- **CI green on all three runners** before you submit.

## 7. Submit

`.git-exclude/review-request/070-stikk-gui-the-crate-and-its-reading-screens-c/review-request-v1.md`:
- §1's before-and-after;
- §3's table, with each row's commit, its decision type, and both front ends' wording;
- each failing run beside its passing one;
- the changed golden frames;
- the public-API diff;
- §5's record and captures;
- **anything you found that this list missed;**
- what it cost the local machine.

**Commits pushed and CI green before you submit.** If a push is refused by your session's approval, say so, and don't
commit on top of it.
