//! prikk version parsing and the validated-range gate (design SEAM-05, NFR-R03; RFC 009 decisions 6–7;
//! RFC 012 F-e).
//!
//! stikk targets prikk `>= 0.28`, validated through `0.72.0` — **RFC 090**, the 0.72 re-baseline,
//! whose theme is that **a repository can retire the key that authored its work**: a retired
//! author key stays `usable`, so stikk now reads the role itself before offering a write, and the
//! seal's card names the queued work prikk does not call sound
//! (and before it RFC 089 at 0.71, RFC 086 at 0.70, RFC 084 at 0.67, RFC 083 at 0.65, RFC 081 at
//! 0.64, RFC 078 at 0.63, RFC 077 at 0.62, RFC 076 at 0.60 and RFC 074 at 0.59; each
//! raise's own record is beside its constant below).
//!
//! **This paragraph had been left behind twice** before RFC 090 found it: it still said 0.67 while
//! `VALIDATED_MAX_MINOR` said 71, because RFC 086's and RFC 089's grep was for the number they
//! were replacing and this sentence held an older one. A range statement is now grepped for by its
//! words (*validated through*), not by last release's digits. The band below them is **RFC 063**, the 0.58 re-baseline,
//! raised from 0.55 across three releases: 0.56 made the worktree follow the current branch, which
//! is what stikk's own letter asked for, so a commit now goes to prikk's current branch and a merge
//! into the branch you are on is offered; 0.56 also reports prikk's own check of each recorded seal,
//! and 0.58 reports the refusals an import would hit and names a seal that was interrupted after it
//! published. It is the **first raise whose cost was not zero**: with only this constant moved, 8 of
//! the suite's cases failed. Each change is banded by its own constant below, and the suite is green
//! at 0.28.0, 0.66.0 and 0.67.0.
//!
//! Before it **RFC 055**, the 0.55 re-baseline:
//! the two things 0.55 changed that come near stikk cost nothing — `extract` refuses a
//! destination inside the repository, which stikk refuses itself first (RFC 053), and a damaged
//! bundle's refusal is worded differently, which stikk shows verbatim and parses none of; the
//! suite was green at 0.28.0 and 0.55.0 with only this constant moved and no leg changed.
//!
//! Before it **RFC 052**, the 0.54 re-baseline:
//! prikk 0.54 fixes a read stikk shows (`show <block-id>` no longer refuses after consecutive
//! text edits of one file, so Block and Patch detail open where 0.53 showed prikk's refusal
//! verbatim) and adds a `verify` count line and an `extract` command stikk does not call; the
//! suite was green at 0.28.0 and 0.54.1 with only this constant moved and no leg changed.
//! **0.54.1, not 0.54.0**: prikk withdrew 0.54.0's Windows installer and asks people not to use
//! it, so 0.54.1 is the binary measured and the version it names.
//!
//! Before it **RFC 049**, the 0.53 re-baseline:
//! prikk 0.53's one output change is to `checkout`'s refusing modes, and stikk calls `checkout`
//! only below [`TREE_FROM_MINOR`]; the suite was green at 0.28.0 and 0.53.0 with only this
//! constant moved and no leg changed.
//!
//! Before it **RFC 043**, the 0.52 re-baseline:
//! prikk 0.52.0 fixed the defect stikk reported in letter 020 — `show <block-id>` resolves each
//! sealed patch's node-addressed path **at that patch** now, not at the block's end, so the case
//! that reported `z.txt` reports `a.txt` and the case that reported no path reports `d.txt`
//! (measured at 0.52.0). The raise came first and alone, and the suite was red on exactly the one
//! leg that pinned 0.51's answer. [`PATCH_PATH_AT_PATCH_FROM_MINOR`] bands Patch detail's
//! *as at the end of this block* label below 0.52, where it is still true.
//!
//! Before it **RFC 035**, the 0.51 re-baseline, which
//! exists to build Patch detail against prikk's `show --format json`: the raise came first, and on its
//! own it cost nothing — the suite passed 37 of 37 at 0.28.0 and 0.51.0 with only this constant moved.
//! What 0.51 changed for stikk is elsewhere and was read deliberately: `show <block-id>` resolved each
//! sealed patch's node-addressed path **at the block's end**, not at that patch (RFC 035 A1 F7), so a
//! two-patch block could name a path the first patch never saw. Across 0.47–0.51 the queued form
//! gained the paths it used to withhold (0.47, `### Changed`: a `path` appears where one was absent),
//! which is why no reader here may key on a field's absence. The previous ceiling was `0.46.0`
//! (**RFC 034**, the 0.46 re-baseline:
//! prikk 0.45.0 made `worktree-status --ref R` and `log --ref R` refuse for a ref with no published
//! history — every ref until a repository's first seal — and `cli_backend` repairs that by retrying
//! without `--ref` and verifying the report names the ref asked for. **This raise came first**, as the
//! rule below requires: it is what let the suite measure the regression it repairs. The previous
//! ceiling was `0.42.0` (**RFC 029**, the 0.42 re-baseline: the
//! real-binary suite passed unchanged at 0.28 and 0.42 on every platform, and the fixtures were
//! re-verified against the 0.42 binary **except those that record a state 0.42 cannot produce**:
//! `LOG_FIXTURE`, whose 0.30.0 history carries no patch messages, which 0.42 writes on every commit;
//! `LOG_FIXTURE_STRADDLING`, which needs patches authored by 0.31.1 and 0.32.0 in one block; and the
//! seven RFC 027 captures (`WORKTREE_UNSUPPORTED_*`, `WORKTREE_SYMLINK_*`, `WORKTREE_QUEUED_JSON_0_41`),
//! which record 0.28 and 0.41 by design. The one prose surface stikk reads that 0.42 changed is
//! `status`, which gained a `current branch:` line — read into `Orientation` since RFC 030. See
//! `cli_backend/parse/tests.rs` for what each version changed).)
//!
//! The previous ceiling was `0.41.0` (**RFC 026**, the 0.41 re-baseline — raised from 0.38 across three
//! releases, 0.39 through 0.41, one of which changed how prikk is configured at all: 0.40 moved signing
//! seeds out of the environment and into a key directory, which the real-binary suite's own fixture
//! builder had to be rebuilt around before it could measure anything).
//!
//! Before it, `0.38.0` (**RFC 021**, raised from 0.33 across five releases at once and verified by RFC
//! 019's real-binary suite rather than by hand).
//!
//! The previous ceiling, for the history the raises form: `0.33.0` (RFC 017, re-verified 2026-09-06
//! against a real, **released** prikk 0.33.0 binary — every `cli_backend/parse/tests.rs` fixture shape
//! re-run against the same probe repositories and confirmed byte-identical to 0.32.0, not merely assumed
//! unchanged because RFC 017's stated scope did not name `parse.rs`). Unlike RFC 009/012/015's
//! re-baselines, 0.33 changed no output *shape* `cli_backend/parse/tests.rs` parses — its two message
//! rewordings (`lock conflict:` → `precondition not met:` on both messages our own letter reported) were
//! already absorbed by design, because the classifier matches the stable semantic clause, never the
//! class prefix (RFC 017 F1). What 0.33 actually cost was the classifier's own provenance: reading
//! prikk's complete error taxonomy for the first time (RFC 017 F0) found five matching arms keyed on
//! text prikk has never emitted at any validated version, dead since 0.1.0, plus one arm firing on a
//! real precondition today and rendering a gloss that contradicted prikk's own verbatim words beside it
//! (F4, fixed in `stikk-core::present`). The range has two ends that behave differently: below the floor
//! stikk degrades to read-only, because prikk's `worktree-status` is the UD-03 defect there and stikk
//! already refuses to run it. **Above the validated ceiling stikk still runs** — refusing every prikk
//! newer than the last stikk release would break users the day prikk ships a minor — but it says the
//! range is unvalidated rather than silently asserting knowledge it does not have. An unbounded upper
//! range is exactly how RFC 009's F1–F4 defects went unnoticed for three releases, and how RFC 017's
//! five dead classifier arms went unnoticed for four years: no version signal ever said "this has not
//! actually been checked."

