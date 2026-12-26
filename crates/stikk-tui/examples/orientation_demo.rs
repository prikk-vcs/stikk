//! Runnable demo of the stikk TUI shell + Orientation view against a scripted `NullBackend` — no
//! prikk binary and no repository required (handoff §8; RFC 010 §9).
//!
//! Run it from the workspace root:
//!
//! ```sh
//! cargo run -p stikk-tui --example orientation_demo
//! ```
//!
//! The orientation (a couple of queued patches, a published `heads/main`) is scripted. Signing
//! readiness still reflects your real environment — set `PRIKK_MAINTAINER_KEY_ID` and
//! `PRIKK_MAINTAINER_SEED` (any values) before running to see the maintainer badge light up, since
//! stikk reads only their *presence*, never their values.
//!
//! **The initial orientation read is deliberately slowed down** (`SlowOrientation`, below) — a real
//! `NullBackend` answers instantly, which would make RFC 010's whole point (the Orientation
//! `Loading` state is now real and the UI stays responsive while it is showing) invisible in a casual
//! run. Watch for "loading orientation…" for about a second on launch, and note that `?` (help) still
//! opens immediately during it — the seam call is on a worker thread, not the UI thread.
//!
//! Keys: `?` help · `r` refresh · `q`/`Esc`/`Ctrl-C` quit.

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use stikk_model::{ChangeToken, Result};
use stikk_prikk::{
    CommitResult, Handshake, History, NullBackend, Orientation, Prikk, RefEntry, SealResult,
    StateReport, WorktreeStatus,
};
use stikk_state::Config;

/// Delegates every read to a `NullBackend`, except `orientation`, which sleeps first — see the module
/// doc for why. The sleep runs on the worker thread (RFC 010), never the UI thread that draws and polls
/// input, which is exactly the property this demo exists to show.
struct SlowOrientation(NullBackend);

impl Prikk for SlowOrientation {
    fn readiness(&self, repo: &Path) -> Result<stikk_prikk::ReadinessReport> {
        self.0.readiness(repo)
    }

    fn handshake(&self) -> Result<Handshake> {
        self.0.handshake()
    }

    fn orientation(&self, repo: &Path) -> Result<Orientation> {
        std::thread::sleep(Duration::from_millis(900));
        self.0.orientation(repo)
    }

    fn history(&self, repo: &Path, reff: &str, limit: usize) -> Result<History> {
        self.0.history(repo, reff, limit)
    }

    fn block_state(
        &self,
        repo: &Path,
        reff: &str,
        block_id: &str,
        is_tip: bool,
    ) -> Result<StateReport> {
        self.0.block_state(repo, reff, block_id, is_tip)
    }

    fn tags(&self, repo: &Path) -> Result<Vec<RefEntry>> {
        self.0.tags(repo)
    }

    fn verify(&self, repo: &Path) -> Result<stikk_prikk::VerifyReport> {
        self.0.verify(repo)
    }

    fn create_branch(
        &self,
        repo: &Path,
        name: &str,
        from_ref: &str,
    ) -> Result<stikk_prikk::RefWrite> {
        self.0.create_branch(repo, name, from_ref)
    }

    fn create_tag(
        &self,
        repo: &Path,
        name: &str,
        target: &str,
        message: &str,
    ) -> Result<stikk_prikk::RefWrite> {
        self.0.create_tag(repo, name, target, message)
    }

    fn close_branch(&self, repo: &Path, name: &str) -> Result<stikk_prikk::RefWrite> {
        self.0.close_branch(repo, name)
    }

    fn switch_branch(&self, repo: &Path, name: &str) -> Result<stikk_prikk::SwitchResult> {
        self.0.switch_branch(repo, name)
    }

    fn merge_plan(
        &self,
        repo: &Path,
        baseline: Option<&str>,
        left: &str,
        right: &str,
    ) -> Result<stikk_prikk::MergePlan> {
        self.0.merge_plan(repo, baseline, left, right)
    }

    fn bundle_verify(&self, path: &Path) -> Result<stikk_prikk::BundleVerify> {
        self.0.bundle_verify(path)
    }

    fn bundle_preview(
        &self,
        repo: &Path,
        path: &Path,
        local_ref: Option<&str>,
    ) -> Result<stikk_prikk::BundlePreview> {
        self.0.bundle_preview(repo, path, local_ref)
    }

