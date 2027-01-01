# Changelog

All notable changes to stikk are recorded here. Dates are ISO-8601.

## Unreleased

**The desktop app writes, a closed branch stays closed, and stikk now works with prikk 0.72.**
In the window, every operation that needs no text typed into it now runs: a branch switch, a
merge, a seal, closing a branch and removing a trusted key, each behind the same confirmation the
terminal draws and none of them confirmable until the card has been read. **Commit, Seal, Undo
and Branch create are no longer offered over a branch you have closed** — on any prikk stikk
runs, not only the newest, because up to 0.64 a seal onto a closed branch published and reopened
it without a word. And **the adopt-key card now says what adopting a key really allows**: a
sentence stikk had shown since 0.18.0 said the opposite, and it was never true. **With prikk 0.68
and newer, stikk no longer asks you for a merge's baseline block** — prikk finds it, so the second
merge from a branch that has merged before is offered where stikk used to decline it. **And when
prikk 0.71 passes a repository whose block it could not replay, stikk shows the note prikk
attached** instead of reporting the repository sound and nothing else. **And where prikk 0.72 has
retired a repository's author key, stikk offers none of the author's operations** and says why,
instead of offering a commit prikk will refuse to sign. The version stikk has checked its output
against is 0.72; a newer prikk still runs, and stikk says its output shapes have not been checked
against it.

### Breaking

- **`stikk_core::INTERRUPTED_MATERIALIZATION` is replaced by
  `stikk_core::orient::interrupted_lead_in(routes)`** (re-exported at the crate root, as the
  constant was). prikk 0.63 reports **one** route for a checkout or switch that stopped part-way
  where 0.62 reported two, so the lead-in is chosen from how many there are — *"… then run:"* over
  one, *"… then run one of:"* over several — and both front ends draw what core chose. A caller
  that printed the constant calls the function with the routes it is about to list.
- **`stikk_core::files::Saved` replaces two functions that returned lines of text.**
  `files::saved_all_lines` and `files::saved_file_line` (and their re-exports at the crate root)
  are gone; `files::Saved::all` and `files::Saved::file` take the same arguments and return a
  `Saved`, whose lines each carry a `files::SavedLine` — `Result` or `Caution`. A front end that
  drew the vector in order drew a caution as a result whenever one came first; it now asks each
  line what it is. `Saved::cautions()` gives the caution lines alone.
- **`stikk_app::Overlay::SaveResult` carries `saved: stikk_core::files::Saved`** where it carried
  `lines: Vec<String>`, for the same reason: the card is drawn from the kinds, not from the order.
- **`stikk_core::confirm::FilePlan::rows` yields `(confirm::PlanKind, &str)`** where it yielded
  `(&'static str, &str)`. `PlanKind` is `Written` or `Deleted`, and `PlanKind::mark()` gives the
  word the terminal prints. A renderer that compared the first element with `"deleted"` to decide
  what a row was now matches on the kind, so neither front end decides a row's meaning by reading
  a word back.

- **`Prikk::merge_plan` takes `baseline: Option<&str>`** where it took `&str`. From prikk 0.68
  stikk asks for no baseline at all — prikk finds the merge base itself — so the seam passes
  `None` there and `Some(id)` below it. `MergePlan::Read` gained **`baseline: String`**, the
  baseline the plan was actually made from, and **`right_operations: Option<u64>`**, prikk's own
  count of what the adopted side holds (`None` below prikk 0.60, where the plan is text only); and
  `MergePlan` gained **`Ambiguous { message }`** for a criss-cross prikk will not choose a baseline
  for. An implementor of the seam writes all three; `NullBackend::with_merge_plan_baseline`,
  `with_merge_plan_adopting` and `with_merge_plan_ambiguous` script them.
- **`stikk_prikk::Verification` gained `not_replayed_notes: Vec<NotReplayedNote>`,** what prikk 0.71
  noted about a block it did not replay: `NotReplayedNote` carries prikk's `object_id`, its
  `object_type` (`NotReplayedObject`), `reached_by` (`ReachedBy::Received` or `ReachedBy::Nothing`)
  and prikk's own `reason`. Both words are closed sets with `as_id()` and `parse()`, so a value
  outside them is an environment error naming it rather than a guess. Empty below prikk 0.71 as a
  version fact, decided by `stikk_prikk::NOT_REPLAYED_NOTES_FROM_MINOR` and never by whether the
  field is there. `stikk_core::Checked` carries it as **`not_replayed: Vec<NotReplayedRow>`**, each
  row holding the short id, prikk's reason and which answer prikk gave, with
  `NotReplayedRow::claim()` for stikk's own sentence about it (`claim_row()` for its pieces) and
  `Checked::not_replayed_claim()` for the heading over them. A caller that built either struct
  itself fills the new field.
- **`stikk_prikk::WorktreeStatus` gained `skipped: Vec<SkippedPath>`,** what prikk 0.70 left out of
  a worktree report, with `SkippedPath` carrying prikk's `path`, `kind` and `detail`. Empty below
  0.70 as a version fact. `stikk_core::ChangesView` carries it too, and
  `stikk_core::confirm::RecordedChanges` gained **`left_out`**, the rows
  `stikk_core::left_out_by_prikk` builds from it for the Changes screen and the commit card alike.
- **`stikk_core::MergePlanView` gained `right_operations: Option<u64>`,** and
  `stikk_core::nothing_to_merge(from, into)` is the card's sentence where it is `Some(0)`. A
  front end that built a `MergePlanView` itself fills the field.
- **A commit's message is a type, and the card's counts are a list.** `stikk_core::commit_preview`
  takes a `&stikk_core::CommitMessage` in place of a `&str`, and
  **`stikk_core::commit_confirm_and_execute` no longer takes a message at all** — the token carries
  the one the card showed, so what prikk records cannot differ from what the reader confirmed. A
  `CommitMessage` is built with `CommitMessage::new(&str)`, which answers `None` for text that is
  blank once trimmed.
- **`stikk_app::RequestKind` carries the message on the preview, not on the execute.**
  `RequestKind::CommitPreview` gained `message: stikk_core::CommitMessage` and
  `RequestKind::CommitConfirmExecute` lost `message: String`, following the seam above: the
  sentence is typed once, shown on the card, and carried to prikk by the token.
- **`stikk_core::ConfirmationSummary::records` replaces a commit's counts.** `CountKind` loses
  `Renames`, `Modified`, `Missing`, `Untracked` and `Unsupported`; `ConfirmationSummary::rename_note`
  and `stikk_core::RENAMES_ALSO_COUNTED` are gone. A commit's card now carries
  `Option<RecordedChanges>` — a `Vec<RecordedChange>` of `New`, `Changed`, `Deleted` and
  `Renamed { from, to, also }`, plus what the commit will not record and what stikk has not
  measured. `also` is a `RenameAlso`: `Nothing`, `Content`, `Mode` or `ContentAndMode`, built from
  prikk's own `content_changed` and `mode_changed`, and drawn **on the rename's row**
  (*"renamed a.txt → b.txt — its content changed too"*) rather than beside it — a commit's
  `declaration_notices` carry only declarations prikk will **not** author as renames, which are
  warnings, and what a rename records is not one. `Nothing` covers both *prikk says unchanged* and
  *prikk says nothing*, and draws neither claim. A front end that worded the five count kinds words
  the four changes instead; `CountKind` keeps `Patches`, `Written` and `Deleted`, which seal and
  other cards still use.

- **`stikk_model::CurrentBranch` has a fifth variant, `Closed(RefName)`.** prikk 0.66 names a closed
  branch on its `branch list --all` row, so the current branch's state is read rather than inferred.
  A caller matching the enum exhaustively adds an arm; it is a branch, with a name, that is closed —
  for most questions it is answered as `Branch` is.
- **`stikk_prikk::Prikk` gained a required method, `trust_remove_plan`.** It runs
  `trust maintainer remove --key-id <id> --plan-only`, which writes nothing, and returns
  `stikk_prikk::RemovalPlan` — `Read(Vec<String>)` with prikk's own lines, or `Unavailable` below
  prikk 0.61. An implementor of the seam writes it; `NullBackend::with_trust_remove_plan` scripts it
  in tests.
- **Seven structs and one enum variant gained fields**, so a caller that builds one from a literal
  names them: `stikk_prikk::Verification::closed_branch_set_aside`,
  `stikk_core::verify::Checked::set_aside` (both carrying what prikk set aside on a closed branch,
  from prikk 0.66), `stikk_core::trust::TrustWriteResult::also_trusted_as`,
  `stikk_core::trust::TrustWriteResult::stikk_said` and `stikk_app::Overlay::TrustResult::stikk_said`
  (stikk's own sentence about what a trust write allows, drawn in stikk's voice and never under
  prikk's label), `stikk_model::Readiness::author_retired` (prikk 0.72: this repository retired its
  author key — deliberately beside `Capability`, which a retirement does not change),
  `stikk_prikk::QueuedPatch::author` (`stikk_prikk::QueuedAuthor`: prikk's judgement of the patch's
  author signature, `NotReported` below prikk 0.60),
  `stikk_core::confirm::ConfirmationSummary::unsound` (the queued changes prikk does not call
  sound, which the seal's card draws) and `stikk_core::orient::OrientationView::retired_author_key_id`
  (the id prikk gave for a retired author key, `None` when none is retired). **`stikk_core::verify::SetAsideRow`
  carries `message` alone**: prikk's sentence already names the record, the key and the closed
  branch, so `reff`, `object_type`, `object_id` and `key_id` are gone from the row a front end
  draws — `stikk_prikk::ClosedBranchSetAside` keeps every one of them, and the seam still reads the
  shape prikk promised.
- **`stikk_core::orient::SigningClaim` gained `AuthorRetired`**, so a front end that matches the
  claims exhaustively names it: stikk's claim that **this repository retired the author key**, said
  on the signing line after what the two keys themselves say. The enum carries no
  `#[non_exhaustive]`, which is deliberate — a front end that drew every claim but one would say
  less about the session than core knows, and the compiler is what stops that.
- **The window's catalog gained `Say::SigningAuthorRetired` and `Say::ConfirmUnsoundWord`**, so a
  build that matches the catalog exhaustively names them. The first is a bare `{sentence}`, filled
  with what `stikk_core::author_retired_sentence` composed, as `Say::Interrupted` already is: core
  owns the words, and the window does not keep a second copy of them. The second is prikk's label
  over prikk's own word for a queued change it does not call sound.
- **`stikk_app::Effect::Scroll` carries how far, and the catalog has two more keys.**
  `Effect::Scroll` gained `by: stikk_app::Step` — `Row`, `Page` or `Edge` — so a front end that
  moved one row per effect now asks the step what to move. `Step::Page` is *as much as the reader
  can see, less one row*, and the front end turns it into rows or pixels, as it already turns
  `Row` into them; the program does not know a page's height and does not pretend to.
  `stikk_app::Intent` gained `Page(Direction)` and `Edge(Direction)`, and `stikk_core::Key` gained
  `Page` and `Ends` for the catalog's `app.page` and `app.ends`. **`stikk_core::Action` gained
  `by_name: bool`**, false for the three entries that are keys rather than operations —
  `app.move`, `app.page` and `app.ends` — so `actions::matching` no longer offers the palette a
  row that does nothing when it is chosen; a caller building its own `Action` sets it `true`.

- **`stikk_prikk::BlockRow` gained `parent_block_ids: stikk_prikk::ParentsNamed`** — the blocks
  prikk says this one was made from, from prikk 0.57 (`stikk_prikk::PARENT_BLOCK_IDS_FROM_MINOR`),
  and `ParentsNamed::NotReported` below it. **The band decides the read, never the key's absence**:
  at or above it a missing `parent_block_ids` is an environment error naming the field, and a list
  whose length disagrees with `parent_count` is refused naming both numbers. An implementor of the
  seam writes the field; a fixture that makes no claim about parentage writes `NotReported`.
- **`stikk_core::made_from(&BlockRow) -> stikk_core::MadeFrom`** is the one place that answers
  *which block was this one made from*: `Root`, `One(id)`, `Merge(ids)` or `NotReported`. Every
  caller that used to look at the row below a block in the list asks this instead.
- **`stikk_core::DEEPER_THAN_STIKK_LOOKED` is replaced by `stikk_core::parents_not_reported()`.**
  The old sentence was about stikk's own reading of the list; the new one is about the prikk in
  front of the reader, and builds its version from the band constant.
- **`stikk_app::CompareSource::PreviousInHistory` is `CompareSource::MadeFrom`**, and its heading
  is *"this block, against the block it was made from"*. A front end matching the variant renames
  it; nothing else changes there.
- **`stikk_core::NOTHING_BEFORE_IT_TO_COMPARE`, `stikk_core::A_MERGE_HAS_NO_ONE_BLOCK` and
  `stikk_core::nothing_made_from_to_compare()`** are what `d` says when there is no one block to
  compare with — a root, a merge, or a prikk that does not name parents. They are constants in core
  so that both front ends say the same words.

### Added

- **Page Up, Page Down, Home and End, in both front ends** (RFC 082 Handoff B). A long text — a
  card, a patch, the merge plan, a bundle, Changes, Verify's report — is crossed a page at a time,
  and reached end to end in one press. **A commit card recording ten thousand changes took 9,994
  presses of `↓` to read to its end**, which rule 8 asks for before it can be confirmed; `End`
  does it in one, measured through the terminal's own draw. **On a list they do nothing**: its rows
  are walked, and there is nothing to read past. **In a prompt, `Home` and `End` belong to what is
  being typed**, and the page keys still move the card under it. Both shortcuts sheets and the
  guide's key reference teach them, from the catalog, as they teach every bound key.
- **`stikk_core::not_on_this_branch`** answers which sentence an undo shows when the ref is not
  the branch the repository is on: `NOT_THE_CURRENT_BRANCH`, or `CURRENT_BRANCH_NOT_NAMED` when
  prikk names no current branch. `stikk_app` reaches that check before `undo_preview` does, and
  now asks core what to say rather than repeating the choice.
- **The desktop app writes.** Every operation that needs no text typed into it now runs from the
  window: switching a branch, merging, sealing, closing a branch and removing a trusted key. Each
  one draws the same confirmation the terminal draws, from the same facts — what it acts on, what
  it will write, what it consumes, which key will sign and what cannot be undone — and **Confirm
  cannot be pressed until the card has been read to its end**, with the reason written beside it
  rather than left for the reader to guess. Going back is a control of its own, and a card that
  asks for a name typed back has a text field for it. The operations that take a message or a path
  are still the terminal's, and the window says so on their cards.
- **A seal still asks twice in the window, as it does in the terminal**: the confirmation, then the
  acknowledgement that the seal will run with no audit — a checkbox the keyboard reaches, unchecked
  when the card opens, which a click and the catalog's own key check by the same path. `Enter`
  seals nothing until it is checked.
- **Eleven result cards in the window**, each showing what prikk said, verbatim and labelled as
  prikk's: the patch a commit recorded, the block a seal sealed, what a switch wrote — **with
  prikk's two streams kept apart**, so a note about the route it took is never read as part of the
  result — a merge, an import, an export, a branch or tag written, a branch closed, a trusted key
  changed, a file saved, and an undo, including one that stopped part-way, which says whether any
  file had been changed before it stopped.
- **The security event a window draws, and the one card it will not let you dismiss with `Enter`**:
  when two different public keys claim one id, the card shows both keys whole, side by side under
  their own labels, and `Esc` is the way out. There is nothing on it to approve.
- **stikk now validates prikk 0.71**, and 0.63 along the way. The whole real-binary suite runs
  against every ceiling this release raised to: 122 cases at each of 0.63 and 0.62, 153 at each
  of 0.70, 0.68 and 0.67, and 157 at each of 0.71 and 0.70, with the floor still at 0.28
  throughout. Two of those cases are a delivery no shipped prikk can make: the block that does not
  replay is sealed by a **sender** built from prikk 0.71.0's own source with its test-support
  feature, and every receiver step runs the published binary, as a user's would. prikk 0.63 makes the trust
  chain's anchor, so every repository its `init` makes is a **format-10** one and prikk 0.62 and
  earlier refuse to open one; stikk already says what that refusal establishes, in prikk's own
  words.
- **Verify says how many warnings prikk printed that stikk doesn't show.** prikk 0.63 counts every
  kind of warning it printed, and leaves the verdict sound. stikk draws two of those kinds itself
  (the temporary files an interrupted write left); for the rest it now says how many there were
  and names prikk's own command for reading them, instead of showing a sound verdict with nothing
  beside it.
- **The remove-key card says what prikk says the removal would stop** (prikk 0.61 and above). prikk
  has been able to print a removal's plan since 0.61 — how many objects would stop verifying and of
  what kind, the refs that hold them, and from 0.66 **which branches writers will then refuse to
  build on** — and stikk showed a hedge in its place for five releases. The plan is run before the
  card asks, writes nothing, takes no lock, and its lines are drawn verbatim; the old *"If this key
  sealed blocks in this repository, Verify may begin to fail"* is not drawn beside a count, and
  stays word for word below 0.61. **A plan prikk refuses leaves the card with prikk's words and no
  way to confirm**: a removal prikk cannot describe is not one to confirm blind.
- **What prikk sets aside is listed under a sound verdict** (prikk 0.66 and above). A record only a
  closed branch reaches, signed by a key that does not count here, does not fail prikk's verdict:
  from 0.66 prikk reports it and exits 0. Verify now lists each one as **prikk's own sentence**,
  which names the record, the key that signed it and the closed branch that reaches it, under a
  heading that says what the list is. **The verdict above it is prikk's, unchanged.**

### Changed

- **An unavailable button in the desktop app is Snora's own, with a slash on it.** Snora 0.77
  draws a control that cannot be pressed with a slash through it and keeps a button the same width
  whether it can be pressed or not, so stikk no longer paints a look of its own over it: the one
  place in the window that said what an unavailable control looks like is gone, and what a reader
  sees is the toolkit's answer, the same in every app that uses it. The slash is what carries the
  3.38 : 1 the window's own rule asks of the box.
- **The desktop app's text fields can be seen.** The field has an edge a reader can find and a
  hint that meets contrast against the paper it sits on, at every preset and both window sizes.
- **The window's writing direction is named in one place.** `stikk_gui_design::direction()`
  answers it, and every control that needs to know asks there -- the line rule 13 will change when
  the interface speaks a language that is written right to left.
- **Tab in the desktop app is Snora's, one press moves focus one stop, and the ring goes round.**
  The window asks nothing about Tab any more: Snora answers it inside the view, before the key
  reaches the program at all, and from Snora 0.78 the first control in a card follows the last, so
  Tab never leads into nothing. **A card's own text is a stop when the card opens** -- which is
  where Enter reaches the program, and the whole of what *a confirmation is confirmed by Enter on
  its text* means -- and after the first Tab every stop is a control, so Enter presses the control
  a reader walked to. Measured in a real window on both sizes, over every screen and every card a
  repository can reach: the ring of each card, in order.
- **A word too long for its line is broken inside the word, and shown whole.** Every text the
  window draws wraps that way now. A path, a 64-character key or a block id is one word, and a
  word longer than its row used to be cut against the edge of whatever drew it: in the ref
  picker's cursor row, four of six measured drawings cut the name, and a path cut in the middle
  reads as a complete path and is not one. Nothing is shortened and nothing is hidden -- a long
  name takes another line. Prose is laid out exactly as it was.
- **The desktop app no longer credits your desktop with a choice it did not make.** Orientation's
  row said *"following this desktop's own setting"* whenever stikk's own configuration named no
  theme -- including when the desktop had no preference, could not say, or could not be reached at
  all, which is what happens where there is no desktop portal to ask. It now says *"because this
  desktop hasn't asked for light or dark"* in that case, and keeps the old sentence for a desktop
  that did answer. A desktop that asked only for more contrast is still named as having asked for
  that.
- **Where this repository has retired its author key, stikk offers none of the author's
  operations** (prikk 0.72, format 12). prikk leaves a retired key *usable* — it verifies what it
  signed, and the repository still trusts it — so nothing about the key itself says the key is
  finished; what it will not do is sign anything new. Commit, and every other operation that signs
  as the author, is therefore withheld with one sentence that names the key and says prikk makes a
  new one outside stikk. Up to this release stikk offered the commit and prikk refused it after
  the card had been confirmed.
- **The seal's card names every queued change prikk does not call sound.** prikk judges each
  queued patch's author signature and seals them all anyway — the person who seals decides — so
  the card is the only place that decision can be informed. For each such change it shows prikk's
  own word (`unverifiable`, `invalid`, `unreadable`, `retired`, or no author key at all) under
  prikk's label, and one sentence of stikk's for what the word means; a queue prikk calls sound
  says nothing about signatures at all. prikk has reported this since 0.60, measured rather than
  taken from its changelog; below 0.60 stikk says nothing, because prikk says nothing.
- **stikk shows prikk 0.72's verdict on a tracked file replaced by a folder, which is now sound.**
  Where 0.71 failed the repository with a stage failure, 0.72 passes it: nothing was damaged, and
  the path is still listed as changed with prikk's own *“tracked path is not a regular file”*
  beside it. stikk draws each version's answer as prikk gives it.
- **Over a checkout or switch that stopped part-way, stikk says the one command that finishes
  it.** prikk 0.63 names one, where it used to name two that did not always finish the run — so
  Orientation now says *"… then run:"* above a single command, and *"run one of:"* only where
  prikk really gives a choice.
- **A Switch over a stopped run says the stopped run.** Asked to switch to the branch you are
  already on, stikk used to answer *"this is already the current branch."* — true, and the one
  thing not to act on, because that very switch is what finishes the stopped run. stikk now shows
  prikk's own way out for every target.
- **Merge refuses while a checkout or branch switch has stopped part-way, as Commit, Undo and
  Switch do, and names prikk's command that finishes it.**
- **With prikk 0.68, a second merge from a branch that has merged before is offered.** stikk used
  to decline it: finding a baseline past a merge block was more than stikk's own reader could do,
  so it said so and named the prikk command that takes a baseline you choose. prikk 0.68 finds the
  baseline itself, and stikk shows the one prikk planned from. **Two branches that have each
  merged the other** are planned and offered too, where prikk can prove a baseline; where it
  cannot, stikk says so in prikk's own words, with no Confirm. **Below 0.68 nothing changed**,
  except the sentence: it no longer says prikk does not report which blocks a merge joined — prikk
  has reported them since 0.57, and the limit was stikk's own reader.
- **A merge that would bring nothing in is no longer offered.** stikk showed prikk's plan, offered
  Confirm, and prikk then refused the merge: *"has no patches to adopt since baseline …"*. The card
  now says *"<from> holds nothing <into> lacks, so there is nothing to merge."* before it asks
  anything, from prikk's own count of what the adopted side holds.
- **With prikk 0.68, the remove card says once that a key stays trusted under its other id.** prikk
  0.68's own removal plan says it, among the lines the card already shows, so stikk's notice beside
  them said one fact twice. Below 0.68, where prikk's plan says nothing about the other id, stikk's
  sentence stays. What the removal *stops* is unchanged at every version.
- **When prikk 0.70 leaves a path out of a worktree report, stikk says so.** A repository made
  inside your worktree has its own `.prikk`, which prikk never reads and never commits: the Changes
  screen and the commit card now list it under **Left out by prikk**, with prikk's own sentence
  about it, in both front ends. Its other files are ordinary changes, as before.
- **When prikk 0.71 passes a repository but notes a block it did not replay, Verify shows the
  note.** From 0.71 prikk no longer fails the verdict over a block whose state root its own patches
  do not produce when nothing you have reaches that block: it passes the repository and attaches
  one note about the block instead. stikk read only the lists it already knew, so Verify said
  *"prikk reports this repository sound"* and nothing else — the one thing prikk had said about
  that block was dropped. Verify now heads those blocks *"N block(s) that don't replay, which
  nothing local reaches. prikk notes them and doesn't count them against the verdict."* and, for
  each, says whether **received history** reaches it or **nothing** does, with **prikk's own reason
  under prikk's label**, whole. At prikk 0.70 the same repository fails its verdict, and there is no
  note to show.
- **Adopting a maintainer key lets its holder seal onto, and close, this repository's branches —
  and the card now says so.** Since 0.18.0 stikk's adopt card ended *"It cannot move one of your
  branches."*, and the glossary, the guide and the key-trust gloss said the same in their own
  words. **That was never true.** The sentence came from prikk's own earlier note; prikk withdrew
  it in 0.65 as a wording that never matched what prikk did, and measured the behaviour on 0.64 to
  show nothing had changed. stikk measured it too, against both 0.64 and 0.65, before writing the
  new sentence: a second maintainer key, adopted in a test repository, sealed onto a branch and
  closed one. The card now reads *"From now on this repository accepts what this key signs: its
  seals, and its changes to branches, closing them included. Adopt only a key whose holder you
  trust with that."* If you adopted a key on an earlier stikk believing the old sentence, the key
  could always do this; nothing about your repository changed, only what stikk tells you.
- **Commit, Seal, Undo and Branch create are not offered over a closed branch, on any prikk.**
  stikk never closes the branch you are on, but `prikk branch close` can — and then stikk used to
  offer every writer anyway and show prikk's refusal after you had confirmed. Worse, **up to prikk
  0.64 the seal was not refused**: it published, and reopened the branch, with nothing said. So a
  branch you closed could come back open carrying new work. stikk now says why the action is
  unavailable before anything is armed, and names the way out — switch to an open branch, and from
  prikk 0.65 `prikk branch reopen <name>`, which stikk does not run for you. Creating a branch over
  a closed one's name says which it is, instead of prikk's *already exists*. A switch to a closed
  branch was already refused, and that decision now lives beside these.
- **Closing a branch says how to open it again**, on prikk 0.65 and above: the card ends
  *"`prikk branch reopen` opens it again"* where it used to say the branch is *recoverable*. Below
  0.65 it says what it said, because there is no command to name there.
- **A `.prikk` that is a symbolic link is reported as what it is**: where the repository is, not a
  refusal of what you asked for. prikk 0.65 says so in words stikk can read — *".prikk is a
  symbolic link … use the directory itself"* — and `extract`, which reads prikk's refusal
  documents directly, now agrees with every other screen about the same folder at 0.64 too.
- **The validated prikk range is now 0.28 through 0.71**, checked against the released binaries rather than
  their changelogs. 0.71's one change that reaches what you see is above: the note prikk attaches to a
  repository it passes but could not replay a block of. prikk renamed some of its refusal codes, and
  gave a new code to a repository whose format it can't read. Neither changes what you see: stikk
  shows each refusal's own message, and still knows a format your prikk can't read by prikk's
  sentence, which 0.71 kept, so it still tells you to install a newer prikk. Of 0.66 to 0.70's changes, the ones that reach what you see are above; **three of
  0.64's reach it too, and stikk needed no new screen or sentence for any of them.** **A file whose mode you changed is a
  change**: make a committed file executable and the Changes view lists it, with prikk's own words for why —
  *"tracked file mode differs from the baseline (now executable)"* — and Commit records it. prikk 0.63 called
  that same worktree clean. **A declared rename of a file you have made private no longer claims its mode
  changed**, because prikk now reports what its commit would actually record. And **a checkout that stopped
  part-way names the exact command that finishes it**, the `--patch-materialize-delete` form included, which
  stikk shows exactly as prikk writes it. A stale entry in prikk's commit index that `commit` would read again
  is a warning rather than a failed verdict, and it is counted among the warnings Verify says prikk printed
  without stikk drawing them.
- **`q` closes the card that says a file was saved**, as it closes every other result card. It
  stayed open because the card was carried in beside the prompt that asks where to save, and the
  program still treated it as one taking typed text: `q`, `?`, `:`, `j` and `k` all did nothing on
  it.
- **The card that says a file was saved marks its cautions as cautions.** The sentence about what
  was written and any caution beside it — prikk replayed the files from the start of history, say —
  are now two kinds of line rather than a list whose last entries happened to be warnings, so
  neither front end decides what a line is by counting rows.

- **A commit's confirmation says what it records, file by file.** It used to summarize the
  worktree in counts — *"2 modified, 1 untracked, 1 missing"* — which were prikk's words for the
  folder rather than stikk's for what the commit does, included kinds whose number was zero, and
  counted one declared rename three times (as a rename, a missing file and an untracked one). The
  card now lists every change the commit records, in stikk's own words: *new*, *changed*,
  *deleted*, and one *renamed* row for a declared rename, because prikk records one rename. What
  the commit will not record, and any kind stikk has not measured against a real prikk, are listed
  under labels of their own, so nothing under *Records* is a guess. **Nothing is clipped**: a long
  list scrolls, and Confirm stays unavailable until it has been read to the end.
- **A commit's confirmation restates the message you typed.** It did not show it at all: a reader
  typed a sentence, the card asked them to confirm the commit, and the sentence they were
  committing was not on it. It is drawn under what the commit will do, in the field a tag's card
  already used.
- **Both front ends draw a commit's declaration notices again.** A notice about a declared rename
  prikk will not author was drawn inside the block that drew the counts, so a commit — which now
  fills no counts — would have drawn none of them.
- **A closed current branch is said to be closed.** prikk 0.66 names a closed branch on its own
  `branch list --all` row, and stikk reads the current branch's state from that row rather than
  inferring it.
- **The desktop app follows a desktop that asks for more contrast.** The window already followed
  the desktop's light-or-dark setting; a desktop whose accessibility setting asks for **more
  contrast** was not heard at all, so a reader who had asked their whole system for stronger
  contrast got the ordinary pair until they found stikk's own setting. The window now reads both,
  through its toolkit, and raises itself to the high-contrast pair when the desktop asks — **only
  where the configuration left the level open.** A `theme` you have set in stikk's configuration
  still decides, exactly as a `theme` of `light` or `dark` still decides over the desktop's scheme,
  and Orientation says which of the two is deciding and whether the desktop asked for more
  contrast. The window asks the system **once**, through one reader, where it used to ask twice
  through two.
- **The focus ring around a control in the window stands clear of it.** The toolkit the desktop
  app draws with now sets the ring's gap from the ring's own width, so the ring sits 4 px from the
  control it marks in the ordinary pair and 5 px in the high-contrast one, where both used to sit
  at 2 px. The ring is the same colour and the same width as before; it no longer touches what it
  is marking. **The tick on a confirmation's checkbox is drawn from the toolkit's own font**, so it
  looks the same on every machine instead of taking whatever the system font had.
- **A release starts only from a commit already on `main`.** A version tag on any other commit — on
  a branch that never landed, or on a local commit that only looks like the one that did — is
  refused before anything is published, in a sentence that names the commit, and the tag is left
  exactly where it is: moving or deleting a tag is the owner's act. (For contributors: nothing a
  release produces changes. `release.yml`'s `guard` and the weekly release trial read the rule from
  one script, `.github/scripts/tag-on-main.sh`, which has a test of its own in CI; and the release
  document now records what guards each publishing environment — a deployment rule that admits only
  version tags, and `main` for the AUR — with the read-only commands that show it.)

