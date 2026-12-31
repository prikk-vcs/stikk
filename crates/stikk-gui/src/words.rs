//! **Every sentence the desktop app writes of its own, keyed** (RFC 069 rules 11 and 13).
//!
//! **Three text sources, and no fourth** (rule 13): the action catalog
//! (`stikk_core::actions`), the glossary (`stikk_core::glossary`), and this table. A word that is
//! about an action comes from the catalog; a word that explains prikk's vocabulary comes from the
//! glossary; everything else is here.
//!
//! **No sentence is assembled from fragments** (rule 13). Each one is a whole template with named
//! placeholders in `{braces}`, filled by [`Say::fill`], so a second language is a second table and
//! not a hunt through the views. That is also why a view never calls `format!` on anything a user
//! reads — a source check holds it (rule 13's test).
//!
//! **The words are the terminal's** (rule 11). Where the terminal says the same thing, the
//! template is its sentence, character for character, and a test compares the two where the
//! terminal's own words are reachable as a constant.

/// One sentence the desktop app can write.
///
/// Every variant's template is in [`Say::template`], and nothing else in the crate holds a
/// user-facing sentence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Say {
    /// The window's and the header line's name for the app and the repository it has open.
    Header,
    /// A screen's own name, in the header line.
    ScreenName,
    /// prikk's version is inside stikk's validated range.
    PrikkSupported,
    /// prikk is outside the range stikk validated, below the floor.
    PrikkUnsupported,
    /// prikk is newer than the ceiling stikk validated against.
    PrikkUnvalidated,
    /// What can be said about the AUTHOR key (`stikk_core::SigningClaim::Author`).
    SigningAuthor,
    /// What can be said about the MAINTAINER key (`stikk_core::SigningClaim::Maintainer`).
    SigningMaintainer,
    /// No key material this session can use (`stikk_core::SigningWords::NotReady`).
    SigningNotReady,
    /// Present, and this prikk cannot say whether it binds.
    SigningPresentUnverified,
    /// Present, and whether the repository has adopted it is unanswerable here.
    SigningPresentAdoptionUnknown,
    /// stikk cannot see whether there is key material at all — prikk 0.40 exactly.
    SigningCannotTell,
    /// prikk answered, and the key binds.
    SigningReady,
    /// Can sign, and is about to be bound for the first time.
    SigningReadyNotYetBound,
    /// Present, and this repository has not adopted it.
    SigningPresentNotAdopted,
    /// Present, and it does not match this repository's record.
    SigningPresentMismatch,
    /// The repository is read-only for this session.
    SigningReadOnly,
    /// prikk 0.40 cannot report its signing keys, and 0.41 can.
    SigningUnverifiable,
    /// A `PRIKK_*_SEED` variable is set and this prikk ignores it.
    SigningStaleSeed,
    /// **prikk's own word for a signature it does not call sound** (RFC 090 decision 3), under the
    /// label for whose word it is. The word is prikk's, verbatim (`ER-02`); the frame around it is
    /// this front end's.
    ConfirmUnsoundWord,
    /// **This repository retired the author key** (RFC 090 decision 2) -- core's whole sentence,
    /// the way [`Self::Interrupted`] carries core's lead-in: the words are
    /// `stikk_core::author_retired_sentence`'s, and the key id inside them is already drawn under
    /// the identifier rule by [`crate::text::composed`].
    SigningAuthorRetired,
    /// The queue's own target ref, beside its depth.
    QueuedTargeting,
    /// An interrupted checkout or branch switch.
    Interrupted,
    /// An interrupted commit left a torn tail.
    TornTail,
    /// prikk's current branch, named.
    CurrentBranch,
    /// prikk's current branch, named, **and closed** (RFC 084 decision 2).
    CurrentBranchClosed,
    /// `heads/main` has no published history yet.
    Unpublished,
    /// Which preset is drawing, and whether it followed the desktop.
    Drawing,
    /// The preset followed the desktop's own light-or-dark setting.
    DrawingFollows,
    /// **Why the preset is the one it is, where the desktop asked for neither** (RFC 092 decision
    /// 4): the row says what was asked for and never calls it the desktop's setting.
    DrawingFollowsNothingAsked,
    /// The preset followed the desktop, **which also asked for more contrast** (RFC 085 §5.6).
    DrawingFollowsWithContrast,
    /// The preset was chosen in stikk's configuration, and wins.
    DrawingChosen,
    /// The contrast level was chosen in stikk's configuration; the desktop decides the mode.
    DrawingChosenLevel,
    /// A History screen's own heading.
    HistoryHeading,
    /// One block's row in History.
    HistoryRow,
    /// History: **a block is marked**, which the marked row cannot say once it scrolls off
    /// (`stikk_app::App::marked_block`).
    HistoryMarked,
    /// History: this row is the marked block.
    HistoryTheMark,
    /// Trust: **this list cannot be written to** (`stikk_core::TrustWriting::ReadOnly`).
    TrustReadOnly,
    /// History: this block is itself a rollback (`rollback_block`).
    HistoryRollback,
    /// History: this block still needs attestations before it is final.
    HistoryAttestations,
    /// History has no blocks to show.
    HistoryEmpty,
    /// A screen that has been asked for and has not arrived.
    LoadingScreen,
    // ---- the cards (Handoff D §3) ----
    /// A card's list has nothing in it, and the card says which nothing it is.
    CardListEmpty,
    /// An action a card offers that cannot be run here, and prikk's or stikk's reason.
    CardUnavailable,
    /// An action's name and the key that runs it, in a card's list.
    CardEntry,
    /// The palette's filter, before anything is typed.
    PaletteFilter,
    /// The palette's filter, with what was typed in it.
    PaletteTyped,
    /// The palette matched nothing.
    PaletteNoMatch,
    /// The refusal card: what follows is prikk's own text.
    CardWhatYouCanDo,
    /// The refusal card: the glossary codes prikk's message named.
    CardGlossaryCodes,
    /// The ref picker: the branch the repository is on, before its first seal.
    RefPickerUnpublished,
    /// The ref picker: why the first row is there.
    RefPickerNote,
    /// The ref picker reported no ref at all.
    RefPickerEmpty,
    /// The ref picker: nothing is published at all.
    RefPickerNonePublished,
    /// The background-operations card, with nothing in it.
    OperationsEmpty,
    /// One background operation: what it is, and where it got to.
    OperationRow,
    /// A background operation that is still running.
    OperationRunning,
    /// A background operation that finished.
    OperationDone,
    /// A background operation that failed.
    OperationFailed,
    /// The refusals card, with nothing in it.
    RefusalsEmpty,
    /// The loading card: what is being waited for.
    LoadingCard,
    /// Commit is unavailable because prikk would refuse a path.
    WouldRefuseIntro,
    /// One path prikk would refuse: its kind and its name.
    WouldRefusePath,
    /// Commit is unavailable because prikk would refuse a declared rename.
    WouldRefuseDeclarationsIntro,
    /// One declared rename prikk would refuse.
    WouldRefuseDeclaration,
    /// The declarations card: where the reader should look.
    WouldRefuseDeclarationsLook,
    /// The Glossary's one claim, which rests on an invariant and not on a feature set.
    GlossaryClaim,
    /// The Glossary's "Keys" section.
    GlossaryKeys,
    /// A letter means one action, in either case.
    GlossaryLetters,
    /// Every other action is found by name.
    GlossaryByName,
    /// One key's row in the Glossary.
    GlossaryKeyRow,
    /// The Glossary's "Git → prikk" section.
    GlossaryTerms,
    /// One Git → prikk redirect.
    GlossaryTermRow,
    /// The Glossary's section for the codes prikk reports.
    GlossaryCodes,
    /// The Glossary's section for stikk's own notation.
    GlossaryNotation,
    /// One entry on the key line, and in the Glossary's key list.
    KeyLineEntry,
    /// What stands between two entries on the key line.
    KeyLineSeparator,
    /// The way out of a read-only card.
    CardWayOut,
    /// How much of a card is still below the window.
    CardMoreBelow,
    /// The text is as large as the window offers (rule 5's four steps, rule 9's *say so*).
    ZoomLargest,
    /// The text is as small as the window offers.
    ZoomSmallest,
    /// The zoom applies, and could not be written to the configuration file (§3).
    ZoomNotRemembered,
    /// The window could not write the preset the reader chose into the configuration file.
    ThemeNotRemembered,

    // ----- the nine reading screens (§4). Every fact in them is the view's; these are the
    // ----- labels and the two or three sentences that are stikk's own.
    /// Changes: the worktree matches its baseline.
    ChangesClean,
    /// Changes: how many entries are listed. **The count is the view's list**, not a sum.
    ChangesCount,
    /// Changes: one of the counts, each a whole text of its own.
    ///
    /// **Eight templates rather than two rows of `format!`** (rule 13, and C2's own lesson): the
    /// terminal joins its counts into two long strings, and a long string is a string that wraps
    /// where the layout chooses — which is how `unsupported N` came to be clipped at 80 columns
    /// there. Each count is drawn as its own unbreakable text in a wrapping row, so the row can
    /// only break **between** counts and no count is ever half on a line.
    ChangesTracked,
    /// Changes: files unchanged from the baseline.
    ChangesUnchanged,
    /// Changes: tracked files whose bytes differ.
    ChangesModified,
    /// Changes: tracked files absent from the worktree.
    ChangesMissing,
    /// Changes: worktree files not in the baseline.
    ChangesUntracked,
    /// Changes: paths prikk cannot represent.
    ChangesUnsupported,
    /// Changes: entries prikk says a commit would refuse, where prikk reports a verdict.
    ChangesRefused,
    /// Changes: paired rename declarations, where prikk reports them.
    ChangesRenames,
    /// What stands between two facts on one row.
    FactSeparator,
    /// The separator between a row's facts and a note about them.
    NoteSeparator,
    /// Changes: this prikk reports no verdict on what a commit would refuse.
    ChangesRefusedUnreported,
    /// Changes: one entry's kind and path.
    ChangesEntry,
    /// **prikk listed no change and called the worktree clean** — it matches the baseline
    /// (`stikk_core::NothingListed::TheWorktreeMatchesTheBaseline`).
    ChangesWorktreeMatches,
    /// **The filter is hiding every change prikk listed**, so the screen is empty and the worktree
    /// is not (`stikk_core::NothingListed::EveryRowIsHidden`).
    ChangesEveryRowHidden,
    /// **prikk listed nothing and did not call the worktree clean**: stikk says only what it can
    /// (`stikk_core::NothingListed::NothingWasListed`).
    ChangesNothingListed,
    /// Changes: how many untracked rows the display filter is hiding, and that a commit still
    /// captures them (`UD-08`).
    ChangesHidden,
    /// Changes: the same, where **prikk's own warning** says those files may be work already
    /// committed elsewhere — the claim above would be the opposite of true (RFC 009 decision 3).
    ChangesHiddenAfterPrikksWarning,
    /// Changes: the same, where the warning above is **stikk's** queued-work one, written from
    /// the ref prikk reported (`stikk_core::WarningVoice::Stikks`).
    ChangesHiddenAfterTheQueuedWorkWarning,
    /// Queue: one queued patch's id.
    QueuePatch,
    /// **A confirmation's count and what it counts**, as the terminal writes one: the number, a
    /// space, and the word for the kind core answered with — `Say::count_word` chooses which.
    ConfirmCount,
    /// A confirmation's count: patch.
    CountPatch,
    /// A confirmation's count: patches.
    CountPatches,
    /// A commit's list of what it records, with the total (RFC 082 decision 1).
    RecordsChanges,
    /// The same, when there is exactly one.
    RecordsOneChange,
    /// What a commit records for a path it adds.
    RecordNew,
    /// What a commit records for a path whose bytes, mode or both changed.
    RecordChanged,
    /// What a commit records for a path it records as deleted.
    RecordDeleted,
    /// What a commit records for a declared rename it will author as one.
    RecordRenamed,
    /// **The two paths of that one row**, which is one operation prikk records and so one row
    /// here (RFC 082 decision 2).
    RecordRenamedPaths,
    /// **What that rename also does, on the same row** (RFC 082 decision 2; RFC 034 §4's words).
    ///
    /// Three sentences and no fourth: `RenameAlso::Nothing` draws none of them, because prikk's
    /// *unchanged* and prikk's silence are both silence here.
    RecordRenamedAlsoContent,
    /// The same, for the file's mode.
    RecordRenamedAlsoMode,
    /// The same, for both its content and its mode.
    RecordRenamedAlsoContentAndMode,
    /// The label over paths a commit will not record (RFC 082 decision 3).
    RecordsNotRecorded,
    /// The label over paths of a kind stikk has not measured (RFC 082 decision 3).
    RecordsUnmeasured,
    /// The label over paths prikk left out of the report altogether (RFC 086 decision 8). Its
    /// words are `stikk_core::LEFT_OUT_BY_PRIKK`'s, which a test holds it to.
    RecordsLeftOut,
    /// A confirmation's count: written.
    CountWritten,
    /// A confirmation's count: deleted.
    CountDeleted,
    /// **Every prompt's footer** (§1): the key that submits and the key that cancels, in the
    /// terminal's own words.
    PromptEnterOrEsc,
    /// The commit-message prompt's heading; the ref follows it as its own isolated piece.
    PromptCommitTo,
    /// `stikk_core::MessageFate::Stored`, worded: this prikk keeps a commit message.
    PromptMessageStored,
    /// `stikk_core::MessageFate::Discarded`, worded: this prikk does not keep it.
    PromptMessageDiscarded,
    /// The undo-message prompt's heading; the block's short id follows it.
    PromptUndoBlock,
    /// What an undo's message is for.
    PromptUndoMessage,
    /// The tag-message prompt's heading; the tag's name follows it.
    PromptTagName,
    /// And what the tag points at, before the target's own id.
    PromptTagAt,
    /// A tag's message is the one prompt that may be left empty.
    PromptTagMessage,
    /// `stikk_app::RefNameKind::Branch`, worded: the heading, with the source ref after it.
    PromptBranchFrom,
    /// And what naming a branch does, and who judges the name.
    PromptBranchName,
    /// `stikk_app::RefNameKind::Tag`, worded: the heading for a new tag.
    PromptTagKind,
    /// And what naming a tag does.
    PromptTagRefName,
    /// The import prompt's heading.
    PromptOpenBundle,
    /// And what opening one does — and does not — do.
    PromptOpenBundleNotice,
    /// The export prompt's heading; the ref follows it.
    PromptExport,
    /// And where a bundle may be written.
    PromptExportNotice,
    /// `stikk_app::SavePathKind::File`, worded: the heading, with the path after it.
    PromptSaveFile,
    /// And where a saved file may go.
    PromptSaveFileNotice,
    /// `stikk_app::SavePathKind::All`, worded: the heading, with the block after it.
    PromptSaveAll,
    /// And where a saved block's files may go.
    PromptSaveAllNotice,
    /// The adopt prompt's first heading: the key itself.
    PromptPublicKey,
    /// The adopt prompt's second heading: the id for the key just typed.
    PromptKeyId,
    /// Block detail: the block's own heading.
    BlockHeading,
    /// Block detail: the block's own facts, in one row.
    BlockFacts,
    /// Block detail: this block is the ref's tip.
    BlockTip,
    /// Block detail: the files at this block.
    BlockFiles,
    /// Block detail: the same heading, where this block is the ref's tip.
    BlockFilesAtTip,

    /// Block detail: one file at this block — prikk's mode and the path.
    BlockFile,
    /// Block detail: the content bytes prikk summed for the block.
    BlockBytes,
    /// Block detail: the block's patches.
    BlockPatches,
    /// Block detail: the heading over this block's own patch messages
    /// (`stikk_core::BlockMessages::Only`).
    BlockMessages,
    /// Block detail: the rollback patches a block carries.
    BlockRollback,
    /// Block detail: the same, for a block that is itself a rollback.
    BlockRollbackBlock,
    /// Block detail: the block this block's ref state followed, where there is one.
    BlockPreviousRefState,
    /// Block detail: this block is the first on its ref, so there is no previous ref state.
    BlockNoPreviousRefState,
    /// Bundle: **no file** would change (`stikk_core::EffectCount::Nothing`).
    BundleEffectsNone,
    /// Bundle: one file would change, and it is listed.
    BundleEffectsOne,
    /// Bundle: this many files would change, and some of them are listed.
    BundleEffectsMany,

    /// Bundle: one file an import would change, where prikk reported no size.
    BundleEffect,
    /// Bundle: the same, with the bytes it would go from and to.
    BundleEffectBoth,
    /// Bundle: the same, for a file an import would create.
    BundleEffectAfter,
    /// Bundle: the same, for a file an import would remove.
    BundleEffectBefore,
    /// Bundle: stikk does not offer to import this, because prikk says it would refuse it.
    BundleWouldRefuse,
    /// Bundle: where an import would store this bundle's work
    /// (`stikk_core::ImportOffer::WouldLandAs`).
    BundleWouldLandAs,
    /// Bundle: the tip line could not be read, so whether this bundle is older than work already
    /// received is unknown (`stikk_core::ImportOffer::TipUnreadable`).
    BundleTipUnreadable,
    /// Bundle: prikk records no author key material for it.
    BundleNoSealer,
    /// Patch detail: the patch's own heading.
    PatchHeading,
    /// Compare: the two points being compared.
    CompareHeading,
    /// Compare: prikk listed no entry and no unsupported path.
    CompareNoDifferences,
    /// Compare: one line of one hunk, as prikk reported it.
    CompareHunkLine,
    /// Compare: the heading above the paths prikk could not compare.
    CompareUnsupportedHeading,
    /// Compare: one entry's status.
    CompareEntry,
    /// Compare: a path prikk cannot represent.
    CompareUnsupported,
    /// Merge plan: the two branches and the baseline.
    MergeHeading,
    /// Merge plan: prikk's own outcome word.
    MergeOutcome,
    /// Bundle: the file this is about.
    BundleHeading,
    /// Bundle: what prikk verified about it.
    BundleVerified,
    /// Bundle: what an import would bring.
    BundlePreview,
    /// Bundle: who sealed it.
    BundleSealers,
    /// Bundle: who sealed it, and whether this repository trusts them.
    BundleSealer,
    /// Trust: the keys this repository has adopted.
    TrustHeading,
    /// Trust: one adopted key.
    TrustKey,
    /// Trust: this row is the key that would sign here.
    TrustYours,
    /// Verify: prikk's verdict.
    VerifyHeading,
    /// Verify: one condition prikk reported.
    VerifyCondition,
    /// Verify: one stage of prikk's own run.
    VerifyStage,
    /// Verify: a re-run is in flight.
    VerifyRerunning,
    /// Verify: prikk reported no failed condition.
    VerifyNoConditions,
    /// **Received history nothing has verified** (RFC 076 decision 3), headed by its count.
    VerifyReceivedHistory,
    /// **A ref publication still in flight** (RFC 076 decision 3), headed by its count.
    VerifyPublicationsInFlight,
    /// Both of them, with a count each.
    VerifyReceivedAndPublications,
    /// **What prikk set aside** (RFC 084 decision 7), headed by its count: records only closed
    /// branches reach, signed by a key that does not count here. The same sentence
    /// `stikk_core::Checked::set_aside_claim` gives the terminal.
    VerifySetAside,
    /// **What prikk noted about blocks that do not replay** (RFC 089 decision 3), headed by its
    /// count. The same sentence `stikk_core::Checked::not_replayed_claim` gives the terminal.
    VerifyNotReplayed,
    /// **One such block that only received history reaches** -- stikk's own sentence, because prikk
    /// writes none for a note. The same sentence `stikk_core::NotReplayedRow::claim` gives the
    /// terminal.
    VerifyNotReplayedReceived,
    /// **One that nothing reaches at all**, which is what prikk says after `received remove`.
    VerifyNotReplayedNothing,
    /// **One publication-trust finding** (RFC 077 §4, F-A): prikk's code, and prikk's sentence.
    VerifyTrustIssue,
    /// The same, with the object or the key prikk named it about.
    VerifyTrustIssueAbout,
    /// **Temporary files whose writer prikk judges gone** (RFC 077 decision 3), by their count.
    VerifyStaleTemps,
    /// **Temporary files prikk cannot judge the writer of** (RFC 077 decision 3), by their count.
    VerifyUnjudgeableTemps,
    /// Both kinds of temporary file, with a count each.
    VerifyTempsBoth,
    /// prikk's way out of them, named as words -- planned first, and never run by stikk.
    VerifyTempsWayOut,
    /// **How many warnings prikk printed that stikk does not draw** (RFC 078 decision 4), by
    /// prikk's own count, with prikk's command for seeing them.
    VerifyOtherWarnings,
    /// One temporary file prikk cannot judge: its path, and why.
    VerifyTempRow,
    /// Bundle: prikk's connectivity word.
    BundleConnectivity,
    /// Bundle: prikk's conflict word, where prikk gave one.
    BundleConflict,
    /// One labelled row of a security warning.
    WarningRow,
    /// **The same row where the thing has no name of its own**, which is every aside core builds
    /// about a public key: the label, and the value in the block below it. The terminal writes the
    /// name only where there is one, and this is how the window says the same.
    WarningRowUnnamed,
    /// A screen whose answer this prikk does not report, in the view's own words.
    ScreenUnreported,
    /// A read that failed, in prikk's own words.
    ScreenFailed,
    /// A list the view supplied as empty, said rather than drawn as nothing.
    ScreenEmpty,

    // ---- the writing cards (RFC 079 Handoff B) ----
    /// The confirmation's list of what the operation acts on.
    ConfirmTargets,
    /// Which capability confirming consumes.
    ConfirmConsumes,
    /// An operation that signs nothing, which says so rather than leaving the row out.
    ConfirmConsumesNoKey,
    /// The key that will sign, named.
    ConfirmSigningKey,
    /// The key is prikk's own published example key, so the signature is forgeable.
    ConfirmPublishedExample,
    /// Nothing has signed under this id here yet, so this signature is what binds it.
    ConfirmKeyUnbound,
    /// This prikk cannot report which key will sign, so the id is the one stikk will pass.
    ConfirmKeyUnchecked,
    /// The message this write will carry, restated: a tag's (RFC 044 decision 6) or a commit's
    /// (RFC 082 decision 6).
    ConfirmMessage,
    /// The control that leaves a confirmation without confirming.
    ConfirmBack,
    /// The control that confirms.
    ConfirmConfirm,
    /// Why Confirm cannot be pressed yet (rule 10: no meaning by hover alone).
    ConfirmWhyNotYet,
    /// The label above the field on a confirmation that must be typed back.
    ConfirmTypeThis,
    /// The field itself, before anything is typed.
    ConfirmTypedField,
    /// A declined attempt's sentence, shown in the card.
    ConfirmDeclined,
    /// The seal consent's heading, naming the ref.
    ConsentHeading,
    /// Why Confirm cannot be pressed while the consent is unchecked.
    ConsentWhyNotYet,
    /// What a commit recorded.
    ResultCommit,
    /// A commit's own counts.
    ResultCommitCounts,
    /// One change a commit recorded.
    ResultCommitChange,
    /// What a seal sealed.
    ResultSeal,
    /// How many patches the seal carried.
    ResultSealPatches,
    /// The ref's new state after a seal.
    ResultSealRefState,
    /// What a switch did to the worktree.
    ResultSwitch,
    /// prikk's second stream after a switch, which is a different kind of statement.
    ResultSwitchNoted,
    /// What a merge sealed.
    ResultMerge,
    /// What an import stored.
    ResultImport,
    /// What an export wrote.
    ResultExport,
    /// A branch that now exists.
    ResultBranchExists,
    /// A tag that now exists.
    ResultTagExists,
    /// A branch that is now closed.
    ResultBranchClosed,
    /// An undo that stopped with the worktree already changed.
    ResultUndoStopped,
    /// The undo had changed nothing before it stopped.
    ResultUndoChangedNothing,
    /// The paths the undo had changed, listed.
    ResultUndoChanged,
}

