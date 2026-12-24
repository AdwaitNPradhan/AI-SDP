//! Notes about real events: the toast line, the macOS notifications, mute and the Dock badge.
//! A note holds only the project name, the stage name and counts.

use std::collections::{BTreeSet, HashMap, VecDeque};
use std::rc::Rc;
use std::time::Duration;

use chrono::{DateTime, Local, NaiveDate, Utc};
use gpui_kit::component::button::Button;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Sizable as _, h_flex};
use gpui_kit::*;
use sdp_agents::{EngineUpdate, HomeData, ProjectSummary, PushProblem};
use sdp_core::{
    Delivery, LimitState, Mute, NeedId, NeedItem, Note, NoteKind, NotifyCtx, NotifyPrefs, RunEnd, RunStatus,
    RunsReport, StageKind, StageRuns, StageStatus, StepAction, ThreadEntry, coalesce, decide, new_needs, note_tag,
    reset_text,
};

use super::alerts::{Alert, AlertAction, AlertId, close_button};
use super::deliver::{Deliver, MacOs, OpenPlace, Permission};
use super::pages::{Page, SettingsSection};
use super::store::SettingsStore;
use crate::theme::Tokens;
use crate::views::sidebar::waits_on_you;
use crate::views::workspace::Workspace;

const COLLECT: Duration = Duration::from_secs(2);
const TOAST: Duration = Duration::from_secs(4);
/// The toasts that wait behind the one on the screen.
const QUEUE: usize = 3;

/// The rows of "Needs you" that `flow` takes away while any run is live (`NeedId::action`). Questions are not here: a
/// score can bring new ones. "Re-score" and "Make the feature list" go away only for their own run, so their return
/// says that this run brought nothing.
const HIDDEN_BY_A_RUN: [&str; 2] = ["lock", "fill_features"];

type StageKey = (String, StageKind);

/// The workspace on the screen. A note can be older than it: a restart of the engine makes a new one.
struct Current(WeakEntity<Workspace>);

impl Global for Current {}

pub struct Notifier {
    pub deliver: Rc<dyn Deliver>,
    pub permission: Permission,
    pub window_active: bool,
    window: AnyWindowHandle,
    /// The "Needs you" list of before. None: the next list is the base.
    needs: Option<BTreeSet<NeedId>>,
    statuses: HashMap<StageKey, StageStatus>,
    runs: HashMap<StageKey, StageRuns>,
    /// The bursts of runs that ended and are not sent yet.
    reports: HashMap<StageKey, RunsReport>,
    waiting: Vec<Note>,
    collecting: bool,
    /// The first one is on the screen.
    toasts: VecDeque<Note>,
    toast_timer: Option<Task<()>>,
    mute_timer: Option<Task<()>>,
    /// A mute is on. Its end shows the badges that came during it.
    pub muted: bool,
    /// The usage limit is reached; the time of its reset, when that is known.
    limit: Option<Option<DateTime<Utc>>>,
    limit_timer: Option<Task<()>>,
    /// The day of the last warning about the cost, also when the settings could not be saved.
    warned_on: Option<NaiveDate>,
    badge: Option<usize>,
}

impl Notifier {
    pub fn new(window: &Window) -> Notifier {
        Notifier {
            deliver: Rc::new(MacOs),
            permission: Permission::Unknown,
            window_active: window.is_window_active(),
            window: window.window_handle(),
            needs: None,
            statuses: HashMap::new(),
            runs: HashMap::new(),
            reports: HashMap::new(),
            waiting: vec![],
            collecting: false,
            toasts: VecDeque::new(),
            toast_timer: None,
            mute_timer: None,
            muted: false,
            limit: None,
            limit_timer: None,
            warned_on: None,
            badge: None,
        }
    }