use stikk_model::{Result, StikkError};

/// The lowest prikk minor version stikk requires (`0.MIN.x`). Below it, `worktree-status` is the UD-03
/// defect and stikk already refuses to run it (RFC 008); 0.27.x is dropped rather than promising a
/// surface stikk cannot serve (RFC 009 decision 6).
const SUPPORTED_MAJOR: u32 = 0;
const SUPPORTED_MIN_MINOR: u32 = 28;
/// The highest prikk minor version stikk has actually validated against (RFC 009 decision 7; raised to
/// 31 by RFC 012 F-e, to 32 by RFC 015 §2/§8, to 33 by RFC 017 §8, to 38 by RFC 021, to 41 by RFC 026,
/// to 42 by RFC 029, to 46 by RFC 034, to 51 by RFC 035, to 52 by RFC 043, to 53 by RFC 049, to 54
/// by RFC 052, to 55 by RFC 055, to 58 by RFC 063, to 59 by RFC 074, to 60 by RFC 076, to 62 by RFC 077,
/// to 63 by RFC 078, to 64 by RFC 081, to 65 by RFC 083, to 67 by RFC 084, to 70 by RFC 086, to 71
/// by RFC 089, then to **72 by RFC 090**
/// — each only after empirical
/// re-verification against a real released binary, never a changelog). RFC 017's re-verification found no output-shape
/// drift; it found the classifier's own provenance gap instead (`classify.rs`'s module doc). A
/// prikk above this still runs; [`Version::is_validated`] tells the caller to say so.
///
/// **The raise comes early in a re-baseline, not last.** The real-binary suite (RFC 019, `TS-07`)
/// refuses to run against a binary this constant does not name, so raising it is what lets the suite
/// report what the raise cost; re-capturing fixtures first would leave it nothing to find. RFC 021
/// established that order across five releases at once; **RFC 026 had to put one step before it** —
/// the suite's fixture builder configures prikk through the environment, and prikk 0.40 stopped
/// reading it, so the harness had to work before the raise could be measured at all. RFC 035 is the
/// first raise made **to build a view on the new version's report** rather than to absorb drift, and
/// the order held for the same reason: the suite would not have run `show` at 0.51 at all until this
/// constant named it.
///
/// **67 means prikk 0.67.0, and 0.66 is a suite binary too** (RFC 084): one re-baseline for two
/// releases, because neither had started when 0.67.0 came out two days after 0.66.0. **Their two
/// themes are *a closed current branch is a branch* and *nothing is built on history the
/// repository no longer trusts*.** Neither breaks stikk, and between them they found six places
/// where stikk said less than prikk does, or something untrue.
///
/// **0.66** makes `status --format json` **name a closed current branch** where it reported `null`,
/// which is the row prikk designed for it (letter 044): stikk reads the ref list's `closed` flag
/// beside it from this version ([`CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR`]) and says the branch is
/// closed where it names it, rather than leaving a reader to find out by trying to write. **Its
/// writers refuse history the repository no longer trusts**: `seal`, `merge` and
/// `branch create --from` judge the whole history behind what they build on and refuse before
/// writing when a record there is signed by a key that no longer counts
/// ([`WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`], which is also what the remove card's
/// consequence names). stikk does not foresee that one: trust is the decision stikk must not own,
/// so prikk decides it and stikk shows the refusal whole, with nothing written. **`verify` sets
/// aside what only closed branches reach**, signed by a key that does not count, in a new and
/// always-present `closed_branch_set_aside[]`, and exits 0 — RFC 076 F2's shape exactly, so stikk
/// reads the array and says what prikk says ([`CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`]). And a
/// `.prikk` **that is a regular file** gets its own words, as a symbolic link did at 0.65: the same
/// fact about where the repository is, and so an environment fault at both versions.
///
/// **0.67** adds `tag create --target` to those writers, **reads a closed current branch without
/// `--ref`** (the bare `diff` Changes runs exits 0, where 0.66 refuses it with prikk's sentence),
/// lets a **second merge into one branch** succeed where 0.66 called it malformed evidence, refuses
/// an import whose signature carries a non-zero `created_at`, and fixes the false *"the trust chain
/// is damaged"* a reader saw while a trust change ran. None of those cost stikk a line: the
/// refusals are prikk's words, carried verbatim.
///
/// **The remove card gains prikk's own count** ([`REMOVAL_PLAN_FROM_MINOR`]): `trust maintainer
/// remove --plan-only` has said since 0.61 what a removal would stop verifying, by object kind and
/// by ref, and from 0.66 it also names the branches writers will then refuse to build on. stikk
/// showed a hedge in its place for five releases.
///
/// **What cost stikk its own words is the trust card** (RFC 084 decisions 4 to 6), and the worst of
/// it was true at every version, not only these: prikk accepts a key it already trusts **under a
/// second id**, and removing one of the two left stikk saying the key was gone when it was still
/// trusted under the other. stikk adopts a key under one id now, and says so.
///
/// The band before it: **65 means prikk 0.65.0** (RFC 083). **0.65's theme is that a closed branch stays closed**:
/// every writer onto one now refuses before it writes, where up to 0.64 a seal onto a closed
/// branch **published and reopened it without a word**. That is a refusal stikk can foresee, so
/// stikk makes it itself, from the ref list's `closed` flag, before any token exists — and **at
/// every prikk version it runs**, not only from 0.65, because the confusion 0.65 removes is one
/// stikk can remove everywhere (RFC 083 decision 3). The one part of those sentences that is
/// banded is the way back: [`BRANCH_REOPEN_FROM_MINOR`], since `prikk branch reopen` exists only
/// from 0.65. 0.65 also gives a symbolic-link `.prikk` its own words — *"precondition not met:
/// .prikk is a symbolic link …"* where 0.64 said *"i/o error: Not a directory (os error 20)"* —
/// which is a fact about where the repository is, and so an environment fault at both versions
/// (RFC 083 decision 5). Its release notes also **withdrew a sentence of prikk's own** that
/// stikk had repeated since 0.18.0, denying that an adopted key could change a branch. prikk's
/// behaviour never matched that denial, measured by prikk on 0.64.0 and by this handoff at both
/// ceilings.
///
/// The band before it: **64 meant prikk 0.64.0** (RFC 081). **0.64 counts a file's mode as part of it**: after a
/// `chmod +x` of a tracked file, `worktree-status-report-v1` says `clean: false` and `changes[]`
/// holds a `modified` entry whose `detail` is prikk's own *"tracked file mode differs from the
/// baseline (now executable)"* — which the Changes view already draws as the entry's note, so the
/// change reaches a reader without a line of stikk's own. 0.63 called the same worktree clean and
/// reset the file without a word. Three more of its changes touch what stikk reads, none of them
/// a field: `declarations[].mode_changed` now follows what `commit` records, so a declared rename
/// of a `0600` file no longer says *(mode also changes)*; `interrupted_materialization.routes`
/// names the **`-delete`** form of the checkout that stopped, which stikk shows verbatim; and
/// `commit-index-divergence` in a verdict now means **only** an entry `commit` would trust, any
/// other disagreeing entry being counted in the new `warning_counts.commit_index_stale_entries`
/// — a kind, not a verdict, and so one of the warnings stikk says the number of without naming
/// ([`WARNING_COUNTS_FROM_MINOR`]). **0.64 also makes the checkouts, `mv` and `branch close` take
/// the repository's lock**, as `commit` and `branch switch` already did: each waits
/// `PRIKK_LOCK_WAIT_SECONDS` and then exits 1 with the `lock-conflict` sentence stikk already
/// classifies, having written nothing. **`init` still makes format 10**, so the suite's
/// repositories are the shape 0.63's were.
///
/// **63 means prikk 0.63.0** (RFC 078). 0.63 adds **the trust chain's anchor in a new repository
/// format, 10**, which `init` now makes, so the whole suite at this ceiling runs on a format-10
/// repository — and **0.62 and earlier refuse one at open**, `unsupported format version: 10`,
/// which `classify` reads as a prikk too old rather than a damaged repository (keyed on the
/// clause, never the number). Three of its changes reach what stikk says, each read by RFC 078:
/// `status-report-v1`'s `interrupted_materialization.routes` **now holds the one command the
/// marker names** where it held two, so stikk's own lead-in is chosen by the count, in
/// `stikk-core`; **`prikk branch switch <the current branch>` is the way
/// out of a stopped switch**, which stikk answered *"already the current branch"* for, and now
/// blocks with prikk's own route instead; and `verify-report-v1`'s `warning_counts` gains
/// `anchor_not_read`, one of **21 kinds** of warning prikk counts there and stikk had read none
/// of, so Verify says how many prikk printed that stikk does not draw. 0.63 also refuses a run
/// over a stopped checkout or switch that would not finish it, refuses a `commit` of a new file
/// shaped like a worktree temporary, and says on stderr when a write removed one: every one of
/// those is prikk's refusal or note, carried verbatim.
///
/// **62 means prikk 0.62.0** (RFC 077), and 0.61 is not a suite binary: nothing it does that
/// matters to stikk is missing from 0.62. **0.61 makes the trust list a chain and a new repository
/// format, 9; 0.62 lets `init` choose the format.** Two of those changes reach what stikk shows.
/// `trust-list-v1` gains `keys[].defect` and `defect_message`, which prikk sets on a key an
/// earlier prikk adopted under an id that is not the key's own — 0.61 refuses that adoption now,
/// and marks the old ones — so a reader taking `key_id` and `public_key` alone would list such a
/// key beside the sound ones with nothing said. And `verify-report-v1` gains
/// `temp_files.stale[]` and `unjudgeable[]`, the debris an interrupted atomic write leaves, which
/// prikk prints a `warning:` line for and stikk showed *"sound"* over. stikk reads both and says
/// what prikk says (RFC 077 decisions 2 and 3).
///
/// **A format-9 repository is what 0.62's `init` makes**, so the whole suite at this ceiling runs
/// on one, and **0.60 and earlier refuse it at open** — `unsupported format version: 9`, which
/// `classify` already reads as a prikk too old rather than a damaged repository. 0.61 also adds
/// three blocking trust findings to `verify`, a broken chain that makes every reader of the adopted
/// set refuse, and two new `trust maintainer add` refusals: stikk reads failed conditions and
/// refusals generically and shows prikk's words for each.
///
/// **60 means prikk 0.60.0** (RFC 076). What it changes in what stikk reads is one behaviour and two
/// new forms. **`verify` no longer fails on received history signed by a key this repository has
/// not adopted** when only `remotes/` reaches it: it exits 0 and lists that history in
/// `received_unadopted[]`, so a reader that shows only the verdict and the failed conditions would
/// say *"sound"* and *"no failed condition"* over history nothing has verified. stikk reads the
/// array and says what prikk says. **`merge-plan` and `bundle verify` gained JSON forms**, which
/// stikk read as text until this version. Everything else 0.60
/// changed is a refusal moving onto stdout, where stikk already reads a refusal first, or a new
/// fact for a later release.
///
/// **59 means prikk 0.59.0**, and it cost **two fixtures and one leg's assertion** (RFC 074). The
/// suite was 100 green at 0.58.0; with only this constant moved it was **98 passed, 2 failed**, and
/// both failures were the same change: 0.59 appends a way out to a refusal whose opening words are
/// unchanged. The cross-ref commit refusal gained ``` `prikk uncommit <id>` … or `prikk seal
/// --allow-no-audit --ref heads/main` ```, and the cross-ref seal refusal gained its own seal
/// clause. Both fixtures are re-pinned at 0.59 and keep their old text below it; the clause the
/// classifier reads sits before the colon and did not move.
///
/// **0.59 changes no JSON document, no value set and no exit code** (prikk's own CHANGELOG, 48
/// states compared on both binaries). What it changes is behaviour and prose, and three of those
/// reach stikk. A **writer now waits** up to five seconds for a lock whose holder is running, which
/// stikk neither shortens nor shows as a warning -- on success prikk's `waiting …` line is on
/// stderr, and `run` returns before stderr is read at all. About **thirty refusal sentences name a
/// command that works**, which is why stikk's gloss for the generic incomplete-publication refusal
/// stops at this version (`present::incomplete_publication_gloss`). And **`branch switch` refuses**
/// where 0.56--0.58 overwrote or deleted the committed file, which is why stikk's own guard for
/// that switch stops here too ([`stikk_core::switch::PRIKK_REFUSES_THE_SWITCH_FROM_MINOR`]) and the
/// refusal card offers prikk's named seal as stikk's own Seal. The third leg's assertion -- RFC
/// 045's, that stikk blocks the switch -- is banded for the same reason.
///
/// **58 means prikk 0.58.0**, and it is the first raise whose cost was not zero (RFC 063). With only
/// this constant moved, **8 of the suite's 97 cases failed** (F1) — not from output drift, but
/// because prikk 0.56 made the worktree follow the current branch, which is what stikk's own letter
/// 023 asked for. One paragraph per release:
///
/// **0.56** made three things true at once (F2, F4, F5). A **merge into the current branch now
/// writes the worktree**, so stikk's refusal of that merge was lifted from this version
/// ([`MERGE_INTO_CURRENT_FROM_MINOR`]) and prikk's own dirty-worktree refusal reaches the user
/// instead. A **commit to a ref whose files differ from the worktree's is refused**, which is why
/// stikk now commits only to prikk's current branch and names the switch for any other
/// (`stikk_core::commit`). And an **import is refused when a bundle is sealed under an adopted key
/// id by a different key** — a real case for anyone whose key predates prikk 0.45, and the reason
/// the suite's fixtures stopped sharing the id `maintainer`.
///
/// **0.57** brought `cat --output` keeping the recorded mode, which stikk's *save a copy* gets for
/// free, and a partial `import_refusals` on the bundle preview, which stikk does not read: RFC 063
/// Handoff B reads it from 0.58, where it is the import's whole first-pass decision.
///
/// **0.58** reports an **interrupted seal** as what it is (`queue.already_sealed`, F8): at 0.55 the
/// same state made `status --format json` exit 1 with an integrity error. stikk reads the field
/// from this version ([`ALREADY_SEALED_FROM_MINOR`]) and says Seal finishes the old block rather
/// than making a new one. 0.58 also words its publication refusals precisely, and stikk glosses
/// them (RFC 063 decision 10).
///
/// **Unlike every raise before it, this one changed the suite's fixtures and four of its legs.**
/// RFC 055's own note below — *"green with only this constant moved and no leg changed"* — is what
/// stopped being true here, and the eight failures are each explained in RFC 063 F2–F6.
///
/// The band before it: **55 meant prikk 0.55.0.** Two of 0.55's changes come anywhere near stikk, and neither cost a
/// leg (RFC 055 F2). `extract` now refuses a destination **inside** the repository, and so does
/// stikk — in its own words, before prikk is asked at all (RFC 053 decision 4), which is why
/// prikk's refusal is a second line of defence here rather than the first. A damaged bundle's
/// refusal is worded differently — *"unexpected end of bundle: failed to fill whole buffer"* where
/// 0.54 said *"unexpected end of record"* — which stikk shows verbatim and parses none of; the
/// suite's truncated-bundle leg asserts only *"malformed persisted data"*, which both versions
/// say. Everything else 0.55 changed is a command or a library surface stikk does not touch.
/// **The suite was green at 0.28.0 and 0.55.0 with only this constant moved and no leg
/// changed.**
///
/// The band before it, for the history the raises form: **54 meant prikk 0.54.1, and the patch was
/// the measured one** — prikk withdrew 0.54.0's Windows installer, which refused some ordinary x64
/// machines, so only 0.54.1 was ever run (RFC 052 F3). What 0.54 changed that stikk shows is prikk's
/// own fix: `show <block-id>` no longer refuses after consecutive text edits of one file, so Block
/// and Patch detail open where 0.53 showed prikk's refusal verbatim.
const VALIDATED_MAX_MINOR: u32 = 72;

