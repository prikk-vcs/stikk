//! The glossary product asset (design DM-09, FR-111; RFC 007).
//!
//! Two kinds of content ship *with* stikk (a product asset, versioned with the release — never user
//! data, never read from a repository or a network):
//!
//! - **Terminology mapping** — Git → prikk, so Git-shaped expectations are redirected in copy and in
//!   Help (external-design §0). Seeded in full now.
//! - **Code entries** — witness kinds (merge, FR-080), verify finding codes (FR-100), and stable
//!   substrings of a known refusal shape (`.prikkignore`, RFC 009 F5; envelope-schema skew, RFC 012
//!   F-e), keyed by whatever text of prikk's own reliably names the condition. These arrive with the
//!   operations that surface them; a representative sample is seeded now to build and test the lookup
//!   and its degradation.
//!
//! **The degradation is the point** (RR-5/NFR-I03): a code with no entry returns `None`, and the
//! caller shows prikk's message verbatim — the message is never hidden behind a missing gloss.

/// One glossary entry, keyed by a prikk code (a witness kind or a verify finding code).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlossaryEntry {
    /// prikk's own code for the witness/finding.
    pub code: &'static str,
    /// A short human title.
    pub title: &'static str,
    /// The plain-language explanation.
    pub explanation: &'static str,
    /// Related codes worth reading next.
    pub see_also: &'static [&'static str],
}

/// One Git → prikk terminology redirect.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermMapping {
    /// The Git term a user might arrive with.
    pub git: &'static str,
    /// What prikk offers instead (or that it does not exist).
    pub prikk: &'static str,
    /// A one-line note on the difference.
    pub note: &'static str,
}

/// One piece of **stikk's own notation** — a way stikk spells something that is not prikk's word and
/// not a Git word, so the Glossary has to name it (RFC 035 review v2 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notation {
    /// What the notation is called.
    pub title: &'static str,
    /// What it means, in one paragraph.
    pub note: &'static str,
}

/// The Git → prikk terminology mapping (external-design §0), seeded in full.
static TERMS: &[TermMapping] = &[
    TermMapping {
        git: "HEAD",
        prikk: "(none — there is no HEAD)",
        note: "Below prikk 0.42 there is no current-branch pointer; from 0.42, .prikk/current-branch names a default for --ref, \"a default, never an authority\" in prikk's words. stikk focuses a named ref client-side. From prikk 0.42 stikk opens focused on prikk's current branch, and choosing another ref in stikk never moves prikk's.",
    },
    TermMapping {
        git: "checkout / switch branch",
        prikk: "focused ref + checkout plan",
        note: "Switching what you look at is a client-side focus change; materializing files is a plan-first checkout.",
    },
    TermMapping {
        git: "staging area / index",
        prikk: "(none)",
        note: "There is no staging step; a commit captures the whole worktree against the baseline.",
    },
    TermMapping {
        git: "stash",
        prikk: "(none)",
        note: "prikk has no stash; keep work in a separate ref or worktree instead.",
    },
    TermMapping {
        git: "commit --amend",
        prikk: "append a patch",
        note: "History is append-only at block granularity; you add a patch rather than rewriting one.",
    },
    TermMapping {
        git: "revert",
        prikk: "rollback flow",
        note: "Undoing is a rollback that records its own patches — history is never rewritten.",
    },
    TermMapping {
        git: "rebase / force-push",
        prikk: "(none — history is not rewritten)",
        note: "prikk does not rewrite or move published history; there is no force-push.",
    },
    TermMapping {
        git: "merge conflict / resolve",
        prikk: "merge evidence + refusal",
        note: "A non-confluent merge refuses with typed conflict witnesses; there are no conflict markers to resolve.",
    },
    TermMapping {
        git: "tag",
        prikk: "tag (signed pointer)",
        note: "Tags exist, but a received tag is untrusted until an explicit maintainer adoption re-signs it.",
    },
    TermMapping {
        git: "clone / fetch / push",
        prikk: "bundle export / import + sync",
        note: "Exchange is via bundles and a sync assistant; prikk moves no bytes over a network itself.",
    },
    TermMapping {
        git: "blame / log message",
        prikk: "block lineage + message (prikk ≥ 0.32)",
        note: "prikk records lineage and key ids; commit messages persist on prikk ≥ 0.32 (validated, \
               then discarded, below it — `UD-01`). No author name/email or date, ever — a permanent, \
               no-clock design, not a gap.",
    },
];

/// The substring RFC 012 F-e's envelope-schema-skew refusal always contains, regardless of which
/// schema-2 object kind (`Patch`, `Blob`, ...) is involved, which schema number was rejected, or
/// whether prikk wrapped the message inside a `lifecycle replay:` context (as `worktree-status` does).
/// Deliberately not the literal schema numbers or the "accepted: [...]" list — those change the moment
/// prikk ships a new schema, and this string must not.
pub(crate) const SCHEMA_SKEW_CODE: &str = "does not accept envelope schema";

