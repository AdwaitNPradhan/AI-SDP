//! What the workspace does for the settings: a new engine after a change, and the count of commits to push.

use std::path::PathBuf;

use gpui_kit::*;

use crate::shell::store::SettingsStore;
use crate::views::workspace::Workspace;

pub enum WorkspaceEvent {
    /// The settings name another studio folder, agents folder or Claude program.
    Restart,
}

impl EventEmitter<WorkspaceEvent> for Workspace {}

/// The settings that the engine is built with.
pub type EngineKeys = (PathBuf, Option<PathBuf>, String);

fn keys(cx: &App) -> EngineKeys {
    let s = SettingsStore::settings(cx);
    (s.studio_repo.clone(), s.agents_dir.clone(), s.prefs.claude_program.clone())
}

pub fn push_label(unpushed: usize) -> String {
    if unpushed == 0 { "Push to team".to_string() } else { format!("Push to team ({unpushed})") }
}

impl Workspace {
    /// Call it when the engine is new: the settings of now are the settings of the engine.
    pub fn watch_restart(&mut self, cx: &mut Context<Self>) {
        self.built_with = Some(keys(cx));
        cx.observe_global::<SettingsStore>(|ws, cx| ws.restart_if_changed(cx)).detach();
        // A change from a file that was edited by hand waits for the runs to end.
        cx.observe_self(|ws, cx| ws.restart_if_changed(cx)).detach();
    }

    fn restart_if_changed(&mut self, cx: &mut Context<Self>) {
        let changed = self.built_with.as_ref().is_some_and(|built| *built != keys(cx));
        if changed && self.restart_block(cx).is_none() {
            self.built_with = None;
            cx.emit(WorkspaceEvent::Restart);
        }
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
        let place = self.composer.read(cx).unsent(cx)?;
        let project = self.projects.iter().find(|p| p.config.slug == place.project);
        let name = project.map_or(place.project.as_str(), |p| &p.config.name);
        Some(format!("Send or clear the draft in {name} · {} first. A restart would lose it.", place.stage.label()))
    }

    /// Git runs off the UI thread. A newer count drops the older one.
    pub fn count_unpushed(&mut self, cx: &mut Context<Self>) {
        let engine = self.engine.clone();
        let count = cx.background_spawn(async move { sdp_agents::unpushed_count(engine.studio_root()) });
        self.counting = Some(cx.spawn(async move |this, cx| {
            let count = count.await;
            let _ = this.update(cx, |ws, cx| {
                ws.unpushed = count;
                cx.notify();
            });
        }));
    }
}
