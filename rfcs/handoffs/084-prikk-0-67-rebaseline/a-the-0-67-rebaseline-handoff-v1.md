# Handoff A — RFC 084: the prikk 0.66 and 0.67 re-baseline (v1)

**Companion to:** [RFC 084](../../accepted/084-prikk-0-67-rebaseline.md), accepted 2026-12-13 with Q1 answered A:
stikk adopts a key under one id.
**Issued** 2026-12-13, against `main` at the commit that issues it. The ceiling today is prikk 0.65.

> **What this is.** §0 is what earlier reviews carried here. §1 to §8 are RFC 084's decisions, in its order, the raise
> first. It follows RFC 083's Handoff A in method.
>
> **Copy the report's scripts** into a new `.git-exclude/reports/084-prikk-0-67-rebaseline/`, beside the architect's
> `architect/` folder, which you read and never edit:
> - `suite.sh`, `install-ceiling.sh`, `range-grep.sh`, `gates.sh`, `fonts.sh` and `public-api.sh` from
>   `083-prikk-0-65-rebaseline/`;
> - `fails-without.sh` and `fresh.sh` from `082-page-and-end-keys/`, keeping their shape: each patch's anchor
>   asserted, the `mustfail` wrapper, and the verdict read by `fresh.sh`.
>
> Fix every header label for this report.
>
> **The architect's measurement** is `architect/measure.sh` and its record `architect/measure-0.67.txt` (prikk 0.67.0
> only). Its sections are cited below by letter. **Every 0.66 behaviour in the RFC comes from prikk's letter 046 or its
> changelog,** so this handoff measures both versions.
>
> **The local machine** (`.git-exclude/tasks/dev-team/local-machine-load.md`) governs every local step.
>
> **Sanctioned:**
> - `crates/stikk-model`: `CurrentBranch::Closed` (§2);
> - `crates/stikk-prikk`: the ceiling, the new band constants, the orientation read (§2), the remove plan (§4), the
>   verify reader (§7) and the classifier clause (§8);
> - `crates/stikk-core`: every match on `CurrentBranch` (§2), the trust previews, results and key-id check (§4 to §6),
>   and Verify's rows (§7);
> - `crates/stikk-app`: its matches on `CurrentBranch` (§2), and carrying the new rows and sentences to the front ends;
> - `crates/stikk-tui` and `crates/stikk-gui`: only to draw §2 and §4 to §7, and §0's two items;
> - `crates/stikk-real-binary`;
> - `docs/src/guide/getting-started.md`'s *Adopting and removing keys* (§4 to §6), `CHANGELOG.md`, and §1's range
>   statements: `README.md`, `crates/stikk/README.md`, `docs/src/index.md`, `docs/src/guide/getting-started.md`,
>   `docs/src/guide/install.md`, `docs/src/contributing/releasing.md`, `ROADMAP.md`'s `NFR-R03`, and
>   `docs/src/reference/requirements.md`'s `ASM-2` (the number, and one clause for RFC 084 at the end of its raise
>   chain);
> - the suite's binaries under `~/.local/share/stikk-test-prikk/`.
>
> **Not sanctioned:**
> - `stikk-state`, the floor (0.28), the workflows;
> - **a retire action of stikk's own** (RFC 084, *What this RFC does not do*). Show prikk's words that name `retire`;
>   never run it;
> - **foreseeing a write over untrusted history** (decision 3). prikk decides it; stikk shows the refusal;
> - `.git-exclude/projects/prikk`, which is read-only. Its working tree is old, but it has the `0.66.0` and `0.67.0`
>   tags: **read them with `git show <tag>:<path>` or `git grep <pattern> <tag>`,** and never check one out.

## 0. Carried from earlier reviews

1. **`picture_of_specimen` settles for a flat 200 ms** (`crates/stikk-gui/src/harness.rs:1320`). Make it wait for the
   work, as `pump_until_quiet` does since `18a14da`: no test waits a slice of clock for work it can wait for. A ceiling
   stays; a fixed wait doesn't. **The run that fails it:** the picture taken with no wait at all, shown to differ.
