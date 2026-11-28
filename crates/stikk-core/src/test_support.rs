//! **Starting a stand-in prikk this crate's tests just wrote** (RFC 070 Handoff B §1.2).
//!
//! Two tests here write a small shell script, make it executable, and run it through
//! `stikk_prikk::CliBackend` in the next statement. On a loaded host that shape can fail once with
//! **`ETXTBSY`** — *"text file busy"*: on a Unix, `execve` refuses a file that any process has open
//! for writing, and `cargo test --workspace` has many threads forking at once. A child forked
//! while this process still held the script open for writing inherits that descriptor until it
//! reaches its own `exec`, and a start inside that window is refused.
//!
//! Measured: `changes::tests::prikk_0_38_prose_declarations_analyse_as_paired` failed exactly this
//! way once in CI (RFC 070 Handoff A's request, round 2) and has never failed in isolation or on a
//! second attempt.
//!
//! **It is not `CliBackend`'s to retry.** A real prikk has been on disk for a while by the time
//! anyone runs stikk against it; the race belongs to writing a program and running it in the same
//! breath, which only a test does. So the retry lives here. `stikk-prikk`'s own tests have had the
//! same helper since RFC 012 (`retrying_transient_exec_busy`), for the same reason — one per crate,
//! because neither can reach the other's test module.
//!
//! **It absorbs that one error and nothing else.** Any other failure is returned on the first
//! attempt, so a real defect is never slept through.

use stikk_model::{Result, StikkError};

/// `ETXTBSY`, which is **26 on every Unix stikk runs on** — Linux, macOS and the BSDs all take it
/// from the original V7 table. `std::io::ErrorKind::ExecutableFileBusy` is still unstable, and the
/// message `strerror` gives is the host's language, so the number is the only portable thing to
/// match on.
const ETXTBSY: i32 = 26;

/// How many starts [`started`] will try. Twenty at ten milliseconds apart is `stikk-prikk`'s own
/// bound, kept the same so one answer covers both crates: the window is microseconds wide, so this
/// is two orders of magnitude of headroom, and a start that is still refused after it is a real
/// failure worth reporting.
const STARTS: usize = 20;

/// **Run `start` against a just-written stand-in, retrying only `ETXTBSY`.**
pub(crate) fn started<T>(start: impl FnMut() -> Result<T>) -> Result<T> {
    started_within(STARTS, start)
}

/// [`started`] with the bound named, so a test can reach it without sleeping for the real one.
fn started_within<T>(starts: usize, mut start: impl FnMut() -> Result<T>) -> Result<T> {
    let mut last = starts.saturating_sub(1);
    loop {
        match start() {
            Err(error) if last > 0 && is_text_file_busy(&error) => {
                last -= 1;
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            outcome => return outcome,
        }
    }
}

/// Whether this error is the kernel refusing to start a file something has open for writing.
///
/// The error `CliBackend` returns for a failed launch is an `Environment` one carrying the
/// `std::io::Error` as its source, which is where the number is.
fn is_text_file_busy(error: &StikkError) -> bool {
    std::error::Error::source(error)
        .and_then(|source| source.downcast_ref::<std::io::Error>())
        .and_then(std::io::Error::raw_os_error)
        == Some(ETXTBSY)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::cell::Cell;

    use super::{ETXTBSY, is_text_file_busy, started_within};
    use stikk_model::StikkError;

    /// The error a refused start arrives as: `CliBackend::run`'s own shape, with the `io::Error` as
    /// the source.
    fn busy() -> StikkError {
        StikkError::environment(
            "could not launch prikk (fake-prikk.sh): is it installed and on PATH?",
            std::io::Error::from_raw_os_error(ETXTBSY),
        )
    }

    #[test]
    fn a_start_refused_as_busy_twice_is_retried_and_then_succeeds() {
        let starts = Cell::new(0);
        let outcome = started_within(5, || {
            starts.set(starts.get() + 1);
            if starts.get() <= 2 {
                return Err(busy());
            }
            Ok("the report")
        });
        assert_eq!(outcome.expect("the third start succeeds"), "the report");
        assert_eq!(starts.get(), 3, "it stopped as soon as one succeeded");
    }

    #[test]
    fn a_start_that_is_always_busy_gives_up_at_the_bound_with_the_error() {
        let starts = Cell::new(0);
        let outcome: stikk_model::Result<()> = started_within(3, || {
            starts.set(starts.get() + 1);
            Err(busy())
        });
        let error = outcome.expect_err("it gives up");
        assert_eq!(starts.get(), 3, "the bound is the number of starts");
        assert!(
            is_text_file_busy(&error),
            "the error it gives up with is the one it was retrying: {error}"
        );
        assert_eq!(error.class(), "environment");
    }

    /// **The property that keeps this from masking a defect:** anything else comes back at once.
    #[test]
    fn any_other_failure_is_returned_on_the_first_start() {
        let starts = Cell::new(0);
        let outcome: stikk_model::Result<()> = started_within(20, || {
            starts.set(starts.get() + 1);
            Err(StikkError::environment(
                "could not launch prikk",
                std::io::Error::from_raw_os_error(2),
            ))
        });
        assert!(outcome.is_err());
        assert_eq!(starts.get(), 1, "a real failure is not slept through");
        // And an error with no `io::Error` behind it at all is not one either.
        let starts = Cell::new(0);
        let outcome: stikk_model::Result<()> = started_within(20, || {
            starts.set(starts.get() + 1);
            Err(StikkError::environment_msg("prikk refused"))
        });
        assert!(outcome.is_err());
        assert_eq!(starts.get(), 1);
    }
}
