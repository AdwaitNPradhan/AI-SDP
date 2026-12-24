//! The rules for the URL of the studio remote, and the git calls that set, test and push to that remote.
//! Blocking, like `git.rs`. A URL can make git run a program, so a URL passes `check_remote_url` before git gets it.

use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::GitError;

/// The only transports that git can use in the calls of this module (`GIT_ALLOW_PROTOCOL`).
pub const ALLOWED_PROTOCOLS: &str = "https:ssh:file";

const POLL: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RemoteUrlError {
    #[error("Type the URL of the remote.")]
    Empty,
    #[error("The URL cannot start with `-`.")]
    StartsWithDash,
    #[error("The URL cannot contain `::`.")]
    TransportHelper,
    #[error("Use an https:// URL, an ssh:// URL, the form user@host:path, or a full folder path.")]
    NotAllowed,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PushProblem {
    #[error("The studio repo has no remote.")]
    NoRemote,
    #[error("Git could not sign in to the remote.")]
    SignIn,
    #[error("The remote has changes that you do not have.")]
    Behind,
    #[error("Git did not answer in time.")]
    Timeout,
    /// The first line of the git error. From `set_remote` for a refused URL: the text of the rule.
    #[error("Push failed: {0}")]
    Other(String),
}

/// Accepts only `https://[user@]host[:port]/…`, `ssh://[user@]host[:port]/…`, `user@host:path` and an absolute
/// folder path. The user and the host are plain names, so a URL with a password is refused. A token as the user
/// name passes. Spaces at the ends do not count.
pub fn check_remote_url(url: &str) -> Result<(), RemoteUrlError> {
    let url = url.trim();
    if url.is_empty() {
        return Err(RemoteUrlError::Empty);
    }
    if url.starts_with('-') {
        return Err(RemoteUrlError::StartsWithDash); // git would read it as an option
    }
    if url.contains("::") {
        return Err(RemoteUrlError::TransportHelper); // `<helper>::<address>` makes git run the program of the helper
    }
    let one_word = !url.chars().any(|c| c.is_whitespace() || c.is_control());
    if one_word && (url.starts_with('/') || host_of(url).is_some()) { Ok(()) } else { Err(RemoteUrlError::NotAllowed) }
}

/// The host for display, for example "github.com". None for a folder path. Never the user or the path.
/// None also for a URL of a form that `check_remote_url` does not accept.
pub fn remote_host(url: &str) -> Option<String> {
    host_of(url.trim()).map(str::to_string)
}

/// The host of `https://[user@]host[:port]/…`, `ssh://[user@]host[:port]/…` or `user@host:path`. None for all else.
/// The user and the host are plain names and the port is a number. So git, ssh and curl all read the same host.
/// There is no password in such a URL, but the user name can be a token (`https://<token>@host/x`): never show
/// the raw URL.
fn host_of(url: &str) -> Option<&str> {
    let (user, host, port) = match url.strip_prefix("https://").or_else(|| url.strip_prefix("ssh://")) {
        Some(rest) => {
            let login = rest.split_once('/')?.0;
            let (user, host) = login.split_once('@').map_or((None, login), |(user, host)| (Some(user), host));
            let (host, port) = host.split_once(':').map_or((host, None), |(host, port)| (host, Some(port)));
            (user, host, port)
        }
        None => {
            let (login, path) = url.split_once(':')?;
            // A path that starts with `-` is refused: the git program on the host would read it as an option.
            if path.is_empty() || path.starts_with('-') {
                return None;
            }
            let (user, host) = login.split_once('@')?;
            (Some(user), host, None)
        }
    };
    let is_port = |port: &str| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit());
    (user.is_none_or(is_name) && is_name(host) && port.is_none_or(is_port)).then_some(host)
}

/// A user or a host: only `A-Z a-z 0-9 . _ -`, not empty, and no `-` at the start, which ssh would read as an option.
fn is_name(text: &str) -> bool {
    !text.is_empty()
        && !text.starts_with('-')
        && text.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// The URL of `origin`, as git uses it. None when there is no `origin`.
pub fn remote_url(root: &Path) -> Result<Option<String>, GitError> {
    let args = ["remote", "get-url", "origin"];
    let out = run(root, &args)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_string())),
        Some(2) => Ok(None), // the exit code of git for "No such remote"
        _ => Err(failed(&args, &String::from_utf8_lossy(&out.stderr))),
    }
}

