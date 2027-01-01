//! **No shipped crate takes the row below a block to be its parent** — the workspace-wide guard
//! behind RFC 091 decision 1's *one question, in one place*.
//!
//! **The fault it exists for.** stikk answered *which block was this one made from?* twice, in two
//! files, the same wrong way: `undo.rs` read `lineage.blocks.get(at + 1)` and `app.rs` read
//! `blocks.get(at + 1)`. Both are right only while `prikk log` lists every block, and prikk's
//! letter 056 shows it need not: in its case 3 the row below Z3 is M, and Z3's parent is Z2
//! (`m56.txt`). Undo then planned the inverse of **three** blocks under a card naming one
//! (RFC 091 F1), and `d` compared three blocks' changes under the words *the previous block* (F2).
//!
//! Both sites are gone, and `stikk_core::made_from` answers the question from prikk's own
//! `parent_block_ids`. Nothing in the workspace stopped a third site appearing — this does.
//!
//! **What it enforces.** Across every `.rs` file under `src/` of the published crates, with
//! comments stripped, **no lineage is indexed by an offset**: no `blocks.get(at + 1)`, no
//! `blocks[at + 1]`, no `lineage.get(i - 1)`. A new site is a test failure naming the file and the
//! expression, not a silent pass. [`ALLOWED`] is the deliberate exception list, each entry with
//! its reason.
//!
//! **Why "a lineage" is the receiver's name.** `at + 1` on its own is ordinary Rust — the config
//! list in `stikk-state` and the rules table in `stikk-gui` both index neighbours legitimately, and
//! a guard that failed on those would be turned off within a week. What makes an offset here a
//! *claim about parentage* is the thing being indexed, and in this workspace a block list is
//! called `blocks` or `lineage` in every one of its forms ([`RECEIVERS`]). The control test below
//! is what keeps that honest: it feeds the scanner the exact expression `undo.rs` used to hold.
//!
//! **Why comments are stripped.** This file, `made_from.rs` and `undo.rs` all *describe* the old
//! read in prose, and so does RFC 091. Prose that explains the rule must not look like a breach of
//! it; code is what is scanned.
//!
//! It lives here for `seed_guard`'s reason: `stikk-real-binary` is `publish = false`, so a test
//! that reads the repository tree can never travel inside a published `.crate`. It is **not**
//! `#[ignore]`d and needs no prikk binary.

use std::path::{Path, PathBuf};

mod support;

/// **The names a block list has in this workspace.** `History::blocks`, `HistoryView::blocks`,
/// `lineage` as a local, and `lineage.blocks`; the field is `blocks` in every type that has one.
const RECEIVERS: &[&str] = &["blocks", "lineage"];

/// Every file that may index a lineage by an offset, with the reason it may.
///
/// **Empty, and that is the claim** (RFC 091 decision 1): after this handoff, nothing in a shipped
/// crate reads a block's parent from the list's order. An entry here is a decision a reviewer
/// makes deliberately, which is why the list is in the test and not in the pattern.
const ALLOWED: &[(&str, &str)] = &[];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("manifest dir has a workspace root two levels up")
        .to_path_buf()
}

/// Whether this path is test-only, and so free to build a lineage by hand.
///
/// **By path, as `seed_guard` does it**: every test module in this project lives in its own
/// `tests.rs` or `tests/` directory, and [`the_scan_reaches_every_crate`] would notice if a
/// crate's whole `src/` disappeared behind this rule. `made_from`'s own tests are covered by it —
/// they are the one place that may still speak of a row below.
fn is_test_path(relative: &str) -> bool {
    relative.ends_with("/tests.rs") || relative.contains("/tests/")
}