    /// Counts the runs of each stage and sees each gate that passes.
    pub fn on_updates(&mut self, updates: &[EngineUpdate]) {
        for update in updates {
            match update {
                EngineUpdate::Thread { project, stage, entry: ThreadEntry::RunStarted { .. }, .. } => {
                    let key = (project.clone(), *stage);
                    let runs = self.runs.entry(key.clone()).or_default();
                    runs.started();
                    // The burst goes on, for example with research after a score: its counts are not sent yet.
                    if let Some(report) = self.reports.remove(&key) {
                        runs.resume(report);
                    }
                }
                EngineUpdate::Thread { project, stage, entry: ThreadEntry::RunEnded { status, .. }, .. } => {
                    let key = (project.clone(), *stage);
                    if let Some(report) = self.runs.entry(key.clone()).or_default().ended(run_end(*status)) {
                        self.reports.insert(key, report);
                    }
                }
                EngineUpdate::RunAgain { project, stage, status } => {
                    let key = (project.clone(), *stage);
                    let end = run_end(*status);
                    // The new run waits for its start, or it is over already.
                    if let Some(report) = self.reports.remove(&key) {
                        self.reports.extend(report.without(end).map(|report| (key, report)));
                    } else if let Some(runs) = self.runs.get_mut(&key) {
                        runs.again(end);
                    }
                }
                EngineUpdate::Stage { project, stage, state } => {
                    let before = self.statuses.insert((project.clone(), *stage), state.status);
                    if state.status == StageStatus::GatePassed && before != Some(StageStatus::GatePassed) {
                        self.add(NoteKind::GatePassed, project, *stage, "gate passed, ready to lock".into());
                    }
                }
                _ => {}
            }
        }
    }

    /// Each new row of "Needs you" is a note. A retry is not: the note about the failed run says it.
    pub fn on_needs(&mut self, data: &HomeData) {
        let counts = |need: &&NeedItem| !matches!(need.action, StepAction::RetryRun(_));
        let mut now: BTreeSet<NeedId> = data.needs.iter().filter(counts).map(NeedItem::id).collect();
        // Some rows only go away for a time, and they are not new when they come back: all rows of a project that
        // cannot be read, and the rows that a live run hides.
        let hidden = |id: &&NeedId| match data.projects.iter().find(|p| p.slug == id.project) {
            Some(project) => !project.runs.is_empty() && HIDDEN_BY_A_RUN.contains(&id.action.as_str()),
            None => true,
        };
        now.extend(self.needs.iter().flatten().filter(hidden).cloned());
        let new = new_needs(self.needs.as_ref(), &now);
        // The first row of a stage is the most important one, and `coalesce` keeps the last note.
        for need in data.needs.iter().rev().filter(|need| new.contains(&need.id())) {
            self.add(NoteKind::WaitsOnYou, &need.project, need.stage, need_text(need));
        }
        self.needs = Some(now);
    }

    /// `tick` gives the note its title.
    fn add(&mut self, kind: NoteKind, project: &str, stage: StageKind, body: String) {
        self.waiting.push(Note { kind, project: Some(project.into()), stage: Some(stage), title: String::new(), body });
    }

    /// The end of the 2 seconds: puts the toasts in the queue and returns the notes for macOS.
    pub fn tick(
        &mut self,
        prefs: &NotifyPrefs,
        on_screen: Option<(&str, StageKind)>,
        projects: &[ProjectSummary],
        now: DateTime<Utc>,
    ) -> Vec<Note> {
        for ((project, stage), report) in std::mem::take(&mut self.reports) {
            self.add(report.kind, &project, stage, report.body());
        }
        // Without the permission, a notification would open the dialog of macOS or go nowhere.
        let bundled = self.deliver.bundled() && self.permission == Permission::Allowed;
        let ctx = NotifyCtx { window_active: self.window_active, on_screen, bundled, now };
        let (mut toasts, mut system) = (vec![], vec![]);
        for mut note in std::mem::take(&mut self.waiting) {
            if let (Some(slug), Some(stage)) = (&note.project, note.stage) {
                let name = projects.iter().find(|p| p.config.slug == *slug).map_or(slug, |p| &p.config.name);
                note.title = format!("{name} · {}", stage.label());
            }
            match decide(&note, prefs, &ctx) {
                Delivery::Toast => toasts.push(note),
                Delivery::System => system.push(note),
                Delivery::Nothing => {}
            }
        }
        coalesce(toasts).into_iter().for_each(|note| self.queue(note));
        coalesce(system)
    }

