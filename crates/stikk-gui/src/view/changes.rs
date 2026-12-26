//! **The Changes screen** (design VW-04, FR-020; RFC 027), drawn to RFC 069's rules.
//!
//! What the worktree holds against the ref's replay baseline: the headline, the counts, prikk's
//! queued-elsewhere warning where there is one, and then every changed path with the note prikk
//! gave it.
//!
//! **Every fact is the view's** (rule 11). The headline is `RefHistory::changes_headline`'s where
//! the ref has no published history and stikk's own count where it has; the counts are the view's
//! numbers; every path and every note is prikk's.

use iced::Element;
use stikk_core::{
    ChangeEntry, ChangeKind, ChangesView, ComparesHere, Headline, HiddenUntracked, NothingListed,
    QueuedElsewhere, RefHistory, RefusedCount, RenamesClaim, WarningVoice,
};
use stikk_gui_design as design;
use stikk_gui_design::Tokens;

use super::facts::{counts, fact, facts, heading, inside, lines, named, pieces, said};
use crate::words::{Label, Say};
use crate::{Message, Stikk};

/// The screen.
pub fn view<'a>(
    view: &'a ChangesView,
    hide_untracked: bool,
    history: &'a RefHistory,
    stikk: &'a Stikk,
    tokens: &Tokens,
    draws: crate::shell::Draws,
) -> Element<'a, Message> {
    let mut rows = facts(tokens);

    // **The headline is the view's** (RFC 032 A2): a ref with no published history has no baseline
    // to be clean against, and core says so in its own words, with the ref name inside them.
    //
    // **Which of the three is core's decision** (Handoff C §3, A4), and the count is the list's
    // own length — not the sum of the kinds stikk names, so the number always matches the rows
    // below it (RFC 027 §5). No `_` arm.
    rows = rows.push(match view.headline(history, &inside(&view.reff)) {
        Headline::NoPublishedHistory(headline) => design::heading(tokens, headline).into(),
        Headline::Clean => heading(tokens, Say::ChangesClean, &[]),
        Headline::Changes(count) => {
            heading(tokens, Say::ChangesCount, &[("count", &count.to_string())])
        }
    });
    rows = rows.push(fact(tokens, Label::Reff, named(tokens, &view.reff)));

    rows = rows.push(counts(
        tokens,
        &[
            (Say::ChangesTracked, view.tracked),
            (Say::ChangesUnchanged, view.unchanged),
            (Say::ChangesModified, view.modified),
            (Say::ChangesMissing, view.missing),
        ],
    ));
    // **The second row's last two counts are conditional facts, not zeros** (`C-T2c′`): below
    // prikk 0.39 there is no verdict on what a commit would refuse, and `None` is not `Some(0)`.
    let mut second = vec![
        (Say::ChangesUntracked, view.untracked),
        (Say::ChangesUnsupported, view.unsupported),
    ];
    // **Whether prikk reported a verdict is core's claim** (Handoff C §3, A5): `None` is not
    // `Some(0)` (`C-T2c′`). No `_` arm.
    let refused_claim = view.refused_claim();
    match refused_claim {
        RefusedCount::Reported(refused) => second.push((Say::ChangesRefused, refused)),
        RefusedCount::NotReported | RefusedCount::NothingToRefuse => {}
    }
    // **Whether renames are reported here is core's decision** (Handoff C §3, A6), banded on
    // prikk's version. This front end used to guess the band from the data — a declaration or a
    // paired rename present — which said nothing where the terminal said `renames 0`. No `_` arm.
    match view.renames_claim(stikk.prikk_minor()) {
        RenamesClaim::Reported(renames) => second.push((Say::ChangesRenames, renames)),
        RenamesClaim::NotReported => {}
    }
    rows = rows.push(counts(tokens, &second));
    if refused_claim == RefusedCount::NotReported {
        rows = rows.push(design::meta(
            tokens,
            Say::ChangesRefusedUnreported.template(),
        ));
    }
    rows = rows.push(design::line(tokens));

    // **prikk's queued-elsewhere warning** (RFC 009 F4): core's four clauses, each a row of pieces,
    // so the two ref names take the identifier rule and stikk's words around them do not.
    if let Some(elsewhere) = &view.queued_elsewhere {
        let mut clauses = lines(tokens);
        match elsewhere {
            // Below prikk 0.39 it is prikk's own sentence, verbatim (`ER-02`).
            QueuedElsewhere::Note(note) => clauses = clauses.push(said(tokens, note)),
            QueuedElsewhere::Ref(queued) => {
                for clause in stikk_core::queued_elsewhere_clauses(queued, &view.reff) {
                    clauses = clauses.push(pieces(tokens, &clause));
                }
            }
        }
        // **Whose warning this is, in its label** (Handoff C §3, B7): the terminal says so, and
        // this screen labelled prikk's own sentence and stikk's clauses the same word. `ER-02` is
        // about exactly that distinction. The voice is core's, from the same decision the
        // filter's line reads. No `_` arm.
        let label = match stikk_core::warning_voice(elsewhere) {
            WarningVoice::Prikks => Label::PrikkReported,
            WarningVoice::Stikks => Label::StikksWarning,
        };
        rows = rows.push(fact(tokens, label, clauses.into()));
        rows = rows.push(design::line(tokens));
    }

    // Every entry prikk listed, in prikk's order. **The untracked filter is the program's**
    // (`UD-08`): it is told which rows to leave out, and computes nothing about them.
    //
    // **A paired rename's destination is not hidden by it**, because it is half of a rename and not
    // an untracked file of its own.
    let hidden_here = |entry: &ChangeEntry| {
        hide_untracked
            && entry.kind == ChangeKind::Untracked
            && !entry
                .rename
                .as_ref()
                .is_some_and(stikk_core::RenameHalf::is_destination)
    };
    let hidden = view
        .entries
        .iter()
        .filter(|entry| hidden_here(entry))
        .count();
    let listed: Vec<&ChangeEntry> = view
        .entries
        .iter()
        .filter(|entry| !hidden_here(entry))
        .collect();
    // **What an empty screen means is core's decision** (Handoff C §3, B6). This screen said
    // *"Nothing to list here."* whenever the rows came to none — including where the filter had
    // hidden every change on a worktree that does not match the baseline, which reads as *nothing
    // changed*. No `_` arm.
    match view.nothing_listed(listed.len()) {
        Some(NothingListed::TheWorktreeMatchesTheBaseline) => {
            rows = rows.push(design::body(tokens, Say::ChangesWorktreeMatches.template()));
        }
        Some(NothingListed::EveryRowIsHidden) => {
            rows = rows.push(design::body(tokens, Say::ChangesEveryRowHidden.template()));
        }
        Some(NothingListed::NothingWasListed) => {
            rows = rows.push(design::body(tokens, Say::ChangesNothingListed.template()));
        }
        None => {}
    }
    for entry in listed {
        let mut lines = lines(tokens);
        lines = lines.push(design::body(
            tokens,
            Say::ChangesEntry.fill(&[
                ("kind", kind_word(&entry.kind)),
                ("path", &inside(&entry.path)),
            ]),
        ));
        // prikk's own note for the row, where prikk gave one. **`Draws::facts` off is rule 11's
        // failing run** (§4): a fact the view supplies and nothing else carries.
        if draws.facts && !entry.note.is_empty() {
            lines = lines.push(design::meta(tokens, stikk_core::text::inert(&entry.note)));
        }
        rows = rows.push(lines);
    }

    // **What prikk left out of the report, after the changes** (RFC 086 decision 8): core's one
    // builder, which the commit card uses too, so the window says it in both places alike. Empty
    // below prikk 0.70, where the field does not exist.
    let left_out = stikk_core::left_out_by_prikk(&view.skipped);
    if !left_out.is_empty() {
        rows = rows.push(design::line(tokens));
        rows = rows.push(design::body(tokens, Say::RecordsLeftOut.template()));
        for path in &left_out {
            let mut lines = lines(tokens);
            lines = lines.push(design::body(tokens, inside(&path.path)));
            // prikk's own sentence, as this screen draws prikk's other notes.
            if draws.facts && !path.detail.is_empty() {
                lines = lines.push(design::meta(tokens, stikk_core::text::inert(&path.detail)));
            }
            rows = rows.push(lines);
        }
    }

    // **One sentence per declaration** (RFC 032 decisions 1 and 2, RFC 034 §3-§4): what prikk will
    // do with it instead of a rename, or what else a rename it resolves carries. A declaration
    // prikk **refuses** says nothing here — commit is prevented instead, and prikk's own refusal is
    // shown there.
    let notices: Vec<String> = view
        .declared_renames
        .iter()
        .filter_map(|declaration| {
            declaration
                .notice()
                .or_else(|| declaration.content_sentence())
        })
        .collect();
    let content_note = view.content_note();
    if !notices.is_empty() || content_note.is_some() {
        rows = rows.push(design::line(tokens));
    }
    for notice in &notices {
        rows = rows.push(said(tokens, notice));
    }
    // **Withheld while prikk reports a refusal** — core decides, and this only draws.
    if let Some(note) = content_note {
        rows = rows.push(design::body(tokens, note));
    }

    // **The filter is display-only, and a screen that hid rows says so** (`UD-08`, rule 9). Its
    // usual claim — *a commit still captures them* — is replaced while prikk's queued-elsewhere
    // warning is present (RFC 009 decision 3): there that claim can be the opposite of true, since
    // the files may be work already committed for another ref, and pointing at the warning is the
    // only honest thing to say.
    if hidden > 0 {
        // **The claim is core's, and it names which warning** (Handoff C §3, A2). This screen
        // said "the warning above" for both, on a screen that can carry either prikk's own
        // sentence or stikk's clauses. No `_` arm.
        let say = match view.hidden_untracked_claim() {
            HiddenUntracked::ACommitCapturesThem => Say::ChangesHidden,
            HiddenUntracked::ReadTheWarning(WarningVoice::Prikks) => {
                Say::ChangesHiddenAfterPrikksWarning
            }
            HiddenUntracked::ReadTheWarning(WarningVoice::Stikks) => {
                Say::ChangesHiddenAfterTheQueuedWorkWarning
            }
        };
        rows = rows.push(design::line(tokens));
        rows = rows.push(design::body(
            tokens,
            say.fill(&[("count", &hidden.to_string())]),
        ));
    }

    // **Two sentences this screen never said** (Handoff C §3, B4 and B5), both core's and both
    // the terminal's own:
    //
    // - what a commit takes, which a reader who has just hidden rows is owed (`UD-06`);
    // - what Compare compares, or that this prikk cannot — stikk's own voice about its own band.
    //
    // **`body`, not `meta`** (Handoff D §1.4): both are read to understand what a commit will
    // take, which is rule 2's test for the reading size. The count rows above stay `meta`.
    rows = rows.push(design::line(tokens));
    rows = rows.push(design::body(tokens, stikk_core::COMMITS_ARE_WHOLE_WORKTREE));
    rows = rows.push(design::body(
        tokens,
        ComparesHere::of(stikk.prikk_minor()).sentence(),
    ));
    rows.into()
}

/// **prikk's own kind word, verbatim** — and stikk's for the four it models, which are the words
/// the terminal writes.
fn kind_word(kind: &ChangeKind) -> &str {
    match kind {
        ChangeKind::Modified => "modified",
        ChangeKind::Missing => "missing",
        ChangeKind::Untracked => "untracked",
        ChangeKind::Unsupported => "unsupported",
        // A kind this release does not model: prikk's word, as prikk printed it (RFC 027 F0).
        ChangeKind::Other(word) => word,
    }
}
