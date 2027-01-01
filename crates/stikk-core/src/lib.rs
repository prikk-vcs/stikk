//! The operation layer — one shared operation set both frontends drive (design `stikk-04` AR-03,
//! MOD-05).
//!
//! This crate owns no widgets, and no I/O but one: [`undo`] writes worktree files itself (RFC
//! 058 decision 7), at paths prikk's own report names and after a clean-worktree check. Nothing
//! else here touches a filesystem. It turns a user intent into a sequence of seam requests
//! plus state reads and view-model productions, applying capability gating and (in later increments)
//! the preview-first rule and confirmation tiers. Because both the TUI and the GUI drive *this* API
//! and neither defines operations of its own, an operation present in one frontend and not the other
//! is impossible (the mechanical guarantee behind TUI/GUI parity, FR-123).
//!
//! This foundation increment implements one operation — [`fn@orient`] — the read-only orientation a
//! session opens with. More operation families land against the same shape.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod actions;
pub mod bundle;
pub mod change_token;
pub mod changes;
pub mod commit;
pub mod compare;
pub mod confirm;
pub mod files;
pub mod glossary;
pub mod history;
pub mod made_from;
pub mod merge;
pub mod orient;
pub mod patch;
pub mod piece;
pub mod present;
pub mod queue;
pub mod refs;
pub mod refusal_history;
pub mod seal;
pub mod session;
pub mod switch;
/// **One test helper, for the tests that write a stand-in prikk and then run it**
/// (RFC 070 Handoff B §1.2). Not part of this crate's API: it is compiled only under `cfg(test)`.
#[cfg(test)]
mod test_support;
pub mod text;
pub mod trust;
pub mod undo;
pub mod verify;