    /// A newer toast of the same stage takes the place of the one that waits. A toast with no place is dropped: Home
    /// shows the same news.
    fn queue(&mut self, note: Note) {
        let tag = note_tag(&note);
        if let Some(old) = self.toasts.iter_mut().skip(1).find(|old| note_tag(old) == tag) {
            *old = note;
        } else if self.toasts.len() <= QUEUE {
            self.toasts.push_back(note);
        }
    }

    /// Saves the choice of the person.
    pub fn mute(mute: Mute, cx: &mut App) -> Result<(), String> {
        SettingsStore::change(cx, |s| s.prefs.notifications.mute = mute)
    }

    pub fn toast(&self) -> Option<&Note> {
        self.toasts.front()
    }
}

fn run_end(status: RunStatus) -> RunEnd {
    match status {
        RunStatus::Done => RunEnd::Done,
        RunStatus::Failed => RunEnd::Failed,
        RunStatus::Cancelled | RunStatus::Interrupted => RunEnd::Cancelled,
    }
}

/// A step has only counts of the app in its label, but the text of a retry or a later step can hold more. So each
/// text is made here.
fn need_text(need: &NeedItem) -> String {
    let digits = need.text.split(|c: char| !c.is_ascii_digit()).find(|part| !part.is_empty());
    let n: usize = digits.and_then(|n| n.parse().ok()).unwrap_or(1);
    let count = |one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    match need.action {
        StepAction::AnswerQuestions => count("question waits for you", "questions wait for you"),
        StepAction::CheckWebAnswers => count("web answer waits for your check", "web answers wait for your check"),
        StepAction::StartHeld => count("research run waits for your click", "research runs wait for your click"),
        StepAction::Rescore => "ready for a new score".into(),
        StepAction::MakeFeatureList => "ready for the feature list".into(),
        StepAction::FillFeatures => "the feature list is not complete".into(),
        StepAction::Lock(_) => "ready to lock".into(),
        StepAction::Pass(_) => "ready to pass".into(),
        _ => "the next step waits for you".into(),
    }
}

/// The text of the toast line, and of the row in Notification Center.
pub fn line(note: &Note) -> String {
    if note.body.is_empty() { note.title.clone() } else { format!("{} — {}", note.title, note.body) }
}

/// A note of the app. It never holds the text of git, which can name a remote.
fn app_note(kind: NoteKind, title: impl Into<String>, body: impl Into<String>) -> Note {
    Note { kind, project: None, stage: None, title: title.into(), body: body.into() }
}

pub fn badge_note(text: String) -> Note {
    app_note(NoteKind::Badge, text, "")
}

pub fn push_note(problem: &PushProblem) -> Note {
    let why = match problem {
        PushProblem::NoRemote => "The studio repo has no remote.",
        PushProblem::SignIn => "Git could not sign in to the remote.",
        PushProblem::Behind => "The remote has changes that you do not have.",
        PushProblem::Timeout => "The remote did not answer.",
        PushProblem::Other(_) => "Open AI-SDP to see why.",
    };
    app_note(NoteKind::PushFailed, "Push failed", why)
}

/// The 3 choices of "Mute notifications", and off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteChoice {
    Off,
    Hour,
    Tomorrow,
    On,
}

impl MuteChoice {
    pub const ALL: [MuteChoice; 4] = [Self::Off, Self::Hour, Self::Tomorrow, Self::On];

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Hour => "For 1 hour",
            Self::Tomorrow => "Until tomorrow at 08:00",
            Self::On => "Until I turn it on",
        }
    }

    /// The times count from now.
    pub fn mute(self) -> Mute {
        match self {
            Self::Off => Mute::Off,
            Self::Hour => Mute::for_one_hour(Utc::now()),
            Self::Tomorrow => Mute::until_tomorrow(Local::now()),
            Self::On => Mute::UntilTurnedOn,
        }
    }
}