impl Say {
    /// **The window's word for a count**, by the kind core answered with and the number itself
    /// (RFC 079 Handoff C §0.5).
    ///
    /// **The number decides the word**, so a seal with one queued patch says *1 patch* and not
    /// *"1 patches"*. Six of the eight kinds are participles that read the same at any number.
    ///
    /// **No catch-all on the kind**: a count core starts handing out is a compile error here
    /// until someone writes its word. Each word is the terminal's own
    /// (`stikk_tui::overlay::count_word`), and rule 11's guard reads them out of that source.
    #[must_use]
    pub fn count_word(kind: stikk_core::CountKind, count: u64) -> Self {
        use stikk_core::CountKind;
        let one = count == 1;
        match kind {
            CountKind::Patches if one => Self::CountPatch,
            CountKind::Patches => Self::CountPatches,
            CountKind::Written => Self::CountWritten,
            CountKind::Deleted => Self::CountDeleted,
        }
    }

    /// **The window's word for one recorded change** (RFC 082 decision 1).
    ///
    /// **No catch-all**: a case added to [`stikk_core::RecordedChange`] is a compile error here
    /// until someone words it. Each word is the terminal's own (`stikk_tui::overlay::record_row`),
    /// and rule 11's guard reads them out of that source.
    #[must_use]
    pub fn record_word(change: &stikk_core::RecordedChange) -> Self {
        use stikk_core::RecordedChange;
        match change {
            RecordedChange::New(_) => Self::RecordNew,
            RecordedChange::Changed(_) => Self::RecordChanged,
            RecordedChange::Deleted(_) => Self::RecordDeleted,
            RecordedChange::Renamed { .. } => Self::RecordRenamed,
        }
    }