2. **Five doc comments still name `Scroll::note_max`, which no longer exists:**
   - `crates/stikk-tui/src/overlay.rs:3411`, `:3419` and `:3428` (intra-doc links to a gone item; the rustdoc gate
     doesn't see them because `Scroll`'s fields are private);
   - `crates/stikk-tui/src/viewports/tests.rs:78` (*"as every view calls it"*) and `:123`.

   Name `note` in all five. `overlay.rs:3479` stays: it is history, inside `note`'s own doc. Record the empty
   `grep -rn note_max crates/` that remains, apart from `:3479`.
3. **`undo::not_on_this_branch` matches `CurrentBranch` with a `_` arm** (`crates/stikk-core/src/undo.rs:105`). §2
   lists its arms with the rest.

## 1. The raise, two ceilings, and the range (decision 1)

1. **Install `ceiling-0.66` and `ceiling-0.67`** from prikk's published Linux archives, each checked against the
   release's `.sha256`. Record each checksum, `prikk --version`, and the installed binary's own hash. **Don't build
   prikk.** `ceiling-0.65` stays.
2. **First commit:** `VALIDATED_MAX_MINOR` from 65 to 67 (`crates/stikk-prikk/src/version.rs:261`), and the doc's
   history line.
3. **Run the whole suite at `ceiling-0.67` and `ceiling-0.66`,** recording both verbatim, before any other change.
   **Every failure is a finding,** reported with its cause. A fixture that relied on 0.65's behaviour may follow the
   new one, **named in the request** with what it did before and after.
4. **Every live statement of the range** to *"validated through 0.67.0"*, and the grep for `0\.65` over the same paths
   as 083-A, every hit left named. A released version's record isn't touched. `print_version_matrix` answers `28 67`.

## 2. A closed current branch is said to be closed (decision 2)

**The model.** `stikk_model::CurrentBranch` gains `Closed(RefName)`: *prikk names this branch as current, and it is
closed.* The other variants keep their meanings. Correct `Unresolved`'s doc, which says *"naming a branch that is
missing or closed"*: below 0.66 a closed one still lands there; from 0.66 it doesn't.

**The seam** (`CliBackend::orientation`, `crates/stikk-prikk/src/cli_backend.rs:581`):
- **At prikk 0.66 and above, when `status` names a branch,** read `branch list --all --format json` too, and take that
  branch's `closed` flag. `true` is `Closed`; `false` is `Branch`.
- **The band is a new constant** beside the others in `version.rs`, the one place that number lives. Name it for what
  it means, e.g. `CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR = 66`.
- **Below 0.66 nothing changes:** prikk reports a closed current branch as `null`, which stays `Unresolved`.
- **If the list doesn't hold the branch `status` named,** that is an error naming both reads, as a malformed field is.
  Don't guess `Branch`.
- **One read more per orientation.** Time one orientation read at the suite's fixture, before and after, at 0.67.

**Every place that reads the current branch decides what *closed* means there.** Today some read it with `if let` or
`let … else` on `Branch`, which would silently treat `Closed` as *no branch*. **Make each one a `match` that lists
every arm, with no `_`,** so the next variant is a compile error at each. Outside tests, examples and the harness,
these are:
- `stikk-core`: `commit.rs:332`, `switch.rs:165`, `refs.rs:273`, `confirm.rs:625`, `undo.rs:104` and `:1015`,
  `session.rs:61`, `merge.rs:194`;
- `stikk-model`: `change_token.rs:64`;
- `stikk-app`: `app.rs:2239`, `:2954`, `:3449` and `:4953`;
- `stikk-tui`: `status_bar.rs:217`, `view/orientation.rs:151` and `:162`;
- `stikk-gui`: `view/orientation.rs:225`, and `harness.rs:3329`.

Re-run the grep for `CurrentBranch::` before you submit: a site added since is in scope.

**Two answers are fixed here; the rest are yours, each named in the request:**
- **`change_token`:** `Closed` hashes apart from `Branch` of the same name, so closing or reopening the current branch
  changes the token, and a card confirmed across it goes stale.
- **`undo::not_on_this_branch`:** lists its three arms and the new one. RFC 083's closed-branch guard runs first among
  Undo's guards, so `Closed` may never reach it. Say so, and still give it an answer.

For the rest, **a table in the request:** each site, its arm for `Closed`, and why. The rule: a closed current branch
is still the branch the reader is on. **Reads go on reading it.** Writes onto it are refused by RFC 083's guards,
which keep reading the ref list's flag, because they act on the focused ref.

