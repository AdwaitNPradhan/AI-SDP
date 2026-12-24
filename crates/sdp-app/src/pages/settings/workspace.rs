//! What the workspace does for the settings: a new engine after a change, and the count of commits to push.

use std::path::PathBuf;

use gpui_kit::*;

use crate::settings::Settings;
use crate::shell::store::SettingsStore;
use crate::views::workspace::Workspace;

pub enum WorkspaceEvent {
    /// The settings name another studio folder, agents folder or Claude program.
    /// The notice names what was changed by hand in the file.
    Restart { notice: Option<String> },
}

impl EventEmitter<WorkspaceEvent> for Workspace {}

/// The settings that the engine is built with.
pub type EngineKeys = (PathBuf, Option<PathBuf>, String);

fn keys(s: &Settings) -> EngineKeys {
    (s.studio_repo.clone(), s.agents_dir.clone(), s.prefs.claude_program.clone())
}

/// Why Push is off.
pub const ADD_REMOTE: &str = "Add a remote first.";

/// What a new engine gets from an edit by hand. None: the person made each change in the app.
fn by_hand_notice(built: &EngineKeys, now: &EngineKeys, file: &EngineKeys) -> Option<String> {
    let mut new = Vec::new();
    if built.0 != now.0 && now.0 == file.0 {
        new.push(format!("studio folder: {}", now.0.display()));
    }
    if built.1 != now.1 && now.1 == file.1 {
        let agents = now.1.as_ref().map_or("bundled with the app".to_string(), |p| p.display().to_string());
        new.push(format!("agents folder: {agents}"));
    }
    if built.2 != now.2 && now.2 == file.2 {
        new.push(format!("Claude program: {}", now.2));
    }
    let new = (!new.is_empty()).then(|| new.join(", "))?;
    Some(format!("The settings file was changed by hand, so the engine started again. New {new}."))
}

pub fn push_label(unpushed: usize) -> String {
    if unpushed == 0 { "Push to team".to_string() } else { format!("Push to team ({unpushed})") }
}

impl Workspace {
    /// Call it when the engine is new: the settings of now are the settings of the engine.
    pub fn watch_restart(&mut self, cx: &mut Context<Self>) {
        self.built_with = Some(keys(SettingsStore::settings(cx)));
        cx.observe_global::<SettingsStore>(|ws, cx| ws.restart_if_changed(cx)).detach();
        // A change from a file that was edited by hand waits for the runs to end.
        cx.observe_self(|ws, cx| ws.restart_if_changed(cx)).detach();
    }

    fn restart_if_changed(&mut self, cx: &mut Context<Self>) {
        let now = keys(SettingsStore::settings(cx));
        if self.built_with.as_ref().is_none_or(|built| *built == now) || self.restart_block(cx).is_some() {
            return;
        }
        let file = cx.global_mut::<SettingsStore>().by_hand.take();
        let built = self.built_with.take();
        let notice = built.zip(file).and_then(|(built, file)| by_hand_notice(&built, &now, &keys(&file)));
        cx.emit(WorkspaceEvent::Restart { notice });
    }

    /// Why a new engine cannot be built now.
    pub fn restart_block(&self, cx: &App) -> Option<String> {
        let live = self.engine.live_run_ids().len();
        if live == 1 {
            return Some("Wait for the 1 live run to end, or stop it first.".to_string());
        }
        if live > 1 {
            return Some(format!("Wait for the {live} live runs to end, or stop them first."));
        }
        // They start by themselves at the reset, and only this engine knows them.
        match self.engine.waiting_runs() {
            0 => {}
            1 => return Some("Wait for the 1 waiting run, or cancel it in its stage first.".to_string()),
            n => return Some(format!("Wait for the {n} waiting runs, or cancel them in their stages first.")),
        }
        self.typed_work(cx)
    }

    /// Typed work that only this window has, and what to do with it. Each part of the window knows its own.
    fn typed_work(&self, cx: &App) -> Option<String> {
        let name = |slug: &str| {
            let project = self.projects.iter().find(|p| p.config.slug == slug);
            project.map_or(slug, |p| &p.config.name).to_string()
        };
        if let Some(at) = self.composer.read(cx).unsent(cx) {
            let (name, stage) = (name(&at.project), at.stage.label());
            return Some(format!("Send or clear the draft in {name} · {stage} first. A restart would lose it."));
        }
        let thread = self.thread.read(cx);
        if let Some((slug, stage)) = thread.cards().read(cx).unsent(cx) {
            let (name, stage) = (name(&slug), stage.label());
            return Some(format!("Send or clear your answers in {name} · {stage} first. A restart would lose them."));
        }
        if let Some(slug) = thread.table().read(cx).unsaved(cx) {
            let list = format!("the feature list of {}", name(slug));
            return Some(format!("Save or discard your changes to {list} first. A restart would lose them."));
        }
        if self.kept_form.as_ref().is_some_and(|form| form.read(cx).has_text(cx)) {
            let text = "Create or cancel the new project first. A restart would lose the text of its form.";
            return Some(text.to_string());
        }
        let (slug, stage) = self.unused_reason(cx)?;
        let (name, stage) = (name(slug), stage.label());
        Some(format!("Unlock {name} · {stage}, or clear your reason there first. A restart would lose it."))
    }

    /// Also reads if there is a remote. Git runs off the UI thread. A newer count drops the older one.
    pub fn count_unpushed(&mut self, cx: &mut Context<Self>) {
        let engine = self.engine.clone();
        let count = cx.background_spawn(async move {
            let root = engine.studio_root();
            (sdp_agents::unpushed_count(root), matches!(sdp_agents::remote_url(root), Ok(None)))
        });
        self.counting = Some(cx.spawn(async move |this, cx| {
            let count = count.await;
            let _ = this.update(cx, |ws, cx| {
                (ws.unpushed, ws.no_remote) = count;
                cx.notify();
            });
        }));
    }
}