    /// **The window's sentence for what a rename also does**, or `None` for silence (RFC 082
    /// decision 2, as the review §2.2 reads it).
    ///
    /// **No `_` arm**, so a case added to [`stikk_core::RenameAlso`] is a compile error here until
    /// someone words it -- the rule every one of these words follows.
    #[must_use]
    pub fn record_rename_also(also: stikk_core::RenameAlso) -> Option<Self> {
        use stikk_core::RenameAlso;
        match also {
            RenameAlso::Nothing => None,
            RenameAlso::Content => Some(Self::RecordRenamedAlsoContent),
            RenameAlso::Mode => Some(Self::RecordRenamedAlsoMode),
            RenameAlso::ContentAndMode => Some(Self::RecordRenamedAlsoContentAndMode),
        }
    }

    /// The sentence, with its placeholders.
    #[must_use]
    pub fn template(self) -> &'static str {
        match self {
            Self::Header => "stikk — {repository}",
            Self::ScreenName => "{screen}",
            Self::PrikkSupported => "supported",
            Self::PrikkUnsupported => "outside stikk's validated range — read-only",
            // The terminal's sentence, character for character (`view/orientation.rs`). The
            // number is never written here: it comes from `stikk_prikk`'s own constant, which is
            // the drift that bit the terminal once already (RFC 015).
            Self::PrikkUnvalidated => {
                "validated through {through} — this prikk is newer; its output shapes have not \
                 been checked against stikk"
            }
            Self::SigningAuthor => "author {words}",
            Self::SigningMaintainer => "maintainer {words}",
            Self::SigningNotReady => "not ready",
            Self::SigningPresentUnverified => "present, unverified",
            Self::SigningPresentAdoptionUnknown => "present, adoption unknown",
            Self::SigningCannotTell => "unknown",
            Self::SigningReady => "ready",
            Self::SigningReadyNotYetBound => "ready, not yet bound",
            Self::SigningPresentNotAdopted => "present, not adopted by this repository",
            Self::SigningPresentMismatch => "present, does not match this repository's record",
            Self::SigningReadOnly => "read-only",
            Self::SigningUnverifiable => {
                "prikk 0.40 moved signing keys to a key directory and does not report them; prikk \
                 0.41 answers this directly"
            }
            Self::SigningStaleSeed => "a PRIKK_*_SEED variable is set; this prikk ignores it",
            Self::ConfirmUnsoundWord => "prikk reported: {word}",
            Self::SigningAuthorRetired => "{sentence}",
            Self::QueuedTargeting => "targeting {ref}",
            Self::Interrupted => "{sentence}",
            Self::TornTail => {
                "{bytes} trailing partial WAL byte(s) — an interrupted commit left a torn tail"
            }
            Self::CurrentBranch => "prikk's current branch",
            // **The word is the catalog's, not this view's literal** (RFC 084 decision 2). The
            // window has no status bar to put it beside the name in, so Orientation's own row is
            // where it says it, and core's sentence goes under the row.
            Self::CurrentBranchClosed => "prikk's current branch, closed",
            Self::Unpublished => "<unpublished>",
            Self::Drawing => "{preset}, {source}",
            Self::DrawingFollows => "following this desktop's own setting",
            Self::DrawingFollowsNothingAsked => {
                "because this desktop hasn't asked for light or dark"
            }
            Self::DrawingFollowsWithContrast => {
                "following this desktop's own setting, which asks for more contrast"
            }
            Self::DrawingChosen => "chosen in stikk's configuration",
            Self::DrawingChosenLevel => {
                "high contrast chosen in stikk's configuration, mode following this desktop"
            }
            Self::HistoryHeading => "History · {ref}",
            Self::HistoryRow => "{id}  #{seq}  {kind}  {patches} patch(es)",
            // **Two facts the terminal's row carries and this one did not** (Handoff C §3, order
            // 5). Each is its own whole statement beside the row, not a fragment of it, as the
            // counts on Changes are.
            // **A mark is set, said where the marked row cannot say it** (Handoff C §3, B10):
            // it scrolls off, and the terminal's title says so for the same reason.
            Self::HistoryMarked => "a block is marked",
            Self::HistoryTheMark => "marked",
            // **Whether the list can be written to** (Handoff C §3, B9).
            Self::TrustReadOnly => "read only",
            Self::HistoryRollback => "a rollback block",
            Self::HistoryAttestations => "needs {count} attestation(s)",
            Self::HistoryEmpty => "No blocks on this ref yet.",
            Self::LoadingScreen => "Loading {screen}…",
            // ---- the cards (Handoff D §3). **The terminal's own words**, which rule 11 asks
            // for: each was read from `stikk-tui`'s renderer beside the card it draws.
            Self::CardListEmpty => "{what}",
            Self::CardUnavailable => "{reason}",
            Self::CardEntry => "{name}  {key}",
            Self::PaletteFilter => "type to filter…",
            Self::PaletteTyped => "{typed}",
            Self::PaletteNoMatch => "no matching action",
            Self::CardWhatYouCanDo => "What you can do:",
            Self::CardGlossaryCodes => "glossary: {codes}",
            Self::RefPickerUnpublished => "{ref} (not published)",
            Self::RefPickerNote => "the first is the branch you are on, before its first seal",
            Self::RefPickerEmpty => "no refs reported",
            Self::RefPickerNonePublished => "no published refs",
            Self::OperationsEmpty => "no background operations this session",
            Self::OperationRow => "{label}  {status}",
            Self::OperationRunning => "running",
            Self::OperationDone => "done",
            Self::OperationFailed => "failed",
            Self::RefusalsEmpty => "no refusals this session",
            Self::LoadingCard => "loading {what}…",
            Self::WouldRefuseIntro => {
                "Commit is unavailable: prikk reports that it would refuse the paths below, and \
                 one refused path refuses the whole commit. Nothing was armed."
            }
            Self::WouldRefusePath => "{kind} {path}",
            Self::WouldRefuseDeclarationsIntro => {
                "Commit is unavailable: prikk reports that it would refuse the declared rename \
                 below, and a refused declaration refuses the whole commit. Nothing was armed."
            }
            Self::WouldRefuseDeclaration => "{old} → {new}",
            Self::WouldRefuseDeclarationsLook => "prikk's refusal above names what to do.",
            // RFC 018 F1: the line this replaced was true when written and false the moment stikk
            // gained a mutation. A user-facing claim may rest on an invariant this project
            // enforces (CON-1); it must never rest on the set of features that happen to exist.
            Self::GlossaryClaim => {
                "Every repository write happens inside prikk itself, never in stikk."
            }
            Self::GlossaryKeys => "Keys",
            Self::GlossaryLetters => "A letter means one action, in either case.",
            Self::GlossaryByName => {
                "Every other action is found by name: press : for the list, or Enter for what can \
                 be done with the selected row."
            }
            Self::GlossaryKeyRow => "{keys} — {action}",
            Self::GlossaryTerms => "Git → prikk",
            Self::GlossaryTermRow => "{git} → {prikk}",
            Self::GlossaryCodes => "Codes prikk reports",
            Self::GlossaryNotation => "stikk's own notation",
            Self::KeyLineEntry => "{key} {action}",
            Self::KeyLineSeparator => "·",
            Self::CardWayOut => "Esc closes this",
            Self::CardMoreBelow => "↓ scrolls — there is more below",
            // **Rule 5 offers four steps and no more**, so the end of the range is a fact to state
            // rather than a key that quietly does nothing (rule 9).
            Self::ZoomLargest => "The text is as large as it goes here.",
            Self::ZoomSmallest => "The text is as small as it goes here.",
            // **The size applies either way** (§3): the file is a convenience, and one that cannot
            // be written is no reason to refuse the size a reader asked for. prikk's and the
            // system's own words come through `{reason}` under the prose rule.
            Self::ZoomNotRemembered => {
                "The text is {percent} % now. stikk could not remember that for next time: \
                 {reason}"
            }
            // **The preset still applies** (Handoff D §2): a store that cannot be written is no
            // reason to refuse a reader the contrast they asked for.
            Self::ThemeNotRemembered => "stikk could not remember that for next time: {error}",

            // ----- the nine reading screens (§4) -----
            Self::ChangesClean => "Clean against the baseline",
            Self::ChangesCount => "{count} change(s) against the baseline",
            Self::ChangesTracked => "tracked {count}",
            Self::ChangesUnchanged => "unchanged {count}",
            Self::ChangesModified => "modified {count}",
            Self::ChangesMissing => "missing {count}",
            Self::ChangesUntracked => "untracked {count}",
            Self::ChangesUnsupported => "unsupported {count}",
            Self::ChangesRefused => "refused {count}",
            Self::ChangesRenames => "renames {count}",
            Self::FactSeparator => "·",
            // **The separator before a note**, so a row that carries one assembles nothing of its
            // own (rule 13). An em dash, as the terminal's rows use.
            Self::NoteSeparator => "\u{2014}",
            Self::ChangesRefusedUnreported => {
                "refused: not reported by this prikk (commit's verdict needs prikk 0.39 or later)"
            }
            Self::ChangesEntry => "{kind}  {path}",
            // **Three claims about an empty screen, not one** (Handoff C §3, B6): one is about
            // the worktree, one about the filter, and one about what prikk listed.
            Self::ChangesWorktreeMatches => "the worktree matches the baseline",
            Self::ChangesEveryRowHidden => {
                "every change prikk listed is hidden by the filter — the worktree does not match \
                 the baseline"
            }
            Self::ChangesNothingListed => "nothing is listed",
            Self::ChangesHidden => {
                "{count} untracked hidden (display only) — a commit still captures them"
            }
            // **Which warning, not *the* warning** (Handoff C §3, A2): this screen can carry
            // prikk's own sentence or stikk's clauses, and a reader told to read "the warning"
            // has to work out which. The terminal said which; now so does this.
            Self::ChangesHiddenAfterPrikksWarning => {
                "{count} untracked hidden (display only) — see prikk's warning above before \
                 assuming these are safe to lose"
            }
            Self::ChangesHiddenAfterTheQueuedWorkWarning => {
                "{count} untracked hidden (display only) — see the queued-work warning above \
                 before assuming these are safe to lose"
            }
            Self::QueuePatch => "{id}",
            Self::ConfirmCount => "{count} {what}",
            Self::CountPatch => "patch",
            Self::CountPatches => "patches",
            Self::RecordsChanges => "Records {count} changes:",
            Self::RecordsOneChange => "Records 1 change:",
            Self::RecordNew => "new",
            Self::RecordChanged => "changed",
            Self::RecordDeleted => "deleted",
            Self::RecordRenamed => "renamed",
            Self::RecordRenamedPaths => "{from} → {to}",
            Self::RecordRenamedAlsoContent => "{moved} — its content changed too",
            Self::RecordRenamedAlsoMode => "{moved} — its mode changed too",
            Self::RecordRenamedAlsoContentAndMode => "{moved} — its content and mode changed too",
            Self::RecordsNotRecorded => "Not recorded:",
            Self::RecordsUnmeasured => "stikk hasn't measured what a commit records for these:",
            Self::RecordsLeftOut => "Left out by prikk:",
            Self::CountWritten => "written",
            Self::CountDeleted => "deleted",
            Self::PromptEnterOrEsc => "Enter to continue · Esc to cancel",
            Self::PromptCommitTo => "Commit to",
            Self::PromptMessageStored => {
                "A message is required — it is stored and will appear in `prikk log`."
            }
            Self::PromptMessageDiscarded => {
                "A message is required — core does not yet persist it (it will not appear in `prikk log`)."
            }
            Self::PromptUndoBlock => "Undo block",
            Self::PromptUndoMessage => {
                "A message is required. The undo is an ordinary commit, and this is what `prikk log` will \
                 show for it."
            }
            Self::PromptTagName => "Tag",
            Self::PromptTagAt => "at",
            Self::PromptTagMessage => {
                "A message is optional. Leave it empty and the tag carries none."
            }
            Self::PromptBranchFrom => "Branch from",
            Self::PromptBranchName => {
                "A name is required. It will start at that ref's tip; nothing in the worktree changes. \
                 stikk adds no naming rules of its own — prikk judges the name, and says so in \
                 its own words."
            }
            Self::PromptTagKind => "Tag",
            Self::PromptTagRefName => {
                "A name is required. The tag will point there and nothing else moves. stikk adds no naming \
                 rules of its own — prikk judges the name, and says so in its own words."
            }
            Self::PromptOpenBundle => "Open a bundle file",
            Self::PromptOpenBundleNotice => {
                "A path is required. stikk asks prikk what the file is and what importing it would change, \
                 and writes nothing. A relative path is taken from the directory stikk was \
                 started in, and the view shows the path it used."
            }
            Self::PromptExport => "Export",
            Self::PromptExportNotice => {
                "A path is required. stikk writes nowhere inside the repository -- the bundle would sit in \
                 your worktree as an untracked file -- and never over a file that is already \
                 there. A relative path is taken from the directory stikk was started in."
            }
            Self::PromptSaveFile => "Save",
            Self::PromptSaveFileNotice => {
                "A path is required. stikk writes nowhere inside the repository -- the copy would sit in \
                 your worktree as untracked files -- and never over a path that is already there. \
                 A relative path is taken from the directory stikk was started in. Nothing in the \
                 repository or your worktree changes."
            }
            Self::PromptSaveAll => "Save every file at",
            Self::PromptSaveAllNotice => {
                "A folder is required, and stikk creates it. It writes nowhere inside the repository, and \
                 never over a path that is already there. A relative path is taken from the \
                 directory stikk was started in. Nothing in the repository or your worktree \
                 changes."
            }
            Self::PromptPublicKey => "The public key of the key to adopt",
            Self::PromptKeyId => "The id this key signs under",
            Self::BlockHeading => "Block {id}",
            Self::BlockFacts => {
                "update {seq} · {kind} · {patches} patch(es) · {parents} parent(s) · \
                 {attestations} attestation(s)"
            }
            Self::BlockTip => "the tip of this ref",
            // **Which block the files are at** (Handoff C §3, A9): one claim, one wording, and
            // the terminal says the same two.
            Self::BlockFiles => "Files at this block",
            Self::BlockFilesAtTip => "Files at the tip of this ref",
            Self::BlockFile => "{mode}  {path}",
            Self::BlockBytes => "{bytes} content byte(s)",
            Self::BlockPatches => "Patches in this block",
            Self::BlockMessages => "Messages in this block",
            Self::BlockRollback => "{count} rollback patch(es)",
            Self::BlockRollbackBlock => "a rollback block · {count} rollback patch(es)",
            Self::BlockPreviousRefState => "{id}",
            Self::BlockNoPreviousRefState => "none — this is the first on its ref",
            // **The terminal's three sentences, which are the plainer wording** (Handoff C §2 and
            // §3, A8): this said "0 file(s) would change" where the terminal said "No files would
            // change." — the same claim, worse words.
            Self::BundleEffectsNone => "No files would change.",
            Self::BundleEffectsOne => "One file would change:",
            Self::BundleEffectsMany => "{count} files would change:",
            Self::BundleEffect => "{kind}  {path}",
            Self::BundleEffectBoth => "{kind}  {path} ({before} → {after} bytes)",
            Self::BundleEffectAfter => "{kind}  {path} ({after} bytes)",
            Self::BundleEffectBefore => "{kind}  {path} (was {before} bytes)",
            Self::BundleWouldRefuse => {
                "stikk does not offer to import this: prikk says it would refuse it, below."
            }
            // **The claim without the offer** (Handoff C §3, B3): the terminal names the key that
            // imports, and this app has no import card yet, so it says where the work would land
            // and promises nothing it cannot do.
            Self::BundleWouldLandAs => "An import would store this as {ref}.",
            Self::BundleTipUnreadable => {
                "stikk could not read a tip block from prikk's verification above, so it cannot \
                 tell whether this bundle is older than work you have already received."
            }
            Self::BundleNoSealer => "No author key material is recorded.",
            Self::PatchHeading => "Patch {id}",
            Self::CompareHeading => "Compared",
            Self::CompareNoDifferences => "No differences.",
            Self::CompareHunkLine => "{marker}{content}",
            Self::CompareUnsupportedHeading => {
                "Paths prikk could not compare — a commit would refuse them:"
            }
            Self::CompareEntry => "{status}",
            Self::CompareUnsupported => "{path} — {refusal}",
            Self::MergeHeading => "Merging {from} into {into}",
            Self::MergeOutcome => "prikk says: {outcome}",
            Self::BundleHeading => "Bundle {path}",
            Self::BundleVerified => "Verified",
            Self::BundlePreview => "What an import would bring",
            Self::BundleSealers => "Who sealed it",
            Self::BundleSealer => "{key} — {trust}",
            // **The catalog's own label for the key that opens this screen** (Handoff D §1.2):
            // the terminal's heading is this, and a heading that differs from the key that opens
            // it is a confusion neither front end needs. *Adopted* stays where it is exact — the
            // rows, and the glossary.
            Self::TrustHeading => "Keys this repository trusts",
            Self::TrustKey => "{id}",
            Self::TrustYours => "this is the key that would sign here",
            Self::VerifyHeading => "prikk says: {verdict}",
            Self::VerifyCondition => "{id} — {message}",
            Self::VerifyStage => "{stage}: {status}",
            // **What the reader is looking at** (Handoff C §3, B2): the terminal's title said
            // the verdict was the previous one, and this said only that a run was in flight.
            Self::VerifyRerunning => "Running it again — the verdict below is the previous one.",
            Self::VerifyNoConditions => "prikk reported no failed condition.",
            Self::VerifyReceivedHistory => {
                "{count} object(s) of received history signed by keys this repository has not \
                 adopted — not verified"
            }
            Self::VerifyPublicationsInFlight => "{count} ref publication(s) still in flight",
            Self::VerifyReceivedAndPublications => {
                "{received} object(s) of received history signed by keys this repository has not \
                 adopted — not verified, and {publications} ref publication(s) still in flight"
            }
            // **Set aside, not failed** (RFC 084 decision 7): from prikk 0.66 a record only closed
            // branches reach, signed by a key that does not count here, is reported beside a
            // verdict prikk did not fail. The verdict above it stays prikk's.
            Self::VerifySetAside => {
                "{count} record(s) only closed branches reach, signed by a key that does not count \
                 here — set aside, still readable"
            }
            // **Noted, not failed** (RFC 089 decision 3): from prikk 0.71 a block nothing local
            // reaches is noted beside a verdict prikk passed, where 0.70 failed over the same
            // delivery. **prikk writes no sentence for a note**, so the two rows below are stikk's
            // own words -- which is why prikk's reason is drawn under prikk's label and these never
            // are. `the_windows_words_for_a_note_are_cores_own_words` holds all three to core's.
            Self::VerifyNotReplayed => {
                "{count} block(s) that don't replay, which nothing local reaches. prikk notes \
                 them and doesn't count them against the verdict."
            }
            Self::VerifyNotReplayedReceived => {
                "Block {id} doesn't replay. Only received history reaches it."
            }
            Self::VerifyNotReplayedNothing => "Block {id} doesn't replay. Nothing reaches it.",
            // **What prikk found wrong with publication trust** (RFC 077 §4, F-A): prikk's
            // condition says only *"repository has publication-trust issues"*, so the finding
            // itself -- a damaged chain, a block signed after its signer was retired -- reaches
            // the reader only here, in prikk's own sentence.
            Self::VerifyTrustIssue => "{code}  {message}",
            Self::VerifyTrustIssueAbout => "{code}  {message} ({label} {value})",
            // **The debris prikk warns about beside a sound verdict** (RFC 077 decision 3).
            // *"nothing is lost"* is said because it is the reader's first question: each
            // temporary is a copy written beside a destination that holds the real bytes.
            Self::VerifyStaleTemps => {
                "{count} temporary file(s) left by a writer that is gone — nothing is lost"
            }
            Self::VerifyUnjudgeableTemps => {
                "{count} temporary file(s) whose writer cannot be judged — nothing is lost"
            }
            Self::VerifyTempsBoth => {
                "{stale} temporary file(s) left by a writer that is gone, and {cannot} whose \
                 writer cannot be judged — nothing is lost"
            }
            // **prikk's own command, as words.** stikk runs nothing here: removing files inside
            // `.prikk/` is not stikk's to do.
            Self::VerifyTempsWayOut => "prikk removes them: run `{plan}` first, then `{command}`.",
            // **Every other kind of warning prikk counted, as a number** (RFC 078 decision 4).
            // prikk prints a `warning:` line per kind and leaves the verdict sound; stikk draws
            // two kinds (above) and says how many of the rest there are. **No sentence is written
            // for a kind** -- prikk's JSON carries none for most, and inventing one would make
            // stikk the author of prikk's findings and leave the next kind unsaid again.
            Self::VerifyOtherWarnings => {
                "prikk printed {count} other warning(s) that stikk doesn't show. `{command}` \
                 shows them."
            }
            Self::VerifyTempRow => "{path} — {why}",
            Self::BundleConnectivity => "connectivity: {word}",
            Self::BundleConflict => "conflict: {word}",
            Self::WarningRow => "{label}: {value}",
            Self::WarningRowUnnamed => "{label}:",
            Self::ScreenUnreported => "{sentence}",
            Self::ScreenFailed => "prikk reported: {sentence}",
            Self::ScreenEmpty => "Nothing to list here.",

            // ---- the writing cards (RFC 079 Handoff B). **The terminal's own words**, read from
            // `stikk-tui`'s renderer beside each card (rule 11).
            Self::ConfirmTargets => "Targets:",
            Self::ConfirmConsumes => "Consumes: {capability}",
            Self::ConfirmConsumesNoKey => "Consumes: no signing key",
            Self::ConfirmSigningKey => "Signing key id",
            // The terminal's own sentence, character for character (`overlay.rs`'s
            // `render_confirmation`, under `signing_key_is_published_example`). It is a literal
            // there rather than a constant, so this copy is the one thing rule 11's test cannot
            // compare against the terminal; the report says so.
            Self::ConfirmPublishedExample => {
                "This key is published in prikk's own documentation as an example. It is \
                 public, so anyone can forge this signature — generate your own key before \
                 signing anything you intend to be trusted."
            }
            // The terminal's own two sentences, character for character (`overlay.rs`'s
            // `claim_sentence`). Literals there rather than constants, as the one above is.
            Self::ConfirmKeyUnbound => {
                "Nothing has signed under this id in this repository yet — this signature \
                 binds it."
            }
            Self::ConfirmKeyUnchecked => {
                "This prikk cannot report which key will sign, so stikk is naming the id it \
                 will pass, not one prikk has confirmed."
            }
            Self::ConfirmMessage => "Message:",
            Self::ConfirmBack => "Back",
            Self::ConfirmConfirm => "Confirm",
            // `stikk_core::READ_TO_THE_END_TO_CONFIRM`'s own words, without the terminal's two
            // spaces and its `↓`: in a window the reason sits beside the control it is about, and
            // the arrow named a key that is not how a reader scrolls here. The constant is what
            // the test compares against.
            Self::ConfirmWhyNotYet => "read to the end to confirm",
            Self::ConfirmTypeThis => "Type this to confirm:",
            // The desktop's own affordance: the terminal echoes what was typed on a row of its
            // own, and here the field is that echo, so it needs a word of its own when empty.
            Self::ConfirmTypedField => "type it here…",
            Self::ConfirmDeclined => "{reason}",
            Self::ConsentHeading => "Seal {ref}",
            Self::ConsentWhyNotYet => "acknowledge this before it can be pressed",
            Self::ResultCommit => "recorded worktree patch in active WAL",
            Self::ResultCommitCounts => {
                "operations {operations} · referenced blobs {blobs} · text edits {edits}"
            }
            Self::ResultCommitChange => "{operation} {path}",
            Self::ResultSeal => "sealed active WAL into block",
            Self::ResultSealPatches => "patches {count}",
            Self::ResultSealRefState => "{ref} RefState",
            Self::ResultSwitch => "the worktree is the new branch's files",
            Self::ResultSwitchNoted => "and noted —",
            Self::ResultMerge => "the merge block is sealed",
            Self::ResultImport => "the bundle is stored as a received branch",
            Self::ResultExport => "the bundle is written",
            // **The three sentences a ref write's kind decides** (RFC 079 Handoff A §2.3, and the
            // review's answer: the kind is the program's, and each front end words it). Matched
            // with no `_` arm where they are drawn.
            Self::ResultBranchExists => "the branch exists",
            Self::ResultTagExists => "the tag exists",
            Self::ResultBranchClosed => "the branch is closed",
            Self::ResultUndoStopped => "The undo stopped part-way.",
            Self::ResultUndoChangedNothing => "No file had been changed yet.",
            Self::ResultUndoChanged => "Changed:",
        }
    }

    /// **The sentence, with its placeholders filled.**
    ///
    /// A placeholder with no value is left as it is written, so a missing value shows up as
    /// `{name}` in the record and in the tree rather than as an empty space nobody notices. A
    /// value with no placeholder is ignored for the same reason: the test over [`Say::every`]
    /// catches both before a release.
    #[must_use]
    pub fn fill(self, values: &[(&str, &str)]) -> String {
        let mut text = self.template().to_string();
        for (name, value) in values {
            text = text.replace(&format!("{{{name}}}"), value);
        }
        text
    }

    /// The names this sentence's template asks for.
    #[must_use]
    pub fn placeholders(self) -> Vec<String> {
        let mut names = Vec::new();
        let mut rest = self.template();
        while let Some((_, after)) = rest.split_once('{') {
            match after.split_once('}') {
                Some((name, tail)) => {
                    names.push(name.to_string());
                    rest = tail;
                }
                None => break,
            }
        }
        names
    }

    /// Every sentence, for the tests that hold the table whole.
    #[must_use]
    pub fn every() -> &'static [Self] {
        &[
            Self::Header,
            Self::ScreenName,
            Self::PrikkSupported,
            Self::PrikkUnsupported,
            Self::PrikkUnvalidated,
            Self::SigningAuthor,
            Self::SigningMaintainer,
            Self::SigningNotReady,
            Self::SigningPresentUnverified,
            Self::SigningPresentAdoptionUnknown,
            Self::SigningCannotTell,
            Self::SigningReady,
            Self::SigningReadyNotYetBound,
            Self::SigningPresentNotAdopted,
            Self::SigningPresentMismatch,
            Self::SigningReadOnly,
            Self::SigningUnverifiable,
            Self::SigningStaleSeed,
            Self::SigningAuthorRetired,
            Self::ConfirmUnsoundWord,
            Self::QueuedTargeting,
            Self::Interrupted,
            Self::TornTail,
            Self::CurrentBranch,
            Self::CurrentBranchClosed,
            Self::Unpublished,
            Self::Drawing,
            Self::DrawingFollows,
            Self::DrawingFollowsNothingAsked,
            Self::DrawingFollowsWithContrast,
            Self::DrawingChosen,
            Self::DrawingChosenLevel,
            Self::HistoryHeading,
            Self::HistoryRow,
            Self::HistoryMarked,
            Self::HistoryTheMark,
            Self::TrustReadOnly,
            Self::HistoryRollback,
            Self::HistoryAttestations,
            Self::HistoryEmpty,
            Self::LoadingScreen,
            Self::CardListEmpty,
            Self::CardUnavailable,
            Self::CardEntry,
            Self::PaletteFilter,
            Self::PaletteTyped,
            Self::PaletteNoMatch,
            Self::CardWhatYouCanDo,
            Self::CardGlossaryCodes,
            Self::RefPickerUnpublished,
            Self::RefPickerNote,
            Self::RefPickerEmpty,
            Self::RefPickerNonePublished,
            Self::OperationsEmpty,
            Self::OperationRow,
            Self::OperationRunning,
            Self::OperationDone,
            Self::OperationFailed,
            Self::RefusalsEmpty,
            Self::LoadingCard,
            Self::WouldRefuseIntro,
            Self::WouldRefusePath,
            Self::WouldRefuseDeclarationsIntro,
            Self::WouldRefuseDeclaration,
            Self::WouldRefuseDeclarationsLook,
            Self::GlossaryClaim,
            Self::GlossaryKeys,
            Self::GlossaryLetters,
            Self::GlossaryByName,
            Self::GlossaryKeyRow,
            Self::GlossaryTerms,
            Self::GlossaryTermRow,
            Self::GlossaryCodes,
            Self::GlossaryNotation,
            Self::KeyLineEntry,
            Self::KeyLineSeparator,
            Self::CardWayOut,
            Self::CardMoreBelow,
            Self::ZoomLargest,
            Self::ZoomSmallest,
            Self::ZoomNotRemembered,
            Self::ThemeNotRemembered,
            Self::ChangesClean,
            Self::ChangesCount,
            Self::ChangesTracked,
            Self::ChangesUnchanged,
            Self::ChangesModified,
            Self::ChangesMissing,
            Self::ChangesUntracked,
            Self::ChangesUnsupported,
            Self::ChangesRefused,
            Self::ChangesRenames,
            Self::FactSeparator,
            Self::NoteSeparator,
            Self::ChangesRefusedUnreported,
            Self::ChangesEntry,
            Self::ChangesWorktreeMatches,
            Self::ChangesEveryRowHidden,
            Self::ChangesNothingListed,
            Self::ChangesHidden,
            Self::ChangesHiddenAfterPrikksWarning,
            Self::ChangesHiddenAfterTheQueuedWorkWarning,
            Self::QueuePatch,
            Self::ConfirmCount,
            Self::CountPatch,
            Self::CountPatches,
            Self::RecordsChanges,
            Self::RecordsOneChange,
            Self::RecordNew,
            Self::RecordChanged,
            Self::RecordDeleted,
            Self::RecordRenamed,
            Self::RecordRenamedPaths,
            Self::RecordRenamedAlsoContent,
            Self::RecordRenamedAlsoMode,
            Self::RecordRenamedAlsoContentAndMode,
            Self::RecordsNotRecorded,
            Self::RecordsUnmeasured,
            Self::RecordsLeftOut,
            Self::CountWritten,
            Self::CountDeleted,
            Self::PromptEnterOrEsc,
            Self::PromptCommitTo,
            Self::PromptMessageStored,
            Self::PromptMessageDiscarded,
            Self::PromptUndoBlock,
            Self::PromptUndoMessage,
            Self::PromptTagName,
            Self::PromptTagAt,
            Self::PromptTagMessage,
            Self::PromptBranchFrom,
            Self::PromptBranchName,
            Self::PromptTagKind,
            Self::PromptTagRefName,
            Self::PromptOpenBundle,
            Self::PromptOpenBundleNotice,
            Self::PromptExport,
            Self::PromptExportNotice,
            Self::PromptSaveFile,
            Self::PromptSaveFileNotice,
            Self::PromptSaveAll,
            Self::PromptSaveAllNotice,
            Self::PromptPublicKey,
            Self::PromptKeyId,
            Self::BlockHeading,
            Self::BlockFacts,
            Self::BlockTip,
            Self::BlockFiles,
            Self::BlockFilesAtTip,
            Self::BlockFile,
            Self::BlockBytes,
            Self::BlockPatches,
            Self::BlockMessages,
            Self::BlockRollback,
            Self::BlockRollbackBlock,
            Self::BlockPreviousRefState,
            Self::BlockNoPreviousRefState,
            Self::BundleEffectsNone,
            Self::BundleEffectsOne,
            Self::BundleEffectsMany,
            Self::BundleEffect,
            Self::BundleEffectBoth,
            Self::BundleEffectAfter,
            Self::BundleEffectBefore,
            Self::BundleWouldRefuse,
            Self::BundleWouldLandAs,
            Self::BundleTipUnreadable,
            Self::BundleNoSealer,
            Self::PatchHeading,
            Self::CompareHeading,
            Self::CompareNoDifferences,
            Self::CompareHunkLine,
            Self::CompareUnsupportedHeading,
            Self::CompareEntry,
            Self::CompareUnsupported,
            Self::MergeHeading,
            Self::MergeOutcome,
            Self::BundleHeading,
            Self::BundleVerified,
            Self::BundlePreview,
            Self::BundleSealers,
            Self::BundleSealer,
            Self::TrustHeading,
            Self::TrustKey,
            Self::TrustYours,
            Self::VerifyHeading,
            Self::VerifyCondition,
            Self::VerifyStage,
            Self::VerifyRerunning,
            Self::VerifyNoConditions,
            Self::VerifyReceivedHistory,
            Self::VerifyPublicationsInFlight,
            Self::VerifyReceivedAndPublications,
            Self::VerifySetAside,
            Self::VerifyNotReplayed,
            Self::VerifyNotReplayedReceived,
            Self::VerifyNotReplayedNothing,
            Self::VerifyTrustIssue,
            Self::VerifyTrustIssueAbout,
            Self::VerifyStaleTemps,
            Self::VerifyUnjudgeableTemps,
            Self::VerifyTempsBoth,
            Self::VerifyTempsWayOut,
            Self::VerifyOtherWarnings,
            Self::VerifyTempRow,
            Self::BundleConnectivity,
            Self::BundleConflict,
            Self::WarningRow,
            Self::WarningRowUnnamed,
            Self::ScreenUnreported,
            Self::ScreenFailed,
            Self::ScreenEmpty,
            Self::ConfirmTargets,
            Self::ConfirmConsumes,
            Self::ConfirmConsumesNoKey,
            Self::ConfirmSigningKey,
            Self::ConfirmPublishedExample,
            Self::ConfirmKeyUnbound,
            Self::ConfirmKeyUnchecked,
            Self::ConfirmMessage,
            Self::ConfirmBack,
            Self::ConfirmConfirm,
            Self::ConfirmWhyNotYet,
            Self::ConfirmTypeThis,
            Self::ConfirmTypedField,
            Self::ConfirmDeclined,
            Self::ConsentHeading,
            Self::ConsentWhyNotYet,
            Self::ResultCommit,
            Self::ResultCommitCounts,
            Self::ResultCommitChange,
            Self::ResultSeal,
            Self::ResultSealPatches,
            Self::ResultSealRefState,
            Self::ResultSwitch,
            Self::ResultSwitchNoted,
            Self::ResultMerge,
            Self::ResultImport,
            Self::ResultExport,
            Self::ResultBranchExists,
            Self::ResultTagExists,
            Self::ResultBranchClosed,
            Self::ResultUndoStopped,
            Self::ResultUndoChangedNothing,
            Self::ResultUndoChanged,
        ]
    }
}