/// Checks the URL, then adds `origin`, or makes it again when its URL or `pushurl` differs: a change in place keeps
/// the tracking refs and `pushurl` of the old remote. A refused URL gives `Other` with the text of the rule.
pub fn set_remote(root: &Path, url: &str) -> Result<(), PushProblem> {
    let url = url.trim();
    check_remote_url(url).map_err(|e| PushProblem::Other(e.to_string()))?;
    if remote_url(root).map_err(problem)?.is_some() {
        // The raw values: `get-url` rewrites them with the `insteadOf` settings of the person.
        let values = |key: &str| stdout(root, &["config", "--get-all", key]).unwrap_or_default();
        let push = values("remote.origin.pushurl");
        if values("remote.origin.url") == url && (push.is_empty() || push == url) {
            return Ok(());
        }
        stdout(root, &["remote", "remove", "origin"]).map_err(problem)?;
    }
    // The URL is 1 argument of its own after the name. No shell reads it.
    stdout(root, &["remote", "add", "origin", url]).map_err(problem)?;
    Ok(())
}

/// Removes `origin`. No error when there is none.
pub fn remove_remote(root: &Path) -> Result<(), GitError> {
    if remote_url(root)?.is_some() {
        stdout(root, &["remote", "remove", "origin"])?;
    }
    Ok(())
}

/// `git ls-remote --heads origin`: the remote answers and git can sign in.
pub fn test_remote(root: &Path, timeout: Duration) -> Result<(), PushProblem> {
    run_until(root, &["ls-remote", "--heads", "origin"], timeout)
}

/// The branch of HEAD. None when HEAD is not on a branch, or `root` is not a repo.
pub fn current_branch(root: &Path) -> Option<String> {
    stdout(root, &["branch", "--show-current"]).ok().filter(|branch| !branch.is_empty())
}

/// Commits that are not on the upstream branch. With no upstream: all commits of HEAD. 0 for a repo with no commit.
pub fn unpushed_count(root: &Path) -> usize {
    let count = |range: &str| stdout(root, &["rev-list", "--count", range]).ok()?.parse().ok();
    count("@{u}..HEAD").or_else(|| count("HEAD")).unwrap_or(0)
}

/// Always to `origin`, the remote that Settings shows, also when the branch follows another one.
pub fn push_checked(root: &Path, timeout: Duration) -> Result<(), PushProblem> {
    if remote_url(root).map_err(problem)?.is_none() {
        return Err(PushProblem::NoRemote);
    }
    run_until(root, &["push", "-u", "origin", "HEAD"], timeout)
}

/// Names the problem in the error text of a git call that talks to the remote.
pub fn classify_push_error(stderr: &str) -> PushProblem {
    const SIGN_IN: [&str; 6] = [
        "The requested URL returned error: 403",
        "Authentication failed",
        "Permission denied",
        "could not read Username",
        "terminal prompts disabled",
        "Host key verification failed",
    ];
    const BEHIND: [&str; 3] = ["[rejected]", "fetch first", "non-fast-forward"];
    // The refusal of GitHub over ssh. It names the login, so it must not reach `Other`.
    let refused = stderr.lines().any(|line| line.contains("Permission to ") && line.contains(" denied to "));
    if refused || SIGN_IN.iter().any(|text| stderr.contains(text)) {
        return PushProblem::SignIn;
    }
    if BEHIND.iter().any(|text| stderr.contains(text)) {
        return PushProblem::Behind;
    }
    PushProblem::Other(first_line(stderr))
}

/// The first line that says something, without a leading "fatal: " or "error: ".
pub(crate) fn first_line(text: &str) -> String {
    let says_nothing = |line: &str| {
        line.is_empty()
            || line == "remote:"
            || line.starts_with("To ")
            || line.starts_with("Warning: Permanently added")
    };
    let line = text.lines().map(str::trim).find(|line| !says_nothing(line)).unwrap_or_default();
    redact(line.strip_prefix("fatal: ").or_else(|| line.strip_prefix("error: ")).unwrap_or(line))
}

