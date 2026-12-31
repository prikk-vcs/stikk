//! The CLI backend — drives the `prikk` binary (design SEAM-01/SEAM-03, MOD-02).
//!
//! This is the v1 implementor of [`crate::Prikk`]. It honours the constraints the seam exists to
//! localize:
//! - **CON-1** — it uses only the public `prikk` command surface; it never reads `.prikk/` directly.
//! - **UD-04 (EPIPE guard)** — it reads prikk's stdout and stderr fully to end (via
//!   [`std::process::Command::output`]) before inspecting the exit, so prikk never receives EPIPE
//!   writing to a closed pipe.
//! - **UD-02 (parse containment)** — output parsing is confined here and refuses rather than
//!   fabricates on an unrecognized shape; a stray field is an environment fault, never a guess.
//! - **SEAM-06** — it passes prikk no key material; prikk reads its own environment when it signs.
//! - **RFC 009 F6** — prikk 0.28 split its exit contract into `0` success / `1` operational failure /
//!   `2` usage error (a bad argument list, detected before any repository work). Exit `2` means *stikk*
//!   built a bad command, not that prikk refused something; it is never classified as prikk's voice.
//! - **SEAM-05 (handshake caching, RFC 010)** — the version probe runs at most once per backend
//!   instance, cached in a [`std::sync::OnceLock`], matching the design's "recorded at open"
//!   semantics: a session does not notice prikk being upgraded underneath it, which is correct.
//!
//! The program invoked defaults to `prikk` on `PATH`, overridable with `STIKK_PRIKK_BIN` for testing
//! against a specific build.

use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use stikk_model::{Capability, ChangeToken, CurrentBranch, RequestCategory, Result, StikkError};

use crate::env;
use crate::version::Version;
use crate::{
    CommitResult, Handshake, History, Orientation, Prikk, RefEntry, SealResult, ShowReport,
    StateReport, WorktreeStatus,
};

mod classify;
mod parse;
mod parse_json;

/// **The prose reader, reachable from a test** (RFC 057's equivalence leg).
///
/// `orientation` picks one of two readers by version, so nothing in the product can run the
/// other against the same repository -- which is exactly what the leg has to do to prove that
/// the JSON path shows what the prose path showed. The alternative would be a second backend
/// built around a fake binary, which would prove something about the fake.
///
/// **Not for product code**: every caller inside stikk goes through [`Prikk::orientation`],
/// which decides the band.
///
/// # Errors
/// As the prose reader: a [`StikkError::Environment`] naming the field it could not read.
#[doc(hidden)]
pub fn orientation_from_prose(status: &str, prikk_minor: u32) -> Result<Orientation> {
    parse::orientation(status, prikk_minor)
}

/// The exit code prikk uses for a usage error detected before any repository work — an unknown,
/// duplicate, or malformed argument (prikk 0.28+; RFC 009 F6). This is a bug in the command *stikk*
/// assembled, never prikk's semantic refusal, so it is routed to [`StikkError::Internal`] and must
/// never reach [`classify::classify`].
const USAGE_ERROR_EXIT: i32 = 2;

/// prikk's own clause when it refuses a ref it treats as absent — the one string the RFC 034 repair
/// keys on.
///
/// **prikk 0.45.0 made `worktree-status --ref R` and `log --ref R` refuse when `R` has no published
/// history** (`precondition not met: ref R does not exist in this repository`, exit 1, measured at
/// 0.45.0 and 0.46.0; 0.44.0 and below report normally). That is **every** ref until a repository's
/// first `seal`, so the Changes view, History and commit's preview all refused on a new repository —
/// the path RFC 032's own increment shipped.
///
/// prikk changed this deliberately, for a ref that is genuinely absent. **An unpublished ref is not an
/// absent ref**, and prikk's own default path still agrees: **with no `--ref` at all both commands
/// report**, and the report names the ref it used (`"ref": "heads/main"`). So stikk retries without
/// `--ref` and **verifies from the report itself** that it got the ref it asked for
/// ([`CliBackend::worktree_status_without_ref`], [`CliBackend::history_without_ref`]).
///
/// **Matched as prikk's semantic clause, never on the `precondition not met:` prefix** — `classify.rs`'s
/// standing rule, and the reason prikk's class-word churn has never broken a match here.
///
/// **When prikk restores the behaviour** (stikk letter 015 asks it to), this constant, the two retry
/// methods and their two call sites retire together; nothing else depends on them. The repair stays as
/// long as stikk supports a prikk in the 0.45–0.46 band.
const ABSENT_REF_CLAUSE: &str = "does not exist in this repository";

/// prikk's own `refusal-v1` id for **a repository it cannot open** (RFC 083 decision 5, from
/// prikk's letter 043).
///
/// **`extract` and `cat` answer this id for every such folder**, at 0.64 and 0.65 alike -- prikk
/// measured both and said so when correcting its letter 042. A symbolic-link `.prikk`, a missing
/// `.prikk`, a `.prikk` that is a file: one id, and a fact about **where the repository is**
/// rather than about the operation. So [`CliBackend::extract_report`] routes this id to an
/// environment fault, with prikk's message whole, and every other id keeps the refusal path it
/// has had since RFC 053.
const NOT_A_REPOSITORY_REFUSAL: &str = "not-a-repository";

/// **The one `merge-plan` refusal that is an answer rather than a fault** (RFC 086 decision 2, Q1
/// answered A): prikk will not choose between several newest common blocks, or proves the merge
/// from none of the ones it tried.
///
/// Read as an **id**, never from prikk's words, exactly as [`NOT_A_REPOSITORY_REFUSAL`] is: at 0.68
/// the message names both blocks and at 0.69 and later it names none (RFC 086 F6), and a reader of
/// the prose could not tell either from any other precondition. The view shows prikk's message
/// whole, with no Confirm.
const MERGE_BASE_AMBIGUOUS_REFUSAL: &str = "merge-base-ambiguous";

/// Whether prikk's output carries [`ABSENT_REF_CLAUSE`]. prikk writes this refusal to stderr with an
/// empty stdout (measured at 0.45.0 and 0.46.0); both streams are read so the match does not depend on
/// which one a future prikk picks.
fn refuses_absent_ref(stdout: &str, stderr: &str) -> bool {
    let carries = |text: &str| text.to_ascii_lowercase().contains(ABSENT_REF_CLAUSE);
    carries(stdout) || carries(stderr)
}

/// A [`Prikk`] implementation that shells out to the `prikk` binary.
#[derive(Debug, Clone)]
pub struct CliBackend {
    program: OsString,
    /// The version probe, run at most once per instance (SEAM-05; RFC 010). `OnceLock` is `Send + Sync`
    /// whenever its contents are, so this does not disturb the trait's `Send + Sync` bound.
    handshake_cache: OnceLock<Handshake>,
}

impl Default for CliBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl CliBackend {
    /// Whether this session's prikk offers `--format json` for `log`, `branch` and `tag` (RFC 026 §6).
    ///
    /// Reads the cached handshake, so the gate costs nothing after the first call. **The number lives
    /// in one place**, [`crate::JSON_REPORTS_FROM_MINOR`], which this gate and every view built on a
    /// JSON-only report read: a second copy in any call site is how `0.30` survived in `stikk-tui`'s
    /// Orientation copy after the ceiling had moved twice (RFC 015), and RFC 035 review v1 §2.2 caught
    /// this very constant being copied into `stikk-core` three weeks after it was written down here.
    ///
    /// # Errors
    /// Propagates the handshake's own error — a version stikk cannot read is not a version it can
    /// choose a flag for.
    fn reads_json(&self) -> Result<bool> {
        Ok(Prikk::handshake(self)?.version.minor >= crate::JSON_REPORTS_FROM_MINOR)
    }

    /// Construct a backend using `prikk` on `PATH`, or the `STIKK_PRIKK_BIN` override if set.
    #[must_use]
    pub fn new() -> Self {
        let program =
            std::env::var_os("STIKK_PRIKK_BIN").unwrap_or_else(|| OsString::from("prikk"));
        Self {
            program,
            handshake_cache: OnceLock::new(),
        }
    }

