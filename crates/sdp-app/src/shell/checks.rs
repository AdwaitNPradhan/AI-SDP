//! Setup checks: git, the CLI, the studio folder, the remote and the agents.

use std::io::Read as _;
#[cfg(unix)]
use std::os::unix::process::CommandExt as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::programs::{extra_dirs, resolve_program};
use super::store::SettingsStore;

pub const NOT_SIGNED_IN: &str = "Not signed in. Run `claude auth login` in a terminal.";

/// Where the person can let the app use a folder.
pub const PRIVACY_SETTINGS: &str = "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders";

const REFUSED: &str = "macOS does not let AI-SDP use this folder: ";
const NO_RIGHT: &str = "AI-SDP has no right to use this folder: ";

/// True for a text of `refused_text`.
pub fn is_refused(text: &str) -> bool {
    needs_privacy(text) || text.starts_with(NO_RIGHT)
}

/// True for a text of `refused_text` that needs the button to System Settings.
pub fn needs_privacy(text: &str) -> bool {
    text.starts_with(REFUSED)
}

/// What the person does when the app cannot use a folder. `by_macos`: the privacy rules of macOS keep the app out,
/// not the rights of the folder. A switch in System Settings then helps.
pub fn refused_text(dir: &Path, home: Option<&Path>, by_macos: bool) -> String {
    if !by_macos {
        return format!(
            "{NO_RIGHT}{}. In Finder, select the folder, open File → Get Info, and give yourself the right to read \
             and write under Sharing & Permissions. Then try again.",
            dir.display()
        );
    }
    let protected = ["Desktop", "Documents", "Downloads"];
    let of_macos = protected.into_iter().find(|name| home.is_some_and(|home| dir.starts_with(home.join(name))));
    let fix = match of_macos {
        Some(name) => format!("turn on {name} for AI-SDP"),
        None => "allow this folder for AI-SDP".to_string(),
    };
    format!(
        "{REFUSED}{}. Open System Settings → Privacy & Security → Files and Folders, {fix}, then start AI-SDP again.",
        dir.display()
    )
}

/// `refused_text`, when the app cannot read the folder. It can wait for the answer to the question of macOS:
/// never call it on the UI thread.
pub fn refusal(dir: &Path) -> Option<String> {
    let error = std::fs::read_dir(dir).err().filter(|e| e.kind() == std::io::ErrorKind::PermissionDenied)?;
    Some(refused_text(dir, dirs::home_dir().as_deref(), sdp_core::by_macos(&error)))
}

/// The Claude program of the settings, as a full path when it is found.
pub fn claude_program(cx: &gpui_kit::App) -> PathBuf {
    let setting = &SettingsStore::settings(cx).prefs.claude_program;
    // The extra folders: a CLI that is installed after the start is in a folder that the PATH may not have.
    let extra = extra_dirs(&dirs::home_dir().unwrap_or_default());
    resolve_program(setting, std::env::var_os("PATH").as_deref(), &extra).unwrap_or_else(|| setting.into())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckId {
    Git,
    GitIdentity,
    ClaudeCli,
    ClaudeSignIn,
    StudioFolder,
    Remote,
    Agents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    Good,
    Info,
    Bad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub id: CheckId,
    pub state: CheckState,
    pub text: String,
    pub blocks_start: bool,
}

/// No `Debug`: the output of the sign-in command holds account data.
pub struct RunOutput {
    pub success: bool,
    pub stdout: String,
}

/// Why a program gave no output.
pub enum NoAnswer {
    NotStarted,
    Timeout,
}

pub trait CommandRunner {
    /// None: the program was not found, or it gave no answer in time.
    fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput>;

    /// `run`, with the reason when there is no output.
    fn answer(&self, program: &str, args: &[&str]) -> Result<RunOutput, NoAnswer> {
        self.run(program, args).ok_or(NoAnswer::NotStarted)
    }
}

pub struct SystemRunner {
    pub timeout: Duration,
}

impl Default for SystemRunner {
    fn default() -> Self {
        SystemRunner { timeout: Duration::from_secs(5) }
    }
}

impl CommandRunner for SystemRunner {
    fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
        self.answer(program, args).ok()
    }

    fn answer(&self, program: &str, args: &[&str]) -> Result<RunOutput, NoAnswer> {
        let mut cmd = Command::new(program);
        cmd.args(args).env_remove("CLAUDECODE");
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
        // A group of its own, so that the kill at the timeout also takes the programs that this program starts.
        #[cfg(unix)]
        cmd.process_group(0);
        let deadline = Instant::now() + self.timeout;
        let mut child = cmd.spawn().map_err(|_| NoAnswer::NotStarted)?;
        let mut pipe = child.stdout.take().expect("stdout is piped");
        let (tx, rx) = mpsc::channel();
        // A thread reads the output, so that a long output cannot fill the pipe and stop the program.
        std::thread::spawn(move || {
            let mut chunk = [0; 4096];
            while let Ok(n @ 1..) = pipe.read(&mut chunk) {
                if tx.send(chunk[..n].to_vec()).is_err() {
                    break;
                }
            }
        });
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
                _ => {
                    stop(&mut child);
                    return Err(NoAnswer::Timeout);
                }
            }
        };
        // A program that the program started can keep the output open. Wait at most 1 s for the end, then kill it.
        let end = Instant::now() + Duration::from_secs(1);
        let mut stdout = Vec::new();
        loop {
            match rx.recv_timeout(end.saturating_duration_since(Instant::now())) {
                Ok(chunk) if Instant::now() < end => stdout.extend(chunk),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                _ => {
                    stop(&mut child);
                    break;
                }
            }
        }
        Ok(RunOutput { success: status.success(), stdout: String::from_utf8_lossy(&stdout).into_owned() })
    }
}