/// The first prikk minor whose reports stikk reads as **JSON** (prikk 0.39, where `log`, `branch` and
/// `tag` gained `--format json`; RFC 026 §6).
///
/// **The number lives here and nowhere else.** `CliBackend::reads_json` gates every JSON read on it,
/// and it is also the floor of every *view* built on a JSON-only report — Patch detail's content
/// (`FR-030`, RFC 035) among them. A second copy is how `0.30` survived in `stikk-tui`'s Orientation
/// copy after the ceiling had moved twice (RFC 015), and how this constant's own two copies agreed
/// right up until one of them would have moved (RFC 035 review v1 §2.2).
///
/// **It is not every JSON report's own floor**, and must not be read as one: `status --format json`
/// exists from prikk 0.35 and `show --format json` from 0.36. What this names is the floor *stikk*
/// reads at, which the project owner has ruled is the only band that matters — no user is on
/// 0.36–0.38, and stikk reads no JSON from prikk there at all.
pub const JSON_REPORTS_FROM_MINOR: u32 = 39;

/// The first prikk minor that lists **any block's** files: prikk 0.46, where `tree [--ref
/// <ref|block-id>] [--format json]` arrived with the `tree-listing-v1` schema (RFC 037 F1).
///
/// **Measured, not read from a changelog**: 0.45.0 answers `error: unknown command: tree`, and 0.46.0
/// and 0.51.0 both report the same shape for the same two-block lineage. Below this, prikk replays
/// only to a ref's tip, so an older block's files are **not reported** — never an empty list
/// (`C-T2c′`).
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives: the
/// seam gates its command on it, and the one view built on that report says the same number in the
/// sentence it shows below the band.
pub const TREE_FROM_MINOR: u32 = 46;

