//! The main window: sidebar on the left, the selected stage on the right.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::component::input::InputState;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use sdp_agents::{AgentEvent, Engine, EngineUpdate, PersonMessage, ProjectSummary, StageView};
use sdp_core::game::Progress;
use sdp_core::{
    ChatMeta, Memory, NeedItem, RowKey, RunPurpose, StageKind, StageStatus, Step, StepAction, Summary, ThreadEntry,
};

use super::achievements::{new_badges, toast_text};
use super::composer::{Composer, ComposerEvent};
use super::feature_table::FeatureTableEvent;
use super::header::render_header;
use super::new_project::{NewProjectEvent, NewProjectForm};
use super::office::{OfficeEvent, OfficePage};
use super::popups::Command;
use super::question_cards::QuestionCardsEvent;
use super::right_panel::render_right_panel;
use super::sidebar::render_sidebar;
use super::summary::{render_chips, render_sheet};
use super::thread::{ThreadEvent, ThreadView};
use super::viewer::{MAX_BYTES, Viewer, ask_text, render_viewer};
use crate::pages::about::{Checks, Runner};
use crate::pages::settings::{EngineKeys, SettingsPage};
use crate::pages::shortcuts_sheet::render_shortcuts_sheet;
use crate::shell::actions::on_page_actions;
use crate::shell::alerts::{AlertId, Alerts, capped_text, close_button, engine_alert, push_alert, render_alert_line};
use crate::shell::history::History;
use crate::shell::home_model::HomeModel;
use crate::shell::notifier::{Notifier, badge_note, push_note, render_notes_hint};
use crate::shell::pages::{Page, page_title, render_page};
use crate::shell::store::SettingsStore;
use crate::state::{LATER_STAGE, Place, header_actions, is_complete, open_args};
use crate::theme::Tokens;