/// Kills the program and its group, then reaps it.
fn stop(child: &mut Child) {
    #[cfg(unix)]
    let _ = Command::new("/bin/kill").args(["-KILL", "--", &format!("-{}", child.id())]).stderr(Stdio::null()).status();
    let _ = child.kill();
    let _ = child.wait();
}

pub struct ChecksInput<'a> {
    pub claude_program: &'a str,
    pub studio: Option<&'a Path>,
    /// (all agents, the person's own agents), or the load error.
    pub agents: Result<(usize, usize), String>,
}

/// Always the 7 checks, in the order of `CheckId`.
pub fn run_checks(input: &ChecksInput, runner: &dyn CommandRunner) -> Vec<Check> {
    let cli = claude_cli(input.claude_program, runner);
    let sign_in = claude_sign_in(input.claude_program, cli.state, runner);
    // First the folder: git in a folder that macOS refuses gives no answer, or a wrong one.
    let folder = studio_folder(input.studio);
    let closed = is_refused(&folder.text);
    let studio = input.studio.filter(|_| !closed);
    vec![
        git(runner),
        git_identity(studio, runner),
        cli,
        sign_in,
        folder,
        if closed { info(CheckId::Remote, "Needs the studio folder.") } else { remote(studio) },
        agents(&input.agents),
    ]
}

pub fn can_start(checks: &[Check]) -> bool {
    !checks.iter().any(|c| c.state == CheckState::Bad && c.blocks_start)
}

/// The first token that starts with a digit and has a dot.
pub fn parse_version(stdout: &str) -> Option<String> {
    let version = |t: &&str| t.starts_with(|c: char| c.is_ascii_digit()) && t.contains('.');
    stdout.split_whitespace().find(version).map(str::to_string)
}

/// Runs `<claude> auth status --json` and reads only the field `loggedIn`. Nothing else of the answer is kept.
pub fn signed_in(claude_program: &str, runner: &dyn CommandRunner) -> Option<bool> {
    let out = runner.run(claude_program, &["auth", "status", "--json"])?;
    serde_json::from_str::<serde_json::Value>(&out.stdout).ok()?.get("loggedIn")?.as_bool()
}

fn good(id: CheckId, text: impl Into<String>) -> Check {
    Check { id, state: CheckState::Good, text: text.into(), blocks_start: false }
}

fn info(id: CheckId, text: impl Into<String>) -> Check {
    Check { id, state: CheckState::Info, text: text.into(), blocks_start: false }
}

fn bad(id: CheckId, text: impl Into<String>) -> Check {
    Check { id, state: CheckState::Bad, text: text.into(), blocks_start: false }
}

fn blocker(id: CheckId, text: impl Into<String>) -> Check {
    Check { blocks_start: true, ..bad(id, text) }
}

fn version_of(program: &str, runner: &dyn CommandRunner) -> Option<String> {
    runner.run(program, &["--version"]).and_then(version_in)
}

fn version_in(out: RunOutput) -> Option<String> {
    out.success.then(|| parse_version(&out.stdout)).flatten()
}

fn git(runner: &dyn CommandRunner) -> Check {
    match version_of("git", runner) {
        Some(version) => good(CheckId::Git, format!("git {version}")),
        None => blocker(CheckId::Git, "Install git."),
    }
}