/// "Muted until 15:00". None: not muted.
pub fn mute_text(mute: Mute) -> Option<String> {
    if !mute.is_muted(Utc::now()) {
        return None;
    }
    Some(match mute {
        Mute::Until(at) => format!("Muted until {}", reset_text(at, &Local::now()).trim_start_matches("at ")),
        _ => "Muted until you turn it on".to_string(),
    })
}

pub fn prefs(cx: &App) -> NotifyPrefs {
    cx.try_global::<SettingsStore>().map(|s| s.settings.prefs.notifications.clone()).unwrap_or_default()
}

impl Workspace {
    /// Starts with the projects of now. A new engine has a new workspace, so its first list is a new base.
    pub fn start_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<Subscription> {
        for project in &self.projects {
            for (stage, state) in &project.stages {
                self.notifier.statuses.insert((project.config.slug.clone(), *stage), state.status);
            }
        }
        cx.set_global(Current(cx.weak_entity()));
        self.read_permission(false, cx);
        self.watch_mute(cx);
        let home = self.home.clone();
        vec![
            cx.observe(&home, |ws, home, cx| {
                if let Some(data) = &home.read(cx).data {
                    ws.notifier.on_needs(data);
                    ws.collect_notes(cx);
                }
            }),
            cx.observe_window_activation(window, |ws, window, cx| {
                ws.notifier.window_active = window.is_window_active();
                if ws.notifier.window_active {
                    // The person can come from System Settings, and a timer can be late after a sleep.
                    ws.read_permission(false, cx);
                    ws.watch_limit(Utc::now(), cx);
                    ws.watch_mute(cx);
                    // The alert is about the cost of 1 day.
                    let today = Local::now().date_naive();
                    if ws.notifier.warned_on.take_if(|day| *day != today).is_some() {
                        ws.alerts.clear(AlertId::Budget);
                    }
                    ws.show_missed_badges(cx);
                    cx.notify();
                }
            }),
            cx.observe_global::<SettingsStore>(|ws, cx| ws.watch_mute(cx)),
            cx.observe_self(|ws, cx| ws.show_badge(cx)),
        ]
    }

    /// The 1 call for each batch of updates, before the page takes them.
    pub fn note_updates(&mut self, updates: &[EngineUpdate], cx: &mut Context<Self>) {
        self.notifier.on_updates(updates);
        let ended = |u: &EngineUpdate| matches!(u, EngineUpdate::Thread { entry: ThreadEntry::RunEnded { .. }, .. });
        if updates.iter().any(ended) {
            self.watch_day_cost(cx);
        }
        self.watch_limit(Utc::now(), cx);
        self.collect_notes(cx);
    }

    pub fn add_note(&mut self, note: Note, cx: &mut Context<Self>) {
        self.notifier.waiting.push(note);
        self.collect_notes(cx);
    }