    /// Construct a backend that invokes an explicit program path (used in tests).
    #[must_use]
    pub fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            handshake_cache: OnceLock::new(),
        }
    }

    /// Run `prikk` with `args`, optionally in `cwd`, draining both streams fully before classifying
    /// the exit. On a non-zero exit the combined message is classified into the error taxonomy, using
    /// `category` to disambiguate where the message text alone is ambiguous (design UD-05) — unless
    /// the exit is prikk's usage-error code, which is a stikk bug, not prikk's voice (RFC 009 F6).
    fn run<I, S>(&self, cwd: Option<&Path>, category: RequestCategory, args: I) -> Result<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<OsString> = args
            .into_iter()
            .map(|a| a.as_ref().to_os_string())
            .collect();
        let mut command = Command::new(&self.program);
        command.args(&args);
        if let Some(dir) = cwd {
            command.current_dir(dir);
        }
        // `output()` reads stdout and stderr to EOF, which is exactly the drain the EPIPE guard needs
        // (UD-04): stikk never closes prikk's stdout early, so prikk never panics writing to us.
        let output = command.output().map_err(|error| {
            StikkError::environment(
                format!(
                    "could not launch prikk ({}): is it installed and on PATH?",
                    self.program.to_string_lossy()
                ),
                error,
            )
        })?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        if output.status.success() {
            return Ok(stdout);
        }
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.code() == Some(USAGE_ERROR_EXIT) {
            return Err(self.usage_error(&args, &stdout, &stderr));
        }
        Err(classify::classify(&stdout, &stderr, category))
    }

    /// **Absolute, or stikk refuses to run prikk at all.**
    ///
    /// `cat` and `extract` take no repository argument, so [`Self::run`] gives them the
    /// repository as their working directory — and prikk then resolves a relative destination
    /// against *that*. A relative path here would therefore write **inside the repository**,
    /// which is the one outcome RFC 053 decision 4 exists to prevent, and it would do it after
    /// stikk's own check had already passed on a different interpretation of the same string.
    ///
    /// **A refusal, not a `debug_assert!`.** RFC 053 §2 asks for both; the assertion turned out to
    /// add nothing and cost something. It cannot fire in a release build, where the damage would
    /// be done, and in a debug build it panics *before* the refusal can be reached — which made
    /// the refusal itself untestable in the only profile tests run in. One check, in both
    /// profiles, and a panic is never the right answer in a TUI anyway.
    fn absolute(path: &Path, what: &str) -> Result<()> {
        if path.is_absolute() {
            return Ok(());
        }
        Err(StikkError::environment_msg(format!(
            "stikk would have asked prikk to write to a relative {what} ({}), which prikk \
             resolves against the repository itself. Resolve it before calling the seam.",
            path.display()
        )))
    }

    /// Run an `extract` and read its report, turning a **`refusal-v1` document on stdout** into
    /// prikk's refusal with its `message` verbatim (RFC 053 decision 1, F1).
    ///
    /// **Why not [`Self::run`].** `extract --format json` answers a refusal on **stdout**, as a
    /// document, and exits 1. `run` would hand that exit to the classifier, which reads prose —
    /// and prose is exactly what this document is not. So the exit is caught here, the document
    /// is recognized by its `schema_version` alone, and anything that is *not* one falls through
    /// to the same classifier every other command uses.
    fn extract_report(&self, repo: &Path, args: Vec<OsString>) -> Result<crate::ExtractReport> {
        let (stdout, stderr, ok) = self.run_capturing(Some(repo), args)?;
        if !ok {
            // **One fact, one class** (RFC 083 decision 5, after prikk's letter 043). `extract`
            // and `cat` answer **`not-a-repository`** for every repository they cannot open --
            // at 0.64 and 0.65 alike, measured by prikk -- and this reader turned every
            // `refusal-v1` document into a refusal, so a symbolic-link `.prikk` was an
            // environment fault to every other read of the same folder and a refusal to this
            // one. The id decides; **prikk's message stays whole** either way.
            //
            // The id is read with `refusal_id_and_message`, which `trust_write` already uses,
            // rather than a second parser for the same document.
            if let Some((id, message)) = parse_json::refusal_id_and_message(&stdout)?
                && id == NOT_A_REPOSITORY_REFUSAL
            {
                return Err(StikkError::environment_msg(message));
            }
            if let Some(message) = parse_json::refusal_message(&stdout)? {
                return Err(StikkError::Refusal { message });
            }
            return Err(classify::classify(
                &stdout,
                &stderr,
                RequestCategory::Exchange,
            ));
        }
        parse_json::extract_report(&stdout)
    }

    /// Run `prikk`, draining both streams, and return `(stdout, stderr, success)` **without**
    /// classifying a non-zero exit. Used where a non-zero exit is a normal outcome the caller must
    /// interpret itself — `worktree-status` exits 1 for a *dirty* tree (RFC 008 finding 2 / UD-05). A
    /// usage-error exit (`2`) is still handled here, since it is never a normal outcome for any caller
    /// (RFC 009 F6).
    fn run_capturing<I, S>(&self, cwd: Option<&Path>, args: I) -> Result<(String, String, bool)>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<OsString> = args
            .into_iter()
            .map(|a| a.as_ref().to_os_string())
            .collect();
        let mut command = Command::new(&self.program);
        command.args(&args);
        if let Some(dir) = cwd {
            command.current_dir(dir);
        }
        let output = command.output().map_err(|error| {
            StikkError::environment(
                format!(
                    "could not launch prikk ({}): is it installed and on PATH?",
                    self.program.to_string_lossy()
                ),
                error,
            )
        })?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.code() == Some(USAGE_ERROR_EXIT) {
            return Err(self.usage_error(&args, &stdout, &stderr));
        }
        Ok((stdout, stderr, output.status.success()))
    }

    /// Run `prikk`, draining both streams, and return `(stdout, stderr, code)` — the exit **code**,
    /// not just whether it was zero.
    ///
    /// **For [`Prikk::verify`] and nothing else.** `verify` is the one command whose non-zero exit
    /// can carry a complete, valid report: a damaged repository exits 1 *and* prints the whole
    /// `verify-report-v1` (RFC 040 F2, measured). Telling that apart from a refusal needs the code
    /// itself — [`Self::run_capturing`] gives only a boolean, which cannot distinguish prikk's
    /// exit 1 from any other failure, and that distinction is the whole rule.
    ///
    /// **No other method may use this.** Every other command on this trait means one thing by a
    /// non-zero exit: prikk refused, or stikk has a bug. Reaching for the raw code elsewhere would
    /// be a caller deciding for itself which failures to believe, which is exactly what
    /// [`Self::run`]'s classification exists to prevent (UD-05). A usage-error exit (`2`) is still
    /// handled here, since it is never a normal outcome for any caller (RFC 009 F6).
    ///
    /// `code` is `None` only where the platform reports no code (a signal on Unix), which is not a
    /// refusal and not a report — the caller treats it as it treats any other unexpected exit.
    fn run_with_status<I, S>(
        &self,
        cwd: Option<&Path>,
        args: I,
    ) -> Result<(String, String, Option<i32>)>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let args: Vec<OsString> = args
            .into_iter()
            .map(|a| a.as_ref().to_os_string())
            .collect();
        let mut command = Command::new(&self.program);
        command.args(&args);
        if let Some(dir) = cwd {
            command.current_dir(dir);
        }
        let output = command.output().map_err(|error| {
            StikkError::environment(
                format!(
                    "could not launch prikk ({}): is it installed and on PATH?",
                    self.program.to_string_lossy()
                ),
                error,
            )
        })?;
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.code() == Some(USAGE_ERROR_EXIT) {
            return Err(self.usage_error(&args, &stdout, &stderr));
        }
        Ok((stdout, stderr, output.status.code()))
    }

    /// Run one ref-writing command, and keep what it printed (RFC 044 decision 1).
    ///
    /// The three operations differ only in their argument vector, and share everything that
    /// matters: the band, the readiness check, the category, and that **prikk's output is kept
    /// verbatim and never parsed for state** (§6 trap 2). One helper, so the three cannot drift
    /// in any of it.
    ///
    /// **Readiness is checked before prikk runs** (decision 2), the same fold [`Prikk::seal`]
    /// applies and for the same reason: adoption can change between orientation and this call.
    /// prikk's own signature refusal is the fallback, never the first thing a reader sees.
    ///
    /// `what` names the operation in that readiness message, in stikk's words.
    fn write_ref(&self, repo: &Path, args: &[&str], what: &str) -> Result<crate::RefWrite> {
        if Prikk::handshake(self)?.version.minor < crate::CURRENT_BRANCH_FROM_MINOR {
            return Ok(crate::RefWrite::Unavailable);
        }
        let readiness = Prikk::readiness(self, repo)?.readiness;
        if !Capability::derive(readiness).may_publish() {
            return Err(StikkError::NotReady {
                detail: format!("{what} needs MAINTAINER signing readiness"),
            });
        }
        let out = self.run(Some(repo), RequestCategory::Publication, args)?;
        Ok(crate::RefWrite::Done(printed_lines(&out)))
    }

    /// The two trust writes, which differ only in their argv (RFC 056 decision 1).
    ///
    /// **Banded first, like every other write**: below the band nothing is spawned, not even the
    /// readiness read. **No key is asked for**: `Trust` requires `ReadWrite` and nothing more
    /// (`category.rs`), which is what prikk measured -- both commands run with no key material
    /// at all (F1). **No `--format`**, which prikk refuses as an unknown argument -- **true only
    /// below 0.56** (RFC 063 F7): from there `add` answers in JSON and has its own path in
    /// [`Self::trust_add`], and this helper serves `remove`, plus `add` below that band.
    fn trust_write(&self, repo: &Path, args: &[&OsStr], what: &str) -> Result<crate::TrustWritten> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::TrustWritten::Unavailable);
        }
        if !Prikk::readiness(self, repo)?.readiness.may_operate() {
            return Err(StikkError::NotReady {
                detail: format!("{what} is not available in read-only mode"),
            });
        }
        let out = self.run(Some(repo), RequestCategory::Trust, args.iter().copied())?;
        Ok(crate::TrustWritten::Done(printed_lines(&out)))
    }

    /// Build the [`StikkError::Internal`] for a usage-error exit (RFC 009 F6): the repository was not
    /// touched (no repository work runs before prikk validates its arguments), so the fault-screen
    /// framing `present()` already gives `Internal` ("the repository was not touched") is accurate
    /// here. prikk's own message is kept — it names the bad argument — but the class is stikk's, never
    /// prikk's refusal voice.
    fn usage_error(&self, args: &[OsString], stdout: &str, stderr: &str) -> StikkError {
        let command = args
            .iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ");
        StikkError::Internal {
            detail: format!(
                "stikk ran `{} {command}`, which prikk rejected as a usage error — a stikk bug, not \
                 prikk's refusal: {}",
                self.program.to_string_lossy(),
                classify::pick_message(stdout, stderr),
            ),
        }
    }
    /// The RFC 034 retry for [`Prikk::worktree_status`]: **the same command with the `--ref <reff>` pair
    /// removed**, and everything else identical. The report is accepted **only when it names `reff`**.
    ///
    /// `None` on every other outcome — the retry refuses, its report does not parse, or it names another
    /// ref — and the caller then returns prikk's original refusal. **Showing a report for a ref the user
    /// did not ask about is the failure this must never have** (`T-T4`), which is why the report's own
    /// `ref` is the check: it costs no extra call and it cannot race. **Nothing consults `refs()` or
    /// `current_branch`** to decide this (RFC 034 Handoff A §3), and the retry is never cached.
    fn worktree_status_without_ref(
        &self,
        repo: &Path,
        reff: &str,
        prikk_minor: u32,
    ) -> Option<WorktreeStatus> {
        let (stdout, _stderr, _success) = self
            .run_capturing(Some(repo), ["worktree-status", "--format", "json"])
            .ok()?;
        let status = parse_json::worktree_status(&stdout, prikk_minor).ok()?;
        (status.reff == reff).then_some(status)
    }

    /// The RFC 034 retry for [`Prikk::history`]. See [`Self::worktree_status_without_ref`] for why the
    /// report's own ref is the only thing that may accept it.
    fn history_without_ref(
        &self,
        repo: &Path,
        reff: &str,
        limit: &str,
        prikk_minor: u32,
    ) -> Option<History> {
        let out = self
            .run(
                Some(repo),
                RequestCategory::ReadHistory,
                ["log", "--limit", limit, "--format", "json"],
            )
            .ok()?;
        let history = parse_json::history(&out, prikk_minor).ok()?;
        (history.reff == reff).then_some(history)
    }

    /// **The band for `warning_counts`** (prikk >= 0.60, RFC 078 decision 4), beside the command
    /// that read it -- as every other banded read in this file puts its gate.
    ///
    /// prikk's own JSON page says the object is written with **all** its keys from 0.60 on, so
    /// from that version **a report without it is a report stikk does not know**, and that is
    /// stikk's environment error rather than a silent zero: *no warnings* and *no count of
    /// warnings* are different facts, and Verify's claim is built on the difference. Below 0.60
    /// the object does not exist and the reader's *not reported* is exactly right.
    ///
    /// The reader itself is given a document and no version, which is why this is here and not
    /// there.
    fn with_warning_counts(&self, report: crate::Verification) -> Result<crate::Verification> {
        let minor = Prikk::handshake(self)?.version.minor;
        if minor >= crate::WARNING_COUNTS_FROM_MINOR && !report.warning_counts.is_reported() {
            return Err(StikkError::environment_msg(format!(
                "prikk's verify report has no `warning_counts`, which prikk \
                 0.{} and above always write (this prikk is 0.{minor})",
                crate::WARNING_COUNTS_FROM_MINOR
            )));
        }
        Ok(report)
    }

    /// **The second read a closed current branch costs**, from prikk 0.66 (RFC 084 decision 2).
    ///
    /// `status` names the branch; whether it is closed is the `closed` flag on that branch's own
    /// row in `prikk branch list --all --format json`, which is where prikk put the fact (letter
    /// 044). So when `status` names a branch and this prikk is 0.66 or above, the ref list is read
    /// too and the answer is [`CurrentBranch::Closed`] or [`CurrentBranch::Branch`] from the flag.
    ///
    /// **Below 0.66 this does nothing at all**, and must not: there a closed current branch is
    /// reported as `null`, which [`parse_json::orientation`] has already carried as
    /// [`CurrentBranch::Unresolved`] -- prikk had a pointer it would not resolve, which is what
    /// that variant says. Only the three other states reach here unchanged at every version.
    ///
    /// **A branch before its first seal is in no list, and that is not a disagreement.** RFC 037
    /// decision 3: prikk names the current branch in `unpublished_current_branch` when it has no
    /// published history, and `branches` holds published refs. Such a branch **cannot have been
    /// closed** -- there is nothing there to close -- so it stays [`CurrentBranch::Branch`], as it
    /// was before this read existed. This was measured, not foreseen: the first run of RFC 084
    /// Handoff A's §3 leg failed on a freshly `setup` repository, where `status` names `heads/main`
    /// and the ref list is empty, and the rule as the handoff wrote it would have made every such
    /// repository an error at prikk 0.66 and above.
    ///
    /// **A branch in neither place is an error naming both reads**, as a malformed field is, and
    /// never a guess at [`CurrentBranch::Branch`]: the two reads are of one repository a moment
    /// apart, and if they disagree about which branches exist then what the screen would say about
    /// *where you are* is not known. A reader is owed that, not a default.
    fn closed_if_the_list_says_so(
        &self,
        repo: &Path,
        prikk_minor: u32,
        orientation: Orientation,
    ) -> Result<Orientation> {
        if prikk_minor < crate::CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR {
            return Ok(orientation);
        }
        let CurrentBranch::Branch(named) = &orientation.current_branch else {
            return Ok(orientation);
        };
        let listed = self.refs(repo)?;
        let Some(row) = listed
            .refs
            .iter()
            .find(|entry| entry.name == named.as_str())
        else {
            if listed.unpublished_current.name() == Some(named.as_str()) {
                // **Nothing is published on it, so nothing about it is closed** (RFC 037 decision
                // 3): a branch before its first seal is named in `unpublished_current_branch` and
                // is in no list, which is not the two reads disagreeing.
                return Ok(orientation);
            }
            return Err(StikkError::environment_msg(format!(
                "prikk's `status` names `{named}` as the current branch, and its \
                 `branch list --all` holds that ref neither among the branches nor as the \
                 unpublished current one -- so whether that branch is closed, which prikk 0.{} \
                 and above report on its row, cannot be read",
                crate::CLOSED_CURRENT_BRANCH_NAMED_FROM_MINOR
            )));
        };
        if !row.closed {
            return Ok(orientation);
        }
        let named = named.clone();
        Ok(Orientation {
            current_branch: CurrentBranch::Closed(named),
            ..orientation
        })
    }
}