/// The first prikk minor that compares two points: prikk 0.46, where `diff [--from <a>] [--to <b>]
/// [--format json]` arrived with the `diff-report-v1` schema (RFC 038 decision 1).
///
/// **The same release as [`TREE_FROM_MINOR`], and a separate constant on purpose**: they are two
/// surfaces that happen to have shipped together, and folding them into one number would make a
/// later divergence silent. Measured at 0.46.0 and 0.51.0, **identical in every case once ids are
/// normalised**.
///
/// Below it, Compare is unavailable and stikk says so in its own voice (`C-T4d`) — **no prose
/// `diff` is parsed, at any version**.
pub const DIFF_FROM_MINOR: u32 = 46;

/// The first prikk minor that names an **unpublished current branch**: prikk 0.47, where
/// `branch-list-v1` gained the nullable top-level `unpublished_current_branch` field (RFC 037 F3).
///
/// **Measured**: at 0.46.0 the field is absent from the report entirely; at 0.51.0 it is
/// `"heads/main"` in a fresh repository and still after a commit is queued, and `null` once the
/// first seal publishes the branch into `branches[]`.
///
/// Below this band the field is **not reported**, which is not the same fact as `null` — one says
/// this prikk cannot answer, the other says prikk answered "none" (`C-T2c′`). A reader that keyed on
/// the field's absence would read the two as one, which is why the band decides and absence never
/// does.
pub const UNPUBLISHED_BRANCH_FROM_MINOR: u32 = 47;

/// The first prikk minor that resolves a **sealed patch's node-addressed path at that patch**
/// rather than at its block's end: prikk 0.52, which fixed the defect stikk reported in letter 020
/// (RFC 035 A1 F7, A2; RFC 043 F2).
///
/// **Measured at 0.52.0**, against the two cases RFC 035 found. In a sealed block of two patches
/// where patch 2 renames the file patch 1 edited, `show <block-id>` reports patch 1's path as
/// `a.txt` -- the name that patch saw -- where 0.51 reported `z.txt`, the name a later patch gave
/// it. Where patch 2 *deletes* the file, patch 1 now reports `d.txt` where 0.51 reported no path
/// at all. The queued and sealed forms agree from here on.
///
/// Below this band the path prikk reports is the one at the block's end, which can be a name that
/// patch never saw -- so Patch detail labels it *as at the end of this block*
/// ([`stikk_core`'s `AS_AT_BLOCK_END`]). **At and above it the label would be false**, and stikk
/// shows the path unlabelled. The label is banded rather than deleted because 0.39-0.51 are still
/// in the supported range and the sentence stays true there.
///
/// [`stikk_core`'s `AS_AT_BLOCK_END`]: https://docs.rs/stikk-core
pub const PATCH_PATH_AT_PATCH_FROM_MINOR: u32 = 52;

/// The first prikk minor that keeps a **current branch** pointer: prikk 0.42, whose `status`
/// prints `current branch:` (RFC 030 decision 1).
///
/// **It bands the ref-writing operations too** (RFC 044 decision 3). Creating a branch or a tag
/// and closing a branch exist further back than this — prikk 0.28 has all three — but closing
/// one safely does not: prikk lets you close **the branch you are on**, and the repository is
/// then on a closed branch, where a default-source `branch create` refuses (RFC 044 F3, measured
/// at 0.52.0). stikk declines to offer that, and it can only know which branch you are on from
/// 0.42. **One constant for both facts**, rather than a second literal that could drift from it.
pub const CURRENT_BRANCH_FROM_MINOR: u32 = 42;

