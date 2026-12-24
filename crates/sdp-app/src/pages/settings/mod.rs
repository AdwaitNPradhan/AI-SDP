//! Settings: the list of sections, the search and the rows. About is `pages/about.rs`.

mod fields;
#[cfg(test)]
mod tests;
mod view;
mod workspace;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;
use sdp_agents::{Engine, PushProblem, check_remote_url};

use fields::SECTIONS;
pub use fields::{Field, Folder};
pub use view::render_settings;
pub use workspace::{ADD_REMOTE, EngineKeys, WorkspaceEvent, push_label};

use crate::settings::{Settings, run_limits};
use crate::shell::checks::{self, Check, CheckId, ChecksInput, run_checks};
use crate::shell::pages::{Page, SettingsSection};
use crate::shell::store::SettingsStore;
use crate::theme;
use crate::views::workspace::Workspace;

const TEST_TIME: Duration = Duration::from_secs(15);

/// What the Studio section reads from git.
#[derive(Debug)]
pub struct StudioInfo {
    pub name: Option<String>,
    pub branch: Option<String>,
    /// The host of the remote, never its URL.
    pub remote: Option<String>,
    /// Git could not read the studio, so no value here means nothing.
    pub unread: bool,
}

impl StudioInfo {
    fn read(root: &Path) -> StudioInfo {
        let url = sdp_agents::remote_url(root);
        let unread = url.is_err();
        let remote = url.ok().flatten().map(|url| match check_remote_url(&url) {
            Ok(()) => sdp_agents::remote_host(&url).unwrap_or_else(|| "A folder on this Mac".to_string()),
            Err(_) => "A form that AI-SDP does not use".to_string(),
        });
        StudioInfo { name: sdp_agents::user_name(root), branch: sdp_agents::current_branch(root), remote, unread }
    }
}

pub struct SettingsPage {
    ws: WeakEntity<Workspace>,
    engine: Arc<Engine>,
    inputs: HashMap<Field, Entity<InputState>>,
    /// The text that the app put in each box. A box changes only when its saved value changes.
    put: HashMap<Field, String>,
    /// Why a change was not made, for each row label.
    errors: HashMap<&'static str, String>,
    pub search: Entity<InputState>,
    section_focus: [FocusHandle; SECTIONS.len()],
    pub studio: Option<StudioInfo>,
    pub remote_status: Option<String>,
    /// A git call on the remote runs. The buttons wait, so an old answer cannot replace a newer one.
    remote_busy: bool,
    /// The person clicked Remove. The row asks before the remote goes.
    asks_remove: bool,
    /// The number of the newest choice of an agents folder.
    folder_read: u64,
    /// The folders that the person chose and the app still reads. No path: the agents of the app.
    picked: Vec<(Folder, Option<PathBuf>)>,
    claude: Option<Vec<Check>>,
    cost: Option<String>,
    /// The number of the newest read of the page.
    read: u64,
    /// The number of the newest check of the Claude program.
    claude_read: u64,
    /// The number of calls on the remote. A read of the page from before one has old git facts.
    git_changes: u64,
    loaded: bool,
    deep_changed: bool,
    /// The box that had the focus when the window became inactive.
    left_open: Option<Field>,
    _subs: Vec<Subscription>,
}

impl SettingsPage {
    fn new(ws: &Entity<Workspace>, engine: Arc<Engine>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search settings"));
        let mut subs = vec![
            cx.observe_global::<SettingsStore>(|_, cx| cx.notify()),
            cx.observe(&search, |_, _, cx| cx.notify()),
            // The page reads again when the person comes back to it.
            cx.observe(ws, |this: &mut Self, ws, cx| {
                let open = matches!(ws.read(cx).page, Page::Settings(_));
                this.loaded &= open;
                this.asks_remove &= open;
                cx.notify();
            }),
        ];
        let mut inputs = HashMap::new();
        for field in Field::ALL {
            let input = cx.new(|cx| {
                let state = InputState::new(window, cx);
                if field == Field::Remote { state.placeholder("git@github.com:your-team/studio.git") } else { state }
            });
            subs.push(cx.subscribe_in(&input, window, move |this, _, ev: &InputEvent, window, cx| match ev {
                // A half typed URL or path must not be used: the remote and the Claude program do not save here.
                // The library sends a blur also when another app becomes active. The box keeps the focus then.
                InputEvent::PressEnter { .. } if field == Field::Remote => this.save_remote(window, cx),
                InputEvent::PressEnter { .. } => this.commit(field, cx),
                InputEvent::Blur
                    if !matches!(field, Field::Remote | Field::Claude)
                        && !this.inputs[&field].read(cx).focus_handle(cx).is_focused(window) =>
                {
                    this.commit(field, cx)
                }
                InputEvent::Blur if !matches!(field, Field::Remote | Field::Claude) => this.left_open = Some(field),
                _ => {}
            }));
            inputs.insert(field, input);
        }
        SettingsPage {
            ws: ws.downgrade(),
            engine,
            inputs,
            put: HashMap::new(),
            errors: HashMap::new(),
            search,
            section_focus: std::array::from_fn(|_| cx.focus_handle()),
            studio: None,
            remote_status: None,
            remote_busy: false,
            asks_remove: false,
            folder_read: 0,
            picked: vec![],
            claude: None,
            cost: None,
            read: 0,
            claude_read: 0,
            git_changes: 0,
            loaded: false,
            deep_changed: false,
            left_open: None,
            _subs: subs,
        }
    }