### Fixed

- **Undo put back more than the block its card named, where prikk's list leaves blocks out.**
  stikk took the row below a block in `prikk log` to be the block it was made from. prikk's letter
  056 shows that list can skip blocks: in its case 3 a receiver's list is `Z3, M, Y1, W`, the row
  below Z3 is the merge three blocks older, and undoing Z3 planned `Z1.txt`, `Z2.txt` and
  `Z3.txt` — measured against prikk 0.72. It takes the block prikk names now, so the plan is
  `Z3.txt` alone. **Below prikk 0.57, where prikk names no parents, undo declines and says so**,
  instead of calling the block the first on its branch.
- **`d` compared more than its heading said, for the same reason.** With nothing marked it
  compared the row below the block, under the words *"the previous block in this ref's history"* —
  true of the list and not of the block. It compares the block prikk says this one was made from,
  **whether or not that block is in the loaded list**, so the banner *"the previous block is not
  in the loaded history"* is gone. On a root, on a merge and below the band it compares nothing and
  says which of those three it is.

- **A trust change is confirmed against the keys its card showed, and a result that changed nothing
  says so.** A card listing this repository's trusted keys could be confirmed long after it was
  drawn, and nothing between the card and the write looked at the list again: the check stikk makes
  there covers branches, tags, the queue and the current branch, and trust is in none of them. So a
  key adopted, removed or retired by another process in between was simply written over. Removing
  an id another process had already removed left prikk answering *"nothing to do: … (it was
  removed)"* under a card headed **Trust changed**, with *"Open Verify to see what it says now."*
  beneath it pointing at a change nobody had made; adopting a key another process had just adopted
  under the same id said *"Adopted <id>. This repository now trusts 2 maintainer keys."*, and neither
  sentence was true of that confirmation. **stikk now re-reads the trusted keys just before the
  write** — every key's id, public key and the defect prikk marks it with, in prikk's order — and
  where they are not the ones the card listed, **nothing is written and prikk is not even asked**:
  the card says *the trusted keys changed since this was last previewed*, and offers a fresh
  preview. **The heading a finished write carries is now decided by stikk's own two readings of the
  list**, never by prikk's words: *Trust changed* where the list differs, **Trust unchanged** where
  it does not — and where nothing changed, stikk adds nothing of its own beside prikk's lines. **An
  adopt that added nothing no longer says it adopted**: prikk reports whether its call is what added
  the key, and the result says *<id> was already adopted* where it was not. **And neither sentence
  is shown as prikk's any more**: from prikk 0.56 an adopt answers in data and prints nothing at
  all, so what stikk counted from that answer no longer stands under *prikk reported* — the card
  says it in stikk's own voice, which is whose it is.
- **A key already trusted here is not adopted a second time under another id, and a removal of one
  of two ids says what it really does.** prikk accepts the same public key under two key ids. A
  repository that held one that way was told, on removing one of them, *"prikk will no longer accept
  this key's signatures"* — **which was untrue**: prikk went on accepting what the key signed under
  the other id, and a reader who removed a key because they no longer trusted its holder was left
  believing it was gone. stikk now adopts a key under one id, and says, where a repository already
  holds one twice, which id already carries it. **Where one is held twice already, the remove card
  says what is true of the id**: *prikk will no longer accept what was signed under this id here*,
  which from prikk 0.66 adds *and will refuse to build on history signed under it*. A notice beside
  it names the id that stays trusted — *what it signs under that id still counts*. The result
  repeats that notice above prikk's own lines, decided from the list re-read after the write.
  **Both halves were measured at prikk 0.66 and 0.67 before either sentence shipped**: prikk's plan
  counts what the removed id signed and `prikk verify` faults exactly those objects, while a block
  sealed afterwards under the surviving id is counted by prikk's own report as sealed under it, with
  no finding against it.
- **The key ids stikk accepts are the ones prikk accepts.** A key id of a shape prikk refuses —
  anything but ASCII letters, digits, `-` and `_`; longer than 128 bytes; a Windows device name such
  as `CON` or `COM1`; or, from prikk 0.61, a fingerprint-shaped id belonging to another key — was
  carried through to prikk and came back as prikk's refusal. Each is now refused before the write,
  in one sentence, with the prompt left open to correct. The fingerprint-shaped refusal is the
  *last* of them: where that id is one this repository already trusts for **another** key, the
  reader is owed the security event and not a remark about the id's shape, so *Two keys, one id* —
  which names both public keys — is what the card says instead.
- **A `.prikk` that is a regular file now reads as a fault about where the repository is**, as a
  symbolic-link `.prikk` already did. prikk 0.66 began saying so in words — naming what it found,
  and telling you to move the file, never to delete it — and stikk showed that under the heading
  for what the command did instead.
- **Past 65,535 rows, the terminal would confirm a card it had never drawn to the end.** The card
  that could reach that in a released stikk is **an undo**: its plan lists every file it will put
  back or remove, never clipped, so undoing a block of more than 65,535 files could be confirmed
  with `Enter` while the last of them had never been on screen — and **no key could reach them**.
  The card's foot still said *"read to the end to confirm"* while the program had already recorded
  it as read. **The same ceiling held every long screen**: History, the Queue, Changes, Compare,
  Trust, Verify, Block detail, the merge plan, a bundle and a patch all reach their last row now.
  Every row count the terminal keeps is a `usize`, each surface's rows are drawn by slicing rather
  than through a `u16` scroll, and **whether the last row is on screen is decided once per draw**,
  by the drawing, and read by both the foot line and the program — so the two cannot disagree
  again. The commit card's own list of changed files is new in this release, and it is held to the
  same rule.

## 0.23.0 — 2026-12-04

**stikk now works with today's prikk (0.62), and shows more of what prikk says, in prikk's own
words: on Verify, the Trust screen, Merge plan and Bundle. The *"window too small"* notice is now
a stop.** The version stikk has checked its output against is 0.62 — the one anybody installing
prikk today gets — and everything those prikk releases changed in what stikk shows reaches the
reader as prikk's own words. A newer prikk still runs, and stikk says its output shapes have not
been checked against it.

### Added

- **stikk now validates prikk 0.62.** The whole real-binary suite runs against it, at 0.62 and at
  0.60. Every repository prikk 0.61 and later makes is a format-9 one, and stikk's commits, merges,
  bundles and trust writes were measured on those.
- **The Trust screen says when prikk marks a trusted key as defective, in prikk's words.** prikk
  0.61 refuses to adopt a key under a fingerprint-shaped id that is not that key's own, and marks
  the ones an earlier prikk stored. stikk shows prikk's own sentence beside such a key — which a
  reader needs, because the id looks like a fingerprint of the key under it and is not. **The key
  stays listed:** prikk still trusts it, and hiding it would be a second untruth.
- **Verify shows the temporary files prikk warns about.** prikk 0.61 reports the files an
  interrupted write left beside their destinations, and leaves the verdict sound. stikk says how
  many of each kind, each file's own path, why prikk could not judge the writer where it could
  not, and that **nothing is lost** — with prikk's own way out named as words
  (`prikk doctor --remove-stale-temps`, planned first). stikk offers no action: removing files
  inside `.prikk/` is not stikk's to do.
- **Verify says what prikk found wrong with publication trust.** prikk's failed condition for it
  says only *"repository has publication-trust issues"*; the finding itself — a damaged trust
  chain, a block signed after its signer was retired — is beside it, with prikk's own code and
  sentence, and now reaches the reader.
- **A format the prikk in use does not read says so.** prikk answers `unsupported format
  version: 9` and nothing else, which leaves a reader unable to tell whether anything is wrong with
  their repository or their prikk simply does not read it. stikk now names what that refusal
  establishes — this prikk does not read this format, and a newer prikk having made it is the
  usual cause — and the two ways out, while keeping prikk's own words. **It claims nothing about
  the repository itself:** prikk refused at open, before reading anything, so nothing has checked
  it.
- **stikk now validates prikk 0.60.** The whole real-binary suite runs against it, at 0.60 and at
  0.59.
- **Verify says what prikk attached to a sound verdict.** From prikk 0.60, history this repository
  received and has not adopted a key for is no longer a failed verify: prikk reports it beside a
  sound verdict. stikk shows it — a count, and prikk's own sentence for each — so *"this
  repository is sound"* is never the whole story over history nothing has verified. Below 0.60
  prikk fails the verdict and stikk shows the failure, as before.
- **Merge plan shows prikk's own next step**, and **Bundle shows prikk's note** that a bundle
  which verifies is not a bundle that is trusted. From prikk 0.60 both screens read prikk's JSON
  rather than parsing its text for the verdict; below it the text reader is unchanged.
- **stikk now validates prikk 0.59.** The whole real-binary suite runs against it.
- **`stikk_core::text` is the two rules for text stikk did not write.** `inert` (prose) and
  `identifier` (a path, a ref, an id) were `stikk-tui`'s, and the desktop app had written the same
  two over the same escape table; one module is one answer. `stikk-tui` re-exports them, so its own
  API is unchanged and no caller moves. `compose`, which renders a sentence core returns as pieces,
  moved with them.
- **A `zoom` setting, which both front ends know.** `zoom = 100 | 115 | 130 | 150` in the
  configuration file: the desktop app's text size, remembered between launches. **The terminal reads
  it and ignores it** — it has no zoom — which is the point of its being a key both know: neither
  front end warns about the other's setting.
- **stikk can write one setting back into the configuration file**, for the first time
  (`stikk_state::config::remember`). It changes **one line** and keeps every other byte of a
  user-authored file: comments, blank lines, spacing, order, and a key a newer stikk will know. The
  write is atomic, the file is re-read immediately before it, and the set of keys it can touch is
  closed (`theme` and `zoom`).
- **At prikk 0.59 and above, switching to a branch whose queued work the switch would overwrite is
  refused with prikk's own words — and stikk offers to seal that work first.** prikk 0.59 refuses
  that switch itself, before anything is written, and names the seal that keeps the files; stikk
  shows prikk's sentence and offers its own Seal for the branch prikk named, with the usual
  confirmation. Below 0.59 stikk's own refusal stays, because there prikk overwrites the files
  instead of refusing (on prikk 0.58 the switch succeeds and the queued file is gone from the
  worktree).
- **The same for merging and importing** into the branch the repository is on: prikk's refusal
  names the branch whose queue holds the work, and the offered seal is for that branch.
- **The desktop app draws its cards**: the action list, the command palette with the one text
  field this app has, the ref picker, a refusal, *stikk stopped*, the session's refusals, and the
  read-only cards (loading, the background operations, and what `commit` would refuse with its
  declarations). Every word is the terminal's, and **each card's focus starts where its kind asks**
  — on the list for a card you choose from, so `Enter` reaches the row; on the way out for a card
  you read, so a key pressed after something went wrong does not run a step.
- **Four more entries the desktop app offers by name**: *Follow the desktop's light or dark
  setting*, *Use the light theme*, *Use the dark theme* and *Use high contrast*. Each writes the
  `theme` key both front ends already read, so a preset chosen in the window is the one the
  terminal reads next time — and **once a preset is chosen the desktop's own changes no longer
  override it**, until *Follow the desktop* gives the decision back.
- **The desktop app's palette offers the entries the window itself has**, which is the only way
  to the theme's chooser — those four entries have no key, by design. The program is given a front
  end's own entries once, lists and filters them beside the catalog's own, and hands back the id of
  the one chosen; it never runs one, and an id it was not given never comes back out. A terminal
  gives it none, and its palette is unchanged row for row.
- **The shortcuts sheet teaches every key the window answers to**, which now includes `Ctrl +`,
  `Ctrl −`, `Ctrl 0` and `F6` (with `Shift F6` to go back). It was built from the shared catalog
  alone, and taught none of them.
- **Every sentence whose choice is a claim about the repository is decided in `stikk-core`**, and
  each front end only words it. Fifteen decisions moved: the signing line's thirteen claims,
  whether this prikk reports renames, the bundle's three import claims, where a block's patch
  messages belong, which warning the untracked filter points at, what an empty Changes screen
  means, whose words the queued-elsewhere warning is, whether any verify condition failed, what a
  verify run in flight is showing, what Compare compares, whether a trust list can be written to,
  which ref a History mark belongs to, the Changes headline, whether prikk reported a refusal
  verdict, and how many files an import would change. **Each front end matches every decision
  exhaustively**, so a claim added to one is drawn by both or compiles in neither.

### Breaking

- **`stikk_tui::handle_key` takes a third argument, `stikk_tui::Drawn`** — what the last frame
  drew. `Drawn::Shell` is every frame that drew a screen, and `Drawn::TheNoticeAlone` is a window
  too small to draw one, where every key but the ones that quit now does nothing (RFC 073). A front
  end gets the value from `stikk_tui`'s own renderer; a caller that drives the key function itself
  passes `Drawn::Shell` to keep what it had. **`Drawn` is new at the crate root**, re-exported
  because `handle_key` takes it.
- **`stikk_tui::overlay::render` takes the palette's rows**, before the palette's colours: the
  program decides what the command palette lists (`stikk_app::App::palette_matching`), and the
  terminal's renderer draws that list instead of computing the same one beside it. A caller that
  renders an overlay itself passes `&app.palette_matching(filter)`, or an empty slice for an
  overlay that is not the palette.
- **`stikk_prikk::MergePlan::Read` has three new fields** (`status`, `action`, `action_message`),
  and **`stikk_prikk::BundleVerify::Verified` is a struct variant** (`printed`, `note`) where it
  was a tuple. A `match` that names either exhaustively will not compile.
- **`stikk_prikk::VerifyReport::Listed` and `stikk_core::VerifyView::Checked` each hold a `Box`**
  — `Box<Verification>` and `Box<Checked>`. The two reports grew enough fields this release that
  the variant made its whole enum large (`clippy::large_enum_variant`), and one allocation on the
  rare path costs less than carrying it everywhere. A `match` that binds the payload adds a `*` or
  takes `&**`; nothing else about either report changes.
- **`stikk_prikk::Verification` has four new public fields** (`received_unadopted`,
  `ref_publication_issues`, `temp_files`, `publication_trust_issues`), **`stikk_prikk::TrustedKey`
  two** (`defect`, `defect_message`), **`stikk_core::Checked` four** (`received`, `publications`,
  `temps`, `trust_issues`), **`stikk_core::MergePlanView` one** (`next_step`) and
  **`stikk_core::TrustRow` one** (`soundness`) and **`stikk_core::BundleView` one** (`note`). Each
  carries something prikk says and stikk used to drop. None of these structs is
  `#[non_exhaustive]`, so a struct literal naming every field will not compile;
  `..Default::default()` is unaffected where it applies.
- **`stikk_app::App::select` answers `Selected`** instead of nothing: `Selected::Program` for
  everything the program does itself, and `Selected::FrontEnd(id)` for a row a front end put in the
  palette. Code that calls it and ignores the answer is unaffected except for a `#[must_use]`-style
  warning; code that uses it in expression position may need a `;`.
- **`stikk_app::Effect` has a new variant, `FrontEnd(&'static str)`** — the id of such a row, for
  the front end to carry out. An exhaustive `match` over `Effect` will not compile.
- **`stikk_state::Config` has a new public field, `zoom`.** Code that builds one with a struct
  literal naming every field will not compile; `..Config::default()` is unaffected.
- **`stikk_core::Key` has a new variant, `Zone`** — Snora's `F6`, which moves between a window's
  areas. An exhaustive `match` over `Key` will not compile. **It is listed and never routed**: the
  desktop's own compositor answers the key, and the entry exists so the shortcuts sheet can teach
  it.
- **`stikk_core::Key` has a new variant, `Zoom(ZoomKey)`** — the desktop app's three zoom keys. An
  exhaustive `match` over `Key` will not compile. The three catalog entries behind it are
  `stikk_core::actions::desktops_own()`, which is **not** in `actions::all()`, so nothing a terminal
  lists changes.
- **Not breaking, though `cargo public-api` lists them as removed from `stikk-tui`:**
  `stikk_tui::text::{compose, identifier, inert}`. They moved to `stikk_core::text` and are
  re-exported from their old path, so every caller compiles unchanged.

### Changed

- **While the window is too small for stikk, no key acts except quitting (`q` or Ctrl-C), and the
  notice says so.** Below 60 × 15 the terminal draws only the *"this window is too small"* notice,
  and until now every key still acted behind it: `c` opened the commit flow, `Enter` and `→`
  opened screens, `j` and `k` moved the selection — all on screens nobody could see, so a reader
  who made the window bigger again found stikk somewhere they had not sent it. Now the notice is a
  stop: the program is not called at all, so **when the window grows back, stikk is where you left
  it**, with the data that arrived meanwhile. **Inside a text field only Ctrl-C quits**, because
  there `q` is a letter and what was typed is kept — and the notice names whichever of the two
  applies.
- **The supply-chain check runs whenever the dependencies change, and still gates every release;
  the installer fill, the archive packaging and the version read are each written once, as a
  script the release and its tests share.** (For contributors: nothing a release produces
  changes.)
- **`SECURITY.md` says what is checked in the dependency tree, and when** — advisories and
  licences, by `cargo-deny`, on every dependency change and before each release — with the rule
  stikk's own Apache-2.0 licence puts on a dependency's.
- **A card in the desktop app is as tall as what is in it.** A card with a handful of rows no
  longer runs the window's full height with its way out far below its last row; a card longer than
  the window still ends at the window and scrolls.
- **A card that is a list is walked, and a card that is a text is read first.** `↓` moves the
  cursor straight away on the palette, an action list, the ref picker and the session's refusals;
  on a card that is a text — a refusal, a confirmation, the Glossary — it still scrolls to the end
  before the selection moves, which is what keeps a reader from agreeing to something they have not
  read. **A list is a card with a cursor**: *Loading* and the background operations have none, and
  `↓` reads them as it reads any other text. The terminal already behaved this way; the desktop app
  did not, and the same palette answered the same key differently in the two.
- **The desktop app's cards keep the row the cursor is on in view.** The card scrolls to it after
  every move, by measuring the row and the card rather than counting rows, so a cursor can no
  longer walk below the fold where the reader cannot see it.
- **The terminal says four things it used to leave to silence or to a shorter phrase.** It now says
  *"prikk reported no failed condition."* under a sound verify verdict, where a blank space could
  read as *nothing was checked*; it says which of three things an empty Changes screen means, where
  a display filter hiding every row used to leave the entries section silent; and two rows gain
  words the desktop app had the better of — *"against the baseline"* over *"against baseline"*,
  *"prikk 0.39 or later"* over *"prikk ≥ 0.39"*, and *"state at the tip of this ref"* over *"state
  at tip"*.
- **The desktop app says fourteen things the terminal already said**, each of them a claim about
  the repository: `renames 0` where prikk reports renames and none are declared; the two import
  claims a bundle can make besides a refusal, including that stikk could not tell whether it
  predates work already received; a block's own patch messages below prikk's JSON floor; which
  warning the untracked filter means; what a commit takes and what Compare compares; whether a
  trust list can be written to; that a History mark is set, and which row it is; a rollback block
  and the attestations one still needs; and that a verify verdict under a re-run is the previous
  one.
- **A refusal shows prikk's own message on every command.** Every reader asks whether prikk
  answered with a refusal document before it checks the report's own schema, so a refusal's words
  reach the reader whichever command printed it — where before, a refusal on a command that had
  never printed one would have been reported as an unknown schema version.
- **stikk adds nothing to prikk's incomplete-publication refusal at 0.59 and above**, because
  prikk's own sentence now names the command that resolves the state. Below 0.59 stikk's
  explanation stays, where prikk's words name no command at all.
- **A writer now waits for a lock whose holder is still running** — that is prikk 0.59's own
  behaviour, up to five seconds, and stikk does not shorten it: waiting for a command that is
  about to finish is better than refusing at once. The wait shows as the usual loading card, and
  prikk's note about it never reads as a refusal or a warning.

### Fixed

- **A confirmation that asks you to type a name no longer closes when the name is wrong:** it
  stays open, keeps what you typed, and says why. Both front ends asked prikk to run the operation
  and only then found that the name was wrong, by which point the card had already been closed and
  there was nowhere to say so. **The reason now stands directly under the box you typed in, under
  its own word — *declined* — instead of among the card's warnings about the operation itself**, so
  it is clear which line is about what you typed.
- **A count of one now reads as one.** A seal with a single queued patch said *"1 patches"*, and a
  commit with a single paired rename said *"1 renames"*. Each front end now chooses the word from
  the number.
- **A card in the desktop app is a card again, and not the whole window.** Since 0.22.1's
  development the card's surface and border had run edge to edge, leaving nothing of the screen
  beneath visible: a card read as a new screen rather than as something above one.
- **The card that warns you two keys claim one id no longer closes on `Enter`.** In the desktop
  app its Close button held the keyboard as the card opened, so a single `Enter` dismissed the one
  card telling you about it — the terminal never did. Closing it is a deliberate act now: `Esc`, or
  `Tab` to the button and then press it.
- **A key pressed at an input method stays with the input method.** The window reads the raw key
  stream so that `Escape` reaches a card even when a text field has taken it; it now ignores every
  key while a composition is in progress, which is where `Escape` means *abandon what I am
  composing*.

## 0.22.1 — 2026-11-25

**0.22.0 with its confirmation gate fixed. Use 0.22.1: in 0.22.0 a confirmation that did not fit the
window could be confirmed without being read.** Nothing else changed, and no public API did:
`cargo public-api -p <crate> diff 0.22.0` reports no removed, no changed and no added item in any of
the six library crates (the `stikk` launcher has no library API to diff).

### Fixed

- **A confirmation card that did not fit the window could be confirmed with one `Enter` without
  being read, and one hidden behind the *"window too small"* notice could be confirmed unseen** (a
  regression in 0.22.0; 0.21.1 was not affected). The card again waits until its last line has been
  on screen.

## 0.22.0 — 2026-11-25

**The same stikk for a user. Its program is now its own crate, ready to be shared with a second
front end. Every release build is tried before it is tagged, and the supply-chain check sees every
advisory in the dependency tree.**

### Breaking

- **`stikk-tui`'s program moved to a new crate, `stikk-app`** (RFC 067). `App`, `Focus`, `Screen`,
  `Operation`, `OperationStatus`, `OrientationState`, `RefFocus`, `CompareFocus`, `CompareSource`,
  `PatchSource`, `MarkedBlock`, `Overlay`, `RefNameKind`, `RefWriteKind`, `SavePathKind` and the
  `app` module are gone from `stikk_tui`. **Every one of them still exists, under `stikk_app::`**,
  named at that crate's root. `stikk_tui::run` and `stikk_tui::overlay::render` now take
  `stikk_app`'s `Session` and `Overlay`, and `stikk_tui::handle_key` is added as a free function —
  it was `App::handle_key`, and the program takes an `Intent` now, never a key event.
  **A front end's imports change, and nothing it can do changes.**
- **`stikk_app::Focus` is `Send` and `Sync`,** where `stikk_tui`'s was neither: it held a
  `&Cell<u16>` for the scroll offset, and it holds an opaque `Surface` instead.
- **`stikk-app` is a new crate**, published at 0.22.0.
- **No change** to `stikk-model`, `stikk-prikk`, `stikk-state`, `stikk-core` or the `stikk`
  launcher. `cargo public-api -p <crate> diff 0.21.1` reports no removed, no changed and no added
  item in the four libraries; the launcher is binary-only and has no library API to diff.

### Changed