/// The first prikk minor whose **`status --format json`** carries everything Orientation reads:
/// prikk 0.43 (RFC 057 decision 1).
///
/// **Two facts set it, and the later one wins.** `current_branch` is in `status-report-v1` from
/// **0.42.0**, and `interrupted_materialization` from **0.43.0** (prikk's own changelog, and
/// measured at 0.53.0, 0.54.1 and 0.55.0). Reading the JSON at 0.42 would therefore lose a
/// state the prose reports -- so the band is 0.43, where every row of RFC 057 F1's table is
/// present.
///
/// At or above it `orientation` runs `status --format json`; below it, `status` and the prose
/// parser, unchanged. **One read either way**, and nothing a user sees changes but the wording
/// of the two lines prikk gives as data rather than as sentences (decision 2).
pub const ORIENTATION_JSON_FROM_MINOR: u32 = 43;

/// The first prikk minor stikk reads **bundles** at: prikk 0.53, the only version measured
/// (RFC 050 decision 6).
///
/// `bundle export`, `verify`, `preview` and `import` exist further back, but **nothing below
/// 0.53 has been measured**, and `bundle preview --format json` -- the one of the four that
/// speaks JSON, and the only one stikk reads rather than shows -- is what stikk's reading of a
/// bundle is built on. No user is on an older band, so the band is set where the evidence is
/// rather than guessed backwards. Below it stikk spawns nothing and answers *unavailable*, as
/// [`CURRENT_BRANCH_FROM_MINOR`] does for the ref writes.
pub const EXCHANGE_FROM_MINOR: u32 = 53;

/// The first prikk minor stikk **saves a file or a point's files from**: prikk 0.54, where
/// `extract` arrived (RFC 053 decision 7).
///
/// **One band for both keys**, `F` and `A`, though the two commands behind them are not the same
/// age: `cat --output` is older, and `extract` is not. Banding them apart would offer a reader
/// one of the pair on 0.53 and call the other unavailable, for a distinction they have no way to
/// care about — and the measurement that made either safe to call was taken at 0.54, not before.
/// No user is on an older band, so the band is set where the evidence is, as
/// [`EXCHANGE_FROM_MINOR`] is.
///
/// Below it both keys answer *unavailable* in stikk's own voice (`C-T4d`) and **nothing is
/// spawned**.
pub const FILES_FROM_MINOR: u32 = 54;

/// The first prikk minor that **writes the worktree when it merges into the current branch**:
/// prikk 0.56 (RFC 063 F2).
///
/// At or above it, `merge --into <the current branch>` materializes the merged files — prikk prints
/// `materialized into the worktree: files written: N` — and refuses the merge outright when the
/// worktree is not clean, naming the paths. So the merge stikk refused is the merge a reader
/// wants, and `stikk_core::merge`'s own `INTO_THE_CURRENT_BRANCH` guard is lifted from here.
///
/// **Below it the guard stays, word for word.** At 0.55 that merge wrote no file and left the
/// worktree behind the branch's new tip: `worktree-status` reported the adopted file **missing**,
/// the next commit would have queued its deletion, and `branch switch` refused because the
/// worktree was not clean — the state RFC 047 F3 measured and this guard was written for.
pub const MERGE_INTO_CURRENT_FROM_MINOR: u32 = 56;

/// The first prikk minor that **says an interrupted seal is one**: prikk 0.58 (RFC 063 F8).
///
/// The state is a `seal` that published its block and was stopped before it emptied the queue. At
/// 0.55 `status --format json` **exited 1** with an integrity error, so stikk could not read the
/// queue at all; at 0.58 it exits 0 and the queue carries `already_sealed: {"block_id", "route"}`.
///
/// stikk reads that field from here and says what Seal will do — finish the block that is already
/// there, and add no new one. Below the band the exit-1 refusal stays as it is: there is nothing to
/// read, and prikk's own words are what the reader gets.
pub const ALREADY_SEALED_FROM_MINOR: u32 = 58;

/// The first prikk minor whose **bundle preview checks each seal against this repository's trusted
/// keys**: prikk 0.56 (RFC 063 F6, measured at 0.58 in `measure063-0.58.txt` §D).
///
/// From here the preview carries `sealed_by_signatures[]`, each `{key_id, outcome}` with `outcome`
/// one of `sound`, `unverifiable` or `invalid` — prikk's own answer, not a name match. Below it the
/// preview says who sealed and nothing about whether it checks out, which is why stikk's own card
/// said *"a bundle names its sealer but does not prove it"*: true at 0.55, false from 0.56.
///
/// **`sealed_by` is still read at every version.** The ids are what a card lists; the outcomes say
/// what prikk made of them, and the two are separate fields because they answer separate questions.
pub const SEAL_OUTCOMES_FROM_MINOR: u32 = 56;

/// The first prikk minor whose bundle preview carries **the import's whole first-pass decision**:
/// prikk 0.58 (RFC 063 F6).
///
/// `import_refusals[]` exists at 0.57 too, but **partially** — so stikk does not read it there. A
/// list that is sometimes complete is worse than no list: a card that said *"prikk would refuse
/// this import"* from a partial answer would also, silently, say *"it would not"* when the answer
/// was merely absent. From 0.58 an empty list is prikk's own *no refusal on this pass*.
///
/// **Still not the last word**, by prikk's own note: a second pass, or a writer in between, can
/// refuse an import this list did not. The import's own refusal path is untouched.
pub const IMPORT_REFUSALS_FROM_MINOR: u32 = 58;

/// The first prikk minor whose `trust maintainer add` **answers in JSON**: prikk 0.56 (RFC 063 F7,
/// measured in `measure063-0.58.txt` §E).
///
/// At 0.55 `--format` is an unknown argument there, so stikk passes it only from here. At or above
/// it, success is `trust-add-v1` (`key_id`, `public_key`, `newly_added`, `adopted_count`) and a
/// refusal is `refusal-v1` on stdout, whose **id** stikk reads — never its words — so the two
/// key-id conflicts become a typed outcome and everything else keeps the path it has today.
pub const TRUST_ADD_JSON_FROM_MINOR: u32 = 56;

/// The first prikk minor whose **`merge-plan` answers in JSON**: prikk 0.60 (RFC 076 decision 4).
///
/// Below it `--format json` on `merge-plan` is a usage error and stikk reads the printed text,
/// taking the verdict from its one `evidence outcome:` line. At or above it the document is
/// `merge-plan-v1`, whose `status`, `outcome` and `action` are **closed sets** — a value outside
/// one is an environment error naming it, never a guess — and whose `action_message` is prikk's
/// own sentence for the next step, shown verbatim.
pub const MERGE_PLAN_JSON_FROM_MINOR: u32 = 60;

/// The first prikk minor that **finds a merge's baseline itself**: prikk 0.68 (RFC 086 decision 2,
/// measured in `m68.txt` M1 to M6).
///
/// At or above it `merge-plan` without `--baseline-block` exits 0 and its document's
/// `baseline_block_id` names the block prikk chose — *"the newest block both branches reach"* in
/// its printed line — so stikk asks for the plan without a baseline and shows the one prikk
/// planned from (`FR-080`). **Below it the flag is required**: 0.67 exits 2,
/// *"merge-plan requires --baseline-block"*, so [`crate::MergePlan`]'s own reader refuses a `None`
/// baseline there as a stikk defect rather than spawning prikk without the flag.
///
/// **What this band buys is the merge stikk declines today**: a second merge from a branch that
/// has merged before. stikk's own finder reads 200 blocks of each lineage and will not name a
/// baseline with a merge above the shared block, because prikk's `log` lists the mainline only
/// — so from here the finder is not asked at all, and the 200-block limit (`stikk-core`'s
/// `merge::MERGE_LINEAGE_LIMIT`) plays no part in a merge.
///
/// **It is not [`PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR`]**, although both are 68 (RFC 086 decision
/// 4). One is about a merge's baseline and the other about a trust plan's wording; they are two
/// facts about one release, and a single constant would make a later prikk that moved one of them
/// move the other.
pub const MERGE_FINDS_BASE_FROM_MINOR: u32 = 68;