**What the reader sees:**
- **Orientation's branch row names the branch.** Below it goes core's sentence,
  `refs::no_write_onto_a_closed_branch` (`refs.rs:101`), the one Commit, Seal and Undo already give, with its band.
  Don't write a second sentence.
- **The status bar says *closed* beside the name,** in both front ends. The word is core's or the catalog's, not a
  front end's literal.

**Tests:**
- **(unit, seam)** the two reads at 0.66 and 0.67: open, closed, and the branch missing from the list; at 0.65, one
  read and `Unresolved`;
- **(unit, core)** each `match` you changed, at `Closed`;
- **(suite, at 0.67 and 0.66)** `prikk branch close` on the current branch, then Orientation and the status bar;
  RFC 083's guards' answer for Commit, Seal and Undo is unchanged; and **the two answers agree**: the current branch
  is `Closed` exactly when the list's row says `closed`;
- **(H, window, and golden frames)** Orientation and the status bar over a closed current branch;
- **the run that fails it:** without the second read, Orientation draws the plain branch at 0.67.

## 3. A write over untrusted history is left to prikk (decision 3)

**Nothing is built here.** It is measured, in the suite at 0.67 and 0.66:
- **The fixture:** a second maintainer key adopted, so the sealing key isn't the last; a block sealed onto
  `heads/main` with the first key; then the first key removed.
- **Through stikk, each of:** Seal, Merge (into a branch from `heads/main`), Branch create from `heads/main`, and Tag
  create on a block it signed (0.67 only; at 0.66 record what happens).
- **Record for each:** that stikk offered it, prikk's exit and sentence after Confirm, that stikk shows the sentence
  whole, and that **nothing was written and the queue is as it was** (ref list and `queue` before and after).
- **The success-path `note:` line.** Find a write that judges the whole history and succeeds at 0.67, run it through
  prikk directly, and record its stderr `note:` line. Then record that stikk's result doesn't show it.

**If prikk lets any of these through,** stop and report: the RFC's F2 would be wrong.

## 4. The remove card says what the removal stops, in prikk's words (decision 4)

**The seam.** A new `Prikk` method that runs `trust maintainer remove --key-id <id> --plan-only` and returns its
stdout lines verbatim, or prikk's refusal. **It writes nothing and takes no lock.** Section F of the architect's record
shows the shape at 0.67: the lines are prose on stdout, exit 0, and there is no `--format json`. A required trait
method is a Breaking row: name it from the diff.
- **The band is a new constant** (`--plan-only` exists from prikk 0.61). Read prikk's source at the `0.61.0` tag to
  confirm the flag and its output there, and record what you read.

**The preview** (`remove_preview`, `crates/stikk-core/src/trust.rs:965`), **at 0.61 and above:**
- **runs the plan** after its two guards (no longer trusted, the last key), and shows its lines verbatim, as an aside
  under the consequence. `REMOVE_MAY_FAIL_VERIFY` (`:538`) is not shown there. **Below 0.61 it stays,** exactly as
  today.
- **If the plan is refused,** the card shows prikk's words and **offers no Confirm.** A removal prikk can't plan is one
  stikk can't describe.

**The consequence** (`REMOVE_CONSEQUENCE`, `:513`), **at 0.66 and above,** word for word: *"prikk will no longer accept
this key's signatures here, and will refuse to build on history it signed."* Below 0.66, today's. Its band is the same
fact as F2's: **a constant of its own** for *writers refuse untrusted history*, which §3's measurement confirms.

**The guide.** `getting-started.md`'s *Removing* paragraph (`:404`) says stikk can't say how many blocks a removal
fails, because prikk doesn't report it. **From 0.61, prikk's plan does,** and the card shows it. Say what the card shows
now, and keep the sentence for older prikk only if it stays true there.

**Cost.** Time the remove preview at the suite's fixture, before and after. **Name it if it's over a second.**

**Tests:**
- **(unit, core)** the plan shown, the plan refused (no Confirm), below 0.61, and the consequence at 0.65 and 0.66;
- **(suite, at 0.67 and 0.66)** removing the key that sealed `heads/main`: the card shows prikk's lines, the branches
  writers will refuse to build on among them;