/// Rust source with `//` line comments and `/* */` block comments removed.
///
/// The same stripper `seed_guard` uses, and conservative in the one direction that matters: a `//`
/// inside a string literal drops the rest of that line, which can only ever *hide* a later hit.
/// [`the_scan_can_still_see_the_read_it_exists_for`] is the control.
fn strip_comments(source: &str) -> String {
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    let mut in_block = false;
    while let Some(c) = chars.next() {
        if in_block {
            if c == '*' && chars.peek() == Some(&'/') {
                chars.next();
                in_block = false;
            }
            continue;
        }
        match (c, chars.peek()) {
            ('/', Some('/')) => {
                for c in chars.by_ref() {
                    if c == '\n' {
                        out.push('\n');
                        break;
                    }
                }
            }
            ('/', Some('*')) => {
                chars.next();
                in_block = true;
            }
            _ => out.push(c),
        }
    }
    out
}

/// Every place `code` indexes one of [`RECEIVERS`] by an expression holding `+` or `-`, as the
/// text of the expression.
///
/// **The index, not the whole line**: a failure should show what was written, and a line can hold
/// more than one of them.
fn offsets_into_a_lineage(code: &str) -> Vec<String> {
    let bytes = code.as_bytes();
    let mut found = Vec::new();
    for name in RECEIVERS {
        let mut from = 0;
        while let Some(at) = code[from..].find(name).map(|i| i + from) {
            from = at + name.len();
            // **A whole identifier, not a tail of one**: `blocks` matches in `.blocks` and in
            // `blocks`, and must not match inside `unblocks` or `blocks_seen`.
            let before_is_word = at
                .checked_sub(1)
                .and_then(|i| bytes.get(i))
                .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_');
            if before_is_word {
                continue;
            }
            let rest = &code[from..];
            let (open, close) = if let Some(tail) = rest.strip_prefix(".get(") {
                (tail, ')')
            } else if let Some(tail) = rest.strip_prefix('[') {
                (tail, ']')
            } else {
                continue;
            };
            // The balanced index expression. A nested call inside it is ordinary (`get(at + 1)`
            // holds none, but `get(blocks.len() - 1)` does), so the depth is counted.
            let mut depth = 0i32;
            let mut end = None;
            for (i, c) in open.char_indices() {
                match c {
                    '(' | '[' => depth += 1,
                    ')' | ']' if depth == 0 && c == close => {
                        end = Some(i);
                        break;
                    }
                    ')' | ']' => depth -= 1,
                    _ => {}
                }
            }
            let Some(end) = end else { continue };
            let index = &open[..end];
            if index.contains('+') || index.contains('-') {
                found.push(format!(
                    "{name}{}{index}{close}",
                    if close == ')' { ".get(" } else { "[" }
                ));
            }
        }
    }
    found
}

/// Every `.rs` file under the published crates' `src/`, as `(relative path, code)`, test paths
/// excluded.
fn scanned() -> Vec<(String, String)> {
    let root = repo_root();
    let mut out = Vec::new();
    for crate_name in support::published_crates() {
        let src = root.join("crates").join(crate_name).join("src");
        assert!(src.is_dir(), "{} has no src/", src.display());
        walk(&root, &src, &mut out);
    }
    out.sort();
    out
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    for entry in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            walk(root, &path, out);
            continue;
        }
        if path.extension().is_none_or(|ext| ext != "rs") {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .expect("under the root")
            .to_string_lossy()
            .replace('\\', "/");
        if is_test_path(&relative) {
            continue;
        }
        let source =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {relative}: {e}"));
        out.push((relative, strip_comments(&source)));
    }
}

/// **The guard.** No shipped crate reads a block's neighbour out of a lineage.
///
/// **Every offender at once, in one failure.** The fault this exists for lived in *two* files, and
/// a guard that stopped at the first would have hidden the second behind the fix for the first.
#[test]
fn no_shipped_crate_takes_a_lineages_neighbour_for_a_parent() {
    let allowed: Vec<&str> = ALLOWED.iter().map(|(path, _)| *path).collect();
    let files = scanned();
    let mut offenders: Vec<String> = Vec::new();
    let mut found: Vec<&str> = Vec::new();
    for (relative, code) in &files {
        let offsets = offsets_into_a_lineage(code);
        if offsets.is_empty() {
            continue;
        }
        found.push(relative);
        if !allowed.contains(&relative.as_str()) {
            offenders.push(format!("{relative}: {offsets:?}"));
        }
    }
    assert!(
        offenders.is_empty(),
        "these index a lineage by an offset:\n  {}\n\n\
         **Which block a block was made from is `stikk_core::made_from`'s question, and only \
         its** (RFC 091 decision 1). The row below a block in `prikk log` is not its parent: \
         prikk's list can leave blocks out, and when it does, undo put back three blocks under a \
         card that named one (F1) and `d` compared three blocks' changes (F2). Read \
         `parent_block_ids` through `made_from`. If one of these really is not a claim about \
         parentage, add the file to `ALLOWED` **with its reason**, in the review request, so a \
         reviewer decides it.",
        offenders.join("\n  ")
    );
    for (path, reason) in ALLOWED {
        assert!(
            found.contains(path),
            "{path} is allowlisted ({reason}) but no longer indexes a lineage — remove the entry"
        );
    }
}