fn git_identity(studio: Option<&Path>, runner: &dyn CommandRunner) -> Check {
    let folder = studio.filter(|s| s.is_dir()).map(|s| s.to_string_lossy());
    let value = |key: &str| {
        let mut args = match &folder {
            Some(folder) => vec!["-C", folder.as_ref()],
            None => vec![],
        };
        args.extend(["config", key]);
        let out = runner.run("git", &args).filter(|out| out.success)?;
        Some(out.stdout.trim().to_string()).filter(|v| !v.is_empty())
    };
    let text = match (value("user.name"), value("user.email")) {
        (Some(name), Some(_)) => return good(CheckId::GitIdentity, format!("commits as {name}")),
        (None, Some(_)) => r#"Set your name: `git config --global user.name "Your Name"`"#,
        (Some(_), None) => r#"Set your email: `git config --global user.email "you@example.com"`"#,
        (None, None) => {
            r#"Set your name and email: `git config --global user.name "Your Name"` and `git config --global user.email "you@example.com"`"#
        }
    };
    blocker(CheckId::GitIdentity, text)
}

fn claude_cli(program: &str, runner: &dyn CommandRunner) -> Check {
    let answer = runner.answer(program, &["--version"]);
    if let Err(NoAnswer::Timeout) = answer {
        return blocker(CheckId::ClaudeCli, "The Claude CLI did not answer. Check again.");
    }
    match answer.ok().and_then(version_in) {
        Some(version) if program.contains('/') => {
            good(CheckId::ClaudeCli, format!("Claude CLI {version} at {program}"))
        }
        Some(version) => good(CheckId::ClaudeCli, format!("Claude CLI {version}")),
        None => blocker(CheckId::ClaudeCli, "Install Claude Code, or choose the program."),
    }
}

fn claude_sign_in(program: &str, cli: CheckState, runner: &dyn CommandRunner) -> Check {
    let id = CheckId::ClaudeSignIn;
    if cli == CheckState::Bad {
        return info(id, "Needs the Claude CLI.");
    }
    match signed_in(program, runner) {
        Some(true) => good(id, "signed in"),
        Some(false) => bad(id, NOT_SIGNED_IN),
        None => info(id, "The sign-in could not be checked."),
    }
}

/// Never makes the folder.
fn studio_folder(studio: Option<&Path>) -> Check {
    let id = CheckId::StudioFolder;
    let Some(studio) = studio else {
        return blocker(id, "Choose a folder.");
    };
    if let Some(why) = refusal(studio) {
        return blocker(id, why);
    }
    if !studio.is_dir() {
        let path = studio.display();
        return blocker(
            id,
            format!("The studio folder {path} is not there. Choose it again, or choose another folder."),
        );
    }
    let probe = studio.join(".sdp-write-test");
    let _ = std::fs::remove_file(&probe); // left by a run that stopped; `create_new` then never follows a link
    if std::fs::File::create_new(&probe).is_err() {
        return blocker(id, "The app cannot write to this folder.");
    }
    let _ = std::fs::remove_file(&probe);
    good(id, studio.display().to_string())
}

/// The URL never shows in a text: it can hold a password that was set outside the app.
fn remote(studio: Option<&Path>) -> Check {
    let id = CheckId::Remote;
    let Some(url) = studio.and_then(|s| sdp_agents::remote_url(s).ok().flatten()) else {
        return info(id, "No git remote yet. You can add it later in Settings.");
    };
    if sdp_agents::check_remote_url(&url).is_err() {
        return info(id, "The git remote has a form that AI-SDP does not use. Change it in Settings.");
    }
    match sdp_agents::remote_host(&url) {
        Some(host) => good(id, format!("Remote: {host}")),
        None => good(id, "Remote: a folder on this Mac"),
    }
}