    /// Sends what is there 2 seconds after the first note of a burst.
    fn collect_notes(&mut self, cx: &mut Context<Self>) {
        let nothing = self.notifier.waiting.is_empty() && self.notifier.reports.is_empty();
        if nothing || std::mem::replace(&mut self.notifier.collecting, true) {
            return;
        }
        let window = self.notifier.window;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(COLLECT).await;
            let Ok((deliver, notes)) = this.update(cx, |ws, cx| (ws.notifier.deliver.clone(), ws.send_notes(cx)))
            else {
                return;
            };
            let _ = window.update(cx, |_, window, cx| {
                for note in notes {
                    let open = open_place(note.clone());
                    deliver.send(&note, open, window, cx);
                }
            });
        })
        .detach();
    }

    fn send_notes(&mut self, cx: &mut Context<Self>) -> Vec<Note> {
        self.notifier.collecting = false;
        let on_screen = self.selected.as_ref().filter(|_| self.stage_on_screen());
        let on_screen = on_screen.map(|(slug, stage)| (slug.as_str(), *stage));
        let system = self.notifier.tick(&prefs(cx), on_screen, &self.projects, Utc::now());
        self.time_toast(cx);
        cx.notify();
        system
    }

    /// Each toast is on the screen for 4 seconds.
    fn time_toast(&mut self, cx: &mut Context<Self>) {
        if self.notifier.toasts.is_empty() {
            self.notifier.toast_timer = None;
        } else if self.notifier.toast_timer.is_none() {
            self.notifier.toast_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(TOAST).await;
                let _ = this.update(cx, |ws, cx| ws.next_toast(cx));
            }));
        }
    }

    fn next_toast(&mut self, cx: &mut Context<Self>) {
        self.notifier.toasts.pop_front();
        self.notifier.toast_timer = None;
        self.time_toast(cx);
        cx.notify();
    }

    /// Opens the place that a note is about.
    pub fn open_note(&mut self, note: &Note, cx: &mut Context<Self>) {
        match (&note.project, note.stage) {
            (Some(project), Some(stage)) => {
                self.sheet_open = false;
                self.reload(); // the note can be older than a change of the studio folder
                if self.projects.iter().any(|p| p.config.slug == *project) {
                    self.select(project.clone(), stage, cx);
                } else {
                    self.open_page(Page::Home, cx);
                    self.notice = Some("This project is not in the studio any more.".to_string());
                }
            }
            _ if note.kind == NoteKind::Badge => self.show_achievements(true, cx),
            _ => self.open_page(Page::Home, cx),
        }
    }

    fn click_toast(&mut self, cx: &mut Context<Self>) {
        if let Some(note) = self.notifier.toast().cloned() {
            self.next_toast(cx);
            self.open_note(&note, cx);
        }
    }

    /// `ask`: the person clicked "Allow notifications" or turned on a macOS switch.
    pub fn read_permission(&mut self, ask: bool, cx: &mut Context<Self>) {
        let answer = self.notifier.deliver.permission(ask, cx);
        cx.spawn(async move |this, cx| {
            let permission = answer.await;
            let _ = this.update(cx, |ws, cx| {
                ws.notifier.permission = permission;
                cx.notify();
            });
        })
        .detach();
    }

    /// The hint never comes back.
    fn end_notes_hint(&mut self, cx: &mut Context<Self>) {
        let saved = SettingsStore::change(cx, |s| s.prefs.notes_hint_done = true);
        self.notice = saved.err().or(self.notice.take());
        self.refocus = true; // the button with the focus goes away
        cx.notify();
    }

    pub fn send_test_note(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.notifier.deliver.bundled() && self.notifier.permission == Permission::Allowed {
            let note = app_note(NoteKind::WaitsOnYou, "AI-SDP", "This is a test notification.");
            let open = open_place(note.clone());
            self.notifier.deliver.send(&note, open, window, cx);
        }
    }

    /// Mute stops the toasts that wait, and it ends at its time.
    fn watch_mute(&mut self, cx: &mut Context<Self>) {
        let mute = prefs(cx).mute;
        self.notifier.mute_timer = None;
        let was_muted = std::mem::replace(&mut self.notifier.muted, mute.is_muted(Utc::now()));
        if self.notifier.muted {
            self.notifier.toasts.clear();
            self.time_toast(cx);
        } else if was_muted {
            self.show_missed_badges(cx);
        }
        if let Mute::Until(at) = mute
            && let Ok(wait) = (at - Utc::now()).to_std()
        {
            self.notifier.mute_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |ws, cx| {
                    if Notifier::mute(Mute::Off, cx).is_err() {
                        ws.watch_mute(cx); // the time of the mute is over, also when the file cannot be saved
                    }
                });
            }));
        }
        cx.notify();
    }

    pub fn set_mute(&mut self, mute: Mute, cx: &mut Context<Self>) {
        self.notice = Notifier::mute(mute, cx).err().or(self.notice.take());
        cx.notify();
    }

    /// `⌘⇧M` mutes until the person turns the notes on again. While they are muted, it ends the mute.
    pub fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        let muted = prefs(cx).mute.is_muted(Utc::now());
        self.set_mute(if muted { Mute::Off } else { Mute::UntilTurnedOn }, cx);
    }

    pub fn toggle_project_mute(&mut self, slug: &str, cx: &mut Context<Self>) {
        let saved = SettingsStore::change(cx, |s| {
            let muted = &mut s.prefs.notifications.muted_projects;
            if !muted.remove(slug) {
                muted.insert(slug.to_string());
            }
        });
        self.notice = saved.err().or(self.notice.take());
        cx.notify();
    }

    /// The same number as at the Home row of the sidebar.
    fn show_badge(&mut self, cx: &mut Context<Self>) {
        let home = self.home.read(cx);
        if home.data.is_none() && home.error.is_none() {
            return; // the first read is not done
        }
        let count = if prefs(cx).dock_badge { waits_on_you(self, cx) } else { 0 };
        if self.notifier.badge.replace(count) != Some(count) {
            self.notifier.deliver.set_badge(count);
        }
    }

    /// The alert and the note of the usage limit. The limit also ends when no update comes.
    fn watch_limit(&mut self, now: DateTime<Utc>, cx: &mut Context<Self>) {
        let limit = self.engine.limit().filter(|l| l.status == LimitState::Rejected);
        let reached = limit.map(|l| l.resets_at).filter(|at| at.is_none_or(|at| at > now));
        if reached == self.notifier.limit {
            return;
        }
        let before = std::mem::replace(&mut self.notifier.limit, reached);
        self.notifier.limit_timer = None;
        let Some(resets_at) = reached else {
            self.alerts.clear(AlertId::Limit);
            return self.add_note(app_note(NoteKind::Limit, "Runs can start again", ""), cx);
        };
        let start = resets_at.map(|at| format!("Runs start again {}.", reset_text(at, &Local::now())));
        let title = "The subscription limit is reached";
        let start = start.unwrap_or_default();
        let text = format!("{title}. {start}").trim().to_string();
        self.alerts.raise(Alert { id: AlertId::Limit, text, action: AlertAction::None, details: None });
        if before.is_none() {
            self.add_note(app_note(NoteKind::Limit, title, start), cx);
        }
        if let Some(wait) = resets_at.and_then(|at| (at - Utc::now()).to_std().ok()) {
            self.notifier.limit_timer = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait + Duration::from_secs(1)).await;
                let _ = this.update(cx, |ws, cx| ws.watch_limit(Utc::now(), cx));
            }));
        }
        cx.notify();
    }

    /// "Warn me when today's cost passes": 1 alert and 1 note for each day.
    fn watch_day_cost(&mut self, cx: &mut Context<Self>) {
        let today = Local::now().date_naive();
        let max = move |ws: &Workspace, cx: &App| {
            let prefs = &cx.try_global::<SettingsStore>()?.settings.prefs;
            let warned = [prefs.day_warned_on, ws.notifier.warned_on].contains(&Some(today));
            prefs.day_warn_usd.filter(|_| !warned)
        };
        if max(self, cx).is_none() {
            return;
        }
        self.alerts.clear(AlertId::Budget); // from the day before
        let engine = self.engine.clone();
        let cost = cx.background_spawn(async move { engine.cost_of_days(1) });
        cx.spawn(async move |this, cx| {
            let Ok(days) = cost.await else { return }; // the next run end reads it again
            let cost: f64 = days.iter().map(|(_, cost, _)| cost).sum();
            let _ = this.update(cx, |ws, cx| {
                // 2 runs can end at the same time, and the person can change the amount.
                let Some(max) = max(ws, cx).filter(|max| cost >= *max) else { return };
                ws.notifier.warned_on = Some(today);
                if let Err(text) = SettingsStore::change(cx, |s| s.prefs.day_warned_on = Some(today)) {
                    ws.notice = Some(text);
                }
                ws.alerts.raise(Alert {
                    id: AlertId::Budget,
                    text: format!("Today's cost passed ${max:.2}. It is about ${cost:.2} now."),
                    action: AlertAction::OpenSettings(SettingsSection::Limits),
                    details: None,
                });
                ws.add_note(app_note(NoteKind::Limit, "Cost of today", "It passed the amount that you set."), cx);
                cx.notify();
            });
        })
        .detach();
    }
}