/// The label a row in Orientation carries, from one list so no view writes one.
///
/// They are the terminal's own labels (`stikk-tui`'s `view/orientation.rs`), in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Label {
    /// prikk's version and whether stikk validated it.
    Prikk,
    /// The session's derived capability.
    Capability,
    /// Signing readiness, presence only.
    Signing,
    /// How many patches are queued.
    Queued,
    /// An interrupted materialization.
    Interrupted,
    /// A torn tail.
    Warning,
    /// **prikk reported it** — the band holds prikk's own sentence, verbatim (`ER-02`,
    /// `stikk_core::WarningVoice::Prikks`).
    PrikkReported,
    /// **stikk's warning, from prikk's queued-work report** — the band holds stikk's own clauses
    /// (`stikk_core::WarningVoice::Stikks`).
    StikksWarning,
    /// prikk's current branch.
    Branch,
    /// What `heads/main` points at.
    HeadsMain,
    /// Which preset is drawing.
    Drawing,

    // ----- the nine reading screens (§4) -----
    /// The ref a screen is about.
    Reff,
    /// The thresholds prikk reports for sealing.
    Thresholds,
    /// prikk's own note at the foot of a screen.
    Foot,
    /// The one line above a list that changes what the list means.
    Head,
    /// What a patch did, operation by operation.
    Operations,
    /// prikk's own fields, for the raw view.
    Raw,
    /// The baseline two branches share.
    Baseline,
    /// prikk's own lines, verbatim.
    Lines,
    /// What prikk reported about the sealing keys.
    Sealers,
    /// A security warning.
    SecurityWarning,
    /// prikk's conditions.
    Conditions,
    /// **What prikk attached to the verdict without failing it** (RFC 076 decision 3).
    Attached,
    /// **What prikk set aside** (RFC 084 decision 7).
    SetAside,
    /// **What prikk noted about a block that does not replay** (RFC 089 decision 3).
    NotReplayed,
    /// **prikk's own next step for a merge plan** (RFC 076 decision 4).
    NextStep,
    /// **The temporary files prikk warned about** (RFC 077 decision 3).
    TempFiles,
    /// **The warnings prikk printed that stikk does not draw** (RFC 078 decision 4).
    OtherWarnings,
    /// **What prikk found wrong with publication trust** (RFC 077 §4, F-A).
    PublicationTrust,
    /// prikk's stages.
    Stages,
    /// The sessions prikk counted.
    Sessions,
    /// What this screen cannot say.
    Unreported,
    /// The side of a comparison the reader marked.
    Marked,
    /// The side of a comparison the reader selected.
    Selected,
    /// The ref a bundle carries.
    BundleRef,
    /// The ref in this repository the bundle would change.
    LocalRef,
    /// A block's rollback patches.
    Rollback,
    /// A block's own patch messages, where nothing else carries them.
    Messages,
    /// The ref state a block followed.
    PreviousRefState,
    /// What prikk says an import would refuse.
    WouldRefuse,
    /// What an import would change, file by file.
    Effects,

    // ----- the writing cards (RFC 079 Handoff B) -----
    /// **What the program made of the reader's last attempt** (RFC 079 Handoff C review, finding
    /// 3) — never `Warning`, which is the class prikk's own cautions about the operation are
    /// drawn in.
    Declined,
    /// The patch a commit recorded.
    PatchId,
    /// The block a seal wrote.
    BlockId,
}

