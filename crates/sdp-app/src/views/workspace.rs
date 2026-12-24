//! The main window: sidebar on the left, the selected stage on the right.

use std::sync::Arc;

use gpui_kit::component::input::InputState;
use gpui_kit::component::v_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{AgentEvent, Engine, EngineUpdate, ProjectSummary, StageView};
use sdp_core::{StageKind, Step, StepAction, Summary, ThreadEntry};

use super::composer::{Composer, ComposerEvent};
use super::header::render_header;
use super::new_project::{NewProjectEvent, NewProjectForm};
use super::question_cards::QuestionCardsEvent;
use super::right_panel::render_right_panel;
use super::sidebar::render_sidebar;
use super::summary::{render_chips, render_sheet};
use super::thread::{ThreadEvent, ThreadView};
use crate::state::header_actions;
use crate::theme::Tokens;

actions!(sdp, [SendMessage, NextStage, PrevStage, ToggleRightPanel, CloseSheet]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-enter", SendMessage, None),
        KeyBinding::new("cmd-]", NextStage, None),
        KeyBinding::new("cmd-[", PrevStage, None),
        KeyBinding::new("cmd-i", ToggleRightPanel, None),
        KeyBinding::new("escape", CloseSheet, None),
    ]);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Confirm {
    Lock,
    Pass,
    Unlock,
}

pub struct Workspace {
    pub engine: Arc<Engine>,
    pub projects: Vec<ProjectSummary>,
    pub selected: Option<(String, StageKind)>,
    pub new_project: Option<Entity<NewProjectForm>>,
    pub notice: Option<String>,
    pub view: Option<StageView>,
    pub thread: Entity<ThreadView>,
    pub composer: Entity<Composer>,
    pub show_right: bool,
    pub confirm: Option<Confirm>,
    /// Why the person unlocks a stage; asked for before Unlock.
    pub unlock_reason: Entity<InputState>,
    pub push_status: Option<String>,
    /// The latest usage limit that the CLI reported, for the top bar.
    limit: Option<sdp_core::LimitStatus>,
    /// The cost of today's runs in the open project; read only while the CLI reports no limit share.
    today_cost: f64,
    /// What to do next in the shown stage.
    pub steps: Vec<Step>,
    /// Where the open project stands; read while the sheet is open.
    pub summary: Option<Summary>,
    pub me: WeakEntity<Workspace>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl Workspace {
    pub fn new(engine: Arc<Engine>, window: &mut Window, cx: &mut Context<Self>) -> Workspace {
        let thread = cx.new(|cx| ThreadView::new(engine.clone(), cx));
        let composer = cx.new(|cx| Composer::new(engine.clone(), window, cx));
        let sub = cx.subscribe(&composer, |this, _, ev: &ComposerEvent, cx| {
            let ComposerEvent::Notice(text) = ev;
            this.notice = Some(text.clone());
            cx.notify();
        });
        let cards = thread.read(cx).cards();
        let cards_sub = cx.subscribe(&cards, |this, _, ev: &QuestionCardsEvent, cx| {
            if let QuestionCardsEvent::Notice(text) = ev {
                this.notice = Some(text.clone());
                cx.notify();
            }
        });
        let thread_sub = cx.subscribe(&thread, |this, _, ev: &ThreadEvent, cx| {
            let ThreadEvent::Retry(run_id) = ev;
            this.retry_run(run_id, cx);
        });
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let mut ws = Workspace {
            engine,
            projects: vec![],
            selected: None,
            new_project: None,
            notice: None,
            view: None,
            thread,
            composer,
            show_right: false,
            confirm: None,
            unlock_reason: cx.new(|cx| {
                InputState::new(window, cx).placeholder("Why unlock? For example: the client added a feature.")
            }),
            push_status: None,
            limit: None,
            today_cost: 0.0,
            steps: vec![],
            summary: None,
            focus,
            me: cx.weak_entity(),
            _subs: vec![sub, cards_sub, thread_sub],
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
                let enabled = header_actions(&view.state, view.next_state.as_ref(), 0).composer;
                let open = view.review.iter().flat_map(|r| &r.questions).filter(|q| !view.answered.contains(&q.id));
                let (questions, web) = (open.cloned().collect(), view.web_answers.clone());
                self.thread.update(cx, |th, cx| {
                    th.set_place(slug.clone(), stage);
                    if let Some(items) = items {
                        th.set_items(items, cx);
                    }
                    th.set_context(bar, (researched.min(features), features), cx);
                    th.set_questions(questions, web, enabled, cx);
                });
                self.composer.update(cx, |c, cx| c.set_target(Some((slug.clone(), stage)), enabled, cx));
                self.view = Some(view);
                if self.limit.as_ref().and_then(|l| l.used_pct).is_none() {
                    self.today_cost = self.engine.cost_today(&slug).unwrap_or(0.0);
                }
            }
            Err(e) => self.notice = Some(format!("Could not read {slug}: {e}")),
        }
        self.refresh_steps();
    }

