//! The main window: sidebar on the left, the selected stage on the right.

use std::sync::Arc;

use gpui_kit::component::v_flex;
use gpui_kit::*;
use sdp_agents::{Engine, EngineUpdate, ProjectSummary, StageView};
use sdp_core::{StageKind, ThreadEntry};

use super::new_project::{NewProjectEvent, NewProjectForm};
use super::sidebar::render_sidebar;
use super::thread::ThreadView;
use crate::theme::Tokens;

pub struct Workspace {
    pub engine: Arc<Engine>,
    pub projects: Vec<ProjectSummary>,
    pub selected: Option<(String, StageKind)>,
    pub new_project: Option<Entity<NewProjectForm>>,
    pub notice: Option<String>,
    pub view: Option<StageView>,
    pub thread: Entity<ThreadView>,
    _subs: Vec<Subscription>,
}

impl Workspace {
    pub fn new(engine: Arc<Engine>, cx: &mut Context<Self>) -> Workspace {
        let thread = cx.new(|cx| ThreadView::new(engine.clone(), cx));
        let mut ws = Workspace {
            engine,
            projects: vec![],
            selected: None,
            new_project: None,
            notice: None,
            view: None,
            thread,
            _subs: vec![],
        };
        ws.reload();
        if let Some(p) = ws.projects.first() {
            ws.select(p.config.slug.clone(), StageKind::Discuss, cx);
        }
        ws
    }

    /// Reads the selected stage again. `with_thread` also rebuilds the thread rows from disk.
    fn refresh_view(&mut self, with_thread: bool, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone() else { return };
        match self.engine.stage_view(&slug, stage) {
            Ok(view) => {
                let bar = self.projects.iter().find(|p| p.config.slug == slug).map_or(80, |p| p.config.score_bar);
                let features = view.review.as_ref().map_or(0, |r| r.features.len());
                let researched = view.artifacts.iter().filter(|a| a.starts_with("research/")).count();
                let items = with_thread.then(|| view.thread.clone());
                self.thread.update(cx, |th, cx| {
                    if let Some(items) = items {
                        th.set_items(items, cx);
                    }
                    th.set_context(bar, (researched.min(features), features), cx);
                });
                self.view = Some(view);
            }
            Err(e) => self.notice = Some(format!("Could not read {slug}: {e}")),
        }
    }

    fn is_selected(&self, project: &str, stage: StageKind) -> bool {
        self.selected.as_ref().is_some_and(|(s, k)| s == project && *k == stage)
    }

    fn reload(&mut self) {
        match self.engine.list_projects() {
            Ok(projects) => self.projects = projects,
            Err(e) => self.notice = Some(format!("Could not read the studio repo: {e}")),
        }
    }

    pub fn apply_updates(&mut self, updates: Vec<EngineUpdate>, cx: &mut Context<Self>) {
        let (mut reload, mut refresh) = (false, false);
        for u in updates {
            match u {
                EngineUpdate::ProjectsChanged => reload = true,
                EngineUpdate::Stage { project, stage, .. } => {
                    reload = true;
                    refresh |= self.is_selected(&project, stage);
                }
                EngineUpdate::Notice(text) => self.notice = Some(text),
                EngineUpdate::Thread { project, stage, entry } => {
                    if self.is_selected(&project, stage) {
                        refresh |= matches!(entry, ThreadEntry::RunEnded { .. });
                        self.thread.update(cx, |th, cx| th.on_entry(entry, cx));
                    } else if let ThreadEntry::RunEnded { run_id, status, text, .. } = entry {
                        self.thread.update(cx, |th, _| th.forget_live(&run_id, status, &text));
                    }
                }
                EngineUpdate::Run { run_id, event, .. } => {
                    self.thread.update(cx, |th, cx| th.on_run_event(&run_id, event, cx));
                }
            }
        }
        if reload {
            self.reload();
        }
        if refresh {
            self.refresh_view(false, cx);
        }
    }

    pub fn select(&mut self, slug: String, stage: StageKind, cx: &mut Context<Self>) {
        self.new_project = None;
        self.selected = Some((slug, stage));
        self.refresh_view(true, cx);
        cx.notify();
    }

    pub fn open_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let form = cx.new(|cx| NewProjectForm::new(window, cx));
        let sub = cx.subscribe(&form, |this, form, event: &NewProjectEvent, cx| match event {
            NewProjectEvent::Cancel => {
                this.new_project = None;
                cx.notify();
            }
            NewProjectEvent::Create(cfg) => match this.engine.create_project(cfg.clone()) {
                Ok(()) => {
                    this.reload();
                    this.select(cfg.slug.clone(), StageKind::Discuss, cx);
                }
                Err(e) => form.update(cx, |f, cx| f.set_error(e.to_string(), cx)),
            },
        });
        self._subs.push(sub);
        self.new_project = Some(form);
        cx.notify();
    }

    fn render_main(&mut self, t: Tokens) -> AnyElement {
        if let Some(form) = &self.new_project {
            return div().size_full().child(form.clone()).into_any_element();
        }
        let Some((slug, stage)) = &self.selected else {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(t.muted)
                .child("Create a project to start: + Project.")
                .into_any_element();
        };
        let name =
            self.projects.iter().find(|p| p.config.slug == *slug).map_or(slug.clone(), |p| p.config.name.clone());
        v_flex()
            .size_full()
            .child(
                div()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(t.border)
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("{name} · {}", stage.label())),
            )
            .child(div().flex_1().min_h_0().child(self.thread.clone()))
            .into_any_element()
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let main = self.render_main(t);
        v_flex()
            .size_full()
            .bg(t.bg)
            .text_color(t.text)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(render_sidebar(self, t, cx))
                    .child(div().flex_1().min_w_0().child(main)),
            )
            .children(self.notice.clone().map(|n| {
                div().px_3().py_1().border_t_1().border_color(t.border).text_xs().text_color(t.muted).child(n)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{NewProjectEvent, Workspace};
    use gpui_kit::TestAppContext;
    use sdp_core::{ProjectConfig, StageKind, StageStatus, Track};

    #[gpui_kit::test]
    fn creating_a_project_selects_its_discuss_stage(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|_, cx| Workspace::new(engine, cx));
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.open_new_project(window, cx)));
        let form = ws.read_with(cx, |ws, _| ws.new_project.clone().unwrap());
        let project = ProjectConfig::new("Acme CRM", "Acme", Track::Fixed);
        form.update(cx, |_, cx| cx.emit(NewProjectEvent::Create(project)));
        ws.read_with(cx, |ws, _| {
            assert!(ws.new_project.is_none());
            assert_eq!(ws.selected, Some(("acme-crm".to_string(), StageKind::Discuss)));
            assert_eq!(ws.projects.len(), 1);
            assert_eq!(ws.projects[0].stages[0].1.status, StageStatus::Active);
            assert_eq!(ws.view.as_ref().unwrap().gate.checks.len(), 2);
        });
        let studio = te.dir.path().join("studio");
        let log =
            std::process::Command::new("git").arg("-C").arg(&studio).args(["log", "--format=%s"]).output().unwrap();
        assert!(String::from_utf8_lossy(&log.stdout).contains("Create project acme-crm"));
    }
}