impl Label {
    /// The label's word.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            // **One word, and the same word in the terminal** (rule 11). *declined* is the
            // program's own vocabulary for this already — `StikkError::Declined`,
            // `Say::ConfirmDeclined` — and it is deliberately not *refused*, which belongs to
            // prikk: prikk refuses an operation, and this is stikk declining an attempt.
            Self::Declined => "declined",
            Self::Prikk => "prikk",
            Self::Capability => "capability",
            Self::Signing => "signing",
            Self::Queued => "queued",
            Self::Interrupted => "interrupted",
            Self::Warning => "warning",
            // **Whose words the band is, in its label** (Handoff C §3, B7): the terminal said so
            // and this screen labelled both the same, on the one band that can be either.
            Self::PrikkReported => "prikk reported",
            Self::StikksWarning => "stikk's warning, from prikk's queued-work report",
            Self::Branch => "branch",
            Self::HeadsMain => "heads/main",
            Self::Drawing => "drawing",
            Self::Reff => "ref",
            Self::Thresholds => "thresholds",
            Self::Foot => "note",
            Self::Head => "note",
            Self::Operations => "operations",
            Self::Raw => "prikk's own fields",
            Self::Baseline => "baseline",
            Self::Lines => "prikk's own lines",
            Self::Sealers => "sealed by",
            Self::SecurityWarning => "security warning",
            Self::Conditions => "conditions",
            Self::Attached => "also reported",
            Self::SetAside => "set aside",
            Self::NotReplayed => "noted, not counted",
            Self::NextStep => "prikk's next step",
            Self::TempFiles => "temporary files",
            Self::OtherWarnings => "other warnings",
            Self::PublicationTrust => "publication trust",
            Self::Stages => "stages",
            Self::Sessions => "sessions",
            Self::Unreported => "not reported",
            Self::Marked => "marked",
            Self::Selected => "selected",
            Self::BundleRef => "the bundle's ref",
            Self::LocalRef => "this repository's ref",
            Self::Rollback => "rollback",
            Self::Messages => "messages",
            Self::PreviousRefState => "previous ref state",
            // The terminal's own labels, beside the cards they label.
            Self::PatchId => "patch id",
            Self::BlockId => "block id",
            Self::WouldRefuse => "prikk would refuse this",
            Self::Effects => "what would change",
        }
    }
}