impl Prikk for CliBackend {
    fn readiness(&self, repo: &Path) -> Result<crate::ReadinessReport> {
        // The three bands (RFC 026 §4), chosen from the cached handshake. **One number, one place** —
        // the `0.30`-in-two-places lesson (RFC 015) is why this is not repeated at any call site.
        const KEY_STATUS_FROM: u32 = 41;
        const KEY_DIRECTORY_FROM: u32 = 40;

        let minor = Prikk::handshake(self)?.version.minor;
        let read_only = env::read_only_override();
        // Established by presence, on every band — it is the answer at ≤ 0.39 and the stale-variable
        // warning above it (`key-status-v1` has no `legacy_variable_set`; measured, not read).
        let stale = env::stale_seed_variables();

        if minor < KEY_DIRECTORY_FROM {
            let readiness = env::read_readiness(read_only);
            return Ok(crate::ReadinessReport {
                readiness,
                // On this band the seed variables are the mechanism, so being set is not stale.
                author: crate::RoleDetail::default(),
                maintainer: crate::RoleDetail::default(),
            });
        }

        if minor < KEY_STATUS_FROM {
            // **0.40 exactly** (Q1, ruled (b)): seeds moved to a key directory and nothing shipped to
            // ask about them until 0.41. stikk reports unknown, names the cause and names the fix,
            // rather than probing — the probe would need its own parse and its own fixtures, re-verified
            // at every re-baseline from now on, to serve one version that was current for a day.
            return Ok(crate::ReadinessReport {
                readiness: stikk_model::Readiness {
                    author: stikk_model::RoleReadiness::Unverifiable,
                    maintainer: stikk_model::RoleReadiness::Unverifiable,
                    read_only,
                    author_retired: false,
                },
                author: crate::RoleDetail {
                    stale_seed_variable: stale.author,
                    ..crate::RoleDetail::default()
                },
                maintainer: crate::RoleDetail {
                    stale_seed_variable: stale.maintainer,
                    ..crate::RoleDetail::default()
                },
            });
        }

        // ≥ 0.41: prikk answers. One spawn covers both roles — `key status` without `--role` reports
        // every role in one `roles` array, measured on a real 0.41.0.
        let out = self.run(
            Some(repo),
            RequestCategory::ReadState,
            ["key", "status", "--format", "json"],
        )?;
        let rows = parse_json::key_status(&out, minor)?;
        let role = |want: &str| rows.iter().find(|(name, _, _)| name == want);
        let build = |want: &str, stale_set: bool| {
            role(want).map_or_else(
                || {
                    // A role prikk did not report is absent, never assumed ready.
                    (
                        stikk_model::RoleReadiness::NotReady,
                        crate::RoleDetail {
                            stale_seed_variable: stale_set,
                            ..crate::RoleDetail::default()
                        },
                    )
                },
                |(_, detail, facts)| {
                    let state = if facts.usable {
                        stikk_model::RoleReadiness::Known(facts.binding)
                    } else {
                        stikk_model::RoleReadiness::NotReady
                    };
                    let mut detail = detail.clone();
                    detail.stale_seed_variable = stale_set;
                    (state, detail)
                },
            )
        };
        let (author_state, author_detail) = build("author", stale.author);
        let (maintainer_state, maintainer_detail) = build("maintainer", stale.maintainer);
        // **Only what prikk said** (RFC 090 decision 2): `Some(true)` on the author's own row and
        // nothing else. A role prikk did not report, a prikk below the band, and the maintainer's
        // `null` all leave this false -- stikk withholds the author's writes because prikk said the
        // key was retired, never because it could not ask.
        let author_retired =
            role("author").is_some_and(|(_, _, facts)| facts.retired == Some(true));
        Ok(crate::ReadinessReport {
            readiness: stikk_model::Readiness {
                author: author_state,
                maintainer: maintainer_state,
                read_only,
                author_retired,
            },
            author: author_detail,
            maintainer: maintainer_detail,
        })
    }