- **(H, window, and golden frames)** the card with a plan;
- **the run that fails it:** today's card over the same fixture, with no plan.

## 5. One key has one id in stikk (decision 5)

**Adopt** (`adopt_preview`, `trust.rs:875`). After the id checks it already makes, **when the list holds the given
public key under another id,** the preview is blocked with core's sentence, word for word: *"This repository already
trusts this key, as <id>. stikk adopts a key under one id: under two, removing one would leave it trusted under the
other."* The id goes in its row, as every name does.

**Remove** (`remove_preview`). **When the list holds this id's key under another id too,** the consequence is replaced
by: *"This key is also trusted here as <other id>, and stays trusted: removing this id does not stop its signatures
counting."* No *"may fail Verify"* notice either: it would be untrue. prikk's plan (§4) agrees, since it says *"stops
nothing verifying"* (section F); record that it does at 0.66 too.

**The result** (`remove_confirm_and_execute`, `trust.rs:1123`). **Decide it from the list re-read after the write,**
not from the preview's: if the removed id's key is still listed under another id, the same sentence goes **above**
prikk's lines, which stay whole (`ER-02`) though they say otherwise.

**At every version stikk adopts at:** the list stikk already reads holds both keys.

**Tests:**
- **(unit, core)** each of the three, and the ordinary cases unchanged;
- **(suite, at 0.67 and 0.66)** a repository given two ids for one key **through prikk directly** (section A of the
  architect's record). Then stikk's adopt of a third id is blocked; the remove card for one of the two says the key
  stays trusted; and after the removal, the result says so and **`verify` exits 0** (section G). That last is the
  fact the sentence states, so the suite checks it;
- **(H, window, and golden frames)** the three cards;
- **the run that fails it:** today's adopt preview, which offers the second id; today's remove card and result.

## 6. The ids stikk accepts are the ids prikk accepts (decision 6)

**The rule** (`check_key_id`, `trust.rs:652`), **for adopt:**
- ASCII letters, digits, `-` and `_`;
- at most 128 bytes;
- not a Windows device name. Take prikk's list from `validate_maintainer_key_id_storage_safety`
  (`crates/prikk-store/src/foundation/layout.rs:1071` at the `0.67.0` tag),
  and record what it compares (case, extension) as you read it.

**The words are stikk's, one sentence for each,** core's. The prompt stays open, as it does today.

**Remove keeps today's check.** Its id comes from prikk's own list. An id adopted before a rule existed must stay
removable. **If `remove_preview` would refuse an id prikk lists, that is a defect.** Split the check so it can't.

**At 0.61 and above, a fingerprint-shaped id that isn't this key's own is unavailable** on the adopt card. That means
`ed25519-` and 16 hex digits, not equal to `default_key_id`. The sentence names the key's own id. **Use the existing
band, `KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR`** (`version.rs:506`): the number is already there. The *"That is allowed"*
notice (`not_the_default_id`, `trust.rs:621`) is shown only for an id prikk allows.

**Each half is tested against prikk.** In the suite at 0.67 and 0.66, adopt each refused shape **through prikk
directly** and expect `maintainer-key-id-malformed` or `maintainer-key-id-not-the-keys`. Sections B and C of the
architect's record have the shapes: `a.b`, `café`, `CON`, a 129-byte id, and a fingerprint-shaped id of another key.
Add one per device-name rule you read. Then show stikk's check refuses the same set, and accepts a 128-byte id prikk
accepts. **A prikk that loosens the rule fails that test.**

**Tests:** (unit) each shape, both sides of each limit, and the band; (H, window, and golden frames) the sentences;
**the run that fails it:** today's `check_key_id` over the refused set.

## 7. Verify shows what prikk sets aside (decision 7)

- **The reader** (`parse_json::verify`, `crates/stikk-prikk/src/cli_backend/parse_json.rs:425`): at 0.66 and above,
  `closed_branch_set_aside[]` is **required**. Every field is a required string: `code`, `object_type`, `object_id`,
  `key_id`, `ref_name` and `message` (`crates/prikk-cli/src/output/verify_additions.rs:180` at `0.67.0`). Below 0.66
  it is empty. **The band decides, never absence:** a 0.66 report without the array is an error. Its band is a new
  constant; the reader takes the minor.
- **Core's rows** (`checked`, `crates/stikk-core/src/verify.rs:462`): one row per item, beside `received`.
- **Drawn as information,** as `received_unadopted[]` is: the closed branch, the object, the key, and prikk's message
  whole. It goes under a heading of core's that says what the list is: *records only closed branches reach, signed by
  a key that doesn't count here.* **The verdict is prikk's, unchanged.**
- **Tests:**
  - **(unit)** 0.66's document with items and with none, a 0.66 document without the array (an error), and a 0.65
    one (empty);
  - **(suite, at 0.67 and 0.66)** a record only a closed branch reaches, signed by a removed key: `verify` exits 0,
    and stikk's Verify shows the item;
  - **(H, window, and golden frames)** the list;
  - **the run that fails it:** today's reader over the same report: a sound verdict, nothing said.

## 8. The rest: one classifier clause, and three measurements (decisions 8 and 9)

**A `.prikk` that is not a directory is an environment fault.**
- **`is_environment`** (`crates/stikk-prikk/src/cli_backend/classify.rs:158`) gains `.prikk is not a directory`,
  beside the symbolic-link clause. prikk's words stay whole.
- **`extract`** already routes `not-a-repository` to the environment (RFC 083 decision 5): record what it answers with
  a regular file at 0.67 and 0.66.
- **Tests:**
  - **(unit)** 0.66's message (section E of the architect's record);
  - **(suite, at 0.67 and 0.66)** what stikk shows when opened beside a `.prikk` that is a file;
  - **the run that fails it:** without the clause, the class is `refusal`.

