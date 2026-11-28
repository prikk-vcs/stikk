//! **Writing one setting back into the user's own configuration file** (RFC 070 Handoff B §3).
//!
//! Nothing in stikk wrote this file before. It is **user-authored** (external design CF-02), and
//! the parser is deliberately forgiving so that a user's comments, their spacing and a key a newer
//! stikk will know all survive an older one (INV-4). A writer that did not keep all three would
//! take that promise back.
//!
//! So this is **not** a serializer. It does not render a [`Config`](super::Config) back to text —
//! that would be exactly the lossy rewrite the parser exists to avoid, and the test
//! `a_rewrite_from_the_parsed_config_loses_the_users_file` shows what it would cost. It changes
//! **one line of the file on disk**, for one key out of a closed set, and keeps every other byte.
//!
//! The rules, each with a test of its own:
//!
//! - **a closed set of keys.** [`Setting`] is the whole vocabulary: a caller cannot ask for an
//!   arbitrary key, so this can never write a key stikk does not own;
//! - **every other line byte for byte** — comments, blank lines, unknown keys, order, spacing, and
//!   the file's own line endings;
//! - **the line's own spelling is kept** as far as the separator: `theme=dark` becomes
//!   `theme=light`, not `theme = light`. What follows the `=` is the new value;
//! - **a missing key is appended**, and a missing file is created holding that one line;
//! - **the file is re-read immediately before writing**, so an edit the user made while the app
//!   was open is not lost;
//! - **the write is atomic**: a temporary file in the same directory, then a rename. A reader
//!   never sees half a file, and a failure leaves the old one whole;
//! - **the path is refused if it is inside a repository** (INV-2, threat model C-E2), like every
//!   other write this crate makes.
//!
//! **The terminal never calls this.** In this increment the desktop app writes `zoom` and nothing
//! else; the theme's chooser comes with the palette, through the same writer.

use std::path::Path;

use stikk_model::{Result, StikkError};

use super::{Theme, Zoom};

/// **The one setting being written** — and the whole set of keys this writer can touch.
///
/// A closed enum rather than a key and a value, so *"it never writes an arbitrary key"* is a fact
/// about the types and not a promise in a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    /// `theme`, the one key both front ends act on.
    Theme(Theme),
    /// `zoom`, the desktop app's own (§2).
    Zoom(Zoom),
}

impl Setting {
    /// The key's name in the file.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Theme(_) => "theme",
            Self::Zoom(_) => "zoom",
        }
    }

    /// The value, spelled exactly as [`Config::parse`](super::Config::parse) reads it back.
    #[must_use]
    pub fn value(self) -> String {
        match self {
            Self::Theme(theme) => match theme {
                Theme::System => "system",
                Theme::Light => "light",
                Theme::Dark => "dark",
                Theme::HighContrast => "high-contrast",
                Theme::Plain => "plain",
            }
            .to_string(),
            Self::Zoom(zoom) => zoom.percent().to_string(),
        }
    }
}

/// **Remember `setting` in the user's configuration file.**
///
/// `repo_root` is the repository the app has open, so the path can be refused if it resolves inside
/// it (INV-2). Pass `None` where there is none.
///
/// # Errors
/// Whatever stopped it: no home directory, a repository-internal path, or the write itself. **The
/// caller's own setting still applies for this session** — this is a convenience store (INV-1), so
/// a failure here is something to tell the user about (rule 9) and never something to undo their
/// choice over.
pub fn remember(setting: Setting, repo_root: Option<&Path>) -> Result<()> {
    let path = crate::paths::config_file()?;
    remember_in(&path, setting, repo_root)
}

/// [`remember`], with the file named — the whole of the logic, so every rule above has a test that
/// needs no home directory and no environment, and so that a front end which read its own
/// configuration path at launch does not have to resolve it again.
///
/// # Errors
/// A repository-internal path (INV-2), or whatever the read, the write or the rename reported.
pub fn remember_in(path: &Path, setting: Setting, repo_root: Option<&Path>) -> Result<()> {
    crate::paths::ensure_outside_repository(path, repo_root)?;
    // **Re-read here, not at launch.** The user may have edited the file while the app was open,
    // and their edit is not ours to drop.
    let existing = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => {
            return Err(StikkError::environment(
                format!("could not read {}", path.display()),
                error,
            ));
        }
    };
    let wanted = with_setting(&existing, setting);
    if wanted == existing {
        // Nothing to write, so nothing is written: a rename that changes no byte is still a
        // rename, and the file's own timestamp is the user's.
        return Ok(());
    }
    write_atomically(path, &wanted)
}

