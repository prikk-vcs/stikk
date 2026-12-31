# Roadmap

How stikk gets from the current foundation to a usable history browser and workbench for prikk. This
is a direction, not a dated schedule: increments ship when they are correct and tested, and the order
can change as prikk evolves. Requirement and design ids (e.g. `FR-050`, `TU-01`, `UD-03`) refer to the
design set in [`docs/src/reference`](docs/src/reference/).

Guiding rules that do not change across the roadmap:

- **stikk owns no repository authority and no secrets** — every increment preserves this.
- **Preview-first, and *where prikk refuses, stikk explains*** — read and explanation surfaces come
  before, and stay ahead of, mutation surfaces.
- **One operation layer, two frontends** — the TUI is built first; the GUI reaches parity through the
  same operations, never a parallel implementation.
- **Design before implementation** — each milestone below is gated on its design items already
  existing in the reference set; new decisions are recorded as RFCs first.

## Shipped (0.1.0 foundation · 0.2.0 read surface, corrected)

The security-critical layers, built and tested under the project gates:

- The workspace and lint discipline; `stikk-model` kernel; the `stikk-prikk` seam (CLI backend with
  the EPIPE guard, version gate, scripted backend, presence-only key reader); `stikk-state`
  (config, discovery, the repository-internal write refusal); the `stikk-core` `orient` operation;
  and the launcher (`--version`, `config check/path`, one-shot orientation).
- The two security invariants are enforced by test. 57 tests pass; clippy is clean under `-D
  warnings`.

## Shipped — the interactive read surface (0.2.0)

_Increments 1–5 shipped in 0.1.0; 5b corrected them in 0.2.0. Kept in sequence because each records why
its scope is what it is._

The goal: a running TUI you can browse a repository with. Nothing here needs a mutation.

1. **Pick the TUI toolkit** — ✅ decided: **`ratatui` + `crossterm`** (RFC 001, accepted 2026-09-01;
   GUI toolkit spun out to a future RFC). It gates everything interactive.
2. **The TUI shell and Orientation view** (`TU-01/02/03`, `FR-002`) — ✅ shipped (`stikk-tui`): the
   header/status-bar/overlay layout, the view stack, global keys, and the live Orientation. `stikk
   <repo>` opens the TUI on a terminal; piped/CI keeps the one-shot print. Built per the
   [handoff](rfcs/handoffs/001-frontend-toolkit-selection/tui-shell-and-orientation-handoff-v1.md).
3. **History** (`FR-010…017`) with the unsealed queue tier + **Block detail** (`FR-031/032` at block
   granularity) — ✅ **3a shipped** (RFC 006): the seam grew `history`/`block_state`/`refs`, the
   operation layer gained `history_view`/`block_detail`/`list_refs`, and the TUI gained the view
   stack, the History and Block-detail views, and a ref picker — the first heavy use of the
   inert-text primitive and the overlay layer. `cargo run -p stikk-tui --example history_demo` drives
   all of it against a scripted backend. Built per the
   [handoff](rfcs/handoffs/006-history-and-inspection-seam/history-view-handoff-v1.md).
   - **3b — Patch detail** (`FR-030`), patch-id enumeration, and diff-aware search (`FR-013`) are
     **split out, blocked on UD-09**: prikk exposes no per-patch content and no `show`/`diff`, only
     block-level `log`. stikk shows block lineage + a block's state file list now, and names the gap
     where a user would open a patch — never a faked diff. UD-09 (a `log --format json` + a
     patch-content surface) is filed upstream, mirroring UD-01…08.
4. **Refusal explanation overlay + the witness/finding glossary** (`FR-110/111/112`) and the **command
   palette** (`FR-125`) — ✅ **shipped** (RFC 007): one class→presentation mapping in `stikk-core`
   (ER-03, `present()`), a version-gated seam classifier for prikk's 0/1 exit (UD-05, degrading an
   unknown message to a verbatim refusal), the TU-08 refusal overlay (verbatim + gloss + stikk-authored
   next-steps + glossary links), the glossary asset (DM-09, terminology seeded in full / witness+finding
   codes as their sources land), the in-memory session refusal history (DM-06), and the palette's
   operation registry (TU-07, capability-gated with visible-but-disabled reasons). `cargo run -p
   stikk-tui --example explanation_demo` drives all of it. Built per the
   [handoff](rfcs/handoffs/007-explanation-and-discovery-surface/explanation-surface-handoff-v1.md).
5. **Changes** — worktree-vs-baseline (`FR-034`) — ✅ **shipped** (RFC 008); **Compare (`FR-033`)
   deferred**. A check of the live binary found `worktree-status` **fixed as of prikk 0.28** (UD-03 was
   a 0.27.x defect), so Changes uses it directly (version-gated; below 0.28 it explains rather than runs
   the broken command). It is path-level (modified/missing/untracked/unsupported) with the UD-08
   untracked filter and the UD-06/UD-09 honesty notes; a dirty tree's non-zero exit is treated as a
   normal status, not a refusal (UD-05). `cargo run -p stikk-tui --example changes_demo` drives it.
   **Compare has no honest command** (no `diff`/`compare`/`show`; `checkout` is ref-tip-only; plan
   output carries no per-file content), so a partial Compare would mislabel differing files as identical
   (T-T4) — split out with a concrete future route (materialize two ref tips to temp dirs). Built per
   the [handoff](rfcs/handoffs/008-worktree-changes-and-the-compare-ceiling/changes-view-handoff-v1.md).