- **The program every front end drives is its own crate.** For contributors: `stikk-app` now holds
  the application state, its transitions and the worker protocol, and `stikk-tui` holds what draws
  it and what turns key events into intents. The program takes an `Intent` and never a key event,
  holds no colours, and is told where the reader is in a text rather than holding scroll offsets
  itself — so a second front end supplies its own input and its own measurements without the
  program knowing what a terminal is. `deny.toml` bans ratatui and crossterm outside `stikk-tui`,
  checked on every push, and a golden-frame test proves every screen and card still draws byte for
  byte as before (RFC 067).
- **Every release build is tried before a tag, and weekly.** For contributors: the release's build
  — every target on its own runner, the archives, the checksums and the four filled installers —
  is defined once, in `build-release.yml`, and a **release trial** calls that same build with
  publishing off. Each release prep dispatches it and reports every leg; it also runs by itself
  once a week, and on any change to the release workflows or the installer templates. This is the
  lesson of 0.21.0, whose release run could not build for macOS: the build machines were exercised
  only by a tag, so a retired runner image was found mid-publish rather than days before.

### Security

- **The supply-chain check now reports unsound and unmaintained advisories at any depth of the
  dependency tree.** It reported them only for crates stikk depends on directly, so a defect two or
  three crates down passed the gate in silence while still being in the binary stikk ships. Two were
  found that way: **`rustix` is updated to 1.1.6** (RUSTSEC-2026-0486, zero-length `xattr` buffers),
  and **RUSTSEC-2026-0253** (`lru`, reached through ratatui) is **recorded as not reachable from
  stikk** — the defect needs a cache eviction ratatui never asks for, with a key whose drop could
  panic, and ratatui's keys are plain data. That record names what retires it: a ratatui release on
  a fixed `lru`.

## 0.21.1 — 2026-11-23

**The same stikk as 0.21.0, released in full.** 0.21.0's release run could not build for macOS, so its GitHub
Release has no macOS archives and no installers; use 0.21.1. Nothing in the program changed: the six crates on
crates.io at 0.21.0 are what 0.21.1 is, and `cargo public-api -p <crate> diff 0.21.0` reports no removed, no changed
and no added item in any of the five library crates (the `stikk` launcher has no library API to diff).

### Fixed

- **The release workflow builds macOS on a supported runner.** It named a pinned image, `macos-14`, which GitHub
  retired while 0.21.0 was being released: both macOS jobs ended a second after they started, with no steps run,
  which cancelled the run and skipped the installer and AUR jobs that wait on the binaries. It now names
  `macos-latest` — the label the real-binary suite runs on every cycle, so the release builds on what was tested.
- **A release's title is its version alone**, as prikk's are, rather than *"stikk 0.21.0"*. Nothing reads a
  release's title; the installers read the tag.

## 0.21.0 — 2026-11-23

**stikk is now readable on light and dark terminals alike, works with text made much bigger, and
shows you what you can do where you are, with no letters to memorise.**

**The keys changed, and that is the first thing you will meet.** A letter now means one action, in
either case, so Caps Lock changes nothing, and no letter has two meanings (RFC 061). Seven keys you
know moved:

| 0.20.x | 0.21.0 | What it does |
|---|---|---|
| `Q` | `p` | the **p**atches waiting to be sealed — the Queue |
| `V` | `v` | **v**erify the repository |
| `T` | `t` | the keys this repository **t**rusts |
| `i` | `o` | **o**pen a bundle file |
| `C` | `c` | **c**ommit worktree changes |
| `S` | `s` | **s**eal the active WAL |
| `v` | `f` | prikk's own **f**ields, the raw view |

Switch, merge, branch, tag, close, import, export, adopt, remove, undo and save are now in Enter's
list and the palette, and so are the recent refusals and background operations: `R` and `o` no
longer open those two, and `o` is the key that opens a bundle file.

**`Enter` on a row says what can be done with it**, and `→` opens it. Enter lists the row's own
actions, then the screen's, each with its key where it has one, and each one you cannot run now
still listed, dimmed, with the reason — so nothing has to be remembered. Where Enter opened
something in 0.20.x, that is still its first entry — so Enter, Enter is yesterday's Enter, and
`→` is it in one key. Where Enter did nothing, as on a Changes row, it now says what the row can
do.

**On a light terminal, stikk is readable** (RFC 059). Body text is the terminal's own colour, every
colour stikk adds reaches 7 : 1, *system* asks the terminal whether its background is light or
dark, and `high-contrast` and `plain` themes and `NO_COLOR` are there for when you would rather
decide yourself.

**The text can be made about twice as big** (RFC 060). stikk works down to 60 × 15, cards wrap and
scroll in the space they have, a confirmation is offered only once its card has been read, and no
view cuts a word or hides rows without saying so.

**It works with prikk 0.58** (RFC 063), where a commit goes to the branch your folder is on, a
merge into that branch is offered, and a bundle card carries prikk's own check of each seal. A
prikk report that carries a value stikk does not read no longer makes the whole report unreadable
(RFC 064).

The real-binary suite drives **100 cases** against real prikk binaries at 0.28.0 and 0.58.0, on
Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model` is
unchanged, and the `stikk` launcher has no library target to change.**

| Crate | Change |
|---|---|
| `stikk-core` | **The `palette` module and `Command` are removed**, replaced by `actions` — `Action`, `Key`, `Where`, `ScreenKind`, `RowKind` and the lookups over one catalog. Outside code that read `palette::commands()` or named a `Command` stops compiling |
| `stikk-core` | **`NO_FOCUSED_REF_REASON` is now the function `actions::no_focused_ref_reason()`**, because the sentence is composed from the catalog rather than written twice |
| `stikk-core` | **`Evidence::ExplicitYes` and `Evidence::TypedName` carry `confirm::Seen`.** Both are variants of a public enum that is not `#[non_exhaustive]`, so outside code that constructs or matches one must name it: a confirmation is now evidence of having read the card as well as of having answered |
| `stikk-core` | **`trust::AdoptPreview::TwoKeys` carries `trust::SecurityWarning`** in place of `TwoKeysOneId`, since two keys under one id is one of three security events the card now shows |
| `stikk-core` | **`trust::sealers` takes a fourth argument**, `Option<&[SealOutcome]>` — prikk's own check of each seal, which only prikk ≥ 0.56 reports |
| `stikk-core` | **`bundle::ImportPreview` gains `InvalidSeal` and `WouldRefuse`**, and **`trust::SealerTrust` gains `Checked`.** Neither enum is `#[non_exhaustive]`, so outside code that matches one exhaustively must account for them |
| `stikk-core` | **Four structs gained a public field**, none of them `#[non_exhaustive]`, so outside code that constructs one must name it: `bundle::BundleView::warning`, `queue::QueueView::head`, `trust::Sealer::trusted_here` and `trust::TrustWriteResult::warning` |
| `stikk-tui` | **`Palette::dark()`, `light()` and `from_theme()` are removed**, and `Palette` gained the public fields `bg` and `kind`. A palette is resolved from the theme, the terminal's answer and the environment, which no constructor taking a `Theme` alone can do |
| `stikk-tui` | **`Overlay::Glossary` lost its `offset`** and **`Overlay::TrustConflict`'s `conflict: Box<TwoKeysOneId>` became `warning: Box<SecurityWarning>`.** Every card scrolls through one shared `Scroll` now, so a card no longer carries a scroll of its own |
| `stikk-tui` | **`Overlay` gained `ActionList`**, the list Enter opens. The enum is not `#[non_exhaustive]`, so outside code that matches it exhaustively must account for it |
| `stikk-tui` | **`overlay::render` takes a fifth argument**, `&Scroll`, for the same reason |
| `stikk-tui` | **`Focus::BlockDetail` and `Focus::Changes` gained a field**, and so did `Screen::BlockDetail` and `Screen::Changes` — the scroll offset each of those two views now keeps |
| `stikk-prikk` | **`TrustWritten` gained `Adopted` and `KeyIdConflict`**, which is how prikk ≥ 0.56 answers a trust write in JSON. The enum is not `#[non_exhaustive]`, so outside code that matches it exhaustively must account for them |
| `stikk-prikk` | **`Queue` gained `already_sealed_in`, and `BundlePreviewRead` gained `import_refusals` and `seal_outcomes`.** Neither struct is `#[non_exhaustive]`, so outside code that constructs one must name them |
| `stikk-state` | **`config::Theme` gained `HighContrast` and `Plain`.** The enum is not `#[non_exhaustive]`, so outside code that matches it exhaustively must account for them |

**`cargo public-api -p <crate> diff 0.20.0` reports no removed and no changed item in
`stikk-model`**, and nothing at all for the `stikk` launcher, which has no library target. Every
other row above is either a removal, a change the tool reports as one, or an addition that breaks a
dependent all the same — a new variant of an enum that is matched exhaustively, or a new public
field of a struct that is constructed by name.

### Added

- **The guide says how to make the text bigger**, for each common terminal: Alacritty, GNOME
  Terminal and the other VTE terminals, Konsole, kitty, WezTerm, Windows Terminal, the older Windows
  console, macOS Terminal and iTerm2 — each with a link to that terminal's own documentation.
- **A `high-contrast` theme**, in which stikk paints its own pair over the whole frame: black on
  white, or white on black where the terminal said it is dark — 21 : 1 whatever the terminal's own
  scheme is.
- **A `plain` theme**, which adds no colour of stikk's own. It is also where *system* lands when the
  terminal does not answer. Nothing is lost: every status carries words or a shape as well.
- **`NO_COLOR` is honoured.** Set to anything but an empty string, it makes *system* behave as
  `plain`, and no question is asked of the terminal. A `theme` in your config wins over it.
- **The Orientation view says which colours are in use, and why**: a `colours` row with the reason
  (detected, from `COLORFGBG`, from the config, from `NO_COLOR`, or no answer at all), the colour
  depth, and how many colours fell back to the terminal's own because they could not reach 7 : 1 on
  the background the terminal reported. If the colours look wrong, that is the row to read out.
- **The bundle card says whether each seal checks out** (prikk ≥ 0.56). Before, stikk could only
  say that a bundle *named* a sealer, because that is all a bundle records; prikk now checks each
  signature against the keys your repository trusts and says what it found, so the card says it
  too.
- **An import prikk would refuse is not offered** (prikk ≥ 0.58, and from 0.56 for a seal that
  does not check out). The card lists prikk's own reasons and does not offer `I`, instead of
  letting you confirm an import that cannot land.
- **A seal that does not match the key you trust under its id is shown as the security event it
  is**, in the same card as two keys sharing an id — and so is a **removed** id offered a
  different key, which stikk could not see before, because a removed id is not in the list.
- **An interrupted seal is shown as one** (prikk ≥ 0.58). When a seal published its block and was
  stopped before it tidied up, the Queue view says so above the list — these changes are already
  sealed, in that block — and Seal finishes it rather than adding another block. The seal card says
  the same.

### Changed

- **A letter means one action, in either case.** Nine letters used to mean one thing in lower case
  and another in upper — `s` switched a branch and `S` sealed, `u` filtered untracked files and `U`
  undid a block — so with Caps Lock on stikk was a different program. Outside a text prompt a letter
  is now matched without regard to case, and no letter has two meanings. The keys are: `b` branches
  and tags, `w` changes, `p` patches waiting to be sealed, `v` verify, `t` trust, `o` open a bundle
  file, `c` commit, `s` seal, `r` refresh, `d` compare, `m` mark, `f` prikk's own fields, `u` show
  untracked, `?` help, `:` every action by name, `Enter` what can be done here, `→` open the
  selected row, and `←`, `Esc` or `q` to go back — of which `Esc` and `q` quit at the root, and `←`
  never does. **Fourteen actions gave up their letter** and are
  found by name instead: switch, merge plan, close a branch, new branch, new tag, import, export,
  adopt and remove a key, undo a block, save a file, save all, the refusals list and background
  operations.
- **`Enter` on a row says what can be done with it.** It used to mean *open*, or nothing at all: on
  a Changes row, on Verify, on an opened bundle and on a trusted key it did nothing, and the only
  way to find out what a row could do was to remember a letter. Enter now opens a small list — the
  row's own actions, then the screen's — each with its key where it has one, and each one you cannot
  run now still listed, dimmed, with the reason. Its first entry is what the row's `Enter` did
  before, so Enter, Enter is yesterday's Enter, and `→` is that in one key.
- **The whole selected row is highlighted**, in reverse video across the full width of the panel,
  rather than one word of it in a colour. `▶` stays, for a terminal that cannot show reverse video.
- **A key line stays on screen**, one row above the status bar, saying which keys this screen has:
  *"Enter actions · ↑↓ move · b branches · w changes · c commit · s seal · ? help · q back"*. When it
  does not fit, whole entries drop, lowest first; `? help` and `q back` never drop. It is the one
  place keys are named — the status bar's hint is gone, and a view's title is now a name and a
  position.
- **One catalog of every action.** The command palette lists all of them, where it listed 13 of 37
  and named one key — `g o` — that nothing bound. The palette, Enter's lists, the key line, the
  Glossary's *Keys* and the key map itself all read that one catalog, so a key exists only where it
  is bound and no two lists can disagree about what stikk can do.
- **Four more sentences that named a key stopped naming it**, and a test now refuses them: *"Seal
  (S) finishes it"*, *"open Verify (V)"* twice over and *"F saves the selected file, A saves all"* —
  each naming a letter that was withdrawn, so a reader who followed one pressed a letter that does
  nothing.
- **A banner that needs a focused ref says which view picks one**, by name — *"No ref focused. Pick
  one in Branches and tags."* It named the key, and a sentence that spells a key outlives it.
- **The documents say what is built.** `TU-05`, `TU-06` and `TU-07` describe the catalog instead of
  listing keys the code had moved on from; a find within a view (`FR-013`), copying the focused id or
  path (`FR-124`), a pane cycle and rebinding keys in the config (`CF-03`) are recorded as **not
  built** rather than claimed; and a test holds the guide's key reference to the catalog, so the
  prose and the keys cannot drift apart again.
- **stikk works in a window as small as 60 × 15 columns and rows**, down from 80 × 24 — so the text
  can be made about twice as big, or more, on a laptop screen. Making the text bigger is the main
  thing a person with weaker eyesight does, and in a terminal bigger text means a smaller grid: at
  1.6 times the default font a 1366 × 768 laptop had 96 × 23 cells, and stikk showed nothing but
  *"terminal too small"* — for the sake of one row.
- **A window that is still too small says what to do**, and names the size it needs and the size it
  has. It puts making the window bigger first, because text made bigger was made bigger on purpose.
- **Every card wraps to the window it is drawn in.** Three of them — the refusal card, the *commit
  prikk would refuse* card and the help overlay — used to cut words in the middle below 72 columns,
  because each wrapped its text to a width the window then narrowed.
- **A card taller than the window scrolls**, with `↑` and `↓`, the keys every list in stikk already
  uses. Its title says where you are and one line at its foot names the key. Its actions never
  scroll away, and **a confirmation is offered only once the whole card has been on screen** — so
  nothing is agreed to while its consequences are out of sight. A window too short to show the card
  at all offers no confirmation and says so.
- **The status bar shortens the focused ref rather than cutting it**, marked with `…`, and never
  drops the signing badges.
- **No italic, and bold marks headings and the selection only.** Many terminal fonts draw italic
  thin, or not at all; and when most of a screen is bold, bold marks nothing.
- **On a light terminal, stikk is now readable.** Its default theme always picked the dark palette,
  so on a white background — macOS Terminal's default — body text was 1.4 : 1. Now *system* asks the
  terminal whether its background is light or dark, and uses no colour of its own when the terminal
  does not answer. Body text is the terminal's own colour, which the terminal already chose to be
  readable on its own background, and **every colour stikk adds reaches 7 : 1** (WCAG AAA) on the
  common terminal backgrounds and on the one the terminal reports. No colour stikk draws is a named
  ANSI colour any more: a name is whatever the terminal's scheme says it is, which is the one thing
  stikk cannot check.
- **stikk now reads a prikk report that carries a value it does not use**, such as a negative or
  fractional number, or deep nesting, in a field it skips. Before, such a field made the whole
  report unreadable. A value in a field stikk *does* read is refused exactly as before, and the
  message now names the field.
- **Validated through prikk 0.58.0** (from 0.55.0). prikk 0.56 made the worktree follow the current
  branch, which is what stikk's own letter asked for, and that changes three things below.
- **A commit goes to prikk's current branch.** stikk commits the files in your folder, and your
  folder is on one branch — so a commit to another one is not offered, and stikk names the switch
  that gets you there (`b`, then the branch, then *Switch to this branch*). On prikk 0.55 that commit went through, and
  your next commit on the current branch quietly carried the same files into it as well; from 0.56
  prikk refuses one commit or the other.
- **Merging into the branch you are on is offered from prikk 0.56**, where prikk writes the merged
  files into your folder and the card says so. Below 0.56 it stays refused: there the merge wrote
  no file and left your folder behind the branch.
- **A switch with work queued for the branch you are switching to** says what it would do:
  *"seal it first. A switch now would take those files out of your folder until they are sealed."*
  From prikk 0.56 that switch really does take them out until the queue is sealed; nothing is lost,
  but you would watch the file go.
- **prikk's refusals about publishing read as what they are**: a publication happening right now is
  not damage and says to try again; an interrupted one says so; and a seal that stopped after it
  published says that Seal finishes it.

### Fixed

- **The help overlay scrolls with `↓`.** It said *"↓ more below"* and `↓` moved nothing: the help
  kept a scroll of its own that the arrow keys never reached, and the only key that scrolled it was
  `Enter`, which it never named. Found in a real terminal at 2.3 times the default font, where the
  help is 19 rows of 204. Every card now scrolls through one mechanism, `↑` `↓` and `k` `j` move it,
  and `Enter` — which has nothing to choose there — does nothing.
- **No view stops without saying so.** Block detail showed only the rows that fit at 60 × 15, and
  said nothing: no position in its title, no scroll, and no way to reach `prev-ref-state`, the
  file list or the patches line. It scrolls now — following the selected row where there is one, and
  the content where there is not — and its title says *"lines a–b of c"*, as every other view's
  does. **Changes** gained the same, and **History** now says where you are in a long lineage. A new
  structural check holds every view and overlay to it: a surface with more rows than its area must
  say so, at 60 × 15 and 72 × 20, in every theme.

## 0.20.0 — 2026-10-31

**stikk can now undo a block: it puts back what the block changed as a new change, so nothing in
your history is erased.** `U` on a block in History — or in its detail — asks for a message,
prefilled with the block's own, and then shows **every file it will touch, one line each**: *put
back*, *remove*, *rename back*, *put back the permissions*. One `Enter` does it. The undo is an
ordinary commit, so **sealing stays the next step** (`S`), and History then holds both blocks: the
one you regret and its reversal. stikk builds the undo from what prikk already gives — the
comparison between the block and the one before it, the earlier bytes, a rename back — and a suite
case undoes a block that modified a file, deleted one, replaced a binary, added one, emptied a
nested folder, changed a mode and renamed a path, then asks prikk's own `tree` and `cat`: the
result is **identical to the parent in every path, every mode and every byte**, with `verify`
passing (RFC 058). Needs prikk 0.54 or newer, which is where prikk can hand back a file's earlier
bytes; below that `U` says so and nothing else changes.

**It refuses rather than overwrite or record anything you did not choose**, and names what is in
the way. Your worktree must be **fully clean, new files included** — a commit here captures the
whole worktree, so a file lying around would be recorded as part of the undo and the undo would no
longer be what the block changed. It also stops when work is waiting to be sealed, when the block
is a merge or the first on its branch, when a later block changed one of the same files, when
something is already where a file would go back, and when `.prikkignore` names a file the undo puts
back, because the commit would then leave that file out. **Every refusal writes nothing**, and if
anything fails part-way, stikk commits nothing and tells you exactly which files it had already
changed.

The real-binary suite drives **97 cases** against real prikk binaries at 0.28.0 and 0.55.0, on
Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-state` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **The `Prikk` trait gains one required method**, `rename_path`. Anything outside this workspace that implements the trait stops compiling until it implements it; nothing that only *calls* the trait is affected |
| `stikk-core` | **`ConfirmationSummary` gained two fields**, `preamble` and `undo_plan`. The struct is not `#[non_exhaustive]`, so outside code that constructs one must name them |
| `stikk-tui` | **`Overlay` gained `UndoMessage`, `UndoRecorded` and `UndoStopped`.** The enum is not `#[non_exhaustive]`, so outside code that matches it exhaustively must account for them |

**`cargo public-api -p <crate> diff 0.19.0` reports `(none)` under both *Removed items* and
*Changed items* for every crate**, and lists each of the three rows above under *Added items* — a
required trait method, a struct field and an enum variant are additions to the API's text and
breaks for a dependent all the same, which is why they are named here.

**Additive:** `stikk_prikk::Renamed`, with `NullBackend`'s `with_rename_path`,
`with_rename_path_refusal`, `rename_path_calls`, `with_diff_from_to`, `with_save_file_writing` and
`calls`; `stikk_core::undo` — `UndoAction`, `UndoStep`, `UndoPlan`, `UndoPreview`,
`UndoPreviewOutcome`, `UndoToken`, `UndoResult`, `UndoStopped`, `undo_preview`,
`undo_confirm_and_execute`, `prefilled_undo_message`, `stopped_text`, `undo_unavailable`, the
card's and the result's words (`UNDO_LEAD`, `UNDO_CONSEQUENCE`, `SEAL_THE_UNDO`,
`NOTHING_WAS_COMMITTED`, `UNDO_OPERATION`), the guards' sentences (`WORKTREE_HAS_CHANGES`,
`WORK_IS_QUEUED`, `A_MERGE_BLOCK`, `THE_FIRST_BLOCK`, `DEEPER_THAN_STIKK_LOOKED`,
`later_block_changed`, `in_the_way`, `ignored_at_commit`, `ignore_rules_not_read`,
`IGNORE_NOT_UTF8`, `cannot_invert`, `unsafe_path`, `NOTHING_TO_UNDO`, `NOT_THE_CURRENT_BRANCH`,
`INTERRUPTED`), `UNDO_HISTORY_LIMIT` and `UNDO_FROM_MINOR`; and
`stikk_tui::App::begin_undo_block`.

### Added

- **Undo one block from History (`U`).** stikk puts back what the block changed and records it as a
  new commit, so history keeps both. It refuses when the worktree is not clean — new files
  included, since the commit it ends in would record them as part of the undo — when work is
  queued, when the block is a merge or the first on its branch, when a later block changed the same
  files, and when a file it would put back is already there or is named in `.prikkignore`. At prikk
  ≥ 0.54.
- **The guide's *"Undoing a block"***, beside *"Going back to an earlier block"*: the three steps,
  that history keeps both blocks, that sealing comes next, and each refusal in the words you meet.
  The two sections link each other, because they are easy to mistake for one thing — one records a
  reversal, the other moves you to an older block and records nothing.

## 0.19.0 — 2026-10-31

**stikk now reads prikk's status as structured data, never cuts off a key id you have to type, and
its guide shows how to go back to an earlier block.** The screen every session opens on was built
from `prikk status`'s plain-English output, which prikk itself calls *"current CLI vocabulary, not
a stable machine-readable schema"*; at prikk 0.43 or newer it now reads that command's **JSON**
instead, and a suite case reads each of five repository states both ways and compares every field
(RFC 057). **Two lines are stikk's own words now**, because the JSON states them as data and
carries no sentence to show: the queued-patches warning — *"3 patches are queued, at or above
prikk's recommended threshold of 2. Consider sealing."* — and a checkout that stopped part-way,
whose **two recovery commands the commit card now shows in backticks**, so you can see where one
ends and the next begins. prikk's numbers and prikk's commands are carried exactly; what changed is
the sentence around them. **A long key id is no longer cut off where you have to type it back**: the
typed confirmation splits it across rows instead, a value split that way now splits evenly — a
public key reads as 32 + 32 — and an id made of hidden-character escapes no longer overflows its
row, which matters because a bundle's sealer id is chosen by whoever sealed it. **And the guide
shows the way back to an earlier block**: tag it, branch from the tag, switch to the branch, with
what each step publishes and what it leaves behind. The real-binary suite drives **88 cases**
against real prikk binaries at 0.28.0 and 0.55.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-state`, `stikk-tui` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **`Orientation`'s two reported-as-prose fields changed type.** `active_patch_warning` is now `Option<ActivePatchWarning>` — prikk's own line below prikk 0.43, and the threshold with its two numbers at or above it — and `interrupted_materialization` is `Option<Vec<String>>`, prikk's routes rather than its sentence. Outside code that read either as a `String` must match on the new shape |
| `stikk-core` | **`OrientationView::interrupted_materialization` is `Option<Vec<String>>`**, for the same reason |

**Additive:** `stikk_prikk::ActivePatchWarning` and `ORIENTATION_JSON_FROM_MINOR`;
`stikk_core::INTERRUPTED_MATERIALIZATION`, `active_patch_sentence` and `interrupted_sentence`;
and `stikk_prikk::cli_backend::orientation_from_prose`, which exists for the suite's equivalence
leg and is `#[doc(hidden)]`, so `cargo public-api` does not list it although a dependent crate
could call it. **No public item was removed**: `cargo public-api diff 0.18.0` reports *(none)*
under *Removed items* for every crate.

### Added

- **The guide shows how to go back to an earlier block.** prikk writes no block id into a
  worktree, so there is a route rather than a command: **`t`** tags the block, **`n`** in the ref
  picker creates a branch at that tag, and **`s`** switches to it — after which your worktree
  holds that block's files. The new section says what each step publishes, that the switch's own
  card lists every file it will write and delete, when it refuses, and what the route leaves
  behind: a tag, which neither stikk nor prikk can remove, so the name is worth choosing. A suite
  case drives the three steps against real prikk.

### Changed

- **Orientation reads prikk's JSON status at prikk 0.43 or newer.** The screen every session
  opens on was built from `prikk status`'s prose, which prikk itself calls *"current CLI
  vocabulary, not a stable machine-readable schema"*. It now reads `status --format json`, whose
  report has carried every field Orientation needs since prikk 0.43; below that, the prose
  parser is unchanged. **One read either way**, and nothing you see changes except three lines.

  **Two of those lines are prikk's data, and stikk now words them.** The JSON states the
  active-patch threshold as a word and two numbers, and an interrupted checkout as a list of
  commands, with no sentence anywhere to show. So stikk writes the sentence and carries prikk's
  numbers and prikk's commands inside it, exactly: *"3 patches are queued, at or above prikk's
  recommended threshold of 2. Consider sealing."*, and, over the commands, *"A checkout or
  branch switch stopped part-way. Move aside any file it named, then run one of:"*. Neither says
  *"prikk reports"* any more, because the words are no longer prikk's.

  **The third line** is a current branch prikk cannot resolve, which the JSON gives as `null`:
  stikk says *"unresolved — `prikk doctor` can say why"* where it used to show prikk's sentinel.

### Fixed

- **A long key id is no longer cut off where you have to type it back.** A confirmation that asks
  you to type a key id drew that id on one unwrapped row, so at 80 columns an id longer than the
  card lost its tail — in the row naming it, in the prompt, and in the echo of what you had
  typed. All three now split across rows instead, and the prompt separates into *"Type this to
  confirm:"* with the id beneath it only where it has to.

- **A value split across rows splits evenly.** A 64-character public key came out as 63
  characters and then 1, which reads as a defect and is hard to compare against another key. It
  now reads as 32 + 32.