    fn handshake(&self) -> Result<Handshake> {
        if let Some(cached) = self.handshake_cache.get() {
            return Ok(cached.clone());
        }
        let raw = self.run(None, RequestCategory::ReadHistory, ["--version"])?;
        let raw_version = raw.trim().to_string();
        let version = Version::parse_version_line(&raw_version)?;
        let handshake = Handshake {
            supported: version.is_supported(),
            validated: version.is_validated(),
            version,
            raw_version,
        };
        // `OnceLock::set` losing a race is fine: both sides computed the same probe of the same
        // process, so whichever value ends up cached is equivalent. Ignore the "already set" case.
        let _ = self.handshake_cache.set(handshake.clone());
        Ok(handshake)
    }

    fn orientation(&self, repo: &Path) -> Result<Orientation> {
        // RFC 030 decision 1: only the version tells a prikk with no current-branch pointer (< 0.42)
        // from a report that lost its `current branch:` line (≥ 0.42) — the handshake is cached.
        let prikk_minor = Prikk::handshake(self)?.version.minor;
        // **RFC 057 decision 1: the schema where there is one, the prose at the floor.** The gate
        // is here, beside the flag it adds, as `history`'s is — a parser that had to know the
        // version would be two parsers in one function. **One read either way.**
        if prikk_minor >= crate::ORIENTATION_JSON_FROM_MINOR {
            let status = self.run(
                Some(repo),
                RequestCategory::ReadHistory,
                ["status", "--format", "json"],
            )?;
            let orientation = parse_json::orientation(&status)?;
            return self.closed_if_the_list_says_so(repo, prikk_minor, orientation);
        }
        let status = self.run(Some(repo), RequestCategory::ReadHistory, ["status"])?;
        parse::orientation(&status, prikk_minor)
    }

    fn history(&self, repo: &Path, reff: &str, limit: usize) -> Result<History> {
        let limit = limit.to_string();
        // **The version, for `parent_block_ids`' band alone** (RFC 091 decision 1). Read here
        // rather than in the parser for this file's standing reason: a parser that had to know the
        // version would be two parsers in one function. The handshake is cached.
        let prikk_minor = Prikk::handshake(self)?.version.minor;
        // RFC 026 §6: JSON where prikk offers it, prose at the floor. The gate is here, beside the
        // flag it adds, rather than inside either parser — a parser that had to know the version
        // would be two parsers in one function.
        if self.reads_json()? {
            let refused = match self.run(
                Some(repo),
                RequestCategory::ReadHistory,
                [
                    "log",
                    "--ref",
                    reff,
                    "--limit",
                    limit.as_str(),
                    "--format",
                    "json",
                ],
            ) {
                Ok(out) => return parse_json::history(&out, prikk_minor),
                Err(refused) => refused,
            };
            // RFC 034 decision 1, exactly as in `worktree_status` above. `run` has already classified
            // this; prikk's absent-ref refusal matches no arm and so degrades to `Refusal` carrying
            // prikk's verbatim message (`classify.rs`'s documented default), which is where the clause
            // is read from.
            if let StikkError::Refusal { message } = &refused
                && refuses_absent_ref("", message)
                && let Some(history) =
                    self.history_without_ref(repo, reff, limit.as_str(), prikk_minor)
            {
                return Ok(history);
            }
            return Err(refused);
        }
        // The prose path needs no RFC 034 repair, for the reason `worktree_status` gives: prose is read
        // only below prikk 0.39, and the refusal starts at 0.45.
        let out = self.run(
            Some(repo),
            RequestCategory::ReadHistory,
            ["log", "--ref", reff, "--limit", limit.as_str()],
        )?;
        parse::history(&out)
    }

    fn block_state(
        &self,
        repo: &Path,
        reff: &str,
        block_id: &str,
        is_tip: bool,
    ) -> Result<StateReport> {
        // RFC 037 decision 1. The gate is here, beside the command it chooses, exactly as
        // `history` and `queue` put theirs — a parser that had to know the version would be two
        // parsers in one function.
        if Prikk::handshake(self)?.version.minor >= crate::TREE_FROM_MINOR {
            // **The block's own id, never `reff`** (§7 trap 1). A ref moves between the moment the
            // user opened a block and this read; the block does not. Asking with `reff` would
            // answer about the tip for every row in the lineage, which is the defect this whole
            // increment exists to remove — and it would do it silently, since the report would
            // parse.
            let out = self.run(
                Some(repo),
                RequestCategory::ReadState,
                ["tree", "--ref", block_id, "--format", "json"],
            )?;
            return parse_json::tree(&out, block_id).map(StateReport::Listed);
        }
        // Below the band prikk can replay only to a tip, so that is the only block with an answer.
        if !is_tip {
            return Ok(StateReport::Unreported);
        }
        let out = self.run(
            Some(repo),
            RequestCategory::ReadState,
            ["checkout", "--patch-plan", "--ref", reff],
        )?;
        parse::state_files(&out).map(StateReport::Listed)
    }

    fn diff(&self, repo: &Path, comparison: &crate::Comparison) -> Result<crate::DiffReport> {
        // RFC 038 decision 1. The gate is here, beside the command it chooses, as every other
        // banded read in this file puts it.
        if Prikk::handshake(self)?.version.minor < crate::DIFF_FROM_MINOR {
            return Ok(crate::DiffReport::Unreported);
        }
        // **The bare form is the bare command.** `diff` with no `--from` and no `--to` is the one
        // way to ask for "the worktree against what `commit` would author against" — the sealed tip
        // plus the queue, a state no point names, so there is nothing to spell instead.
        let args: Vec<&str> = match comparison {
            crate::Comparison::WorktreeAgainstBaseline => vec!["diff", "--format", "json"],
            crate::Comparison::Points { from, to } => {
                vec!["diff", "--from", from, "--to", to, "--format", "json"]
            }
        };
        let out = self.run(Some(repo), RequestCategory::ReadState, args)?;
        parse_json::diff(&out, comparison).map(crate::DiffReport::Listed)
    }

    fn verify(&self, repo: &Path) -> Result<crate::VerifyReport> {
        // RFC 040 decision 1. The gate sits beside the command it chooses, as every other banded
        // read in this file puts it.
        if !self.reads_json()? {
            return Ok(crate::VerifyReport::Unreported);
        }
        let (stdout, stderr, code) =
            self.run_with_status(Some(repo), ["verify", "--format", "json"])?;

        // **The one place a non-zero exit can be success** (RFC 040 F2, measured at 0.51 on a
        // flipped container byte and a torn WAL record: exit 1, `ok: false`, and every stage still
        // reported). The rule is deliberately narrow -- only exit 1, and only when stdout really is
        // a `verify-report-v1`.
        // **The reader takes the version** (RFC 084 decision 7): one array of `verify-report-v1` is
        // required from prikk 0.66 and absent below it, and absence is not the same as *none set
        // aside*.
        let minor = Prikk::handshake(self)?.version.minor;
        match code {
            Some(0) => parse_json::verify(&stdout, minor)
                .and_then(|report| self.with_warning_counts(report))
                .map(|report| crate::VerifyReport::Listed(Box::new(report))),
            Some(1) => match parse_json::verify(&stdout, minor)
                .and_then(|report| self.with_warning_counts(report))
            {
                // A report. stderr only repeats the failing condition, so it is not read.
                Ok(report) => Ok(crate::VerifyReport::Listed(Box::new(report))),
                // **prikk printed a report and stikk could not read it** (review v1 §2). That is
                // stikk's environment error, exactly as it is at exit 0 -- never a refusal. A
                // future prikk could add a stage status this reader rejects, or print an `ok`
                // disagreeing with its own conditions, on a repository that really is damaged;
                // calling that *prikk refused* would be the one mistake this whole method exists
                // to prevent, and it would do it while prikk's condition sat unread in stderr.
                //
                // The question asked is only whether prikk *printed* a report, never whether
                // stikk can read it -- the reader has already answered that, and its error is the
                // one that names the broken rule.
                Err(error) if parse_json::announces_verify_report(&stdout) => Err(error),
                // **Not a report at all, so it is a refusal** -- an absent or locked repository,
                // say -- and it classifies exactly as every other refusal does, in prikk's own
                // words. The parse error is dropped on purpose here: reporting "stikk could not
                // read the report" would bury prikk's actual reason for a reader who needs it.
                Err(_) => Err(classify::classify(
                    &stdout,
                    &stderr,
                    RequestCategory::ReadState,
                )),
            },
            // Exit 2 never reaches here (`run_with_status` turns it into stikk's bug), and any
            // other code is as unexpected for `verify` as for anything else.
            _ => Err(classify::classify(
                &stdout,
                &stderr,
                RequestCategory::ReadState,
            )),
        }
    }