5b. **Correction — prikk 0.30 re-baseline and parser fidelity** (RFC 009) — ✅ **shipped in 0.2.0.**
   Running shipped stikk against the real binary found that **Orientation fails on any repository with
   queued patches** (prikk reports `queued patches: N targeting <ref>`; stikk's parser refused it), that
   two other parsers accept shapes prikk never emits, and that stikk **drops prikk's own warning** that
   paths shown "untracked" may be committed-but-unsealed work on another ref — the `T-T4` picture the
   project exists to prevent. Root cause in each case: a golden fixture that was *written* rather than
   *captured*. Targeted at a **0.1.1** patch release. Built per the
   [handoff](rfcs/handoffs/009-prikk-0-30-rebaseline-and-parser-fidelity/parser-fidelity-handoff-v1.md).

---

## Shipped — responsive & correct (0.3.0, breaking)

Two increments, in a load-bearing order: RFC 010 reshapes the seam trait, so anything landing after it
would otherwise be re-touched. Recorded in
[RFC 012](rfcs/done/012-post-0-2-0-correctness-sweep.md).

1. ✅ **[RFC 010](rfcs/done/010-off-thread-seam-and-ui-responsiveness.md) — the off-thread seam.**
   Shipped to `main` 2026-09-04. `NFR-P01` was a **Must** and was **unmet**: every seam call blocked
   the render loop, and `OrientationState::Loading` was a state no user could observe. Gives the trait
   its `Send + Sync` bound, a cached handshake, per-view load states with stale-response discarding,
   and the background-operation surfaces. `NFR-P02` (true cancellation) is deliberately deferred to
   `FR-100`, where it can be measured.
2. ✅ **[RFC 012](rfcs/done/012-post-0-2-0-correctness-sweep.md) — the correctness sweep.** Shipped to
   `main` 2026-09-05. Read-only
   must lock out recovery (`FR-121` over `AC-04`); version skew must stop pointing users at their
   signing keys; per-platform config/state paths on the platforms we already ship binaries for;
   `RefName` adopted so ref names are validated and not merely rendered inert; a gloss for prikk
   0.31's forward-incompatible schema error; and the `tag list` read that completes `FR-014`.

**Then 0.3.0 is cut.** RFC 003 moves to 0.4.0, where its consumers actually live — see the
release-boundary note in RFC 012.

## Shipped — the working cycle (0.4.0)

_Re-sequenced 2026-09-04: session persistence no longer precedes this. It was placed first when stikk
could not open a real repository; now that it can, being able to commit matters more than resuming a
view — and after RFC 003 it is also cheaper to build._

**[RFC 003](rfcs/done/003-repository-change-token.md) — the change token — opens this release**,
because `OPL-02`'s preview↔execute binding is built on it: a preview computed under one change token
must refuse to execute if the repository moved underneath it. *(Moved here from 0.3.0 on 2026-09-05: it
delivers nothing user-visible alone, and 0.4.0 breaks the seam trait anyway for the mutating methods.
**Its fingerprint half was split off and deferred at acceptance** — prikk deliberately has no
repository identity and states that as a security property, deriving one would mean walking the entire
log, and `INV-5`'s re-resolution already carries the protection it was meant to add.)*

✅ Shipped to `main` 2026-09-05.

**Then the preview + tiered-confirmation machinery**
([RFC 013](rfcs/done/013-preview-and-confirmation-machinery.md), `FR-120`/`FR-121`, `OPL-01…05`) —
not an afterthought inside the commit flow: it is what every mutation below is gated on, and the first
thing to consume the change token. Preview-first becomes **structural** — `execute` takes a token only
a preview can produce — rather than a rule reviewers must remember.

> Drafting it already found that **`FR-052` is not satisfiable as written**: the seal ceremony is
> required to show "exactly which patches will seal", and prikk exposes the queued *count* and target
> ref, never the patch ids. The requirement will be amended to what is honest, and the enumeration
> surface is filed as an upstream ask — found before the seal ceremony was built against it, which is
> why the machinery precedes the mutations it gates. **`FR-052` and `FL-06` were amended 2026-09-05** to
> require what is knowable: how many patches, which ref, which resulting block, and that the ceremony
> says it cannot enumerate.

✅ Shipped to `main` 2026-09-05.

**Then commit** ([RFC 014](rfcs/done/014-commit-the-first-mutation.md), `FR-050`/`FL-05`) — ✅ shipped
to `main` 2026-09-06. **The first operation stikk performs that writes.** Two prikk refusals it
*prevents* rather than classifies (a cross-ref commit, and a clean worktree — both verified, both
failing closed upstream), the message step before the confirmation per `FL-05`'s own order, prikk's
result and both `note:` lines transported verbatim, and the `capability_gate`/palette unification
RFC 013 deferred with a deadline of exactly this increment.

**The prikk 0.32 re-baseline** ([RFC 015](rfcs/done/015-prikk-0-32-rebaseline.md)) — ✅ shipped to
`main` 2026-09-06. Not a chore; `UD-01` is retiring, and drafting it found more: **`prikk log` now prints a line per patch
carrying its id and message**, so RFC 006's founding finding — that `log` has no per-patch detail and
no patch ids — has stopped being true, and stikk is silently discarding both. `UD-09` therefore
**narrows** rather than retires: patch *ids* are now enumerable, patch *content* still is not, so
Patch detail stays deferred. Verifying it also turned up a version-honesty defect that had
survived a release *inside the feature built for version honesty*: both renderings of the
"validated through N" notice carried a literal that RFC 012 left behind when it raised the ceiling, and
the tests asserted the same stale number. Both now read one shared source, guarded by tests that assert
against a sentinel rather than the answer.

**Then the seal ceremony** ([RFC 016](rfcs/done/016-the-seal-ceremony.md), `FR-052` as amended) — ✅
shipped to `main` 2026-09-06. **0.4.0 is content-complete on its landing.**

> **Queue review (`FR-051`) is not a separate increment**, and checking rather than assuming is why.
> Its core clause — *"list queued patches with full patch detail"* — is **not satisfiable**: prikk
> reports the active WAL only as `queued patches: N targeting <ref>` and exposes no queued-patch ids
> (verified at 0.32.0). RFC 015's `log` enumeration covers **sealed** patches only, never the WAL. Its
> knowable half is already delivered, distributed rather than in a dedicated view — depth and target
> ref in Orientation, the "not yet history" tier in History, prikk's threshold warning in the commit
> preview — so `FR-051` was **amended 2026-09-06** and the Queue view waits for an upstream
> enumeration surface rather than shipping a view that lists nothing.

Drafting the seal RFC then found a **shipped defect unrelated to seal**: stikk's `[MNT ✓]` badge means
"key material is present", but sealing also requires the maintainer key to be **adopted in the
repository's trust policy** — and prikk offers `trust maintainer add`/`remove` with **no `list`**, so
stikk cannot check it. The badge has been claiming a capability stikk cannot verify. RFC 016 stops the
over-claim; `FR-103`'s "adopted maintainer keys list" is the third requirement now amended against
prikk's real surface. Upstream RFC 123 landed
**commit-message storage** in prikk 0.32, which falsifies the dependency stikk has carried since
0.1.0 and makes one line of stikk's pre-commit copy false for anyone on that release. Separately,
upstream **RFC 132 — prompted by a report we sent them, and landed within a day** — reclassifies both of RFC 014's refusal messages to `precondition not met:`; that is unreleased
as of the `0.32.0` tag, so the two changes reach users at different times. Neither breaks stikk today,
because the classifier matches what the messages *mean* rather than what they *say*, and commit
results transport whatever notes prikk actually printed. The re-baseline validates 0.32, retires
`UD-01`, and corrects the copy.

`FR-051` (queue review) did **not** become a fourth mutation: its core clause was amended (above) to
what prikk can actually report, and that knowable half is already delivered, distributed rather than in
a dedicated view — a Queue view waits on upstream queued-patch enumeration.

**The prikk 0.33 re-baseline & classifier provenance** ([RFC 017](rfcs/done/017-prikk-0-33-rebaseline-and-classifier-provenance.md))
— ✅ shipped to `main` 2026-09-06. Re-grounds five classifier arms that matched text prikk had never
actually emitted, at any version, on live-captured output instead; corrects the commit path's
full-queue precondition, previously misclassified as a lock conflict when the queue was simply full;
and raises the validated ceiling to **0.33.0**.

Also carried into 0.4.0's release prep, both found during review rather than planned: **23 rustdoc
warnings** — several were public docs linking to private items, which render as dead references in the
published API docs, grown from 19 while nothing gated them — fixed, and a **rustdoc lint gate added to
CI**, which prikk's own CI has and stikk's previously did not.

**0.4.0 shipped.** What it does not have, named rather than left implicit: a Trust & Keys view, the
AUTHOR/MAINTAINER key-id display module (deferred out of RFC 014 into RFC 016 and carried past it;
built in 0.6.0), a Queue view, Compare, Patch detail, and verify/branches/merge — see "Later".

## Shipped — stikk is checked (0.5.0)

A **real-binary integration suite** drives stikk against actual prikk binaries at both ends of the
supported range, asserting what the repository became rather than what stikk parsed
([RFC 019](rfcs/done/019-the-real-binary-integration-suite.md)); a **supply-chain gate** runs advisories
and licences over the dependency tree ([RFC 020](rfcs/done/020-msrv-1-88-consistency-and-a-supply-chain-gate.md));
the validated prikk range moved **0.33 → 0.38** ([RFC 021](rfcs/done/021-prikk-0-38-rebaseline.md)); and
a fabricated worktree entry was fixed.

## Shipped — stikk says what it knows (0.6.0, breaking)

- **Signing readiness is read from prikk**, not inferred from the environment: `prikk key status` at
  prikk ≥ 0.41, *unknown and said to be* at 0.40, presence at ≤ 0.39
  ([RFC 026](rfcs/done/026-readiness-after-the-key-directory.md)). The validated range was then **0.28
  through 0.41**, and `log`/`branch`/`tag` are read as JSON at ≥ 0.39.
- **Confirmations name the key that will sign**, and say whether it is bound, unbound, or unchecked;
  prikk's published example keys are flagged (`C-S2`, implemented)
  ([RFC 023](rfcs/done/023-what-stikk-has-and-does-not-show.md), RFC 026).
- **Overlays size themselves by measurement** and say when they are clipped; seal's confirm affordance
  is on screen for the first time ([RFC 024](rfcs/done/024-overlay-sizing-and-the-fix-that-did-not-travel.md)).
- **The real-binary suite drives all eleven `Prikk` seam methods**
  ([RFC 022](rfcs/done/022-widening-the-real-binary-suite.md), and `readiness` in 0.6.0's prep).

## Shipped — stikk shows what a change will do (0.7.0, breaking)

- **prikk's own commit verdict, shown and enforced**: commit is unavailable, with prikk's reasons, when prikk
  says it would refuse, and the unsupported paths stikk had counted and never listed since 0.1.0 are listed
  ([RFC 027](rfcs/done/027-what-commit-would-refuse.md)).
- **The Queue view** (`Q`) lists each queued patch, with its message on prikk ≥ 0.42; History's tier says whose
  queue it is; and the seal confirmation names the patches it freezes
  ([RFC 028](rfcs/done/028-the-queue-view.md)).
- **The prikk 0.42 re-baseline**: the validated range is **0.28 through 0.42**, and stikk opens on prikk's
  current branch, names prikk's default beside its focus when they differ, names both refs on a confirmation,
  and falls back to the ref picker when `heads/main` is not published
  ([RFC 029](rfcs/done/029-prikk-0-42-rebaseline-and-the-current-branch.md)).
- **A confirmed commit authors the worktree its preview showed**: the worktree is re-read immediately before
  `prikk commit`, prikk's rename declarations included; prikk's current branch joins the change token; and a
  stale confirmation says whether the repository or the worktree changed
  ([RFC 030](rfcs/done/030-a-confirmed-commit-authors-the-worktree-it-previewed.md)).

## Shipped — stikk stops describing a repository it has stopped watching (0.8.0, breaking)

- **stikk notices a change made outside it**: a silent change-token check when the terminal regains focus and every
  five seconds while idle — never in `⟳ n`, never in the Operations list, and never sent while stikk's own work is
  running, so its own commit is never mistaken for one. A detected change refreshes what is on screen, says
  *"repository changed outside stikk — refreshed"*, and makes an open confirmation stale at once; `r` now refreshes
  Changes and the tip's Block detail too, and every refresh re-reads the ref its own screen shows
  ([RFC 031](rfcs/done/031-seeing-a-change-made-outside-stikk.md)).
- **What a commit will author**: a `prikk mv` whose two halves prikk lists is annotated on both rows as one declared
  rename and counted `renames N` at prikk ≥ 0.38, on the Changes view and commit's confirmation; a declaration prikk
  will not author as a rename is named and never counted, with the measured way out where one exists; **a ref with no
  published history is named as one**, with words chosen from prikk's queue for that ref; and **stikk promises no
  outcome while prikk reports the commit would be refused**
  ([RFC 032](rfcs/done/032-what-a-commit-will-author.md)).

## Shipped — stikk shows what each patch changed (0.9.0, breaking)

- **Patch detail** (`FR-030`), unbuilt since 0.1.0: one patch's operations, each under prikk's own kind word with
  prikk's own fields — a text edit's spans **as spans**, a create's content and mode, a delete's preimage, a binary
  replacement's two blobs and sizes, a permission change's two modes, and a rename's two paths with the key that
  asserted it — opened from Block detail, which now lists every block's patches, or from the Queue, which gained a
  selection; `v` shows prikk's own fields. **Content is byte-faithful**: quoted, one row per source line, with
  everything that does not show as itself escaped from one table, so a whitespace-only edit is visible and a
  bidirectional override cannot reorder a row. In a block of several patches a node-addressed path is labelled *as
  at the end of this block*, because prikk resolves it there
  ([RFC 035](rfcs/done/035-patch-detail.md)).
- **The prikk 0.46 re-baseline, and the repair the published line needed**: a ref with no published history reads
  again on prikk 0.45 and 0.46 — stikk re-runs without `--ref` and accepts the answer only when it names the ref
  asked for; a declaration's fate is **prikk's own `resolution`** at prikk ≥ 0.44, one prikk would refuse makes
  commit unavailable, a checkout that stopped part-way is shown, and prikk's no-repository and too-old-binary
  answers are environment errors
  ([RFC 034](rfcs/done/034-prikk-0-46-rebaseline.md)).
- **The validated prikk range is `>= 0.28`, through `0.51.0`** (was `0.46.0` on `main`, `0.42.0` published), raised
  first and alone each time; the real-binary suite drives 42 cases at 0.28.0 and 0.51.0 on Linux, macOS and Windows.

## Shipped — stikk works with today's prikk, in prikk's own words (0.23.0, breaking)

**For a user: stikk is checked against the prikk anybody installing today gets (0.62), and where prikk says more
than it used to, stikk shows it in prikk's own words** — on Verify, the Trust screen, Merge plan and Bundle. The
*"window too small"* notice is now a stop. **Underneath, the desktop app is built and tested on Linux, macOS and
Windows, and is not published.**

- **The desktop app's design rules** ([RFC 069](rfcs/done/069-the-desktop-apps-design-rules.md)), for older and
  visually impaired users: roles and the system font, contrast floors, label fit, 44 px targets and one zoom, the
  keyboard model, the sheet, the reading report, one set of facts and words, isolates and templates. **Each rule has
  its own test**, which is what keeps a later language — right-to-left among them — cheap.
- **The desktop app's crate and its reading screens** ([RFC 070](rfcs/done/070-stikk-gui-the-crate-and-its-reading-screens.md)):
  `stikk-gui`, with Orientation, History, the other reading screens, zoom, the action list, the command palette,
  help, the glossary and the read-only cards. **22 decisions moved into `stikk-core`**, so both front ends say the
  same thing about a repository rather than two things. **In progress, not shipped:** the crate is
  `publish = false`, and the app is published once it draws every screen and card the terminal does — a desktop app
  that lists an action it cannot do would confuse the users it is for.
- **Checks follow their causes** ([RFC 072](rfcs/done/072-checks-follow-their-causes.md)): the supply-chain check
  runs whenever the dependencies change, as well as before every release; **the licence rule is written down** —
  permissive or MPL-2.0, never GPL or LGPL alone; and the release's three shared steps (the installer fill, the
  archive packaging, the version read) are written once, as a script the release and its tests share.
- **Nothing acts behind the terminal's *"window too small"* notice**
  ([RFC 073](rfcs/done/073-nothing-acts-behind-the-too-small-notice.md)): below 60 × 15 only `q` and Ctrl-C act —
  only Ctrl-C inside a text field, where `q` is a letter — and the notice says which applies. Before, every key
  still acted on screens nobody could see, and a commit message typed there could be lost.
- **The prikk 0.59 re-baseline** ([RFC 074](rfcs/done/074-prikk-0-59-rebaseline.md)): the ceiling to 0.59, prikk's
  own refusals read first in every reader, and the switch prikk refuses over a branch's queued work — where stikk
  offers to seal that work first, for the branch prikk named.
- **The prikk 0.60 re-baseline** ([RFC 076](rfcs/done/076-prikk-0-60-rebaseline.md)): **Verify no longer says
  *"sound"* alone over received history nothing has verified**; Merge plan shows prikk's own next step, and Bundle
  prikk's note that a bundle which verifies is not a bundle that is trusted.
- **The prikk 0.62 re-baseline** ([RFC 077](rfcs/done/077-prikk-0-62-rebaseline.md)): **the Trust screen says when
  prikk marks a key as defective**, in prikk's words and with the key still listed; Verify shows the temporary files
  prikk warns about and **what** a publication-trust failure was, where it used to say only that one happened; and a
  repository in a format this prikk does not read is told so without a claim about the repository itself.
- **The validated prikk range is `>= 0.28`, through `0.62.0`** (was `0.58.0`), raised first and alone each time; the
  real-binary suite drives **115 cases** with the floor at 0.28.0 and the ceiling at 0.62.0, on Linux, macOS and
  Windows.
- **Designed and measured, not shipped: how the desktop app reaches users**
  ([RFC 071](rfcs/accepted/071-delivering-the-desktop-app.md)): the build method and the glibc floor it gives, the
  library check an installer can make, the Windows subsystem and the macOS bundle are decided — each from a
  measurement on a runner, recorded in `delivery-probe.yml`. **Nothing of it ships in 0.23.0:** the release that
  publishes the app builds it, and the stores follow in RFC 075, which has no file yet.

## Shipped — the program every front end drives (0.22.0, breaking)

**For a user this is 0.21.1.** Nothing about what stikk shows or what a key does changed; the three
increments are underneath it.

- **The program is its own crate** ([RFC 067](rfcs/done/067-stikk-app-the-shared-program.md)):
  `stikk-app` holds the application state, its transitions and the worker protocol, and `stikk-tui`
  holds what draws them and what turns key events into intents. The program takes an `Intent` and
  never a key event, holds no colours, and is **told** where the reader is in a text instead of
  holding scroll offsets itself — so a second front end supplies its own input and its own
  measurements without the program knowing what a terminal is. `deny.toml` bans ratatui and
  crossterm outside `stikk-tui`, and a **golden-frame test** records every screen and card at four
  sizes in five palettes and held them byte for byte through the whole move.
- **Every release build is tried before a tag, and weekly**
  ([RFC 066](rfcs/done/066-every-release-build-is-tried-first.md)): the release's build — every
  target on its own runner, the archives, the checksums and the four filled installers — is defined
  once, in `build-release.yml`, and a **release trial** calls that same build with publishing off.
  Each prep dispatches it; it also runs weekly and on any change to the release workflows. This is
  0.21.0's lesson, whose release run could not build for macOS because the build machines were
  exercised only by a tag.
- **Every advisory in the tree is seen** ([RFC 068](rfcs/done/068-every-advisory-is-seen.md)): the
  supply-chain check reports unsound and unmaintained advisories at **any depth**, not only for
  direct dependencies. Two were found that way: `rustix` is updated, and the one that cannot be
  fixed is recorded with why it does not reach stikk — and an ignore that stops matching now **fails
  the gate**, so the record goes the day it is no longer needed.

- **Released again as 0.22.1**: 0.22.0 let a confirmation that did not fit the window be confirmed
  unread, and one behind the *"window too small"* notice be confirmed unseen. 0.22.1 is 0.22.0 with
  that fixed ([RFC 067 Handoff C](rfcs/handoffs/067-stikk-app-the-shared-program/c-the-reading-gate-holds-handoff-v1.md)).

**Decided after 0.22.1, not shipped:** [RFC 065](rfcs/done/065-choosing-the-gui-toolkit.md), the GUI toolkit. It
ships nothing in 0.22.0, and 0.22.0 promises no GUI.

## Shipped — stikk is easy to read and easy to find your way in (0.21.0, breaking)

- **The prikk 0.58.0 re-baseline** ([RFC 063](rfcs/done/063-prikk-0-58-rebaseline.md), prikk ≥ 0.56 and ≥ 0.58 for
  what each part needs): a commit goes to prikk's current branch, and stikk names the switch that gets you to
  another; merging into the branch you are on is offered from prikk 0.56, where prikk writes the merged files into
  the worktree; the bundle card carries prikk's own check of each recorded seal and **withholds an import prikk
  would refuse**; a seal that fails against a trusted key, and a different key offered under a removed id, are shown
  as the security events they are; and an interrupted seal is shown as one, with Seal finishing it rather than adding
  another block.
- **Readable colours** ([RFC 059](rfcs/done/059-readable-colours.md)): body text in the terminal's own colour;
  *system* asks the terminal whether its background is light or dark; **every colour stikk chooses reaches 7 : 1**
  (WCAG AAA) on the common backgrounds and on the one the terminal reports; `high-contrast` and `plain` themes, and
  `NO_COLOR`; the Orientation view says which colours are in use and why. Checked on Linux (Alacritty) and on
  Windows Terminal by the owner.
- **Bigger text** ([RFC 060](rfcs/done/060-bigger-text.md)): stikk works down to **60 × 15**, so the text can be
  about **2.3 times** bigger on a laptop; every card wraps and scrolls in the space it has, and **offers a
  confirmation only once it has been read**; no view cuts a word or hides rows without saying so, held by a
  structural check over every view and overlay at 60 × 15 and 72 × 20 in every theme; no italic, and bold for
  headings and the selection only; *"Making the text bigger"* in the guide. Two defects found in checking were
  fixed: the help did not scroll with `↓`, and Block detail could not scroll at all.
- **Finding your place** ([RFC 061](rfcs/done/061-finding-your-place.md)): **one catalog of every action**, which
  the palette, Enter's lists, the key line, the Glossary's *Keys* and the key map all read, so a key exists only
  where it is bound; **each letter means one action, in either case**, so Caps Lock changes nothing, and fourteen
  actions gave up their letter and are found by name; `Enter` lists what can be done with the selected row and `→`
  opens it; the whole selected row is highlighted in reverse video; and a key line stays on screen, one row above
  the status bar.
- **The JSON reader skips what it does not read**
  ([RFC 064](rfcs/done/064-json-reader-skips-what-it-does-not-read.md)): a prikk report carrying a value stikk does
  not use — a negative or fractional number, deep nesting — no longer makes the whole report unreadable, as promised
  to prikk in letter 024.
- **The mouse is withdrawn from the TUI to the GUI** (owner, 2026-11-21): in a terminal it costs drag-to-copy of
  ids, and in the GUI it comes for free, so it is part of the GUI's own design and nothing of it shipped here.
- **The validated prikk range is `>= 0.28`, through `0.58.0`** (was `0.55.0`); the real-binary suite drives 100
  cases at 0.28.0 and 0.58.0 on Linux, macOS and Windows — the same count on each, with one leg Unix-only and one
  Windows-only by construction.
- **Released as 0.21.1**: 0.21.0's release run could not build for macOS (a retired runner image), so 0.21.1 is the
  same stikk, released in full.

## Shipped — stikk undoes a block, as a new change that keeps both (0.20.0, breaking)

- **Undo one block** ([RFC 058](rfcs/done/058-undo-one-block.md), prikk ≥ 0.54): `U` in History or in Block detail.
  stikk asks for a message, prefilled with the block's own, shows **every file it will put back, remove, rename back
  or re-permission**, and asks once; then it writes the earlier files and records the undo as an ordinary commit, so
  **history keeps both blocks** (`CON-3`) and sealing stays the user's own next step. It is built from what prikk
  already gives — `diff` between the block and the one before it, `cat --output` for the earlier bytes, `mv` for a
  rename back — and **stikk's own writes come last and only after every byte is in hand**, outside the repository:
  a failed fetch leaves the worktree untouched, and a failure after that commits nothing and names the paths it
  changed. It refuses, writing nothing, unless the worktree is **fully clean, new files included** — a commit here
  captures the whole worktree, so a stray file would be recorded as part of the undo — and refuses when work is
  queued, the block is a merge or the first on its branch, a later block changed the same paths, something is
  already where a file would go back, or `.prikkignore` would keep a file it puts back out of the commit. prikk's own
  rollback (`FR-083`) undoes a whole branch and stays as it is; stikk never calls this a rollback (its letter 029:
  *"not on our plans, so build it if you need it"*). A suite case undoes a block that did every kind of change prikk
  reports and finds the result **identical to the parent in every path, mode and byte** by prikk's own `tree` and
  `cat`, with `verify` passing.
- **Increment 2, the prikk 0.56.0 re-baseline, moves to 0.21.0**: prikk is still at 0.55.0, and the cut does not wait
  for it.
- **The validated prikk range is `>= 0.28`, through `0.55.0`** (unchanged); the real-binary suite drives 97 cases at
  0.28.0 and 0.55.0 on Linux, macOS and Windows — the same count on each, with one leg Unix-only and one
  Windows-only by construction.

## Shipped — stikk reads prikk as data, its typed cards fit, and the guide goes back (0.19.0, breaking)

- **Orientation on `status --format json`** ([RFC 057](rfcs/done/057-orientation-on-status-json.md), prikk ≥ 0.43):
  the screen every session opens on is built from `status-report-v1` rather than from prose prikk itself calls
  *"current CLI vocabulary, not a stable machine-readable schema"*; the prose parser stays for the floor's band, and
  there is **one read either way**. An equivalence suite leg reads each of five measured states both ways and compares
  every field, with the typed warning compared by content. **Two lines became stikk's own words**, because the JSON
  states them as data and carries no sentence: the active-patch threshold, and a checkout that stopped part-way, whose
  two recovery commands the commit card shows in backticks. prikk's numbers and commands are carried exactly.
  `current_branch: null` is stikk's *"unresolved — `prikk doctor` can say why"*.
- **The typed card's layout** ([RFC 056 Handoff B](rfcs/handoffs/056-trust-adopt-and-remove/b-typed-card-layout-handoff-v1.md)):
  a long key id is never cut off where it must be typed back — the target row, the prompt and the echo all split — and
  a split value splits **evenly**, a public key as 32 + 32. **Rows are measured in columns**, so an id made of
  hidden-character escapes cannot overflow its row and be clipped, which matters because a bundle's sealer id is chosen
  by whoever sealed it. The third item once carried here, prose against the right border, shipped in 0.16.0
  (`a6e4a7c`).
- **Going back to an earlier block, in the guide** ([RFC 053 Handoff C](rfcs/handoffs/053-get-files-back/c-going-back-guide-handoff-v1.md)):
  tag the block, branch from the tag, switch to the branch — the only route prikk 0.55 allows, since it writes no
  block id into a worktree. The section says what each step publishes, that the switch's card lists every file, and
  that the tag stays; a suite leg drives the three steps through stikk's own core functions.
- **No prikk re-baseline was needed**: prikk is still at 0.55.0, which this range already validates.
- **The validated prikk range is `>= 0.28`, through `0.55.0`** (unchanged); the real-binary suite drives 88 cases at
  0.28.0 and 0.55.0 on Linux and macOS, 87 on Windows, where one leg is Unix-only by construction.

## Shipped — stikk lets you choose whose keys this repository trusts (0.18.0, breaking)

- **Trust, adopt and remove** (`FR-103`'s write half, [RFC 056](rfcs/done/056-trust-adopt-and-remove.md),
  prikk ≥ 0.54): from the Trust view, `a` adopts a maintainer key and `x` removes the selected one — each
  previewed, then confirmed by **typing the key id**, which are stikk's first typed confirmations. Adopting asks for
  the public key, then for the id it signs under, prefilled with the id prikk would give that key and editable
  because its owner may sign under another; stikk checks the shape of both before prikk is asked. **The remove card
  says what it can cost**: if the key sealed blocks here, Verify fails them until the same key is adopted again under
  the same id — measured, and the suite's leg 7 proves both halves — and it says so again for your own key. An id
  already trusted under a **different** key is the security event, with both public keys and nothing to confirm.
  Neither operation needs a signing key. **Adopting a received tag and author keys are still to come.**
- **The carried follow-ups** ([RFC 053 Handoff B](rfcs/handoffs/053-get-files-back/b-carried-follow-ups-handoff-v1.md)):
  *"already there"* now means what prikk means, so a **dangling symlink** at a save or export destination is refused
  by stikk in its own words rather than by prikk after the card was armed; Block detail's `F`/`A` hint has a row of
  its own, where at 80 columns it used to break mid-phrase; two doc rewraps and one test fixture completed.
- **No prikk re-baseline was needed**: prikk is still at 0.55.0, which this range already validates.
- **The validated prikk range is `>= 0.28`, through `0.55.0`** (unchanged); the real-binary suite drives 85 cases at
  0.28.0 and 0.55.0 on Linux, macOS and Windows.

## Shipped — stikk gets an earlier version of your files back, and shows which keys you trust (0.17.0, breaking)

- **Getting files back** (`FR-053`'s non-destructive half, [RFC 053](rfcs/done/053-get-files-back.md), prikk ≥ 0.54):
  Block detail lists a block's patches **and its files**, with one cursor over both — `F` saves one file as it was
  at that block, `A` saves every file at it into a new folder. stikk prefills a destination beside the repository
  and **refuses to write inside it, or over anything already there**, in its own words before prikk is asked. The
  card names the block, the size and where the copy goes, and says when execute permission is lost or the history
  behind the copy has not been checked. Nothing in the repository or the worktree changes; materializing into the
  worktree is still `FR-053`'s destructive half.
- **Trust, read-only** (`FR-103`'s read half, [RFC 054](rfcs/done/054-trust-read-only.md), prikk ≥ 0.54): `T` lists
  the adopted maintainer keys in prikk's order, with yours marked — id **and** public key both matching `key status`
  — and the bundle cards say beneath each recorded sealer which adopted key, if any, its id names. No key material
  beyond ids and public keys is shown, and an untrusted sealer declines nothing. **Decision 3 was amended during the
  review**: a bundle names its sealer and proves nothing, because `sealed_by` is a string checked against nothing —
  measured, a sender can seal under an id the receiver trusts and both preview and import run clean — so the rows
  say what the id *names* and the card sends the reader to Verify, which is where prikk checks the signature.
  Adding and removing keys is the half still to come.
- **The prikk 0.55 re-baseline** ([RFC 055](rfcs/done/055-prikk-0-55-rebaseline.md)): the two 0.55 changes that
  come near stikk cost nothing — `extract` now refuses a destination inside the repository, which stikk refuses
  itself first, before prikk is asked, and a damaged bundle's refusal is worded differently, which stikk shows
  verbatim.
- **The validated prikk range is `>= 0.28`, through `0.55.0`** (was `0.54.1`); the real-binary suite drives 80 cases
  at 0.28.0 and 0.55.0 on Linux, macOS and Windows.

## Shipped — stikk shares work as a bundle file, and installs from the AUR (0.16.0, breaking)

- **The panels' prose gets a right gutter** ([RFC 013 Handoff B](rfcs/handoffs/013-preview-and-confirmation-machinery/b-panel-prose-gutter-handoff-v1.md)):
  no word stikk wrote sits against a card's border and reads as cut off, on the confirmation, seal and refusal
  cards alike. Identifiers and prikk's own lines keep the full inner width, so a 64-hex block id stays on one row.
- **Exchange, read-only** (`FR-090/091`, [RFC 050](rfcs/done/050-exchange-bundles.md)): `i` opens a bundle file and
  shows **prikk's own verification** of it, word for word, beside what prikk says importing it would change against
  your branch of the bundle's own name — the files and their sizes, who sealed it with prikk's continuity note, and
  prikk's own reason where it conflicts. **Nothing is written** by opening one.
- **Exchange, the writes** (RFC 050): `I` imports a bundle as `remotes/<name>`, read-only history beside your own,
  and `E` writes a branch out to a bundle file. **stikk declines two imports prikk allows** — one that changes
  nothing, and a stale file that would move the received branch *back* and hide newer work — each without asking
  prikk at all. An export never writes inside the repository and never over a file that is there. Adopting received
  history into a branch of your own is a merge and stays out.
  *(Rollback was scoped here first and withdrawn the same day, re-authorized as exchange: measured, prikk 0.53's
  rollback inverts the whole chain to the empty state, not one change. It waits on prikk.)*
- **The prikk 0.54 re-baseline** ([RFC 052](rfcs/done/052-prikk-0-54-rebaseline.md)): **on Windows the installer
  prints prikk's own install command**, so both programs install in two plain steps on every platform; the version
  report names the minor it validated. prikk 0.54 also fixes a read stikk shows — Block and Patch detail open where
  0.53 refused after consecutive edits of one file.
- **Arch Linux packages on the AUR** ([RFC 051](rfcs/done/051-arch-linux-packages.md)): `stikk`, built from the
  published crate, and `stikk-bin`, the prebuilt static build left unstripped so it stays byte-identical to the
  attested archive. Both are built and linted in Arch's own container on every change, and published by this
  release's run.
- **The validated prikk range is `>= 0.28`, through `0.54.1`** (was `0.53.0`); the real-binary suite drives 69 cases
  at 0.28.0 and 0.54.1 on Linux, macOS and Windows.

## Shipped — stikk merges one branch into another, and installs in two plain steps (0.15.0, breaking)

- **The declarations card fits** ([RFC 034 Handoff C](rfcs/handoffs/034-prikk-0-46-rebaseline/c-declarations-card-fits-handoff-v1.md)):
  *"what commit would refuse"* shows whole declarations and says how many more there are, never a heading over an
  empty quote and never a row the reader cannot reach on a card that does not scroll.
- **Merge, read-only** (`FR-080/081`, [RFC 047](rfcs/done/047-merge.md)): mark a branch, select another, `M` — and
  prikk's own plan for the pair, word for word, against the baseline block stikk found. **stikk names a baseline
  only where it can name the true one**: past a merge stikk's own finder has nothing to follow, and where it cannot
  name one it says so and names the prikk command that takes a baseline you choose. Four merges are
  declined before prikk is asked, each in stikk's own words. *(**Corrected 2026-12-26, RFC 086 decision 3:** this row
  gave prikk's reporting as the reason — *"prikk reports no parent ids"* — and prikk has reported them, in `log`'s
  `parent_block_ids`, since 0.57. The limit was stikk's finder, and from prikk 0.68 prikk finds the base itself.)*
- **Merge, execution** (`FR-082`, RFC 047): `Enter` merges, at seal's tier, behind a card that names the branch
  merged from, the branch merged into, the baseline and the tip being adopted, with prikk's plan beneath it.
  **Every guard is re-asked at the moment you confirm**, not reused from when the view opened, and nothing is
  written to your worktree.
- **Delivery for users new to all of this** ([RFC 048](rfcs/done/048-delivery-for-new-users.md)): **each program
  installs itself** — stikk's installers install stikk, check prikk and print **prikk's own install command**, so
  where prikk lives and how it is verified stay prikk's decisions; an install page that starts from opening a
  terminal; and a **static build for 64-bit ARM Linux**, because the glibc one did not start below glibc 2.39 —
  found by the new ARM CI job, fixed, and proven on real hardware at glibc 2.35. The Homebrew tap (Handoff C) and
  SignPath signing wait on the owner and are not in 0.15.0.
- **The prikk 0.53.0 re-baseline** ([RFC 049](rfcs/done/049-prikk-0-53-rebaseline.md)): nothing stikk reads changed
  — 0.53's one output change is to `checkout`'s refusals, which stikk calls only below prikk 0.46.
- **The validated prikk range is `>= 0.28`, through `0.53.0`** (was `0.52.0`); the real-binary suite drives 63 cases
  at 0.28.0 and 0.53.0 on Linux, macOS and Windows.

## Shipped — stikk reopens each repository where you left it, and never stores anything inside one (0.14.0, breaking)

- **Session persistence** (`FR-122`, [RFC 046](rfcs/done/046-session-persistence.md)): each repository reopens on
  **the ref you had focused, which of Orientation, History, Changes and the Queue was open, and the untracked
  filter** — names and flags, no content and no ids — **re-checked against prikk before any of it is shown**. A
  branch that has been closed or is no longer listed is not restored, and a one-line note says so. Verify never
  reopens: it scans the whole repository, and a launch does not start that on anyone's behalf. The records live
  outside every repository, one small file each, and deleting them is always safe. **`STIKK_PRIVATE=1`** remembers
  nothing.
- **`C-E2` resolves a path before it judges it.** stikk's first file of its own is the first write that refusal ever
  guarded, and it had always compared the text it was handed: a relative path, a `..` leading back in, or a symlink
  into a repository reached past it. Both sides are resolved now. **No released stikk ever wrote through it**, so
  there was nothing to disclose — the check simply became the control it was documented as.
- **A workspace-wide seed-read guard** (RFC 023 Handoff C): *"No key material ever enters stikk … enforced by
  test"* holds over all six shipped crates rather than two files, with a three-file allowlist that each carries its
  reason, and `SECURITY.md` states what is now enforced.
- **Two carried items** (RFC 040 Handoff C): the Glossary lists `V`, which had shipped unlisted since 0.11.0; and the
  overlay clipping gate builds every `Overlay` variant, with the count read from the enum rather than written down —
  the literal was how the gap lasted an increment.
- **The validated prikk range is unchanged at `>= 0.28`, through `0.52.0`**; the real-binary suite drives 58 cases
  at 0.28.0 and 0.52.0 on Linux, macOS and Windows.

## Shipped — stikk manages branches and tags, not only browses them (0.13.0, breaking)

- **Block detail's `said` onto `view::wrap_hanging`** (RFC 040's carry,
  [Handoff B](rfcs/handoffs/040-verify/b-wrap-hanging-tidy-handoff-v1.md)): a pure refactor, folding the third
  hand-written copy of the opening-row/hanging-row wrap into the shared helper. No row of any capture moved.
- **Branches and tags** (`FR-070`/`FR-071`, [RFC 044](rfcs/done/044-branches-and-tags.md)): **create a branch**
  (`n`), **create a tag** (`t`, from the ref picker or at any block in History) and **close a branch** (`x`), each
  preview-first at seal's tier and capability, running exactly the one prikk command the preview restated and
  showing prikk's refusals word for word. **stikk adds no naming rules of its own** — an empty name is not sent,
  and that is the only one — and a refusal hands the typed name back. **The branch you are standing on is never
  offered for closing**: prikk allows it with an empty WAL and the repository is then on a closed branch where even
  a default `branch create` refuses, measured at 0.52.0. prikk ≥ 0.42. A long banner now wraps instead of losing
  its tail.
- **Switch branch** (`FR-053`, [RFC 045](rfcs/done/045-switch-branch.md)): **`s` in the ref picker**, stikk's first
  operation that changes files on disk, **previewed as the exact files it will write and delete** — stikk's own
  comparison of the two branches, measured as an exact prediction of what the switch then does. Tier Three and
  **no signing key**, because prikk needs none: the confirmation gate is keyed on the request category now rather
  than on its tier. A plan that is not whole blocks rather than shortening itself, and a branch the queue holds
  unsealed work for is not offered — the one case prikk allows and gets wrong. prikk ≥ 0.46.
- **The validated prikk range is unchanged at `>= 0.28`, through `0.52.0`**; the real-binary suite drives 55 cases
  at 0.28.0 and 0.52.0 on Linux, macOS and Windows.

## Shipped — stikk works with prikk 0.52.0, and the README shows stikk at work (0.12.0, breaking)

- **The prikk 0.52 re-baseline** ([RFC 043](rfcs/done/043-prikk-0-52-rebaseline.md)): **validated through 0.52.0**,
  raised the day prikk published it and measured the same day against real 0.28.0 and 0.52.0 binaries. **prikk 0.52
  fixed the defect stikk reported in letter 020**: in a sealed block of several patches, `show <block-id>` resolves
  each patch's path **at that patch** rather than at the block's end, so a patch whose file a later patch renamed is
  reported under the name that patch saw, and one whose file a later patch deleted has a path at all. **Patch
  detail's *as at the end of this block* label is therefore banded below 0.52**, where it stays true, rather than
  deleted. The raise came first and alone, red on exactly the one leg that pinned 0.51's answer. The installers pin
  prikk 0.52.0 by themselves, deriving it from the same constant.
- **README key visuals** ([RFC 042](rfcs/done/042-readme-key-visuals.md)): three images — History, Compare and
  Verify — under the README's opening paragraph, **rendered by stikk's own views from invented data rather than
  photographed**, so nothing of a maintainer's machine can be in them: there is nothing real in a scene to leak. A
  test regenerates them and fails if they have drifted from the views; a second fails if an image carries a
  home-directory path, a machine's user or host name, an email address, an undeclared object id or the words `seed`
  or `secret`; a third plants a fault per rule and fails if the rule stays quiet. **Making them found five view
  titles that ratatui was cutting at 80 columns** — Verify in all three states, and Patch detail's and Compare's
  raw views — which lost the keys at the end of each title; those are fixed and tested.

## Shipped — stikk installs in one command, prikk included, and tells you whether your repository is sound (0.11.0, breaking)

- **One-command installation, on Linux, macOS and Windows** ([RFC 039](rfcs/done/039-installation-for-everyone.md)).
  `curl … install.sh | sh`, or `irm … install.ps1 | iex`: each script downloads the release it was published
  with, **checks it against the checksum published beside it and installs nothing if that check fails**, installs
  into a directory you own, adds it to your own `PATH` once, and says what to type next. **When prikk is missing it
  offers to install it — through prikk's own installer**, whose download prikk verifies itself, pinned to the prikk
  version this stikk was tested against; where prikk has no installer, stikk says so and prints the alternative
  rather than improvising one. Matching uninstallers remove the binary and the `PATH` entry and nothing else, and
  never touch prikk. `cargo binstall stikk` fetches the same prebuilt binary. **The README and the guide lead with
  installing, not `cargo build`** — every release since 0.1.0 had shipped binaries and nothing said so — and all
  six archive checksum files now share one format.
- **Verify (`V`): prikk's verdict on whether the repository is sound** (`FR-100`, in part;
  [RFC 040](rfcs/done/040-verify.md)), at prikk ≥ 0.39, on demand. The verdict, every condition prikk currently
  fails in prikk's own words, and every stage it ran — **no stage count or name is written down anywhere in
  stikk**, because prikk 0.39 reports 14 and 0.51 reports 17. **A damaged repository reads as a verdict, never as a
  refusal**: prikk exits non-zero *with* a complete report when it finds damage, and this is the one command whose
  seam reads that exit as the report it carries. What prikk's JSON leaves out — which objects or refs failed, and
  the unverifiable-signature count — is named on every report, sound or not, with where to find it; **stikk parses
  no prose**. Verify repairs nothing and never runs on its own.
- **Compare reaches any two refs** (`FR-033`, now delivered in full;
  [RFC 041](rfcs/done/041-compare-two-refs.md)): `m` marks a ref in the picker and `d` compares it with the
  selected one — branches, tags and received refs alike. **Two refs have no lineage order**, so stikk states the
  one you chose rather than inventing one, and names the **block** each ref resolved to beside it, because a ref
  can move and a block cannot. The branch you are on before its first seal cannot be a side, and says so in stikk's
  own words: prikk answers its name with *"does not exist in this repository"*, the same sentence a never-created
  ref gets. **No seam change** — prikk could always compare two refs.
- **Long rows wrap under their own value** (RFC 037's carried polish, with RFC 036's). Block detail continued a
  wrapped row at column 0, under the labels; **History wrapped nothing and cut instead** — a row carrying every
  marker is 85 columns, so at 80 its `← tip` was off screen entirely and the tip of a lineage read as an ordinary
  block — and its update-seq and kind columns ran together when either value filled its width.
  `queued_elsewhere_clauses` returns `Piece`s, the last place core took text a frontend had already rendered.

## Shipped — stikk compares any two points in history, and shows every repository string as it is (0.10.0, breaking)

- **Compare** (`FR-033`), the last named view unbuilt: what changed between two points, in **prikk's own `diff`
  hunks** — two marked blocks (`m`, then `d`) or a block and the previous block in its lineage, from History and
  Block detail, and the worktree against **what `commit` would author** from Changes, at prikk ≥ 0.46. Every body
  line is quoted with its own terminator inside the quotes, so a trailing space, a CRLF and a missing final newline
  are each visible and two lines differing in any byte never render alike; prikk's `@@` header and its no-newline
  note are prikk's words and are not quoted. **stikk computes no part of a comparison.** `UD-10` is retired, and
  the Changes foot no longer says a per-file content diff *awaits prikk support*
  ([RFC 038](rfcs/done/038-compare.md)).
- **Repository text renders as it is, everywhere — a security fix.** Bidirectional overrides, zero-width
  characters and look-alike spaces in paths, branch names, key ids and messages no longer reach the terminal in
  any view, and **two different names never look alike**. Prose is escaped in place; an identifier is plain, or
  quoted with every space as ` `. The one-shot printout wrote the repository root and prikk's version line
  with **no filtering at all**; all four of its values now take the same two rules. 0.9.0's own notes named this
  gap ([RFC 036](rfcs/done/036-repository-text-renders-as-it-is.md)).
- **prikk's JSON, read where it now answers**: Block detail lists **any** block's files, with their modes, from
  `tree` (prikk ≥ 0.46), where it listed only the ref tip's; and the ref picker offers **the branch you are on
  before its first seal** (prikk ≥ 0.47), beside the refs and never among them, so the *published* test keeps its
  meaning. History's queued tier wraps instead of clipping
  ([RFC 037](rfcs/done/037-read-prikk-json-where-it-now-answers.md)).
- **The workflows run on node24**, including the actions inside composites; mdBook is pinned by version and
  SHA-256 where it was `latest`, and the Pages deploy runs from `main` only (under
  [RFC 020](rfcs/done/020-msrv-1-88-consistency-and-a-supply-chain-gate.md)).
- **The validated prikk range is unchanged — `>= 0.28`, through `0.51.0`** — and the real-binary suite drives 47
  cases at 0.28.0 and 0.51.0 on Linux, macOS and Windows.

## Next — 0.24.0: the desktop app writes

**Scoped by the architect and authorized by the owner 2026-12-05** (*"Authorized."*), as recommended: 0.24.0 makes the
desktop app write, and 0.25.0 publishes it. **The app stays unpublished through 0.24.0.**
- **the prikk 0.63 re-baseline,** [RFC 078](rfcs/accepted/078-prikk-0-63-rebaseline.md): **done on `main`
  2026-12-04, ships in 0.24.0.** A checkout or switch that stopped part-way names the one command that finishes it,
  and a Switch over that state says so rather than *already the current branch*; Verify says how many warnings prikk
  printed that stikk does not draw. **The range it set was `0.63.0`**, which [RFC 081](rfcs/accepted/081-prikk-0-64-rebaseline.md) has since
  raised; the suite drove 122 cases at 0.28.0 and 0.63.0;
- **the writing cards,** [RFC 079](rfcs/accepted/079-the-desktop-app-writes.md): **done on `main` 2026-12-07,
  ships in 0.24.0.** All 14 operations that write do so from the desktop app, under RFC 069's rules. For the terminal
  too: a mistyped name keeps the confirmation open and says why, and a count says *1 patch*. **Merge refuses over a
  checkout or switch that stopped part-way, at every prikk version,** as Commit, Undo and Switch do, decided in core
  so both front ends get it;
- **the desktop app never panics on start,** [RFC 080](rfcs/accepted/080-the-desktop-app-never-panics-on-start.md),
  **accepted 2026-12-15 with Q1 answered A:** the window draws in software on every machine, so no graphics driver can
  stop it, measured against RFC 082's bound first. A missing library is named
  before the window opens, and `libxkbcommon` under Wayland is settled by a key press. **Its handoff follows the
  Snora upgrades below, RFC 085's and RFC 087's,** and RFC 086's. The aarch64 Linux build waits for it;
- **the multilingual RFC is written during 0.24.0** (Japanese first, right-to-left later), so its unknowns are
  measured before 0.25.0 is scoped;
- **the prikk 0.64 re-baseline,** [RFC 081](rfcs/accepted/081-prikk-0-64-rebaseline.md): **done on `main` 2026-12-08,
  ships in 0.24.0.** The range **it** set was through `0.64.0`, raised again by RFC 083 below; a file whose mode
  changed is a change, and stikk never runs `prikk init`, held by a test. The suite drove 130 cases at 0.28.0 and
  0.64.0;
- **the prikk 0.65 re-baseline,** [RFC 083](rfcs/accepted/083-prikk-0-65-rebaseline.md): **done on `main`
  2026-12-08, ships in 0.24.0.** The range **it** set was through `0.65.0`, raised again by RFC 084 below; the
  adopt-key card says what an adopted key may do (seal onto and close this repository's branches), where since 0.18.0
  it said the opposite; Commit, Seal, Undo and Branch create aren't offered over a closed branch, at every prikk
  version. The suite drove 134 cases at 0.28.0 and 0.65.0;
- **a commit's confirmation says what it records,** [RFC 082](rfcs/accepted/082-what-a-commit-records.md) (accepted
  2026-12-07, taken after RFC 083): every change, file by file (*new*, *changed*, *deleted*, *renamed*), and the
  message. Handoff A is done on main (2026-12-11), and **Handoff B is done on main (2026-12-12)**: Page Up, Page
  Down, Home and End on every card that scrolls, in both front ends, the window answering each key within 100 ms on a
  10,000-row card, and the terminal reaching the last row of a text longer than 65,535 rows. **Complete for 0.24.0;**
- **prikk 0.66.0 and 0.67.0 are out** (2026-12-10 and 2026-12-12; letters 046 and 048), so one re-baseline covers
  both: [RFC 084](rfcs/accepted/084-prikk-0-67-rebaseline.md), accepted 2026-12-13. **Handoff A is done on main
  (2026-12-14), and RFC 084 is complete for 0.24.0.** The range **it** set was through `0.67.0`, raised again by
  RFC 086 below. Besides, stikk:
  - won't adopt a key under a second id, and where a repository already holds one twice, its remove card says what
    is true: what was signed under the removed id stops counting, and the key stays trusted under the other;
  - shows on the remove card what prikk says a removal stops;
  - accepts only the key ids prikk accepts;
  - says on Orientation when the branch you're on is closed;
  - shows on Verify what prikk sets aside;
  - classes a `.prikk` that is a file as the environment.
- **prikk 0.68.0 is out** (2026-12-16, letter 049): [RFC 086](rfcs/accepted/086-prikk-0-69-rebaseline.md), **accepted
  2026-12-16 with Q1 answered A.** From 0.68, prikk finds a merge's baseline itself, so stikk offers the second merge
  from a branch that has merged before, which it declines today. The remove card stops saying twice that a key stays
  trusted under its other id. **prikk 0.69.0 followed** (2026-12-20, letter 050), and an amendment accepted the same
  day takes the ceiling to 0.69:
  - **a criss-cross merges where prikk proves it,** and one it can't prove is declined in prikk's words;
  - **a merge with nothing to adopt isn't offered.** stikk offers one today and prikk then refuses it. stikk reads the
    plan's `right.operation_count` 0, which prikk confirmed means exactly that (letter 051);
  - **a correction:** the sentence stikk declines a second merge with says prikk doesn't report which blocks a merge
    joined. **prikk has reported them since 0.57** (`log`'s `parent_block_ids`). RFC 086 decision 3 corrects it.

  **prikk 0.70.0 followed** (2026-12-24, letter 052), before the dev team took the handoff. **A second amendment,
  accepted the same day,** takes the ceiling to 0.70, and stikk says when prikk leaves a repository made inside
  another out of a commit. Nothing else in 0.70 reaches stikk.

  **[Handoff A v2](rfcs/handoffs/086-prikk-0-69-rebaseline/a-the-0-69-rebaseline-handoff-v2.md) issued 2026-12-24**
  (v1 of 2026-12-20 was never taken), taken after RFC 085's Handoff A v2, and before RFC 087's and RFC 080's.
  **Reviewed 2026-12-26: v1 changes requested** (two window tests), **v2 approved the same day.**

  **A third amendment, accepted 2026-12-26,** answers what Handoff A measured: a trust write raced by another process
  was headed *Trust changed* when nothing had changed. At Confirm, a trust write now re-reads the trusted keys and is
  stale if they aren't the ones its card showed, and its result says *Trust unchanged* when nothing changed.
  **[Handoff B](rfcs/handoffs/086-prikk-0-69-rebaseline/b-trust-writes-confirmed-against-the-keys-handoff-v1.md) issued 2026-12-26,** taken after RFC 085's Handoff A v2,
  and before RFC 087's and RFC 080's, and **v3 was approved 2026-12-29**;
- **the prikk 0.71.0 re-baseline,** [RFC 089](rfcs/accepted/089-prikk-0-71-rebaseline.md), **accepted 2026-12-28** after
  letter 054. From 0.71 prikk's `verify` passes received history that doesn't replay and attaches a note, which stikk
  drops today. The ceiling goes to 0.71, and both front ends draw the note.
  [Handoff A](rfcs/handoffs/089-prikk-0-71-rebaseline/a-the-0-71-rebaseline-handoff-v1.md) issued the same day, taken after RFC 086's Handoff B v2 and
  before RFC 087's, and **v1 was approved 2026-12-28**;
- **the prikk 0.72.0 re-baseline,** [RFC 090](rfcs/accepted/090-prikk-0-72-rebaseline.md), **accepted 2026-12-29** after
  letter 055. At format 10 nothing stikk reads changes shape. At format 12 a retired author key is still called usable
  and commit refuses it, so stikk withholds Commit and says why; and a retired key's queued work is named on the
  seal's confirmation card with prikk's word, refusing nothing. The ceiling goes to 0.72.
  [Handoff A](rfcs/handoffs/090-prikk-0-72-rebaseline/a-the-0-72-rebaseline-handoff-v1.md) issued the same day, taken
  after RFC 087 Handoff A's fix ruling and before the rest of that handoff, and **v2 was approved 2026-12-30**;
- **the desktop app on Snora 0.78,** [RFC 092](rfcs/accepted/092-snora-0-78.md), **accepted 2026-12-31** after Snora
  0.78.0's letter and RFC 087 Handoff A's v5. Tab goes round within a card, so a card's text is a stop only when it
  opens. A word longer than its line is broken inside the word and shown whole, as the default for every text.
  Orientation stops crediting the desktop with a choice it didn't make, and CI's two-font step selects a test again.
  [Handoff A](rfcs/handoffs/092-snora-0-78/a-snora-0-78-handoff-v1.md) issued the same day, taken after RFC 091's
  Handoff A;
- **undo and Compare take the block a block was made from,** [RFC 091](rfcs/accepted/091-undo-takes-the-blocks-own-parent.md),
  **accepted 2026-12-30** after letters 056 and 057. When prikk's list leaves blocks out, the row below a block isn't
  its parent, and undo put back more than the block its card names. Undo and `d` now read `parent_block_ids`.
  [Handoff A](rfcs/handoffs/091-undo-takes-the-blocks-own-parent/a-made-from-handoff-v1.md) issued the same day, taken
  after RFC 087's Handoff A;
- **a release starts only from a commit on `main`,** [RFC 088](rfcs/accepted/088-a-release-starts-only-from-main.md),
  **accepted 2026-12-27** after omriss's letter on its release pipeline. The `release` and `aur` environments
  accepted any branch until that day; their deployment rules were added and proved the same day.
  [Handoff A](rfcs/handoffs/088-a-release-starts-only-from-main/a-the-tag-on-main-handoff-v1.md) adds the guard's check and corrects the release
  documents. It's taken after RFC 086's Handoff B v2, and must be on `main` before the 0.24.0 tag.
  **Reviewed 2026-12-27: v1 approved.**
- **the Snora upgrade, to 0.72,** [RFC 085](rfcs/accepted/085-snora-0-72.md), **accepted 2026-12-15**;
  [Handoff A](rfcs/handoffs/085-snora-0-72/a-snora-0-72-handoff-v1.md) issued the same day; **v1 reviewed
  2026-12-16, changes requested** (the focus ring's start edge, cut by the card, and the changelog's words).
  **Moved into 0.24.0 on 2026-12-15:** the owner asked for it to be scheduled (*"Schedule it now or later. Recent
  update on snora must be useful to UI/UX of our app."*), and the architect scheduled it now. It had been planned for
  the start of 0.25.0 (owner, 2026-12-07). It comes **before RFC 080's handoff**, so RFC 080's renderer measurement
  runs on the Snora that ships. The app stays unpublished through 0.24.0, so no user meets the change halfway. It goes
  from the pinned `=0.65.0` to 0.72 in one step. Snora 0.69.0's letter
  (`.git-exclude/upstream/snora/receive/0.69.0/snora-0.69.0-to-app-teams-release-news-2026-12-07.md`) sets the scope:
  - **no compile break up to 0.69 for stikk.** At 0.70 `design::button` returns a builder that needs `.into()`;
    stikk builds its buttons with `design::control`, so the build says whether that reaches it (RFC 085 F1);
  - **re-measured in the window:** the focus ring's 2 px offset, Snora's own font for its tick, chevron and ×, and
    no shadow under the high-contrast presets;
  - **0.69's focus scrolling beside stikk's own** (`stikk-gui/src/cursor.rs`), which keeps a list's cursor in view.
    The two must agree;
  - **whether to offer 0.69's soft presets** and its light/dark and contrast choice, beside the four system-following
    presets stikk draws today;
  - **Snora 0.72.0's letter** (received 2026-12-15:
    `.git-exclude/upstream/snora/receive/0.72.0/snora-0.72.0-to-app-teams-release-news.md`) adds four things for the
    RFC to weigh:
    - **`system-appearance`** tells the app whether the person asked their desktop for more contrast. stikk reads only
      light or dark today (`stikk-gui/src/theme.rs`), so a desktop's high-contrast request can't reach its
      high-contrast presets unless the configuration names them;
    - **`snora::list`**, whose rows keep their own focus and scroll, beside stikk's `cursor.rs`;
    - **0.70's focus kept by id when rows arrive** (RFC-149), beside the ids stikk gives its controls;
    - **0.71's `Tokens::with_text_scale`**, to 200 %, beside stikk's zoom, which scales the whole window.
  - **Nothing in 0.70 to 0.73 removes what stikk uses:** it has no toast and no `header_menu`, and the one form
    control it draws, the consent checkbox, is never disabled, so 0.73's new disabled look doesn't reach it. **0.74
    restyles disabled buttons.** stikk draws its own disabled style (`stikk-gui-design/src/style.rs`, rule 3)
    because Snora 0.65's fails contrast. **A later step to 0.74** decides whether Snora's makes stikk's redundant.
- **Snora 0.74.0 is out** (letters received 2026-12-22, `.git-exclude/upstream/snora/receive/0.74.0/`).
  **[RFC 087](rfcs/accepted/087-snora-0-74.md) accepted 2026-12-22,** for 0.24.0: its handoff is taken after RFC 086's
  and before RFC 080's, so RFC 080 measures the app on the Snora it ships with. **Snora 0.76.0 followed**
  (2026-12-24): it fixes controls that didn't fit and could still be pressed. **An amendment, accepted the same day,**
  takes the step to 0.76, and measures stikk's cards for the keys a scrolling dialog takes, a control that loses
  focus, and the focus ring's colour. **Snora 0.77.0 followed** (2026-12-27): its pages answer Tab themselves.
  **A second amendment, accepted the same day,** takes the step to 0.77: stikk's own Tab call is deleted, and one press
  is measured to move focus one stop on every screen and card.
  **[Handoff A](rfcs/handoffs/087-snora-0-74/a-snora-0-77-handoff-v1.md) issued 2026-12-27,** taken after RFC 085's Handoff A v2 is
  approved, RFC 086's Handoff B v2 and RFC 089's Handoff A. **It stopped 2026-12-29** on a card that opened already
  read (RFC 087 F13); the fix is stikk's, ruled the same day, and RFC 090's Handoff A goes before the rest.
  **Handoff A was approved 2027-01-01 and landed on `main` at `b840002`;** what it left is RFC 092's. What 0.74
  brings to stikk:
  - **one compile change:** `snora::design::control` and `snora::control` take the writing direction as their last
    argument. stikk calls `design::control` twice (`stikk-gui-design/src/style.rs:208`, `:230`), and its window tests
    call `snora::control` twice. The direction has to come from one place, which RFC 069 rule 13's right-to-left work
    will read later;
  - **disabled buttons that can be read:** not faded, with a slash beside the words. **Buttons with words are 44 px
    wider in every state**, so nothing moves when one is disabled. This decides whether stikk's own disabled style can
    go, and every card's width is re-measured against rule 4, at 800 × 600 and 1280 × 720;
  - **Snora's own text input,** whose edge, hint and disabled value meet contrast with no styling. stikk draws its
    three fields (the palette's filter, the typed confirmation, a prompt's field) through one unstyled iced
    `text_input` (`stikk-gui/src/card.rs:1703`);
  - **0.73's disabled form controls** don't reach stikk: the consent checkbox is never disabled.
- **The first frame: a correction.** RFC 085 Handoff A recorded **135–162 ms on the owner's desktop**, 5 ms on a
  Linux runner and 206–3586 ms on macOS as the time a dark desktop's reader saw the light preset. **Those are the times
  until the desktop's answer, read from the app's own log. Nobody measured what was on screen,** and the architect
  recorded them here as a flash without asking. Snora made the same error and corrected it (its letter to stikk,
  2026-12-22). Measuring the window's own pixels, Snora found the first frame already showed the system's answer
  in 12 of 12 runs on macOS, 12 of 12 on Windows and 11 of 12 on Linux, where the system answers at once. So Snora
  changes nothing, and asks to be told if a real Mac shows the default.
  - **What stikk still owes:** the first frame measured in pixels on a real desktop session, the owner's, which Snora
    couldn't measure. It goes into the handoff of the Snora 0.74 step.
- **The release cut: housekeeping** (the owner, 2026-12-16: *"At the next release cut, it may be a good idea to"*):
  - **`ROADMAP.md`:** *"A plan needs to be clear and organized with the latest status and situation, as well as the
    history up to that point."*
  - **`CHANGELOG.md`:** *"It tends to become bloated. https://keepachangelog.com/en/1.1.0/ may be helpful."*
  - **The whole documentation is audited:** *"Are they modular and organized ? Does it reflect the latest situation ?
    Are they kept without any stale, old, or wrong statements ?"* The owner suggests the dev team may help.
  - **The architect writes one handoff for it,** as part of 0.24.0's release prep. The record of a released version is
    kept as it was (RFC 063's rule); housekeeping reorganizes and shortens, and doesn't rewrite what shipped.

## After 0.24.0 — 0.25.0 publishes the desktop app

- **the Snora upgrade moved into 0.24.0** (2026-12-15, above), so 0.25.0's delivery work measures the Snora that
  ships;
- **RFC 071's build and delivery,** as [RFC 071](rfcs/accepted/071-delivering-the-desktop-app.md) designs and
  measured, **with the Japanese interface**;
- **then the stores** (Flathub, the Microsoft Store) in RFC 075;
  - **Its input for Flathub:** logolig's letter of 2026-12-23 to the app teams
    (`.git-exclude/upstream/logolig/receive/`), on its first publication and its updates. **Flathub's own rules,** read
    by the architect on `docs.flathub.org` the same day (*Requirements*, and the linter's list), **ask three things of
    stikk that they don't ask of logolig:**
    - **A person writes the manifest and every word to Flathub.** *"Flathub manifests must not contain AI-generated
      or AI-assisted content"*, and disclosure doesn't exempt them. *"AI tools or agents must not open or automate
      Flathub submission pull requests"*, nor write their commit messages, descriptions, comments or replies. **So the
      owner writes the manifest and opens and answers the pull request,** as logolig's owner did. The architect and
      the dev team may prepare and check things in stikk's own repository only, as logolig's CI does. Update pull
      requests aren't named. logolig treats them the same way, and has asked Flathub.
    - **The AI-generated code is disclosed, by part and extent,** and reviewers judge it at their discretion. They
      *"may reject a submission, including without further review"*. Nearly all of stikk is written by the architect
      and the dev team. logolig was approved after correcting its disclosure from *"None"* to one by area.
    - **prikk can't stay a host program.** *"Applications that rely on host components … for core functionality
      will not be accepted."* RFC 071's decision 6 (prikk is installed by the reader) doesn't hold inside Flatpak: a
      Flatpak stikk would carry its own prikk, built from source in the manifest. That prikk's settings and keys
      would live in the sandbox's own folders, not the reader's. **Whether that's a second identity beside a prikk
      the reader already has is RFC 075's first question,** with reading repositories across the home folder
      (`--filesystem=home` is granted *"on sufficient explanation"*) and Flathub's note that development tools
      with a broad scope are *"generally not well-suited"* unless upstream submits them.
  - **What carries over unchanged:** the app ID already matches the window's `application_id`
    (`stikk-gui/src/lib.rs:1311`). `appstreamcli validate --strict` and `desktop-file-validate` belong in stikk's CI
    before a submission. A screenshot URL is pinned to a tag. The cargo sources come from the tag's `Cargo.lock`, with
    the generator pinned by commit and checksum. The update is prepared in CI as evidence only, and a person takes it.
    RFC 080's software drawing may make `--device=dri` unnecessary.
  - **RUSTSEC-2026-0724 (`zbus`) is no longer skipped** (2026-12-30). `zbus` 5.19.2 fixes it, and RUSTSEC-2026-0740
    and -0741 with it. So the skip the owner allowed on 2026-12-28 ended for the reason it was allowed (RFC 087 A's
    review v4 §2.1, `ac2e695`), and `deny.toml` ignores no vulnerability.
  - **Its input for the Microsoft Store:** omriss's letter of 2026-12-26 to the app teams
    (`.git-exclude/upstream/omriss/receive/`). Its 0.19.0 tag published to the Store from CI with no hand step after
    the tag. **The owner created the `microsoft-store` environment on 2026-12-26** with omriss's five secrets
    (`AZURE_AD_TENANT_ID`, `AZURE_AD_APPLICATION_CLIENT_ID`, `AZURE_AD_APPLICATION_SECRET`, `SELLER_ID`,
    `STORE_PRODUCT_ID`) and a deployment rule that accepts version tags only (`[0-9]*.[0-9]*.[0-9]*`, which stikk's
    bare-version tags match). Nothing in stikk's workflows names it yet, and the `STORE_PUBLISH` variable is unset,
    which keeps it so until RFC 075. **`release` and `aur` were given deployment rules on 2026-12-27** (RFC 088 F1).
    What RFC 075 takes from the letter:
    - **one owner act:** the release's authorization in words, recorded before the tag. No approval click repeats it;
    - **a read-only `store-check` before anything is published:** it signs in, finds the app, and fails if a
      submission is pending. `msstore publish` deletes a pending draft rather than failing;
    - **the Store CLI pinned by version and SHA-256,** installed by a script, not the action, which installs `latest`;
    - **"What's new" set by the release,** in Microsoft's documented order (create, update, upload, commit), with the
      upload URL masked as the credential it is;
    - **the Windows path rehearsed on `windows-latest`** in every dry run, against a fake `msstore`;
    - **the workflow's structure tested by mutation:** a publishing job reachable from a manual run, a check dropped
      from `needs`, or `id-token: write` outside the crates job, each turns the test red.

    **What stikk has to add that omriss had:** an MSIX at all (RFC 071 decided the Store route is MSIX, signed by the
    Store). And RFC 071's decision 6, prikk installed by the reader, meets the Store the way it meets Flathub. Whether a
    Store stikk carries its own prikk is RFC 075's first question for both stores.
- **then prikk 0.57 to 0.63's features** (going back in one step, `uncommit`, undoing a merge, the trust chain and
  more), so both front ends gain them together.

Fixes for terminal users in the meantime ship as 0.23.x patches.

**Decision points, carried:** **SignPath signing** — re-entered only together with prikk's own signing decision,
since signing stikk alone leaves `prikk.exe` blocked; **the Homebrew tap keeps waiting** on the owner's repository and
token (RFC 048 Handoff C), and can join any release when they exist. **The AUR packages are published**, and every
release's own run pushes them.

## Later — verification, merge, session, exchange, trust, and the GUI

- *Dropped 2026-10-14 (scope 0.10.0; no user is on those bands):* the prose `worktree-status` parse-failure
  attribution (prikk < 0.39), and the would-refuse overlay's absolute-path case (prikk 0.39–0.41).
- **Verify report browser and doctor/recovery** (`FR-100/101/102`), with the three-valued
  author-signature outcome rendered precisely (Sound / Unverifiable / a blocking failure) and locks
  never auto-cleared.
- **Checkout / deletion planning and materialization** (`FR-053`'s remainder, `FR-054`): a block or
  a path, not only a branch. *(Branches and tags — `FR-070`/`FR-071` — and branch switch shipped in
  0.13.0; the focused-ref model shipped in 0.4.0 and 0.11.0.)*
- **The rollback flow** (`FR-083`) — prikk's own, over a whole branch. *(Undoing **one** block is
  `FR-085`, and shipped in 0.20.0, RFC 058: a new change that puts back what that block changed,
  which is a different operation and not a rollback. Merge evidence → plan → execution —
  `FR-080…082` — shipped in 0.15.0, RFC 047: the merge refusal path is where the explanation
  surface earned its place, with four merges declined in stikk's own words before prikk is asked
  and prikk's own refusal shown verbatim where it is prikk's.)*
- **Progressive disclosure** (`TU-12`): default vs. advanced depth. *(Session persistence —
  `FR-122`, the focused ref, view and filter — shipped in 0.14.0, and with it `C-E2`'s first
  production caller. What is left of `DM-04` is **deep restore**: Block detail, Patch detail and
  Compare, and the scroll and selection anchors they need.)*
- **Exchange**: bundle export/verify/import and the **sync assistant** (`FR-090…094`), with the input
  ceilings surfaced before an operation runs.
- **Trust & keys** (`FR-104`, and what is left of `FR-103`): **adopting a received tag** (`FR-072`) and
  **author keys**, with the signing-readiness detail beside them. *(`FR-103` is otherwise done: the
  read half shipped in 0.17.0 — RFC 054, the Trust view and the bundle cards' sealer rows — and the
  write half, adopt and remove with the TOFU conflict as a security event, in 0.18.0, RFC 056. The
  key-id display shipped in 0.6.0 — RFC 023 B — and signing readiness asks prikk's `key status` at
  ≥ 0.41 since RFC 026 B; still no seed is ever stored.)*
- **The GUI** (`GU-01…09`): the same operations rendered natively, reaching TUI parity through the
  shared operation layer, with drag-and-drop constrained to prikk-legal targets. **Choosing its
  toolkit is next** — 0.22.0's theme — and the mouse was withdrawn from the TUI to here
  (owner, 2026-11-21).
- **Internationalization** (en / ja / nb) and accessibility hardening across both frontends
  (`NFR-I01`, `NFR-A01…04`). *(The TUI's own hardening shipped in 0.21.0: 7 : 1 for every colour
  stikk chooses, a 60 × 15 floor so the text can be made much bigger, no italic, and one catalog
  of actions with a key line that names the keys — RFCs 059, 060 and 061. What is left here is a
  screen reader, which needs the GUI.)*
- **Report export** (`CT-02`) and the versioned `stikk-export` schema.

## Deferred design decisions (the near-term RFC queue)

From the internal design, recorded in [`rfcs/README.md`](rfcs/README.md):

| Decision | Gates |
|---|---|
| TUI/GUI toolkit | everything interactive |
| `stikk-export` schema | report export |
| action-id catalog | the keybinding config |
| change-token signal set | cache validity and external-change refresh |
| linked-library prikk backend | performance, once prikk's crates stabilize (behind the existing seam trait) |

## prikk-side dependencies stikk is waiting on

Several stikk features are gated on prikk-core changes, not on stikk effort. stikk ships degraded,
honest behavior until they land, and adopts the clean path when they do. These double as upstream
issues for the prikk project (requirement `UD-01…UD-05`):

| Dependency | prikk gap | stikk behavior meanwhile |
|---|---|---|
| `UD-01` | **retired at prikk 0.32** — messages are stored (schema 4, tag 6) and `log` enumerates a patch id and message for every patch that carries one; no author display name either way (permanent, no-clock design) | stikk supports prikk on both sides of the boundary: the commit-message prompt's copy is version-conditional, and Block detail shows the id/message list a messaged patch carries, beside the block's own patch count |
| `UD-02` | **narrowing release by release** — `verify` first; `status --format json` at prikk 0.35 and `show --format json` at 0.36 (`ASM-2`); `log`/`branch`/`tag --format json` at 0.39 and `key status --format json` at 0.41 (RFC 026) | the seam parses confined, version-gated output and refuses rather than guesses; never screen-scrapes unpinned prose |
| `UD-03` | **resolved at prikk 0.28** (was a 0.27.x defect) | Changes uses `worktree-status` directly, version-gated at ≥ 0.28; below it stikk explains rather than runs it |
| `UD-04` | the CLI panics on EPIPE | the seam drains output fully (already implemented) |
| `UD-08` | **retired at prikk 0.29** — `.prikkignore` excludes matching paths from `commit`'s walk and `worktree-status`'s untracked scan | prikk filters ignored paths before reporting them; stikk keeps its display-only untracked filter for what remains, and no longer claims files cannot be excluded |
| `UD-05` | **revised at prikk 0.28**: `0`/`1`/`2` (2 = usage error); exit 1 still covers refusal, dirty worktree and integrity failure alike | the seam classifies exit 1 by message + context; exit 2 is a stikk argument bug, surfaced as `stikk-internal` (RFC 009) |
| `UD-09` | **narrowed at prikk 0.32** (a messaged patch's *id* became enumerable via `log`), and its **content half retired at 0.36** — `prikk show <block-id\|patch-id> [--format json]` renders a patch's operations and content (RFC 021 F1; `FR-034`) | History shows block lineage + a block's state file list; Block detail lists every block's patches; **Patch detail is built** (0.9.0, RFC 035), rendering each operation from `show-report-v1` at prikk ≥ 0.39 |
| RFC 174 (prikk's JSON design) | **built in prikk 0.60.0** (letter 037): `merge-plan-v1` with `action_message`, `bundle-verify-v1`, `refusal-v1` from every JSON command with `details`, `log --after`, `--paths` and `truncated`, and additions to `verify-report-v1` | **RFC 076 (0.23.0) adopts `merge-plan-v1` and `bundle-verify-v1`** and measures the refusals. `log --after`, `--paths`, `truncated` and `details` wait for the features batch after 0.23.0 |
| RFC 172 (prikk's trust design) | **§2, D and E built in prikk 0.60.0**: `received_unadopted[]` (verify exits 0 over received history signed by an unadopted key), each patch's `author`, `recognized_by[]`. 0.61.0 builds the chain and `trust statement`, and tightens `trust maintainer add` (letter 038) | **RFC 076 (0.23.0) shows `received_unadopted[]`** in prikk's words on Verify. `author` and `recognized_by` wait for the features batch; 0.61's refusals are shown verbatim and measured by its re-baseline. **0.61.0 built the chain, `retire`, `rotate`, statements, `export` and `import`, and format 9; RFC 077 (0.23.0) adopts `keys[].defect` on the Trust screen and measures the chain's failures.** The chain, statements and the new commands wait for the features batch |
| a supported way to hold a lock in a consumer's tests | prikk's own tests use an internal helper | RFC 074 tested prikk 0.59's lock wait from stikk's side only; the live test stays open, and stikk asks prikk in its next letter |

## Releases and versioning

stikk versions independently of prikk and declares, per release, the prikk range it was validated
against — currently **`>= 0.28`, validated through `0.72.0`** (`NFR-R03`; 0.27.x dropped by owner
ruling 2026-09-04, RFC 009). A prikk newer than the validated ceiling still runs, and stikk says the
range is unvalidated rather than pretending to know it. Before a 1.0, the repository format and command surface of
prikk are still moving, so stikk stays pre-1.0 too and treats its own APIs as unstable. Changes are
recorded in [`CHANGELOG.md`](CHANGELOG.md); design decisions in `rfcs/`.