**Measured, no change expected, at 0.67 and 0.66 in the suite:**
- **a closed current branch read:** Orientation, Changes (including the bare `diff`), History and the trust list.
  **Record which reads pass `--ref`,** and what each screen shows at each version. At 0.66 the bare `diff` refuses;
  record what Changes shows then;
- **a second merge into one branch,** through stikk's Merge;
- **the import refusal `signature-created-at-not-zero`,** for bundle preview and import, from a bundle whose signature
  carries `created_at` 7.
  - **If the fixture can't be built without writing prikk's envelope format by hand, stop and report.** stikk must not
    carry a second encoder of prikk's objects. The unit test on prikk's words (read at the `0.67.0` tag) then stands
    alone, and the request says so.

**A finding is anything stikk shows that misleads,** reported for the architect, not fixed here.

## 9. Gates, and the public API

- **All gates,** the rustdoc gate included (never exempted), `rfc_index`, and the records' freshness. **The full set
  once before the push.**
- **The window suite in both fonts** (DejaVu Sans and Noto Sans), since §2 and §4 to §7 change what the window draws.
- **The suite at 0.67 and 0.66, green**, with `suite.sh`'s own exit status shown.
- **`cargo public-api diff`** against 0.23.0 for every published crate, verbatim. **Name this handoff's rows** apart
  from 0.24.0's earlier ones. `CurrentBranch::Closed` and the new `Prikk` method are expected among them.
- **`CHANGELOG.md`:** RFC 084's *Changelog*, under `## Unreleased`. **The two-ids fix is its own entry under
  `### Fixed`,** said plainly: removing one of two ids a key was trusted under told the reader the key was gone, and it
  wasn't. Every released version keeps its heading: `git diff` the file's `^## ` lines against `main` and show the
  result.

## 10. Submit

`.git-exclude/review-request/084-prikk-0-67-rebaseline-a/review-request-v1.md`:
- §0's three items, with the `note_max` grep;
- §1's checksums, the suite at both ceilings before any change, and the range grep;
- §2's table of every `CurrentBranch` site, and the orientation read's time;
- §3's table of the four writes at both versions, and the `note:` line;
- §4's plan at 0.61 as read, and the remove preview's time;
- §5's suite run, the final `verify` exit included;
- §6's refused set through prikk and through stikk, and the device names as read;
- §7's and §8's tests, and §8's measurements as a table;
- every failing run, with its verdict from `fresh.sh`;
- the public-API rows of this handoff;
- what it cost the local machine.

**Commits pushed and CI green before you submit,** every job, read from the run's own conclusion. If your session
refuses a push, say so, and don't commit on top of it.