pub use crate::shell::actions::{CloseSheet, NextStage, PrevStage, SendMessage, ToggleRightPanel, bind_keys};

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
    /// The open chat of the selected stage. None is Main.
    pub chat: Option<String>,
    /// The chats of the selected stage, Main first.
    pub chats: Vec<ChatMeta>,
    /// "From 2 chats…" is open: the picked chats, in the order of the clicks.
    pub picked: Option<Vec<String>>,
    /// The New project form on the screen.
    pub new_project: Option<Entity<NewProjectForm>>,
    /// The same form, also while it is closed. Only Create and Cancel empty it.
    pub kept_form: Option<Entity<NewProjectForm>>,
    pub notice: Option<String>,
    pub view: Option<StageView>,
    pub thread: Entity<ThreadView>,
    pub composer: Entity<Composer>,
    pub show_right: bool,
    pub confirm: Option<Confirm>,
    /// Why the person unlocks a stage, for each project and stage; asked for before Unlock.
    unlock_reasons: HashMap<(String, StageKind), Entity<InputState>>,
    pub push_status: Option<String>,
    /// The latest usage limit that the CLI reported, for the top bar.
    limit: Option<sdp_core::LimitStatus>,
    /// The cost of today's runs in the open project; read only while the CLI reports no limit share.
    today_cost: f64,
    /// What to do next in the shown stage.
    pub steps: Vec<Step>,
    /// Where the open project stands; read while the sheet is open.
    pub summary: Option<Summary>,
    pub page: Page,
    pub alerts: Alerts,
    pub notifier: Notifier,
    pub home: Entity<HomeModel>,
    pub office: Entity<OfficePage>,
    /// The checks of Settings › About, after the person asks for them.
    pub checks: Option<Entity<Checks>>,
    /// The Settings page, made at its first use.
    pub settings_page: Option<Entity<SettingsPage>>,
    /// Runs the check of the Claude program.
    pub runner: Option<Runner>,
    /// The settings of the engine. None: no restart is watched.
    pub built_with: Option<EngineKeys>,
    /// Commits that wait for a push. 0 also when the count is unknown.
    pub unpushed: usize,
    /// The studio repo has no remote, so there is nothing to push to. False also when that is unknown.
    pub no_remote: bool,
    pub counting: Option<Task<()>>,
    /// The newest check of the Claude CLI.
    pub claude_check: Option<Task<()>>,
    /// The sheet with the keyboard shortcuts is open.
    pub sheet_open: bool,
    /// Keeps Tab inside the sheet.
    pub sheet_focus: FocusHandle,
    /// The long text that the person opened with "Show more".
    pub shown_in_full: Option<String>,
    /// The next render takes the focus back to the window, or to the open sheet.
    pub refocus: bool,
    /// The app may not read the studio, and an alert says it.
    pub folder_refused: bool,
    /// XP, streak and badges; read again after each event that can change them.
    pub progress: Option<Progress>,
    /// The last read of the progress did not work.
    pub progress_failed: bool,
    /// Where the person was, for Back.
    pub history: History,
    /// The file in the wide pane, in place of the right panel.
    pub viewer: Option<Viewer>,
    /// The badges whose toast was shown. None: no toasts.
    seen_badges: Option<BTreeSet<String>>,
    reading: Option<Task<()>>,
    pub me: WeakEntity<Workspace>,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl Workspace {
    pub fn new(engine: Arc<Engine>, window: &mut Window, cx: &mut Context<Self>) -> Workspace {
        let thread = cx.new(|cx| ThreadView::new(engine.clone(), cx));
        let composer = cx.new(|cx| Composer::new(engine.clone(), window, cx));
        let sub = cx.subscribe(&composer, |this, _, ev: &ComposerEvent, cx| {
            match (ev, this.selected.clone()) {
                (ComposerEvent::Notice(text), _) => this.not_done(text, cx),
                (ComposerEvent::Sent, _) => this.notice = None,
                (ComposerEvent::Command(command), Some((slug, stage))) => this.run_command(command, &slug, stage, cx),
                (ComposerEvent::Opened(chat), Some((slug, stage))) => {
                    this.open_chat(slug, stage, Some(chat.clone()), cx)
                }
                _ => {}
            }
            cx.notify();
        });
        let cards = thread.read(cx).cards();
        let cards_sub = cx.subscribe(&cards, |this, _, ev: &QuestionCardsEvent, cx| {
            match ev {
                QuestionCardsEvent::Notice(text) => this.not_done(text, cx),
                QuestionCardsEvent::Sent => this.notice = None,
                QuestionCardsEvent::Resized => return,
            }
            cx.notify();
        });
        let table = thread.read(cx).table();
        let table_sub = cx.subscribe(&table, |this, _, ev: &FeatureTableEvent, cx| {
            if let FeatureTableEvent::Notice(text) = ev {
                this.not_done(text, cx);
                cx.notify();
            }
        });
        let thread_sub = cx.subscribe_in(&thread, window, |this, _, ev: &ThreadEvent, window, cx| match ev {
            ThreadEvent::Retry(run_id) => this.retry_run(run_id, cx),
            ThreadEvent::Resend(text) => this.resend(text, cx),
            ThreadEvent::Edit { at, text } => this.composer.update(cx, |c, cx| {
                c.begin_edit(at.clone(), text.clone(), cx);
                c.focus(window, cx);
            }),
            ThreadEvent::Fork(at) => this.fork(at, cx),
        });
        let focus = cx.focus_handle();
        let home = cx.new(|_| HomeModel::new(engine.clone()));
        let home_sub = cx.observe(&home, |this, _, cx| {
            this.watch_folder(cx);
            cx.notify();
        });
        let office = cx.new(OfficePage::new);
        let office_sub = cx.subscribe(&office, |this, _, ev: &OfficeEvent, cx| this.on_office_event(ev, cx));
        window.focus(&focus, cx);
        let mut ws = Workspace {
            engine,
            projects: vec![],
            selected: None,
            chat: None,
            chats: vec![],
            picked: None,
            new_project: None,
            kept_form: None,
            notice: None,
            view: None,
            thread,
            composer,
            show_right: false,
            confirm: None,
            unlock_reasons: HashMap::new(),
            push_status: None,
            limit: None,
            today_cost: 0.0,
            steps: vec![],
            summary: None,
            page: Page::Home,
            alerts: Alerts::default(),
            notifier: Notifier::new(window),
            home,
            office,
            checks: None,
            settings_page: None,
            runner: None,
            built_with: None,
            unpushed: 0,
            no_remote: false,
            counting: None,
            claude_check: None,
            sheet_open: false,
            sheet_focus: cx.focus_handle(),
            shown_in_full: None,
            refocus: false,
            folder_refused: false,
            progress: None,
            progress_failed: false,
            history: History::default(),
            viewer: None,
            seen_badges: None,
            reading: None,
            focus,
            me: cx.weak_entity(),
            _subs: vec![sub, cards_sub, table_sub, thread_sub, home_sub, office_sub],
        };
        ws.reload();
        let subs = ws.start_notes(window, cx);
        ws._subs.extend(subs);
        if let Some(p) = ws.projects.first() {
            ws.select(p.config.slug.clone(), StageKind::Discuss, cx);
        }
        // The project is ready behind Home.
        ws.open_page(Page::Home, cx);
        // Nothing of this start is a step of the person.
        ws.history = History::default();
        ws.home.update(cx, |home, cx| home.refresh(cx));
        ws.count_unpushed(cx);
        ws
    }

    /// Shows a toast for each badge that is new for this person.
    pub fn watch_badges(&mut self, cx: &mut Context<Self>) {
        self.seen_badges = Some(SettingsStore::settings(cx).seen_badges.clone());
        self.read_progress(cx);
    }

    /// Reads the events of all projects away from the UI thread. The short wait puts many changes
    /// into 1 read.
    fn read_progress(&mut self, cx: &mut Context<Self>) {
        let engine = self.engine.clone();
        self.reading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let progress = cx.background_spawn(async move { engine.progress() }).await;
            let _ = this.update(cx, |this, cx| match progress {
                Ok(progress) => this.set_progress(progress, cx),
                Err(e) => {
                    this.progress_failed = true;
                    this.notice = Some(format!("Could not read the achievements: {e}"));
                    cx.notify();
                }
            });
        }));
    }

    pub fn set_progress(&mut self, progress: Progress, cx: &mut Context<Self>) {
        // A badge has no macOS notification: its toast waits until the window is in front and no mute is on.
        let can_show = self.notifier.window_active && !self.notifier.muted;
        let seen = self.seen_badges.as_ref().filter(|_| can_show);
        let new = seen.map(|seen| new_badges(&progress.badges, seen)).unwrap_or_default();
        if let Some(seen) = self.seen_badges.as_mut().filter(|_| !new.is_empty()) {
            let note = badge_note(toast_text(&new));
            seen.extend(new.iter().map(|b| b.id.to_string()));
            if let Err(text) = SettingsStore::change(cx, |s| s.seen_badges.extend(seen.iter().cloned())) {
                self.notice = Some(text);
            }
            self.add_note(note, cx);
        }
        (self.progress, self.progress_failed) = (Some(progress), false);
        cx.notify();
    }

    /// A badge that came while the window was not in front, or during a mute.
    pub fn show_missed_badges(&mut self, cx: &mut Context<Self>) {
        if self.seen_badges.is_some() {
            self.read_progress(cx);
        }
    }

    pub fn show_achievements(&mut self, open: bool, cx: &mut Context<Self>) {
        if !open {
            return self.go_back(cx);
        }
        self.read_progress(cx);
        self.open_page(Page::Achievements, cx);
    }

    /// The form for a new project can cover the page.
    pub fn achievements_open(&self) -> bool {
        self.page == Page::Achievements && self.new_project.is_none()
    }

    /// Reads the selected stage again. `with_thread` also rebuilds the thread rows from disk.
    /// The rows and the box always show the selected chat, also when it cannot be read: else the
    /// next message goes to the chat before it.
    fn refresh_view(&mut self, mut with_thread: bool, cx: &mut Context<Self>) {
        const UNREAD: &str = "This chat cannot be read.";
        let Some((slug, stage)) = self.selected.clone() else { return };
        let mut notice = None;
        // Home reads the studio, and finds out if the whole folder is refused. The alert then says it.
        let (mut refused, alert) = (false, self.folder_refused);
        let mut failed = |what: &str, e: sdp_agents::EngineError| {
            refused |= e.refused();
            (!(alert && e.refused())).then(|| format!("{what}: {e}"))
        };
        let chats = self.engine.chats(&slug, stage).map_err(|e| notice = failed("Could not read the chats", e));
        let read = chats.is_ok();
        self.chats = chats.unwrap_or_default();
        if read && self.chat.is_some() && self.open_meta().is_none() {
            notice = Some("This chat is gone. Main is open now.".to_string());
            (self.chat, with_thread) = (None, true);
        }
        let place = Place { project: slug.clone(), stage, chat: self.chat.clone() };
        match self.engine.stage_view(&slug, stage) {
            Ok(mut view) => {
                let enabled = header_actions(&view.state, view.next_state.as_ref(), 0).composer;
                let mut closed = (!enabled).then_some("This stage is locked.");
                with_thread |= self.thread.read(cx).is_empty();
                if self.chat.is_some() {
                    view.thread = self.engine.chat_items(&slug, stage, self.chat.as_deref()).unwrap_or_else(|e| {
                        notice = failed("Could not read this chat", e);
                        (closed, with_thread) = (Some(UNREAD), true);
                        vec![]
                    });
                }
                let meta = self.open_meta();
                let keeper = meta.and_then(ChatMeta::keeper);
                let hint = meta.map(|c| match c.memory {
                    Memory::Shared => "The agents remember the other shared chats of this stage.",
                    Memory::Separate => "The agents start fresh here. They do not know the other chats.",
                });
                let hint = if is_complete(stage) { hint } else { Some(LATER_STAGE) };
                let brief = meta.and_then(|c| c.brief.clone());
                let bar = self.projects.iter().find(|p| p.config.slug == slug).map_or(80, |p| p.config.score_bar);
                let features = view.review.as_ref().map_or(0, |r| r.features.len());
                let researched = view.researched;
                let items = with_thread.then(|| view.thread.clone());
                let open = view.review.iter().flat_map(|r| &r.questions).filter(|q| !view.answered.contains(&q.id));
                let (questions, web) = (open.cloned().collect(), view.web_answers.clone());
                self.thread.update(cx, |th, cx| {
                    th.set_place(place.clone(), keeper, hint, cx);
                    if let Some(items) = items {
                        th.set_items(items, cx);
                    }
                    th.set_context(bar, (researched, features), cx);
                    th.set_questions(questions, web, enabled, cx);
                    if stage == StageKind::FeatureLock {
                        let list = view.estimate.clone().unwrap_or_default();
                        // A stale list waits for the new plan.
                        let open = matches!(view.state.status, StageStatus::Active | StageStatus::GatePassed);
                        th.table().update(cx, |table, cx| table.set_data(&slug, list, open, cx));
                    }
                });
                self.composer.update(cx, |c, cx| {
                    c.set_target(Some(place.clone()), closed, cx);
                    if let Some(brief) = brief {
                        c.offer_brief(place, &brief, cx);
                    }
                });
                // Another person can unlock the stage: the reason that was not used is then old.
                if view.state.status != StageStatus::Locked {
                    self.unlock_reasons.remove(&(slug.clone(), stage));
                }
                self.view = Some(view);
                self.refresh_viewer(&slug, stage);
                if self.limit.as_ref().and_then(|l| l.used_pct).is_none() {
                    self.today_cost = self.engine.cost_today(&slug).unwrap_or(0.0);
                }
            }
            Err(e) => {
                notice = failed(&format!("Could not read {slug}"), e);
                self.view = None;
                self.thread.update(cx, |th, cx| {
                    th.set_place(place.clone(), None, None, cx);
                    th.set_items(vec![], cx);
                    th.hide_questions(cx);
                });
                self.composer.update(cx, |c, cx| c.set_target(Some(place), Some(UNREAD), cx));
            }
        }
        if notice.is_some() {
            self.notice = notice;
        }
        if refused {
            self.home.update(cx, |home, cx| home.refresh(cx));
        }
        self.refresh_steps();
    }

    /// The entry of the open chat. None: Main is open.
    fn open_meta(&self) -> Option<&ChatMeta> {
        let id = self.chat.as_ref()?;
        self.chats.iter().find(|c| c.id == *id)
    }

    /// A locked stage takes no messages and no new chats.
    pub fn stage_open(&self) -> bool {
        self.view.as_ref().is_some_and(|v| header_actions(&v.state, v.next_state.as_ref(), 0).composer)
    }

    /// Makes a chat and opens it. With `from`, its brief is on the way.
    pub fn new_chat(&mut self, memory: Memory, from: Option<(String, String)>, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone() else { return };
        match self.engine.new_chat(&slug, stage, memory, from) {
            Ok(chat) => self.open_chat(slug, stage, Some(chat.id), cx),
            Err(e) => self.notice = Some(format!("No new chat: {e}")),
        }
        cx.notify();
    }

    pub fn pick_chats(&mut self, cx: &mut Context<Self>) {
        self.picked = Some(vec![]);
        cx.notify();
    }

    /// A third pick replaces the first one.
    pub fn toggle_pick(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(picked) = &mut self.picked else { return };
        match picked.iter().position(|p| p == id) {
            Some(i) => drop(picked.remove(i)),
            None => {
                if picked.len() == 2 {
                    picked.remove(0);
                }
                picked.push(id.to_string());
            }
        }
        cx.notify();
    }

    pub fn start_brief_chat(&mut self, cx: &mut Context<Self>) {
        if let Some([a, b]) = self.picked.as_deref() {
            self.new_chat(Memory::Separate, Some((a.clone(), b.clone())), cx);
        }
    }

    pub fn close_picker(&mut self, cx: &mut Context<Self>) {
        self.picked = None;
        cx.notify();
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
        if open
            && self.page == Page::Stage
            && let Some((slug, _)) = &self.selected
        {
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
                // The critic writes in Main.
                self.go_to(&slug, StageKind::Discuss, None, cx);
                self.thread.update(cx, |th, cx| th.scroll_to_questions(cx));
            }
            StepAction::Rescore => {
                if let Err(e) = self.engine.rescore(&slug, StageKind::Discuss) {
                    self.notice = Some(format!("The new score did not start: {e}"));
                }
            }
            StepAction::FillFeatures => self.show_features(&slug, cx),
            StepAction::MakeFeatureList => {
                self.go_to(&slug, StageKind::FeatureLock, None, cx);
                self.make_feature_list(&slug, "", cx);
            }
            StepAction::RetryRun(run_id) => {
                // The Summary speaks of the active stage; the chips speak of the shown one.
                let shown = self.selected.as_ref().map_or(StageKind::Discuss, |(_, k)| *k);
                let stage = summary.map_or(shown, |s| s.active);
                let chat = self.chat_of(&slug, stage, &run_id);
                self.go_to(&slug, stage, chat, cx);
                self.retry_run(&run_id, cx);
            }
            StepAction::StartHeld => {
                // It waits for the files that a run writes now.
                let engine = self.engine.clone();
                let task = cx.background_spawn(async move { engine.start_held(&slug) });
                cx.spawn(async move |this, cx| {
                    let started = task.await;
                    this.update(cx, |this, cx| {
                        if let Err(e) = started {
                            this.notice = Some(format!("The research did not start: {e}"));
                        }
                        this.refresh_steps();
                        cx.notify();
                    })
                })
                .detach();
            }
            StepAction::Lock(stage) => {
                self.go_to_stage(&slug, stage, cx);
                self.confirm = Some(Confirm::Lock);
            }
            StepAction::Pass(stage) => {
                self.go_to_stage(&slug, stage, cx);
                self.confirm = Some(Confirm::Pass);
            }
            StepAction::OpenStage(stage) => self.select(slug, stage, cx),
            _ => self.summary = summary,
        }
        cx.notify();
    }

    /// A click on a row of "Needs you": the stage opens and the step runs.
    pub fn open_need(&mut self, need: NeedItem, cx: &mut Context<Self>) {
        let (from, mut steps) = (self.place(), self.history.clone());
        self.select(need.project, need.stage, cx);
        self.run_step(need.action, cx);
        // 1 click is 1 step, also when the action goes on from the stage.
        steps.push(from, &self.place());
        self.history = steps;
    }

    /// The table is in Main, under the run that wrote the list.
    pub fn show_features(&mut self, slug: &str, cx: &mut Context<Self>) {
        self.go_to(slug, StageKind::FeatureLock, None, cx);
        self.thread.update(cx, |th, cx| th.scroll_to_features(cx));
    }

    /// Opens a file of the shown stage in the viewer. A file that it cannot draw opens in another app.
    pub fn open_file(&mut self, sub: &'static str, file: &str, title: &str, cx: &mut Context<Self>) {
        let Some((slug, stage)) = &self.selected else { return };
        self.viewer = None;
        match self.read_short_file(slug, *stage, sub, file) {
            Ok(bytes) => match bytes.and_then(|b| Viewer::new(sub, file, title, &b)) {
                Some(viewer) => self.viewer = Some(viewer),
                None => {
                    let path = self.engine.stage_dir(slug, *stage).join(sub).join(file);
                    let _ = std::process::Command::new("open").args(open_args(&path)).spawn();
                }
            },
            Err(text) => self.notice = Some(text),
        }
        cx.notify();
    }

    /// None: the file is too long for the viewer, so it is not read.
    fn read_short_file(&self, slug: &str, stage: StageKind, sub: &str, file: &str) -> Result<Option<Vec<u8>>, String> {
        let failed = |e| format!("Could not read {file}: {e}");
        let gone = || format!("{file} is gone.");
        if self.engine.file_size(slug, stage, sub, file).map_err(failed)?.ok_or_else(gone)? > MAX_BYTES {
            return Ok(None);
        }
        self.engine.read_file(slug, stage, sub, file).map_err(failed)?.ok_or_else(gone).map(Some)
    }

    /// A run can write the open file again.
    fn refresh_viewer(&mut self, slug: &str, stage: StageKind) {
        let Some(v) = &self.viewer else { return };
        match self.read_short_file(slug, stage, v.sub, &v.file) {
            Ok(Some(bytes)) => {
                if let Some(mut new) = Viewer::new(v.sub, &v.file, &v.title, &bytes)
                    && (&new.text, &new.body) != (&v.text, &v.body)
                {
                    new.scroll = v.scroll.clone();
                    self.viewer = Some(new);
                }
            }
            Ok(None) => {
                self.notice = Some(format!("{} is too long to show here.", v.file));
                self.viewer = None;
            }
            Err(text) => (self.notice, self.viewer) = (Some(text), None),
        }
    }

    pub fn show_in_finder(&self) {
        if let (Some(v), Some((slug, stage))) = (&self.viewer, &self.selected) {
            let path = self.engine.stage_dir(slug, *stage).join(v.sub).join(&v.file);
            let _ = std::process::Command::new("open").arg("-R").arg(path).spawn();
        }
    }

    /// Starts a question about the open file in the box; the person writes the rest.
    pub fn ask_about_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(v) = &self.viewer else { return };
        self.composer.update(cx, |c, cx| {
            let text = ask_text(&v.title, &c.text(cx));
            c.set_text(&text, window, cx);
            c.focus(window, cx);
        });
    }

    /// ⌘↩ sends what the person types in: the box, or the answers of a question card.
    fn send_from_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cards = self.thread.read(cx).cards();
        if self.composer.read(cx).has_focus(window, cx) {
            self.composer.update(cx, |c, cx| c.send(window, cx));
        } else if cards.read(cx).has_focus(window, cx) {
            cards.update(cx, |c, cx| c.send(cx));
        }
    }

    /// Changes to the feature list that are not saved. A lock and an agent take the saved list, so
    /// the changes would silently stay out. True: the person sees the table and the reason.
    fn unsaved_features(&mut self, slug: &str, cx: &mut Context<Self>) -> bool {
        let dirty = self.thread.read(cx).table().read(cx).is_dirty(cx);
        if dirty {
            // This opens Main, which takes an earlier notice away.
            self.show_features(slug, cx);
            self.notice = Some("Save or discard your changes to the feature list first.".to_string());
        }
        dirty
    }

    /// Feature Lock is open.
    fn make_feature_list(&mut self, slug: &str, note: &str, cx: &mut Context<Self>) {
        if self.unsaved_features(slug, cx) {
            return;
        }
        if let Err(e) = self.engine.rerun_feature_list(slug, note) {
            self.notice = Some(format!("The feature list did not start: {e}"));
        }
    }

    /// The person typed a command. Lock and Pass ask first, as their buttons do.
    fn run_command(&mut self, command: &Command, slug: &str, stage: StageKind, cx: &mut Context<Self>) {
        let refused = |e: sdp_agents::EngineError| Some(format!("Not done: {e}"));
        match command {
            Command::Score => self.notice = self.engine.rescore(slug, stage).err().and_then(refused),
            Command::Research(feature) => {
                self.notice = self.engine.research_again(slug, stage, feature.as_deref()).err().and_then(refused)
            }
            Command::Answers => self.run_step(StepAction::AnswerQuestions, cx),
            Command::Summary => self.set_summary_open(true, cx),
            Command::New => self.new_chat(Memory::Shared, None, cx),
            Command::Lock | Command::Pass => {
                let lock = *command == Command::Lock;
                let live = self.engine.live_runs(slug, stage);
                let Some(view) = &self.view else { return };
                let can = header_actions(&view.state, view.next_state.as_ref(), live);
                if if lock { can.lock } else { can.pass } {
                    self.set_confirm(Some(if lock { Confirm::Lock } else { Confirm::Pass }), cx);
                    return;
                }
                let needs: Vec<_> = view.gate.checks.iter().filter(|c| !c.ok && !c.needs.is_empty()).collect();
                let needs = needs.iter().map(|c| c.needs.as_str()).collect::<Vec<_>>().join(" · ");
                self.notice = Some(match (lock, needs.is_empty()) {
                    (true, false) => format!("{} is not ready to lock. It needs: {needs}.", stage.label()),
                    (true, true) if live > 0 => "Not now: runs are still live.".to_string(),
                    (true, true) => format!("{} cannot be locked yet.", stage.label()),
                    (false, false) => format!("Lock {} first. It needs: {needs}.", stage.label()),
                    (false, true) => format!("Lock {} first.", stage.label()),
                });
            }
            Command::Features(note) if stage == StageKind::FeatureLock => {
                self.go_to(slug, stage, None, cx);
                self.make_feature_list(slug, note, cx);
            }
            Command::Features(_) => self.notice = Some("/features works in Feature Lock only.".to_string()),
            // The box does these itself.
            Command::Model(_) | Command::Help => {}
        }
        cx.notify();
    }

    fn retry_run(&mut self, run_id: &str, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone() else { return };
        let list = |r: &sdp_core::RunView| r.run_id == run_id && r.purpose == RunPurpose::FeatureList;
        if self.thread.read(cx).runs().any(list) && self.unsaved_features(&slug, cx) {
            return;
        }
        if let Err(e) = self.engine.retry_run(&slug, stage, run_id) {
            self.notice = Some(format!("The run did not start again: {e}"));
        }
        cx.notify();
    }

    /// The runs of this stage that wait for the usage limit do not start.
    pub fn cancel_held(&mut self, cx: &mut Context<Self>) {
        let Some((slug, stage)) = &self.selected else { return };
        if let Err(e) = self.engine.cancel_held(slug, *stage) {
            self.notice = Some(format!("Could not cancel the waiting runs: {e}"));
        }
        cx.notify();
    }

    /// The same text goes to the same agent in the same chat.
    fn resend(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some((slug, stage)) = &self.selected else { return };
        let msg = PersonMessage { text: text.to_string(), chat: self.chat.clone(), ..Default::default() };
        if let Err(e) = self.engine.send_message(slug, *stage, msg) {
            self.notice = Some(format!("Message not sent: {e}"));
        }
        cx.notify();
    }

    fn fork(&mut self, at: &RowKey, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone() else { return };
        match self.engine.fork_chat(&slug, stage, self.chat.clone(), at, None) {
            Ok(chat) => self.open_chat(slug, stage, Some(chat.id), cx),
            Err(e) => self.notice = Some(format!("No new chat: {e}")),
        }
        cx.notify();
    }

    /// Opens the chat of a run and scrolls to its card.
    pub fn show_run(&mut self, project: &str, stage: StageKind, run_id: &str, cx: &mut Context<Self>) {
        self.summary = None;
        let here = self.page == Page::Stage && self.is_selected(project, stage);
        // A run that just started can be on screen and not on disk yet.
        if !(here && self.thread.update(cx, |th, cx| th.scroll_to_run(run_id, cx))) {
            let chat = self.chat_of(project, stage, run_id);
            self.go_to(project, stage, chat, cx);
            self.thread.update(cx, |th, cx| th.scroll_to_run(run_id, cx));
        }
        cx.notify();
    }

    /// The chat that shows a run. None: Main, or the run is unknown.
    fn chat_of(&self, project: &str, stage: StageKind, run_id: &str) -> Option<String> {
        let runs = self.engine.runs(project).ok()?;
        runs.into_iter().find(|r| r.stage == stage && r.run_id == run_id)?.chat
    }

    fn go_to(&mut self, project: &str, stage: StageKind, chat: Option<String>, cx: &mut Context<Self>) {
        if !(self.page == Page::Stage && self.is_selected(project, stage) && self.chat == chat) {
            self.open_chat(project.to_string(), stage, chat, cx);
        }
    }

    /// Stays in the open chat when its stage is the right one.
    fn go_to_stage(&mut self, project: &str, stage: StageKind, cx: &mut Context<Self>) {
        if !(self.page == Page::Stage && self.is_selected(project, stage)) {
            self.select(project.to_string(), stage, cx);
        }
    }

    #[cfg(test)]
    pub fn has_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus.contains_focused(window, cx)
    }

    #[cfg(test)]
    pub fn right_panel_open(&self) -> bool {
        self.show_right
    }

    pub fn set_sheet_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.sheet_open = open;
        // Escape must reach the window, and a box under the sheet must not keep the focus.
        self.refocus = true;
        cx.notify();
    }

    pub fn toggle_right_panel(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Stage {
            return;
        }
        self.show_right = !self.show_right;
        self.count_unpushed(cx); // the remote can come from a terminal
        cx.notify();
    }

    /// What the header says about the gate of the shown stage.
    #[cfg(test)]
    pub fn gate_text(&self) -> Option<String> {
        self.view.as_ref().filter(|v| !v.gate.checks.is_empty()).map(|v| super::parts::gate_text(&v.gate))
    }

    /// The top bar: "Project · Stage" on a stage, else the name of the page.
    pub fn title(&self) -> Option<String> {
        if self.new_project.is_some() {
            return Some("New project".to_string());
        }
        if self.page != Page::Stage {
            return Some(page_title(&self.page).to_string());
        }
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

    pub fn reload(&mut self) {
        match self.engine.list_projects() {
            Ok(projects) => self.projects = projects,
            Err(e) if e.refused() && self.folder_refused => {} // the alert says it
            Err(e) => self.notice = Some(format!("Could not read the studio repo: {e}")),
        }
    }

    /// A send or a save did not work. The cause can be a folder that macOS refuses now, and Home finds that out.
    fn not_done(&mut self, text: &str, cx: &mut Context<Self>) {
        self.notice = Some(text.to_string());
        self.home.update(cx, |home, cx| home.refresh(cx));
    }

    /// The app can read the studio folder again.
    pub fn read_again(&mut self, cx: &mut Context<Self>) {
        // It said that a read or a send did not work. But it can also hold the only copy of a text.
        self.notice.take_if(|text| !text.contains(" was not saved: "));
        self.reload();
        self.refresh_view(true, cx);
        if self.page == Page::Office {
            self.load_office(cx);
        }
    }

    pub fn apply_updates(&mut self, updates: Vec<EngineUpdate>, cx: &mut Context<Self>) {
        self.note_updates(&updates, cx);
        let (mut reload, mut refresh, mut steps) = (false, false, false);
        // Only these can come with an event that gives XP.
        let earns = |u: &EngineUpdate| match u {
            EngineUpdate::Stage { .. } | EngineUpdate::ProjectsChanged => true,
            EngineUpdate::Thread { entry, .. } => !matches!(entry, ThreadEntry::System { .. }),
            _ => false,
        };
        if updates.iter().any(earns) {
            self.read_progress(cx);
            self.count_unpushed(cx);
        }
        let open = self.selected.as_ref().map(|(slug, _)| slug.clone());
        // Text of a reply changes nothing on Home.
        let only_text = |u: &EngineUpdate| matches!(u, EngineUpdate::Run { event: AgentEvent::Text(_), .. });
        let in_office = self.office.read(cx).project();
        let of_office = |u: &EngineUpdate| match u {
            EngineUpdate::ProjectsChanged => true,
            // The other events of a run change nothing in the office.
            EngineUpdate::Run { project, event, .. } => {
                in_office == Some(project) && matches!(event, AgentEvent::Spawned { .. })
            }
            EngineUpdate::Thread { project, .. }
            | EngineUpdate::Stage { project, .. }
            | EngineUpdate::ChatBrief { project, .. } => in_office == Some(project),
            EngineUpdate::RunAgain { .. } | EngineUpdate::Notice(_) | EngineUpdate::Problem(_) => false,
        };
        let mut read_office = updates.iter().any(of_office);
        if !updates.iter().all(only_text) {
            self.home.update(cx, |home, cx| home.refresh(cx));
        }
        for u in updates {
            match u {
                EngineUpdate::ProjectsChanged => reload = true,
                EngineUpdate::Stage { project, stage, .. } => {
                    reload = true;
                    steps |= open.as_ref() == Some(&project);
                    refresh |= self.is_selected(&project, stage);
                }
                EngineUpdate::Notice(text) => {
                    self.notice = Some(text);
                    // For example, a run that could not start waits for a click now.
                    steps = true;
                }
                EngineUpdate::RunAgain { .. } => {} // only the notes count runs
                EngineUpdate::Problem(p) => self.alerts.raise(engine_alert(p, self.engine.studio_root())),
                EngineUpdate::Thread { project, stage, chat, entry } => {
                    steps |= open.as_ref() == Some(&project) && !matches!(entry, ThreadEntry::Person { .. });
                    let here = self.is_selected(&project, stage);
                    // A note or a start can change how many runs wait for the usage limit.
                    refresh |= here && !matches!(entry, ThreadEntry::Person { .. });
                    if here && chat == self.chat {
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
                EngineUpdate::ChatBrief { project, stage, chat, text } => {
                    // The first message takes the brief out of its chat. This news can be older than that.
                    let chats = self.engine.chats(&project, stage).unwrap_or_default();
                    if chats.iter().any(|c| c.id == chat && c.brief.is_some()) {
                        let place = Place { project, stage, chat: Some(chat) };
                        self.composer.update(cx, |c, cx| c.offer_brief(place, &text, cx));
                    }
                }
            }
        }
        let limit = self.engine.limit();
        read_office |= limit != self.limit;
        self.limit = limit;
        if self.engine.commit_problem().is_none() {
            self.alerts.clear(AlertId::GitIdentity);
        }
        if reload {
            let empty = self.projects.is_empty();
            self.reload();
            // The office and its empty page have the focus in different places. A form keeps its own.
            let swapped = empty != self.projects.is_empty() && self.page == Page::Office;
            self.refocus |= swapped && self.new_project.is_none();
        }
        if read_office && self.page == Page::Office {
            self.load_office(cx);
        }
        if refresh {
            self.refresh_view(false, cx);
        } else if steps {
            self.refresh_steps();
            cx.notify();
        }
    }

    pub fn set_confirm(&mut self, confirm: Option<Confirm>, cx: &mut Context<Self>) {
        // A question can hold the focus, and the focus goes away with it.
        self.refocus |= confirm.is_none();
        self.confirm = confirm;
        cx.notify();
    }

    /// Asks why, with the reason that the person typed for this stage before.
    pub fn ask_unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(place) = self.selected.clone() else { return };
        let new = || {
            let hint = "Why unlock? For example: the client added a feature.";
            cx.new(|cx| InputState::new(window, cx).placeholder(hint))
        };
        let reason = self.unlock_reasons.entry(place).or_insert_with(new).clone();
        reason.update(cx, |s, cx| s.focus(window, cx));
        self.refocus = false;
        self.set_confirm(Some(Confirm::Unlock), cx);
    }

    /// The box of the shown stage. None: nobody asked to unlock it.
    pub fn unlock_reason(&self) -> Option<&Entity<InputState>> {
        self.unlock_reasons.get(self.selected.as_ref()?)
    }

    /// The stage with a reason that was typed and not used. A new engine would lose it.
    pub fn unused_reason(&self, cx: &App) -> Option<&(String, StageKind)> {
        let typed = |reason: &Entity<InputState>| !reason.read(cx).value().trim().is_empty();
        self.unlock_reasons.iter().find(|(_, reason)| typed(reason)).map(|(place, _)| place)
    }

    /// The person said yes to Lock, Pass or Unlock.
    pub fn confirmed(&mut self, what: Confirm, window: &mut Window, cx: &mut Context<Self>) {
        self.set_confirm(None, cx);
        let Some((slug, stage)) = self.selected.clone() else { return };
        match what {
            Confirm::Lock if stage == StageKind::FeatureLock && self.unsaved_features(&slug, cx) => {}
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
                let reason = self.unlock_reason().map(|r| r.read(cx).value().to_string()).unwrap_or_default();
                match self.engine.reopen(&slug, stage, &reason) {
                    Ok(_) => {
                        self.unlock_reasons.remove(&(slug, stage));
                        self.reload();
                        self.refresh_view(false, cx);
                    }
                    Err(e) => {
                        // Keep the question open so the person can fix the reason.
                        self.ask_unlock(window, cx);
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
        self.alerts.clear(AlertId::Push);
        let engine = self.engine.clone();
        let task = cx.background_spawn(async move { engine.push_to_team() });
        cx.spawn(async move |this, cx| {
            let pushed = task.await;
            let _ = this.update(cx, |this, cx| {
                this.push_status = pushed.is_ok().then(|| "Pushed to the team.".to_string());
                if let Err(problem) = pushed {
                    this.alerts.raise(push_alert(&problem, this.engine.studio_root()));
                    this.add_note(push_note(&problem), cx);
                }
                this.count_unpushed(cx);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// The keys of a stage work only when nothing covers it.
    pub fn stage_on_screen(&self) -> bool {
        self.page == Page::Stage && !self.sheet_open && self.new_project.is_none()
    }

    fn step_stage(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some((slug, stage)) = self.selected.clone().filter(|_| self.stage_on_screen()) else { return };
        if let Some(next) = if forward { stage.next() } else { stage.prev() } {
            self.select(slug, next, cx);
        }
    }

    /// Opens Main of a stage.
    pub fn select(&mut self, slug: String, stage: StageKind, cx: &mut Context<Self>) {
        self.open_chat(slug, stage, None, cx);
    }

    pub fn open_chat(&mut self, slug: String, stage: StageKind, chat: Option<String>, cx: &mut Context<Self>) {
        // The focus can sit on a part of the page that goes away.
        self.refocus |= self.page != Page::Stage || self.new_project.is_some() || self.confirm.is_some();
        self.new_project = None;
        self.confirm = None;
        self.summary = None;
        self.picked = None;
        // The file belongs to the stage; another chat of the same stage keeps it open.
        if !self.is_selected(&slug, stage) {
            self.viewer = None;
        }
        self.notice = None;
        self.move_to(Page::Stage, Some((slug, stage)), chat, cx);
        self.refresh_view(true, cx);
        cx.notify();
    }

    pub fn open_new_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_project.is_some() && !self.sheet_open {
            return; // The person types in it.
        }
        let form = self.kept_form.clone().unwrap_or_else(|| self.make_form(window, cx));
        form.update(cx, |form, cx| form.focus_name(window, cx));
        self.new_project = Some(form);
        self.sheet_open = false;
        if self.page == Page::Office {
            // The form covers the office.
            self.office.update(cx, |office, _| office.hidden());
            self.load_office(cx);
        }
        self.refocus = false;
        cx.notify();
    }

    fn make_form(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Entity<NewProjectForm> {
        let form = cx.new(|cx| NewProjectForm::new(window, cx));
        let sub = cx.subscribe(&form, |this, form, event: &NewProjectEvent, cx| match event {
            NewProjectEvent::Cancel => {
                (this.new_project, this.kept_form) = (None, None);
                this.refocus = true;
                cx.notify();
            }
            NewProjectEvent::Create(cfg) => match this.engine.create_project(cfg.clone()) {
                Ok(()) => {
                    this.kept_form = None;
                    this.reload();
                    this.select(cfg.slug.clone(), StageKind::Discuss, cx);
                }
                Err(e) => form.update(cx, |f, cx| f.set_error(e.to_string(), cx)),
            },
        });
        self._subs.push(sub);
        self.kept_form = Some(form.clone());
        form
    }

    pub fn render_main(&mut self, t: Tokens, cx: &mut Context<Self>) -> AnyElement {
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
        if let Some(v) = &self.viewer {
            let pane = render_viewer(v, t, cx);
            return h_resizable("viewer")
                .child(resizable_panel().size_range(px(420.)..Pixels::MAX).child(center))
                .child(resizable_panel().size(px(520.)).size_range(px(360.)..Pixels::MAX).child(pane))
                .into_any_element();
        }
        div()
            .flex()
            .size_full()
            .child(center)
            .when(self.show_right, |d| d.child(render_right_panel(self, &slug, stage, t, cx)))
            .into_any_element()
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if std::mem::take(&mut self.refocus) {
            let office = self.page == Page::Office && !self.projects.is_empty() && self.new_project.is_none();
            let to = match self.sheet_open {
                true => self.sheet_focus.clone(),
                false if office => self.office.read(cx).focus.clone(),
                false => self.focus.clone(),
            };
            window.focus(&to, cx);
        }
        let t = Tokens::get(cx);
        let main = render_page(self, t, window, cx);
        // Home lists every alert in "Needs you", so it has no alert line.
        let line = self.page != Page::Home || self.new_project.is_some();
        let alert = line.then(|| render_alert_line(&self.alerts, self.shown_in_full.as_deref(), t, cx)).flatten();
        let notice = self.notice.clone().map(|n| {
            h_flex()
                .px_6()
                .py_1p5()
                .gap_3()
                .items_start()
                .bg(t.warn_bg)
                .text_xs()
                .text_color(t.warn)
                .child(capped_text("notice-more", &n, None, self.shown_in_full.as_deref(), cx))
                .child(close_button("notice-close").on_click(cx.listener(|this, _, _, cx| {
                    this.notice = None;
                    this.refocus = true;
                    cx.notify();
                })))
        });
        let sheet = self.sheet_open.then(|| render_shortcuts_sheet(&self.sheet_focus, t, cx));
        let root = v_flex()
            .relative()
            .size_full()
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SendMessage, window, cx| {
                // A box that is not on the screen must not send.
                if this.stage_on_screen() {
                    this.send_from_focus(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NextStage, _, cx| this.step_stage(true, cx)))
            .on_action(cx.listener(|this, _: &PrevStage, _, cx| this.step_stage(false, cx)))
            .on_action(cx.listener(|this, _: &ToggleRightPanel, _, cx| {
                if this.stage_on_screen() {
                    this.toggle_right_panel(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseSheet, _, cx| match this.summary {
                _ if this.sheet_open => this.set_sheet_open(false, cx),
                Some(_) => this.set_summary_open(false, cx),
                None if this.achievements_open() => this.show_achievements(false, cx),
                None if this.viewer.is_some() && this.stage_on_screen() => {
                    this.viewer = None;
                    cx.notify();
                }
                None if this.picked.is_some() => this.close_picker(cx),
                None if this.page == Page::Stage && this.composer.update(cx, |c, cx| c.cancel_edit(cx)) => {}
                None => cx.propagate(),
            }))
            .bg(t.bg)
            .text_color(t.ink)
            .children(alert)
            .children(render_notes_hint(self, t, cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(render_sidebar(self, t, cx))
                    .child(div().relative().flex_1().min_w_0().child(main)),
            )
            .children(notice)
            .children(sheet);
        on_page_actions(root, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::{AlertId, Confirm, NewProjectEvent, Page, ThreadEvent, Workspace};
    use crate::views::thread::MessageAction;
    use gpui_kit::TestAppContext;
    use sdp_agents::{EngineUpdate, PersonMessage};
    use sdp_core::{ChatMeta, Memory, ProjectConfig, RunPurpose, StageKind, StageStatus, StepAction};
    use sdp_core::{RowKey, ThreadEntry, ThreadItem, Track};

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

    type Shown<'a> = (crate::test_util::TestEngine, gpui_kit::Entity<Workspace>, &'a mut gpui_kit::VisualTestContext);

    fn with_project(cx: &mut TestAppContext) -> Shown<'_> {
        with_engine(crate::test_util::test_engine(), cx)
    }

    fn with_engine(te: crate::test_util::TestEngine, cx: &mut TestAppContext) -> Shown<'_> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::bind_keys(cx);
            let file = te.dir.path().join("settings.toml");
            cx.set_global(crate::shell::store::SettingsStore::open(file).0);
        });
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        cx.run_until_parked();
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

    /// Each way off the form keeps it. Only Create and Cancel empty it. The keys go to the name field at once.
    #[gpui_kit::test]
    fn the_new_project_form_keeps_its_text(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        let name = |cx: &mut gpui_kit::VisualTestContext| {
            cx.simulate_keystrokes("cmd-n");
            cx.run_until_parked();
            ws.read_with(cx, |ws, cx| ws.new_project.as_ref().unwrap().read(cx).name_text(cx))
        };
        assert_eq!(name(cx), "");
        cx.simulate_input("Gamma Works");
        assert_eq!(name(cx), "Gamma Works", "a second cmd-n");
        cx.simulate_keystrokes("cmd-alt-left");
        ws.read_with(cx, |ws, _| assert!(ws.new_project.is_none()));
        assert_eq!(name(cx), "Gamma Works", "Back");
        cx.simulate_keystrokes("cmd-3");
        assert_eq!(name(cx), "Gamma Works", "a page key");
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        assert_eq!(name(cx), "Gamma Works", "a click in the sidebar");
        cx.simulate_keystrokes("cmd-/ cmd-n");
        ws.read_with(cx, |ws, _| assert!(!ws.sheet_open));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Delta");
        assert_eq!(name(cx), "Delta", "the field has the focus again after the sheet");
        for end in [NewProjectEvent::Cancel, NewProjectEvent::Create(ProjectConfig::new("Delta", "D", Track::Fixed))] {
            let form = ws.read_with(cx, |ws, _| ws.new_project.clone().unwrap());
            form.update(cx, |_, cx| cx.emit(end));
            cx.run_until_parked();
            ws.read_with(cx, |ws, _| assert!(ws.new_project.is_none()));
            assert_eq!(name(cx), "");
            cx.simulate_input("Delta");
        }
    }

    /// The question has the focus when it opens, and each stage of each project has its own reason.
    #[gpui_kit::test]
    fn an_unlock_reason_belongs_to_its_stage(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        te.engine.create_project(ProjectConfig::new("Beta", "B", Track::Fixed)).unwrap();
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let locked = sdp_core::StageState { status: StageStatus::Locked, version: 1, ..Default::default() };
        let places =
            [("acme-crm", StageKind::Discuss), ("acme-crm", StageKind::FeatureLock), ("beta", StageKind::Discuss)];
        for (slug, stage) in places {
            studio.write_stage(slug, stage, &locked).unwrap();
        }
        let ask = |cx: &mut gpui_kit::VisualTestContext, (slug, stage): (&str, StageKind)| {
            ws.update(cx, |ws, cx| ws.select(slug.into(), stage, cx));
            cx.run_until_parked();
            cx.update(|window, cx| ws.update(cx, |ws, cx| ws.ask_unlock(window, cx)));
            cx.run_until_parked();
            ws.read_with(cx, |ws, cx| ws.unlock_reason().unwrap().read(cx).value().to_string())
        };
        for (i, place) in places.into_iter().enumerate() {
            assert_eq!(ask(cx, place), "", "{place:?}");
            cx.simulate_input(&format!("Reason {i}"));
        }
        for (i, place) in places.into_iter().enumerate() {
            assert_eq!(ask(cx, place), format!("Reason {i}"));
        }
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Unlock, window, cx)));
        ws.read_with(cx, |ws, _| assert_eq!((ws.confirm, ws.notice.clone()), (None, None)));
        studio.write_stage("beta", StageKind::Discuss, &locked).unwrap();
        assert_eq!(ask(cx, places[2]), "", "the reason was used");
        // Another person unlocks a stage, and it is locked again later.
        for state in [&sdp_core::StageState { status: StageStatus::Active, ..locked.clone() }, &locked] {
            studio.write_stage("acme-crm", StageKind::Discuss, state).unwrap();
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        }
        assert_eq!(ask(cx, places[0]), "", "the reason is old");
        ask(cx, places[2]);
        // With no reason the question stays open, and the person can type at once.
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Unlock, window, cx)));
        cx.run_until_parked();
        cx.simulate_input("Now");
        ws.read_with(cx, |ws, cx| {
            assert_eq!(ws.confirm, Some(Confirm::Unlock));
            assert_eq!(ws.unlock_reason().unwrap().read(cx).value().as_ref(), "Now");
        });
    }

    /// The gate line says it too: the core gives these stages the check "Gate comes later".
    #[gpui_kit::test]
    fn a_later_stage_says_that_it_is_not_complete(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        for stage in StageKind::ALL {
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), stage, cx));
            cx.run_until_parked();
            let later = !matches!(stage, StageKind::Discuss | StageKind::FeatureLock);
            ws.read_with(cx, |ws, cx| {
                assert_eq!(ws.thread.read(cx).hint(), later.then_some(super::LATER_STAGE), "{stage:?}");
                let gate = crate::views::parts::gate_text(&ws.view.as_ref().unwrap().gate);
                assert_eq!(gate == "Gate comes later", later, "{stage:?}: {gate}");
            });
        }
    }

    /// Next stage writes the line about the copied files, so a real chat there is never empty.
    #[gpui_kit::test]
    fn the_text_of_a_later_stage_stays_under_the_notes(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let ts = chrono::Utc::now();
        let mut shown = |entry: ThreadEntry| {
            studio.append_thread("acme-crm", StageKind::Prototype, &entry).unwrap();
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
            cx.run_until_parked();
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Prototype, cx));
            cx.run_until_parked();
            cx.debug_bounds("chat-hint").is_some()
        };
        assert!(shown(ThreadEntry::System { ts, text: "Inputs from Feature Lock copied: 22 files.".into() }));
        let person =
            ThreadEntry::Person { ts, author: "Me".into(), text: "Hello".into(), attachments: vec![], to_agent: None };
        assert!(!shown(person), "a chat that is in use has no text in the way");
    }

    /// The reason box takes the focus, and it goes away with the question.
    #[gpui_kit::test]
    fn the_keys_work_after_the_unlock_question(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        for how in ["cancel", "unlock", "next stage", "page"] {
            let locked = sdp_core::StageState { status: StageStatus::Locked, version: 1, ..Default::default() };
            studio.write_stage("acme-crm", StageKind::Discuss, &locked).unwrap();
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
            cx.run_until_parked();
            cx.update(|window, cx| ws.update(cx, |ws, cx| ws.ask_unlock(window, cx)));
            cx.run_until_parked();
            cx.simulate_input("the client added a feature");
            match how {
                "cancel" => ws.update(cx, |ws, cx| ws.set_confirm(None, cx)),
                "unlock" => cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Unlock, window, cx))),
                "next stage" => cx.simulate_keystrokes("cmd-]"),
                _ => cx.simulate_keystrokes("cmd-2"),
            }
            cx.run_until_parked();
            ws.read_with(cx, |ws, _| assert!(how == "page" || ws.confirm.is_none(), "{how}"));
            cx.simulate_keystrokes("cmd-3");
            ws.read_with(cx, |ws, _| assert_eq!(ws.page, crate::shell::pages::Page::Agents, "{how}"));
        }
    }

    #[gpui_kit::test]
    fn the_keys_work_after_the_form_makes_a_project(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        cx.simulate_keystrokes("cmd-n");
        cx.run_until_parked();
        let form = ws.read_with(cx, |ws, _| ws.new_project.clone().unwrap());
        cx.update(|window, cx| form.update(cx, |form, cx| form.focus_name(window, cx)));
        cx.run_until_parked();
        form.update(cx, |_, cx| cx.emit(NewProjectEvent::Create(ProjectConfig::new("Beta", "B", Track::Fixed))));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-3");
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, crate::shell::pages::Page::Agents));
    }

    #[gpui_kit::test]
    fn the_stage_keys_do_not_reach_a_stage_behind_the_form_or_the_sheet(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        let sent = || te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap().thread.len();
        for open in ["cmd-n", "cmd-/"] {
            cx.update(|window, cx| composer.update(cx, |c, cx| c.type_for_look("A draft", window, cx)));
            let before = sent();
            cx.simulate_keystrokes(open);
            cx.run_until_parked();
            cx.simulate_keystrokes("cmd-enter cmd-] cmd-i");
            cx.run_until_parked();
            assert_eq!(sent(), before, "{open}: nothing is sent");
            ws.read_with(cx, |ws, _| {
                assert!(ws.new_project.is_some() || ws.sheet_open, "{open}: the form or the sheet stays");
                assert_eq!(ws.selected.as_ref().unwrap().1, StageKind::Discuss);
                assert!(!ws.right_panel_open());
            });
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        }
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

    #[gpui_kit::test]
    fn a_failed_push_and_a_commit_problem_show_as_alerts(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        cx.executor().allow_parking();
        let texts = |ws: &Workspace| ws.alerts.iter().map(|a| a.text.clone()).collect::<Vec<_>>();
        ws.update(cx, |ws, cx| ws.push_to_team(cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(texts(ws), ["The studio repo has no remote."]));
        ws.update(cx, |ws, cx| {
            ws.alerts.close(crate::shell::alerts::AlertId::Push);
            ws.push_to_team(cx);
        });
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| {
            assert_eq!(texts(ws), ["The studio repo has no remote."], "a new push shows its problem again");
            assert_eq!(ws.push_status, None);
        });
        ws.update(cx, |ws, _| ws.alerts.clear(crate::shell::alerts::AlertId::Push));

        // A real problem: a hook refuses the commit, and later it does not.
        let git = |args: &[&str]| {
            let studio = te.dir.path().join("studio");
            assert!(std::process::Command::new("git").arg("-C").arg(studio).args(args).status().unwrap().success());
        };
        let mut rx = te.rx;
        let mut updates = || std::iter::from_fn(|| rx.try_recv().ok()).collect::<Vec<_>>();
        updates();
        let hook = te.dir.path().join("studio/.git/hooks/pre-commit");
        std::fs::create_dir_all(hook.parent().unwrap()).unwrap();
        std::fs::write(&hook, "#!/bin/sh\necho 'The hook says no.' >&2\nexit 1\n").unwrap();
        std::fs::set_permissions(&hook, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        git(&["config", "core.hooksPath", ".git/hooks"]);
        te.engine.create_project(ProjectConfig::new("Beta", "B", Track::Fixed)).unwrap();
        ws.update(cx, |ws, cx| ws.apply_updates(updates(), cx));
        let text = "Could not save to the studio repo: The hook says no.";
        ws.read_with(cx, |ws, _| assert_eq!(texts(ws), [text]));
        std::fs::remove_file(&hook).unwrap();
        te.engine.create_project(ProjectConfig::new("Gamma", "C", Track::Fixed)).unwrap();
        ws.update(cx, |ws, cx| ws.apply_updates(updates(), cx));
        ws.read_with(cx, |ws, _| assert!(texts(ws).is_empty(), "a commit worked"));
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
        use sdp_core::RunStatus;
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

    fn box_text(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext) -> String {
        cx.run_until_parked();
        ws.read_with(cx, |ws, cx| ws.composer.read(cx).input_for_test().read(cx).value().to_string())
    }

    fn type_in(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext, text: &str) {
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.set_text(text, window, cx)));
    }

    fn open(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext, chat: Option<&str>) {
        let chat = chat.map(str::to_string);
        ws.update(cx, |ws, cx| ws.open_chat("acme-crm".into(), StageKind::Discuss, chat, cx));
    }

    #[gpui_kit::test]
    fn each_chat_keeps_its_own_text(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        type_in(&ws, cx, "for Main");
        ws.update(cx, |ws, cx| ws.new_chat(Memory::Shared, None, cx));
        let id = ws.read_with(cx, |ws, _| ws.chat.clone().expect("the new chat opens"));
        ws.read_with(cx, |ws, _| {
            assert_eq!(ws.chats.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Main", "Chat 2"])
        });
        assert_eq!(box_text(&ws, cx), "");
        type_in(&ws, cx, "@product-manager for Chat 2");
        open(&ws, cx, None);
        assert_eq!(box_text(&ws, cx), "for Main");
        // Send right after the switch, before the next frame: the text of the open chat goes out.
        open(&ws, cx, Some(&id));
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        let lines = te.engine.chat_items("acme-crm", StageKind::Discuss, Some(&id)).unwrap();
        assert!(matches!(&lines[0], ThreadItem::Person { text, .. } if text == "@product-manager for Chat 2"));
        assert!(te.engine.chat_items("acme-crm", StageKind::Discuss, None).unwrap().is_empty());
        assert_eq!(box_text(&ws, cx), "");
        open(&ws, cx, None);
        assert_eq!(box_text(&ws, cx), "for Main");
    }

    #[gpui_kit::test]
    fn brief_prefills_composer(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        ws.update(cx, |ws, cx| ws.new_chat(Memory::Separate, None, cx));
        let id = ws.read_with(cx, |ws, _| ws.chat.clone().unwrap());
        let brief = |ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext, chat: &str| {
            let (project, stage) = ("acme-crm".to_string(), StageKind::Discuss);
            let update = EngineUpdate::ChatBrief { project, stage, chat: chat.into(), text: "The brief.".into() };
            ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        };
        // The engine saves the brief, then it tells the app.
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let save = |id: &str, text: Option<&str>| {
            let mut chat = studio.read_chat_meta("acme-crm", StageKind::Discuss, Some(id)).unwrap();
            chat.brief = text.map(str::to_string);
            studio.write_chat("acme-crm", StageKind::Discuss, &chat).unwrap();
        };
        brief(&ws, cx, &id);
        assert_eq!(box_text(&ws, cx), "", "a late word: the person sent the first message already");
        save(&id, Some("The brief."));
        // The person started to type: the brief goes below that text.
        type_in(&ws, cx, "My own words");
        brief(&ws, cx, &id);
        assert_eq!(box_text(&ws, cx), "My own words\n\nThe brief.");
        brief(&ws, cx, &id);
        assert_eq!(box_text(&ws, cx), "My own words\n\nThe brief.", "once only");
        type_in(&ws, cx, "");
        open(&ws, cx, None);
        assert_eq!(box_text(&ws, cx), "");
        open(&ws, cx, Some(&id));
        assert_eq!(box_text(&ws, cx), "", "the person removed it");
        // The person is in another chat when the brief arrives.
        ws.update(cx, |ws, cx| ws.new_chat(Memory::Separate, None, cx));
        let other = ws.read_with(cx, |ws, _| ws.chat.clone().unwrap());
        save(&other, Some("The brief."));
        open(&ws, cx, None);
        brief(&ws, cx, &other);
        assert_eq!(box_text(&ws, cx), "");
        open(&ws, cx, Some(&other));
        assert_eq!(box_text(&ws, cx), "The brief.");
    }

    /// After a restart the app has no draft: the saved brief fills the box again.
    #[gpui_kit::test]
    fn a_saved_brief_fills_the_box_when_the_chat_opens(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let mut chat = ChatMeta::new("Main + Pricing", Memory::Separate);
        chat.brief = Some("Saved brief".into());
        studio.write_chat("acme-crm", StageKind::Discuss, &chat).unwrap();
        open(&ws, cx, Some(&chat.id));
        assert_eq!(box_text(&ws, cx), "Saved brief");
    }

    #[gpui_kit::test]
    fn lines_go_to_their_own_chat_only(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.update(cx, |ws, cx| ws.new_chat(Memory::Shared, None, cx));
        let id = ws.read_with(cx, |ws, _| ws.chat.clone().unwrap());
        let ts = chrono::Utc::now();
        for (chat, run) in [(None, "r-main"), (Some(id.clone()), "r-chat")] {
            let entry = ThreadEntry::run_started(ts, run, "product-manager", RunPurpose::Chat);
            let update = EngineUpdate::Thread { project: "acme-crm".into(), stage: StageKind::Discuss, chat, entry };
            ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        }
        let shown = |cx: &mut gpui_kit::VisualTestContext| -> Vec<String> {
            ws.read_with(cx, |ws, cx| ws.thread.read(cx).runs().map(|r| r.run_id.clone()).collect())
        };
        assert_eq!(shown(cx), ["r-chat"]);
        // The questions of the critic are in Main.
        ws.update(cx, |ws, cx| ws.run_step(StepAction::AnswerQuestions, cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.chat, None));
    }

    #[gpui_kit::test]
    fn a_run_in_another_chat_opens_that_chat(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let chat = studio.create_chat("acme-crm", StageKind::Discuss, "Pricing", Memory::Shared).unwrap();
        let entry = ThreadEntry::run_started(chrono::Utc::now(), "r9", "product-manager", RunPurpose::Chat);
        studio.append_chat("acme-crm", StageKind::Discuss, chat.place(), &entry).unwrap();
        ws.update(cx, |ws, cx| ws.show_run("acme-crm", StageKind::Discuss, "r9", cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.chat, Some(chat.id.clone())));
    }

    #[gpui_kit::test]
    fn the_reading_place_comes_back_with_the_chat(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        for n in 0..60 {
            let note = ThreadEntry::System { ts: chrono::Utc::now(), text: format!("Note {n}") };
            studio.append_thread("acme-crm", StageKind::Discuss, &note).unwrap();
        }
        let top = |cx: &mut gpui_kit::VisualTestContext| {
            cx.run_until_parked();
            ws.read_with(cx, |ws, cx| ws.thread.read(cx).top_row_for_test(cx))
        };
        open(&ws, cx, None);
        assert!(top(cx) > 20, "a chat opens at its end");
        ws.update(cx, |ws, cx| ws.thread.update(cx, |th, cx| th.scroll_to_row_for_test(7, cx)));
        assert_eq!(top(cx), 7);
        ws.update(cx, |ws, cx| ws.new_chat(Memory::Shared, None, cx));
        open(&ws, cx, None);
        assert_eq!(top(cx), 7);
    }

    #[gpui_kit::test]
    fn the_rail_opens_a_list_and_jumps_to_a_chapter(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let add = |text: String| {
            let note = ThreadEntry::System { ts: chrono::Utc::now(), text };
            studio.append_thread("acme-crm", StageKind::Discuss, &note).unwrap();
        };
        let fill = || (0..30).for_each(|n| add(format!("Note {n}")));
        fill();
        add(sdp_core::locked_note("You", 1));
        open(&ws, cx, None);
        assert!(cx.debug_bounds("rail").is_none(), "1 chapter needs no rail");
        fill();
        add(sdp_core::unlocked_note("You", "A new wish"));
        fill();
        open(&ws, cx, None);
        cx.run_until_parked();
        let rail = cx.debug_bounds("rail").expect("2 chapters");
        assert!(cx.debug_bounds("chapter-0").is_none());
        cx.simulate_mouse_move(rail.center(), None, Default::default());
        cx.run_until_parked();
        let row = cx.debug_bounds("chapter-0").expect("a hover opens the list");
        cx.simulate_mouse_move(row.center(), None, Default::default());
        cx.simulate_click(row.center(), Default::default());
        cx.run_until_parked();
        assert_eq!(ws.read_with(cx, |ws, cx| ws.thread.read(cx).top_row_for_test(cx)), 30);
        assert!(cx.debug_bounds("chapter-0").is_none(), "the list closes");
    }

    /// Main with 2 messages to the product manager. The test engine has no CLI, so each run failed.
    fn with_2_messages(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext) {
        for text in ["@product-manager frist", "@product-manager second"] {
            type_in(ws, cx, text);
            let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
            cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
            let engine = ws.read_with(cx, |ws, _| ws.engine.clone());
            for _ in 0..500 {
                if engine.live_run_ids().is_empty() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        open(ws, cx, None);
    }

    fn person_rows(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext) -> Vec<RowKey> {
        ws.read_with(cx, |ws, cx| {
            let rows = ws.thread.read(cx).items_for_test().iter();
            rows.filter(|i| matches!(i, ThreadItem::Person { .. })).map(ThreadItem::key).collect()
        })
    }

    #[gpui_kit::test]
    fn an_edit_opens_a_new_chat_and_keeps_the_draft(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        with_2_messages(&ws, cx);
        let rows = person_rows(&ws, cx);
        let thread = ws.read_with(cx, |ws, _| ws.thread.clone());
        let start_edit = |cx: &mut gpui_kit::VisualTestContext, at: &RowKey, text: &str| {
            thread.update(cx, |_, cx| cx.emit(ThreadEvent::Edit { at: at.clone(), text: text.into() }));
        };
        type_in(&ws, cx, "my draft");
        start_edit(cx, &rows[0], "@product-manager frist");
        assert_eq!(box_text(&ws, cx), "@product-manager frist");
        cx.simulate_keystrokes("escape");
        assert_eq!(box_text(&ws, cx), "my draft", "escape stops the edit");
        // The first message: the new chat starts with the edited text.
        start_edit(cx, &rows[0], "@product-manager frist");
        type_in(&ws, cx, "@product-manager first");
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        cx.run_until_parked();
        let id = ws.read_with(cx, |ws, _| ws.chat.clone().expect("the new chat is open"));
        let lines = te.engine.chat_items("acme-crm", StageKind::Discuss, Some(&id)).unwrap();
        assert!(matches!(&lines[0], ThreadItem::Person { text, .. } if text == "@product-manager first"));
        assert_eq!(box_text(&ws, cx), "");
        open(&ws, cx, None);
        assert_eq!(box_text(&ws, cx), "my draft");
        // A later message: a brief is on its way, and the text waits in the box of the new chat.
        start_edit(cx, &rows[1], "@product-manager second");
        type_in(&ws, cx, "@product-manager 2nd");
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        assert_eq!(box_text(&ws, cx), "@product-manager 2nd");
        ws.read_with(cx, |ws, _| assert!(ws.chat.is_some() && ws.chat != Some(id.clone())));
    }

    /// Feature Lock is open and has a list of 2 features; the second one has no size.
    fn with_features(cx: &mut TestAppContext) -> Shown<'_> {
        use sdp_core::{Estimate, FeatureEstimate, Size};
        let (te, ws, cx) = with_project(cx);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let (slug, stage) = ("acme-crm", StageKind::FeatureLock);
        let state = |status| sdp_core::StageState { status, ..Default::default() };
        studio.write_stage(slug, StageKind::Discuss, &state(StageStatus::Locked)).unwrap();
        studio.write_stage(slug, stage, &state(StageStatus::Active)).unwrap();
        let ts = chrono::Utc::now();
        let done = sdp_core::RunStatus::Done;
        studio.append_thread(slug, stage, &ThreadEntry::run_started(ts, "fl", "pm", RunPurpose::FeatureList)).unwrap();
        studio.append_thread(slug, stage, &ThreadEntry::run_ended(ts, "fl", done, "", None)).unwrap();
        let f = |n: u32, size| FeatureEstimate {
            id: format!("f{n}"),
            name: format!("Feature {n}"),
            size,
            effort_hours: Some(8),
            approach: "Plain.".into(),
            order: Some(n),
            risk: Some(sdp_core::Risk::Low),
            start_day: Some(n),
            end_day: Some(n),
            ..Default::default()
        };
        let features = vec![f(1, Some(Size::S)), f(2, None)];
        te.engine.save_estimate(slug, Estimate { features, ..Default::default() }).unwrap();
        ws.update(cx, |ws, cx| ws.select(slug.into(), stage, cx));
        cx.run_until_parked();
        (te, ws, cx)
    }

    /// Lets the timers of the app run out.
    fn wait(cx: &mut gpui_kit::VisualTestContext, ms: u64) {
        cx.executor().advance_clock(std::time::Duration::from_millis(ms));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn toast_marks_seen(cx: &mut TestAppContext) {
        use crate::shell::store::SettingsStore;
        let (mut te, ws, cx) = with_features(cx);
        let path = te.dir.path().join("settings.toml");
        std::fs::write(&path, "studio_repo = \"/s\"\nfuture = 1\n").unwrap();
        let read = || SettingsStore::open(path.clone()).0;
        cx.update(|_, cx| cx.set_global(read()));
        cx.update(|window, _| window.activate_window());
        let toast = |ws: &Workspace| ws.notifier.toast().map(|note| note.title.clone());
        ws.update(cx, |ws, cx| ws.watch_badges(cx));
        wait(cx, 1000);
        ws.read_with(cx, |ws, _| {
            assert_eq!(toast(ws), None);
            assert_eq!(ws.progress.as_ref().unwrap().projects, [("acme-crm".to_string(), 0)]);
        });
        let table = table(&ws, cx);
        table.update(cx, |t, cx| t.set_cell(1, crate::views::feature_table::Column::Size, "M", cx));
        table.update(cx, |t, cx| t.save(cx));
        pump(&mut te, &ws, cx);
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Lock, window, cx)));
        // Another app is in front: the badge waits for the person.
        cx.deactivate_window();
        pump(&mut te, &ws, cx);
        wait(cx, 1000);
        assert!(read().settings.seen_badges.is_empty());
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        wait(cx, 1000);
        wait(cx, 2000);
        ws.read_with(cx, |ws, _| {
            assert_eq!(toast(ws).as_deref(), Some("Badge unlocked: First Lock"));
            // The gate and the lock of 1 stage.
            assert_eq!(ws.progress.as_ref().unwrap().projects, [("acme-crm".to_string(), 150)]);
        });
        assert!(read().settings.seen_badges.contains("first-lock"));
        assert!(std::fs::read_to_string(&path).unwrap().contains("future = 1"), "the other keys stay");
        wait(cx, 4000);
        ws.read_with(cx, |ws, _| assert_eq!(toast(ws), None, "it goes away by itself"));
        // The next start does not show it again.
        let engine = te.engine.clone();
        cx.update(|_, cx| cx.set_global(read()));
        let (again, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        again.update(cx, |ws, cx| ws.watch_badges(cx));
        wait(cx, 1000);
        again.read_with(cx, |ws, _| assert!(toast(ws).is_none() && ws.progress.is_some()));
    }

    #[gpui_kit::test]
    fn a_badge_earned_while_muted_shows_when_the_mute_ends(cx: &mut TestAppContext) {
        use crate::shell::notifier::MuteChoice;
        use crate::shell::store::SettingsStore;
        let (mut te, ws, cx) = with_features(cx);
        let path = te.dir.path().join("settings.toml");
        std::fs::write(&path, "studio_repo = \"/s\"\n").unwrap();
        cx.update(|_, cx| cx.set_global(SettingsStore::open(path.clone()).0));
        cx.update(|window, _| window.activate_window());
        let toast = |ws: &Workspace| ws.notifier.toast().map(|note| note.title.clone());
        ws.update(cx, |ws, cx| ws.watch_badges(cx));
        wait(cx, 1000);
        ws.update(cx, |ws, cx| ws.set_mute(MuteChoice::Hour.mute(), cx));
        let table = table(&ws, cx);
        table.update(cx, |t, cx| t.set_cell(1, crate::views::feature_table::Column::Size, "M", cx));
        table.update(cx, |t, cx| t.save(cx));
        pump(&mut te, &ws, cx);
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Lock, window, cx)));
        pump(&mut te, &ws, cx);
        wait(cx, 1000);
        wait(cx, 3000);
        ws.read_with(cx, |ws, _| assert_eq!(toast(ws), None));
        assert!(!std::fs::read_to_string(&path).unwrap().contains("first-lock"), "it is not seen yet");
        // The mute ends by itself.
        wait(cx, 3_595_000);
        ws.read_with(cx, |ws, _| assert_eq!(toast(ws), None));
        wait(cx, 1000);
        wait(cx, 1000);
        wait(cx, 2000);
        ws.read_with(cx, |ws, _| assert_eq!(toast(ws).as_deref(), Some("Badge unlocked: First Lock")));
        wait(cx, 4000);
        ws.update(cx, |ws, cx| ws.set_mute(MuteChoice::On.mute(), cx));
        ws.update(cx, |ws, cx| ws.set_mute(MuteChoice::Off.mute(), cx));
        wait(cx, 1000);
        wait(cx, 2000);
        ws.read_with(cx, |ws, _| assert_eq!(toast(ws), None, "1 time"));
    }

    #[gpui_kit::test]
    fn the_achievements_page_opens_and_closes(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.update(cx, |ws, cx| ws.show_achievements(true, cx));
        wait(cx, 1000);
        ws.read_with(cx, |ws, _| {
            assert_eq!((&ws.page, ws.title().as_deref()), (&Page::Achievements, Some("Achievements")));
        });
        cx.dispatch_action(super::CloseSheet);
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Stage));
        ws.update(cx, |ws, cx| ws.show_achievements(true, cx));
        cx.dispatch_action(super::NextStage);
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Achievements, "the keys of a stage work on a stage"));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Stage, "a stage closes the page"));
        // It closes to the page where the person was.
        ws.update(cx, |ws, cx| {
            ws.open_page(Page::Home, cx);
            ws.show_achievements(true, cx);
            ws.show_achievements(false, cx);
        });
        ws.read_with(cx, |ws, _| assert_eq!(ws.page, Page::Home));
    }

    type Table = gpui_kit::Entity<crate::views::feature_table::FeatureTable>;

    fn table(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext) -> Table {
        ws.read_with(cx, |ws, cx| ws.thread.read(cx).table())
    }

    /// What the engine told, as the app gets it.
    fn pump(
        te: &mut crate::test_util::TestEngine,
        ws: &gpui_kit::Entity<Workspace>,
        cx: &mut gpui_kit::VisualTestContext,
    ) {
        let news: Vec<_> = std::iter::from_fn(|| te.rx.try_recv().ok()).collect();
        ws.update(cx, |ws, cx| ws.apply_updates(news, cx));
        cx.run_until_parked();
    }

    #[gpui_kit::test]
    fn save_calls_engine(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (mut te, ws, cx) = with_features(cx);
        let versions = |te: &crate::test_util::TestEngine| te.engine.estimate_versions("acme-crm").unwrap();
        assert_eq!(versions(&te), [1]);
        ws.read_with(cx, |ws, _| {
            assert_eq!(labels(ws), ["Complete the feature list: size for 1 of 2 features"]);
        });
        let table = table(&ws, cx);
        table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx)));
        table.update(cx, |t, cx| t.set_cell(1, Column::Size, "M", cx));
        cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, Column::Name, window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Sign-in");
        cx.simulate_keystrokes("enter");
        table.read_with(cx, |t, cx| assert!(t.is_dirty(cx) && t.draft_for_test().features[0].name == "Sign-in"));
        // A lock with changes on screen would leave them out.
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Lock, window, cx)));
        ws.read_with(cx, |ws, _| assert!(ws.notice.as_ref().unwrap().contains("Save or discard")));
        cx.run_until_parked();
        let save = cx.debug_bounds("save-features").expect("a Save button");
        cx.simulate_click(save.center(), gpui_kit::Modifiers::default());
        assert_eq!(versions(&te), [1, 2]);
        pump(&mut te, &ws, cx);
        table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx)));
        ws.read_with(cx, |ws, _| assert_eq!(labels(ws), ["Lock Feature Lock"]));
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Lock, window, cx)));
        table.update(cx, |t, cx| t.set_cell(1, Column::Size, "S", cx));
        table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx), "a locked list does not change"));
    }

    /// Text in a cell that is still open is a change too.
    #[gpui_kit::test]
    fn an_open_cell_is_not_lost(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (te, ws, cx) = with_features(cx);
        let table = table(&ws, cx);
        let type_name = |cx: &mut gpui_kit::VisualTestContext, text: &str| {
            cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, Column::Name, window, cx)));
            cx.run_until_parked();
            table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx), "an open cell alone is no change"));
            cx.simulate_keystrokes("cmd-a");
            cx.simulate_input(text);
        };
        type_name(cx, "Sign-in");
        table.read_with(cx, |t, cx| assert!(t.is_dirty(cx)));
        // A new list comes in: the text stays.
        let other = te.engine.stage_view("acme-crm", StageKind::FeatureLock).unwrap().estimate.unwrap();
        te.engine.save_estimate("acme-crm", other).unwrap();
        ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
        table.read_with(cx, |t, cx| assert!(t.is_dirty(cx) && t.is_behind(cx)));
        table.update(cx, |t, cx| t.discard(cx));
        // Another project and back.
        type_name(cx, "Log-in");
        table.update(cx, |t, cx| {
            let saved = t.saved_for_test().clone();
            t.set_data("other", Default::default(), true, cx);
            t.set_data("acme-crm", saved, true, cx);
        });
        table.read_with(cx, |t, _| assert_eq!(t.draft_for_test().features[0].name, "Log-in"));
    }

    /// A text that the list refuses cannot go into the draft, so the cell itself waits for the person.
    #[gpui_kit::test]
    fn a_refused_text_waits_in_its_project(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (te, ws, cx) = with_features(cx);
        te.engine.create_project(ProjectConfig::new("Beta", "B", Track::Fixed)).unwrap();
        let table = table(&ws, cx);
        cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, Column::Days, window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("3 to 5");
        for round in 1..=2 {
            ws.update(cx, |ws, cx| ws.select("beta".into(), StageKind::FeatureLock, cx));
            cx.run_until_parked();
            table.read_with(cx, |t, cx| assert_eq!(t.open_text_for_test(cx), None, "not in Beta"));
            ws.read_with(cx, |ws, _| assert_eq!(ws.notice, None, "nothing is lost"));
            // A newer list comes in while the person is away.
            let mut list = te.engine.stage_view("acme-crm", StageKind::FeatureLock).unwrap().estimate.unwrap();
            list.features[1].summary = format!("round {round}");
            te.engine.save_estimate("acme-crm", list).unwrap();
            ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::FeatureLock, cx));
            cx.run_until_parked();
            table.read_with(cx, |t, cx| {
                assert_eq!(t.open_text_for_test(cx).as_deref(), Some("3 to 5"));
                assert!(t.is_dirty(cx) && t.is_behind(cx));
            });
        }
        // The text was the only change, so without it the table shows the newer list.
        table.update(cx, |t, cx| t.cancel_edit(cx));
        table.read_with(cx, |t, cx| {
            assert!(!t.is_dirty(cx));
            assert_eq!(t.draft_for_test().features[1].summary, "round 2");
        });
    }

    /// Changes that nobody can save or discard would stop each restart of the engine.
    #[gpui_kit::test]
    fn changes_on_a_locked_list_can_be_discarded(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (te, ws, cx) = with_features(cx);
        let table = table(&ws, cx);
        table.update(cx, |t, cx| t.set_cell(1, Column::Size, "L", cx));
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let state = sdp_core::StageState { status: StageStatus::Locked, ..Default::default() };
        studio.write_stage("acme-crm", StageKind::FeatureLock, &state).unwrap();
        ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
        cx.run_until_parked();
        table.read_with(cx, |t, cx| assert!(t.is_dirty(cx)));
        assert!(cx.debug_bounds("save-features").is_none());
        let discard = cx.debug_bounds("discard-features").expect("a button to discard");
        cx.simulate_click(discard.center(), Default::default());
        table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx)));
    }

    /// A lock comes in with a sync. The table takes no text any more, so the person gets it to copy, 1 time.
    #[gpui_kit::test]
    fn a_lock_gives_the_text_of_an_open_cell_back(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        for (col, text, expected) in [
            (Column::Name, "Sign in", Some("Your text in Feature 1, Feature was not saved: Sign in")),
            (Column::Days, "3 to 5", Some("Your text in Feature 1, Days was not saved: 3 to 5")),
            (Column::Days, "", None),
        ] {
            let (te, ws, cx) = with_features(cx);
            let table = table(&ws, cx);
            cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, col, window, cx)));
            cx.run_until_parked();
            if expected.is_some() {
                cx.simulate_keystrokes("cmd-a");
                cx.simulate_input(text);
            }
            let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
            let state = sdp_core::StageState { status: StageStatus::Locked, ..Default::default() };
            studio.write_stage("acme-crm", StageKind::FeatureLock, &state).unwrap();
            ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
            cx.run_until_parked();
            table.read_with(cx, |t, cx| {
                assert_eq!(t.open_text_for_test(cx), None);
                assert!(!t.is_dirty(cx), "the table shows the locked list");
            });
            ws.read_with(cx, |ws, _| assert_eq!(ws.notice.as_deref(), expected));
            ws.update(cx, |ws, cx| {
                ws.notice = None;
                ws.refresh_view(false, cx);
            });
            ws.read_with(cx, |ws, _| assert_eq!(ws.notice, None, "1 time"));
        }
    }

    /// The person only opened a cell, and gives it up after a newer list came in: there is nothing to keep.
    #[gpui_kit::test]
    fn escape_takes_the_newer_list(cx: &mut TestAppContext) {
        use crate::views::feature_table::{Column, cell_value};
        let (te, ws, cx) = with_features(cx);
        let table = table(&ws, cx);
        // The person can also write the old value again, in the same way or in another one.
        let cases =
            [("escape", Column::Name, None), ("enter", Column::Name, Some("")), ("enter", Column::Order, Some("0"))];
        for (end, col, again) in cases {
            cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, col, window, cx)));
            cx.run_until_parked();
            let old = table.read_with(cx, |t, _| cell_value(&t.draft_for_test().features[0], col));
            cx.simulate_keystrokes("cmd-a");
            cx.simulate_input("Half a word");
            table.read_with(cx, |t, cx| assert!(t.is_dirty(cx), "the text is in the cell: {end} {again:?}"));
            for note in ["one", "two"] {
                let mut list = te.engine.stage_view("acme-crm", StageKind::FeatureLock).unwrap().estimate.unwrap();
                list.features[1].summary = format!("{col:?} {end} {note}");
                te.engine.save_estimate("acme-crm", list).unwrap();
                ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
            }
            if let Some(zero) = again {
                cx.simulate_keystrokes("cmd-a");
                cx.simulate_input(&format!("{zero}{old}"));
            }
            cx.simulate_keystrokes(end);
            table.read_with(cx, |t, cx| {
                assert!(!t.is_dirty(cx), "{end} {again:?}");
                assert_eq!(t.draft_for_test().features[1].summary, format!("{col:?} {end} two"));
            });
        }
    }

    /// The box shows 1 line. A text with more lines is not changed by a look at it.
    #[gpui_kit::test]
    fn a_cell_with_lines_opens_without_a_change(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (te, ws, cx) = with_features(cx);
        let table = table(&ws, cx);
        let mut list = te.engine.stage_view("acme-crm", StageKind::FeatureLock).unwrap().estimate.unwrap();
        list.features[0].summary = "First\nsecond\tthird".into();
        te.engine.save_estimate("acme-crm", list).unwrap();
        ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
        cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, Column::Summary, window, cx)));
        cx.run_until_parked();
        table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx), "open"));
        cx.simulate_keystrokes("enter");
        table.read_with(cx, |t, cx| {
            assert!(!t.is_dirty(cx), "closed");
            assert_eq!(t.draft_for_test().features[0].summary, "First\nsecond\tthird");
        });
    }

    /// A list that came with a sync has no run in this chat.
    #[gpui_kit::test]
    fn a_list_without_its_run_still_shows_the_table(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (te, ws, cx) = with_features(cx);
        let file = te.engine.stage_dir("acme-crm", StageKind::FeatureLock).join("thread.jsonl");
        std::fs::write(file, "").unwrap();
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::FeatureLock, cx));
        table(&ws, cx).update(cx, |t, cx| t.set_cell(1, Column::Size, "M", cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("save-features").is_some());
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("save-features").is_none(), "only in Feature Lock");
    }

    /// The address of a picture can carry text of the project to another computer.
    #[gpui_kit::test]
    fn a_picture_in_a_result_is_never_fetched(cx: &mut TestAppContext) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let asked = std::sync::Arc::new(AtomicUsize::new(0));
        let count = asked.clone();
        let client = gpui_kit::http_client::FakeHttpClient::create(move |_| {
            count.fetch_add(1, Ordering::SeqCst);
            async { Err(std::io::Error::other("no network").into()) }
        });
        cx.update(|cx| cx.set_http_client(client));
        let (te, ws, cx) = with_project(cx);
        let dir = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts/research");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.md"), "# A\n\n![chart](https://evil.test/a.png?plan=secret)\n").unwrap();
        ws.update(cx, |ws, cx| ws.open_file("artifacts", "research/x.md", "X", cx));
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, _| window.refresh());
        }
        assert_eq!(asked.load(Ordering::SeqCst), 0);
    }

    /// The run starts from the saved list, so changes on screen would get lost.
    #[gpui_kit::test]
    fn no_agent_revises_the_list_while_there_are_unsaved_changes(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (te, ws, cx) = with_features(cx);
        table(&ws, cx).update(cx, |t, cx| t.set_cell(1, Column::Size, "M", cx));
        let refused = |cx: &mut gpui_kit::VisualTestContext| {
            let runs = te.engine.runs("acme-crm").unwrap();
            assert_eq!(runs.len(), 1, "only the run that wrote the list: {runs:?}");
            let text = ws.update(cx, |ws, _| ws.notice.take());
            assert_eq!(text.as_deref(), Some("Save or discard your changes to the feature list first."));
        };
        type_in(&ws, cx, "/features split the import");
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        cx.run_until_parked();
        refused(cx);
        ws.update(cx, |ws, cx| ws.run_step(StepAction::MakeFeatureList, cx));
        refused(cx);
        ws.update(cx, |ws, cx| ws.retry_run("fl", cx));
        refused(cx);
        // The table is in Main. From another chat the person sees the table and the reason.
        let chat = te.engine.new_chat("acme-crm", StageKind::FeatureLock, Memory::Shared, None).unwrap();
        ws.update(cx, |ws, cx| ws.open_chat("acme-crm".into(), StageKind::FeatureLock, Some(chat.id), cx));
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.confirmed(Confirm::Lock, window, cx)));
        ws.read_with(cx, |ws, _| assert_eq!(ws.chat, None));
        refused(cx);
    }

    /// The size comes from the disk entry: a very large file is never read.
    #[gpui_kit::test]
    fn an_open_file_that_grows_too_long_says_so(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let dir = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts/research");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("x.md"), "# A\nOne").unwrap();
        ws.update(cx, |ws, cx| ws.open_file("artifacts", "research/x.md", "X", cx));
        ws.read_with(cx, |ws, _| assert!(ws.viewer.is_some()));
        std::fs::File::create(dir.join("x.md")).unwrap().set_len(600_000).unwrap();
        ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
        ws.read_with(cx, |ws, _| {
            assert!(ws.viewer.is_none());
            assert_eq!(ws.notice.as_deref(), Some("research/x.md is too long to show here."));
        });
    }

    #[gpui_kit::test]
    fn a_new_version_does_not_take_unsaved_changes(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (mut te, ws, cx) = with_features(cx);
        let table = table(&ws, cx);
        table.update(cx, |t, cx| t.set_cell(1, Column::Size, "M", cx));
        let other = te.engine.stage_view("acme-crm", StageKind::FeatureLock).unwrap().estimate.unwrap();
        te.engine.save_estimate("acme-crm", other).unwrap();
        pump(&mut te, &ws, cx);
        table.read_with(cx, |t, cx| assert!(t.is_dirty(cx) && t.is_behind(cx)));
        // Another stage and back: the changes are still there.
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::FeatureLock, cx));
        table.read_with(cx, |t, _| assert_eq!(t.draft_for_test().features[1].size, Some(sdp_core::Size::M)));
        table.update(cx, |t, cx| t.restore(1, cx));
        assert_eq!(te.engine.estimate_versions("acme-crm").unwrap(), [1, 2], "first save or discard");
        table.update(cx, |t, cx| t.discard(cx));
        table.read_with(cx, |t, cx| assert!(!t.is_dirty(cx) && !t.is_behind(cx)));
        table.update(cx, |t, cx| t.restore(1, cx));
        assert_eq!(te.engine.estimate_versions("acme-crm").unwrap(), [1, 2, 3]);
        table.read_with(cx, |t, cx| assert_eq!((t.is_dirty(cx), t.draft_for_test().version), (false, 3)));
    }

    /// As with each way off the page: the open cell stays open with its text.
    #[gpui_kit::test]
    fn back_keeps_the_text_of_an_open_cell(cx: &mut TestAppContext) {
        use crate::views::feature_table::Column;
        let (_te, ws, cx) = with_features(cx);
        let table = table(&ws, cx);
        cx.update(|window, cx| table.update(cx, |t, cx| t.edit(0, Column::Name, window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Sign-in");
        cx.simulate_keystrokes("cmd-alt-left");
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_ne!(ws.selected.as_ref().unwrap().1, StageKind::FeatureLock));
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::FeatureLock, cx));
        cx.run_until_parked();
        table.read_with(cx, |t, cx| assert_eq!(t.open_text_for_test(cx).as_deref(), Some("Sign-in")));
    }

    #[gpui_kit::test]
    fn the_features_command_starts_the_run(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_features(cx);
        type_in(&ws, cx, "/features split the import");
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice, None));
        let said = te.engine.chat_items("acme-crm", StageKind::FeatureLock, None).unwrap();
        assert!(said.iter().any(|i| matches!(i, ThreadItem::Person { text, .. } if text == "split the import")));
        let runs = te.engine.runs("acme-crm").unwrap();
        assert_eq!(runs.iter().filter(|r| r.purpose == RunPurpose::FeatureList).count(), 2);
    }

    #[gpui_kit::test]
    fn a_research_file_opens_in_the_viewer(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let dir = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts/research");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("billing.md"), "# Billing\nUse [Stripe](https://stripe.com).\n## Fees\nLow.").unwrap();
        let file = "research/billing.md";
        ws.update(cx, |ws, cx| ws.open_file("artifacts", file, "Billing", cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| {
            let v = ws.viewer.as_ref().unwrap();
            assert_eq!((v.title.as_str(), v.sources.len()), ("Billing", 1));
        });
        // The draft stays behind the question.
        type_in(&ws, cx, "is this right?");
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.ask_about_file(window, cx)));
        cx.run_until_parked();
        assert_eq!(box_text(&ws, cx), "@product-trend-researcher about \"Billing\": is this right?");
        // A new result shows at once.
        std::fs::write(dir.join("billing.md"), "# Billing v2").unwrap();
        let state = te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap().state;
        let update = EngineUpdate::Stage { project: "acme-crm".into(), stage: StageKind::Discuss, state };
        let scroll = ws.read_with(cx, |ws, _| ws.viewer.as_ref().unwrap().scroll.clone());
        ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        let mark = gpui_kit::point(gpui_kit::px(0.), gpui_kit::px(-7.));
        scroll.set_offset(mark);
        ws.read_with(cx, |ws, _| assert_eq!(ws.viewer.as_ref().unwrap().scroll.offset(), mark, "the place stays"));
        ws.read_with(cx, |ws, _| assert!(ws.viewer.as_ref().unwrap().text.ends_with("v2")));
        // Escape closes it, and so does another stage.
        cx.dispatch_action(super::CloseSheet);
        ws.read_with(cx, |ws, _| assert!(ws.viewer.is_none()));
        ws.update(cx, |ws, cx| ws.open_file("artifacts", file, "Billing", cx));
        cx.dispatch_action(super::NextStage);
        ws.read_with(cx, |ws, _| assert!(ws.viewer.is_none()));
        // The file belongs to the stage page, so another page closes it.
        ws.update(cx, |ws, cx| {
            ws.select("acme-crm".into(), StageKind::Discuss, cx);
            ws.open_file("artifacts", file, "Billing", cx);
            assert!(ws.viewer.is_some());
            ws.open_page(Page::Home, cx);
            assert!(ws.viewer.is_none());
            ws.select("acme-crm".into(), StageKind::FeatureLock, cx);
        });
        ws.update(cx, |ws, cx| ws.open_file("artifacts", "../../../project.toml", "x", cx));
        ws.read_with(cx, |ws, _| assert!(ws.viewer.is_none() && ws.notice.is_some()));
    }

    /// ⌘↩ belongs to the field that has the focus.
    #[gpui_kit::test]
    fn send_key_works_in_the_focused_field_only(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let thread_len = |ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext| {
            cx.run_until_parked();
            ws.read_with(cx, |_, _| te.engine.stage_view("acme-crm", StageKind::Discuss).unwrap().thread.len())
        };
        type_in(&ws, cx, "a draft");
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.ask_unlock(window, cx)));
        cx.simulate_keystrokes("cmd-enter");
        assert_eq!((box_text(&ws, cx).as_str(), thread_len(&ws, cx)), ("a draft", 0), "the reason field sends nothing");
        // A question card sends its answers, not the draft.
        let q = sdp_core::Question {
            id: "r1-q1".into(),
            text: "When?".into(),
            criterion: "constraints".into(),
            gain: 3,
            options: vec![],
            web: false,
        };
        let cards = ws.read_with(cx, |ws, cx| ws.thread.read(cx).cards());
        cx.update(|window, cx| {
            cards.update(cx, |c, cx| {
                c.set_data(Some(("acme-crm".into(), StageKind::Discuss)), vec![q], Default::default(), true, cx);
                c.type_for_test("r1-q1", "March", window, cx);
            })
        });
        // The cards are drawn by the workspace only under a score, so the key goes there by hand.
        cx.update(|window, cx| ws.update(cx, |ws, cx| ws.send_from_focus(window, cx)));
        assert_eq!(box_text(&ws, cx), "a draft");
        let answers = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("inputs/answers.md");
        assert!(std::fs::read_to_string(answers).unwrap().contains("A: March"));
        // In the box, the draft goes out.
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.focus(window, cx)));
        cx.simulate_keystrokes("cmd-enter");
        assert_eq!(box_text(&ws, cx), "");
    }

    /// A sync can bring a review whose stage file is older.
    #[gpui_kit::test]
    fn the_ring_and_the_gate_line_show_1_score(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let review = sdp_core::PlanReview {
            summary: "A CRM.".into(),
            criteria: sdp_core::RUBRIC
                .iter()
                .map(|(id, _, _)| sdp_core::CriterionScore { id: id.to_string(), score: 72, reason: "ok".into() })
                .collect(),
            questions: vec![],
            features: vec![sdp_core::FeatureBrief { name: "Login".into(), summary: "Email".into() }],
        };
        let file = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts/plan-review.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, serde_json::to_vec(&review).unwrap()).unwrap();
        ws.update(cx, |ws, cx| ws.select("acme-crm".into(), StageKind::Discuss, cx));
        ws.read_with(cx, |ws, _| {
            let view = ws.view.as_ref().unwrap();
            assert_eq!((view.state.score, view.score()), (None, Some(72)));
            assert!(view.gate.checks.iter().any(|c| c.needs.contains("now 72")), "{:?}", view.gate);
        });
    }

    fn click(selector: &'static str, cx: &mut gpui_kit::VisualTestContext) {
        let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
        cx.simulate_click(bounds.center(), Default::default());
        cx.run_until_parked();
    }

    /// The folder is refused in the middle of work: all texts stay, and the page never says "no projects".
    #[gpui_kit::test]
    fn a_refused_studio_loses_no_text(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let review = sdp_core::PlanReview {
            summary: "A CRM.".into(),
            criteria: sdp_core::RUBRIC
                .iter()
                .map(|(id, _, _)| sdp_core::CriterionScore { id: id.to_string(), score: 72, reason: "ok".into() })
                .collect(),
            questions: vec![sdp_core::Question {
                id: "r1-q1".into(),
                text: "When?".into(),
                criterion: "constraints".into(),
                gain: 3,
                options: vec![],
                web: false,
            }],
            features: vec![sdp_core::FeatureBrief { name: "Login".into(), summary: "Email".into() }],
        };
        let file = te.engine.stage_dir("acme-crm", StageKind::Discuss).join("artifacts/plan-review.json");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, serde_json::to_vec(&review).unwrap()).unwrap();
        let chat = te.engine.new_chat("acme-crm", StageKind::Discuss, sdp_core::Memory::Shared, None).unwrap().id;
        ws.update(cx, |ws, cx| ws.open_chat("acme-crm".into(), StageKind::Discuss, Some(chat.clone()), cx));
        cx.run_until_parked();
        type_in(&ws, cx, "a draft");
        let cards = ws.read_with(cx, |ws, cx| ws.thread.read(cx).cards());
        cx.update(|window, cx| cards.update(cx, |c, cx| c.type_for_test("r1-q1", "March", window, cx)));
        let refused = |cx: &mut gpui_kit::VisualTestContext| {
            cx.run_until_parked();
            ws.read_with(cx, |ws, _| ws.alerts.iter().any(|a| a.id == AlertId::StudioFolder))
        };
        assert!(!refused(cx));

        let closed = crate::test_util::Closed::new(&te.dir.path().join("studio"));
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        assert!(refused(cx), "a send that fails");
        assert_eq!(box_text(&ws, cx), "a draft");
        ws.update(cx, |ws, cx| {
            ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx);
            ws.refresh_view(false, cx);
        });
        assert!(refused(cx));
        ws.read_with(cx, |ws, cx| {
            let alert = ws.alerts.first().unwrap();
            assert!(alert.text.starts_with("AI-SDP has no right to use this folder: "), "{}", alert.text);
            assert_eq!((ws.projects.len(), ws.chat.as_deref()), (1, Some(chat.as_str())));
            assert!(cards.read(cx).unsent(cx).is_some());
        });
        assert!(cx.debug_bounds("open-privacy").is_none());
        click("alert-action-StudioFolder", cx);
        assert!(refused(cx), "it is still closed");

        drop(closed);
        // The table gave back a text that it could not save: this note is its only copy.
        let kept = "Your text in Login, Days was not saved: 3 to 5";
        ws.update(cx, |ws, _| ws.notice = Some(kept.into()));
        click("alert-action-StudioFolder", cx);
        assert!(!refused(cx));
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice.as_deref(), Some(kept)));
        ws.update(cx, |ws, cx| {
            ws.notice = Some("Could not read this chat".into());
            ws.read_again(cx);
            assert_eq!(ws.notice, None);
        });
        assert_eq!(box_text(&ws, cx), "a draft");
        ws.read_with(cx, |ws, cx| {
            assert!(ws.view.is_some() && ws.composer.read(cx).enabled_for_test());
            assert_eq!((ws.chat.as_deref(), cards.read(cx).open_ids()), (Some(chat.as_str()), vec!["r1-q1"]));
            assert!(cards.read(cx).unsent(cx).is_some());
        });
    }

    /// The studio opened, but its projects folder is refused.
    #[gpui_kit::test]
    fn refused_projects_are_not_no_projects(cx: &mut TestAppContext) {
        let te = crate::test_util::test_engine();
        te.engine.create_project(ProjectConfig::new("Acme CRM", "Acme", Track::Fixed)).unwrap();
        let _closed = crate::test_util::Closed::new(&te.dir.path().join("studio/projects"));
        cx.update(|cx| {
            gpui_kit::init(cx);
            super::bind_keys(cx);
            let file = te.dir.path().join("settings.toml");
            cx.set_global(crate::shell::store::SettingsStore::open(file).0);
        });
        let engine = te.engine.clone();
        let (ws, cx) = cx.add_window_view(|window, cx| Workspace::new(engine, window, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert_eq!(ws.alerts.first().map(|a| a.id), Some(AlertId::StudioFolder)));
        assert!(cx.debug_bounds("projects-refused").is_some(), "the sidebar");
        assert!(cx.debug_bounds("home-start").is_none());
        ws.update(cx, |ws, cx| ws.open_page(Page::Office, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("office-new-project").is_none());
    }

    /// 1 refused project is not a refused studio: the others stay, and the person hears about it.
    #[gpui_kit::test]
    fn one_refused_project_hides_no_other(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        te.engine.create_project(ProjectConfig::new("Beta", "B", Track::Fixed)).unwrap();
        let _closed = crate::test_util::Closed::new(&te.dir.path().join("studio/projects/acme-crm"));
        ws.update(cx, |ws, cx| {
            ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx);
            ws.refresh_view(false, cx);
        });
        cx.run_until_parked();
        ws.read_with(cx, |ws, cx| {
            let names: Vec<_> = ws.projects.iter().map(|p| p.config.slug.as_str()).collect();
            assert_eq!(names, ["beta"]);
            assert!(ws.notice.as_ref().is_some_and(|n| n.contains("Could not read acme-crm")), "{:?}", ws.notice);
            assert_eq!(ws.home.read(cx).data.as_ref().unwrap().problems.len(), 1);
            assert!(ws.alerts.iter().all(|a| a.id != AlertId::StudioFolder));
        });
        // It is the only one: still not "no projects".
        std::fs::remove_dir_all(te.dir.path().join("studio/projects/beta")).unwrap();
        ws.update(cx, |ws, cx| {
            ws.apply_updates(vec![EngineUpdate::ProjectsChanged], cx);
            ws.open_page(Page::Office, cx);
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("projects-refused").is_some() && cx.debug_bounds("office-new-project").is_none());
    }

    /// "Don't Allow" gives an error that a test cannot make, so the test sets what Home finds.
    #[gpui_kit::test]
    fn the_alert_of_macos_opens_system_settings(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        ws.update(cx, |ws, cx| {
            ws.home.update(cx, |home, cx| {
                (home.refused, home.by_macos) = (true, true);
                cx.notify();
            })
        });
        cx.run_until_parked();
        assert_eq!(cx.opened_url(), None);
        click("open-privacy", cx);
        assert!(cx.opened_url().unwrap().ends_with("?Privacy_FilesAndFolders"));
    }

    #[gpui_kit::test]
    fn achievements_that_cannot_be_read_show_no_numbers(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let _closed = crate::test_util::Closed::new(&te.dir.path().join("studio"));
        ws.update(cx, |ws, cx| ws.show_achievements(true, cx));
        cx.run_until_parked();
        assert!(cx.debug_bounds("xp-reading").is_some());
        cx.executor().advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        assert!(cx.debug_bounds("xp-unread").is_some());
    }

    /// Only a stage folder is refused, so Home has no alert: the notice says it.
    #[gpui_kit::test]
    fn a_refused_stage_has_a_notice(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let _closed = crate::test_util::Closed::new(&te.engine.stage_dir("acme-crm", StageKind::Discuss));
        ws.update(cx, |ws, cx| ws.refresh_view(false, cx));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert!(ws.notice.is_some() || !ws.alerts.is_empty()));
    }

    #[gpui_kit::test]
    fn an_old_notice_goes_away(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        let old = |cx: &mut gpui_kit::VisualTestContext| {
            ws.update(cx, |ws, _| ws.notice = Some("Answers not sent".into()));
        };
        old(cx);
        cx.dispatch_action(super::NextStage);
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice, None, "another stage"));
        old(cx);
        let cards = ws.read_with(cx, |ws, cx| ws.thread.read(cx).cards());
        cards.update(cx, |_, cx| cx.emit(super::QuestionCardsEvent::Sent));
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice, None, "a good send"));
        old(cx);
        type_in(&ws, cx, "hello");
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
        ws.read_with(cx, |ws, _| assert_eq!(ws.notice, None, "a sent message"));
    }

    /// Types into the box like a person, key by key.
    fn keys(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext, text: &str) {
        let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
        cx.update(|window, cx| composer.update(cx, |c, cx| c.focus(window, cx)));
        cx.run_until_parked();
        cx.simulate_input(text);
        cx.run_until_parked();
    }

    fn list(ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext) -> Option<(usize, String)> {
        use crate::views::popups::Row;
        ws.read_with(cx, |ws, cx| {
            let popup = ws.composer.read(cx).popup_for_test()?;
            let name = match &popup.rows[popup.now] {
                Row::Agent(a) => a.id.clone(),
                Row::Command(name, _) => name.to_string(),
            };
            Some((popup.rows.len(), name))
        })
    }

    #[gpui_kit::test]
    fn the_agent_list_opens_and_puts_a_name_in_the_box(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let stage = te.engine.stage_agents("acme-crm", StageKind::Discuss);
        keys(&ws, cx, "@");
        assert_eq!(list(&ws, cx).unwrap().1, stage[0], "the lead");
        cx.simulate_keystrokes("down");
        assert_eq!(list(&ws, cx).unwrap().1, stage[1]);
        cx.simulate_keystrokes("up up");
        assert!(!stage.contains(&list(&ws, cx).unwrap().1), "it goes round to the last agent of all");
        cx.simulate_keystrokes("escape");
        assert_eq!((list(&ws, cx), box_text(&ws, cx).as_str()), (None, "@"));
        keys(&ws, cx, "product-man");
        cx.simulate_keystrokes("enter");
        assert_eq!((list(&ws, cx), box_text(&ws, cx).as_str()), (None, "@product-manager "));
        keys(&ws, cx, "hello");
        assert_eq!(box_text(&ws, cx), "@product-manager hello", "the cursor is behind the name");
        keys(&ws, cx, " @no-such-agent");
        assert_eq!(list(&ws, cx), None);
    }

    #[gpui_kit::test]
    fn a_command_runs_in_the_app_and_goes_to_no_agent(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        let send = |ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext, text: &str| {
            type_in(ws, cx, text);
            let composer = ws.read_with(cx, |ws, _| ws.composer.clone());
            cx.update(|window, cx| composer.update(cx, |c, cx| c.send(window, cx)));
            cx.run_until_parked();
            ws.update(cx, |ws, _| ws.notice.take()).unwrap_or_default()
        };
        keys(&ws, cx, "/su");
        assert_eq!(list(&ws, cx), Some((1, "/summary".to_string())));
        cx.simulate_keystrokes("enter");
        ws.read_with(cx, |ws, _| assert!(ws.summary.is_some()));
        assert_eq!(box_text(&ws, cx), "");
        send(&ws, cx, "/model fast");
        type_in(&ws, cx, "@product-manager hi");
        assert_eq!(ws.read_with(cx, |ws, cx| ws.composer.read(cx).model_label()), "Fast");
        let said = send(&ws, cx, "/lock");
        assert!(said.contains("not ready to lock. It needs: "), "{said}");
        ws.read_with(cx, |ws, _| assert_eq!(ws.confirm, None));
        assert!(send(&ws, cx, "/pass").contains("Lock Discuss first"));
        assert!(send(&ws, cx, "/research").contains("no plan review yet"));
        assert!(send(&ws, cx, "/features merge").contains("Feature Lock only"));
        assert!(send(&ws, cx, "/nope").contains("/score"));
        assert_eq!(box_text(&ws, cx), "/nope", "the person can correct it");
        send(&ws, cx, "/help");
        assert_eq!(list(&ws, cx).map(|l| l.0), Some(10));
        // A command in front of a message must not throw the message away.
        type_in(&ws, cx, "");
        type_in(&ws, cx, "my long draft");
        keys(&ws, cx, "/su");
        cx.simulate_keystrokes("enter");
        assert_eq!(box_text(&ws, cx), "/summary my long draft");
        assert!(te.engine.chat_items("acme-crm", StageKind::Discuss, None).unwrap().is_empty());
        send(&ws, cx, "/new");
        ws.read_with(cx, |ws, _| assert!(ws.chat.is_some()));
    }

    #[gpui_kit::test]
    fn a_message_goes_out_again_and_a_fork_opens(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        with_2_messages(&ws, cx);
        let thread = ws.read_with(cx, |ws, _| ws.thread.clone());
        let rows = person_rows(&ws, cx);
        thread.update(cx, |_, cx| cx.emit(ThreadEvent::Resend("@product-manager second".into())));
        open(&ws, cx, None);
        assert_eq!(person_rows(&ws, cx).len(), 3);
        thread.update(cx, |_, cx| cx.emit(ThreadEvent::Fork(rows[0].clone())));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert!(ws.chat.is_some(), "{:?}", ws.notice));
    }

    /// The engine writes a line, then it tells the app. A chat that opens in between has read it already.
    #[gpui_kit::test]
    fn a_new_chat_shows_each_line_once(cx: &mut TestAppContext) {
        let (mut te, ws, cx) = with_project(cx);
        // A run can still end, so the file can be ahead for a moment. A row that is there twice stays.
        let mut same = |ws: &gpui_kit::Entity<Workspace>, cx: &mut gpui_kit::VisualTestContext| {
            let mut rows = (vec![], vec![]);
            for _ in 0..500 {
                cx.run_until_parked();
                let updates: Vec<EngineUpdate> = std::iter::from_fn(|| te.rx.try_recv().ok()).collect();
                ws.update(cx, |ws, cx| ws.apply_updates(updates, cx));
                rows = ws.read_with(cx, |ws, cx| {
                    let file = ws.engine.chat_items("acme-crm", StageKind::Discuss, ws.chat.as_deref()).unwrap();
                    let keys = |items: &[ThreadItem]| items.iter().map(ThreadItem::key).collect::<Vec<_>>();
                    (keys(ws.thread.read(cx).items_for_test()), keys(&file))
                });
                if !rows.0.is_empty() && rows.0 == rows.1 {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            panic!("the screen and the file stay different: {rows:?}");
        };
        with_2_messages(&ws, cx);
        same(&ws, cx);
        let rows = person_rows(&ws, cx);
        let thread = ws.read_with(cx, |ws, _| ws.thread.clone());
        thread.update(cx, |_, cx| cx.emit(ThreadEvent::Fork(rows[1].clone())));
        cx.run_until_parked();
        ws.read_with(cx, |ws, _| assert!(ws.chat.is_some(), "{:?}", ws.notice));
        same(&ws, cx);
    }

    /// Git leaves such lines in a file when 2 people wrote to 1 chat.
    #[gpui_kit::test]
    fn a_chat_that_cannot_be_read_takes_no_message(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_project(cx);
        with_2_messages(&ws, cx);
        ws.update(cx, |ws, cx| ws.new_chat(Memory::Shared, None, cx));
        let id = ws.read_with(cx, |ws, _| ws.chat.clone().unwrap());
        open(&ws, cx, None);
        let studio = sdp_core::Studio::open(&te.dir.path().join("studio")).unwrap();
        let dir = studio.stage_dir("acme-crm", StageKind::Discuss).join("chats").join(&id);
        std::fs::write(dir.join("thread.jsonl"), "<<<<<<< HEAD\n=======\n>>>>>>> other\n").unwrap();
        open(&ws, cx, Some(&id));
        let state = |cx: &mut gpui_kit::VisualTestContext| {
            ws.read_with(cx, |ws, cx| {
                (ws.thread.read(cx).items_for_test().len(), ws.composer.read(cx).enabled_for_test())
            })
        };
        assert_eq!(state(cx), (0, false), "no row and no box of the chat before");
        ws.read_with(cx, |ws, _| assert!(ws.notice.as_ref().is_some_and(|n| n.contains("Could not read"))));
        // A new state of the stage does not open the box.
        let update = |ws: &mut Workspace, cx: &mut gpui_kit::Context<Workspace>| {
            let state = ws.view.as_ref().unwrap().state.clone();
            let u = EngineUpdate::Stage { project: "acme-crm".into(), stage: StageKind::Discuss, state };
            ws.apply_updates(vec![u], cx);
        };
        ws.update(cx, update);
        assert_eq!(state(cx), (0, false));
        open(&ws, cx, None);
        assert_eq!(state(cx), (4, true), "2 messages, 2 runs");
        // The chat is gone: Main opens with its own rows.
        std::fs::remove_file(dir.join("thread.jsonl")).unwrap();
        open(&ws, cx, Some(&id));
        assert_eq!(state(cx), (0, true));
        std::fs::remove_dir_all(&dir).unwrap();
        ws.update(cx, update);
        ws.read_with(cx, |ws, _| assert_eq!(ws.chat, None));
        assert_eq!(state(cx), (4, true));
    }

    #[gpui_kit::test]
    fn a_brief_that_did_not_finish_can_start_again(cx: &mut TestAppContext) {
        use sdp_core::RunStatus;
        let (_te, ws, cx) = with_project(cx);
        let ts = chrono::Utc::now();
        let feed = |entry: ThreadEntry, cx: &mut gpui_kit::VisualTestContext| {
            let update =
                EngineUpdate::Thread { project: "acme-crm".into(), stage: StageKind::Discuss, chat: None, entry };
            ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        };
        let can = |cx: &mut gpui_kit::VisualTestContext| {
            ws.read_with(cx, |ws, cx| {
                let th = ws.thread.read(cx);
                th.can_retry(th.runs().next_back().unwrap())
            })
        };
        feed(ThreadEntry::run_started(ts, "r1", "a", RunPurpose::ChatBrief), cx);
        feed(ThreadEntry::run_ended(ts, "r1", RunStatus::Cancelled, "cancelled", None), cx);
        assert!(can(cx));
        feed(ThreadEntry::run_started(ts, "r2", "a", RunPurpose::ChatBrief), cx);
        feed(ThreadEntry::run_ended(ts, "r2", RunStatus::Done, "The brief", None), cx);
        assert!(!can(cx));
        feed(ThreadEntry::run_started(ts, "r3", "a", RunPurpose::ChatBrief), cx);
        feed(ThreadEntry::run_ended(ts, "r3", RunStatus::Failed, "no", None), cx);
        assert!(can(cx));
        let (author, text) = ("You".to_string(), "Hello".to_string());
        feed(ThreadEntry::Person { ts, author, text, attachments: vec![], to_agent: None }, cx);
        assert!(!can(cx), "the chat has its first message: a brief has no use");
        // A cancelled reply has Retry in the row under it, not in the card.
        feed(ThreadEntry::run_started(ts, "r4", "a", RunPurpose::Chat), cx);
        feed(ThreadEntry::run_ended(ts, "r4", RunStatus::Cancelled, "cancelled", None), cx);
        assert!(!can(cx));
    }

    #[gpui_kit::test]
    fn copy_takes_the_source_text(cx: &mut TestAppContext) {
        use sdp_core::RunStatus;
        let (_te, ws, cx) = with_project(cx);
        let ts = chrono::Utc::now();
        let entries = [
            ThreadEntry::run_started(ts, "r1", "a", RunPurpose::Chat),
            ThreadEntry::run_ended(ts, "r1", RunStatus::Done, "**Bold** and `code`", None),
        ];
        for entry in entries {
            let update =
                EngineUpdate::Thread { project: "acme-crm".into(), stage: StageKind::Discuss, chat: None, entry };
            ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        }
        cx.run_until_parked();
        let copy = cx.debug_bounds("act-0-Copy").expect("the row has its actions");
        cx.simulate_mouse_move(copy.center(), None, Default::default());
        cx.simulate_click(copy.center(), Default::default());
        assert_eq!(cx.read_from_clipboard().and_then(|c| c.text()).as_deref(), Some("**Bold** and `code`"));
    }

    #[gpui_kit::test]
    fn message_actions_follow_the_state(cx: &mut TestAppContext) {
        use sdp_core::RunStatus;
        let (_te, ws, cx) = with_project(cx);
        let ts = chrono::Utc::now();
        let person = |to: &str| ThreadEntry::Person {
            ts,
            author: "You".into(),
            text: format!("Hello {to}"),
            attachments: vec![],
            to_agent: Some(to.into()),
        };
        let started = |id: &str, purpose| ThreadEntry::run_started(ts, id, "a", purpose);
        let ended = |id: &str, status| ThreadEntry::run_ended(ts, id, status, "Reply", None);
        let entries = [
            person("a"),
            started("r1", RunPurpose::Chat),
            ended("r1", RunStatus::Done),
            started("r2", RunPurpose::ChatBrief),
            ended("r2", RunStatus::Done),
            person("b"),
            started("r3", RunPurpose::Chat),
        ];
        for entry in entries {
            let update =
                EngineUpdate::Thread { project: "acme-crm".into(), stage: StageKind::Discuss, chat: None, entry };
            ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
        }
        // Names of the actions, with "-" before one that is off.
        let offers = |cx: &mut gpui_kit::VisualTestContext, i: usize| -> String {
            ws.read_with(cx, |ws, cx| {
                let acts = ws.thread.read(cx).actions(i);
                acts.iter().map(|(a, on)| format!("{}{a:?}", if *on { "" } else { "-" })).collect::<Vec<_>>().join(" ")
            })
        };
        assert_eq!(offers(cx, 0), "Copy -Retry Edit -Fork", "agent a is running");
        assert_eq!(offers(cx, 1), "Copy -Retry -Fork");
        assert_eq!(offers(cx, 2), "Copy", "a brief is for its own chat");
        assert_eq!(offers(cx, 3), "Copy Retry Edit Fork", "agent b is free");
        assert_eq!(offers(cx, 4), "", "a run that is not over");
        ws.update(cx, |ws, cx| ws.thread.update(cx, |th, cx| th.set_questions(vec![], Default::default(), false, cx)));
        assert_eq!(offers(cx, 3), "Copy -Retry -Edit -Fork", "a locked stage");
    }

    /// The shared chats share 1 conversation per agent, so work in Main keeps the agent busy here.
    #[gpui_kit::test]
    fn an_agent_at_work_in_another_chat_is_not_free(cx: &mut TestAppContext) {
        let (te, ws, cx) = with_engine(crate::test_util::slow_engine(), cx);
        let chat = te.engine.new_chat("acme-crm", StageKind::Discuss, Memory::Shared, None).unwrap();
        for place in [None, Some(chat.id.clone())] {
            let msg = PersonMessage { text: "@product-manager hi".into(), chat: place, ..Default::default() };
            te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
        }
        open(&ws, cx, Some(&chat.id));
        ws.read_with(cx, |ws, cx| {
            let th = ws.thread.read(cx);
            assert_eq!(th.runs().count(), 0, "the message waits for the run in Main");
            let on: Vec<_> = th.actions(0).into_iter().filter_map(|(a, on)| on.then_some(a)).collect();
            assert_eq!(on, [MessageAction::Copy, MessageAction::Edit]);
        });
        te.engine.cancel_all();
    }

    #[gpui_kit::test]
    fn runs_that_wait_for_the_limit_can_be_cancelled(cx: &mut TestAppContext) {
        let (mut te, ws, cx) = with_engine(crate::test_util::limit_engine(), cx);
        open(&ws, cx, None);
        // Gives the window what the engine says, until the view shows this many waiting runs.
        let mut until = |cx: &mut gpui_kit::VisualTestContext, held: usize| {
            for _ in 0..200 {
                while let Ok(update) = te.rx.try_recv() {
                    ws.update(cx, |ws, cx| ws.apply_updates(vec![update], cx));
                }
                if ws.read_with(cx, |ws, _| ws.view.as_ref().is_some_and(|v| v.held == held)) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            panic!("the view never showed {held} waiting runs");
        };
        let say = |text: &str| {
            let msg = PersonMessage { text: text.into(), ..Default::default() };
            te.engine.send_message("acme-crm", StageKind::Discuss, msg).unwrap();
        };
        say("@product-manager one");
        for _ in 0..200 {
            if te.engine.limit().is_some() && te.engine.live_run_ids().is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        say("@product-manager two");
        until(cx, 1);
        ws.update(cx, |ws, cx| ws.cancel_held(cx));
        until(cx, 0);
    }

    #[gpui_kit::test]
    fn the_picker_takes_2_chats(cx: &mut TestAppContext) {
        let (_te, ws, cx) = with_project(cx);
        for _ in 0..2 {
            ws.update(cx, |ws, cx| ws.new_chat(Memory::Shared, None, cx));
        }
        let ids: Vec<String> = ws.read_with(cx, |ws, _| ws.chats.iter().map(|c| c.id.clone()).collect());
        ws.update(cx, |ws, cx| ws.pick_chats(cx));
        let picked = |cx: &mut gpui_kit::VisualTestContext| ws.read_with(cx, |ws, _| ws.picked.clone().unwrap());
        assert!(picked(cx).is_empty());
        for id in &ids {
            ws.update(cx, |ws, cx| ws.toggle_pick(id, cx));
        }
        assert_eq!(picked(cx), ids[1..], "the third pick replaces the first");
        ws.update(cx, |ws, cx| ws.toggle_pick(&ids[1], cx));
        assert_eq!(picked(cx), ids[2..]);
        // Empty chats have nothing to sum up: the person reads why, and can pick again.
        ws.update(cx, |ws, cx| ws.toggle_pick(&ids[0], cx));
        ws.update(cx, |ws, cx| ws.start_brief_chat(cx));
        ws.read_with(cx, |ws, _| {
            assert!(ws.notice.as_ref().unwrap().contains("no messages yet"), "{:?}", ws.notice);
            assert!(ws.picked.is_some());
        });
        cx.simulate_keystrokes("escape");
        ws.read_with(cx, |ws, _| assert!(ws.picked.is_none()));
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
            let place = crate::state::Place { project: "acme-crm".into(), stage: StageKind::Discuss, chat: None };
            ws.composer.update(cx, |c, cx| c.set_target(Some(place), (!a.composer).then_some("Locked."), cx));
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
