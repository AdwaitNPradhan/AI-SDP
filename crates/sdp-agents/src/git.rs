//! Git calls on the studio repo. Blocking: the engine runs them with `spawn_blocking`.
//! Never sets an identity: commits use the person's own git config.

use std::path::Path;
use std::process::{Command, Output};

use crate::remote::redact;

#[derive(Debug, thiserror::Error)]
pub enum GitError {
    #[error("git not found. Install git.")]
    NotFound,
    #[error("{cmd} failed: {stderr}")]
    Failed { cmd: String, stderr: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommitOutcome {
    Committed,
    NothingToCommit,
}

impl GitError {
    /// Git refused a commit because it has no name or no email.
    pub(crate) fn no_identity(&self) -> bool {
        matches!(self, GitError::Failed { stderr, .. } if stderr.contains("Please tell me who you are"))
    }
}

fn run(root: &Path, args: &[&str]) -> Result<Output, GitError> {
    Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0") // fail instead of waiting for a password nobody sees
        .env("LC_ALL", "C") // `no_identity` reads the messages
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound { GitError::NotFound } else { failed(args, &e.to_string()) }
        })
}

fn failed(args: &[&str], stderr: &str) -> GitError {
    GitError::Failed { cmd: redact(&format!("git {}", args.join(" "))), stderr: redact(stderr.trim()) }
}

fn ok(root: &Path, args: &[&str]) -> Result<Output, GitError> {
    let out = run(root, args)?;
    if out.status.success() { Ok(out) } else { Err(failed(args, &String::from_utf8_lossy(&out.stderr))) }
}

/// `git init` when `root/.git` is missing.
pub fn ensure_repo(root: &Path) -> Result<(), GitError> {
    // A folder that the app may not see can hold a repo.
    if let Ok(false) = root.join(".git").try_exists() {
        ok(root, &["init", "-q"])?;
    }
    Ok(())
}

/// Stages everything under `path` (relative to `root`) and commits only that path.
pub fn commit_all(root: &Path, path: &Path, message: &str) -> Result<CommitOutcome, GitError> {
    let path = path.to_string_lossy();
    ok(root, &["add", "-A", "--", &path])?;
    let diff = run(root, &["diff", "--cached", "--quiet", "--", &path])?;
    match diff.status.code() {
        Some(0) => return Ok(CommitOutcome::NothingToCommit),
        Some(1) => {}
        _ => return Err(failed(&["diff", "--cached", "--quiet"], &String::from_utf8_lossy(&diff.stderr))),
    }
    ok(root, &["commit", "-q", "-m", message, "--", &path])?;
    Ok(CommitOutcome::Committed)
}

/// `git config user.name`, or None when it is not set.
pub fn user_name(root: &Path) -> Option<String> {
    let out = ok(root, &["config", "user.name"]).ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git(root: &Path, args: &[&str]) -> String {
        let out = Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// A temp studio with a local-only identity, so the tests never touch global config.
    fn studio() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        ensure_repo(d.path()).unwrap();
        git(d.path(), &["config", "user.name", "Test Person"]);
        git(d.path(), &["config", "user.email", "test@example.invalid"]);
        git(d.path(), &["config", "commit.gpgsign", "false"]);
        d
    }

    fn write(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, text).unwrap();
    }

    #[test]
    fn init_commit_and_nothing_to_commit() {
        let d = studio();
        assert!(d.path().join(".git").is_dir());
        ensure_repo(d.path()).unwrap(); // a second call is a no-op
        write(d.path(), "projects/a/x.md", "hello");
        write(d.path(), "projects/b/y.md", "other project");
        let a = Path::new("projects/a");
        assert_eq!(commit_all(d.path(), a, "Create project a").unwrap(), CommitOutcome::Committed);
        assert_eq!(commit_all(d.path(), a, "Again").unwrap(), CommitOutcome::NothingToCommit);
        assert_eq!(git(d.path(), &["rev-list", "--count", "HEAD"]), "1");
        assert_eq!(git(d.path(), &["log", "-1", "--format=%s|%an"]), "Create project a|Test Person");
        // Only the named path is committed.
        assert_eq!(git(d.path(), &["show", "--name-only", "--format=", "HEAD"]), "projects/a/x.md");
        assert_eq!(user_name(d.path()).as_deref(), Some("Test Person"));
    }

    #[test]
    fn failed_command_reports_stderr() {
        let d = studio();
        let err = commit_all(d.path(), Path::new("no/such/path"), "x").unwrap_err();
        assert!(matches!(err, GitError::Failed { ref cmd, .. } if cmd.starts_with("git add")), "{err:?}");
    }

    #[test]
    fn an_error_shows_no_credential() {
        let d = studio();
        let url = "https://person:MADE-UP@host.test/x.git";
        let err = ok(d.path(), &["add", "--", url]).unwrap_err().to_string();
        assert!(err.contains("host.test") && !err.contains("MADE-UP") && !err.contains("person"), "{err}");
    }
}