/// `text` with each URL and each `user@host:path` or `user:secret@host` word cut to its host, because a user name
/// can be a token. Use it before a text is cut: a part of a URL can look like a plain word.
pub(crate) fn redact(text: &str) -> String {
    let ends = |c: char| c.is_whitespace() || matches!(c, '\'' | '"');
    text.split_inclusive(ends)
        .map(|part| {
            let word = part.trim_end_matches(ends);
            redact_word(word) + &part[word.len()..]
        })
        .collect()
}

fn redact_word(word: &str) -> String {
    let shown = |host: &str, ok: bool| if ok && is_name(host) { host.to_string() } else { "the remote".to_string() };
    if let Some((before, rest)) = word.split_once("://") {
        let before = before.trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
        let login = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let host = login.rsplit('@').next().unwrap_or_default();
        let (host, port) = host.split_once(':').unwrap_or((host, ""));
        // A port that is not a number means that the URL is not what it seems, so its "host" can be a user name.
        return redact_word(before) + &shown(host, port.bytes().all(|b| b.is_ascii_digit()));
    }
    let Some((user, rest)) = word.rsplit_once('@') else { return word.to_string() };
    match rest.split_once(':') {
        Some((host, path)) if !user.contains('/') => shown(host, true) + if path.is_empty() { ":" } else { "" },
        // `user:secret@host` with no scheme. An email address has no colon before the `@`.
        _ if user.contains(':') => shown(rest.split([':', '/', '?', '#']).next().unwrap_or_default(), true),
        _ => word.to_string(),
    }
}

/// A git call in `root` that cannot ask on the terminal, cannot use a transport outside `ALLOWED_PROTOCOLS`,
/// writes its messages in English (`classify_push_error` reads them) and has no input.
fn command(root: &Path, args: &[&str]) -> Command {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(root).args(args);
    cmd.env("GIT_TERMINAL_PROMPT", "0").env("GIT_ALLOW_PROTOCOL", ALLOWED_PROTOCOLS).env("LC_ALL", "C");
    cmd.stdin(Stdio::null());
    cmd
}

fn failed(args: &[&str], stderr: &str) -> GitError {
    GitError::Failed { cmd: redact(&format!("git {}", args.join(" "))), stderr: redact(stderr.trim()) }
}

fn not_started(args: &[&str], e: std::io::Error) -> GitError {
    if e.kind() == std::io::ErrorKind::NotFound { GitError::NotFound } else { failed(args, &e.to_string()) }
}

/// The problem of a git call that did not talk to the remote. It is never a sign-in problem, so it is always `Other`.
fn problem(e: GitError) -> PushProblem {
    let text = match e {
        GitError::Failed { stderr, .. } => stderr,
        e => e.to_string(),
    };
    PushProblem::Other(first_line(&text))
}

/// Runs a git call that does not talk to the remote. No time limit.
fn run(root: &Path, args: &[&str]) -> Result<Output, GitError> {
    command(root, args).output().map_err(|e| not_started(args, e))
}