/// The first prikk minor whose **remove plan names the other id itself**: prikk 0.68 (RFC 086
/// decision 4, F4, from prikk's letter 049 §2).
///
/// At or above it `trust maintainer remove --plan-only` says, for a key another id also holds,
/// *"note: the key of `<id>` is also adopted as `<other>`: removing `<id>` ends only that id, and
/// the key still seals, and what it signs counts, as `<other>`"*, with a *to stop it:* line after
/// it. stikk prints prikk's lines whole (`ER-02`), so at the band **stikk's own notice is not
/// added**: the reader would read one fact twice, in two wordings. Below it, 0.67's plan says
/// nothing about the other id and stikk's notice is the only place it is said.
///
/// **Decided by the band, never by reading prikk's words for the note** (decision 4): a reader of
/// prose cannot tell a missing note from a reworded one.
///
/// **Its own constant, not [`WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`] (66) and not
/// [`MERGE_FINDS_BASE_FROM_MINOR`]** (68, the same number): the handoff asked whether the last two
/// are one fact, and they are not. One is what a trust plan says, the other what a merge plan
/// finds; prikk could move either alone.
pub const PRIKK_NAMES_THE_OTHER_ID_FROM_MINOR: u32 = 68;

/// The first prikk minor that says **what it left out of a commit**: prikk 0.70 (RFC 086 decision
/// 8, F8, measured in `m70.txt` W1 to W3).
///
/// At or above it `worktree-status-report-v1` carries a `skipped` array, and a nested repository's
/// own `.prikk` is in it rather than among the `changes`: `path` `sub/.prikk`, `kind`
/// `nested-repository`, and a `detail` of prikk's own words. **At the band the array is
/// required** — a report without it is refused, as every other always-present field is — and
/// below the band it is not read at all.
///
/// **`kind` is carried, never matched on**, so a kind prikk adds later is shown rather than
/// refused. stikk branches on nothing in the entry; it draws the path and prikk's sentence.
pub const WORKTREE_SKIPPED_FROM_MINOR: u32 = 70;

/// The first prikk minor whose **`bundle verify` answers in JSON**: prikk 0.60 (RFC 076 decision
/// 5).
///
/// Below it stikk reads the printed text. At or above it the document is `bundle-verify-v1`, and
/// its `note` — prikk's own sentence that a verified bundle is not a trusted one — is shown
/// wherever stikk shows the verification.
pub const BUNDLE_VERIFY_JSON_FROM_MINOR: u32 = 60;

/// The first prikk minor whose `verify` report **counts every kind of warning line it printed**:
/// prikk 0.60 (`warning_counts`; RFC 078 decision 4).
///
/// prikk's own JSON page says the object holds *"one integer per kind of warning line the text
/// prints, **always all of them**; a kind with no warning is `0`"*, and that **the sum is the
/// number of `warning:` lines plus the `signature-envelope` lines of the text**. So from this
/// version a report without the object is a report stikk does not know, and that is an
/// environment error -- unlike every other field added at 0.60, where absent and none mean the
/// same thing.
///
/// **The keys are open.** 0.60 defined 18, 0.61 retired one (`object_temp_files`, always `0`) and
/// added two, 0.63 added `anchor_not_read` and 0.64 added `commit_index_stale_entries`: 21 at
/// 0.63 and **22 at 0.64**, both measured. A reader that knew the list would have broken four
/// times in five releases, so the reader counts what prikk sent and names
/// nothing -- which is also why stikk can say *how many* warnings it does not draw without
/// claiming to know what they are.
pub const WARNING_COUNTS_FROM_MINOR: u32 = 60;

/// The first prikk minor with a command that **opens a closed branch again**: prikk 0.65
/// (`prikk branch reopen <name>`; RFC 083 decision 3).
///
/// **This bands a way out, not a guard.** stikk refuses every write onto a closed branch at every
/// version it runs (RFC 083 decision 3), because up to 0.64 a seal onto one published and
/// reopened the branch without a word, and a branch the reader closed should stay closed. What
/// depends on the version is only the sentence's last clause: **below this there is no command to
/// name**, so the card says what stikk's own Switch can do and stops; at or above it the card also
/// names `prikk branch reopen <name>`, which stikk does not offer itself (RFC 083 decision 7
/// leaves a reopen action to its own RFC, since it is a maintainer's gated operation).
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const BRANCH_REOPEN_FROM_MINOR: u32 = 65;

/// The first prikk minor whose `status` **names a closed current branch**: prikk 0.66 (RFC 084
/// decision 2; prikk's letter 044).
///
/// Up to 0.65, `status --format json` reported a closed current branch as `null`, which stikk
/// carries as [`stikk_model::CurrentBranch::Unresolved`] -- prikk had a pointer it would not
/// resolve, which is exactly what that variant says. From 0.66 it names the branch, and whether
/// that branch is closed is the `closed` flag on its own row in `prikk branch list --all --format
/// json`, the row prikk designed for the fact. So **this bands a second read**: at or above it,
/// [`crate::Prikk::orientation`] reads the ref list beside `status` whenever `status` names a
/// branch, and answers [`stikk_model::CurrentBranch::Closed`] or
/// [`stikk_model::CurrentBranch::Branch`] from the flag. Below it, one read, and a closed current
/// branch stays `Unresolved` because that is all prikk said.
///
/// **It bands what the reader is told, not a guard.** Every write onto a closed branch is refused
/// at every version stikk runs (RFC 083 decision 3), decided from the same list's flag for the
/// **focused** ref, which needn't be the current branch. What this version decides is whether the
/// screens that say *where you are* can also say *and it is closed*.
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR: u32 = 66;

/// The first prikk minor whose **writers refuse to build on history the repository no longer
/// trusts**: prikk 0.66 (RFC 084 decision 3; prikk's letter 046).
///
/// From 0.66, `seal`, `merge`, `branch create --from` **and `tag create --target`** judge the whole
/// history behind what they build on and refuse **before writing** when a record there is signed by
/// a key that no longer counts here. All four are stikk actions: each is offered, confirmed, and
/// then refused with prikk's own sentence, and nothing is written.
///
/// **The tag is in from 0.66, measured.** RFC 084 F2 has `tag create --target` joining the three at
/// 0.67, from prikk's letters rather than from a run; the suite asks for one at both ceilings
/// (`rfc084_a_write_over_untrusted_history_is_prikks_refusal`) and meets the same trust refusal at
/// both, naming the block the tag would point at. One band, four writers.
///
/// **stikk does not foresee this one** (RFC 084 decision 3), though RFC 079 decision 9 says a
/// refusal stikk can foresee is decided in core. prikk decides it by judging the whole history and
/// keeps a cache of that judgement; stikk doing the same would be **a second trust decision**, and
/// trust is the one decision stikk must not own. `verify` is not the same question either: what
/// only closed branches reach, it sets aside ([`CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`]).
///
/// **What this constant bands is a sentence, not a guard:** from here the remove card's
/// consequence says prikk *"will refuse to build on history it signed"*, because from here it
/// does. Below it the card says what was true below it.
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR: u32 = 66;