    #[cfg(test)]
    pub fn input(&self, field: Field) -> &Entity<InputState> {
        &self.inputs[&field]
    }

    #[cfg(test)]
    pub fn error(&self, label: &str) -> Option<&str> {
        self.errors.get(label).map(String::as_str)
    }

    #[cfg(test)]
    fn claude_lines(&self, cx: &App) -> Vec<String> {
        let (path, checks) = self.claude_texts(cx);
        path.into_iter().chain(checks.into_iter().map(|(text, _)| text)).collect()
    }

    /// Puts each saved value that changed into its box.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in Field::ALL.into_iter().filter(|f| *f != Field::Remote) {
            let now = field.show(SettingsStore::settings(cx));
            if self.put.get(&field) != Some(&now) {
                self.inputs[&field].update(cx, |s, cx| s.set_value(now.clone(), window, cx));
                self.errors.remove(field.label());
                self.put.insert(field, now);
            }
        }
    }

    /// A click that also activates the window can move the focus before the next frame. Then no blur comes.
    fn save_left_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.left_open.take_if(|_| window.is_window_active()) else { return };
        if !self.inputs[&field].read(cx).focus_handle(cx).is_focused(window) {
            cx.defer_in(window, move |this, _, cx| this.commit(field, cx));
        }
    }

    fn save(&mut self, label: &'static str, edit: impl FnOnce(&mut Settings), cx: &mut Context<Self>) -> bool {
        cx.notify();
        if let Err(e) = SettingsStore::change(cx, edit) {
            self.errors.insert(label, e);
            return false;
        }
        self.errors.remove(label);
        let settings = SettingsStore::settings(cx);
        let theme = settings.prefs.theme;
        self.engine.set_limits(run_limits(settings));
        theme::choose(theme, cx);
        true
    }

    /// A change that needs a new engine waits while runs are live or a message is not sent.
    fn blocked(&mut self, label: &'static str, cx: &mut Context<Self>) -> bool {
        let why = self.ws.upgrade().and_then(|ws| ws.read(cx).restart_block(cx));
        cx.notify();
        let Some(why) = why else { return false };
        self.errors.insert(label, why);
        true
    }

    /// The person pressed Enter in a box, or went to another part of the window.
    fn commit(&mut self, field: Field, cx: &mut Context<Self>) {
        let text = self.inputs[&field].read(cx).value().to_string();
        let label = field.label();
        cx.notify();
        if self.put.get(&field) == Some(&text) {
            self.errors.remove(label);
            return;
        }
        let mut probe = SettingsStore::settings(cx).clone();
        if let Err(rule) = field.set(&text, &mut probe) {
            self.errors.insert(label, rule.to_string());
            return;
        }
        if field == Field::Claude && self.blocked(label, cx) {
            return;
        }
        let deep = SettingsStore::settings(cx).prefs.level_models.deep.clone();
        // The rule passed above.
        if self.save(label, |s| _ = field.set(&text, s), cx) {
            self.deep_changed |= deep != SettingsStore::settings(cx).prefs.level_models.deep;
            self.put.remove(&field); // the box then shows the saved form
        }
    }

    /// `None`: the agents that ship with the app.
    pub fn use_folder(&mut self, folder: Folder, path: Option<PathBuf>, cx: &mut Context<Self>) {
        self.picked.retain(|(f, _)| *f != folder); // a newer choice, so the older one is void
        if self.blocked(folder.label(), cx) || (folder == Folder::Studio && path.is_none()) {
            return;
        }
        self.errors.remove(folder.label());
        self.picked.push((folder, path));
        self.check_folders(cx);
    }

    /// The engine does not open with a bad agents folder or a refused studio, so the app reads the folders
    /// before it saves them. A save starts the engine again and ends this page, so 1 check takes all choices.
    fn check_folders(&mut self, cx: &mut Context<Self>) {
        self.folder_read += 1;
        let (read, picked) = (self.folder_read, self.picked.clone());
        let work = cx.background_spawn(async move {
            let check = |(folder, path): (Folder, Option<PathBuf>)| {
                let checked = match (folder, &path) {
                    (Folder::Studio, Some(dir)) => checks::refusal(dir).map_or(Ok(()), Err),
                    (Folder::Agents, Some(dir)) => crate::agents::check_folder(dir),
                    (_, None) => Ok(()),
                };
                (folder, path, checked)
            };
            picked.into_iter().map(check).collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let checked = work.await;
            let _ = this.update(cx, |this, cx| {
                if read != this.folder_read {
                    return;
                }
                let picked = std::mem::take(&mut this.picked);
                for (folder, path, checked) in checked {
                    let label = folder.label();
                    match checked {
                        _ if !picked.contains(&(folder, path.clone())) => {}
                        Err(why) => _ = this.errors.insert(label, why),
                        // A run or typed work can be new since the check started.
                        Ok(()) if this.blocked(label, cx) => {}
                        Ok(()) => {
                            let set = |s: &mut Settings| match (folder, path) {
                                (Folder::Studio, Some(path)) => s.studio_repo = path,
                                (Folder::Studio, None) => {}
                                (Folder::Agents, path) => s.agents_dir = path,
                            };
                            this.save(label, set, cx);
                        }
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Asks for a folder, or with `None` for the Claude program.
    fn pick(&mut self, folder: Option<Folder>, cx: &mut Context<Self>) {
        let label = folder.map_or(Field::Claude.label(), Folder::label);
        if self.blocked(label, cx) {
            return;
        }
        let options =
            PathPromptOptions { files: folder.is_none(), directories: folder.is_some(), multiple: false, prompt: None };
        let rx = cx.prompt_for_paths(options);
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(mut paths))) = rx.await else { return };
            let Some(path) = paths.pop() else { return };
            let _ = this.update(cx, |this, cx| match folder {
                Some(folder) => this.use_folder(folder, Some(path), cx),
                None => {
                    // A run or a draft can be new since the dialog opened.
                    if !this.blocked(label, cx) {
                        let program = path.to_string_lossy().into_owned();
                        if this.save(label, |s| s.prefs.claude_program = program, cx) {
                            this.put.remove(&Field::Claude); // typed text that was not saved goes away
                        }
                    }
                }
            });
        })
        .detach();
    }

    /// Reads git, the cost and the Claude program, off the UI thread.
    fn load(&mut self, cx: &mut Context<Self>) {
        self.loaded = true;
        self.read += 1;
        let (read, git_changes) = (self.read, self.git_changes);
        self.cost = None;
        let engine = self.engine.clone();
        let git = cx.background_spawn(async move { StudioInfo::read(engine.studio_root()) });
        let engine = self.engine.clone();
        let cost = cx.background_spawn(async move { cost_text(&engine) });
        cx.spawn(async move |this, cx| {
            let (info, cost) = (git.await, cost.await);
            let _ = this.update(cx, |this, cx| {
                if read == this.read {
                    this.cost = Some(cost);
                    if git_changes == this.git_changes {
                        this.studio = Some(info);
                    }
                    cx.notify();
                }
            });
        })
        .detach();
        self.check_claude(cx);
        let _ = self.ws.update(cx, |ws, cx| ws.count_unpushed(cx));
    }

    fn check_claude(&mut self, cx: &mut Context<Self>) {
        let Some(runner) = self.ws.upgrade().and_then(|ws| ws.read(cx).runner.clone()) else { return };
        self.claude_read += 1;
        let (read, program) = (self.claude_read, checks::claude_program(cx));
        self.claude = None;
        let work = cx.background_spawn(async move {
            let program = program.to_string_lossy();
            let input = ChecksInput { claude_program: &program, studio: None, agents: Ok((0, 0)) };
            let mut results = run_checks(&input, runner.as_ref());
            results.retain(|c| matches!(c.id, CheckId::ClaudeCli | CheckId::ClaudeSignIn));
            results
        });
        cx.spawn(async move |this, cx| {
            let results = work.await;
            let _ = this.update(cx, |this, cx| {
                if read == this.claude_read {
                    this.claude = Some(results);
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Runs 1 git call on the remote, then reads the studio again. `done` gets the answer.
    fn on_remote<T: Send + 'static>(
        &mut self,
        window: &mut Window,
        call: impl FnOnce(&Path) -> T + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if std::mem::replace(&mut self.remote_busy, true) {
            return;
        }
        self.remote_status = Some("Checking…".to_string());
        let engine = self.engine.clone();
        let work = cx.background_spawn(async move {
            let answer = call(engine.studio_root());
            (answer, StudioInfo::read(engine.studio_root()))
        });
        cx.spawn_in(window, async move |this, cx| {
            let (answer, info) = work.await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.git_changes += 1;
                (this.studio, this.remote_busy, this.remote_status) = (Some(info), false, None);
                done(this, answer, window, cx);
                let _ = this.ws.update(cx, |ws, cx| ws.count_unpushed(cx));
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn save_remote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let label = Field::Remote.label();
        let url = self.inputs[&Field::Remote].read(cx).value().to_string();
        cx.notify();
        if let Err(e) = check_remote_url(&url) {
            self.errors.insert(label, e.to_string());
            return;
        }
        self.errors.remove(label);
        let typed = url.clone();
        self.on_remote(
            window,
            move |root| sdp_agents::set_remote(root, &url),
            move |this, saved, window, cx| match saved {
                Err(problem) => _ = this.errors.insert(label, remote_problem(&problem)),
                Ok(()) => this.inputs[&Field::Remote].update(cx, |s, cx| {
                    // Text that the person typed in the meantime stays.
                    if s.value().as_str() == typed {
                        s.set_value("", window, cx);
                    }
                }),
            },
            cx,
        );
    }

    pub fn test_remote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_remote(
            window,
            |root| sdp_agents::test_remote(root, TEST_TIME),
            |this, tested, _, _| {
                this.remote_status = Some(tested.map_or_else(|e| remote_problem(&e), |()| "Connected".to_string()));
            },
            cx,
        );
    }

    /// Opens or closes the question about Remove.
    fn ask_remove(&mut self, ask: bool, cx: &mut Context<Self>) {
        self.asks_remove = ask;
        if !ask {
            // The focus goes away with the buttons of the question.
            let _ = self.ws.update(cx, |ws, cx| {
                ws.refocus = true;
                cx.notify();
            });
        }
        cx.notify();
    }

    fn remove_remote(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask_remove(false, cx);
        self.on_remote(
            window,
            sdp_agents::remove_remote,
            |this, removed, _, _| {
                if removed.is_err() {
                    let why = "Could not remove the remote. Check the studio repo, then try again.";
                    this.errors.insert(Field::Remote.label(), why.to_string());
                }
            },
            cx,
        );
    }

    /// The person picked a section in the list.
    pub fn go_to(&mut self, section: SettingsSection, window: &mut Window, cx: &mut Context<Self>) {
        self.search.update(cx, |s, cx| s.set_value("", window, cx));
        // Not `open_page`: it takes the focus back to the window.
        let _ = self.ws.update(cx, |ws, cx| {
            ws.move_to(Page::Settings(section), ws.selected.clone(), ws.chat.clone(), cx);
            cx.notify();
        });
        if let Some(i) = SECTIONS.iter().position(|s| *s == section) {
            window.focus(&self.section_focus[i], cx);
        }
    }
}

/// The text of a git problem of the remote, with what to do.
fn remote_problem(problem: &PushProblem) -> String {
    match problem {
        PushProblem::Other(line) => format!("Could not use the remote: {line}. Check the URL, then try again."),
        PushProblem::SignIn => "Git could not sign in. Check your key or credential helper.".to_string(),
        PushProblem::Timeout => "The remote did not answer in time. Check the network, then try again.".to_string(),
        other => other.to_string(),
    }
}

/// Reads every thread: off the UI thread only.
fn cost_text(engine: &Engine) -> String {
    let Ok(days) = engine.cost_of_days(7) else {
        return "The cost could not be read. Check the studio folder.".to_string();
    };
    let (today, runs) = days.first().map_or((0.0, 0), |(_, cost, runs)| (*cost, *runs));
    let week: f64 = days.iter().map(|(_, cost, _)| cost).sum();
    let unit = if runs == 1 { "run" } else { "runs" };
    format!("Today about ${today:.2} · {runs} {unit}. Last 7 days about ${week:.2}.")
}