/// **`text` with `setting`'s line changed, appended, or left exactly as it was.**
///
/// Pure, so every rule it keeps is testable without a filesystem.
///
/// **The *last* line that sets the key is the one rewritten**, because that is the one
/// [`Config::parse`](super::Config::parse) obeys: it applies keys in file order, so a later line
/// wins. Rewriting the first would leave a user who had the key twice with a file that said what
/// they chose and an app that did not do it. Earlier lines are left exactly as they are — they are
/// the user's, and deleting a line is not this writer's business.
#[must_use]
pub(crate) fn with_setting(text: &str, setting: Setting) -> String {
    let key = setting.key();
    let value = setting.value();
    let pieces: Vec<&str> = text.split_inclusive('\n').collect();
    let last = pieces
        .iter()
        .rposition(|piece| split_key(piece).is_some_and(|(found, _, _)| found == key));
    let mut out = String::with_capacity(text.len() + key.len() + value.len() + 4);
    for (at, piece) in pieces.iter().enumerate() {
        match split_key(piece) {
            Some((_, prefix, terminator)) if Some(at) == last => {
                out.push_str(prefix);
                out.push_str(&value);
                out.push_str(terminator);
            }
            _ => out.push_str(piece),
        }
    }
    if last.is_some() {
        return out;
    }
    // Appended, with the file's own line ending, and never jammed onto an unterminated last line.
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(ending);
    }
    out.push_str(key);
    out.push_str(" = ");
    out.push_str(&value);
    out.push_str(ending);
    out
}

/// One line split into **the key it sets, everything up to its value, and its line ending** — or
/// `None` for a line that is a comment, is blank, or has no `=` at all.
///
/// The middle piece is everything up to and including the `=` **and the whitespace after it**, so
/// the user's own spacing survives: `  theme   =   dark` keeps its three spaces either side. The
/// key is trimmed exactly as [`Config::parse`](super::Config::parse) trims it, so the two agree
/// about which line sets what.
fn split_key(piece: &str) -> Option<(&str, &str, &str)> {
    let (body, terminator) = match piece.strip_suffix('\n') {
        Some(body) => match body.strip_suffix('\r') {
            Some(body) => (body, "\r\n"),
            None => (body, "\n"),
        },
        None => (piece, ""),
    };
    let trimmed = body.trim_start();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    let at = body.find('=')?;
    let after = body.get(at + 1..)?;
    let spaces = after.len() - after.trim_start().len();
    let split = at + 1 + spaces;
    Some((body.get(..at)?.trim(), body.get(..split)?, terminator))
}

/// **Write `text` where `path` is, atomically**: a temporary file beside it, then a rename.
///
/// Beside it, and not in a temporary directory, because a rename is only atomic within one
/// filesystem. The name carries this process's id so two stikks writing at once cannot share a
/// temporary file.
fn write_atomically(path: &Path, text: &str) -> Result<()> {
    let directory = path.parent().unwrap_or_else(|| Path::new("."));
    let name = path.file_name().map_or_else(
        || "config".to_string(),
        |name| name.to_string_lossy().into(),
    );
    let temporary = directory.join(format!(".{name}.stikk-{}", std::process::id()));
    let failed = |what: &str, error: std::io::Error| {
        StikkError::environment(format!("could not {what} {}", path.display()), error)
    };
    std::fs::create_dir_all(directory)
        .map_err(|error| failed("create the directory for", error))?;
    std::fs::write(&temporary, text).map_err(|error| failed("write", error))?;
    if let Err(error) = std::fs::rename(&temporary, path) {
        // The old file is still whole; the temporary one is not left behind to confuse anybody.
        let _ = std::fs::remove_file(&temporary);
        return Err(failed("replace", error));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