/// The substring a **bundle** offered directly refuses with when it was written by a newer prikk than
/// the one decoding it (RFC 015 F5) — a different, earlier refusal shape than [`SCHEMA_SKEW_CODE`]'s,
/// because a bundle decodes its canonical form before any repository-level schema check ever runs
/// (`bundle verify` "writes nothing, needs no repository"). Deliberately not the literal field-tag
/// number or object-kind name (`PatchPayload`, here; a future schema bump could skew a different kind)
/// — those change with the specific field added, and this string must not.
pub(crate) const BUNDLE_DECODE_SKEW_CODE: &str = "canonical encoding error: unknown";

/// The substring prikk's full-queue precondition always contains (RFC 017 F4) — captured live on the
/// commit path (`node_authoring.rs`'s `"…queued patches, at or above the configured limit…"`) and, by
/// source reading, shared by the rollback-append path's own wording (`active.rs`, "run doctor or seal"
/// instead of "run `prikk seal`"). Both wordings carry prikk's `lock conflict:` class prefix — nothing
/// is locked and no other writer is active, and this is the live defect this increment fixes: shipped
/// stikk was showing `FR-106`'s "another writer is active" gloss directly above prikk's own words
/// telling the user to seal. Deliberately not the queue count or the configured limit, which vary.
pub(crate) const FULL_QUEUE_CODE: &str = "at or above the configured limit";

/// The substring both of prikk's maintainer trust refusals share (RFC 016 §9/v2; RFC 017 F5), captured
/// live at both 0.28.0 and 0.33.0: `"maintainer signer key id … is not trusted by policy"` and
/// `"maintainer signer public key does not match trusted key …"`. Deliberately not either full clause —
/// matching the shorter, shared fragment means one code covers both captured wordings rather than two,
/// and neither wording's own key id is part of the match.
pub(crate) const TRUST_REFUSAL_CODE: &str = "maintainer signer";

/// The substring prikk's repository-path validator always uses when a path contains a backslash
/// (`prikk-object/src/path.rs`, byte-identical at 0.28.0 and 0.38.0 — checked against both tags).
/// **Captured, not transcribed**: it came off the Windows leg of the real-binary suite's first widened
/// matrix run (RFC 022, run `34675099061`), where prikk 0.28 refused a path it had built itself —
/// `error: invalid name: backslashes are not allowed in repository paths`. Deliberately not the
/// `invalid name:` class prefix, which prikk shares with every other name refusal, and deliberately not
/// the offending path, which varies.
pub(crate) const BACKSLASH_PATH_CODE: &str = "backslashes are not allowed in repository paths";

/// prikk's **generic** incomplete-publication refusal (`refs.rs`, read at the 0.58.0 tag; RFC 063
/// F9), matched **with its semicolon**.
///
/// The semicolon is the whole of the distinction: 0.58's stopped-seal refusal opens with the same
/// words and then a **colon**, and the two need opposite glosses — one says *this is not damage,
/// try again*, the other says *Seal finishes it*. Matching the words without the punctuation would
/// give the stopped seal the wrong one.
///
/// prikk asks outright that this not be shown as damage (its letter 031 §4): it can reach a healthy
/// repository while another command is publishing a tag. It still also comes from an interrupted
/// publication (`in_flight.rs`), which is why the gloss sends a reader who keeps meeting it to
/// Verify rather than claiming either cause.
pub(crate) const INCOMPLETE_PUBLICATION_CODE: &str =
    "repository mutation is blocked by incomplete ref publication;";

/// prikk's **stopped-seal** refusal (0.58; RFC 063 F8, measured in `measure063-0.58.txt` §A2).
///
/// The same state the Queue view heads its list for: a seal published its block and was stopped
/// before it emptied the queue. prikk names the block and the way out, and stikk's own Seal **is**
/// that way out — so the gloss says which key, and nothing else.
pub(crate) const STOPPED_SEAL_CODE: &str =
    "a seal stopped after it published, before it cleaned the queue";

/// prikk's in-flight publication refusal (`in_flight.rs`, read at the 0.58.0 tag; RFC 063 F9) — a
/// `Precondition`, not a lock, so it reaches the reader as an ordinary refusal (RFC 017 §3).
///
/// Deliberately not the pid or the ref, which vary.
pub(crate) const ANOTHER_COMMAND_PUBLISHING_CODE: &str = "another command is publishing";