fn open_place(note: Note) -> OpenPlace {
    Rc::new(move |_, cx| {
        let ws = cx.global::<Current>().0.clone();
        let _ = ws.update(cx, |ws, cx| ws.open_note(&note, cx));
    })
}

/// A click target of the top bar.
fn bar_button(id: &'static str, name: String, t: Tokens) -> Stateful<Div> {
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .role(Role::Button)
        .aria_label(name)
        .tab_index(0)
        .h(px(24.))
        .px_2()
        .flex()
        .items_center()
        .rounded(t.radius_btn)
        .cursor_pointer()
        .text_sm()
}

/// The 1 line in the middle of the top bar.
pub fn render_toast(ws: &Entity<Workspace>, t: Tokens, cx: &App) -> Option<AnyElement> {
    let text = line(ws.read(cx).notifier.toast()?);
    let (click, id) = (ws.clone(), SharedString::from(format!("toast-{text}")));
    let toast = bar_button("toast", format!("{text}. Open it"), t)
        .min_w_0()
        .px_3()
        .bg(t.accent)
        .text_color(t.on_accent)
        .font_weight(FontWeight::MEDIUM)
        .focus_visible(move |s| s.border_1().border_color(t.ink))
        .on_click(move |_, _, cx| click.update(cx, |ws, cx| ws.click_toast(cx)))
        .child(div().min_w_0().truncate().child(text));
    if cx.reduce_motion() {
        return Some(toast.into_any_element());
    }
    let fade = Animation::new(Duration::from_millis(200));
    Some(toast.with_animation(id, fade, |d, at| d.opacity(at)).into_any_element())
}