pub use actions::{Action, Key, RowKind, ScreenKind, Where, ZoomKey, no_focused_ref_reason};
pub use bundle::{
    ALREADY_HELD, ALREADY_RECEIVED, BUNDLE_EFFECTS_SHOWN, BUNDLE_FROM_MINOR, BUNDLE_LINEAGE_LIMIT,
    BundleOpened, BundleView, CLOSED_IS_NOT_EXPORTED, COMPARED_WITH_AFTER, COMPARED_WITH_BEFORE,
    DESTINATION_EXISTS, DIVERGED_CLEAN, DIVERGED_CONFLICT, DIVERGED_UNDETERMINED, EXPORT_OPERATION,
    EffectCount, ExportPreview, ExportTarget, IMPORT_OPERATION, INSIDE_THE_REPOSITORY, ImportOffer,
    ImportPreview, ImportTarget, LINEAGE_TOO_LONG_TO_TELL, NEW_TO_THIS_REPOSITORY,
    RECEIVED_IS_NOT_EXPORTED, RECEIVED_IS_READ_ONLY, RECEIVED_PREFIX, SHARES_NOTHING,
    TAGS_ARE_NOT_EXPORTED, UNPUBLISHED_IS_NOT_EXPORTED, WOULD_BRING_FORWARD,
    WOULD_MOVE_THE_RECEIVED_BRANCH_BACK, bundle_unavailable, export_confirm_and_execute,
    export_preview, export_unavailable, import_confirm_and_execute, import_preview, open_bundle,
    sentence_for, suggested_destination, unshown_effects_line, would_refuse_the_import,
};
pub use change_token::{change_token, staleness_notice};
pub use changes::{
    Authoring, COMMITS_ARE_WHOLE_WORKTREE, ChangeEntry, ChangeKind, ChangesRead, ChangesView,
    DeclarationResolution, DeclarationState, DeclaredRename, Headline, HiddenUntracked,
    LEFT_OUT_BY_PRIKK, NothingListed, QueuedElsewhere, RENAME_CONTENT_NOTE, RENAMES_FROM_MINOR,
    RefHistory, RefusedCount, RenameDeclaration, RenameHalf, RenamesClaim, UnpublishedQueue,
    WarningVoice, changes_view, left_out_by_prikk, queued_elsewhere_clauses, warning_voice,
    what_a_commit_records,
};
pub use commit::{
    COMMIT_OPERATION, CommitMessage, CommitPreview, CommitPreviewOutcome, CommitToken,
    RefusedDeclaration, RefusedPath, commit_confirm_and_execute, commit_preview,
    commits_to_the_current_branch, would_refuse_next_steps,
};
pub use compare::{
    A_MERGE_HAS_NO_ONE_BLOCK, COMPARE_FROM_MINOR, COMPARE_SHOWS, CompareView, Compared,
    ComparedEntry, ComparedHeading, ComparedSide, ComparesHere, HunkRow,
    NOTHING_BEFORE_IT_TO_COMPARE, compare, compared, nothing_made_from_to_compare,
};
pub use confirm::{
    Aside, ConfirmationSummary, ConfirmedToken, CountKind, Evidence, FilePlan, FrozenPatches,
    Intent, KeyClaim, MAKE_THE_WINDOW_BIGGER, Outcome, PlanKind, PreviewToken,
    READ_TO_THE_END_TO_CONFIRM, RecordedChange, RecordedChanges, RenameAlso, SHORT_ID_CHARS, Seen,
    TargetId, UnrecordedPath, UnsoundPatch, UnsoundPatches, branch_notice, capability_gate,
    confirm, execute, judge_evidence, preview, signing_key_claim, unshown_declarations_line,
    unshown_patches_line, unshown_paths_line, unshown_plan_lines_line,
};
pub use files::{
    BlockCursorRow, COPY_CONSEQUENCE, DESTINATION_EXISTS as FILES_DESTINATION_EXISTS,
    F_SAVES_A_FILE, FILES_FROM_MINOR, INSIDE_THE_REPOSITORY as FILES_INSIDE_THE_REPOSITORY,
    LOSES_THE_EXECUTE_BIT, PROVISIONAL_REPLAY, SAVE_ALL_OPERATION, SAVE_FILE_OPERATION,
    SaveAllPreview, SaveAllTarget, SaveFilePreview, SaveFileTarget, Saved, SavedLine,
    block_cursor_file, block_cursor_len, block_cursor_row, block_short, files_unavailable,
    no_files_to_save, save_all_confirm_and_execute, save_all_preview,
    save_file_confirm_and_execute, save_file_preview, suggested_all_destination,
    suggested_file_destination,
};
pub use glossary::{GlossaryEntry, TermMapping};
pub use history::{
    BlockDetailView, BlockMessages, BlockPatchRow, BlockPatches, BlockState, HistoryView, RefList,
    block_detail, history_view, list_refs,
};
pub use made_from::{MadeFrom, made_from};
pub use merge::{
    AMBIGUOUS_BASELINE, BASELINE_YOU_CHOOSE, CLOSED_IS_NOT_MERGED, INTO_THE_CURRENT_BRANCH,
    IntoCurrentBranch, LINEAGE_TRUNCATED, MERGE_FROM_MINOR, MERGE_LINEAGE_LIMIT, MERGE_OPERATION,
    MERGE_WRITES_THIS_WORKTREE, MERGED_ALREADY, MergeBaseline, MergePlanRead, MergePlanView,
    MergePreview, MergeTarget, NO_SHARED_BLOCK, PLAN_UNAVAILABLE, PRIKKS_OWN_REASON,
    SWITCH_TO_SEE_THE_FILES, TAGS_ARE_NOT_MERGED, THE_BASELINE_MOVED, THE_SAME_BRANCH_TWICE,
    WORK_IS_QUEUED_FOR_INTO, into_current_branch, merge_baseline, merge_confirm_and_execute,
    merge_plan_view, merge_preview, merge_unavailable, not_confluent, nothing_to_merge,
};
pub use orient::{
    MessageFate, OrientationView, PrikkSupport, SigningClaim, SigningRole, SigningWords,
    active_patch_sentence, author_retired_sentence, interrupted_lead_in, interrupted_sentence,
    message_fate, orient,
};
pub use patch::{
    AS_AT_BLOCK_END, CONTENT_DISPLAY_BYTES, CONTENT_FROM_MINOR, NO_PATH_REPORTED, OperationRow,
    OperationView, PatchDetailView, PatchMessageState, patch_detail, patch_detail_in_block,
};
pub use piece::{Piece, flatten};
pub use present::{
    NextStep, NextTarget, OperationContext, OperationWord, Presentation, RefusalCard, Target,
    present, stale_gloss, stale_headline,
};
pub use queue::{QueueView, QueuedPatchView, already_sealed_line, queue_view};
pub use refs::{
    CLOSE_BRANCH_OPERATION, CLOSED_BESIDE_THE_NAME, CLOSING_THE_CURRENT_BRANCH,
    CREATE_BRANCH_OPERATION, CREATE_TAG_OPERATION, NewTag, PickerShape, REF_WRITES_FROM_MINOR,
    RefWritePreview, a_closed_branch_already_has_this_name, close_branch_confirm_and_execute,
    close_branch_preview, create_branch_confirm_and_execute, create_branch_preview,
    create_tag_confirm_and_execute, create_tag_preview, is_a_closed_branch,
    no_write_onto_a_closed_branch, ref_writes_unavailable,
};
pub use refusal_history::{RefusalHistory, RefusalRecord};
pub use seal::{
    SEAL_CONSENT_COPY, SEAL_OPERATION, SealPreviewOutcome, seal_confirm_and_execute, seal_preview,
};
pub use session::{REMEMBERED_REF_IS_GONE, Restored, restore};
pub use switch::{
    ALREADY_THE_CURRENT_BRANCH, CLOSED_IS_NOT_SWITCHED_TO, INCOMPLETE_PLAN, NO_FILE_PLAN,
    SWITCH_FROM_MINOR, SWITCH_OPERATION, SwitchPreview, WORK_IS_QUEUED_FOR_THIS_BRANCH,
    switch_confirm_and_execute, switch_preview, switch_unavailable,
};
pub use trust::{
    ADOPT_CONSEQUENCE, ADOPT_OPERATION, ALREADY_TRUSTED, AdoptPreview, HOW_TO_ADOPT,
    ID_REMOVED_BUT_BOUND, INVALID_SEAL, INVALID_SEAL_HEADING, KEY_ID_CHARACTERS,
    KEY_ID_DEVICE_NAME, KEY_ID_LENGTH, KEY_ID_SHAPE, KEY_TRUSTED_HERE_UNREAD, KeyIdTyped,
    KeySoundness, LAST_KEY, NAMES_BUT_DOES_NOT_PROVE, NO_LONGER_TRUSTED, NONE_ADOPTED,
    OWN_KEY_UNKNOWN, PRIKK_REFUSED_ADOPT, PRIKK_REFUSED_REMOVE_PLAN, PUBLIC_KEY_SHAPE,
    REMOVE_CONSEQUENCE, REMOVE_CONSEQUENCE_THIS_ID, REMOVE_MAY_FAIL_VERIFY, REMOVE_OPERATION,
    REMOVE_PLAN_LABEL, REMOVE_REFUSES_HISTORY, REMOVE_REFUSES_HISTORY_THIS_ID, REMOVE_YOUR_OWN,
    REMOVED_SEE_VERIFY, RemovePreview, Sealer, SealerTrust, SealerTrustRead, SecurityWarning,
    THE_DEFAULT_ID, TRUST_FROM_MINOR, TWO_KEYS_ONE_ID, TWO_KEYS_ONE_ID_HEADING, TrustRow,
    TrustToken, TrustView, TrustWriteResult, TrustWriting, TwoKeysOneId, WHAT_TRUST_MEANS,
    WHERE_TO_GET_THE_KEY, WarningRow, adopt_confirm_and_execute, adopt_preview, adopted_line,
    already_trusted_as, check_key_id, check_key_id_to_adopt, check_public_key, default_key_id,
    invalid_seal_warning, key_id_conflict_warning, key_id_typed, looks_like_a_fingerprint,
    not_the_default_id, not_this_keys_fingerprint, remove_confirm_and_execute, remove_preview,
    sealers, stays_trusted_as, trust_unavailable, two_keys_warning,
};
pub use undo::{
    A_MERGE_BLOCK, CURRENT_BRANCH_NOT_NAMED, ChangedBeforeTheStop, IGNORE_NOT_UTF8, INTERRUPTED,
    NOT_THE_CURRENT_BRANCH, NOTHING_TO_UNDO, NOTHING_WAS_COMMITTED, SEAL_THE_UNDO, THE_FIRST_BLOCK,
    UNDO_CONSEQUENCE, UNDO_FROM_MINOR, UNDO_HISTORY_LIMIT, UNDO_LEAD, UNDO_OPERATION, UndoAction,
    UndoPlan, UndoPreview, UndoPreviewOutcome, UndoResult, UndoStep, UndoStopped, UndoToken,
    WORK_IS_QUEUED, WORKTREE_HAS_CHANGES, cannot_invert, changed_before_the_stop,
    ignore_rules_not_read, ignored_at_commit, in_the_way, later_block_changed, not_on_this_branch,
    parents_not_reported, prefilled_undo_message, stopped_text, undo_confirm_and_execute,
    undo_preview, undo_unavailable, unsafe_path,
};
pub use verify::{
    Attached, Checked, ConditionRow, Conditions, JSON_OMITS, NotReplayedRow, OtherWarnings,
    PublicationRow, REMOVE_STALE_TEMPS, REMOVE_STALE_TEMPS_PLAN, ReceivedRow, SHOW_PRIKK_WARNINGS,
    SetAsideRow, Showing, StageRow, TempsFound, TrustIssueRow, VERIFY_FROM_MINOR, VerifyView,
    checked, verify,
};