/// Code entries (witness/finding). A representative sample now; the full sets land with FR-080/FR-100.
static CODE_ENTRIES: &[GlossaryEntry] = &[
    GlossaryEntry {
        code: "unverifiable-author-signature",
        title: "Unverifiable author signature",
        explanation: "No key material is recorded for the author, so the signature cannot be checked. \
                      This is NOT a failure — verify still passes — but it must never be shown as a \
                      green/sound state. It means continuity is unknown here, not that the author is \
                      fake.",
        see_also: &["sound-author-signature"],
    },
    GlossaryEntry {
        code: ".prikkignore",
        title: "A malformed .prikkignore file",
        explanation: "prikk excludes matching worktree paths from commit's walk and \
                      worktree-status's untracked scan using this file, but refuses to proceed when a \
                      rule it cannot use — an absolute path, for example — appears in it (RFC 009 F5). \
                      Fix or remove the offending line outside stikk, then retry: stikk itself never \
                      edits a repository file (CON-1).",
        see_also: &[],
    },
    GlossaryEntry {
        code: SCHEMA_SKEW_CODE,
        title: "This repository was written by a newer prikk",
        explanation: "prikk's compatibility guarantee runs one way: a newer prikk can always read what \
                      an older one wrote, but an older prikk reading a newer one's schema is the \
                      direction that is not promised (RFC 012 F-e). Some content here was sealed by a \
                      prikk newer than the one this session is running, and this prikk cannot translate \
                      that schema. stikk cannot change what prikk you run — upgrade the prikk binary \
                      this session uses to one that supports the schema, then retry.",
        see_also: &[BUNDLE_DECODE_SKEW_CODE],
    },
    GlossaryEntry {
        code: BUNDLE_DECODE_SKEW_CODE,
        title: "This bundle was written by a newer prikk",
        explanation: "The same one-way compatibility guarantee as an ordinary repository (a newer \
                      prikk can always read what an older one wrote, never the reverse), but a bundle \
                      hits it earlier: it fails while decoding the bundle's own canonical form, before \
                      any repository is even opened (RFC 015 F5). stikk cannot translate the schema — \
                      upgrade the prikk binary this session uses to one that supports it, then retry.",
        see_also: &[SCHEMA_SKEW_CODE],
    },
    GlossaryEntry {
        code: FULL_QUEUE_CODE,
        title: "The active queue is full",
        explanation: "Nothing is locked and no other writer is involved: the active WAL already holds \
                      as many patches as it is configured to allow, and prikk refuses to add another \
                      one until the queue is sealed (RFC 017 F4). Seal the queue — or, if you control \
                      the threshold, raise `PRIKK_ACTIVE_PATCH_LIMIT` — then retry.",
        see_also: &[],
    },
    GlossaryEntry {
        code: BACKSLASH_PATH_CODE,
        title: "A repository path with a backslash",
        explanation: "prikk stores repository paths with forward slashes on every platform and \
                      refuses any path containing a backslash. There are two ways to see this, and \
                      they need opposite responses. On Windows with prikk 0.28, it is prikk's own \
                      defect and you typed no backslash: its commit-side worktree scan built the path \
                      with the platform separator (`src\\main.rs`) and its own validator then refused \
                      it. prikk fixed that in 0.29.0 — upgrade the prikk binary; nothing about your \
                      repository or your file names is wrong. Only files inside a subdirectory are \
                      affected: a file at the top level of the worktree commits normally. \
                      Anywhere else, a file in the worktree really does have a backslash in its \
                      name; rename it outside stikk (`CON-1`: stikk never edits a repository file), \
                      then retry.",
        see_also: &[],
    },
    GlossaryEntry {
        code: INCOMPLETE_PUBLICATION_CODE,
        title: "A publication that did not finish — or one happening right now",
        explanation: "prikk writes a ref in two steps, and refuses to change the repository while \
                      one of them is outstanding. Two different things produce this sentence, and \
                      prikk asks that neither be read as damage (its letter 031): another prikk \
                      command may be publishing at this moment — a tag, for instance — in which \
                      case trying again once it finishes is all that is needed; or a publication \
                      stopped part-way and left the repository waiting for someone to finish it. \
                      Verify tells the two apart: it names an interrupted publication where \
                      there is one.",
        see_also: &[STOPPED_SEAL_CODE],
    },
    GlossaryEntry {
        code: STOPPED_SEAL_CODE,
        title: "A seal was interrupted after it published",
        explanation: "The seal did its lasting work — the block is in the history already — and was \
                      stopped before it emptied the queue. Nothing is lost and nothing is damaged: \
                      what is left is the tidying up. Seal finishes it, and adds no new block; \
                      the Queue view says the same above the patches it lists (prikk ≥ 0.58).",
        see_also: &[INCOMPLETE_PUBLICATION_CODE],
    },
    GlossaryEntry {
        code: ANOTHER_COMMAND_PUBLISHING_CODE,
        title: "Another prikk command is publishing",
        explanation: "prikk holds a ref's publication against one writer at a time, and names the \
                      process that holds it. Nothing was changed by the command that was refused. \
                      Try again when the other one finishes — this is prikk keeping two writers out \
                      of one ref, not a fault in either.",
        see_also: &[],
    },
    GlossaryEntry {
        code: TRUST_REFUSAL_CODE,
        title: "The maintainer key is not adopted",
        explanation: "Adopting a key means this repository accepts what that key signs — its \
                      seals, and its changes to branches, closing them included (prikk 0.65's \
                      notes, which withdrew prikk's earlier wording as never having been true; \
                      measured here at 0.64 and 0.65). The key named above must be adopted in this \
                      repository's trust policy, which is done outside stikk (`prikk trust maintainer \
                      add`) — stikk never generates, reads, or adopts key material itself (`C-I1e`). \
                      stikk cannot verify adoption afterwards on any supported prikk (RFC 016 F3): the \
                      `[MNT]` badge may still read \"adoption unknown\" once the key genuinely is \
                      trusted, and that is not stikk reporting a failure.",
        see_also: &[],
    },
];