    fn refs(&self, repo: &Path) -> Result<crate::BranchList> {
        if self.reads_json()? {
            let out = self.run(
                Some(repo),
                RequestCategory::ReadHistory,
                ["branch", "list", "--all", "--format", "json"],
            )?;
            // The minor goes to the reader because the band, not the field's absence, decides
            // whether prikk can name an unpublished current branch (RFC 037 decision 3).
            return parse_json::refs(&out, Prikk::handshake(self)?.version.minor);
        }
        let out = self.run(
            Some(repo),
            RequestCategory::ReadHistory,
            ["branch", "list", "--all"],
        )?;
        // **The prose band is below 0.39, and the field arrived at 0.47**, so nothing here could
        // report it even if this parser looked: not reported is the only honest answer.
        Ok(crate::BranchList {
            refs: parse::refs(&out)?,
            unpublished_current: crate::UnpublishedBranch::NotReported,
        })
    }

    fn tags(&self, repo: &Path) -> Result<Vec<RefEntry>> {
        if self.reads_json()? {
            let out = self.run(
                Some(repo),
                RequestCategory::ReadHistory,
                ["tag", "list", "--format", "json"],
            )?;
            return parse_json::tags(&out);
        }
        let out = self.run(Some(repo), RequestCategory::ReadHistory, ["tag", "list"])?;
        parse::tags(&out)
    }

    fn worktree_status(&self, repo: &Path, reff: &str) -> Result<WorktreeStatus> {
        // `worktree-status` exits 1 for a *dirty* tree and 0 for a clean one, writing the report to
        // stdout either way (RFC 008 finding 2). Capture without classifying, and parse stdout
        // regardless of exit; only when stdout carries no report is the outcome a real failure.
        //
        // RFC 027 decision 2: JSON at ≥ 0.39, where each entry carries commit's own verdict. The exit
        // handling is the same on both paths, deliberately — the JSON report is written on a dirty
        // exit exactly as the prose one is (measured at 0.41).
        if self.reads_json()? {
            // RFC 034 decision 4: the declaration verdict is read only inside its band, and the reader
            // is told which prikk produced the report — the handshake is cached.
            let prikk_minor = Prikk::handshake(self)?.version.minor;
            let (stdout, stderr, _success) = self.run_capturing(
                Some(repo),
                ["worktree-status", "--ref", reff, "--format", "json"],
            )?;
            // **A document that parses is a report** (RFC 027 B, review C1). When stdout is JSON and the
            // reader rejects it — a rule broken, an unknown schema — that is stikk refusing prikk's
            // report, a version-skew condition (`UD-02`), and it surfaces as the reader's own
            // environment error naming the rule. Sent to `classify` instead, it fell to a `Refusal`
            // that prefers stderr: prikk's `worktree has changes against the baseline` on a dirty tree,
            // the raw report on a clean one — the validation invisible exactly when it fired. Only
            // when stdout carries no JSON document at all is the outcome classified, as before.
            return match parse_json::worktree_status(&stdout, prikk_minor) {
                Ok(status) => Ok(status),
                // **A refusal document says *that* prikk refused, not how stikk words it** (RFC 076
                // decision 2, measured). prikk 0.60 prints a `refusal-v1` on stdout for this command
                // and keeps the same sentence on stderr — where every other reader reads it. Taking
                // the document's `message` here made this one screen say
                // `refusal: precondition not met: …` where `log`, `show` and the rest said
                // `refusal: error: precondition not met: …`: the same refusal, worded two ways,
                // depending on which screen a reader was on. The words come from `classify`, which
                // is where every other command's come from.
                Err(StikkError::Refusal { .. }) if !stderr.trim().is_empty() => {
                    // The absent-ref repair keeps its place at the front: a prikk that prints the
                    // clause **and** a document must not lose the retry (RFC 034 decision 1).
                    if refuses_absent_ref(&stdout, &stderr)
                        && let Some(status) =
                            self.worktree_status_without_ref(repo, reff, prikk_minor)
                    {
                        return Ok(status);
                    }
                    Err(classify::classify(
                        &stdout,
                        &stderr,
                        RequestCategory::WorktreeAnalysis,
                    ))
                }
                Err(rejected) if crate::json::parse(&stdout).is_ok() => Err(rejected),
                Err(_no_report) => {
                    // RFC 034 decision 1: on prikk ≥ 0.45 this is where a ref with no published history
                    // lands, since prikk refuses it outright ([`ABSENT_REF_CLAUSE`]). Retry only on
                    // prikk's own clause, and keep prikk's original refusal unless the retry's report
                    // names the ref that was asked for — an absent ref (a typo) refuses either way.
                    if refuses_absent_ref(&stdout, &stderr)
                        && let Some(status) =
                            self.worktree_status_without_ref(repo, reff, prikk_minor)
                    {
                        return Ok(status);
                    }
                    Err(classify::classify(
                        &stdout,
                        &stderr,
                        RequestCategory::WorktreeAnalysis,
                    ))
                }
            };
        }
        // The prose path needs no RFC 034 repair: stikk reads JSON from prikk 0.39 (`reads_json`), and
        // the refusal it repairs starts at 0.45, so a prose-era prikk never emits it.
        let (stdout, stderr, _success) =
            self.run_capturing(Some(repo), ["worktree-status", "--ref", reff])?;
        // RFC 030: only the version tells "no rename declarations exist" (< 0.38) from a report that
        // lost its `live rename declarations:` section (≥ 0.38) — the handshake is cached.
        let prikk_minor = Prikk::handshake(self)?.version.minor;
        match parse::worktree_status(&stdout, prikk_minor) {
            Ok(status) => Ok(status),
            Err(_shape) => Err(classify::classify(
                &stdout,
                &stderr,
                RequestCategory::WorktreeAnalysis,
            )),
        }
    }

    fn queue(&self, repo: &Path) -> Result<crate::QueueReport> {
        // RFC 028 decision 1: the enumeration at ≥ 0.39, the JSON band stikk already reads and the suite's
        // ceiling exercises. `status-report-v1` exists from 0.35, but 0.35–0.38 is a band nobody runs.
        if self.reads_json()? {
            let out = self.run(
                Some(repo),
                RequestCategory::ReadHistory,
                ["status", "--format", "json"],
            )?;
            // The message rule is version-banded; the handshake is cached.
            let prikk_minor = Prikk::handshake(self)?.version.minor;
            return Ok(crate::QueueReport::Listed(parse_json::queue(
                &out,
                prikk_minor,
            )?));
        }
        // Below 0.39 there is no enumeration to ask for: the same prose `status` read Orientation makes,
        // and nothing else. The list is unreported, never empty.
        let orientation = self.orientation(repo)?;
        Ok(crate::QueueReport::Unreported {
            count: orientation.queued_patches,
            target: orientation.queued_target,
        })
    }

    fn show(&self, repo: &Path, id: &str) -> Result<ShowReport> {
        // RFC 035 decision 1, in `queue`'s pattern: the JSON band stikk already reads, and the one
        // place 0.39 is written down. `show-report-v1` exists from 0.36, but 0.36–0.38 is a band
        // stikk reads no JSON in at all, and the owner ruled it unoccupied.
        if !self.reads_json()? {
            // Nothing is spawned: there is no enumeration to ask for, and the view says in stikk's own
            // voice that it reads a patch's content from 0.39 on (`C-T4d`).
            return Ok(ShowReport::Unreported);
        }
        let out = self.run(
            Some(repo),
            RequestCategory::ReadHistory,
            ["show", id, "--format", "json"],
        )?;
        Ok(ShowReport::Listed(parse_json::show(&out)?))
    }