/// **The scan is looking at something**: every published crate contributes a file. A guard that
/// silently scanned nothing would pass.
#[test]
fn the_scan_reaches_every_crate() {
    let files = scanned();
    assert!(
        files.len() >= 50,
        "only {} files scanned — the walk is not reaching them",
        files.len()
    );
    for crate_name in support::published_crates() {
        let prefix = format!("crates/{crate_name}/src/");
        assert!(
            files.iter().any(|(path, _)| path.starts_with(&prefix)),
            "{crate_name} contributed no scanned file"
        );
    }
    // And the two files the fault lived in are among them, by name: a rule whose own subjects had
    // moved out of the scan would pass for the wrong reason.
    for subject in [
        "crates/stikk-core/src/undo.rs",
        "crates/stikk-app/src/app.rs",
        "crates/stikk-core/src/made_from.rs",
    ] {
        assert!(
            files.iter().any(|(path, _)| path == subject),
            "{subject} is not scanned"
        );
    }
}

/// **The scanner can still see the read this guard exists for** — the control, and the answer to
/// *has this ever failed?*
///
/// The two expressions are the ones the two files held at RFC 091's measurement, verbatim, plus
/// the bracket form and a subtraction. If the stripper or the matcher ever stopped working, the
/// guard above would pass vacuously and this fails instead.
#[test]
fn the_scan_can_still_see_the_read_it_exists_for() {
    for code in [
        "let parent = lineage.blocks.get(at + 1);",
        "blocks.get(at + 1)",
        "let previous = &view.blocks[at + 1];",
        "lineage.get(i - 1)",
        "blocks.get(blocks.len() - 1)",
    ] {
        assert!(
            !offsets_into_a_lineage(code).is_empty(),
            "the scanner no longer sees `{code}`"
        );
    }
}

/// **And it does not fire on ordinary neighbour arithmetic**, which is why it keys on the
/// receiver. These three are in the workspace today and are not claims about parentage: a config
/// list's next entry, a rules table's next record, and a fixture's next row.
#[test]
fn ordinary_index_arithmetic_elsewhere_is_not_a_hit() {
    for code in [
        "Self::EVERY.get(at + 1).copied()",
        "let unread = records[at + 1];",
        "invented_id(rows[at + 1].1)",
        "let blocks = lineage.blocks.len();",
        "blocks.get(at)",
        "unblocks.get(at + 1)",
    ] {
        assert_eq!(
            offsets_into_a_lineage(code),
            Vec::<String>::new(),
            "`{code}` must not be a hit"
        );
    }
}

/// Comments are stripped and code is not: a doc comment describing the old read must not make a
/// file look like a reader of it. **This file is the proof of its own rule** — its module doc
/// quotes `lineage.blocks.get(at + 1)` twice.
#[test]
fn comments_are_stripped_and_code_is_not() {
    let stripped = strip_comments(
        "//! lineage.blocks.get(at + 1) in a module doc\n\
         /// blocks.get(at + 1) in an item doc\n\
         /* blocks[at - 1] in a block */\n\
         let parent = lineage.blocks.get(at + 1); // and a trailing blocks.get(at + 2)\n",
    );
    assert_eq!(
        offsets_into_a_lineage(&stripped).len(),
        1,
        "only the code line is a hit: {stripped}"
    );
}