- **An id made of hidden-character escapes no longer overflows its row.** stikk writes a
  character that does not show as itself as `\u202e`, which is six columns for one character, and
  an id full of them could be drawn wider than the row holding it and clipped at the border. The
  rows are now measured in columns, and each escape stays whole. This matters most where it is
  least accidental: **a bundle's sealer id is chosen by whoever sealed it.**

## 0.18.0 — 2026-10-30

**stikk now adopts and removes the keys your repository trusts, and warns you before a removal
would make your own history fail to verify.** In the Trust view, **`a`** adopts a maintainer key
and **`x`** removes the one you have selected — each previewed, then confirmed by **typing the key
id**, which are stikk's first typed confirmations. Adopting asks for the public key, then for the
id it signs under, prefilled with the id prikk would give that key and editable because its owner
may sign under another; stikk checks the shape of both before prikk is asked, so a mistyped key
keeps the prompt open instead of becoming a refusal. **The remove card says what it can cost**: if
the key sealed blocks here, Verify will fail them **until the same key is adopted again under the
same id** — measured, and a suite case proves both halves — and it says so again for your own key,
which you cannot seal with once it is gone. **An id already trusted under a different key is shown
as the security event it is**, with both public keys and nothing to confirm: two keys cannot share
an id, because an id travels in every signature. Neither operation needs a signing key of your own,
and both need prikk 0.54 or newer (RFC 056). Beside them, two smaller things a 0.17.0 user meets: a
**broken shortcut** where a file would be saved — a symbolic link pointing at nothing — is now
refused by stikk in its own words rather than by prikk after the card was armed, and Block detail's
`F`/`A` hint has a row of its own instead of breaking mid-phrase at 80 columns. The real-binary
suite drives **85 cases** against real prikk binaries at 0.28.0 and 0.55.0, on Linux, macOS and
Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-state`, `stikk-core` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **The `Prikk` trait gains two required methods**, `trust_add` and `trust_remove`. Anything outside this workspace that implements the trait stops compiling until it implements them; nothing that only *calls* the trait is affected |
| `stikk-tui` | **`Focus::Trust` carries a third value**, the selected row — the Trust view has a cursor now, because `x` acts on one — and **`Overlay` gained `TrustPublicKey`, `TrustKeyId`, `TrustConflict` and `TrustResult`.** Neither enum is `#[non_exhaustive]`, so outside code that destructures that variant, or matches `Overlay` exhaustively, must account for them |

**Additive:** `stikk_prikk::TrustWritten`, with `NullBackend`'s two new builders and two call
counters; `stikk_core::trust`'s `AdoptPreview`, `RemovePreview`, `TwoKeysOneId`,
`TrustWriteResult`, `adopt_preview`, `remove_preview`, `adopt_confirm_and_execute`,
`remove_confirm_and_execute`, `default_key_id`, `not_the_default_id`, `check_public_key`,
`check_key_id`, the two operation names and the new sentences;
`stikk_core::OperationContext::Trust`, which is additive only because that enum is
`#[non_exhaustive]`; `stikk_tui::App::begin_adopt_key` and `begin_remove_key`. **No public item
was removed**: `cargo public-api diff 0.17.0` reports *(none)* under *Removed items* for every
crate, and the one *Changed item* is `Focus::Trust`.

### Added

- **Adopt a key from the Trust view, and remove one.** `a` adopts a maintainer key and `x`
  removes the selected one, each previewed and confirmed by **typing the key id**. Neither needs
  a signing key of your own. Needs prikk 0.54 or newer.

  Adopting asks for the public key, then for the id it signs under — prefilled with the id prikk
  would give that key, and editable, because its owner may sign under another. stikk checks both
  before prikk is asked, so a mistyped key keeps the prompt open instead of becoming a refusal.
  **Get the public key from its owner, not from a bundle they sent.**

  **If that id is already trusted under a different key, stikk stops and shows you both.** Two
  keys cannot share an id: an id travels in every signature. There is nothing to confirm on that
  card — if its owner really has a new key, they must sign under a new id.

  **Removing says what it can cost.** If the key sealed blocks here, Verify will fail them until
  the same key is adopted again under the same id; adopt it back and Verify passes. Removing your
  own key means you cannot seal until it is adopted again, and prikk keeps at least one trusted
  key, so the last one cannot be removed. After either, stikk shows prikk's own words and the
  list as it now stands, and a removal points you at `V`.

### Changed

- **The two save keys in Block detail get a row of their own.** *"F saves the selected file, A
  saves all"* shared a row with the state line, and at 80 columns it broke across two rows
  mid-phrase. The state line reads as it did before, and the keys sit beneath it.

### Fixed

- **A broken shortcut where a file would be saved is refused by stikk, in its own words.** Where
  the destination was a symbolic link pointing at something that is not there, stikk saw nothing
  in the way and armed the card; prikk then refused it. Nothing was ever written over — but the
  refusal came from the wrong program. stikk now asks the question prikk asks, for a saved file,
  a saved folder and a bundle export alike.

## 0.17.0 — 2026-10-29

**stikk now gets an earlier version of your files back, and shows which keys your repository
trusts.** Open a block in History and its detail lists that block's patches **and its files**, with
one cursor over both: **`F`** saves one file as it was at that block, and **`A`** saves every file
at it into a new folder. stikk prefills a destination beside your repository and **refuses to write
inside it, or over anything already there**, in its own words before prikk is asked; the card names
the block, the size and exactly where the copy goes, and says when execute permission is lost or
the history behind the copy has not been checked. Nothing in the repository or your worktree
changes (RFC 053). **`T`** lists the maintainer keys this repository trusts, in prikk's order and
with your own marked, and a bundle card now says beneath each recorded sealer **which adopted key,
if any, its id names** — a bundle records a name and nothing to check it against, so import it and
press `V`, which is where prikk checks each signature against the key trusted here (RFC 054). Both
need prikk 0.54 or newer; below that, each surface is what it was. The range is validated through
prikk 0.55.0 (RFC 055), and the real-binary suite drives **80 cases** against real prikk binaries at
0.28.0 and 0.55.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-state` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **The `Prikk` trait gains five required methods**, `file_meta`, `save_file`, `extract_plan`, `extract` and `trusted_keys`. Anything outside this workspace that implements the trait stops compiling until it implements them; nothing that only *calls* the trait is affected |
| `stikk-core` | **Two structs gained a public field.** `ConfirmationSummary` gained `notices: Vec<String>` — cautions about what confirming will produce, drawn above the consequence — and `BundleView` gained `sealers: SealerTrustRead`, what this repository says about each recorded sealer. Neither struct is `#[non_exhaustive]`, so outside code that builds one as a literal, or destructures one exhaustively, must account for them, exactly as it did for `asides` in 0.16.0 and `merge_plan` in 0.15.0 |
| `stikk-tui` | **`Overlay` gained `SavePath` and `SaveResult`, and `Screen` and `Focus` gained `Trust`.** None of the three enums is `#[non_exhaustive]`, so any outside exhaustive `match` must cover them |

**Additive:** `stikk_prikk::FileMeta`, `FileMetaRead`, `FileSaved`, `ExtractReport`, `Extracted`
and `FILES_FROM_MINOR`, with `NullBackend`'s eight new builders and three call counters;
`stikk_core::files` with `SaveFilePreview`, `SaveAllPreview`, `SaveFileTarget`, `SaveAllTarget`,
`BlockCursorRow`, `save_file_preview`, `save_file_confirm_and_execute`, `save_all_preview`,
`save_all_confirm_and_execute`, `suggested_file_destination`, `suggested_all_destination`,
`saved_file_line`, `saved_all_lines`, `files_unavailable`, `block_cursor_len`,
`block_cursor_row`, `block_cursor_file`, `block_short`, `no_files_to_save` and its sentences;
`stikk_tui::overlay::SavePathKind`; `stikk_tui::App::begin_save_file` and `begin_save_all`;
`stikk_prikk::TrustedKey`, `TrustedKeys` and `NullBackend`'s three new builders;
`stikk_core::trust` with `TrustView`, `TrustRow`, `Sealer`, `SealerTrust`, `SealerTrustRead`,
`read`, `sealers`, `trust_unavailable`, `TRUST_FROM_MINOR`, `NAMES_BUT_DOES_NOT_PROVE` and its
other sentences, plus `BundleView::sealers`; `stikk_tui::App::open_trust`. **No public item was removed**: `cargo public-api diff 0.16.0` reports *(none)* under both *Removed
items* and *Changed items* for every crate.

### Added

- **Get an earlier version of a file back.** Open a block in History and its detail now lists its
  patches **and its files**, with one cursor over both. **`F`** on a file saves that file as it
  was at that block; **`A`** saves every file at the block into a new folder. Needs prikk 0.54 or
  newer.

  stikk suggests a destination beside your repository and shows it resolved, and the card names
  the block, what is being saved, its size and exactly where it goes. **stikk will not write
  inside the repository** — the copy would sit in your worktree as untracked files, and your next
  commit would capture them — and **will not write over anything already there**. Both are
  refused before prikk is asked, in stikk's own words.

  Two things the card says when they apply: saving one file keeps its bytes but **not its execute
  permission**, so a script comes back needing `chmod +x`, and saving all of them keeps it; and
  where prikk has no trusted checkpoint in reach it replays every file from the start of history
  and says so — the copy matches that history, but nothing has checked the history itself.

  **Nothing in the repository or your worktree changes.** To use what came back, copy what you
  want into your worktree yourself.

- **See which keys this repository trusts, and which of them a bundle's sealer names.** `T`
  anywhere a repository is open lists the adopted maintainer keys, in prikk's order, with your
  own marked — and each bundle card now says, beneath every recorded sealer, **which adopted
  key, if any, its id names**, with prikk's own note that recording a key is not trusting one
  still beneath that. Needs prikk 0.54 or newer; below that the sealer row is what it was.

  **A name is not a signature, and the card says so.** A bundle records the id its sealer chose
  and nothing to check it against, so a bundle sealed under an id you trust previews and
  imports clean whoever holds the key. Import it and press **`V`**: verifying is where prikk
  checks each signature against the key trusted here, and fails a seal that does not verify.

  **Read-only.** stikk adopts and removes nothing, and an untrusted sealer declines no import:
  received branches exist so that history you have not vouched for can sit beside your own.
  Where nothing is adopted, the view says so and gives prikk's own command as text, with the
  caution that the public key should come from its owner and not from a bundle they sent. No
  seed, no seed path, and no key material beyond ids and public keys is ever shown.

### Changed

- **Validated through prikk 0.55.0.** Nothing stikk reads changed: `extract` now refuses a
  destination inside the repository — which stikk refuses itself first, in its own words, before
  prikk is asked — and a damaged bundle's refusal is worded differently, which stikk shows in
  prikk's own words and parses none of.

## 0.16.0 — 2026-10-29

**stikk now shares work as a bundle file — previewed before anything is written — and installs on
Arch Linux from the AUR.** Press `i` anywhere a repository is open and give it a path: stikk shows
**prikk's own verification** of the file, word for word, and what prikk says importing it would
change against your branch of that name — the files, their sizes, who sealed it, and prikk's
reason where it conflicts. `I` imports it as `remotes/<name>`, read-only history beside your own,
after a card naming where it goes, the tip it brings and the file it read; no branch of yours is
created or moved, and stikk declines two imports prikk allows — one that changes nothing, and a
stale file that would move the received branch **back** and hide newer work. `E` in the ref
picker writes a branch out to a bundle file, prefilled beside the repository, never inside it and
never over a file that is already there (RFC 050). **On Windows the installer now prints prikk's
own install command**, so both programs install in two plain steps on every platform, and the
range is validated through prikk 0.54.1 — with which Block and Patch detail open where prikk 0.53
refused after consecutive edits of one file (RFC 052). **stikk is on the AUR**, as `stikk-bin`
(prebuilt) or `stikk` (built from the published crate), each pulling in prikk's own package
(RFC 051). The real-binary suite drives **69 cases** against real prikk binaries at 0.28.0 and
0.54.1, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-state` and
the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-model` | **`RequestCategory::Exchange` is Tier Two and needs no key.** It said `Tier::Three` and `SigningRequirement::Maintainer`; measured at prikk 0.53, neither is right — `bundle export` and `bundle import` both succeed with no key configured at all, and an import creates and advances no local ref. Outside code that reads `tier()` or `signing_requirement()` for this category gets a different answer. **`cargo public-api` reports nothing for this crate**: no signature moved, only what the two functions answer |
| `stikk-prikk` | **The `Prikk` trait gains four required methods**, `bundle_verify`, `bundle_preview`, `bundle_import` and `bundle_export`. Anything outside this workspace that implements the trait stops compiling until it implements them; nothing that only *calls* the trait is affected |
| `stikk-core` | **`ConfirmationSummary` gained a public field**, `asides: Vec<Aside>` — labelled facts a card must state that are neither targets nor consequences of confirming. The struct is not `#[non_exhaustive]`, so outside code that builds one as a literal, or destructures one exhaustively, must account for it, exactly as it did for `merge_plan` in 0.15.0 |
| `stikk-tui` | **`Screen` and `Focus` gained `Bundle`, and `Overlay` gained `BundlePath`, `ExportPath`, `ImportResult` and `ExportResult`.** None of the three enums is `#[non_exhaustive]`, so any outside exhaustive `match` must cover the new variants |

**Additive:** `stikk_prikk::BundleVerify`, `BundlePreview`, `BundlePreviewRead`, `BundleEffect`,
`BundleImport`, `BundleExport`, `Connectivity`, `BundleConflict`, `EffectKind`, `bundle_tip` and
`EXCHANGE_FROM_MINOR`, with `NullBackend`'s eight new builders and three call counters;
`stikk_core::bundle` with `BundleOpened`, `BundleView`, `ImportPreview`, `ImportTarget`,
`ExportPreview`, `ExportTarget`, `open_bundle`, `sentence_for`, `import_preview`,
`import_confirm_and_execute`, `export_preview`, `export_confirm_and_execute`,
`suggested_destination`, `bundle_unavailable`, `export_unavailable`, `unshown_effects_line`,
`BUNDLE_FROM_MINOR`, `BUNDLE_EFFECTS_SHOWN`, `BUNDLE_LINEAGE_LIMIT`, `RECEIVED_PREFIX`, the two
operation names and its sentences; `stikk_core::confirm::Aside`; `stikk_tui::App::begin_open_bundle`, `begin_import` and
`begin_export`; `OperationContext::Bundle`, which is additive only because that enum is
`#[non_exhaustive]`. **No public item was removed**: `cargo public-api diff 0.15.0` reports
*(none)* under both *Removed items* and *Changed items* for every crate.

### Added

- **Open a bundle file and see what it is, and what it would change.** `i`, wherever a
  repository is open, asks for a path. stikk shows **prikk's own verification**, word for word —
  including prikk's caveat that the check is structural only and *"a verified bundle is not yet
  a trusted one"* — and, beside it, what prikk says importing would change against your branch
  of the bundle's own name. Needs prikk 0.53 or newer.

  prikk answers in its own vocabulary; stikk says it in a sentence. Nothing here is new to this
  repository, shares nothing with your branch, is already held by it, would bring it forward, or
  has moved on from it on both sides — applying cleanly, conflicting, or undetermined. Where it
  conflicts, **prikk's own reason is quoted beneath**, because why is prikk's to say.

  The files that would change are listed with prikk's own word for each — created, deleted,
  edited, permission-changed — and their sizes, with prikk's note that a move is not yet
  distinguishable from a delete plus a create. **Who sealed the bundle is shown with prikk's
  continuity note beside it, never as a trust claim**: the key ids are recorded in the file, and
  recording is not verifying.

  **Nothing is written** by opening one — not by stikk, and not by prikk. A file prikk will not
  read is prikk's refusal and nothing else, with no preview asked for: a malformed bundle has
  nothing to preview.

- **Import a bundle as a received branch.** `I` on the Bundle view, after a confirmation that
  names where it will be stored, the tip it brings and the file it read. The bundle becomes
  `remotes/<name>` — read-only history beside your own. **No branch of yours is created or
  moved, nothing is written to your worktree, and nobody's signing key is trusted by it**;
  prikk says all three itself, and stikk shows prikk's report word for word. Afterwards stikk
  takes you to that branch's history, which is where what arrived can be read.

  **stikk declines two imports prikk allows.** A bundle you have already received changes
  nothing, and stikk says so. A bundle **older** than what you received — a stale file in a
  downloads folder is the ordinary way to get one — would move the received branch back to an
  older block and hide the newer work, which prikk does quietly and reports as an ordinary
  import. Neither reaches prikk. Where your received branch is longer than stikk reads, stikk
  says it cannot tell rather than guess, and names `prikk bundle import` for doing it anyway.

  Taking received work into a branch of your own is **not** in this release: that is a merge,
  and `prikk merge --from remotes/<name>` does it today.

- **Export a branch to a bundle file.** `E` in the ref picker, on one of your own open published
  branches, with the destination prefilled beside the repository and a confirmation naming the
  branch, its tip and the file. **stikk will not write inside the repository** — the bundle
  would sit in your worktree as an untracked file, and your next commit would capture it — and
  **will not write over a file that is already there**. A tag, a received ref, a closed branch
  and a branch with nothing published are each declined with the reason, before anything runs.
  Nothing in the repository changes, and no signing key is used.

- **stikk on the AUR.** Two packages: `stikk-bin`, the prebuilt static build this release
  publishes, and `stikk`, built on your machine from the crate on crates.io. They install the
  same program and cannot both be installed at once, and either brings in **prikk's own AUR
  package**, so `makepkg -si` in a clone — or any AUR helper, none of them required — leaves you
  with both programs. Each release updates them, and the binary `stikk-bin` installs is left
  unstripped so it stays byte-identical to the archive the release attested.

### Changed