/// stikk's own notation, named here because a reader meets it on screen with nothing else to ask.
///
/// **The example is spelled with escapes, not with literal indentation**, because the Glossary panel
/// wraps prose through `wrap_indented`, which collapses runs of whitespace — an entry that showed four
/// real spaces to explain why four real spaces matter would lose them on the way to the screen.
///
/// **One entry, and it is the quoting Patch detail shows content with.** A marker scheme was the
/// alternative (review v1 §2.1), and it was declined precisely because a marker is a word stikk
/// invents; quoting borrows prikk's own JSON spelling instead. The escapes still have to be named,
/// because `\u202e` on a row is not self-explanatory — and a reader who does not know what it is
/// would be right to wonder whether stikk mangled the file.
static NOTATIONS: &[Notation] = &[
    Notation {
        title: "Quoted content rows (Patch detail)",
        note: "A file's content is shown one quoted row per line — \"\\tlet x = 1;\\n\" — so \
           indentation, a tab against spaces, a double space, trailing whitespace and a missing \
           final newline are all part of what you read, instead of vanishing into the layout. \
           Inside the quotes the spelling is prikk's own JSON: \\n a line ending, \\t a tab, \
           \\\" a quote, \\\\ a backslash, and \\uXXXX any character that does not show as \
           itself — a control character, a zero-width or bidirectional mark, or a space that is not \
           the ordinary one. Visible text stays as itself, é and 日本 and an emoji included. Two \
           lines that differ in any byte never look alike, which is the whole point: a change stikk \
           cannot show you is worse than one it shows awkwardly.",
    },
    Notation {
        title: "Quoted names (paths, refs, key ids)",
        note: "A name stikk cannot show plainly is shown in quotes, with every space written as an \
               escape — \"a\\u0020\\u0020b.txt\" — so that no wrapping can collapse it, trim it or \
               break it in two, and two names that differ in any byte never look alike. A name is \
               quoted when it holds a character that does not show as itself, a quote or a \
               backslash, a leading or trailing space, or two spaces in a row; prikk accepts all of \
               those in a path. Almost every name is shown plainly, which is how you can tell the \
               quoted one apart. Text that is not a name — a message, or something prikk said — is \
               never quoted: it keeps prikk's own wording, with only the invisible characters \
               written as escapes.",
    },
];

/// Look up a code entry (witness kind or verify finding). `None` is the RR-5 degradation: the caller
/// shows prikk's verbatim message and says no gloss exists yet — it never hides the message.
#[must_use]
pub fn lookup(code: &str) -> Option<&'static GlossaryEntry> {
    CODE_ENTRIES.iter().find(|entry| entry.code == code)
}

/// The full Git → prikk terminology mapping, for Help/Terminology.
#[must_use]
pub fn terminology() -> &'static [TermMapping] {
    TERMS
}

/// The code entries stikk currently ships (for the glossary browser's index).
#[must_use]
pub fn code_entries() -> &'static [GlossaryEntry] {
    CODE_ENTRIES
}

/// stikk's own notation, for the Glossary panel.
#[must_use]
pub fn notations() -> &'static [Notation] {
    NOTATIONS
}

/// Which shipped code entries are named in `message`, so a refusal card can link them (FR-111).
/// This only *links* known codes; it never derives an action from the message (C-T2b).
#[must_use]
pub fn codes_in(message: &str) -> Vec<&'static str> {
    CODE_ENTRIES
        .iter()
        .filter(|entry| message.contains(entry.code))
        .map(|entry| entry.code)
        .collect()
}

#[cfg(test)]
mod tests;