/// 1 line for a person with a studio from before the notifications: the first-run card did not ask them. It is no
/// alert, so it does not count on the Dock icon.
pub fn render_notes_hint(ws: &Workspace, t: Tokens, cx: &mut Context<Workspace>) -> Option<Stateful<Div>> {
    let can_ask = ws.notifier.deliver.bundled() && ws.notifier.permission == Permission::NotAsked;
    let done = cx.try_global::<SettingsStore>().is_none_or(|store| store.settings.prefs.notes_hint_done);
    if done || !can_ask {
        return None;
    }
    let open = Button::new("notes-hint-open")
        .debug_selector(|| "notes-hint-open".to_string())
        .xsmall()
        .label("Set up notifications")
        .on_click(cx.listener(|ws, _, _, cx| {
            ws.end_notes_hint(cx);
            ws.open_page(Page::Settings(SettingsSection::Notifications), cx);
        }));
    let close = close_button("notes-hint-close")
        .debug_selector(|| "notes-hint-close".to_string())
        .on_click(cx.listener(|ws, _, _, cx| ws.end_notes_hint(cx)));
    let line = h_flex()
        .id("notes-hint")
        .debug_selector(|| "notes-hint".to_string())
        .flex_none()
        .px_6()
        .py_1p5()
        .gap_3()
        .bg(t.wash)
        .text_xs()
        .child(div().flex_1().min_w_0().child("AI-SDP can tell you when an agent needs you."))
        .child(open)
        .child(close);
    Some(line)
}

/// What "Muted" says. None: not muted.
fn muted_tip(cx: &App) -> Option<String> {
    Some(format!("{}. Click to turn the notifications on.", mute_text(prefs(cx).mute)?))
}

/// "Muted" in the top bar. A click ends it.
pub fn render_muted(ws: &Entity<Workspace>, t: Tokens, cx: &App) -> Option<Stateful<Div>> {
    let tip = muted_tip(cx)?;
    let (ws, name) = (ws.clone(), tip.clone());
    Some(
        bar_button("muted", name, t)
            .text_color(t.mute)
            .hover(move |s| s.bg(t.wash))
            .focus_visible(move |s| s.bg(t.wash))
            .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
            .on_click(move |_, _, cx| ws.update(cx, |ws, cx| ws.set_mute(Mute::Off, cx)))
            .child("Muted"),
    )
}

#[cfg(test)]
#[path = "notifier_tests.rs"]
mod tests;