    fn commit(&self, repo: &Path, reff: &str, message: &str) -> Result<CommitResult> {
        // OPL-04's seam-side half (handoff §7). **It now catches what it was written for.** Until
        // RFC 026 this re-check read environment presence, which cannot change underneath a running
        // process — the comment here said so and apologised for it. Against `key status` the answer is
        // genuinely live: a key rebound, revoked, or a seed file removed between the preview and this
        // call changes it, and prikk is the one computing it. One spawn on a human-confirmed action is
        // the price of the check meaning something.
        //
        // `Capability::derive` rather than a bare readiness read, so `STIKK_READ_ONLY=1` is honoured
        // here too — the same fold `confirm::capability_gate` applies.
        let readiness = Prikk::readiness(self, repo)?.readiness;
        // **The retirement first, for the reason `confirm::capability_gate` gives**: a retired
        // author key is still a usable one, so the capability fold does not withhold it (RFC 090
        // decision 2). This spawn is the live half: a key retired between the preview and here is
        // caught by the same read that catches a rebinding.
        if readiness.author_retired {
            return Err(StikkError::NotReady {
                detail: "commit is not available: this repository retired the author key"
                    .to_string(),
            });
        }
        if !Capability::derive(readiness).may_author() {
            return Err(StikkError::NotReady {
                detail: "commit needs AUTHOR signing readiness".to_string(),
            });
        }
        // No `--text-edits`: prikk's own source documents it as a no-op kept for compatibility (RFC
        // 014 F1) — offering a control that changes nothing would be a small dishonesty.
        let out = self.run(
            Some(repo),
            RequestCategory::QueueMutation,
            ["commit", "--from-worktree", "--ref", reff, "-m", message],
        )?;
        parse::commit(&out)
    }

    fn change_token(&self, repo: &Path) -> Result<ChangeToken> {
        // RFC 003 decision 3, corrected by review C1: the ref half is `refs()` **and** `tags()`,
        // deduplicated by name — not `refs()` alone. RFC 012 F3 established that `prikk branch list
        // --all`'s tag coverage is unspecified (its ref-pointer index carries no namespace filter, so a
        // tag may or may not appear there depending on prikk's incidental behaviour); composing from
        // `refs()` alone would make this token's own coverage of the tag namespace nondeterministic —
        // worse than deliberately narrow, for the primitive every 0.4.0 mutation preview will be gated
        // on. Deduplicating (the same merge `stikk_core::list_refs` performs) is what makes the token
        // the same regardless of which way prikk's unspecified behaviour goes: a tag counted once via
        // `refs()`'s leak or once via `tags()` composes identically either way.
        //
        // **prikk's current branch is in** (RFC 030 decision 2), from the `status` read this already
        // makes — no new spawn. A terminal `prikk branch switch` at ≥ 0.42 moves no ref, tag or queue, so
        // nothing else here would see it.
        //
        // **The worktree marker stays excluded from the token** (RFC 003): it would cost a
        // `worktree-status` spawn per token, and a view built from `worktree-status` re-reads on refresh.
        // That premise holds for views and not for confirmation, where nothing re-read — so RFC 030 moved
        // the worktree check to **commit's confirmation** (`stikk_core::commit`), one spawn per confirmed
        // commit rather than one per token.
        // **The unpublished current branch is deliberately not in the token** (RFC 037). The one
        // transition it has — a branch becoming published — adds that branch to the ref list in
        // the same report, which already moves the token; and prikk refuses `branch switch` to a
        // branch that does not exist (measured at 0.51.0), so the field cannot change under a
        // session without the list changing too. A second source for a fact already covered would
        // cost a spawn and detect nothing.
        let branches = self.refs(repo)?.refs;
        let tags = self.tags(repo)?;
        let orientation = self.orientation(repo)?;
        let merged = branches
            .iter()
            .filter(|entry| !tags.iter().any(|tag| tag.name == entry.name))
            .chain(tags.iter());
        Ok(ChangeToken::compose(
            merged.map(|entry| (entry.name.as_str(), entry.id.as_str())),
            orientation.queued_patches,
            orientation.queued_target.as_deref(),
            &orientation.current_branch,
        ))
    }

    fn seal(&self, repo: &Path, reff: &str) -> Result<SealResult> {
        // OPL-04's seam-side half, the same fold `commit` applies (RFC 014 handoff §7) — and, since
        // RFC 026, against prikk's own `key status` rather than environment presence. Adoption is
        // exactly the thing that can change out from under a running session: a maintainer key adopted
        // or revoked between orientation and this call now changes the answer, which is what this
        // re-check was written for and could not do until prikk shipped the surface (RFC 016 F3).
        let readiness = Prikk::readiness(self, repo)?.readiness;
        if !Capability::derive(readiness).may_publish() {
            return Err(StikkError::NotReady {
                detail: "seal needs MAINTAINER signing readiness".to_string(),
            });
        }
        // `--allow-no-audit` unconditionally, every time (RFC 016 F1) — there is no configuration for
        // this and no code path that omits it: prikk refuses without it as a usage error (exit 2),
        // which per RFC 014 F6 is a stikk bug, never a user-facing refusal.
        let out = self.run(
            Some(repo),
            RequestCategory::Publication,
            ["seal", "--allow-no-audit", "--ref", reff],
        )?;
        parse::seal(&out)
    }

    fn create_branch(&self, repo: &Path, name: &str, from_ref: &str) -> Result<crate::RefWrite> {
        // **`--from`, always** (RFC 044 §6 trap 1): the user chose this ref, and prikk's default
        // is the current branch, which is a different question.
        self.write_ref(
            repo,
            &["branch", "create", name, "--from", from_ref],
            "create a branch",
        )
    }

    fn create_tag(
        &self,
        repo: &Path,
        name: &str,
        target: &str,
        message: &str,
    ) -> Result<crate::RefWrite> {
        let mut args = vec!["tag", "create", name, "--target", target];
        // **No `-m` at all for an empty or blank message.** This is prikk's rule, not stikk's:
        // `tag create -m "   "` is `error: tag message must not be empty`, exit 2 — a *usage*
        // error, which would reach a reader as stikk's Internal fault framing (measured at
        // 0.52.0; `prikk-cli/src/tag.rs:280`). A tag with no message is prikk's own shape for a
        // tag that carries none, and `trim` is what keeps a blank one from becoming an exit 2.
        if !message.trim().is_empty() {
            args.push("-m");
            args.push(message);
        }
        self.write_ref(repo, &args, "create a tag")
    }

    fn merge_plan(
        &self,
        repo: &Path,
        baseline: Option<&str>,
        left: &str,
        right: &str,
    ) -> Result<crate::MergePlan> {
        let minor = Prikk::handshake(self)?.version.minor;
        if minor < crate::CURRENT_BRANCH_FROM_MINOR {
            return Ok(crate::MergePlan::Unavailable);
        }
        // **A missing baseline below the band is stikk's defect, and prikk is not spawned**
        // (RFC 086 decision 2). 0.67 answers `merge-plan requires --baseline-block` with exit 2,
        // which is a usage error -- the one class stikk never shows a reader, because it means
        // stikk built the wrong argv. Saying so here names the caller's mistake instead.
        if baseline.is_none() && minor < crate::MERGE_FINDS_BASE_FROM_MINOR {
            return Err(StikkError::environment_msg(format!(
                "stikk asked prikk 0.{minor} for a merge plan without a baseline block, and \
                 only prikk 0.{} and later find one themselves. This is a stikk defect, not a \
                 repository fault.",
                crate::MERGE_FINDS_BASE_FROM_MINOR
            )));
        }
        let mut args = vec!["merge-plan"];
        if let Some(id) = baseline {
            args.extend(["--baseline-block", id]);
        }
        args.extend(["--left-ref", left, "--right-ref", right]);
        // **The text is still what the screen shows** (RFC 047 decision 2): prikk's plan, printed
        // and in order. What the document adds at 0.60 is the verdict read from an id instead of
        // a line, and prikk's own sentence for the next step (RFC 076 decision 4). So both are
        // asked for at 0.60 and above, and the text alone below it.
        //
        // **The text run's exit is caught rather than classified** (RFC 086 decision 2), so the
        // one refusal that is an answer -- `merge-base-ambiguous`, which only a plan with no
        // baseline can meet -- can be told from every refusal that is not. `run` would hand the
        // exit to the classifier, which reads prose; the id is in the document, and the document
        // is what decides. Every other refusal still goes through that same classifier, with the
        // text run's own two streams, exactly as it did before this band.
        let (text, text_err, ok) = self.run_capturing(Some(repo), args.clone())?;
        if !ok {
            if minor >= crate::MERGE_PLAN_JSON_FROM_MINOR {
                let mut json_args = args.clone();
                json_args.extend(["--format", "json"]);
                let (document, _, _) = self.run_capturing(Some(repo), json_args)?;
                if let Some((id, message)) = parse_json::refusal_id_and_message(&document)?
                    && id == MERGE_BASE_AMBIGUOUS_REFUSAL
                {
                    return Ok(crate::MergePlan::Ambiguous { message });
                }
            }
            return Err(classify::classify(
                &text,
                &text_err,
                RequestCategory::ReadState,
            ));
        }
        let printed = printed_lines(&text);
        if minor < crate::MERGE_PLAN_JSON_FROM_MINOR {
            return Ok(crate::MergePlan::Read {
                outcome: evidence_outcome(&printed)?,
                status: None,
                action: None,
                action_message: None,
                // **Below the JSON band the baseline is the one stikk passed**, which the check
                // above has proved is `Some`: there is no document to read prikk's own from, and
                // a plan asked for with a baseline was computed from that baseline.
                baseline: baseline.unwrap_or_default().to_string(),
                right_operations: None,
                printed,
            });
        }
        let mut json_args = args;
        json_args.extend(["--format", "json"]);
        let document = self.run(Some(repo), RequestCategory::ReadState, json_args)?;
        let plan = parse_json::merge_plan(&document)?;
        Ok(crate::MergePlan::Read {
            outcome: plan.outcome,
            status: Some(plan.status),
            action: Some(plan.action),
            action_message: Some(plan.action_message),
            baseline: plan.baseline,
            right_operations: Some(plan.right_operations),
            printed,
        })
    }