    /// The chips, and the sheet when it is open.
    fn refresh_steps(&mut self) {
        let Some((slug, stage)) = &self.selected else { return };
        self.steps = self.engine.next_steps(slug, *stage).unwrap_or_default();
        if self.summary.is_some() {
            self.summary = self.engine.summary(slug).ok();
        }
    }

    pub fn set_summary_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.summary = None;
        if open && let Some((slug, _)) = &self.selected {
            match self.engine.summary(slug) {
                Ok(s) => self.summary = Some(s),
                Err(e) => self.notice = Some(format!("Could not read the summary: {e}")),
            }
        }
        cx.notify();
    }

    /// The person clicked a step, in the chips or in the Summary. Lock and Pass still ask first.
    pub fn run_step(&mut self, action: StepAction, cx: &mut Context<Self>) {
        let Some((slug, _)) = self.selected.clone() else { return };
        let summary = self.summary.take();
        match action {
            StepAction::AnswerQuestions | StepAction::CheckWebAnswers => {
                self.go_to(&slug, StageKind::Discuss, cx);
                self.thread.update(cx, |th, cx| th.scroll_to_questions(cx));
            }
            StepAction::Rescore => {
                if let Err(e) = self.engine.rescore(&slug, StageKind::Discuss) {
                    self.notice = Some(format!("The new score did not start: {e}"));
                }
            }
            StepAction::RetryRun(run_id) => {
                // The Summary speaks of the active stage; the chips speak of the shown one.
                if let Some(s) = summary {
                    self.go_to(&slug, s.active, cx);
                }
                self.retry_run(&run_id, cx);
            }
            StepAction::Lock(stage) => {
                self.go_to(&slug, stage, cx);
                self.confirm = Some(Confirm::Lock);
            }
            StepAction::Pass(stage) => {
                self.go_to(&slug, stage, cx);
                self.confirm = Some(Confirm::Pass);
            }
            StepAction::OpenStage(stage) => self.select(slug, stage, cx),
            _ => self.summary = summary,
        }
        cx.notify();
    }

    fn retry_run(&mut self, run_id: &str, cx: &mut Context<Self>) {
        let Some((slug, stage)) = &self.selected else { return };
        if let Err(e) = self.engine.retry_run(slug, *stage, run_id) {
            self.notice = Some(format!("The run did not start again: {e}"));
        }
        cx.notify();
    }

    /// Opens the stage of a run and scrolls to its card.
    pub fn show_run(&mut self, project: &str, stage: StageKind, run_id: &str, cx: &mut Context<Self>) {
        self.summary = None;
        self.go_to(project, stage, cx);
        self.thread.update(cx, |th, cx| th.scroll_to_run(run_id, cx));
        cx.notify();
    }

    fn go_to(&mut self, project: &str, stage: StageKind, cx: &mut Context<Self>) {
        if !self.is_selected(project, stage) {
            self.select(project.to_string(), stage, cx);
        }
    }

    #[cfg(test)]
    pub fn right_panel_open(&self) -> bool {
        self.show_right
    }

    pub fn toggle_right_panel(&mut self, cx: &mut Context<Self>) {
        self.show_right = !self.show_right;
        cx.notify();
    }

    /// What the header says about the gate of the shown stage.
    #[cfg(test)]
    pub fn gate_text(&self) -> Option<String> {
        self.view.as_ref().filter(|v| !v.gate.checks.is_empty()).map(|v| super::parts::gate_text(&v.gate))
    }

    /// "Project · Stage" for the top bar.
    pub fn title(&self) -> Option<String> {
        let (slug, stage) = self.selected.as_ref()?;
        let name = self.projects.iter().find(|p| &p.config.slug == slug).map_or(slug.as_str(), |p| &p.config.name);
        Some(format!("{name} · {}", stage.label()))
    }

    /// The usage note of the top bar, and whether it needs attention.
    pub fn usage_note(&self) -> Option<(String, bool)> {
        crate::state::usage_note(self.limit.as_ref(), self.today_cost)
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
        let (mut reload, mut refresh, mut steps) = (false, false, false);
        let open = self.selected.as_ref().map(|(slug, _)| slug.clone());
        for u in updates {
            match u {
                EngineUpdate::ProjectsChanged => reload = true,
                EngineUpdate::Stage { project, stage, .. } => {
                    reload = true;
                    steps |= open.as_ref() == Some(&project);
                    refresh |= self.is_selected(&project, stage);
                }
                EngineUpdate::Notice(text) => self.notice = Some(text),
                EngineUpdate::Thread { project, stage, chat, entry } => {
                    steps |= open.as_ref() == Some(&project) && !matches!(entry, ThreadEntry::Person { .. });
                    if chat.is_none() && self.is_selected(&project, stage) {
                        refresh |= matches!(entry, ThreadEntry::RunEnded { .. });
                        self.thread.update(cx, |th, cx| th.on_entry(entry, cx));
                    } else if let ThreadEntry::RunEnded { run_id, status, text, .. } = entry {
                        self.thread.update(cx, |th, _| th.forget_live(&run_id, status, &text));
                    }
                }
                EngineUpdate::Run { project, run_id, event, .. } => {
                    // A waiting run became a running one.
                    steps |= open.as_ref() == Some(&project) && matches!(event, AgentEvent::Spawned { .. });
                    self.thread.update(cx, |th, cx| th.on_run_event(&run_id, event, cx));
                }
            }
        }
        self.limit = self.engine.limit();
        if reload {
            self.reload();
        }
        if refresh {
            self.refresh_view(false, cx);
        } else if steps {
            self.refresh_steps();
            cx.notify();
        }
    }

    pub fn set_confirm(&mut self, confirm: Option<Confirm>, cx: &mut Context<Self>) {
        self.confirm = confirm;
        cx.notify();
    }

    /// The person said yes to Lock, Pass or Unlock.
    pub fn confirmed(&mut self, what: Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm = None;
        let Some((slug, stage)) = self.selected.clone() else { return };
        match what {
            Confirm::Lock => match self.engine.lock(&slug, stage) {
                Ok(_) => self.refresh_view(false, cx),
                Err(e) => self.notice = Some(format!("Could not lock: {e}")),
            },
            Confirm::Pass => match self.engine.pass_to_next(&slug, stage) {
                Ok(next) => {
                    self.reload();
                    self.select(slug, next, cx);
                }
                Err(e) => self.notice = Some(format!("Could not pass on: {e}")),
            },
            Confirm::Unlock => {
                let reason = self.unlock_reason.read(cx).value().to_string();
                match self.engine.reopen(&slug, stage, &reason) {
                    Ok(_) => {
                        self.unlock_reason.update(cx, |s, cx| s.set_value("", window, cx));
                        self.reload();
                        self.refresh_view(false, cx);
                    }
                    Err(e) => {
                        // Keep the question open so the person can fix the reason.
                        self.confirm = Some(Confirm::Unlock);
                        self.notice = Some(format!("Could not unlock: {e}"));
                    }
                }
            }
        }
        cx.notify();
    }

    /// Pushing waits on the network, so it runs off the UI thread.
    pub fn push_to_team(&mut self, cx: &mut Context<Self>) {
        self.push_status = Some("Pushing…".to_string());
        let engine = self.engine.clone();
        let task = cx.background_spawn(async move { engine.push_to_team() });
        cx.spawn(async move |this, cx| {
            let status = match task.await {
                Ok(sdp_agents::PushOutcome::Pushed) => "Pushed to the team.".to_string(),
                Ok(sdp_agents::PushOutcome::NoRemote) => {
                    "Not pushed: the studio repo has no remote. Run git remote add origin <url> in it.".to_string()
                }
                Err(e) => format!("Push failed: {e}"),
            };
            let _ = this.update(cx, |this, cx| {
                this.push_status = Some(status);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn step_stage(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone() else { return };
        if let Some(next) = if forward { stage.next() } else { stage.prev() } {
            self.select(slug, next, cx);
        }
    }

    pub fn select(&mut self, slug: String, stage: StageKind, cx: &mut Context<Self>) {
        self.new_project = None;
        self.confirm = None;
        self.summary = None;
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

    fn render_main(&mut self, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
        if let Some(form) = &self.new_project {
            return div().size_full().child(form.clone()).into_any_element();
        }
        let Some((slug, stage)) = &self.selected else {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .text_color(t.mute)
                .child("Click + Project to start.")
                .into_any_element();
        };
        let (slug, stage) = (slug.clone(), *stage);
        let bar = self.projects.iter().find(|p| p.config.slug == slug).map_or(80, |p| p.config.score_bar);
        let sheet = self.summary.clone().map(|s| render_sheet(self, &s, &slug, bar, t, cx));
        let chips = render_chips(self, t, cx);
        let center = v_flex()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(render_header(self, &slug, stage, t, cx))
            .child(div().flex_1().min_h_0().child(self.thread.clone()))
            .children(chips)
            .child(self.composer.clone())
            .children(sheet);
        div()
            .flex()
            .size_full()
            .child(center)
            .when(self.show_right, |d| d.child(render_right_panel(self, &slug, stage, t, cx)))
            .into_any_element()
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Tokens::get(cx);
        let main = self.render_main(t, cx);
        v_flex()
            .size_full()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SendMessage, window, cx| {
                this.composer.update(cx, |c, cx| c.send(window, cx));
            }))
            .on_action(cx.listener(|this, _: &NextStage, _, cx| this.step_stage(true, cx)))
            .on_action(cx.listener(|this, _: &PrevStage, _, cx| this.step_stage(false, cx)))
            .on_action(cx.listener(|this, _: &ToggleRightPanel, _, cx| this.toggle_right_panel(cx)))
            .on_action(cx.listener(|this, _: &CloseSheet, _, cx| match this.summary {
                Some(_) => this.set_summary_open(false, cx),
                None => cx.propagate(),
            }))
            .bg(t.bg)
            .text_color(t.ink)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(render_sidebar(self, t, cx))
                    .child(div().flex_1().min_w_0().child(main)),
            )
            .children(
                self.notice.clone().map(|n| div().px_6().py_1p5().bg(t.warn_bg).text_xs().text_color(t.warn).child(n)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{Confirm, NewProjectEvent, Workspace};
    use gpui_kit::TestAppContext;
    use sdp_core::{ProjectConfig, StageKind, StageStatus, StepAction, Track};

    #[gpui_kit::test]
    fn creating_a_project_selects_its_discuss_stage(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let te = crate::test_util::test_engine();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.open_new_project(window, cx)));
        let form = ws.read_with(cx, |ws, _| ws.new_project.clone().unwrap());
        let project = ProjectConfig::new("Acme CRM", "Acme", Track::Fixed);
        form.update(cx, |_, cx| cx.emit(NewProjectEvent::Create(project)));
        ws.read_with(cx, |ws, _| {
            assert!(ws.new_project.is_none());
            assert_eq!(ws.selected, Some(("acme-crm".to_string(), StageKind::Discuss)));
            assert_eq!(ws.projects.len(), 1);
            assert_eq!(ws.projects[0].stages[0].1.status, StageStatus::Active);
            assert_eq!(ws.view.as_ref().unwrap().gate.checks.len(), 3);
        });
        let studio = te.dir.path().join("studio");
        let log =
            std::process::Command::new("git").arg("-C").arg(&studio).args(["log", "--format=%s"]).output().unwrap();
        assert!(String::from_utf8_lossy(&log.stdout).contains("Create project acme-crm"));
    }

    fn with_project(
        cx: &mut TestAppContext,
    ) -> (crate::test_util::TestEngine, gpui_kit::Entity<Workspace>, &mut gpui_kit::VisualTestContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::bind_keys(cx);
        });
        let te = crate::test_util::test_engine();
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        (te, ws, cx)
    }

    #[gpui_kit::test]
    fn keys_move_between_stages_and_toggle_the_panel(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        cx.dispatch_action(super::NextStage);
        ws.read_with(cx, |ws, _| assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::Discuss.next().unwrap()));
        cx.dispatch_action(super::PrevStage);
        cx.dispatch_action(super::PrevStage);
        ws.read_with(cx, |ws, _| assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::Discuss));
        cx.dispatch_action(super::ToggleRightPanel);
        ws.read_with(cx, |ws, _| assert!(ws.right_panel_open()));
    }

    #[gpui_kit::test]
    fn question_cards_show_only_open_questions(cx: &mut TestAppContext) {
        use sdp_core::{CriterionScore, FeatureBrief, PlanReview, Question, RUBRIC};
        let (te, ws, cx) = with_project(cx);
        let question = |id: &str| Question {
            id: id.into(),
            text: format!("Question {id}?"),
            criterion: "goal".into(),
            gain: 3,
            options: vec!["Yes".into(), "No".into()],
            web: false,
        };
        let review = PlanReview {
            summary: "A CRM.".into(),
            criteria: RUBRIC
                .iter()
                .map(|(id, _, _)| CriterionScore { id: id.to_string(), score: 60, reason: "thin".into() })
                .collect(),
            questions: vec![question("r1-q1"), question("r1-q2")],
            features: vec![FeatureBrief { name: "Login".into(), summary: "Email login".into() }],
        };
        let stage = te.dir.path().join("studio/projects/acme-crm/stages").join(StageKind::Discuss.dir_name());
        std::fs::create_dir_all(stage.join("artifacts")).unwrap();
        std::fs::create_dir_all(stage.join("inputs")).unwrap();
        std::fs::write(stage.join("artifacts/plan-review.json"), serde_json::to_vec(&review).unwrap()).unwrap();
        std::fs::write(stage.join("inputs/answers.md"), "## Round 2\n- Q (goal, r1-q1): Question r1-q1?\n  A: Yes\n")
            .unwrap();
        let state = te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap().state;
        let update = sdp_agents::EngineUpdate::Stage { project: "acme-crm".into(), stage: StageKind::Discuss, state };
        ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, cx| assert_eq!(ws.thread.read(cx).cards().read(cx).open_ids(), ["r1-q2"]));
        // The chips and the Summary count the same open question.
        ws.read_with(cx, |ws, _| assert_eq!(labels(ws), ["Answer 1 question", "Re-score"]));
        ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.summary.as_ref().unwrap().waiting_on_you, ["1 question"]));
        ws.update(cx, |ws, cx| ws.run_step(StepAction::AnswerQuestions, cx));
        ws.read_with(cx, |ws, _| assert!(ws.summary.is_none(), "the sheet closes, so the cards show"));
        // Another stage has no question cards.
        cx.dispatch_action(super::NextStage);
        ws.read_with(cx, |ws, cx| assert!(ws.thread.read(cx).cards().read(cx).is_empty()));
    }

    fn labels(ws: &Workspace) -> Vec<&str> {
        ws.steps.iter().map(|s| s.label.as_str()).collect()
    }

    #[gpui_kit::test]
    fn a_step_goes_to_its_stage_and_lock_asks_first(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        cx.dispatch_action(super::NextStage);
        ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
        ws.update(cx, |ws, cx| ws.run_step(StepAction::Lock(StageKind::Discuss), cx));
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::Discuss);
            assert_eq!(ws.confirm, Some(Confirm::Lock));
            assert!(ws.summary.is_none());
        });
        let state = te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap().state;
        assert_eq!(state.status, StageStatus::Active, "a click alone locks nothing");
        ws.update(cx, |ws, cx| ws.run_step(StepAction::OpenStage(StageKind::FeatureLock), cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::FeatureLock));
        // A retry in the Summary is about the active stage, whatever stage is on screen.
        ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
        ws.update(cx, |ws, cx| ws.run_step(StepAction::RetryRun("r1".into()), cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::Discuss));
    }

    #[gpui_kit::test]
    fn retry_is_on_the_last_failed_run_only(cx: &mut TestAppContext) {
        use sdp_agents::EngineUpdate;
        use sdp_core::{RunPurpose, RunStatus, ThreadEntry};
        let (_te, ws, cx) = with_project(cx);
        let ts = chrono::Utc::now();
        let research = || RunPurpose::Research { feature: "Login".into() };
        let send = |cx: &mut gpui_kit::VisualTestContext, entry: ThreadEntry| {
            let update =
                EngineUpdate::Thread { project: "acme-crm".into(), stage: StageKind::Discuss, chat: None, entry };
            ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        };
        let offered = |cx: &mut gpui_kit::VisualTestContext| -> Vec<bool> {
            ws.read_with(cx, |ws, cx| {
                let th = ws.thread.read(cx);
                th.runs().map(|r| th.can_retry(r)).collect()
            })
        };
        send(cx, ThreadEntry::run_started(ts, "r1", "researcher", research()));
        assert_eq!(offered(cx), [false], "a live run");
        send(cx, ThreadEntry::run_ended(ts, "r1", RunStatus::Failed, "no network", None));
        assert_eq!(offered(cx), [true]);
        send(cx, ThreadEntry::run_started(ts, "r2", "researcher", research()));
        send(cx, ThreadEntry::run_ended(ts, "r2", RunStatus::Interrupted, "closed", None));
        assert_eq!(offered(cx), [false, true]);
        // The run is not on disk, so the engine refuses, and the person reads why.
        ws.update(cx, |ws, cx| ws.run_step(StepAction::RetryRun("r2".into()), cx));
        ws.read_with(cx, |ws, _| assert!(ws.notice.as_ref().unwrap().contains("did not start again")));
    }

    #[gpui_kit::test]
    fn the_open_summary_follows_a_stage_that_is_not_on_screen(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        cx.dispatch_action(super::NextStage);
        ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
        let state = sdp_core::StageState { status: StageStatus::Locked, ..Default::default() };
        sdp_core::Studio::open(&te.dir.path().join("studio"))
            .unwrap()
            .write_stage("acme-crm", StageKind::Discuss, &state)
            .unwrap();
        let update = sdp_agents::EngineUpdate::Stage { project: "acme-crm".into(), stage: StageKind::Discuss, state };
        ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.summary.as_ref().unwrap().stages[0].status, StageStatus::Locked);
        });
    }

    #[gpui_kit::test]
    fn escape_closes_the_summary(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.update(cx, |ws, cx| ws.set_summary_open(true, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.summary.as_ref().unwrap().stages.len(), 6));
        cx.simulate_keystrokes("escape");
        ws.read_with(cx, |ws, _| assert!(ws.summary.is_none()));
    }

    /// The level choice is for 1 message, and a message to the critic cannot change the level.
    #[gpui_kit::test]
    fn level_choice_is_for_one_message_and_not_for_the_critic(cx: &mut TestAppContext) {
        use sdp_core::{Level, ModelChoice};
        let (_te, ws, cx) = with_project(cx);
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        let type_text = |cx: &mut gpui_kit::VisualTestContext, text: &str| {
            cx.update(|window, cx| composer.update(cx, |c, cx| c.set_text(text, window, cx)));
        };
        // No @name: the message goes to the critic, whose level is fixed.
        composer.read_with(cx, |c, _| assert_eq!(c.model_label(), "critic: Deep (fixed)"));
        type_text(cx, "@product-manager is the scope clear?");
        composer.read_with(cx, |c, _| assert_eq!(c.model_label(), "Auto"));
        composer.update(cx, |c, cx| c.choose_model(ModelChoice::Level(Level::Fast), cx));
        composer.read_with(cx, |c, _| assert_eq!(c.model_label(), "Fast"));
        // A message to the critic does not take the choice.
        type_text(cx, "Here is the plan");
        composer.read_with(cx, |c, _| {
            assert_eq!((c.model_label().as_str(), c.asked_model()), ("critic: Deep (fixed)", None))
        });
        type_text(cx, "@product-manager is the scope clear?");
        composer.read_with(cx, |c, _| assert_eq!(c.asked_model(), Some(ModelChoice::Level(Level::Fast))));
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        cx.run_until_parked();
        composer.read_with(cx, |c, _| assert_eq!(c.asked_model(), None, "the next message is Auto again"));
        // Another stage has no critic: every message is chat.
        cx.dispatch_action(super::NextStage);
        cx.run_until_parked();
        composer.read_with(cx, |c, _| assert_eq!(c.model_label(), "Auto"));
    }

    #[gpui_kit::test]
    fn right_panel_starts_closed(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.read_with(cx, |ws, _| assert!(!ws.right_panel_open()));
    }

    #[gpui_kit::test]
    fn header_shows_needs_line(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.read_with(cx, |ws, _| assert!(ws.gate_text().unwrap().starts_with("Needs: score 80")));
    }

    #[gpui_kit::test]
    fn send_posts_the_message_and_clears_the_box(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| {
            composer.update(cx, |c, cx| {
                c.input_for_test().update(cx, |s, cx| s.set_value("Here is the plan", window, cx));
                c.send(window, cx);
            })
        });
        assert_eq!(ws.read_with(cx, |ws, _| ws.notice.clone()), None);
        let text = composer.read_with(cx, |c, cx| c.input_for_test().read(cx).value().to_string());
        assert_eq!(text, "");
        let view = te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap();
        assert!(
            view.thread
                .iter()
                .any(|i| matches!(i, sdp_core::ThreadItem::Person { text, .. } if text == "Here is the plan"))
        );
    }

    #[gpui_kit::test]
    fn a_locked_stage_turns_the_composer_off(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.update(cx, |ws, cx| {
            let view = ws.view.as_mut().unwrap();
            view.state.status = StageStatus::Locked;
            let a = crate::state::header_actions(&view.state, view.next_state.as_ref(), 0);
            ws.composer.update(cx, |c, cx| c.set_target(Some(("acme-crm".into(), StageKind::Discuss)), a.composer, cx));
        });
        ws.read_with(cx, |ws, cx| assert!(!ws.composer.read(cx).enabled_for_test()));
    }

    #[gpui_kit::test]
    fn cmd_enter_in_the_box_sends_once(cx: &mut TestAppContext) {
        use gpui_kit::Focusable as _;
        let (te, ws, cx) = with_project(cx);
        let input = ws.read_with(cx, |ws, cx| ws.composer.read(cx).input_for_test());
        cx.update(|window, cx| {
            let handle = input.read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        });
        cx.simulate_input("Plan text");
        cx.simulate_keystrokes("cmd-enter");
        cx.run_until_parked();
        let view = te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap();
        let sent = view.thread.iter().filter(|i| matches!(i, sdp_core::ThreadItem::Person { .. })).count();
        assert_eq!(sent, 1);
    }
}