/// **The key line, entry by entry** (rule 7): what the catalog binds, here, in the catalog's own
/// words.
///
/// **One string per key-and-action pair, and the separator inside the pair that precedes it.** A
/// key and its action are one unit: split across two lines, the key reads as belonging to nothing
/// and the next line's action reads as having none. Measured on a real window at 1280 × 720: the
/// line broke between `v` and `Verify the repository` (RFC 070 Handoff A's review, C2).
///
/// So the drawing lays each of these out as its own unbreakable text, and the line wraps **between
/// pairs only**. The words and the separator stay here, which is where rule 13 keeps them.
#[must_use]
pub fn key_line_entries(actions: &[&'static stikk_core::Action]) -> Vec<String> {
    let last = actions.len().saturating_sub(1);
    actions
        .iter()
        .enumerate()
        .map(|(at, action)| {
            let pair = match action.key {
                Some(key) => {
                    Say::KeyLineEntry.fill(&[("key", &key.label()), ("action", action.name)])
                }
                None => action.name.to_string(),
            };
            if at == last {
                pair
            } else {
                format!("{pair} {}", Say::KeyLineSeparator.template())
            }
        })
        .collect()
}

/// **The key line as one string** — the shape before C2, kept because a guard needs the run that
/// fails it.
///
/// Nothing in a shipped build draws this: [`key_line_entries`] is what the shell lays out. It is
/// here so the test that holds C2 can measure the two shapes side by side.
#[must_use]
pub fn key_line_as_one_string(actions: &[&'static stikk_core::Action]) -> String {
    key_line_entries(actions).join(" ")
}

#[cfg(test)]
mod tests;
