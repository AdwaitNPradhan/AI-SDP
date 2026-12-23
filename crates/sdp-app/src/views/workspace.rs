//! The main window: sidebar on the left, the selected stage on the right.

use std::sync::Arc;

use gpui_kit::component::v_flex;
use gpui_kit::*;
use sdp_agents::{Engine, EngineUpdate, ProjectSummary};
use sdp_core::StageKind;

use super::new_project::{NewProjectEvent, NewProjectForm};
use super::sidebar::render_sidebar;
use crate::theme::Tokens;

pub struct Workspace {
    pub engine: Arc<Engine>,
    pub projects: Vec<ProjectSummary>,
    pub selected: Option<(String, StageKind)>,
    pub new_project: Option<Entity<NewProjectForm>>,
    pub notice: Option<String>,
    _subs: Vec<Subscription>,
}

impl Workspace {
    pub fn new(engine: Arc<Engine>, _cx: &mut Context<Self>) -> Workspace {
        let mut ws =
            Workspace { engine, projects: vec![], selected: None, new_project: None, notice: None, _subs: vec![] };
        ws.reload();
        ws.selected = ws.projects.first().map(|p| (p.config.slug.clone(), StageKind::Discuss));
        ws
    }

    fn reload(&mut self) {
        match self.engine.list_projects() {
            Ok(projects) => self.projects = projects,
            Err(e) => self.notice = Some(format!("Could not read the studio repo: {e}")),
        }
    }

    pub fn apply_updates(&mut self, updates: Vec<EngineUpdate>, _cx: &mut Context<Self>) {
        let mut reload = false;
        for u in updates {
            match u {
                EngineUpdate::ProjectsChanged | EngineUpdate::Stage { .. } => reload = true,
                EngineUpdate::Notice(text) => self.notice = Some(text),
                EngineUpdate::Thread { .. } | EngineUpdate::Run { .. } => {}
            }
        }
        if reload {
            self.reload();
        }
    }

    pub fn select(&mut self, slug: String, stage: StageKind, cx: &mut Context<Self>) {
        self.new_project = None;
        self.selected = Some((slug, stage));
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
        let name = self.projects.iter().find(|p| p.config.slug == *slug).map_or(slug.clone(), |p| p.config.name.clone());
        v_flex()
            .size_full()
            .p_4()
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(format!("{name} · {}", stage.label())))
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
            .child(div().flex().flex_1().min_h_0().child(render_sidebar(self, t, cx)).child(div().flex_1().min_w_0().child(main)))
            .children(self.notice.clone().map(|n| {
                div().px_3().py_1().border_t_1().border_color(t.border).text_xs().text_color(t.muted).child(n)
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::{NewProjectEvent, Workspace};
    use gpui_kit::TestAppContext;
    use sdp_agents::{Engine, EngineConfig};
    use sdp_core::{ProjectConfig, StageKind, StageStatus, Track};

    fn git(root: &std::path::Path, args: &[&str]) {
        assert!(std::process::Command::new("git").arg("-C").arg(root).args(args).status().unwrap().success());
    }

    #[gpui_kit::test]
    fn creating_a_project_selects_its_discuss_stage(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let rt = tokio::runtime::Runtime::new().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let studio = dir.path().join("studio");
        std::fs::create_dir_all(dir.path().join("agents")).unwrap();
        std::fs::create_dir_all(&studio).unwrap();
        git(&studio, &["init", "-q"]);
        git(&studio, &["config", "user.name", "Test Person"]);
        git(&studio, &["config", "user.email", "test@example.invalid"]);
        git(&studio, &["config", "commit.gpgsign", "false"]);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let cfg = EngineConfig {
            studio_root: studio.clone(),
            agents_dir: dir.path().join("agents"),
            max_parallel: 1,
            default_model: "opus".into(),
            claude_program: "claude".into(),
            run_timeout: std::time::Duration::from_secs(5),
            rt: rt.handle().clone(),
        };
        let engine = Engine::new(cfg, tx).unwrap();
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
        });
        let log = std::process::Command::new("git").arg("-C").arg(&studio).args(["log", "--format=%s"]).output().unwrap();
        assert!(String::from_utf8_lossy(&log.stdout).contains("Create project acme-crm"));
    }
}