    fn bundle_import(&self, repo: &Path, path: &Path) -> Result<stikk_prikk::BundleImport> {
        self.0.bundle_import(repo, path)
    }

    fn trusted_keys(&self, repo: &Path) -> Result<stikk_prikk::TrustedKeys> {
        self.0.trusted_keys(repo)
    }

    fn trust_add(
        &self,
        repo: &Path,
        key_id: &str,
        public_key: &str,
    ) -> Result<stikk_prikk::TrustWritten> {
        self.0.trust_add(repo, key_id, public_key)
    }

    fn trust_remove(&self, repo: &Path, key_id: &str) -> Result<stikk_prikk::TrustWritten> {
        self.0.trust_remove(repo, key_id)
    }

    fn trust_remove_plan(&self, repo: &Path, key_id: &str) -> Result<stikk_prikk::RemovalPlan> {
        self.0.trust_remove_plan(repo, key_id)
    }

    fn rename_path(&self, repo: &Path, from: &str, to: &str) -> Result<stikk_prikk::Renamed> {
        self.0.rename_path(repo, from, to)
    }

    fn file_meta(&self, repo: &Path, block: &str, path: &str) -> Result<stikk_prikk::FileMetaRead> {
        self.0.file_meta(repo, block, path)
    }

    fn save_file(
        &self,
        repo: &Path,
        block: &str,
        path: &str,
        output: &Path,
    ) -> Result<stikk_prikk::FileSaved> {
        self.0.save_file(repo, block, path, output)
    }

    fn extract_plan(&self, repo: &Path, block: &str, dir: &Path) -> Result<stikk_prikk::Extracted> {
        self.0.extract_plan(repo, block, dir)
    }

    fn extract(&self, repo: &Path, block: &str, dir: &Path) -> Result<stikk_prikk::Extracted> {
        self.0.extract(repo, block, dir)
    }

    fn bundle_export(
        &self,
        repo: &Path,
        ref_name: &str,
        output: &Path,
    ) -> Result<stikk_prikk::BundleExport> {
        self.0.bundle_export(repo, ref_name, output)
    }

    fn merge(
        &self,
        repo: &Path,
        baseline: &str,
        into: &str,
        from: &str,
    ) -> Result<stikk_prikk::MergeResult> {
        self.0.merge(repo, baseline, into, from)
    }

    fn diff(
        &self,
        repo: &Path,
        comparison: &stikk_prikk::Comparison,
    ) -> Result<stikk_prikk::DiffReport> {
        self.0.diff(repo, comparison)
    }

    fn refs(&self, repo: &Path) -> Result<stikk_prikk::BranchList> {
        self.0.refs(repo)
    }

    fn worktree_status(&self, repo: &Path, reff: &str) -> Result<WorktreeStatus> {
        self.0.worktree_status(repo, reff)
    }

    fn queue(&self, repo: &Path) -> Result<stikk_prikk::QueueReport> {
        self.0.queue(repo)
    }

    fn show(&self, repo: &Path, id: &str) -> Result<stikk_prikk::ShowReport> {
        self.0.show(repo, id)
    }

    fn change_token(&self, repo: &Path) -> Result<ChangeToken> {
        self.0.change_token(repo)
    }

    fn commit(&self, repo: &Path, reff: &str, message: &str) -> Result<CommitResult> {
        self.0.commit(repo, reff, message)
    }

    fn seal(&self, repo: &Path, reff: &str) -> Result<SealResult> {
        self.0.seal(repo, reff)
    }
}

fn main() -> ExitCode {
    if !stikk_tui::stdout_is_tty() {
        eprintln!("orientation_demo needs a real terminal (a TTY).");
        return ExitCode::from(4);
    }
    let backend = SlowOrientation(NullBackend::supported().with_orientation(Orientation {
        interrupted_materialization: None,
        queued_patches: 2,
        queued_target: Some("heads/main".to_string()),
        main_ref_state: Some(
            "237d0681acace31e17f80dee61d386c8d13529056721ba9c188e42ee4a13d5f8".to_string(),
        ),
        trailing_partial_wal_bytes: 0,
        active_patch_warning: None,
        current_branch: stikk_model::CurrentBranch::NotReported,
    }));
    match stikk_tui::run(Path::new("demo-repo"), &backend, &Config::default(), None) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}