/// The first prikk minor that will **say what removing a maintainer key would stop**, before it is
/// removed: prikk 0.61 (`trust maintainer remove --key-id <id> --plan-only`; RFC 084 decision 4).
///
/// **It writes nothing and takes no lock.** prikk prints, by object kind, what the removal would
/// stop verifying, the refs that hold those objects, and *"nothing was written"* as its last line.
/// Read in prikk's own source at the `0.61.0` tag, where `commands.rs` documents the flag and
/// `trust_retire.rs`'s `print_plan` writes those lines
/// (`.git-exclude/reports/084-prikk-0-67-rebaseline/evidence/prikk-source.txt`).
///
/// **What this bands is the remove card's own aside**, and with it a notice stikk no longer needs.
/// Below this, stikk could not count the blocks a removal would un-verify -- `log-report-v1` does
/// not say which key sealed each block (RFC 056 F4) -- so the card said *if*
/// (stikk-core's `REMOVE_MAY_FAIL_VERIFY` sentence, which stays below the band). At or above it,
/// prikk counts them and the card shows prikk's lines verbatim instead of stikk's hedge.
///
/// **0.66 adds two lines to those same lines**, not a band of its own: the plan says how many of
/// what it would stop only closed branches reach, and which branches writers will then refuse to
/// build on ([`WRITERS_REFUSE_UNTRUSTED_HISTORY_FROM_MINOR`]). They arrive inside the verbatim
/// aside, so stikk reads no field and bands no sentence for them -- the card shows whatever the
/// plan says, at every version from here up.
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const REMOVAL_PLAN_FROM_MINOR: u32 = 61;

/// The first prikk minor whose `verify` **sets aside what only closed branches reach**: prikk 0.66
/// (`closed_branch_set_aside[]` in `verify-report-v1`; RFC 084 decision 7).
///
/// A record signed by a key that does not count here -- removed, or retired past its point -- used
/// to fail the whole verdict wherever it was. From 0.66, when **only closed branches** reach it,
/// prikk reports it in its own array and **exits 0**: set aside, still readable. One that an open
/// branch, a tag or a received ref also reaches is a `publication_trust_issues[]` item and blocks,
/// as before.
///
/// **The band decides the read, never absence.** Every field of the array is *always written* from
/// 0.66 (prikk's own JSON reference, read at the `0.67.0` tag: seven rows, all `P`, all
/// `since 0.66.0`), so a 0.66 report that does not carry it is a report stikk does not understand
/// -- an environment error, not an empty list. Below the band it is absent, and there is nothing
/// to read. This is RFC 040 decision 2's rule applied to a field whose absence would otherwise
/// read as *none set aside*, which is a claim about the repository and not about the version.
///
/// **The verdict stays prikk's.** stikk draws the items as information, under a heading that says
/// what the list is, and says nothing about whether the repository is sound: prikk already did.
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const CLOSED_BRANCH_SET_ASIDE_FROM_MINOR: u32 = 66;

/// The first prikk minor whose `verify` **notes a block that does not replay instead of failing
/// over it**: prikk 0.71 (`not_replayed_notes[]` in `verify-report-v1`; RFC 089 decision 2).
///
/// A block whose state root its own patches do not produce used to fail the whole verdict wherever
/// it was. From 0.71, when **nothing local reaches it** -- received history reaches it, or nothing
/// does -- prikk notes it in this array and **exits 0**. The same delivery at 0.70 exits 1 with
/// `item-failure` and no note (measured at both, RFC 089 F1, `m71.txt` M4). A block an open branch,
/// a tag, queued work or a retirement point reaches still fails, and the sender's own `verify`
/// fails for exactly that reason.
///
/// **The band decides the read, never absence**, as [`CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`]'s does.
/// The array is *always written* from 0.71 -- empty where there is nothing to note, measured on M1
/// and M3 -- so a 0.71 report that does not carry it is a report stikk does not understand. Read as
/// absent it would say *nothing noted*, which is a claim about the repository and not about the
/// version.
///
/// **The verdict stays prikk's.** stikk draws each note as information, in its own sentence for
/// what the fields establish and then prikk's reason whole, and says nothing about whether the
/// repository is sound: prikk already did (RFC 089 decision 3).
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const NOT_REPLAYED_NOTES_FROM_MINOR: u32 = 71;

/// The first prikk minor that **refuses an `ed25519-`-shaped key id that is not the key's own**:
/// prikk 0.61 (RFC 077 §1.3, measured on the suite at 0.62).
///
/// prikk 0.61 made the derived form of an id mean what it looks like. An id of the shape
/// `ed25519-` plus 16 hex digits is now accepted **only** when it is that key's own derived id;
/// anything else is the refusal `maintainer-key-id-not-the-keys`, and prikk names both the id it
/// would accept and the labels that are always allowed.
///
/// **It refuses earlier than the two key-id conflicts** ([`crate::KeyIdConflict`]), so from here
/// an adopt that would have met one of those meets this instead: the suite's leg 4 offers a
/// *removed* derived id under another key, which 0.60 answered with
/// `maintainer-key-id-bound-to-removed-key` and 0.61 refuses on the shape alone. stikk shows
/// prikk's refusal, verbatim -- [`crate::KeyIdConflict::parse`] does not know this id, and a
/// reader must not be told *two keys, one id* about a refusal that is about neither.
pub const KEY_ID_MUST_BE_THE_KEYS_FROM_MINOR: u32 = 61;

/// The first prikk minor whose `key status` row carries **`retired`**: prikk 0.72 (RFC 090
/// decision 2).
///
/// **Measured, at format 10, on a repository neither key was retired in** (RFC 090 F1,
/// `architect/m72.txt` M1 and M1b): `key status --format json` gains exactly one key across 0.71
/// and 0.72 -- `.roles[].retired` -- and its values there are `false` for the author's row and
/// `null` for the maintainer's. **Only the author role can be retired**, which is why the
/// maintainer's value is `null` and not `false`: there is no such state for it to be in.
///
/// **What it costs stikk** (RFC 090 F3, `m72.txt` M3): at format 12 a retired author key leaves
/// **both keys usable** -- `key status` says `retired: true` *and* `usable: true`, `reason: null`.
/// So every gate that reads usability alone still offers Commit, and prikk then refuses the write
/// it was offered. The author role is read here instead, and the gate reads it directly
/// (`stikk_model::Readiness::author_retired`), because [`stikk_model::Capability`]'s own ladder
/// lets a usable maintainer author.
///
/// **The band decides the read, never absence.** The field is written from 0.72 whatever the
/// repository's format -- measured at format 10, where it is `false` -- so a 0.72 row without it is
/// a row stikk does not understand, and it says so rather than reading a missing field as *not
/// retired*, which would be a claim about the repository.
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const AUTHOR_RETIRED_FROM_MINOR: u32 = 72;