    fn merge(
        &self,
        repo: &Path,
        baseline: &str,
        into: &str,
        from: &str,
    ) -> Result<crate::MergeResult> {
        // **The band, the MAINTAINER check and the `Publication` spawn are `write_ref`'s, the
        // same code and not a copy of it.** A merge writes a ref, at the same tier, needing the
        // same key; two gates for one requirement is two things that can drift apart, and the
        // one that drifts is always the one with fewer tests. Only the type differs, because a
        // merge is not one of RFC 044's three ref writes to the layer above.
        let printed = self.write_ref(
            repo,
            &[
                "merge",
                // **Exactly as seal passes it** (decision 1). Without it prikk exits 2, a usage
                // error -- stikk's own bug class, never prikk's refusal voice.
                "--allow-no-audit",
                "--baseline-block",
                baseline,
                "--into",
                into,
                "--from",
                from,
            ],
            "merging",
        )?;
        Ok(match printed {
            crate::RefWrite::Done(lines) => crate::MergeResult::Done(lines),
            crate::RefWrite::Unavailable => crate::MergeResult::Unavailable,
        })
    }

    fn bundle_verify(&self, path: &Path) -> Result<crate::BundleVerify> {
        // RFC 050 decision 6. The gate sits beside the command it chooses, as every other banded
        // call in this file puts it.
        if Prikk::handshake(self)?.version.minor < crate::EXCHANGE_FROM_MINOR {
            return Ok(crate::BundleVerify::Unavailable);
        }
        // **No repository** (F1, measured): `bundle verify` reads the file and nothing else, so
        // stikk runs it where the handshake runs -- with no working directory of its own. A
        // bundle sitting in a download folder can be checked from anywhere.
        //
        // **`ReadState`, not `Exchange`**: the category is the classifier's hint for an ambiguous
        // refusal, and this request reads. `Exchange` is for the two that write (Handoff B).
        let out = self.run(
            None,
            RequestCategory::ReadState,
            // **One argument per value.** `path` goes through as a single `OsString`, so a path
            // with a space in it stays one argument and is never re-split by a shell stikk does
            // not use.
            [
                OsStr::new("bundle"),
                OsStr::new("verify"),
                OsStr::new("--input"),
                path.as_os_str(),
            ],
        )?;
        let printed = printed_lines(&out);
        // **prikk's own note, from the document** (RFC 076 decision 5, prikk ≥ 0.60): that this
        // checks structure and internal consistency only, that no signature is verified, and
        // that a verified bundle is not yet a trusted one. A safety claim, in prikk's words,
        // shown wherever stikk shows the verification.
        if Prikk::handshake(self)?.version.minor < crate::BUNDLE_VERIFY_JSON_FROM_MINOR {
            return Ok(crate::BundleVerify::Verified {
                printed,
                note: None,
            });
        }
        let document = self.run(
            None,
            RequestCategory::ReadState,
            [
                OsStr::new("bundle"),
                OsStr::new("verify"),
                OsStr::new("--input"),
                path.as_os_str(),
                OsStr::new("--format"),
                OsStr::new("json"),
            ],
        )?;
        Ok(crate::BundleVerify::Verified {
            printed,
            note: Some(parse_json::bundle_verify_note(&document)?),
        })
    }

    fn bundle_preview(
        &self,
        repo: &Path,
        path: &Path,
        local_ref: Option<&str>,
    ) -> Result<crate::BundlePreview> {
        if Prikk::handshake(self)?.version.minor < crate::EXCHANGE_FROM_MINOR {
            return Ok(crate::BundlePreview::Unavailable);
        }
        let mut args: Vec<OsString> = vec![
            OsString::from("bundle"),
            OsString::from("preview"),
            OsString::from("--input"),
            path.as_os_str().to_os_string(),
        ];
        // **`--ref` is omitted, not passed empty, when the caller has no opinion**: prikk's own
        // default is the local ref of the bundle's own name, and spelling that out here would
        // make stikk responsible for a name prikk derives from the file.
        if let Some(reff) = local_ref {
            args.push(OsString::from("--ref"));
            args.push(OsString::from(reff));
        }
        args.push(OsString::from("--format"));
        args.push(OsString::from("json"));
        let out = self.run(Some(repo), RequestCategory::ReadState, args)?;
        // The two newest fields are version-banded (RFC 063 F6); the handshake is cached.
        let prikk_minor = Prikk::handshake(self)?.version.minor;
        parse_json::bundle_preview(&out, prikk_minor)
            .map(|read| crate::BundlePreview::Read(Box::new(read)))
    }

    fn bundle_import(&self, repo: &Path, path: &Path) -> Result<crate::BundleImport> {
        if Prikk::handshake(self)?.version.minor < crate::EXCHANGE_FROM_MINOR {
            return Ok(crate::BundleImport::Unavailable);
        }
        // **No readiness check, unlike `write_ref`** (RFC 050 decision 2): measured at 0.53, an
        // import succeeds with no key configured at all, and prikk says in its own report that
        // no MAINTAINER key was trusted. A gate here would demand a key for an operation that
        // signs nothing.
        let out = self.run(
            Some(repo),
            RequestCategory::Exchange,
            [
                OsStr::new("bundle"),
                OsStr::new("import"),
                OsStr::new("--input"),
                path.as_os_str(),
            ],
        )?;
        Ok(crate::BundleImport::Done(printed_lines(&out)))
    }

    fn bundle_export(
        &self,
        repo: &Path,
        ref_name: &str,
        output: &Path,
    ) -> Result<crate::BundleExport> {
        if Prikk::handshake(self)?.version.minor < crate::EXCHANGE_FROM_MINOR {
            return Ok(crate::BundleExport::Unavailable);
        }
        let out = self.run(
            Some(repo),
            RequestCategory::Exchange,
            [
                OsStr::new("bundle"),
                OsStr::new("export"),
                OsStr::new("--ref"),
                OsStr::new(ref_name),
                OsStr::new("--output"),
                output.as_os_str(),
                // **And no `--force`** (decision 5, §7 trap 1). prikk refuses an existing file
                // without it; that refusal is the behaviour stikk wants, so the flag that
                // removes it is never built here -- not behind a parameter, not behind a
                // condition. There is nothing for a later caller to switch on.
            ],
        )?;
        Ok(crate::BundleExport::Done(printed_lines(&out)))
    }