/// The trimmed output of a git call that worked.
fn stdout(root: &Path, args: &[&str]) -> Result<String, GitError> {
    let out = run(root, args)?;
    if !out.status.success() {
        return Err(failed(args, &String::from_utf8_lossy(&out.stderr)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Runs a git call that talks to the remote. At the deadline it kills git and gives `Timeout`.
fn run_until(root: &Path, args: &[&str], timeout: Duration) -> Result<(), PushProblem> {
    let mut cmd = command(root, args);
    cmd.stdout(Stdio::null()).stderr(Stdio::piped());
    // A group of its own, so that the kill at the deadline also takes the programs that git starts (ssh, a helper).
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.spawn().map_err(|e| problem(not_started(args, e)))?;
    let mut pipe = child.stderr.take().expect("stderr is piped");
    let (tx, rx) = mpsc::channel();
    // A thread reads the error text, so that a long text cannot fill the pipe and stop git.
    std::thread::spawn(move || {
        let mut text = Vec::new();
        let _ = pipe.read_to_end(&mut text);
        let _ = tx.send(text);
    });
    let start = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if start.elapsed() < timeout => std::thread::sleep(POLL),
            end => {
                #[cfg(unix)]
                // SAFETY: `killpg` only sends a signal. The child is not reaped yet, so its id still names its group.
                unsafe {
                    libc::killpg(child.id() as libc::pid_t, libc::SIGKILL);
                }
                let _ = child.kill();
                let _ = child.wait(); // no process stays behind
                return Err(end.map_or_else(|e| PushProblem::Other(e.to_string()), |_| PushProblem::Timeout));
            }
        }
    };
    if status.success() {
        return Ok(());
    }
    // A program that git started can hold the pipe open after git ends, so wait at most 1 s for the text.
    let text = rx.recv_timeout(Duration::from_secs(1)).unwrap_or_default();
    Err(classify_push_error(&String::from_utf8_lossy(&text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::process::Command;
    const T: Duration = Duration::from_secs(20);
    fn git(root: &Path, args: &[&str]) -> String {
        let out = Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }
    /// A temp repo with a local identity and 1 commit.
    fn studio() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        git(d.path(), &["init", "-q"]);
        for (k, v) in
            [("user.name", "Test Person"), ("user.email", "test@example.invalid"), ("commit.gpgsign", "false")]
        {
            git(d.path(), &["config", k, v]);
        }
        std::fs::write(d.path().join("a.txt"), "1").unwrap();
        git(d.path(), &["add", "a.txt"]);
        git(d.path(), &["commit", "-q", "-m", "one"]);
        d
    }
    fn bare() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        git(d.path(), &["init", "--bare", "-q"]);
        d
    }

    #[test]
    fn accepts_the_4_safe_forms() {
        for ok in [
            "https://github.com/acme/studio.git",
            "ssh://git@github.com/acme/studio.git",
            "git@github.com:acme/studio.git",
            "/Users/me/studio.git",
            "  https://example.com/x  ",
        ] {
            assert_eq!(check_remote_url(ok), Ok(()), "{ok}");
        }
        assert_eq!(remote_host("https://user@github.com/acme/studio.git").as_deref(), Some("github.com"));
        assert_eq!(remote_host("ssh://git@gitlab.example.com:2222/a/b.git").as_deref(), Some("gitlab.example.com"));
        assert_eq!(remote_host("git@github.com:acme/studio.git").as_deref(), Some("github.com"));
        assert_eq!(remote_host("/Users/me/studio.git"), None);
    }

    #[test]
    fn refuses_unsafe_urls() {
        assert_eq!(check_remote_url("   "), Err(RemoteUrlError::Empty));
        assert_eq!(check_remote_url("-oProxyCommand=touch /tmp/x"), Err(RemoteUrlError::StartsWithDash));
        assert_eq!(check_remote_url("--upload-pack=touch /tmp/x"), Err(RemoteUrlError::StartsWithDash));
        assert_eq!(check_remote_url("ext::sh -c 'touch /tmp/x'"), Err(RemoteUrlError::TransportHelper));
        assert_eq!(check_remote_url("fd::17"), Err(RemoteUrlError::TransportHelper));
        for bad in [
            "http://github.com/a/b.git",
            "git://github.com/a/b.git",
            "ftp://x/y",
            "file:///tmp/x",
            "relative/path",
            "github.com/acme/studio",
            "a b@host:path",
            "user@host:",
            "https://",
            "https://exa mple.com/x",
            "git@host:pa\nth",
        ] {
            assert_eq!(check_remote_url(bad), Err(RemoteUrlError::NotAllowed), "{bad}");
        }
    }

    // Not in the brief: the reading of "user" and "host" that this module uses for the 3 forms with a host.
    #[test]
    fn the_user_the_host_and_the_port_are_plain() {
        for bad in [
            "ssh://-v/x",                // the host starts with `-`
            "ssh://-v@host/x",           // the user starts with `-`
            "git@-v:x",                  // the host starts with `-`
            "git@host:-x",               // the path starts with `-`
            "https://user:token@host/x", // a password in the URL
            "https://a@b@host/x",        // 2 readings of the host
            "ssh://a%2Fb@host/x",        // git reads `%2F` as `/`, so its host would be `a`
            "https://host?x/y",          // curl ends the host at the `?`
            "https://host:port/x",       // the port is not a number
            "https://host",              // no `/` after the host
            "host:path",                 // no user
            "/Users/me/my studio.git",   // a space
        ] {
            assert_eq!(check_remote_url(bad), Err(RemoteUrlError::NotAllowed), "{bad}");
        }
        assert_eq!(check_remote_url("ssh://git@host.example:2222/a/b.git"), Ok(()));
        // Only a URL of an accepted form has a host for display. So no part of a user, a password or a path shows.
        for url in ["https://user:token@github.com/x", "http://github.com/x", "/Users/me@host:x"] {
            assert_eq!(remote_host(url), None, "{url}");
        }
    }

    #[test]
    fn set_change_test_and_remove_a_remote() {
        let (d, r1, r2) = (studio(), bare(), bare());
        assert_eq!(remote_url(d.path()).unwrap(), None);
        assert_eq!(push_checked(d.path(), T), Err(PushProblem::NoRemote));
        let url1 = r1.path().to_string_lossy().to_string();
        set_remote(d.path(), &url1).unwrap();
        assert_eq!(remote_url(d.path()).unwrap().as_deref(), Some(url1.as_str()));
        test_remote(d.path(), T).unwrap();
        let url2 = r2.path().to_string_lossy().to_string();
        set_remote(d.path(), &url2).unwrap(); // set-url, not a second add
        assert_eq!(remote_url(d.path()).unwrap().as_deref(), Some(url2.as_str()));
        assert!(
            matches!(set_remote(d.path(), "ext::sh -c x"), Err(PushProblem::Other(t)) if t == "The URL cannot contain `::`.")
        );
        assert_eq!(remote_url(d.path()).unwrap().as_deref(), Some(url2.as_str()));
        remove_remote(d.path()).unwrap();
        remove_remote(d.path()).unwrap(); // a second call is fine
        assert_eq!(remote_url(d.path()).unwrap(), None);
        set_remote(d.path(), "/this/folder/does/not/exist").unwrap();
        assert!(matches!(test_remote(d.path(), T), Err(PushProblem::Other(_))));
    }

    #[test]
    fn first_push_sets_the_upstream_and_counts_follow() {
        let (d, r) = (studio(), bare());
        assert_eq!(unpushed_count(d.path()), 1);
        set_remote(d.path(), &r.path().to_string_lossy()).unwrap();
        push_checked(d.path(), T).unwrap();
        assert_eq!(unpushed_count(d.path()), 0);
        let branch = current_branch(d.path()).unwrap();
        assert_eq!(git(d.path(), &["rev-parse", "--abbrev-ref", "@{u}"]), format!("origin/{branch}"));
        std::fs::write(d.path().join("a.txt"), "2").unwrap();
        git(d.path(), &["commit", "-q", "-am", "two"]);
        assert_eq!(unpushed_count(d.path()), 1);
        push_checked(d.path(), T).unwrap();
        assert_eq!(git(r.path(), &["log", "-1", "--format=%s"]), "two");
        assert_eq!(unpushed_count(tempfile::tempdir().unwrap().path()), 0); // not a repo

        // The branch follows another remote.
        let other = bare();
        git(d.path(), &["remote", "add", "other", &other.path().to_string_lossy()]);
        git(d.path(), &["push", "-q", "-u", "other", "HEAD"]);
        std::fs::write(d.path().join("a.txt"), "3").unwrap();
        git(d.path(), &["commit", "-q", "-am", "three"]);
        push_checked(d.path(), T).unwrap();
        assert_eq!(git(r.path(), &["log", "-1", "--format=%s"]), "three");
        assert_eq!(git(other.path(), &["log", "-1", "--format=%s"]), "two");
    }

    #[test]
    fn a_remote_with_newer_commits_is_behind() {
        let (d, r) = (studio(), bare());
        set_remote(d.path(), &r.path().to_string_lossy()).unwrap();
        push_checked(d.path(), T).unwrap();
        let other = tempfile::tempdir().unwrap();
        git(other.path(), &["clone", "-q", &r.path().to_string_lossy(), "."]);
        for (k, v) in [("user.name", "Other"), ("user.email", "o@example.invalid"), ("commit.gpgsign", "false")] {
            git(other.path(), &["config", k, v]);
        }
        std::fs::write(other.path().join("b.txt"), "x").unwrap();
        git(other.path(), &["add", "b.txt"]);
        git(other.path(), &["commit", "-q", "-m", "theirs"]);
        git(other.path(), &["push", "-q"]);
        std::fs::write(d.path().join("a.txt"), "mine").unwrap();
        git(d.path(), &["commit", "-q", "-am", "mine"]);
        assert_eq!(push_checked(d.path(), T), Err(PushProblem::Behind));
    }

    #[test]
    fn git_refuses_a_transport_set_outside_the_app() {
        let d = studio();
        let marker = d.path().join("marker");
        // Written straight into the config, as an edit outside the app would do.
        git(d.path(), &["remote", "add", "origin", &format!("ext::touch {}", marker.display())]);
        assert!(test_remote(d.path(), T).is_err());
        assert!(push_checked(d.path(), T).is_err());
        assert!(!marker.exists(), "git ran the program of the URL");
        // Not in the brief: git refuses `ext` by default, so the lines above pass also without the allow list.
        // An edit outside the app can allow `ext` in the config of the repo. Then only the allow list stops git.
        git(d.path(), &["config", "protocol.ext.allow", "always"]);
        assert!(test_remote(d.path(), T).is_err());
        assert!(push_checked(d.path(), T).is_err());
        assert!(!marker.exists(), "git ran the program of the URL");
    }

    // Not in the brief: the deadline, and that the kill takes the programs that git started.
    #[cfg(unix)]
    #[test]
    fn a_remote_that_does_not_answer_is_a_timeout_and_leaves_no_process() {
        let (d, r) = (studio(), bare());
        set_remote(d.path(), &r.path().to_string_lossy()).unwrap();
        // The program of the remote side writes its process id and then sleeps, as a remote that does not answer.
        let pid_file = d.path().join("pid");
        let slow = format!("echo $$ > '{}'; sleep 30;", pid_file.display());
        git(d.path(), &["config", "remote.origin.uploadpack", &slow]);
        let start = Instant::now();
        assert_eq!(test_remote(d.path(), Duration::from_secs(3)), Err(PushProblem::Timeout));
        assert!(start.elapsed() < T, "the call did not end at the deadline");
        let pid = std::fs::read_to_string(&pid_file).expect("git started the program of the remote side");
        let alive = || Command::new("kill").args(["-0", pid.trim()]).output().unwrap().status.success();
        for _ in 0..100 {
            if !alive() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50)); // the system needs a moment to remove a killed process
        }
        assert!(!alive(), "a program that git started is still there");
    }

    #[test]
    fn classify() {
        assert_eq!(
            classify_push_error("remote: Invalid username or password.\nfatal: Authentication failed for 'https://x/'"),
            PushProblem::SignIn
        );
        assert_eq!(
            classify_push_error(
                "git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository."
            ),
            PushProblem::SignIn
        );
        assert_eq!(
            classify_push_error("fatal: could not read Username for 'https://github.com': terminal prompts disabled"),
            PushProblem::SignIn
        );
        assert_eq!(
            classify_push_error(" ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs"),
            PushProblem::Behind
        );
        assert_eq!(
            classify_push_error("\nfatal: unable to access 'https://x/': Could not resolve host: x\n"),
            PushProblem::Other("unable to access 'x': Could not resolve host: x".into())
        );
        assert_eq!(PushProblem::Behind.to_string(), "The remote has changes that you do not have.");
    }

    #[test]
    fn a_new_url_has_everything_to_push_and_an_old_pushurl_goes_away() {
        let (d, r1, r2) = (studio(), bare(), bare());
        let (url1, url2) = (r1.path().to_string_lossy().to_string(), r2.path().to_string_lossy().to_string());
        set_remote(d.path(), &url1).unwrap();
        push_checked(d.path(), T).unwrap();
        set_remote(d.path(), &url1).unwrap(); // the same URL: the upstream stays
        assert_eq!(unpushed_count(d.path()), 0);
        git(d.path(), &["config", "remote.origin.pushurl", &url1]);
        set_remote(d.path(), &url2).unwrap();
        assert_eq!(git(d.path(), &["remote", "get-url", "--push", "origin"]), url2);
        assert_eq!(unpushed_count(d.path()), 1);
        push_checked(d.path(), T).unwrap();
        assert_eq!(git(r2.path(), &["log", "-1", "--format=%s", "--all"]), "one");
        // The same URL with another pushurl: the remote is made again.
        git(d.path(), &["config", "remote.origin.pushurl", &url1]);
        set_remote(d.path(), &url2).unwrap();
        assert_eq!(git(d.path(), &["remote", "get-url", "--push", "origin"]), url2);
    }

    #[test]
    fn a_remote_with_another_name_and_no_upstream_is_no_remote() {
        let (d, r) = (studio(), bare());
        git(d.path(), &["remote", "add", "team", &r.path().to_string_lossy()]);
        assert_eq!(push_checked(d.path(), T), Err(PushProblem::NoRemote));
    }

    #[test]
    fn the_first_line_skips_lines_that_say_nothing() {
        let text = "Warning: Permanently added 'x' to the list of known hosts.\nremote: \nTo https://x/y.git\n\
                    ! [remote rejected] main -> main (pre-receive hook declined)";
        assert_eq!(
            classify_push_error(text),
            PushProblem::Other("! [remote rejected] main -> main (pre-receive hook declined)".into())
        );
    }

    #[test]
    fn an_https_403_is_a_sign_in_problem_and_shows_no_login_or_url() {
        let problem = classify_push_error(
            "remote: Permission to acme/studio.git denied to someone.\n\
             fatal: unable to access 'https://github.com/acme/studio.git/': The requested URL returned error: 403",
        );
        assert_eq!(problem, PushProblem::SignIn);
        let shown = problem.to_string();
        assert!(!shown.contains("someone") && !shown.contains("https"), "{shown}");
    }

    #[test]
    fn a_refused_ssh_push_is_a_sign_in_problem() {
        let refused = "ERROR: Permission to acme/studio.git denied to someone.\n\
                       fatal: Could not read from remote repository.";
        assert_eq!(classify_push_error(refused), PushProblem::SignIn);
    }

    #[test]
    fn an_error_text_shows_no_url_and_no_login_name() {
        let other = |line: &str| classify_push_error(line).to_string();
        assert_eq!(
            other("fatal: repository 'https://TOKEN@host/x.git/' not found"),
            "Push failed: repository 'host' not found"
        );
        assert_eq!(other("fatal: no path in \"ssh://me@host:22/x.git\""), "Push failed: no path in \"host\"");
        assert_eq!(other("me@host: no such repo me@host:team/x.git"), "Push failed: host: no such repo host");
        assert_eq!(other("fatal: bad URL https://me:a/b@host/x"), "Push failed: bad URL the remote");
        // The text of a `GitError` holds the arguments and the error text of git.
        let e = failed(&["remote", "add", "origin", "https://TOKEN@host/x.git"], "error: 'me@host:x' is bad");
        assert!(matches!(&e, GitError::Failed { cmd, stderr }
            if cmd == "git remote add origin host" && stderr == "error: 'host' is bad"));
    }

    #[test]
    fn a_login_with_no_scheme_loses_its_secret() {
        assert_eq!(redact("no 'person:MADE-UP@host.test/x.git' here"), "no 'host.test' here");
        assert_eq!(redact("person:MADE-UP@host.test:22/x.git"), "host.test");
        assert_eq!(redact("person:a/b@host.test"), "host.test");
        assert_eq!(redact("a:MADE-UP@one.test,https://two.test/x"), "the remotetwo.test");
        // No secret: an ssh address shows its host as before, and an email address stays.
        assert_eq!(redact("git@host.test:team/x.git"), "host.test");
        assert_eq!(redact("mail person@host.test at 10:30"), "mail person@host.test at 10:30");
    }

    #[test]
    fn a_push_to_a_missing_folder_stays_readable() {
        let d = studio();
        set_remote(d.path(), "/this/folder/does/not/exist").unwrap();
        assert_eq!(
            push_checked(d.path(), T),
            Err(PushProblem::Other("'/this/folder/does/not/exist' does not appear to be a git repository".into()))
        );
    }
}