/// The first prikk minor whose queued patches carry **`author`**: prikk 0.60 (RFC 090 decision 3).
///
/// **Measured, not taken from prikk's source comment**, as RFC 090 Handoff A §2.1 asks
/// (`evidence/band.txt`): one repository per binary, each with one queued commit, `status --format
/// json` read for `queue.patches[].author`. **Absent at 0.55, 0.57, 0.58 and 0.59** -- the keys
/// there are `message`, `operations`, `patch_id` -- and **present from 0.60**, as
/// `{"outcome": "sound", "key_id": "ed25519-…"}`. The boundary is tight: 0.59 and 0.60 are
/// adjacent releases and both were run. From 0.70 the object also carries `public_key`, which stikk
/// does not read here.
///
/// **0.56 and 0.61 have no binary on this machine**, so neither was measured; the record says so
/// rather than letting a walk of what happens to be installed read as a walk of every release.
/// Nothing between 0.59 and 0.60 is missing, which is the only gap this band would turn on.
///
/// **What it is read for:** the seal's confirmation card names the work prikk does not call sound
/// (RFC 090 decision 3). Below this band a queued patch carries no outcome, and the card says
/// nothing of the kind -- not *sound*, which would be stikk answering a question prikk was never
/// asked.
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives.
pub const PATCH_AUTHOR_FROM_MINOR: u32 = 60;

/// The first prikk minor whose `log` report names **each block's own parents**,
/// `parent_block_ids`: prikk 0.57 (RFC 091 decision 1).
///
/// **Measured, release by release** (RFC 091 F3, `architect/m91.txt`): one scratch repository per
/// binary of the suite, two sealed blocks in each, `log --format json` read for the tip's keys.
/// **Absent at 0.55**, which prints `parent_count` and no ids at all; **present at 0.57 and
/// 0.58**, where the one id is the row below in a list with no gap. 0.54 and **0.56 have no binary
/// on this machine**, so neither was measured.
///
/// **The band is the version measured, 57, and prikk's letter 056 says 0.56.** At 0.56, then,
/// stikk declines where it could have answered — which is the safe direction and the only one a
/// measurement supports (F3). A band set at 56 on prikk's word would have stikk read a key it has
/// never seen written.
///
/// **The band decides the read, never the key's absence** (decision 1), as
/// [`CLOSED_BRANCH_SET_ASIDE_FROM_MINOR`]'s does. At or above this version the key is **required**:
/// a 0.57 report without it is a report stikk does not understand, and reading it as *no parents*
/// would be a claim about the repository — that every block is a root — rather than about the
/// version. Below it, [`crate::ParentsNamed::NotReported`], whatever the document holds.
///
/// **What it is read for:** *which block was this one made from?* — asked once, in
/// `stikk_core::made_from` (no link: core depends on this crate, not the other way round), and
/// answered for undo and for Compare (RFC 091 decisions 2 and 3).
/// Below the band neither can answer it, and both say so in stikk's own words rather than taking
/// the row below the block in `log` to be its parent. That row is not the parent when the list
/// leaves blocks out, which prikk's letter 056 shows it can (RFC 091 F1).
///
/// **The number lives here and nowhere else**, for the reason [`JSON_REPORTS_FROM_MINOR`] gives:
/// the sentences undo and Compare write build the version from this constant.
pub const PARENT_BLOCK_IDS_FROM_MINOR: u32 = 57;

/// A parsed semantic version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version {
    /// Major component.
    pub major: u32,
    /// Minor component.
    pub minor: u32,
    /// Patch component.
    pub patch: u32,
}

impl Version {
    /// Parse a `prikk --version` line such as `prikk 0.27.1`. Tolerant of surrounding whitespace and
    /// a leading program name; strict about the `major.minor.patch` shape.
    ///
    /// # Errors
    /// [`StikkError::Environment`] when no `major.minor.patch` triple can be found — encountering
    /// that means stikk misread prikk's version output.
    pub fn parse_version_line(line: &str) -> Result<Self> {
        // Take the last whitespace-separated token that looks like a version triple.
        let candidate = line
            .split_whitespace()
            .rev()
            .find(|tok| tok.split('.').count() == 3)
            .ok_or_else(|| {
                StikkError::environment_msg(format!(
                    "could not find a version in prikk output: {line:?}"
                ))
            })?;
        let mut parts = candidate.split('.');
        let mut next = |what: &str| -> Result<u32> {
            let raw = parts.next().ok_or_else(|| {
                StikkError::environment_msg(format!("prikk version missing {what} component"))
            })?;
            // Strip any trailing non-digit suffix (e.g. a pre-release tag) from the patch.
            let digits: String = raw.chars().take_while(char::is_ascii_digit).collect();
            digits.parse::<u32>().map_err(|_| {
                StikkError::environment_msg(format!(
                    "prikk version {what} is not a number: {raw:?}"
                ))
            })
        };
        let major = next("major")?;
        let minor = next("minor")?;
        let patch = next("patch")?;
        Ok(Self {
            major,
            minor,
            patch,
        })
    }

    /// Whether this version is at or above the floor stikk requires (design NFR-R03; RFC 009 decision
    /// 6). `false` degrades the operation layer to read-only rather than misrender an unknown format.
    #[must_use]
    pub fn is_supported(self) -> bool {
        self.major == SUPPORTED_MAJOR && self.minor >= SUPPORTED_MIN_MINOR
    }

    /// Whether this version is within the range stikk has actually checked its output shapes against —
    /// at or above the floor **and** at or below the validated ceiling (RFC 009 decision 7). A
    /// `is_supported` prikk that is not `is_validated` still runs; the caller says its shapes are
    /// unverified rather than claiming a validation stikk has not done.
    #[must_use]
    pub fn is_validated(self) -> bool {
        self.is_supported() && self.minor <= VALIDATED_MAX_MINOR
    }
}

/// The validated ceiling as a display string (`"0.42"` at the time of writing), for UI copy that says
/// what range stikk has actually checked its shapes against. **Nothing else may hardcode this number**:
/// a renderer that copies it as a string literal instead of calling this drifts the moment the ceiling
/// moves again — exactly what RFC 015 found in `stikk-tui`'s own Orientation view, still reading "0.30"
/// after RFC 012 F-e had already raised the ceiling to 31 and no one had touched the copy.
///
/// *(This doc comment's own example said `"0.33"` until RFC 021's sweep caught it — the function whose
/// whole purpose is to stop the number being copied had a stale copy of it in its own documentation.
/// Illustrative text drifts the same way renderer text does; it is just harder to notice, because
/// nothing renders it.)*
#[must_use]
pub fn validated_ceiling_display() -> String {
    format!("{SUPPORTED_MAJOR}.{VALIDATED_MAX_MINOR}")
}

/// The supported/validated minor-version bounds themselves (`SUPPORTED_MIN_MINOR`,
/// `VALIDATED_MAX_MINOR`), for tooling that needs the numbers rather than a yes/no answer or a display
/// string. Everything *inside* stikk keeps using [`Version::is_supported`]/[`Version::is_validated`]/
/// [`validated_ceiling_display`] — this exists for what is outside stikk: the real-binary integration
/// suite's CI workflow reads it (via `examples/print_version_matrix.rs`) to decide which two prikk
/// versions to install, so raising or lowering either bound here widens or narrows what that suite
/// exercises without anyone having to remember a second place to update (`TS-07`; RFC 019 §6).
#[must_use]
pub fn supported_minor_range() -> (u32, u32) {
    (SUPPORTED_MIN_MINOR, VALIDATED_MAX_MINOR)
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}

#[cfg(test)]
mod tests;