- **Validated through prikk 0.54.1**, and on Windows the installer prints prikk's own install
  command, so both programs install in two plain steps there too. (With 0.54.1, Block and Patch
  detail open where prikk 0.53 refused after consecutive edits of one file — prikk's fix.)
- **Confirmation, seal and refusal cards keep a one-column margin after their prose**, so no word
  of stikk's sits against the card's border and reads as cut off. Identifiers and prikk's own
  lines still use the full width, so a block id stays on one row.

## 0.15.0 — 2026-10-21

**stikk now merges one branch into another when prikk proves it safe, and installs in two plain
steps — prikk's, then stikk's — on every system, including 64-bit ARM.** In the ref picker, mark a
branch with `m`, select the branch it should go into, and press `M`: stikk finds the baseline block
itself and shows **prikk's own plan** for the pair, word for word. `Enter` merges, behind a card
that names which branch is merged into which and re-reads every guard at the moment you confirm;
nothing is written to your worktree, and four merges are declined before prikk is ever asked
(RFC 047). Installing changed hands: **each program installs itself**, so stikk's installer
installs stikk, checks prikk, and prints **prikk's own install command** when prikk is missing or
too old — two plain steps, and an install guide that starts from opening a terminal (RFC 048).
**64-bit ARM Linux gets a statically-linked build**: the glibc one did not start at all on Debian
12, Raspberry Pi OS bookworm or Ubuntu 22.04, where it required `GLIBC_2.39` and said so instead of
running. Validated through prikk 0.53.0. The real-binary suite drives **63 cases** against real
prikk binaries at 0.28.0 and 0.53.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-state` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **The `Prikk` trait gains two required methods**, `merge_plan` and `merge`. Anything outside this workspace that implements the trait stops compiling until it implements them; nothing that only *calls* the trait is affected |
| `stikk-core` | **`ConfirmationSummary::target_ids` is `Vec<TargetId>`**, not `Vec<String>`. Each row now carries an optional role — stikk's own word for what the value is — because a merge restates four values and the direction between two of them is the operation's whole meaning. `TargetId::bare(id)` is the old behaviour; `TargetId::named(role, id)` labels a row. The role and the id stay separate fields so a frontend escapes repository text and not stikk's chrome |
| `stikk-core` | **`ConfirmationSummary` gained a public field**, `merge_plan: Option<Vec<String>>` — prikk's own plan lines, carried through the token so the card can restate them, and `None` for every other operation. The struct is not `#[non_exhaustive]`, so outside code that builds one as a literal, or destructures one exhaustively, must account for it |
| `stikk-tui` | **`Overlay` gained `MergeResult`, `Screen` gained `MergePlan` and `Focus` gained `MergePlan`.** None of the three is `#[non_exhaustive]`, so any outside exhaustive `match` must cover the new variant |

**Additive:** `stikk_prikk::MergeOutcome`, `MergePlan` and `MergeResult`, with
`NullBackend::with_merge_plan`, `with_merge_plan_refusal`, `with_merge`, `with_merge_refusal` and
`with_history_of`; `stikk_core::merge` with `MergeBaseline`, `MergePlanRead`, `MergePlanView`,
`MergePreview`, `MergeTarget`, `merge_baseline`, `merge_plan_view`, `merge_preview`,
`merge_confirm_and_execute`, `merge_unavailable`, `not_confluent` and its constants;
`stikk_core::TargetId`, `unshown_plan_lines_line` and `unshown_declarations_line`;
`stikk_tui::App::begin_merge_plan` and `begin_merge`;
`OperationContext::MergePlan`, which is additive only because that enum is `#[non_exhaustive]`
and has been since it existed. **No public item was removed**: `cargo public-api diff 0.14.0`
reports *(none)* under *Removed items* for every crate. Its one `-` line sits under *Changed
items* — `ConfirmationSummary::target_ids` in its old `Vec<String>` shape, which the table's
second row describes. Nothing else changed shape. The MSRV is unchanged at 1.88.

**Not Breaking rows, and why.** `RequestCategory` gained no variant: a merge is `Publication`, the
category seal already used, so its `ALL` is still `[Self; 10]` and its signing requirement is
unchanged. `OperationContext::MergePlan` is a new variant of a `#[non_exhaustive]` enum, so an
outside `match` already carries a wildcard. The `stikk_core::merge` module, the `MergeOutcome`,
`MergePlan`, `MergeResult`, `MergeBaseline`, `MergePlanRead`, `MergePlanView`, `MergePreview`,
`MergeTarget` and `TargetId` types, the new `NullBackend` builders and the two `App::begin_*`
methods are all new items on existing modules and types: nothing that compiled against 0.14.0
stops compiling because of them. The installers' `--with-prikk` and `--no-prikk` are a real
removal, but of a command-line flag and not of a public API item — they are under `### Removed`.

### Added

- **A statically-linked build for 64-bit ARM Linux**, `aarch64-unknown-linux-musl`, published
  beside the existing glibc one. The one-line installer takes it on ARM, as it already did on
  Intel/AMD. The glibc archive is still published for anyone who prefers it.

- **The Merge plan view: prikk's own plan for bringing one branch into another.** In the ref
  picker, mark a branch with `m`, select another, and press `M`. stikk finds the baseline block
  itself — the latest block both branches hold — and shows prikk's plan for the pair, word for
  word. Needs prikk 0.42 or newer.

  stikk names a baseline **only where it can name the true one**: where neither branch has merged
  since they parted. prikk reports no parent ids, so past a merge there is nothing to follow, and
  a baseline that is merely plausible would make prikk's plan wrong rather than vague. Where it
  cannot, stikk says so and names the prikk command that takes a baseline you choose.

  Four merges are declined before prikk is asked, each in stikk's own words: into the branch you
  are on (prikk allows it and leaves your worktree behind the new tip, with no switch out),
  into a branch with work still queued, either side closed or a tag, and one branch on both
  sides.

- **Merging one branch into another, when prikk proves them confluent.** `Enter` on the Merge
  plan, and stikk asks before it runs: the card names the branch merged from, the branch merged
  into, the baseline and the tip being adopted, with prikk's own plan beneath it. It needs a
  maintainer key, which stikk checks before prikk is asked.

  **Everything is read again when you press `Enter`**, not reused from when the view opened. A
  plan that stopped being confluent, a baseline that moved because a branch sealed, a branch that
  became the one you are on, or work that arrived in the queue — each of those stops the merge
  with stikk's own sentence, and none of them reaches prikk.

  **Nothing is written to your worktree.** prikk seals the merge block and leaves your files
  alone, so the result says so and tells you that `s` goes to the merged branch. A merge prikk
  refuses writes nothing at all, and you are told in prikk's words.

### Changed

- **The installers install stikk, and point at prikk's own.** Each program installs itself:
  stikk's installer no longer downloads, verifies or runs anything of prikk's. It installs stikk,
  checks whether prikk is there and new enough, and prints **prikk's own install command** where
  prikk is the thing to fix — so where prikk lives, how it is verified and which version you get
  are prikk's decisions, in one place, rather than a copy inside every tool built on prikk.

  Six reports, each saying what stikk will do with the prikk you have. **Missing**, **a version
  stikk cannot read** (stikk will refuse to start) and **too old** (stikk opens read-only until
  you update) each print prikk's own command. **A prikk from another major** opens your
  repository read-only and changes nothing, and points at stikk's releases rather than prikk's,
  because the fix there is a newer stikk. **Inside the range this stikk was tested against** asks
  nothing of you. **Newer than that range** still runs, and is reported calmly, because it is the
  normal state for a few days after every prikk release. None of the six is a failed install: a
  missing prikk is told to you, with the one step left to take.

- **On Windows, stikk works in the window you installed it from.** The installer now puts its
  folder on that session's `PATH` as well as your user `PATH`, so the *open a new PowerShell
  window* step is gone.

- **The install guide starts from opening a terminal**, then prikk, then stikk, with what a
  successful run looks like. Downloading by hand is a clearly marked advanced section, with the
  one step that clears macOS's and Windows's mark on a browser download — and a plain note about
  Smart App Control, which neither program can avoid while they are unsigned.

- **Validated through prikk 0.53.0.** prikk 0.53 changes nothing stikk reads: its one output
  change is to `checkout`'s refusals, and stikk calls `checkout` only below prikk 0.46, reading
  `tree` from there. The real-binary suite was green at 0.28.0 and 0.53.0 with only the ceiling
  moved and no test changed. A newer prikk still runs, and stikk still says when it is past the
  range it has checked.

### Removed

- **The installers' `--with-prikk` and `--no-prikk`** (`-WithPrikk` and `-NoPrikk` on Windows).
  They chose whether stikk's installer installed prikk, which it no longer does at all. A stale
  copy-pasted command carrying one of them now fails loudly rather than appearing to work.

### Fixed

- **stikk now starts on 64-bit ARM Linux older than glibc 2.39** — Debian 12, Raspberry Pi OS
  bookworm, Ubuntu 22.04. The build the installer put there until now did not start at all: it
  required `GLIBC_2.39` and said so instead of running. The installer installs the static build
  there now, and CI runs it on glibc 2.35 at every change to the scripts.

- **Verify's report scrolls.** Its panel has offered `↑`/`↓` since 0.11.0 whenever the report was
  taller than the terminal, and the keys did nothing: nothing moved the offset the renderer was
  already clamping, so a long list of failing conditions could not be read past the first
  screenful. The same keys that scroll Patch detail now scroll Verify.

- **The *commit unavailable* card shows whole refused declarations, and says how many more there
  are.** It built every declaration prikk would refuse into one block and let the card clip it —
  and that card does not scroll, so anything past the fold could never be reached. The cut could
  also land inside a declaration, leaving a heading and *prikk reported —* with nothing under it.
  It now shows as many **complete** declarations as fit, always at least the first — the one
  prikk's commit would stop on — and ends with a line saying how many more there are and that
  each has its own reason.

## 0.14.0 — 2026-10-18

**stikk now reopens each repository where you left it, and never stores anything inside one.**
Until 0.13.0 every launch started from scratch. From this one, stikk reopens each repository on
**the ref you had focused, which of Orientation, History, Changes and the Queue was open, and
whether the untracked filter was on** (RFC 046) — and **re-checks every bit of it against prikk
before you see any of it**: a branch that has been closed or is no longer listed is not restored,
and stikk says so in one line rather than showing you a branch that is not there. The records are
small files beside stikk's other state — `stikk config path` prints where — **never inside a
repository**, and **deleting `sessions/` is always safe**: you lose your place and nothing else.
**`STIKK_PRIVATE=1`** is a launch that remembers nothing at all. This is also stikk's first file
of its own, so the refusal that keeps stikk's files out of every repository now **resolves a path
before judging it** — a relative path, a `..` or a symlink that leads into a repository is caught,
where the lexical check it replaced would have compared the text it was handed. The real-binary
suite drives **58 cases** against real prikk binaries at 0.28.0 and 0.52.0, on Linux, macOS and
Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-prikk` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-tui` | **`run` takes a fourth argument**, `Option<Session>`: where this repository is remembered, or `None` for a launch that remembers nothing. An outside caller passes `None` to keep today's behaviour exactly |

**Additive:** `stikk_state::session` with `SessionRecord`, `LastView`, `load`, `save`, `file_name`,
`fnv1a64` and `MAX_RECORDS`; `stikk_core::session` with `Restored`, `restore` and
`REMEMBERED_REF_IS_GONE`; `stikk_tui::Session`. **No public item was removed**, and nothing else
changed shape. The MSRV is unchanged at 1.88.

**`stikk_state::paths::ensure_outside_repository` is not a Breaking row, and here is why.** Its
behaviour did change — see `### Changed` — but no caller stops compiling, and the function never
promised to *allow* anything: its whole contract is to refuse a target inside a repository, and
the paths it now refuses are ones it should always have refused. The one genuinely new refusal of
a target that is *outside* a repository is named in that entry, so a caller who meets it knows
why.

### Added

- **stikk reopens each repository where you left it** (RFC 046) — the ref you had focused, which
  of Orientation, History, Changes and the Queue was open, and whether the untracked filter was
  on. Names and flags: no file contents, no object ids, no messages.

  **Everything remembered is re-checked against prikk before you see it.** A branch that has been
  closed, or that prikk no longer lists, is not restored: stikk opens where it would have opened
  anyway and says so in one line, rather than showing you a branch that is not there. Nothing
  stored reaches the screen before both of prikk's own reads have landed. Verify never reopens by
  itself — it scans the whole repository, and a launch should not start that on your behalf.

  The records live beside stikk's other files (`stikk config path` prints where), one small file
  per repository under `sessions/`, **never inside a repository** — and if a write is ever refused
  or fails, stikk says once that this session will not be remembered and carries on. **Deleting
  `sessions/` is always safe**: you lose your place and nothing else.

- **`STIKK_PRIVATE=1`** — a launch that remembers nothing: no record is read, and none is written.
  It sits beside `STIKK_READ_ONLY=1`, which is a different thing: that one forbids repository
  changes and still remembers where you were.

### Changed

- **The refusal that keeps stikk's files out of a repository resolves a path before judging it.**
  It used to compare the text it was handed, so three shapes reached past it: a **relative** path
  (`STIKK_STATE_DIR=state`, run from inside a worktree, resolved into that worktree), a `..` that
  led back in, and a **symlink** into a repository. Each is refused now: the target is made
  absolute, its deepest existing ancestor is resolved, and both sides of the comparison are
  resolved alike. A symlink leading *out* of a repository is still allowed — a state directory may
  legitimately live elsewhere behind one.

  **No released stikk ever wrote a file through this check**, which is why there is no security
  advisory to go with it: session persistence above is the first thing that writes one.

  **One new refusal is worth knowing about**: a target whose path still holds `..` past a
  directory that does not exist yet is refused outright, even outside a repository, because there
  is nothing on disk to resolve it against and a guess is not a control.

- **The untracked filter stays as you set it** while a session lasts, not only while the Changes
  view is open: close it, reopen it, and the filter is where you left it.

### Fixed

- **The Glossary lists `V`.** *Verify* has had its own key since 0.11.0, and the one panel that
  lists stikk's keys named every other one and not that. A reader who never pressed `V` by
  accident had no way to learn it existed.

## 0.13.0 — 2026-10-17

**stikk can now create, tag, close and switch branches, and shows exactly what each will do before
it runs.** Until 0.12.0 stikk showed you branches and tags and could not make one. From the ref
picker, **`n`** creates a branch at the selected ref's tip, **`t`** tags it, **`x`** closes it and
**`s`** switches to it; **`t`** also tags whichever block you are looking at in History (RFC 044,
RFC 045). Every one of them previews first and runs exactly the one prikk command the preview
restated, with prikk's own refusals shown word for word. **A switch is previewed as the exact
files it will write and delete** — stikk's own comparison of the two branches, measured against
prikk as an exact prediction — and asks for no signing key, because prikk needs none. Two cases
prikk allows, but that would leave the repository in a state stikk cannot describe truthfully,
are not offered at all: closing the branch you are standing on, and switching to a branch the
queue holds unsealed work for. Branches and tags need **prikk ≥ 0.42**; switching needs
**≥ 0.46**, where stikk can read the comparison the plan is made of. The real-binary suite drives
**55 cases** against real prikk binaries at 0.28.0 and 0.52.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-state` and
the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-model` | **`RequestCategory::ALL` is `[Self; 10]`**, no longer `[Self; 9]`: the enum gained `Materialization`. Code depending on `ALL`'s length must account for it. A `match` need not change — `RequestCategory` is `#[non_exhaustive]`, so an outside one already carries a wildcard — and the variant is **appended**, so no existing variant's derived `Ord` position moves |
| `stikk-prikk` | **The `Prikk` trait gained four methods with no defaults** — `create_branch`, `create_tag`, `close_branch` and `switch_branch`. Any outside implementor of the trait must add them |
| `stikk-core` | **`capability_gate` takes a `RequestCategory` where it took a `Tier`.** The signing requirement is a property of the category now, not of the tier — `Materialization` is Tier Three and needs no key, which a tier-keyed gate could not express. Every pre-existing category keeps exactly the requirement its tier used to imply |
| `stikk-core` | **`ConfirmationSummary` gained two public fields and changed one.** `message_note: Option<String>` is the message a new tag will carry; `materializes: Option<FilePlan>` is the files a switch will write and delete; and `capability` is now `Option<Capability>`, where `None` means the operation consumes none. Any outside code constructing a `ConfirmationSummary` as a literal must be updated |
| `stikk-core` | **`palette::Command::tier` is gone**, replaced by `category: Option<RequestCategory>` and a `tier()` method that reads the tier off it. The two can no longer disagree |
| `stikk-tui` | **`Overlay` gained four variants** — `RefName`, `TagMessage`, `RefWriteResult` and `SwitchResult`. Any outside exhaustive `match` on it must cover them |

**Additive:** `stikk_model::SigningRequirement` and `RequestCategory::signing_requirement`;
`stikk_prikk::RefWrite`, `stikk_prikk::SwitchResult` and `stikk_prikk::CURRENT_BRANCH_FROM_MINOR`;
`stikk_core::refs` with `RefWritePreview`, `NewTag`, the three previews, the three
confirm-and-executes, `ref_writes_unavailable`, `REF_WRITES_FROM_MINOR`,
`CLOSING_THE_CURRENT_BRANCH` and the three operation names; `stikk_core::switch` with
`SwitchPreview`, `switch_preview`, `switch_confirm_and_execute`, `switch_unavailable`,
`SWITCH_FROM_MINOR`, `SWITCH_OPERATION` and its three blocked reasons; `stikk_core::FilePlan` and
`unshown_paths_line`; `NullBackend::with_ref_write`, `with_ref_write_refusal`, `with_switch`,
`with_switch_refusal` and `with_diff_lock_conflict`;
`stikk_tui::overlay::RefNameKind`/`RefWriteKind` and
`App::begin_create_branch`/`begin_create_tag`/`begin_close_branch`/`begin_switch_branch`.
**One public item was removed outright** — `palette::Command::tier`; everything else in the table
changed shape rather than going away. The MSRV is unchanged at 1.88.

### Added

- **Create a branch, create a tag, close a branch** (RFC 044) — stikk's first writes since seal,
  and the first that create or retire **refs**. They change pointers and nothing else: no file in
  the worktree moves, no history is rewritten, and nothing is deleted.

  In the ref picker, **`n`** creates a branch at the selected ref's tip, **`t`** tags it, and
  **`x`** closes the selected branch. In History and Block detail, **`t`** tags the selected
  block, by block id. Each one previews first, at seal's tier and capability, and runs exactly the
  one prikk command the preview restated — **`--from` is always passed**, because the ref you
  chose is not the same question as prikk's default source.

  **stikk adds no naming rules of its own.** The prefix (`heads/` or `tags/`) is shown fixed and
  the rest is typed; an empty name is not sent, and that is the only rule. Everything else is
  prikk's to judge, and its refusal is shown verbatim — including for a name with a space in it,
  which prikk accepts. A refusal hands the name back so the correction is one edit.

  **The branch you are on is never offered for closing.** prikk allows it when nothing is queued,
  and the repository is then on a closed branch where even a default `branch create` refuses.
  stikk says so in its own words and names the way out. A branch the list already marks closed,
  and a row for a branch with no published tip, are answered the same way — from what stikk
  already read, without running prikk.

  Available at **prikk ≥ 0.42**, where prikk keeps a current-branch pointer; below that the keys
  say so in stikk's own words and spawn nothing.

- **Switch branch** (RFC 045) — the last of prikk's branch operations, and **the first stikk
  operation that changes files on disk**. `s` in the ref picker switches to the selected branch;
  `Enter` keeps its meaning and only moves stikk's focus.

  **The preview is the file plan.** Before anything runs, the card lists exactly which files the
  switch will write and which it will delete, from stikk's own comparison of the two branches,
  read at that moment — measured against prikk: a comparison listing one modified, one deleted
  and one added file was followed by a switch reporting written 2, deleted 1, with the worktree
  then holding exactly the target's files. A plan that is not whole does not become a shorter
  plan: an unmeasured kind of change, or a path prikk could not look at, blocks the switch and
  says so.

  **It asks for no signing key**, because prikk needs none — the confirmation says so in place of
  naming a capability. And **nothing can be lost**: prikk refuses rather than overwrite a tracked
  file you have changed, never touches an untracked file, and switching back restores every byte.

  Three cases stikk does not offer, each with its own reason and without running prikk: the
  branch you are already on, a closed branch, and **a branch the queue holds work for** — prikk
  allows that one and writes only the sealed files, which leaves the worktree describing
  something that is not true. After a success prikk's own lines are shown, the lists are re-read,
  and stikk's focus follows you to the new branch.

  Available at **prikk ≥ 0.46**, where stikk can read the comparison the plan is made of; below
  that the key says so and spawns nothing.

### Fixed

- **A banner no longer loses its tail at 80 columns.** It was one row, which was enough for *"mark
  cleared"* and not for a sentence that ends in the thing to do next: the end was simply cut off,
  silently. A banner that fits keeps exactly the shape it always had; one that does not now takes
  the rows it needs, and the dismiss hint moves to a row of its own (RFC 024's rule, wrap and
  never clip).

## 0.12.0 — 2026-10-15

**stikk now works with prikk 0.52.0, which names each patch's files as they were at that patch, and
the README shows stikk at work.** **The validated range reaches 0.52.0** (RFC 043), raised the day
prikk published it: prikk 0.52 fixed the defect stikk reported upstream, so in a sealed block of
several patches a patch's files are now reported under the names *that* patch saw, and Patch
detail's *as at the end of this block* caution appears only below 0.52, where it is still true.
**The README gained three images** of History, Compare and Verify (RFC 042), **rendered by stikk's
own views from invented data rather than photographed**, so nothing of any maintainer's machine can
appear in them — with a test that fails if they drift from the views or acquire anything private.
Making them found **five view titles that were being cut off at 80 columns**, which is fixed here
too. The real-binary suite drives **51 cases** against real prikk binaries at 0.28.0 and 0.52.0, on
Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-prikk`, `stikk-state`, `stikk-tui` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-core` | **`patch_detail_in_block` takes prikk's minor** (`Option<u32>`) as a fifth argument. It decides whether Patch detail's *as at the end of this block* label is shown, which is a per-version fact the caller already holds — and this entry spawns nothing by design, so it must not handshake to learn it. `None` means the caller does not know yet, and is labelled |

**Additive:** `stikk_prikk::PATCH_PATH_AT_PATCH_FROM_MINOR`. **No public item was removed.** The
MSRV is unchanged at 1.88.

### Added

- **The README shows stikk at work.** Three images — **History**, **Compare** and **Verify** — sit
  under the opening paragraph, so a new reader can see what stikk is before reading a word about
  it.

  **They are rendered, never photographed.** Each is drawn by stikk's own views from invented data,
  through the same code the running program uses, into an 80-column screen written out as SVG. That
  is not a detail of how they were made: it is why nothing of a maintainer's machine — no path,
  user name, host name, repository content, key id or key material — can be in them. There is
  nothing real in the scenes to leak. A test regenerates the images and fails if they have drifted
  from the views, so they cannot quietly show last month's UI, and a second test fails if any image
  contains a home-directory path, a machine's own user or host name, an email address, an
  unexpected object id, or the words `seed` or `secret`.

### Changed

- **Validated through prikk 0.52.0**, raised the day it was published and measured the same day
  against real 0.28.0 and 0.52.0 binaries. **prikk 0.52 fixed the one thing stikk had been working
  around**: in a sealed block of several patches, `show <block-id>` now reports each patch's path
  **as that patch saw it**, not as it stood at the block's end. Where a later patch renamed the
  file, patch 1 used to be reported under the *new* name; where a later patch deleted it, patch 1
  had no path at all.

  So **Patch detail's *as at the end of this block* label now appears only below prikk 0.52**,
  where it is still true. At 0.52 and above the path is simply that patch's own, and the label
  would be false. The label is banded rather than removed because prikk 0.39 through 0.51 are
  still in the supported range and the caution is right there. Nothing else prikk 0.52 changed
  reaches stikk.

### Fixed

- **A view's title no longer runs off the edge at 80 columns.** Once a view had something to
  scroll, its title grew a *lines X–Y of N* indicator — and in Patch detail's and Compare's raw
  views, and in Verify in every state, the whole thing was then too long for the top border, so
  the terminal cut it. What it cut was the end: the keys. A reader at 80 columns saw the view's
  name and lost *what `v` does*, *what `r` does*, and where in the content they were. stikk's own
  wording in those titles is shorter now — **no word of prikk's and no name was shortened** — and
  a test over every view that scrolls fails if a title is cut again.

## 0.11.0 — 2026-10-15

**stikk now installs in one command, prikk included, and tells you whether your repository is
sound.** **Installation** (RFC 039) is the change a new reader meets first: one line of `curl` or
`irm` downloads stikk, checks it against the checksum published beside it, installs it where you
own it, and offers to install **prikk** through prikk's own verified installer — and
`cargo binstall stikk` fetches the same prebuilt binary. **Verify** (RFC 040, `FR-100` in part) is
new: `V` shows prikk's verdict on whether the repository is sound, every condition it fails and
every stage it ran, and says plainly what prikk's JSON leaves out. **Compare now answers the
question a branch user asks first** (RFC 041): `m` and `d` in the ref picker compare any two
branches, tags or received refs, which completes `FR-033`. Beside them, **long rows no longer
spill under their labels or off the edge** (RFC 037's carried polish): History was cutting its tip
marker off an 85-column row, so the tip of a lineage read as an ordinary block. The validated
prikk range is unchanged — **≥ 0.28, through 0.51.0** — and the real-binary suite drives **51
cases** against real prikk binaries at 0.28.0 and 0.51.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. **`stikk-model`,
`stikk-state` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **the `Prikk` trait gains `verify(&self, repo) -> Result<VerifyReport>`**, with no default — every implementor must add it |
| `stikk-core` | **`queued_elsewhere_clauses` returns `[Vec<Piece>; 4]`** — one piece list per clause, with each of the two ref names a `Piece::Name` — instead of `[String; 4]`. It was the last place core took a string a frontend had already rendered: the caller handed in `identifier(queued_ref)`, deciding how a name is spelled in the one layer that cannot know how it will be drawn, so the same clauses could not be given to a GUI. **The words are unchanged** — flattening a clause gives back the sentence it gave before, and the clause-by-clause test against prikk's own captured sentence still holds every claim by name |
| `stikk-tui` | **`Screen` gains `Verify { … }`** and **`Focus` gains `Verify(…)`** — breaking for an exhaustive `match` |
| `stikk-tui` | **`CompareSource` gains `RefPair { from, to }`** — breaking for an exhaustive `match`. It carries the two ref names, so `r` can ask prikk again by name rather than re-running the blocks it resolved last time |
| `stikk-tui` | **`overlay::render` takes the marked ref** (`Option<&str>`) before the palette. The ref picker draws the mark, and the mark outlives the picker — it survives closing and reopening — so `App` owns it and the renderer is handed it, the shape History's renderer already takes for its block mark |

**Additive:** `stikk_prikk::VerifyReport`, `Verification`, `Verdict`, `FailedCondition`,
`ActiveSessions`, `VerifyStage` and `StageStatus`, with `NullBackend`'s `with_verification` and
`with_verify_refusal`; `stikk_core::verify` with `VerifyView`, `Checked`, `ConditionRow`,
`StageRow`, `JSON_OMITS`, `VERIFY_FROM_MINOR`, `verify` and `checked`;
`stikk_core::OperationContext::Verify`, on an enum that is already `#[non_exhaustive]`;
`stikk_tui::app::App::open_verify`; `stikk_core::ComparedSide::label_with_block` and `stikk_tui::app::App::marked_ref`. **`stikk-model`, `stikk-prikk` and `stikk-state` are unchanged** — RFC 041 needed no seam change at all.
**No public item was removed.** The MSRV is unchanged at 1.88.

### Added

- **One-command installation on Linux, macOS and Windows.** A new reader no longer has to pick an
  archive, find its checksum and work out where to put the binary:

  ```sh
  curl -fsSL https://github.com/prikk-vcs/stikk/releases/latest/download/install.sh | sh
  ```

  ```powershell
  irm https://github.com/prikk-vcs/stikk/releases/latest/download/install.ps1 | iex
  ```

  Each script downloads the release it was published with, **checks it against the checksum
  published beside it, and installs nothing if that check fails**; installs into a directory you own
  (`~/.local/bin`, or `%LOCALAPPDATA%\Programs\stikk`); adds that directory to your own `PATH`
  once, never the machine-wide one; and ends by telling you what to type next. Re-running is safe,
  and `--version`, `--prefix` and `--base-url` (for a mirror) are there if you want them. **Each is
  one self-contained file**, so it can be read before it is run, and each says what a checksum does
  and does not prove.

  **When prikk is missing, the installer offers to install it** — through **prikk's own installer**,
  whose download prikk verifies itself, pinned to the prikk version this stikk was tested against,
  so a newer untested prikk cannot arrive by surprise. It asks first, and `--with-prikk` /
  `--no-prikk` answer in advance so nothing ever blocks; with no terminal to ask on, the answer is
  no and it says so. **Where prikk has no installer — Windows, and Intel Macs — stikk does not
  improvise one**: it says so and prints the exact alternative. stikk never re-hosts or re-packages
  prikk.

  **Matching uninstallers** (`uninstall.sh`, `uninstall.ps1`) remove the binary and the `PATH` entry
  the installer added, and nothing else. **They never remove prikk**, which has its own uninstaller.

- **`cargo binstall stikk`** downloads the same prebuilt binary instead of compiling it.

- **And the documentation leads with installing, not building.** The first thing a new reader saw
  was `cargo build --release`, which needs a Rust toolchain and a clone of this repository — while
  **every release since 0.1.0** has shipped ready-to-run binaries for six platforms, each with a
  checksum, and nothing said so. `README.md` now opens with **Install**: the one-line installer
  first, then, for anyone who would rather do it by hand, the right archive for their platform with
  the exact download, checksum and extract commands for Linux, macOS and Windows separately — no
  step asks you to translate one platform's command into another's. `cargo install` follows for
  people who already have Rust, and `gh attestation verify` for anyone who wants to know who built
  the file and not only that it arrived unaltered. **Quick start is now three lines**: `prikk
  init`, `stikk`, and `?` for help. Building from source moved to `CONTRIBUTING.md`, and the guide
  gained an [Install](docs/src/guide/install.md) page the rest of it starts from.

- **Verify (`V`): whether the repository is sound, in prikk's own verdict** (prikk ≥ 0.39).
  stikk could show every block and patch in a repository and still not say whether the thing
  underneath them was intact. `V` — or the command palette — runs `prikk verify` and shows what
  prikk said: **the verdict**, **every condition prikk is currently failing** in prikk's own words,
  and **every stage prikk ran**, in prikk's order, with its status. `v` shows prikk's own JSON
  report, `r` re-runs it.

  **A damaged repository is a verdict, not a refusal.** prikk exits non-zero when it finds damage
  — *and still prints a complete report*. Read the way stikk reads every other command, that
  would have made Verify say *prikk refused* at exactly the moment prikk was telling you what was
  wrong, which is the worst thing it could say. So this one command reads that exit as the report
  it carries, and nothing else does. Measured against real damage: a byte flipped inside an object
  container, and a torn write-ahead-log record.

  **It is honest about what prikk's JSON does not carry.** prikk's own failure message ends *"see
  item outcomes above"* — and in the JSON there is no "above": which objects or refs failed, and
  how many signatures could not be verified, exist only in prikk's prose report. Verify therefore
  always shows one standing sentence saying so and naming where to get them, on a sound report as
  well as a failing one. **stikk does not parse prikk's prose** to fill the gap.

  **Verify changes nothing**: no repair, no lock clearing, no automatic or background run — it
  scans the whole repository, so it runs only when you ask. Below prikk 0.39 stikk spawns nothing
  and says so, rather than reporting a repository it never checked as sound.

- **Compare two refs, from the ref picker** (prikk ≥ 0.46). The comparison a branch user asks
  first — *what is different between this branch and that one?* — was the one Compare could not
  answer: it compared two blocks in a lineage, or your worktree, but there was no way to choose two
  refs. Now there is. Open the picker with `b`, press `m` on one ref and `d` on another.

  **The heading says which is which, and names the blocks.** Two refs have no lineage order, so
  stikk does not invent one: the marked ref is the left side, the selected one is the right, and
  the heading says so in those words. Beside each it names the **block** prikk resolved that ref
  to — a ref can move, a block cannot — and `r` re-runs the comparison against wherever the refs
  point then, with the block ids following.

  **Branches, tags and received refs** (`remotes/…`, which prikk compares without adopting) can
  all be a side. **The branch you are on before its first seal cannot**: it has no block, so `m`
  and `d` there say that in stikk's own words and point at the comparison it does have — `w` then
  `d`, your worktree against what `commit` would author against.

  The mark survives closing and reopening the picker, since that is where both halves of a pair are
  chosen, and is forgotten when you focus a different ref. **The Compare view itself is unchanged**,
  and so is the seam: prikk could always compare two refs, and stikk was already asking the right
  question.

### Changed

- **Every release's checksum files now share one format.** The five Unix archives published
  `<lowercase hash>  <file name>`; the Windows one published an uppercase hash alone, with no file
  name and a CRLF, so `sha256sum -c` could not be used on Windows and anything reading them needed
  two parsers. All six now use the Unix shape. The documented Windows check reads the first field,
  which works on this format and on the older one, so the 0.10.0 instructions keep working.

### Fixed

- **A long row in Block detail and in History now wraps under its own value, instead of at the left
  edge or off the screen.** The two views got this wrong in opposite directions, and both were
  measured at 80 columns, the width this project reads every capture at.

  **Block detail** wrapped through the terminal library, which continues a long line at **column 0**:
  a full 64-character `block` or `ref-state` id, and the sentence explaining why an older block's
  files are not listed below prikk 0.46, spilled under the labels. Nothing was cut, but a
  continuation sat in the label column, where it reads as a field of its own rather than as the rest
  of the one above.

  **History** did the reverse — it wrapped nothing, so a row longer than the terminal was simply
  **cut at the border**. A block row carrying every marker at once (a rollback merge that needs
  attestations and is the ref tip) is 85 columns wide, so at 80 the attestation count was cut
  mid-word and `← tip` was not on screen at all: the tip of the lineage looked like an ordinary
  block. Wrapped, never clipped (RFC 024).

  Both views now wrap their own rows, where the renderer is and the width is known. Block-detail
  continuations start at the **value's own column**; History's start under the **short id**, past
  the cursor and mark columns, so a wrapped row still reads as one block. An id or a path is
  hard-split, never word-wrapped, so every character of it is on screen once and in order; stikk's
  own sentences word-wrap.

  Because a History row can now take two lines, **its scroll no longer counts rows to find the
  cursor** — it records where the selected row actually ends, which also keeps the whole of a
  wrapped selected row on screen rather than only its first line.

- **History's columns no longer run together when a value fills its width.** The update-seq and the
  kind were padded to a fixed width, which adds nothing to a value already that wide — so a 6-digit
  update-seq beside an 8-character kind rendered as `#123456ordinary9 patch(es)`, and a reader
  could not see where one value ended and the next began. The padding is now a minimum, with a
  separator after it.

## 0.10.0 — 2026-10-14

**stikk compares any two points in history, and every string it shows from a repository is shown as it
is.** **Compare** (`FR-033`) is the last named view that was unbuilt: from History, Block detail and
Changes, it shows what changed between two points in **prikk's own `diff` hunks**, quoted line by line
so that a whitespace or line-ending edit is visible — stikk computes no difference itself (RFC 038).
The other half is a **security fix**: bidirectional overrides, zero-width characters and look-alike
spaces in paths, branch names and messages no longer reach the terminal in any view, and two different
names never look alike (RFC 036). 0.9.0's own release notes named that gap. Beside them, **Block detail
now lists any block's files, with modes**, where it listed only the ref tip's, and **the ref picker
offers the branch you are on before its first seal** (RFC 037). The validated prikk range is unchanged
— **≥ 0.28, through 0.51.0** — and the real-binary suite drives **47 cases** against real prikk
binaries at 0.28.0 and 0.51.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position. These are grouped by crate
in dependency order. **`stikk-model`, `stikk-state` and the `stikk` launcher are unchanged.**

| Crate | Change |
|---|---|
| `stikk-prikk` | **the `Prikk` trait gains `diff(&self, repo, &Comparison) -> Result<DiffReport>`**, with no default — every implementor must add it |
| `stikk-prikk` | **`Prikk::block_state` takes the block and whether it is the tip** — `block_state(&self, repo, reff, block_id, is_tip)` — and returns `StateReport`, which is `Listed` or `Unreported`. It asks prikk with the **block's own id**, so the answer is about the block the reader opened rather than wherever the ref now points |
| `stikk-prikk` | **`Prikk::refs` returns `BranchList`** — the ref pointers **and** the current branch before its first seal, beside the list and never in it. A `RefEntry` for an unpublished branch would make every caller of the *published* test (membership in that list) call it published |
| `stikk-prikk` | **`StateFiles::files` becomes `Vec<StateFile>`** — a path, prikk's `kind`, and the file's `mode`. The mode is `Option<u32>`: `None` is *not reported*, never `0`, which would be a mode (`000000`) prikk never claimed |
| `stikk-core` | **`OperationView::title` becomes `Vec<Piece>`** — prikk's kind word and each path are names the repository chose, and only a frontend can decide how a name is rendered. A `String` forced one rule on the whole sentence |
| `stikk-core` | **`OperationRow` gains `Named(Vec<Piece>)`** — breaking for an exhaustive `match` — and **`OperationRow::text` returns `Option<&str>`**, `None` for that variant: a caller that flattened one would have lost the distinction the row exists to carry |
| `stikk-core` | **`BlockPatchRow::summary`, `HistoryView::queued_tier` and `RenameHalf::annotation` return pieces** (`Vec<Piece>`, and `Option<Vec<Piece>>` for the tier) instead of a composed `String`, for the same reason |
| `stikk-core` | **`BlockDetailView::state` becomes `BlockState`** (`Listed` / `Unreported(minor)` / `Failed`) instead of `Option<StateFiles>`. `None` used to mean "an older block, which prikk cannot replay to"; from prikk 0.46 every block has an answer, and `None` would now mean two things, one of them false |
| `stikk-core` | **`list_refs` returns `RefList`**, for the same reason `Prikk::refs` does |
| `stikk-tui` | **`Screen` gains `Compare { … }`** and **`Focus` gains `Compare(…)`** — breaking for an exhaustive `match` |
| `stikk-tui` | **`Overlay::RefPicker` gains `unpublished_current: bool`** — breaking for a struct-variant literal or a pattern that names every field |

**Additive:** `stikk_prikk::StateFile`, `StateReport`, `UnpublishedBranch`, `BranchList`,
`Comparison`, `Diff`, `DiffEntry`, `DiffFile`, `DiffReport`, `DiffSide`, `DiffTarget`,
`QueuedOnSide` and `UnsupportedPath`, with `TREE_FROM_MINOR`, `UNPUBLISHED_BRANCH_FROM_MINOR` and
`DIFF_FROM_MINOR`, and `NullBackend`'s `with_diff`, `with_diff_refusal`, `with_state_unreported`,
`with_state_refusal` and `with_unpublished_current`; `stikk_prikk::escape::escape_invisible_into`.
`stikk_core::piece` with `Piece` and `flatten`; `stikk_core::compare` with `CompareView`, `Compared`,
`ComparedEntry`, `ComparedSide`, `HunkRow`, `compare`, `compared` and `COMPARE_FROM_MINOR`;
`stikk_core::BlockState` and `RefList`; `OperationContext::Compare`, on an enum that is already
`#[non_exhaustive]`. `stikk_tui::app::CompareSource`, `CompareFocus` and `MarkedBlock`, with
`App::mark_block`, `App::compare` and `App::marked_block`; `stikk_tui::text::identifier` and
`compose`. **`stikk_tui::text::inert` keeps its signature** and changes only what it produces (see
*Changed*). **No public item was removed.** The MSRV is unchanged at 1.88.

### Security

- **Every string stikk did not write is now rendered so that what you read is what prikk reported.**
  Until this release only Patch detail's *content* was (0.9.0).
  **In the TUI** — paths, ref and branch names, key ids, patch messages, prikk's refusals, notes and
  version line, in every view — the rest passed through `inert`, which replaced Unicode category
  `Cc` with the replacement character and let everything else through. **In the one-shot printout it
  was worse: the repository root and prikk's version line were printed with no filtering at all**, so
  a control character in either reached stdout as itself; only the queued target was filtered.
  (`heads/main`'s id is a validated hex id, so it was never a carrier.) What `inert` let through was
  three kinds of character:
  - **bidirectional controls** (`U+202A`–`U+202E`, `U+2066`–`U+2069`, `U+200E`, `U+200F`, `U+061C`),
    which **reorder the displayed text** — the "Trojan Source" class, CVE-2021-42574. A branch name or
    a patch message could make a line read in an order its bytes do not have;
  - **zero-width and other default-ignorable characters**, which display nothing, so two different
    names looked identical;
  - **whitespace that is not an ordinary space** (`U+00A0`, `U+2000`–`U+200A`, `U+3000`, …), which
    looks like a space or breaks a row.

  These are reachable: prikk 0.51 reports an on-disk filename carrying any of them, and **accepts a
  branch name carrying a bidirectional override or a zero-width space** (measured before this was
  built). 0.9.0's release notes named this gap; this closes it.

  **Two rules now, from the one escape table 0.9.0 built for Patch detail.**
  - **Prose** — messages, refusals, notes, reasons, routes, prikk's version line: every character that
    does not show as itself is written as its escape, in place. `"` and `\` are untouched and nothing
    is quoted, so a refusal still reads as prikk wrote it.
  - **Identifiers** — paths, ref and branch names, key ids, prikk's kind words and status words where
    they tag a row, and **every name in a view added this release**, the ref picker's unpublished
    branch and Compare's paths among them: the same, **and two different identifiers never look
    alike**. An identifier is shown plainly when nothing in it needs an escape and its whitespace is
    unremarkable, which is nearly always; otherwise it is quoted, with every space written as
    `\u0020`, so that no wrapping can collapse, trim or break it. `"a\u0020\u0020b.txt"` is a path
    prikk itself accepts — prikk's own validator does, and a commit would author it.

  **All four values the printout writes now take the same two rules** as the TUI: the repository
  root, `heads/main`'s id and the queued target as identifiers, prikk's version line as prose.

  **The limit, stated:** this is about what reaches the terminal. A terminal that renders an escape
  sequence stikk never sent is outside stikk's reach, and so is a font that draws two different
  characters identically.

### Added

- **Compare: what changed between two points, in prikk's own hunks** (prikk ≥ 0.46) — `FR-033`,
  the last named view stikk had not built. The roadmap said arbitrary-point comparison was refused
  rather than deferred; that predates `prikk diff`, which compares any two points, bare block ids
  included. **Three ways in, each a comparison that is honest where it is offered.** In **History**,
  `m` marks a block and `d` compares it with the selected one, ordered **older → newer** by prikk's
  own publication sequence whichever was marked first. In **History and Block detail** with nothing
  marked, `d` compares the block with **the previous block in this ref's history** — the next older
  row in the loaded lineage, named as exactly that and never as "the parent", because a merge block
  has two parents and neither need be the row above it. On the oldest loaded block `d` says so and
  reads nothing. In **Changes**, `d` compares the worktree with what `commit` would author against,
  naming the queued commits folded into that side.

  **stikk computes no part of a comparison** — no renumbering, no re-hunking, no rename inference.
  prikk's unified hunks are shown as prikk wrote them: the `@@` header and the
  `\ No newline at end of file` note in prikk's words, and every body line as its marker plus its
  content **quoted, with the line's terminator inside the quotes**. So a trailing-space edit, a CRLF
  change and a missing final newline are each visible, and **two lines differing in any byte never
  render alike** — in the one view built to show exactly those edits. A rename names both paths, a
  `mode` entry both modes in octal, a `binary` entry both sizes and content ids and **never bytes**,
  and a path `commit` would refuse carries prikk's refusal verbatim. Where prikk says the hunks are
  not the shortest edit script, it says so. Each entry is bounded, with the withheld byte count said
  out loud, and `v` shows prikk's own fields for the selected entry — bounded too. Below 0.46, stikk
  says it compares from 0.46 on and spawns nothing. **Comparing two different refs is not built**:
  prikk can do it, but the picker that would choose two refs is its own design.
- **The ref picker offers the branch you are on, before its first seal** (prikk ≥ 0.47). Until now
  a brand-new repository had nothing to choose: a branch has no ref pointer until its first `seal`,
  so the picker was empty and stikk offered a guessed `heads/main (not published)` row only when it
  was *completely* empty. prikk 0.47 names that branch in `branch list --format json`, in a field
  built for stikk, and the picker now offers it as its own row — **first**, marked in stikk's own
  words. Selecting it focuses that ref like any other: History shows its queued tier and no sealed
  blocks, and Changes works as it does today. **It is never added to the ref list**, so "has this ref
  published history?" — which stikk answers by membership in that list — still says *no* for it,
  and Changes still opens a fresh repository with *no published history*. Below 0.47 the picker is
  exactly as it was, the older guessed row included; where prikk reports there is no such branch,
  nothing says so.

### Changed

- **Block detail lists any block's files, with each file's mode, at prikk ≥ 0.46.** It listed only
  the ref tip's, and said *"prikk replays only to the ref tip — not shown for an older block"* for
  every older one. That stopped being true when prikk 0.46 added `tree`, which lists the files at a
  bare block id and needs no replay. stikk now asks with the **block's own id**, so the answer is
  about the block you opened rather than wherever the ref has since moved, and the heading says
  *state at this block* where it is not the tip. Each row carries its mode in the same octal Patch
  detail shows (`100644`). **Below 0.46 nothing changes**, and the old sentence is shown only there,
  where it is still true. A file whose mode prikk did not report says so; it is never shown as `0`.
  **A failed read costs Block detail its file list alone** — the block's fields and its patch list
  stay.
- **A control character is shown as its escape, not as `�`.** `\u001b`, `\n`, `\t` say which
  character was there; `�` said only that something was. **`U+FFFD` is now prikk's alone**: prikk
  substitutes it for filename bytes it cannot show, so a `�` on screen means prikk put it there —
  which is what makes commit's *"a name shown with `�` is not the file's real name"* step exact.
- **The Glossary** (`?`) names the quoted-name convention beside the quoted-content one, and lists
  `m` and `d`.
- **The workflows run on node24.** Every GitHub action stikk uses was moved off the deprecated
  node20 runtime; mdBook is installed from a release archive pinned by **version and SHA-256**
  rather than resolved as `latest`, and the Pages deploy is guarded to `main` so a dispatch from
  another branch cannot publish it. Nothing a user of the crates or the binaries can observe
  changes; the attestation keeps its format.

### Fixed

- **A long path in a Changes row is no longer cut at the border.** The tag keeps the first row and the
  path continues on further rows at the entry's indent, hard-split so that nothing is lost, with
  prikk's note after it. A 150-character path at 80 columns now appears whole, in order.
- **A double space in a path no longer collapses**, and neither does a leading or trailing one. Word
  wrapping rebuilt every row from whitespace-separated words, which silently rewrote the three path
  shapes prikk accepts — `a  b.txt`, ` lead.txt` and `say"hi.txt`.
- **History's queued tier no longer clips.** It was one unwrapped row, so at 80 columns its sentence
  was cut at the border mid-word — *"…not this ref's hist"* — and a long ref name in it was cut with
  it. It now wraps, with continuation rows at the tier's own indent; a 60-character ref name appears
  whole, in order. (The same class of defect as the Changes row above, in the view beside it.)
- **The Changes view no longer says a per-file content diff awaits prikk.** It did, and at prikk
  0.46 that stopped being true: `prikk diff` with no arguments *is* that diff. The foot now names
  the `d` key that opens it, or — below 0.46 — says in stikk's own voice that stikk compares from
  0.46 on.

## 0.9.0 — 2026-10-14

**stikk now shows what each patch changed, in prikk's own terms and byte for byte.** `FR-030` has been
unbuilt since 0.1.0: a reader could see that a block held three patches and what their messages said, but
not what any of them did. **Patch detail** opens from Block detail — which now lists every block's patches
— and from the Queue, and renders each operation from prikk's own `show` report: a text edit's spans, a
created file's content and mode, a deleted file's preimage, both blobs of a binary replacement, both
modes of a permission change, and a rename's two paths with the key that asserted it. `v` shows prikk's
own fields instead. **Content is quoted and escaped**, so a whitespace-only edit is visible and nothing
invisible or text-reordering reaches the terminal from it (RFC 035). The other half of this release is
the **prikk 0.46 re-baseline**: a ref with no published history reads again on prikk 0.45 and 0.46, a
rename declaration's fate is **prikk's own verdict** rather than stikk's inference at prikk ≥ 0.44, and a
checkout that stopped part-way is shown (RFC 034). **The validated prikk range is now ≥ 0.28, through
0.51.0**, and the real-binary suite drives 42 cases against real prikk binaries at 0.28.0 and 0.51.0, on
Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position; these land in 0.9.0, grouped by
crate in dependency order. `stikk-model`, `stikk-state` and the `stikk` launcher are unchanged.

| Crate | Change |
|---|---|
| `stikk-prikk` | the `Prikk` trait gains `show(&self, repo: &Path, id: &str) -> Result<ShowReport>`, **with no default** — every implementor must add it |
| `stikk-prikk` | `Orientation` gains `interrupted_materialization: Option<String>` — prikk's own sentence for a checkout that stopped part-way, or `None` |
| `stikk-prikk` | `WorktreeStatus` gains `refused_declarations: Option<u64>` — `None`, never `Some(0)`, where prikk states no declaration verdict stikk reads |
| `stikk-prikk` | `RenameDeclaration` gains `resolution: Option<DeclarationResolution>`, `refusal: Option<String>`, `content_changed: Option<bool>` and `mode_changed: Option<bool>` — all `None` below prikk 0.44 |
| `stikk-core` | `BlockDetailView` gains `patches: BlockPatches` — the block's own patches, listed, unreported below prikk 0.39, or a failed read |
| `stikk-core` | `ChangesView` gains `refused_declarations: Option<u64>`, and `DeclaredRename` gains `resolution`, `refusal`, `content_changed` and `mode_changed` |
| `stikk-core` | `OrientationView` gains `interrupted_materialization: Option<String>` |
| `stikk-core` | `QueuedPatchView` gains `detail_message: PatchMessageState` — the message in the three states Patch detail needs, beside the line the Queue already showed |
| `stikk-core` | `CommitPreviewOutcome` gains a variant, `WouldRefuseDeclarations(Vec<RefusedDeclaration>)` — breaking for an exhaustive `match` |
| `stikk-tui` | `Screen` gains a variant, `PatchDetail { view, raw, source, refreshing, offset }`, and `Screen::BlockDetail` and `Screen::Queue` each gain `cursor: usize` |
| `stikk-tui` | `Focus` gains a variant, `PatchDetail(&PatchDetailView, bool, &Cell<u16>)`; `Focus::BlockDetail` gains a second field and `Focus::Queue` a third, both the `usize` cursor |
| `stikk-tui` | `Overlay` gains a variant, `CommitWouldRefuseDeclarations { declarations }` — breaking for an exhaustive `match` |

Every struct above is constructed with struct literals by anyone scripting a `NullBackend` or rendering a
view, and none is `#[non_exhaustive]`; a pattern that names every field without `..`, or matches a tuple
variant, no longer compiles. **No public signature changed, and no public function, trait method, type or
re-export was removed.** The MSRV is unchanged at 1.88.

**Additive**, and not listed above:

- **`stikk-prikk`:** the `escape` module (`needs_unicode_escape`, `escape_into`, `quoted`); the constant
  `JSON_REPORTS_FROM_MINOR`; the `show-report-v1` types `ShowReport`, `ShownPatch`, `PatchOperation`,
  `OperationContent`, `FileContent` and `BinaryBlob`; `DeclarationResolution` and its `label`; and
  `NullBackend::with_show`, `NullBackend::with_show_refusal` and `NullBackend::show_calls`.
- **`stikk-core`:** the `patch` module — `PatchDetailView`, `OperationView`, `OperationRow`,
  `PatchMessageState`, `patch_detail` and `patch_detail_in_block` — plus `BlockPatches`, `BlockPatchRow`,
  `RefusedDeclaration`, `Notation`, `glossary::notations`, `DeclaredRename::is_rename`,
  `DeclaredRename::content_sentence`, the constants `CONTENT_DISPLAY_BYTES`, `NO_PATH_REPORTED` and
  `AS_AT_BLOCK_END`, and the re-exports `DeclarationResolution` and `CONTENT_FROM_MINOR`.
- **`stikk-tui`:** `PatchSource`, `App::toggle_raw`, and `text::wrap_verbatim`.

### Added

- **Patch detail** (`FR-030`), at prikk ≥ 0.39: one patch's operations, each under prikk's own kind word
  with prikk's own fields — the span a text edit replaced and its replacement, **as spans**, never line
  numbers or invented context; a created file's content and mode; a deleted file's preimage; a binary
  replacement's two blob ids and sizes, **never its bytes**; a permission change's two modes; and a
  rename's two paths with the AUTHOR key that asserted it. `v` toggles prikk's own fields for the
  operation. It opens from **Block detail**, which now lists
  every block's patches with each patch's message joined by patch id, and from the **Queue**, which gained
  a selection; opening from a block spawns no second read (RFC 035).
  **Limit:** Patch detail starts at prikk 0.39, stikk's JSON floor. Below that it says so in stikk's own
  voice, rather than showing an empty patch.
  **Limit:** in a block of more than one patch, a node-addressed path is labelled *as at the end of this
  block*, because prikk resolves a sealed patch's path against the state after **all** of the block's
  patches — so patch 1 can be reported under a name a later patch gave the file. stikk renders prikk's
  value and labels it; it never corrects the name from a later rename. prikk has said it will resolve each
  patch at that patch in a future release.
- **Content is shown byte for byte.** Every content row is quoted, one row per source line with the line's
  own terminator inside the quotes, and wrapped by hard-splitting rather than on whitespace, so a
  re-indent, a tab turned into spaces, a double space, trailing whitespace and a removed trailing newline
  are all visible — each of which used to render as *no change at all*. Inside the quotes the spelling is
  prikk's own JSON: `\n`, `\t`, `\"`, `\\`, and `\uXXXX` for **every character that does not show as
  itself** — control characters, bidirectional overrides ("Trojan Source"), zero-width and other
  default-ignorable characters, and any whitespace that is not an ordinary space. Visible text stays as
  itself. Two lines that differ in any byte never look alike. The Glossary (`?`) names the notation.
  **Limit:** this is Patch detail's content only. **Paths, messages and ref names in every view still pass
  bidirectional and zero-width characters through** — stikk's `inert` neutralises control characters only.
  That gap predates this release and is not closed by it.
- **A binary file's create or delete shows its blob id and byte count**, the same as a binary replacement,
  and never its bytes. Where prikk reports content it does not hold, stikk says so and names the blob id
  it could not read.
- **A checkout that stopped part-way is shown** in Orientation, in prikk's own words, at prikk ≥ 0.43. It
  blocks commit's preview, while Changes and History keep working (RFC 034).

### Changed

- **The validated prikk range is `>= 0.28`, through `0.51.0`** (was `0.46.0` on `main`, `0.42.0` in the
  published 0.8.0; `ASM-2`). A newer prikk still runs, and stikk says the range is unvalidated rather than
  pretending to know it.
- **A rename declaration's fate is prikk's own verdict at prikk ≥ 0.44**, not stikk's inference: prikk's
  `resolution` — a rename, a deletion, an ignored deletion, a never-tracked destination, or a refusal —
  each with its own sentence. Below that band stikk infers as 0.8.0 did. **A renamed file's content and
  mode changes also come from prikk** where prikk reports them; where it reports nothing, stikk says
  nothing, because unknown is not "unchanged" (RFC 034).
- **A declaration prikk would refuse makes commit unavailable**, with prikk's refusal verbatim and no way
  out in stikk's words — checked before the clean-worktree case, so prikk's verdict stays visible on a
  worktree prikk itself calls clean. In 0.8.0 this was named but never prevented (RFC 034).
- **prikk's no-repository and too-old-binary answers are environment errors**, matched on prikk's own
  clauses with no format number parsed — not refusals of something the user did (RFC 034).
- **A failed read of a block's patches costs the patch list only.** The block's own fields, and the tip's
  replayed state files, do not start depending on a read that did not exist before this release; the
  section says what failed, in the usual classes (RFC 035).

### Fixed

- **On prikk 0.45 and 0.46, a ref with no published history refused** the Changes view, History and
  commit's preview — the state every new repository is in, measured against the published 0.8.0. stikk now
  re-runs the command without `--ref` and **accepts the report only when it names the ref that was asked
  for**; every other outcome returns prikk's original refusal, and an absent ref still refuses. Nothing
  consults the current branch, so one ref's name can never leak into another ref's answer (RFC 034).
  **prikk fixed this upstream in 0.47.0**, and stikk measured it again at 0.51, so the retry now matters
  on those two releases alone.

## 0.8.0 — 2026-09-16

**stikk stops describing a repository it has stopped watching.** 0.7.0 made stikk show what a change will do
before it does it; 0.8.0 is about the screen staying true — while another terminal works in the same repository,
and where prikk's own report has a shape stikk was reading too simply. **stikk now notices a commit, seal or
branch switch made outside it**, refreshes what is on screen, says so, and makes an open confirmation stale at
once (RFC 031). **A `prikk mv` is shown as the rename it will author**, counted beside the other changes, and a
declaration prikk will *not* author as a rename is named instead of counted (RFC 032). **A ref with no published
history is named as one**, in place of the "against baseline" it has no baseline for. `r` refreshes in place, and
every refresh re-reads the ref its own screen shows. The real-binary suite now drives 32 cases against real prikk
binaries at 0.28.0 and 0.42.0, on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position; these land in 0.8.0, grouped by crate in
dependency order. `stikk-model`, `stikk-state` and the `stikk` launcher are unchanged, and `stikk-prikk` is additive
only.

| Crate | Change |
|---|---|
| `stikk-core` | `changes_view` returns `ChangesRead { view, history }` instead of `ChangesView`: whether the ref has published history travels **beside** the view, never inside it, so a commit's re-read at Enter still builds an equal view. `ChangesView` itself gains `declared_renames: Vec<DeclaredRename>` and `renames: u64`, both derived from prikk's worktree report alone |
| `stikk-core` | `ChangeEntry` gains `rename: Option<RenameHalf>` — which half of a paired declared rename this entry is, or `None` |
| `stikk-core` | `ConfirmationSummary` gains `history_notice`, `rename_note` and `declaration_notices` |
| `stikk-core` | `CommitPreviewOutcome::Ready`'s `preview` becomes `Box<CommitPreview>`, as its `token` already was (`clippy::large_enum_variant`, after the view grew) |
| `stikk-tui` | `Screen::Changes` gains `refreshing: Option<u64>` and `history: RefHistory` — the in-place refresh slot, and the publication state kept beside the view |
| `stikk-tui` | `Screen::BlockDetail(BlockDetailView)` becomes `Screen::BlockDetail { reff, view, refreshing }`: the ref the detail was read for, which a refresh re-reads, and its own refresh slot |
| `stikk-tui` | `Focus::Changes` gains a third field, `&RefHistory` |
| `stikk-tui` | `Overlay::Confirmation`'s `summary` becomes `Box<ConfirmationSummary>` (`clippy::large_enum_variant`, after the summary grew) |

Every struct above is constructed with struct literals by anyone rendering a view or driving the app, and none is
`#[non_exhaustive]`; a pattern that names every field without `..`, or matches a tuple variant, no longer compiles.
**One public signature changed** — `changes_view` — and **no public function, trait method or re-export was
removed.** The `Prikk` trait is unchanged. The MSRV is unchanged at 1.88.

**Additive**, and not listed above:

- **`stikk-core`:** the `ChangesRead`, `DeclaredRename`, `DeclarationState`, `RenameHalf`, `RefHistory` and
  `UnpublishedQueue` types; `ChangesView::content_note`, `DeclaredRename::notice`, `RenameHalf::annotation`,
  `RenameHalf::is_destination`, `RefHistory::from_facts`, `RefHistory::changes_headline` and `RefHistory::card_line`;
  and the `RENAME_CONTENT_NOTE` and `RENAMES_ALSO_COUNTED` sentences.
- **`stikk-prikk`:** `NullBackend::with_refs_refusal`.
- **`stikk-tui`:** `App::tick` and `App::focus_gained`, which take the current `Instant`.

### Added

- **stikk notices a change made outside it** — a commit, seal or branch switch in another terminal — when the
  terminal regains focus, or within 5 seconds while stikk is idle. It refreshes what is on screen, in place, and says
  *"repository changed outside stikk — refreshed"*. A commit or seal confirmation open at that moment becomes stale
  at once, with one next step: preview again. **The check is silent** — never counted in `⟳ n`, never in the
  Background Operations list, and it says nothing when it fails — and it is never sent while a request of stikk's own
  is running, so stikk can never take its own commit for an outside change (RFC 031).
  **Limit:** an edit to a file in the worktree is not a repository change and is not noticed this way. It is caught at
  Enter (RFC 030), by `r`, or by opening Changes.
- **A file renamed with `prikk mv` is shown as the one rename prikk will author**, on the Changes view and in
  commit's confirmation, whenever prikk lists both halves: prikk's `missing` and `untracked` rows both stay, each
  annotated as half of one declared rename, and the counts gain `renames N` at prikk ≥ 0.38. The untracked filter
  never hides a rename's destination (RFC 032).
  **Limit:** prikk does not report whether a renamed file's content also changed, and stikk says so — **except while
  prikk reports that the commit would be refused, when stikk says nothing at all, because prikk would author
  nothing.**
- **A declaration prikk will not author as a rename is named, and never counted** (RFC 032): its destination is not a
  file in the worktree, so prikk records a deletion; or its source is present again, and prikk refuses the commit
  until the declaration is resolved. Where the destination is gone too, stikk names the way out it measured at prikk
  0.42.0 — `prikk mv {new} {old}` in a terminal drops the declaration — and offers none where it measured none. A
  clean worktree holding such a declaration says that, rather than only "nothing to commit". **This is a notice, not a
  prevention:** stikk makes commit unavailable only on prikk's own verdict.

### Changed

- **`r` refreshes in place, and refreshes more.** The Changes view and the tip's Block detail now refresh too, beside
  Orientation, History and the Queue; each view stays on screen while its read runs, and Changes keeps its untracked
  filter. An older block's detail cannot change and is not re-read (RFC 031).
- **Every in-place refresh re-reads the ref its own screen shows**, not the focused ref: a History or Block-detail
  screen opened for one ref stays that ref's after the ref picker moves focus elsewhere (RFC 031).
- **The Changes operation reads more of prikk in one go**: `worktree-status`, then `refs()` for whether the ref is
  published, then `status` for the queue those words depend on; commit's preview reads `refs()` beside the reads it
  already made. **Three reads are not one instant**, so a terminal `prikk seal` landing between them can show the
  no-published-history words once for a ref just published — **stated rather than hidden**: RFC 031's check notices
  and refreshes within five seconds, and RFC 030's change token stops a confirmation armed on the old state (RFC 032).

### Fixed

- **A ref with no published history no longer reads as untracked files "against baseline"** — there is no baseline
  (RFC 032). stikk names it, on the Changes view and under commit's targets, in the words prikk's own facts support:
  **that a commit would be the ref's first**, or — once patches are queued for that ref and nothing is sealed — **that
  those queued patches are its baseline**. A queue belonging to another ref claims nothing about this one.

## 0.7.0 — 2026-09-15

**stikk shows what a change will do — and no longer makes a change it did not show.** 0.6.0 made stikk
say what it knows; 0.7.0 is about the moment you decide. **A confirmed commit authors the worktree its
preview showed**: if the repository or the worktree changes between preview and Enter, stikk says which,
and commits nothing (RFC 030). **Commit is unavailable, with prikk's reasons, when prikk says it would
refuse**, and the unsupported paths stikk has counted and never listed since 0.1.0 are listed (RFC 027).
**The Queue view** (`Q`) lists each queued patch, **the seal confirmation names the patches it freezes**,
and History no longer puts another ref's queue on this ref's lineage (RFC 028). **The validated prikk
range moves to 0.42**, and stikk opens on prikk's current branch, shows prikk's default beside its own
focus when the two differ, and names both refs on a confirmation (RFC 029). The real-binary suite drives
all twelve seam methods, at prikk 0.28 and 0.42 on Linux, macOS and Windows.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position; these land in 0.7.0, grouped by
crate in dependency order:

| Crate | Change |
|---|---|
| `stikk-model` | `ChangeToken::compose` gains a fourth parameter, `current_branch: &CurrentBranch` |
| `stikk-model` | `StikkError::Stale` gains a field, `cause: StaleCause` — breaking for anyone constructing it or destructuring it without `..`; its `Display` now names the repository or the worktree |
| `stikk-prikk` | the `Prikk` trait gains `queue(&self, repo) -> Result<QueueReport>` — every implementor must add it |
| `stikk-prikk` | `WorktreeEntry` gains `authoring: Authoring` — prikk's per-entry commit verdict: authored, refused with prikk's reason, or unreported below prikk 0.39 |
| `stikk-prikk` | `WorktreeStatus` gains `refused: Option<u64>` (`None` below prikk 0.39, never `Some(0)`) and `declarations: Vec<RenameDeclaration>`, and its `queued_elsewhere` changes type from `Option<String>` to `Option<QueuedElsewhere>` — prikk's sentence (`Note`) below 0.39, or prikk's queued ref (`Ref`) at ≥ 0.39 |
| `stikk-prikk` | `Orientation` gains `current_branch: CurrentBranch` |
| `stikk-core` | `commit_confirm_and_execute` takes a `CommitToken` instead of a `PreviewToken`, and no longer takes `reff: &str` — the commit is authored onto the ref the preview was built for |
| `stikk-core` | `CommitPreviewOutcome` gains a variant, `WouldRefuse(Vec<RefusedPath>)` — breaking for an exhaustive `match` — and its `Ready` variant's `token` changes type from `Box<PreviewToken>` to `Box<CommitToken>` |
| `stikk-core` | `ChangeEntry` gains `authoring`; `ChangesView` gains `refused` and `declarations`, and its `queued_elsewhere` changes type as `WorktreeStatus`'s does |
| `stikk-core` | `ConfirmationSummary` gains `branch_notice: Option<String>` and `freezes: Option<FrozenPatches>` |
| `stikk-core` | `OrientationView` gains `current_branch`, and `HistoryView` gains `queued_target: Option<String>` |
| `stikk-core` | `Presentation::Stale` gains `cause` and `headline` |
| `stikk-core` | `Command` gains `needs_focused_ref: bool` |
| `stikk-tui` | `App::focused_ref` returns `Option<&str>` instead of `&str` — `None` until a ref is focused, and `App::open` no longer focuses `heads/main` before the first Orientation read |
| `stikk-tui` | `Overlay` gains a variant, `CommitWouldRefuse { paths }` — breaking for an exhaustive `match` — and `Overlay::Stale` gains `cause` and `headline`, `Overlay::RefPicker` gains `unpublished_main`, and `Overlay::Palette` gains `ref_focused` |
| `stikk-tui` | `Screen` gains a variant, `Queue { view, refreshing, offset }`, and `Focus` gains `Queue(&QueueView, &Cell<u16>)` — breaking for an exhaustive `match` |

Every struct above is constructed with struct literals by anyone scripting a `NullBackend` or rendering a
view; none is `#[non_exhaustive]`. **Three public signatures changed** — `ChangeToken::compose`,
`commit_confirm_and_execute` and `App::focused_ref` — and **the `Prikk` trait gained one method**, `queue`.
No public function, trait method or re-export was removed. The MSRV is unchanged at 1.88.

**Additive**, and not listed above:

- **`stikk-model`:** the `CurrentBranch` and `StaleCause` types.
- **`stikk-prikk`:** the `Authoring`, `QueuedElsewhere` and `RenameDeclaration` types; the queue's
  `QueueReport`, `Queue`, `QueueTarget`, `QueueThreshold`, `ThresholdStatus`, `QueuedPatch`,
  `QueuedMessage`, `QueuedOperation` and `QueuedPath`; and `NullBackend::with_queued_elsewhere_ref`,
  `with_worktree_status_on_reread`, `with_worktree_status_refusal_on_reread`, `commit_calls`, `with_queue`
  and `with_queue_refusal`.
- **`stikk-core`:** the `RefusedPath`, `CommitToken`, `FrozenPatches`, `QueueView` and `QueuedPatchView`
  types; `queue_view`, `queued_elsewhere_clauses`, `would_refuse_next_steps`, `stale_headline`,
  `stale_gloss`, `branch_notice` and `unshown_patches_line`; `ChangeKind::label`, `HistoryView::queued_tier`,
  `Command::available` and `Command::unavailable_reason`; `NO_FOCUSED_REF_REASON` and `SHORT_ID_CHARS`;
  `Target::Queue` and `OperationContext::LoadQueue`, each on a `#[non_exhaustive]` enum; and re-exports of
  `Authoring`, `QueuedElsewhere` and `RenameDeclaration`.
- **`stikk-tui`:** the `RefFocus` type, `App::ref_focus` and `App::open_queue`.

### Added

- **An entry commit would refuse is marked refused in the Changes view**, with prikk's reason verbatim
  beside it and its kind still shown, and the header counts refusals. prikk ≥ 0.39 reports this per
  entry, from the same classifier `commit` uses. Below 0.39 the view says the verdict is not reported —
  never "0" (RFC 027).
- **Commit is unavailable, with prikk's reasons, when prikk says it would refuse.** One refused entry
  refuses the whole commit, so at prikk ≥ 0.39 stikk no longer offers a commit prikk has already said it
  will refuse. It lists each refused path with prikk's reason, and says what to do: remove or replace the
  path, or list it in `.prikkignore` — which is then part of that commit. Below 0.39 commit is offered as
  before, and prikk's refusal comes back verbatim (RFC 027).
- **The Queue view** (`Q`, or the palette) lists each queued patch: its id, its operations — a rename as
  *from → to* with the key that asserted it, and a node no longer in the baseline named as one — and, on
  prikk ≥ 0.42, its message. It shows the queue's target ref and thresholds, scrolls when the queue is
  taller than the screen, and needs no focused ref. On prikk 0.39–0.41 it says once that prikk does not
  report a queued patch's message; below 0.39 it shows the count and target and says prikk does not list
  queued patches, never an empty list (RFC 028).

### Changed

- **`worktree-status` is read as JSON at prikk ≥ 0.39**, like `log`, `branch` and `tag` already are. The
  report is held to its schema: an authoring verdict prikk never emits, or a refused count that
  disagrees with the entries, is refused rather than guessed at (RFC 027).
- **At prikk ≥ 0.39 the queued-elsewhere warning is in stikk's words**, labelled as stikk's, because
  prikk's JSON report carries only the queued ref. It keeps every claim prikk's own sentence makes — the
  queue holds unsealed patches for that ref, that is real committed work not shown here, an untracked
  entry may be exactly that work, and nothing should be deleted on this view alone — and a test holds it
  to that sentence clause by clause. Below 0.39 prikk's sentence is still shown verbatim (RFC 027 F6).
- **The validated prikk range is `>= 0.28`, through `0.42.0`.** The real-binary suite passed unchanged at
  0.28 and 0.42 on Linux, macOS and Windows, and the captured fixtures were re-verified against the 0.42
  binary, except the few that record a state 0.42 cannot produce (two pre-0.33 log histories, and RFC
  027's captures of 0.28 and 0.41) (RFC 029).
- **On prikk ≥ 0.42, commit is unavailable, with prikk's reason, when a file's name cannot be a
  repository path** — a backslash in it, or bytes that are not UTF-8. prikk 0.42 began reporting those
  paths as ones `commit` would refuse, and stikk already declines to offer a commit prikk has said it
  will refuse. This is the first release in which a user sees it happen (RFC 029).
- **Where stikk opens.** On prikk ≥ 0.42, stikk opens focused on prikk's current branch. Below 0.42, or
  when prikk reports its pointer unresolved, it opens on `heads/main` only when that is published, and
  otherwise opens the ref picker with no ref focused; until a ref is focused, History, Changes, commit and
  seal say why they are unavailable, and an empty repository's picker offers `heads/main (not published)`.
  Choosing another ref in stikk still never moves prikk's current branch or touches the worktree (RFC 029).
- **The status bar shows `prikk's default: <branch>` beside stikk's focus when the two differ**, and the
  Orientation view shows prikk's current branch whole. When the status bar is too narrow it gives up, in
  order, its key hint, then the repository name (shortened with `…`), then prikk's default (shortened with
  `…`), then that segment — and never cuts the focus, the queue count or the signing badges (RFC 029).
- **Commit and seal confirmations name both refs when they differ**: the ref being targeted, and prikk's
  current branch — the ref prikk uses when no `--ref` is given. It is a notice, not a block (RFC 029).
- **On prikk ≥ 0.42, switching branches outside stikk counts as a repository change.** A terminal
  `prikk branch switch` moves no branch, tag or queue, so stikk used not to notice it; its current branch
  is now part of what stikk compares, and a commit or seal confirmation armed before the switch is stale
  (RFC 030).
- **A stale confirmation now says whether the repository or the worktree changed**, and no longer
  attributes the change to "another writer". The worktree wording names what stikk compares: which paths
  prikk lists, their status, prikk's verdict on them, and rename declarations (RFC 030).
- **On prikk ≥ 0.39, the seal confirmation names each patch it will freeze**, by short id, with its
  message on prikk ≥ 0.42. When they do not all fit, it shows as many as fit and says how many more are
  not shown, and that the Queue view lists them all; nothing else on the card gives up room for the list.
  Below 0.39 it says prikk does not list queued patches (RFC 028).

### Fixed

- **The Changes view lists unsupported paths.** Since 0.1.0 it counted them in its header and showed
  none of them: prikk names a path it cannot represent `unsupported-path`, and stikk matched
  `unsupported`, a word prikk has never printed, so every such line was dropped. Those paths also block
  commit, and prikk's reason is now visible beside each one. An entry of any kind stikk does not model
  is now listed too, rather than dropped (RFC 027 F0).
- **Every count in the Changes header is on screen at 80 columns.** The counts line used to clip
  `unsupported N` — the one number F0 is about — and now takes two rows. The headline counts the entries
  listed, so it matches the list (RFC 027).
- **An entry of a kind stikk does not model shows prikk's own word** in its tag, rather than stikk's
  `changed` (RFC 027).
- **prikk's queued-elsewhere warning is readable in full at 80 columns.** Below prikk 0.39 stikk shows
  prikk's sentence verbatim, and it was one unwrapped row: at 80 columns it stopped after the first
  clause, so "real, committed work" and "do not delete" were never on screen. It now wraps, prikk's
  words unchanged, with the quote bar on every row (RFC 027).
- **History no longer shows another ref's queued patches as this ref's "not yet sealed" tier.** The queue
  belongs to one ref, and History put its count on every ref's lineage. The tier now says whose queue it
  is — this ref's, another ref's by name, or one prikk reports no target for — and shows no line when
  nothing is queued (RFC 028 F5).
- **The Glossary no longer says prikk has no current-branch pointer.** That was true below prikk 0.42.
  From 0.42, `.prikk/current-branch` names a default for `--ref`, which prikk calls "a default, never an
  authority" — still not a HEAD (RFC 029).

### Security

- **A confirmed commit no longer authors content its preview did not show.** Before 0.7.0, a commit
  could be authored — and signed with your AUTHOR key — holding content the preview never showed, which
  is threat model `T-T4` exactly. Between a commit's preview and its confirmation, a terminal
  `prikk branch switch`, a file added or removed, or a `prikk mv` went straight into the commit, onto the
  ref the preview showed, with nothing on screen saying so. A file added was measured at prikk 0.28 and
  0.42; a branch switch and a `prikk mv`, which need prikk 0.42 and 0.38, were measured at 0.42. stikk now
  re-reads what prikk reports about the worktree immediately before committing; if it no longer matches
  the preview, stikk says the worktree changed and commits nothing. **A change made outside stikk between
  preview and Enter — an editor's autosave, a build writing a file that is not ignored — now makes the
  confirmation stale, and you preview again.** **What this cannot see is stated rather than implied
  away:** a further edit to a file the preview already listed as modified, and anything that changes in
  the moment between that re-read and prikk's own commit (RFC 030).

## 0.6.0 — 2026-09-13

**stikk says what it knows.** 0.5.0 made stikk checked against a real prikk; 0.6.0 makes it honest about
what it can and cannot tell you. **Signing readiness is read from prikk itself** instead of guessed from
your environment — which fixes a picture that was wrong in both directions on the prikk that is current
(RFC 026). **Confirmations name the key that will sign** and say whether it is already bound to this
repository, and a key prikk publishes as an example is flagged every time (RFC 023, RFC 026). **Overlays
size themselves by measurement**, so seal's confirmation shows how to confirm for the first time and no
list hides its own selection (RFC 024). **The validated prikk range moves to 0.41**, three releases, one
of which changed how prikk is configured at all (RFC 026). And **the real-binary suite now drives all
eleven seam methods**, correcting an undercount 0.5.0 shipped (RFC 022, and `readiness` in this
release's preparation).

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position; these land in 0.6.0:

| Crate | Change |
|---|---|
| `stikk-model` | `Readiness`'s `author_ready: bool` and `maintainer_readiness` become `author` and `maintainer`, each a `RoleReadiness` mirroring prikk's own `binding` vocabulary |
| `stikk-model` | `MaintainerReadiness` is removed; `RoleReadiness` replaces it |
| `stikk-prikk` | the `Prikk` trait gains `readiness(&self, repo)` — every implementor must add it |
| `stikk-core` | `present()` gains a third parameter, `prikk_minor: Option<u32>` |
| `stikk-core` | `ConfirmationSummary` gains `signing_key_id`, `signing_key_claim` and `signing_key_is_published_example`; `OrientationView` gains `prikk_minor` and `stale_seed_variables` — breaking for anyone constructing either with a struct literal |
| `stikk-tui` | `Overlay::Glossary` becomes `Overlay::Glossary { offset }` — the Glossary scrolls now, and its scroll position lives on the variant |

Everything else new is additive: `RoleReadiness` and `Binding`; `ReadinessReport` and `RoleDetail`;
`stikk_prikk::key_id`; `stikk_prikk::env::stale_seed_variables` and `StaleSeedVariables`;
`stikk_model::example_keys` with `ExampleKey` and `published_example`; `KeyClaim` and
`signing_key_claim`; `NullBackend::with_readiness`; and `stikk_tui::text::wrap_indented`.

### Added

- **Commit's and seal's confirmations name the key id that will sign — and say how far that can be
  trusted.** On prikk ≥ 0.41 stikk reads the id from `prikk key status`, which always has one (it falls
  back to the role's own name when `PRIKK_<ROLE>_KEY_ID` is unset). A key this repository already
  records is stated plainly; a key that has never signed here says *this signature binds it*; on an
  older prikk that cannot report which key will sign, stikk says it is naming the id it will pass rather
  than one prikk confirmed. With no key configured, no id line is shown at all.

- **The glossary's code explanations are reachable.** Seven explanations — for schema skew, a full
  queue, a trust refusal, the Windows path refusal and others — were written and rendered nowhere: a
  refusal card named a code with no way to read it. The Glossary & Help overlay now lists them, and it
  **scrolls and wraps** (`↑`/`↓` or `j`/`k`; the panel's own Keys section says so). Wrapping without
  scrolling was tried in 0.4.1 and reverted, because it hid content rather than showing it.

- **An explanation for prikk's backslash-path refusal**, shown beside prikk's own words. `invalid name:
  backslashes are not allowed in repository paths` has two causes that need opposite fixes: on Windows
  with prikk 0.28, prikk built the path itself and the fix is upgrading prikk; anywhere else, a file
  really does have a backslash in its name. stikk knows the platform and your prikk version, so it shows
  only the cause that can apply — both only on Windows at prikk 0.28, where both genuinely can.

### Changed

- **The validated prikk range is now `>= 0.28`, through `0.41.0`** (was `0.38.0`) — prikk 0.39, 0.40 and
  0.41. prikk 0.40 moved signing seeds out of the environment and into a key directory; see `### Fixed`
  for what that did to stikk.

- **`log`, `branch` and `tag` are read as JSON on prikk ≥ 0.39**, and as text below it. These were the
  last of stikk's text parsing, and each had cost a re-baseline. Each report's schema name is checked
  before anything is read from it, so an unknown version is refused rather than guessed at.

- **Overlays size themselves by measurement rather than estimate**, and say when a terminal is too short
  to show everything (`lines 19–40 of 40`) instead of clipping in silence. A test asserts this over every
  overlay, and a new overlay does not compile until it is covered.

- **The real-binary suite drives all eleven `Prikk` seam methods** at both ends of the supported range,
  asserting what the repository is rather than that a string parsed — including `readiness`, checked
  against prikk's own `key status` output. It also provokes a genuinely held lock and the full-queue
  precondition against real binaries, so the next re-baseline catches a class-word change by itself.

  **Correcting 0.5.0's entry:** that release said the suite covered *"four of the nine surfaces"*. There
  were ten seam methods then, not nine, and `handshake` was already driven by every test — so 0.5.0
  shipped covering **five of ten**. That section is left as released.

- **A failed suite run says in one line** whether the harness could not build a repository or stikk got
  an answer wrong.

- **Release workflow actions moved off Node 20**: `actions/checkout` to v5 in every workflow, and
  `softprops/action-gh-release` to v3 in both release steps (its only change is the Node 24 runtime).

- **Recorded, not yet acted on: prikk 0.41 marks paths a commit would refuse.** `worktree-status` now
  reports `refused paths: N` and tags each such entry `[refused: <reason>]`, which is how a worktree
  symlink finally explains why it blocks a commit. stikk shows prikk's per-path text verbatim; it does
  not yet count those paths or treat them differently.

### Fixed

- **Signing readiness was wrong on prikk ≥ 0.40, in both directions.** stikk decided readiness from
  whether `PRIKK_*_SEED` was set in your environment, and prikk 0.40 stopped reading it. So stikk
  **hid commit and seal from users who could perform them** — anyone using the key directory, which is
  what `prikk setup` produces — and **offered them to users prikk would refuse**, anyone with an old
  exported seed. On prikk ≥ 0.41 stikk asks `prikk key status`, which answers from the same computation
  `commit` and `seal` use, and withholds an action prikk would refuse — a key that does not match this
  repository's record, or a maintainer key the repository has not adopted — instead of offering a
  failure. On **prikk 0.40 exactly**, which has no way to ask, stikk reports readiness as **unknown**,
  says why, and points at 0.41. A `PRIKK_*_SEED` still set on a prikk that ignores it is called out.

- **Seal's confirmation shows `Enter to confirm · Esc to cancel`.** It never had — at any terminal size,
  on the path every user takes — since seal shipped in 0.4.0: the confirmation's own explanation wrapped
  to more rows than the overlay had reserved, and the instruction fell outside the box.

- **The commit message prompt shows its footer and the text being typed** at 80×24, for the same reason.

- **Lists keep their selection on screen.** The ref picker rendered from the top and clipped, so holding
  `↓` past the fold moved the selection somewhere invisible — since 0.1.0. `Recent refusals` had the
  same defect (it holds fifty entries and about twenty fit at 80×24). Both now scroll with the cursor,
  and the command palette, whose ten commands fit today, is covered for when they stop fitting.

- **A long refusal keeps its quote bar on every wrapped row**, so you can tell prikk's words from
  stikk's all the way down, not only on the first line.

- **prikk 0.28 cannot commit a file in a subdirectory on Windows**, and Getting Started now says so. The
  defect is prikk's and was fixed in prikk 0.29.0; it is documented because 0.28 is still supported.

- **`StikkError::LockConflict`'s documentation** described a presentation stikk stopped using in 0.4.0.
  Documentation only.

### Security

- **`C-S2` is implemented: prikk's published example keys are flagged.** A signature made with a key
  from prikk's own documentation is forgeable by anyone who has read it. stikk compares the public key
  that would sign against the two example keys prikk publishes in its user-facing documentation and
  warns on **every** confirmation that would use one — persistently, not a dismissable notice. It covers
  the documentation examples, which is where a person following a guide copies a key from; it cannot
  cover values in prikk's tests or issue comments, which prikk's own rule also names and no list can
  enumerate. The threat model states both halves. No secret is stored: the values compared are public
  keys.

- **stikk now invokes `prikk key status`, and it is the only `prikk key` subcommand it may invoke.** The
  rule (`C-I1e`) forbids stikk creating key material or reading a seed; `key status` does neither — prikk
  describes it as *"reads only, signs nothing"*. The source-level guard that enforces the rule was
  narrowed to exactly that subcommand and still refuses `key generate`, `key public` and any other,
  however the call is formatted.

- **No seed value is read anywhere in stikk**, on any prikk version. The two modules that touch signing
  variables — presence in `stikk_prikk::env`, key ids in `stikk_prikk::key_id` — are each held to that by
  a source-level test, and no other shipped code names a seed variable except in text shown to you.

## 0.5.0 — 2026-09-12

**stikk is checked.** 0.4.0 was the release where stikk writes; this is the one where what it writes is
verified against a real prikk rather than against captured strings and a person's memory. Four
increments: a **real-binary integration suite** drives commit and seal against actual prikk binaries at
both ends of the supported range, asserting what the repository *became* rather than what stikk parsed
(RFC 019); a **supply-chain gate** runs advisories and licences over the dependency tree, because the
advisory that forced this release's MSRV raise was found by a person reading a report and nothing in CI
would have caught it (RFC 020); the **validated prikk range moves 0.33 → 0.38**, five releases at once
and the first re-baseline a machine performed (RFC 021); and a **fabricated worktree entry** — stikk
showing a file that does not exist — is fixed (RFC 021 F0). The security-relevant half of that list is
under `### Security`, including what the suite does *not* cover.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position; these land in 0.5.0:

- **The minimum supported Rust version is now 1.88** (was 1.85). Raised to clear
  [`RUSTSEC-2026-0009`](https://rustsec.org/advisories/RUSTSEC-2026-0009.html), a parsing DoS in the
  `time` crate that stikk carries transitively through ratatui's calendar widget (never rendered, but
  not optional in the facade stikk depends on) — the fix needs `time >= 0.3.47`, which needs Rust 1.88.
  A consumer on an older toolchain can see plainly what they're being asked to trade for.
- **ratatui 0.29 → 0.30**, the dependency the MSRV raise rode in on. **stikk declares no API change of
  its own from it** — no struct gained or lost a field, no signature changed shape — **but ratatui is a
  *public* dependency of `stikk-tui`, so the major propagates**: `Palette`'s five colour fields are
  `ratatui::style::Color`, and `stikk_tui::shell::render` takes a `&mut ratatui::Frame`. A consumer of
  `stikk-tui` must therefore move to ratatui 0.30 as well — recompiling against 0.29 will not work, and
  that is the concrete reason this row forces the minor rather than merely accompanying it. (Internally
  the migration was `Alignment` → `HorizontalAlignment` and nothing else.) Consumers of the other five
  crates — `stikk-model`, `stikk-prikk`, `stikk-state`, `stikk-core` — are unaffected: none depends on
  ratatui at all.

### Changed

- **The validated prikk range is now `>= 0.28`, through `0.38.0`** (was `0.33.0`) — five prikk releases
  at once, the widest re-baseline this project has done, and **the first one a machine ran rather than
  a person** (RFC 021, using the real-binary suite RFC 019 built for exactly this). What the run found
  across 0.34–0.38, each verified against a real binary rather than taken from a changelog:
  - **Six error messages changed their class word at 0.35**, `lock conflict:` → `precondition not met:`,
    with the message text itself byte-identical. stikk's classifier was unaffected — it has matched each
    message's own semantic clause rather than its class prefix since RFC 017 — and both wordings are now
    pinned, because both are still reachable: a user on prikk 0.34 sees the first, one on 0.35+ the
    second, and stikk supports the whole range.
  - **`worktree-status` gained an unconditional `live rename declarations: N` section at 0.38.** This is
    the one that was already fixed, under Fixed below: stikk read those lines as worktree changes.
  - **`prikk trust maintainer add` stopped printing `policy: required=1` and now reports `adopted
    maintainer keys: N`** (0.34). stikk never invokes that command — it is outside the `C-I1e` boundary
    — so nothing here depended on either wording.
  - **Everything else stikk parses is unchanged**: `status`, `log`, `commit`, `seal`, `branch list`, `tag
    list`, and `checkout --patch-plan` are byte-identical at 0.38 to their 0.30–0.32 captures. That was
    claimed upstream and is now checked.
  - prikk also answered three long-standing gaps in this window — queue enumeration (0.35), per-patch
    content (0.36), and trust enumeration (0.34). **No view in stikk uses them yet**; the requirements
    they unblock are amended to say so, and each names the release that changed the answer.

### Fixed

- **On prikk ≥ 0.38, a renamed path whose name began with a change-kind word appeared in Changes as a
  modified file that does not exist.** prikk 0.38 prints a `live rename declarations:` section, and
  stikk's worktree-status parser scanned *every* indented line in the report rather than only the ones
  under the `worktree:` headline — so after `prikk mv "modified draft.txt" renamed.txt`, the
  declaration line `modified draft.txt -> renamed.txt` was read as a fourth kind of change entry.
  stikk showed three changes where prikk reported two, the third a file in a state prikk never named.
  The entry scan is now bounded by its section — the headline and the next flush-left line — rather
  than by indentation alone, so the next section prikk adds cannot do this again. Reachable in 0.4.1
  on prikk ≥ 0.38, which stikk runs against deliberately (saying the range is unvalidated rather than
  refusing) — it needed that version, a `prikk mv`, and a path whose first word was a change kind
  (RFC 021 F0).

  **prikk's maintainers found this by reading stikk's parser and predicted the exact line before we
  reproduced it** — the second time an upstream reading of this project's code has been exactly right,
  and worth recording where a user can see it.

### Security

- **stikk's mutations are now exercised against a real prikk binary, not only against captured
  strings.** Until this release, every one of stikk's tests ran against a scripted backend or a
  recorded fixture: four releases shipped — including the one that writes to repositories — verified
  by a person running commands by hand and pasting the output into a review. The **real-binary
  integration suite** (RFC 019) makes that repeatable. It drives the same `CliBackend` the product
  uses against real prikk **0.28.0 and 0.38.0** — both ends of the supported range — through a
  throwaway repository, and asserts **what the repository became**, re-read afterwards, rather than
  what stikk parsed out of prikk's reply: after a commit the patch is actually queued; after a seal
  the queue is empty and the new block exists; the repository still verifies clean. It also confirms
  that the two refusals stikk *prevents* client-side — committing against the wrong ref, sealing an
  empty queue — are refusals a real prikk genuinely gives, which until now was an inference from
  reading prikk's source in two separate increments.

  **What it does not cover, stated because a Security entry is read to decide what to trust:** the
  suite exercises **four** of the nine surfaces stikk parses — `commit`, `seal`, `orientation` and
  `history`. It does not touch `worktree-status`, `refs`, `tags`, `block_state` or `change_token`, and
  it does not reach the failure-classifier fixtures at all; those remain covered by captured strings
  and by reading, as before. Widening it is the next infrastructure increment. A green run here means
  four surfaces at two prikk versions on three platforms — a real result, and not the whole product.

- **A supply-chain gate now runs over the dependency tree** (RFC 020): `cargo-deny` across both
  advisories and licences, in one report. It exists because
  [`RUSTSEC-2026-0009`](https://rustsec.org/advisories/RUSTSEC-2026-0009.html) — the `time` parsing DoS
  that forced this release's MSRV raise — **was found by a person reading an advisory feed, and
  nothing in CI would have caught it.** The licence half is there because stikk publishes six
  Apache-2.0 crates and a copyleft dependency arriving transitively is a thing nobody here was
  positioned to notice. By the owner's ruling it is **non-blocking on a pull request** — an advisory
  published overnight must not redden unrelated work — and **required, and read by a human, before a
  release**. Every ignore entry must carry a dated reason and a removal condition; the list is
  currently empty.

- **The minimum supported Rust version now has one source.** It was stated in five places, three of
  which went stale the day it moved — including the workflow that cuts releases, which would have
  failed *after* a tag was pushed, mid-publish, with the version number already spent. Every workflow
  now derives it from `Cargo.toml`, and the rule for finding such copies is a command over every
  tracked file rather than a list of directories to remember (RFC 020 F1/F3).

## 0.4.1 — 2026-09-06

### Fixed

- **The Glossary told users stikk never writes their repository, four lines above the keybindings for
  `commit` and `seal`.** 0.4.0 published this exact contradiction — one released version, hours — and
  it was found the same day, before a user reported it. The line was anchored to a feature set (true
  while stikk had no mutations, false the moment it gained one) rather than to anything that couldn't
  change; it is now anchored to the architecture instead: every repository write happens inside prikk
  itself, never as a direct write stikk performs, which was true before commit/seal existed and stays
  true of whatever mutation lands next (RFC 018 F1).
- **A signing-readiness refusal pointed at "Glossary → Trust & Keys" — a section that does not exist.**
  The Glossary's only relevant section is titled `Keys`, and it is the keyboard-shortcut table; a user
  following the old pointer landed on what `j` and `k` do. The pointer is removed rather than
  redirected: there is nowhere real to send it until the Trust & Keys view (`FR-104`) exists (RFC 018
  F2).
- **The Glossary's Git→prikk terminology still said commit messages "are not yet persisted."** That
  stopped being true at prikk 0.32 (RFC 015); the entry now states the version boundary and that author
  name/email/date remain permanently absent by design, not "not yet" (found sweeping the same panel for
  RFC 018 F1).
- **The same table's two longest terms ran straight into their own descriptions, with no separator**
  (`checkout / switch branch`, `merge conflict / resolve` — both 24 characters against a hardcoded
  22-character column pad). The column width is now computed from the longest term. **The table's notes
  still truncate at the box edge** — wrapping them was tried and reverted: without a way to scroll past
  what wrapping pushes down, it turned truncated-but-present into absent, leaving as few as one of eleven
  terms reachable at all on an ordinary 80×24 terminal. Wrap and scroll are filed together for 0.5.0, not
  shipped separately (RFC 018 C1/C2).
- **`ROADMAP.md` held a validated-ceiling claim three releases stale** (`0.30.0`, current since RFC 015
  raised it to 0.31 and RFC 017 to 0.33) **and two un-retired `UD-` rows** (`UD-01`'s messages, retired
  at prikk 0.32; `UD-09`'s per-patch enumeration, narrowed at the same version) — outside every version
  grep this project has run, because `ROADMAP.md` was outside every grep's scope (RFC 018 F3). The file
  is now current with 0.4.0, and the grep scope is a standing exclusion-list rule rather than an
  inclusion list widened again after the fact.

## 0.4.0 — 2026-09-06

**stikk writes.** 0.1.0 through 0.3.0 were read-only by design; this release is where that changes.
Six increments: **commit** authors a worktree capture into prikk's active queue (RFC 014); **seal**
freezes that queue into permanent, MAINTAINER-signed history (RFC 016); both mutations sit behind
machinery that makes skipping a step a compile error, not a review finding (RFC 013), stamped with a
change token that refuses to execute against a repository that moved since preview (RFC 003); two
re-baselines (prikk 0.32, RFC 015; prikk 0.33, RFC 017) keep every parsed shape and classified error
grounded in what a real prikk binary actually emits, never in what stikk assumed it would. Preview-first
is not a convention this release's reviewers enforced — it is a property of the type system.

It also corrects four things stikk had been getting wrong, three of them since 0.1.0, all found by
review rather than by a user — see Fixed.

### Breaking

Per RFC 011, for a `0.x` crate the minor version is the breaking position; 0.4.0 carries these:

| Crate | Change | Who it breaks |
|---|---|---|
| `stikk-prikk` | `Prikk` gained **three required methods**: `change_token`, `commit`, `seal` | anyone implementing `Prikk` outside the crate |
| `stikk-prikk` | `Orientation` gained the field `active_patch_warning: Option<String>` | anyone constructing it |
| `stikk-prikk` | `BlockRow` gained the field `messages: Vec<PatchMessage>` | anyone constructing it |
| `stikk-model` | `Readiness::maintainer_ready: bool` → `maintainer_readiness: MaintainerReadiness` (a new three-valued enum) | anyone constructing or reading it |
| `stikk-core` | The palette's `Command` struct: `min_capability: Capability` removed; `operation: &'static str` and `tier: Tier` added | anyone constructing a `Command` or driving the palette |
| `stikk-core` | `Command::available_to`/`unmet_reason` now take `Readiness`, not `Capability` | anyone calling them |
| `stikk-core` | `OrientationView` gained the fields `validated_through: String`, `prikk_persists_messages: bool` | anyone constructing it |

`StikkError`, `Presentation`, `OperationContext`, and `Target` all gained variants in this release
(`Stale`, `Declined`, `CrossRef`; `Presentation::Stale`; `OperationContext::Commit`; `Target::Seal`) —
**not breaking**: all four are `#[non_exhaustive]`, which is exactly what that attribute is for.

### Added

- **Commit** — the first mutation stikk performs. `Prikk::commit` authors the whole worktree capture
  (there is no staging) as a new patch in the active WAL, previewed against a fresh read of the real
  worktree and queue — never a stale on-screen view — and gated behind an explicit AUTHOR-tier
  confirmation restating what changes. Two refusals prikk would otherwise give are **prevented**
  client-side, before anything is offered, rather than classified after the fact: a commit whose focused
  ref does not match the active WAL's queue target, and a commit against a clean worktree with nothing to
  author. Every note prikk prints — the perpetual diff-minimization caveat, and, on a prikk below 0.32,
  that the message is validated but not stored — is carried through verbatim as a list, never fixed
  fields, since which notes a given prikk prints is not stable across versions (RFC 014).
- **Preview-first and tiered confirmation** — the gate every mutation in this release sits behind,
  enforced by the type system rather than by convention: `preview() → PreviewToken → confirm() →
  ConfirmedToken → execute()`, where neither token has a public constructor and `execute` takes
  `ConfirmedToken` by value, so code that skips the preview or the confirmation does not compile. The
  confirmation tier is derived from the request's category alone, never declared per operation, so a new
  mutating operation cannot be added un-gated. A repository that changed between preview and
  confirmation, or between confirmation and execution, refuses as its own distinct outcome — attributed
  to stikk, never rendered under prikk's own "reported" label — with exactly one next step: preview
  again, never a retry of the execution (RFC 013).
- **The repository change token** — the primitive the machinery above sits on. A preview is stamped with
  a token composed from every ref's current pointer plus the active queue's depth and target; confirming
  or executing re-reads that same signal set and refuses on any difference, so a preview computed under
  one repository state cannot execute against another. A repository **fingerprint** — a coarser,
  persistent identity for session/cache keying — was proposed alongside the token and deliberately not
  built: prikk states as a documented security property that repositories are anonymous, deriving one
  client-side would mean walking a repository's entire history on every open, and it would be absent for
  exactly the repositories most likely to be newly created (RFC 003).
- **`UD-01` retires.** Commit messages are validated and discarded below prikk 0.32; at 0.32 and above,
  prikk persists them, and `prikk log` names a patch id and message for every patch that carries one.
  stikk supports both sides of that boundary rather than asserting either blanket claim: the
  commit-message prompt's copy reads this session's own handshake, and Block detail shows the id/message
  list a messaged patch carries, always beside the block's own patch count — so a pre-0.32 patch's
  absence from the message list is never mistaken for its absence from history (RFC 015).
- **Seal.** Freezes the active WAL's queued patches into new, MAINTAINER-signed history — behind a
  preview that prevents an empty queue or a wrong-ref target client-side, a tier-3 confirmation stating
  plainly that a trust refusal is possible and that success is never promised, and a separate, unchecked,
  undefaultable no-audit acknowledgement. Two deliberate acts, never collapsed into one keypress: the
  confirmation and the acknowledgement are distinct screens, and the second cannot be skipped by a
  reflexive `Enter` carried over from the first (RFC 016).
- Maintainer-trust refusals now classify `NotReady` (classifier only; Trust & Keys presentation lands
  with the seal ceremony) (RFC 017).

### Fixed

- **The `[MNT]` badge has been claiming a readiness it could not verify since 0.1.0.** It showed
  MAINTAINER as ready from signing-key presence alone, never checking whether the repository's trust
  policy had actually adopted that key — a fact no currently supported prikk exposes a way to check
  either. The badge is now three-valued: `✓` (adopted), `–` (no key material), `?` (key material
  present, adoption unverifiable on any supported prikk). `?` never renders as a pass (RFC 016).
- **stikk no longer claims another writer is active when the queue is simply full** (RFC 017 F4). The
  commit path's full-queue precondition was classified as a lock conflict, rendering "another writer is
  active" directly above prikk's own "run `prikk seal`"; it now reaches its own honest explanation
  instead — nothing is locked, seal the queue — and now also offers to seal directly.
- **Five classifier arms matched text prikk has never emitted**, at any version, written from prikk's
  prose rather than captured from its output — dead since 0.1.0. All five are removed (`FR-003`'s
  invented retired-format string, asserting a `prikk migrate` command that does not exist, among them,
  replaced with one grounded on a live-captured migration message); each degrades safely to a verbatim
  refusal, exactly as designed. A foreign directory's `Environment` classification is now grounded on
  the arm that actually catches it, not the differently-worded arm originally written for it (RFC 017).
- **A refusal card's next-step could be silently clipped off screen.** Schema skew's "Upgrade prikk" has
  been invisible at ordinary terminal widths since 0.3.0 — the card's box height was sized from a count
  of logical lines, not the rows a long gloss or verbatim message actually wraps to, found while building
  the seal ceremony's own trust-refusal card. Every refusal card's next-step list now has its own region,
  sized exactly and never squeezed out by wrapped prose (RFC 016).
- A trust refusal reaching the seal ceremony now names what adoption actually requires (`prikk trust
  maintainer add`, done outside stikk) and admits stikk cannot verify it afterwards — rather than
  degrading to a bare, unexplained refusal (RFC 016; RFC 017 F5).
- **Both the TUI's Orientation view and the launcher's one-shot print stated a stale validated ceiling**
  ("0.30") through all of 0.3.0, after RFC 012 had already raised it to 0.31 within that same release —
  the notice built specifically for version honesty was itself stale. Both now read
  `validated_ceiling_display()`, the single source, with a regression test at each call site asserting
  against an arbitrary sentinel rather than against whatever the ceiling currently is — the pattern that
  let the original drift go unnoticed for a release (RFC 015).

### Security

- The `prikk key` / `prikk setup` boundary is declared in the threat model and enforced by test: stikk
  never invokes either, and never quotes `setup`'s hard-coded `policy: required=1` line as if it were
  read policy (RFC 016/017).

### Changed

- **The validated prikk range is now `>= 0.28`, through `0.33.0`** (was `0.31.0`). No output shape
  changed between 0.31 and 0.33 for any command stikk parses; every parser fixture was re-run against
  real 0.32.0 and 0.33.0 binaries and confirmed unchanged, and independently confirmed unchanged at the
  source level for 0.33 (RFC 015, RFC 017).

## 0.3.0 — 2026-09-05

Responsiveness and correctness (RFC 010 + RFC 012). The UI no longer blocks on a seam call, and five
correctness/honesty defects found by review — not by test — are closed: read-only mode now actually
denies recovery, version skew stops pointing users at their signing keys, config and state resolve on
every platform stikk ships binaries for, ref names are validated at the seam boundary, and the ref
picker finally shows tags. Still **no mutations**; cancellation stays deferred to `FR-100`.

### Breaking

| Crate | Change | Who it breaks |
|---|---|---|
| `stikk-prikk` | `Prikk` gained the `Send + Sync` supertrait | anyone implementing `Prikk` outside the crate |
| `stikk-prikk` | `Prikk::tags` added (a required method) | same |
| `stikk-model` | **`Capability::may_operate` removed**; `Readiness::may_operate` added in its place | anyone calling it — and the *semantics* changed too: read-only now denies recovery |
| `stikk-tui` | `App`'s navigation methods no longer take `&impl Prikk`; results arrive via `App::apply` | anyone driving `App` directly |

### Added

- **The UI no longer blocks** (RFC 010; `NFR-P01` was a Must and was unmet). Every seam-driven read now
  runs on a worker thread via `std::thread::scope`, one worker, no thread pool, no async runtime; the
  render/input loop never waits on it. Load states that existed in the design but could never actually
  be seen — `Loading` — are now real and observable, shown honestly rather than as a frozen or blank
  pane. A response for a view the user has since navigated away from is discarded by sequence number
  rather than surfacing over an unrelated screen — the correctness risk this increment exists to close.
  The status bar's `⟳ n` indicator and the Background Operations overlay (a listing; no cancel action)
  show what is in flight.
- **Config and state now resolve on macOS and Windows** (RFC 012 F-c) — platforms 0.1.0 and 0.2.0
  shipped binaries for without ever resolving paths for. macOS uses `~/Library/Application Support`;
  Windows uses `%APPDATA%`/`%LOCALAPPDATA%`. Linux paths are byte-identical to before this release.
  `STIKK_CONFIG`/`STIKK_STATE_DIR` still win outright. `stikk-state` stays dependency-free.
- **Tags appear in the ref picker** (`FR-014` completed). A real `prikk tag list` read joins the
  existing branch listing, merged and de-duplicated by name.

### Fixed

- **Read-only mode now actually denies recovery actions** (RFC 012 F-a; `FR-121`). The external design
  had said Operator was "always tier 3" regardless of read-only mode, which the code could not even
  implement correctly and, if it had, would have been a read-only mode that mutates — exactly the
  confident-but-wrong picture this project refuses. `Readiness::may_operate` is `!read_only`; external
  design `AC-04` is corrected to match.
- **Version skew stops pointing users at their signing keys** (RFC 012 F-b). A too-old prikk opening
  Changes now names the prikk-version gate as the target, not Trust & Keys.
- **A repository written by a newer prikk gets an explanation, not a bare refusal** (RFC 012 F-e). prikk
  0.31 is forward-incompatible (no CLI change, but its repositories cannot be read by 0.30 or earlier);
  the resulting envelope-schema-skew refusal now resolves to a glossary entry and an "upgrade prikk"
  next-step, recognized by the refusal's stable message shape rather than by widening the integrity
  classifier.

### Security

- Every golden fixture in `stikk-prikk`'s parser tests was re-captured against a real prikk **0.31.0**
  binary and diffed byte-for-byte against the committed 0.30.0 captures — identical in every case
  (RFC 012 F-e).
- **Ref names are now validated at the seam's parse boundary** (`INV-9`; RFC 012 F-d), the same
  discipline 0.2.0 applied to object ids: an empty or control-character-bearing name refuses rather than
  travelling further as an unvalidated string. Display was already inert (`C-T2a`) and remains so —
  validation and inert rendering are complementary, not alternatives.
- **RFC 009's "`branch list` cannot emit a tag" claim was found and corrected** while building the tag
  list read above: prikk's own `branch list --all` does not filter by ref namespace, so a tag can appear
  there too. This was an untested inference, not a checked fact — the same failure class RFC 009 itself
  exists to prevent, just the opposite sign (assuming an absence rather than a fabricated presence).
  stikk does not depend on `branch list` either including or excluding tags either way: the ref-list
  merge de-duplicates by name so the result is correct regardless.

### Changed

- **The validated prikk range is now `>= 0.28`, through `0.31.0`** (RFC 012 F-e). A prikk above the
  ceiling still runs; Orientation says its output shapes have not been checked, rather than assuming
  they have.

## 0.2.0 — 2026-09-04

The prikk 0.30 re-baseline and parser-fidelity corrections (RFC 009). Running shipped 0.1.0 against a
real prikk 0.30.0 repository found that Orientation refused to open **any repository with queued
work**, at every prikk version stikk claimed to support — not new drift, but a golden fixture that was
written rather than captured. This release fixes that and three related parser defects, closes a live
threat-model violation, and re-baselines the validated prikk range.

### Breaking

For a `0.x` crate the minor version is the breaking position: `^0.1.0` resolves `0.1.1`, so a public
field added on what looked like a patch would break any downstream code constructing these structs with
struct-literal syntax. That is why this release is `0.2.0`, not `0.1.1` (RFC 011). Five structs gained
fields; none is `#[non_exhaustive]` (RFC 011 decides against adding it before 1.0 — see that RFC for the
reasoning):

| Crate | Struct | Field added |
|---|---|---|
| `stikk-prikk` | `Handshake` | `validated: bool` |
| `stikk-prikk` | `Orientation` | `queued_target: Option<String>` |
| `stikk-prikk` | `WorktreeStatus` | `queued_elsewhere: Option<String>` |
| `stikk-core` | `OrientationView` | `queued_target: Option<String>`, `prikk_validated: bool` |
| `stikk-core` | `ChangesView` | `queued_elsewhere: Option<String>` |

If you construct any of these five with struct-literal syntax, add the new field(s) before upgrading.

### Fixed

- **Orientation no longer refuses on queued work** (F1). `prikk status`'s `queued patches: N targeting
  <ref>` line — present since prikk 0.18.0 — is now parsed correctly, and `Orientation`/
  `OrientationView` carry the queue's target ref (`queued_target`), shown as "N queued · targeting
  `<ref>`".
- **An unpublished `heads/main` no longer becomes a fabricated object id** (F2). `status`'s
  `<not published>` sentinel — and any future unrecognized sentinel — is now recognized (or refused,
  never guessed) alongside `log`'s `<none>`.
- **An empty repository no longer produces a phantom ref** (F3). `prikk branch list --all`'s `no
  branches` line used to parse as `RefEntry { name: "no", id: "branches" }`; it is now the empty list.
  `branch list` cannot emit a tag — the seam's doc comments and the ref-picker gap are corrected to say
  so; a real `tag list` read is tracked, not built here.
- **A prikk usage error (exit `2`) no longer wears prikk's voice** (F6). prikk 0.28 split its exit
  contract into success / operational failure / usage error; a bad argument list stikk assembled now
  surfaces as a stikk-internal fault, never as one of prikk's own refusals.

### Security

- **Closed a live confident-but-wrong-picture violation** (F4; threat model `T-T4`/`C-T4c`, recorded in
  the threat model's §5.1, *Closed violations*). When the active WAL holds queued patches for a ref
  other than the one being reviewed, prikk's `worktree-status` says so explicitly — those "untracked"
  paths may already be committed, unsealed work. Shipped 0.1.0 silently dropped that warning and then
  showed its own contradicting "a commit still captures them" banner. The Changes view now carries
  prikk's warning verbatim into a distinct band above the entries, and suppresses the contradicting
  claim while the warning is present.
- **`UD-08` retired.** `.prikkignore` shipped in prikk 0.29; the design set, the Changes view's copy,
  and the glossary no longer say prikk has no ignore mechanism. The malformed-`.prikkignore` refusal now
  has a glossary entry and a next-step that can actually resolve it.
- Every golden fixture in `stikk-prikk`'s parser tests is re-captured verbatim from a real prikk 0.30.0
  binary and carries a provenance comment naming the command and version; a regression test enforces
  the rule going forward.

### Changed

- **The validated prikk range is now `>= 0.28`, through `0.30.0`** (owner-ruled 2026-09-04; `0.27.x`
  dropped — its `worktree-status` was already the `UD-03` defect stikk refused to run). A prikk above
  the validated ceiling still runs; Orientation states that its output shapes have not been checked,
  rather than silently assuming they have (`Handshake`/`OrientationView` gain a `validated` field
  alongside `supported`).

## 0.1.0 — 2026-09-03

The first public release: a **read-only preview** of stikk — orientation, ref history, worktree
changes, and the refusal-explanation / glossary surfaces over the prikk version control system. It was
built increment by increment, design- and security-first, under prikk-grade gates (`fmt` /
`clippy -D warnings` / `test`). It performs **no repository mutations** yet; the working cycle
(commit → seal → merge, always preview-first) lands in later releases.

stikk drives the external `prikk` binary at runtime (not a Cargo dependency): this release is validated
against **prikk ≥ 0.27**, and the worktree-changes view needs **prikk ≥ 0.28**.

### Added

#### Foundation — workspace, kernel, seam, state, operation layer

- **Workspace and lint discipline.** Six crates (Rust 2024, MSRV 1.85) — `stikk-model`, `stikk-prikk`,
  `stikk-state`, `stikk-core`, `stikk-tui`, and the `stikk` launcher — under a virtual-manifest
  workspace. `unsafe` is forbidden; public items must be documented; the panic-prone clippy lints warn.
- **`stikk-model`** — the shared kernel: the `StikkError` taxonomy (seven presentation classes,
  `#[non_exhaustive]`, `source()` implemented — a lesson from the prikk audit); validated
  `ObjectId`/`RefName` newtypes; the nine `RequestCategory` values carrying their policy as data; and
  the `Capability`/`Readiness` derivation.
- **`stikk-prikk` — the prikk seam.** The `Prikk` trait; a `CliBackend` driving the `prikk` binary
  (draining output fully before classifying the exit — the EPIPE guard); a version handshake with a
  validated-range gate; a scripted `NullBackend` for offline testing; and the presence-only
  key-readiness reader.
- **`stikk-state`** — user-scope config, session, and handle stores: a forgiving config parser that
  preserves unknown keys and never blocks launch; repository discovery; and the path resolver's
  repository-internal write refusal.
- **`stikk-core`** — the operation layer both frontends drive, starting with the read-only `orient`.
- **The `stikk` launcher** — `--version`, `--help`, `config check`, `config path`, and opening a
  repository (the TUI on a TTY, a one-shot orientation print off one).

#### Interactive TUI — shell & Orientation (RFC 001)

- **`stikk-tui`** on `ratatui` + `crossterm`: the shell (header, active view, status bar, overlay
  layer), the Orientation view (`VW-01`/`FR-002`), the status bar (`TU-03` — repo, focused ref, queue,
  capability/readiness badges; never a "HEAD"), global key dispatch through a single `Action` seam, the
  light/dark/mono palette (fixed-RGB text so labels stay legible on any terminal theme — NFR-A03), and
  the panic-safe terminal guard.
- **The inert-text primitive** (`C-T2a`): every repository-sourced string is stripped of control
  characters before it reaches a cell.

#### History & inspection (RFC 006)

- The seam grew `history`, `block_state`, and `refs`; `stikk-core` gained `history_view`,
  `block_detail`, and `list_refs`; the app became a **view stack**.
- **History view** (the unsealed queue tier above the sealed block lineage) and **Block detail** (a
  block's metadata + the replayed tip state), with a **ref picker** for the client-side focused ref.
- Block granularity is prikk's ceiling: **Patch detail is deferred behind UD-09** — prikk exposes no
  per-patch content and no `show`/`diff`, so stikk shows lineage and a block's state file list and
  names the gap rather than faking a diff.

#### Explanation & discovery (RFC 007)

- **One class → presentation mapping** in `stikk-core` (`present`), so the TUI and a future GUI cannot
  diverge (ER-03), and a **confined, version-gated failure classifier** in the seam that maps prikk's
  collapsed 0/1 exit to an error class and **degrades an unknown message to a verbatim refusal** (UD-05).
- **The refusal overlay** (`TU-08`): prikk's message verbatim and inert, a plain-language gloss, and
  **stikk-authored next-steps** (never parsed from the message — `C-T2b`), plus glossary links.
- **The glossary asset** (`DM-09`): the Git→prikk terminology mapping, with a missing-code degradation
  that shows prikk's message rather than hiding it.
- **The in-memory session refusal history** (`DM-06`/`FR-112`) and the **command palette** backed by an
  operation registry (`TU-07`/`FR-125`), with below-capability entries shown disabled with a reason.

#### Worktree changes (RFC 008)

- The seam grew `worktree_status`; `stikk-core` gained `changes_view` (version-gated at **prikk ≥ 0.28**,
  with honest guidance below it rather than the pre-fix command).
- **The Changes view** — worktree-vs-baseline at the path level prikk reports
  (modified / missing / untracked / unsupported), with the **UD-08** display-only untracked filter (it
  always says a commit still captures the hidden files), the **UD-06** whole-worktree reminder, and the
  **UD-09** per-file-content-diff note.
- Verified against the live binary that prikk's `worktree-status` is **fixed as of prikk 0.28** (the
  audit's `UD-03` was a 0.27.x defect); a dirty worktree's non-zero exit is treated as a normal status,
  not a refusal. **Compare is deferred** — no honest two-tree command exists, and a partial one would
  mislabel differing files as identical (`T-T4`).

#### Distribution & docs

- **CI** for `fmt` / `clippy` / `test`; a **release** workflow (crates.io via Trusted Publishing, plus
  checksummed, build-provenance-attested binaries for six targets) and a **docs** workflow (mdBook + the
  rustdoc API → GitHub Pages), both least-privilege and tag/branch-gated.
- The workspace is laid out as **six peer crates under `crates/`** with a virtual root manifest, so bare
  `cargo` commands cover every crate by default.

### Security

- The seam reads `PRIKK_*_SEED` **presence only, never their values** — enforced by a source-level
  guard test.
- The path resolver **refuses any repository-internal write target** — the primary boundary control,
  since prikk has no foreign-file backstop.
- Repository/prikk-sourced strings are rendered **inert** (`C-T2a`); refusal next-steps are
  **stikk-authored, never parsed from prikk's message** (`C-T2b`); prikk's message is **preserved
  verbatim** (`ER-02`); and stikk **never fakes a diff** where prikk exposes no content (`T-T4`).

### Notes

- 164 tests pass; `cargo fmt --check` and `cargo clippy --workspace --all-targets --all-features
  -D warnings` are clean.
- Deferred behind upstream gaps, recorded as stated properties rather than surprises: Patch detail and
  Compare's content view (`UD-09`), and a two-tree compare command.
- RFCs accepted: 001 (frontend toolkit), 006 (history & inspection), 007 (explanation surface), 008
  (worktree changes). The GUI toolkit and several Program-Design decisions remain deferred by design.