fn agents(agents: &Result<(usize, usize), String>) -> Check {
    match agents {
        Ok((all, yours)) => good(CheckId::Agents, format!("{all} agents, {yours} yours")),
        Err(error) => bad(CheckId::Agents, error.as_str()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::HashMap;
    /// Answers from a table. The key is the program and its arguments joined by 1 space.
    struct Fake(HashMap<String, (bool, String)>);
    impl Fake {
        fn new(rows: &[(&str, bool, &str)]) -> Fake {
            Fake(rows.iter().map(|(k, ok, out)| (k.to_string(), (*ok, out.to_string()))).collect())
        }
    }
    impl CommandRunner for Fake {
        fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
            let key = std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
            self.0.get(&key).map(|(success, stdout)| RunOutput { success: *success, stdout: stdout.clone() })
        }
    }
    fn texts(checks: &[Check]) -> Vec<(CheckId, CheckState, &str)> {
        checks.iter().map(|c| (c.id, c.state, c.text.as_str())).collect()
    }

    #[test]
    fn all_good() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().to_string_lossy().to_string();
        let fake = Fake::new(&[
            ("git --version", true, "git version 2.54.0\n"),
            (&format!("git -C {s} config user.name"), true, "Test Person\n"),
            (&format!("git -C {s} config user.email"), true, "person@example.invalid\n"),
            ("claude --version", true, "2.1.357 (Claude Code)\n"),
            (
                "claude auth status --json",
                true,
                r#"{"loggedIn": true, "email": "someone@example.invalid", "orgName": "Org"}"#,
            ),
        ]);
        let checks =
            run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((225, 3)) }, &fake);
        assert_eq!(
            texts(&checks),
            [
                (CheckId::Git, CheckState::Good, "git 2.54.0"),
                (CheckId::GitIdentity, CheckState::Good, "commits as Test Person"),
                (CheckId::ClaudeCli, CheckState::Good, "Claude CLI 2.1.357"),
                (CheckId::ClaudeSignIn, CheckState::Good, "signed in"),
                (CheckId::StudioFolder, CheckState::Good, s.as_str()),
                (CheckId::Remote, CheckState::Info, "No git remote yet. You can add it later in Settings."),
                (CheckId::Agents, CheckState::Good, "225 agents, 3 yours"),
            ]
        );
        assert!(can_start(&checks));
        assert!(!d.path().join(".sdp-write-test").exists());
        // No check text holds a part of the account.
        assert!(checks.iter().all(|c| !c.text.contains("example.invalid") && !c.text.contains("Org")));
    }

    #[test]
    fn nothing_installed_and_no_folder() {
        let checks = run_checks(
            &ChecksInput {
                claude_program: "claude",
                studio: None,
                agents: Err("The agents folder is missing.".into()),
            },
            &Fake::new(&[]),
        );
        assert_eq!(
            texts(&checks),
            [
                (CheckId::Git, CheckState::Bad, "Install git."),
                (
                    CheckId::GitIdentity,
                    CheckState::Bad,
                    "Set your name and email: `git config --global user.name \"Your Name\"` and `git config --global user.email \"you@example.com\"`"
                ),
                (CheckId::ClaudeCli, CheckState::Bad, "Install Claude Code, or choose the program."),
                (CheckId::ClaudeSignIn, CheckState::Info, "Needs the Claude CLI."),
                (CheckId::StudioFolder, CheckState::Bad, "Choose a folder."),
                (CheckId::Remote, CheckState::Info, "No git remote yet. You can add it later in Settings."),
                (CheckId::Agents, CheckState::Bad, "The agents folder is missing."),
            ]
        );
        assert!(!can_start(&checks));
        assert_eq!(
            checks.iter().filter(|c| c.blocks_start).map(|c| c.id).collect::<Vec<_>>(),
            [CheckId::Git, CheckId::GitIdentity, CheckId::ClaudeCli, CheckId::StudioFolder]
        );
    }

    #[test]
    fn not_signed_in_does_not_block_and_a_strange_answer_is_info() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().to_string_lossy().to_string();
        let base = [("git --version", true, "git version 2.54.0"), ("claude --version", true, "2.1.357 (Claude Code)")];
        let (name, email) = (format!("git -C {s} config user.name"), format!("git -C {s} config user.email"));
        let mut rows = base.to_vec();
        rows.push((name.as_str(), true, "Test Person"));
        rows.push((email.as_str(), true, "person@example.invalid"));
        rows.push(("claude auth status --json", false, r#"{"loggedIn": false}"#));
        let input = ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((225, 0)) };
        let checks = run_checks(&input, &Fake::new(&rows));
        assert_eq!(
            texts(&checks)[3],
            (CheckId::ClaudeSignIn, CheckState::Bad, "Not signed in. Run `claude auth login` in a terminal.")
        );
        assert!(can_start(&checks));
        rows.pop();
        rows.push(("claude auth status --json", true, "not json"));
        assert_eq!(
            texts(&run_checks(&input, &Fake::new(&rows)))[3],
            (CheckId::ClaudeSignIn, CheckState::Info, "The sign-in could not be checked.")
        );
        assert_eq!(
            signed_in("claude", &Fake::new(&[("claude auth status --json", true, r#"{"loggedIn": "yes"}"#)])),
            None
        );
    }

    #[test]
    fn folder_problems_and_a_remote() {
        let d = tempfile::tempdir().unwrap();
        let missing = d.path().join("missing");
        let fake = Fake::new(&[]);
        let c =
            run_checks(&ChecksInput { claude_program: "claude", studio: Some(&missing), agents: Ok((1, 0)) }, &fake);
        let gone =
            format!("The studio folder {} is not there. Choose it again, or choose another folder.", missing.display());
        assert_eq!(texts(&c)[4], (CheckId::StudioFolder, CheckState::Bad, gone.as_str()));
        assert!(!missing.exists(), "a check never makes the folder");
        // A real repo with a remote.
        let git = |args: &[&str]| {
            assert!(
                std::process::Command::new("git").arg("-C").arg(d.path()).args(args).output().unwrap().status.success()
            )
        };
        git(&["init", "-q"]);
        git(&["remote", "add", "origin", "git@github.com:acme/studio.git"]);
        let c =
            run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) }, &fake);
        assert_eq!(texts(&c)[5], (CheckId::Remote, CheckState::Good, "Remote: github.com"));
        git(&["remote", "set-url", "origin", "/some/folder.git"]);
        let c =
            run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) }, &fake);
        assert_eq!(texts(&c)[5], (CheckId::Remote, CheckState::Good, "Remote: a folder on this Mac"));
        git(&["remote", "set-url", "origin", "http://user:secret@example.invalid/x.git"]);
        let c =
            run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) }, &fake);
        let refused = "The git remote has a form that AI-SDP does not use. Change it in Settings.";
        assert_eq!(texts(&c)[5], (CheckId::Remote, CheckState::Info, refused));
        assert!(c.iter().all(|c| !c.text.contains("secret")));
    }

    #[test]
    fn the_identity_needs_a_name_and_an_email() {
        let d = tempfile::tempdir().unwrap();
        let s = d.path().to_string_lossy().to_string();
        let (name, email) = (format!("git -C {s} config user.name"), format!("git -C {s} config user.email"));
        let input = ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) };
        let only_name = run_checks(&input, &Fake::new(&[(name.as_str(), true, "Test Person\n")]));
        assert_eq!(
            texts(&only_name)[1],
            (
                CheckId::GitIdentity,
                CheckState::Bad,
                "Set your email: `git config --global user.email \"you@example.com\"`"
            )
        );
        let only_email = run_checks(
            &input,
            &Fake::new(&[(name.as_str(), true, "  \n"), (email.as_str(), true, "person@example.invalid\n")]),
        );
        assert_eq!(
            texts(&only_email)[1],
            (CheckId::GitIdentity, CheckState::Bad, "Set your name: `git config --global user.name \"Your Name\"`")
        );
        assert!(only_name[1].blocks_start && only_email[1].blocks_start);
        // A studio folder that is not there: git runs without `-C`, so the answer is about the person, not the folder.
        let missing = d.path().join("missing");
        let gone = ChecksInput { claude_program: "claude", studio: Some(&missing), agents: Ok((1, 0)) };
        let fake = Fake::new(&[
            ("git config user.name", true, "Test Person\n"),
            ("git config user.email", true, "person@example.invalid\n"),
        ]);
        assert_eq!(
            texts(&run_checks(&gone, &fake))[1],
            (CheckId::GitIdentity, CheckState::Good, "commits as Test Person")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_that_cannot_be_written() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
        let c = run_checks(
            &ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) },
            &Fake::new(&[]),
        );
        std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(texts(&c)[4], (CheckId::StudioFolder, CheckState::Bad, "The app cannot write to this folder."));
    }

    #[test]
    fn a_refused_folder_says_what_to_do() {
        let home = Path::new("/Users/me");
        assert_eq!(
            refused_text(Path::new("/Users/me/Desktop/studio"), Some(home), true),
            "macOS does not let AI-SDP use this folder: /Users/me/Desktop/studio. Open System Settings → Privacy & \
             Security → Files and Folders, turn on Desktop for AI-SDP, then start AI-SDP again."
        );
        assert!(refused_text(Path::new("/Users/me/Documents"), Some(home), true).contains("turn on Documents for"));
        let other = refused_text(Path::new("/srv/Desktop"), Some(home), true);
        assert!(is_refused(&other) && !other.contains("turn on"), "{other}");
        // The switch can be on: the rights of the folder are the problem.
        let rights = refused_text(Path::new("/Users/me/Desktop/studio"), Some(home), false);
        assert!(is_refused(&rights) && !needs_privacy(&rights) && !rights.contains("System Settings"), "{rights}");

        let d = tempfile::tempdir().unwrap();
        // Git answers only about the person: in this folder it would fail, and the text would be wrong.
        let fake = Fake::new(&[
            ("git config user.name", true, "Test Person\n"),
            ("git config user.email", true, "person@example.invalid\n"),
        ]);
        let closed = crate::test_util::Closed::new(d.path());
        let input = ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) };
        let c = run_checks(&input, &fake);
        drop(closed);
        let text = refused_text(d.path(), None, false);
        assert_eq!(texts(&c)[1], (CheckId::GitIdentity, CheckState::Good, "commits as Test Person"));
        assert_eq!(texts(&c)[4], (CheckId::StudioFolder, CheckState::Bad, text.as_str()));
        assert_eq!(texts(&c)[5], (CheckId::Remote, CheckState::Info, "Needs the studio folder."));
        assert!(c[4].blocks_start);
    }

    #[test]
    fn versions_and_the_system_runner() {
        assert_eq!(parse_version("git version 2.54.0").as_deref(), Some("2.54.0"));
        assert_eq!(parse_version("2.1.357 (Claude Code)\n").as_deref(), Some("2.1.357"));
        assert_eq!(parse_version("git version 2.39.5 (Apple Git-154)").as_deref(), Some("2.39.5"));
        assert_eq!(parse_version("no version here"), None);
        let runner = SystemRunner::default();
        assert!(runner.run("this-program-does-not-exist-sdp", &[]).is_none());
        assert!(runner.run("git", &["--version"]).unwrap().success);
        // A program that does not end is stopped.
        let quick = SystemRunner { timeout: Duration::from_millis(200) };
        let start = std::time::Instant::now();
        assert!(quick.run("sleep", &["5"]).is_none());
        assert!(start.elapsed() < Duration::from_secs(3));
        // A program that the started program started is stopped too.
        let d = tempfile::tempdir().unwrap();
        let pid_file = d.path().join("pid");
        let script = format!("sleep 30 & echo $! > '{}'; wait", pid_file.display());
        assert!(SystemRunner { timeout: Duration::from_secs(1) }.run("sh", &["-c", &script]).is_none());
        let pid = std::fs::read_to_string(pid_file).unwrap().trim().to_string();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!runner.run("/bin/kill", &["-0", &pid]).unwrap().success, "a process stayed behind");
    }

    #[test]
    fn a_cli_given_as_a_path_shows_the_path() {
        let fake = Fake::new(&[("/opt/tools/claude --version", true, "2.1.357 (Claude Code)\n")]);
        let checks =
            run_checks(&ChecksInput { claude_program: "/opt/tools/claude", studio: None, agents: Ok((1, 0)) }, &fake);
        assert_eq!(
            texts(&checks)[2],
            (CheckId::ClaudeCli, CheckState::Good, "Claude CLI 2.1.357 at /opt/tools/claude")
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_child_that_keeps_the_output_open_does_not_hide_the_answer() {
        let d = tempfile::tempdir().unwrap();
        let (script, pid_file) = (d.path().join("cli.sh"), d.path().join("pid"));
        std::fs::write(&script, format!("sleep 30 &\necho $! > '{}'\necho 2.1.357\n", pid_file.display())).unwrap();
        let runner = SystemRunner::default();
        let start = Instant::now();
        let out = runner.run("sh", &[script.to_str().unwrap()]).expect("an answer");
        assert!(start.elapsed() < Duration::from_secs(4));
        assert_eq!((out.success, out.stdout.as_str()), (true, "2.1.357\n"));
        let pid = std::fs::read_to_string(pid_file).unwrap().trim().to_string();
        std::thread::sleep(Duration::from_millis(100));
        assert!(!runner.run("/bin/kill", &["-0", &pid]).unwrap().success, "a process stayed behind");
    }

    #[cfg(unix)]
    #[test]
    fn a_cli_that_does_not_answer_is_not_a_missing_cli() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let script = d.path().join("claude");
        std::fs::write(&script, "#!/bin/sh\nexec sleep 30\n").unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        let check = claude_cli(script.to_str().unwrap(), &SystemRunner { timeout: Duration::from_millis(500) });
        assert_eq!(
            (check.state, check.blocks_start, check.text.as_str()),
            (CheckState::Bad, true, "The Claude CLI did not answer. Check again.")
        );
    }
}