    fn file_meta(&self, repo: &Path, block: &str, path: &str) -> Result<crate::FileMetaRead> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::FileMetaRead::Unavailable);
        }
        let out = self.run(
            Some(repo),
            RequestCategory::ReadState,
            [
                OsStr::new("cat"),
                OsStr::new("--path"),
                OsStr::new(path),
                OsStr::new("--ref"),
                OsStr::new(block),
                OsStr::new("--format"),
                OsStr::new("json"),
            ],
        )?;
        parse_json::path_content(&out).map(crate::FileMetaRead::Read)
    }

    fn save_file(
        &self,
        repo: &Path,
        block: &str,
        path: &str,
        output: &Path,
    ) -> Result<crate::FileSaved> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::FileSaved::Unavailable);
        }
        Self::absolute(output, "destination")?;
        // **prikk prints nothing on success** (RFC 053 F1), so there is nothing to read back and
        // nothing to parse. `run` classifies the refusals -- an existing file, a path absent at
        // the block, a missing parent directory -- as prose, which is what `cat` writes.
        self.run(
            Some(repo),
            RequestCategory::Exchange,
            [
                OsStr::new("cat"),
                OsStr::new("--path"),
                OsStr::new(path),
                OsStr::new("--ref"),
                OsStr::new(block),
                OsStr::new("--output"),
                output.as_os_str(),
                // **And no `--force`** (decision 1, §7 trap 3): prikk's refusal of an existing
                // file is the behaviour stikk wants, so the flag that removes it is never built.
            ],
        )?;
        Ok(crate::FileSaved::Done)
    }

    fn rename_path(&self, repo: &Path, from: &str, to: &str) -> Result<crate::Renamed> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::Renamed::Unavailable);
        }
        // **`QueueMutation`, as `commit` is** (RFC 058 decision 2): `mv` declares the rename for
        // the next commit to author, and seals nothing. prikk's lines come back verbatim; what
        // the worktree now holds is read by `worktree_status`, never parsed out of this.
        let out = self.run(
            Some(repo),
            RequestCategory::QueueMutation,
            [OsStr::new("mv"), OsStr::new(from), OsStr::new(to)],
        )?;
        Ok(crate::Renamed::Done(printed_lines(&out)))
    }

    fn extract_plan(&self, repo: &Path, block: &str, dir: &Path) -> Result<crate::Extracted> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::Extracted::Unavailable);
        }
        Self::absolute(dir, "destination")?;
        self.extract_report(
            repo,
            vec![
                OsString::from("extract"),
                OsString::from("--ref"),
                OsString::from(block),
                dir.as_os_str().to_os_string(),
                OsString::from("--plan-only"),
                OsString::from("--format"),
                OsString::from("json"),
            ],
        )
        .map(crate::Extracted::Read)
    }

    fn extract(&self, repo: &Path, block: &str, dir: &Path) -> Result<crate::Extracted> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::Extracted::Unavailable);
        }
        Self::absolute(dir, "destination")?;
        self.extract_report(
            repo,
            vec![
                OsString::from("extract"),
                OsString::from("--ref"),
                OsString::from(block),
                dir.as_os_str().to_os_string(),
                OsString::from("--format"),
                OsString::from("json"),
                // **And none of `--force`, `--allow-full-replay`, `--max-files` or
                // `--max-bytes`** (decision 1, §7 trap 3). Each removes a refusal stikk wants
                // kept, and none is built here -- not behind a parameter, not behind a condition.
            ],
        )
        .map(crate::Extracted::Read)
    }

    fn trusted_keys(&self, repo: &Path) -> Result<crate::TrustedKeys> {
        if Prikk::handshake(self)?.version.minor < crate::FILES_FROM_MINOR {
            return Ok(crate::TrustedKeys::Unavailable);
        }
        // **`list`, and never `check`** (RFC 054 F2): `check` exits 1 for an id that is simply
        // not trusted, which `run` would classify as a refusal. One list answers every id.
        let out = self.run(
            Some(repo),
            RequestCategory::ReadState,
            [
                OsStr::new("trust"),
                OsStr::new("maintainer"),
                OsStr::new("list"),
                OsStr::new("--format"),
                OsStr::new("json"),
            ],
        )?;
        parse_json::trust_list(&out).map(crate::TrustedKeys::Listed)
    }

    fn trust_add(
        &self,
        repo: &Path,
        key_id: &str,
        public_key: &str,
    ) -> Result<crate::TrustWritten> {
        let argv = [
            OsStr::new("trust"),
            OsStr::new("maintainer"),
            OsStr::new("add"),
            OsStr::new("--key-id"),
            OsStr::new(key_id),
            OsStr::new("--public-key"),
            OsStr::new(public_key),
        ];
        // **Below the JSON band, prose, exactly as today** (RFC 063 F7): at 0.55 `--format` is an
        // unknown argument here, so passing it would turn an adopt into a usage error.
        if Prikk::handshake(self)?.version.minor < crate::TRUST_ADD_JSON_FROM_MINOR {
            return self.trust_write(repo, &argv, "adopting a maintainer key");
        }
        // **`FILES_FROM_MINOR`'s guard is not repeated here, and cannot be**: it is 54, below
        // this path's own band of 56, so the return above has already answered every version it
        // would have caught (review v1 §6.7's nit). `trust_write` still applies it, for `remove`
        // and for an `add` below 0.56.
        //
        // Read-only, though, applies at every version, exactly as `trust_write` applies it.
        if !Prikk::readiness(self, repo)?.readiness.may_operate() {
            return Err(StikkError::NotReady {
                detail: "adopting a maintainer key is not available in read-only mode".to_string(),
            });
        }
        let mut args: Vec<&OsStr> = argv.to_vec();
        args.push(OsStr::new("--format"));
        args.push(OsStr::new("json"));
        // **Both streams, and the exit caught here** — like `extract_report` and for the same
        // reason: prikk answers a refusal as a **document on stdout** and exits 1, and the
        // classifier reads prose, which is exactly what that document is not.
        let (stdout, stderr, ok) = self.run_capturing(Some(repo), args)?;
        if !ok {
            if let Some((id, message)) = parse_json::refusal_id_and_message(&stdout)?
                && let Some(conflict) = crate::KeyIdConflict::parse(&id)
            {
                return Ok(crate::TrustWritten::KeyIdConflict { conflict, message });
            }
            // Every other refusal id, and a non-zero exit with no document, keeps today's path.
            return Err(classify::classify(&stdout, &stderr, RequestCategory::Trust));
        }
        Ok(crate::TrustWritten::Adopted(parse_json::trust_added(
            &stdout,
        )?))
    }

    fn trust_remove(&self, repo: &Path, key_id: &str) -> Result<crate::TrustWritten> {
        self.trust_write(
            repo,
            &[
                OsStr::new("trust"),
                OsStr::new("maintainer"),
                OsStr::new("remove"),
                OsStr::new("--key-id"),
                OsStr::new(key_id),
            ],
            "removing a maintainer key",
        )
    }

    fn trust_remove_plan(&self, repo: &Path, key_id: &str) -> Result<crate::RemovalPlan> {
        // **Banded before anything else** (RFC 045 decision 4): below the band nothing is spawned,
        // not even the readiness read.
        if Prikk::handshake(self)?.version.minor < crate::REMOVAL_PLAN_FROM_MINOR {
            return Ok(crate::RemovalPlan::Unavailable);
        }
        // **No readiness gate, because this writes nothing.** `--plan-only` judges and prints; its
        // own last line is *"nothing was written"*. A repository opened read-only can still be
        // asked what a removal would stop, and a reader weighing one is owed the answer.
        //
        // **The category is `Trust` all the same** (CT-03's table): it is a trust request, as `key
        // status` is, and `Trust` mutating there costs this call only its automatic retry -- which
        // a judgement of the whole history should not have anyway.
        let out = self.run(
            Some(repo),
            RequestCategory::Trust,
            [
                OsStr::new("trust"),
                OsStr::new("maintainer"),
                OsStr::new("remove"),
                OsStr::new("--key-id"),
                OsStr::new(key_id),
                OsStr::new("--plan-only"),
            ],
        )?;
        Ok(crate::RemovalPlan::Read(printed_lines(&out)))
    }

    fn switch_branch(&self, repo: &Path, name: &str) -> Result<crate::SwitchResult> {
        // **Banded before anything else** (RFC 045 decision 4): below the band nothing is
        // spawned, not even the readiness read.
        if Prikk::handshake(self)?.version.minor < crate::DIFF_FROM_MINOR {
            return Ok(crate::SwitchResult::Unavailable);
        }
        // **Read-write, and no key** (decision 2). prikk needs none (F1, measured), so stikk asks
        // for none — the requirement is `Materialization`'s, read from the category itself.
        if !Prikk::readiness(self, repo)?.readiness.may_operate() {
            return Err(StikkError::NotReady {
                detail: "switching branch is not available in read-only mode".to_string(),
            });
        }
        // **Both streams.** At exit 0 prikk can name a snapshot fallback on stderr, and that line
        // belongs on the result card beside the counts, not merged into them.
        let (stdout, stderr, ok) = self.run_capturing(Some(repo), ["branch", "switch", name])?;
        if !ok {
            return Err(classify::classify(
                &stdout,
                &stderr,
                RequestCategory::Materialization,
            ));
        }
        Ok(crate::SwitchResult::Done {
            printed: printed_lines(&stdout),
            noted: printed_lines(&stderr),
        })
    }

    fn close_branch(&self, repo: &Path, name: &str) -> Result<crate::RefWrite> {
        self.write_ref(repo, &["branch", "close", name], "close a branch")
    }
}

/// The one line a merge plan is read for (RFC 047 decision 2): `evidence outcome: <word>`.
///
/// **Exactly one, and a word stikk knows.** Missing, repeated, or unknown is an environment
/// error, never a guess (`UD-02`) — this line decides whether stikk offers the merge at all, so
/// reading it wrong would offer one prikk refuses, or hide one it would allow. Every other line
/// of the plan is shown verbatim and parsed by nothing.
///
/// **Repeated is an error, not "take the first".** prikk prints it once today; two would mean
/// the plan's shape has changed under stikk, and picking one of them would be stikk deciding
/// which verdict to believe.
fn evidence_outcome(printed: &[String]) -> Result<crate::MergeOutcome> {
    const LABEL: &str = "evidence outcome:";
    let mut found = printed
        .iter()
        .filter_map(|line| line.trim().strip_prefix(LABEL))
        .map(str::trim);
    let Some(word) = found.next() else {
        return Err(StikkError::environment_msg(
            "prikk's merge plan carries no `evidence outcome:` line; stikk will not guess at the \
             verdict",
        ));
    };
    if found.next().is_some() {
        return Err(StikkError::environment_msg(
            "prikk's merge plan carries more than one `evidence outcome:` line; stikk will not \
             choose which verdict to believe",
        ));
    }
    crate::MergeOutcome::parse(word).ok_or_else(|| {
        StikkError::environment_msg(format!(
            "prikk's merge plan reports an outcome stikk does not know: {}",
            {
                let mut escaped = String::new();
                crate::escape::escape_into(&mut escaped, word);
                escaped
            }
        ))
    })
}

/// Every non-empty line of one of prikk's streams, in order, trailing whitespace trimmed.
///
/// **Blank lines are the shell's, not prikk's**, and a result card should not show them. Nothing
/// else is done to the text: these lines are prikk's own words, kept for a reader and never
/// parsed for state (RFC 044 §6 trap 2; RFC 045 §6 trap 3).
fn printed_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(ToString::to_string)
        .collect()
}

#[cfg(test)]
mod tests;
