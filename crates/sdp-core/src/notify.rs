//! Notification kinds, switches, mute and the rules that route a note.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Days, Duration, Local, Utc};
use serde::{Deserialize, Serialize};

use crate::StageKind;

/// The order is the importance for the burst rule: the first is the most important.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    RunFailed,
    GatePassed,
    WaitsOnYou,
    RunsDone,
    PushFailed,
    Limit,
    Badge,
}

impl NoteKind {
    pub const ALL: [NoteKind; 7] = [
        NoteKind::RunFailed,
        NoteKind::GatePassed,
        NoteKind::WaitsOnYou,
        NoteKind::RunsDone,
        NoteKind::PushFailed,
        NoteKind::Limit,
        NoteKind::Badge,
    ];

    /// The text of the row of this kind in Settings.
    pub fn label(self) -> &'static str {
        match self {
            NoteKind::RunFailed => "A run failed",
            NoteKind::GatePassed => "A gate passed",
            NoteKind::WaitsOnYou => "Work waits on you",
            NoteKind::RunsDone => "Runs are done",
            NoteKind::PushFailed => "Push failed",
            NoteKind::Limit => "Limit and budget",
            NoteKind::Badge => "Badge earned",
        }
    }

    /// False for an alert kind: the alert line shows it, so it has no toast line and no "In app" switch.
    pub fn has_in_app(self) -> bool {
        !self.is_alert()
    }

    /// False for a kind that has no macOS notification and no "macOS" switch.
    pub fn has_system(self) -> bool {
        self != NoteKind::Badge
    }

    /// True for a kind that shows in the alert line.
    pub fn is_alert(self) -> bool {
        matches!(self, NoteKind::PushFailed | NoteKind::Limit)
    }

    /// The kind in snake_case, for the id of a notification.
    fn key(self) -> &'static str {
        match self {
            NoteKind::RunFailed => "run_failed",
            NoteKind::GatePassed => "gate_passed",
            NoteKind::WaitsOnYou => "waits_on_you",
            NoteKind::RunsDone => "runs_done",
            NoteKind::PushFailed => "push_failed",
            NoteKind::Limit => "limit",
            NoteKind::Badge => "badge",
        }
    }
}

/// 1 real event that the person can get as a toast line or as a macOS notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub kind: NoteKind,
    /// The id of the project, the same text as in `muted_projects` and `on_screen`. `None` for a note of the app.
    pub project: Option<String>,
    pub stage: Option<StageKind>,
    pub title: String,
    pub body: String,
}

/// "Mute notifications": off, until a time, or until the person turns the notifications on again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "until", rename_all = "snake_case")]
pub enum Mute {
    #[default]
    Off,
    Until(DateTime<Utc>),
    UntilTurnedOn,
}

impl Mute {
    /// `Until(t)` mutes while `now` is before `t`.
    pub fn is_muted(&self, now: DateTime<Utc>) -> bool {
        match self {
            Mute::Off => false,
            Mute::Until(until) => now < *until,
            Mute::UntilTurnedOn => true,
        }
    }

    pub fn for_one_hour(now: DateTime<Utc>) -> Mute {
        Mute::Until(now + Duration::hours(1))
    }

    /// Mutes until the next day at 08:00 local time.
    pub fn until_tomorrow(now: DateTime<Local>) -> Mute {
        let at_8 = (now.date_naive() + Days::new(1)).and_hms_opt(8, 0, 0).expect("08:00 is a time of day");
        // A clock change can give 08:00 2 times (the first one counts) or skip it (the offset of `now` counts).
        let until =
            at_8.and_local_timezone(Local).earliest().map_or_else(|| (at_8 - *now.offset()).and_utc(), |t| t.to_utc());
        Mute::Until(until)
    }
}

/// The notification settings of this Mac. Every key has a default.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifyPrefs {
    /// The kinds whose "In app" switch is off.
    pub in_app_off: BTreeSet<NoteKind>,
    /// The kinds whose "macOS" switch is off.
    pub system_off: BTreeSet<NoteKind>,
    pub muted_projects: BTreeSet<String>,
    pub dock_badge: bool,
    /// The last field: TOML writes a table after the plain keys.
    pub mute: Mute,
}

impl Default for NotifyPrefs {
    fn default() -> Self {
        Self {
            in_app_off: BTreeSet::new(),
            system_off: BTreeSet::new(),
            muted_projects: BTreeSet::new(),
            dock_badge: true,
            mute: Mute::Off,
        }
    }
}

/// What the app knows at the moment when it sends a note.
pub struct NotifyCtx<'a> {
    /// The window of the app is in front.
    pub window_active: bool,
    /// The project and the stage of the stage page on the screen.
    pub on_screen: Option<(&'a str, StageKind)>,
    /// The app runs from a bundle. macOS shows a notification only then.
    pub bundled: bool,
    pub now: DateTime<Utc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Nothing,
    Toast,
    System,
}

/// Who gets a note (spec §10.7). The numbers in the code are the rules of the spec, in their order.
pub fn decide(note: &Note, prefs: &NotifyPrefs, ctx: &NotifyCtx) -> Delivery {
    let kind = note.kind;
    let in_app = kind.has_in_app() && !prefs.in_app_off.contains(&kind);
    let system = kind.has_system() && !prefs.system_off.contains(&kind);
    let project_muted = note.project.as_ref().is_some_and(|project| prefs.muted_projects.contains(project));
    let on_screen = ctx
        .on_screen
        .is_some_and(|(project, stage)| note.project.as_deref() == Some(project) && note.stage == Some(stage));

    // 1. Both switches of the kind are off.
    if !in_app && !system {
        return Delivery::Nothing;
    }
    // 2. The notifications are muted, or the project of the note is muted.
    if prefs.mute.is_muted(ctx.now) || project_muted {
        return Delivery::Nothing;
    }
    // 3. The window is in front and the person sees it already: on the stage page, or in the alert line.
    if ctx.window_active && (on_screen || kind.is_alert()) {
        return Delivery::Nothing;
    }
    if ctx.window_active && in_app {
        Delivery::Toast // 4
    } else if !ctx.window_active && system && ctx.bundled {
        Delivery::System // 5
    } else {
        Delivery::Nothing
    }
}

/// 1 note for each (project, stage): the most important one. Notes without a stage: 1 for each kind (the last
/// one). Sorted by importance.
/// Call `decide` first, and coalesce only the notes that have a delivery.
pub fn coalesce(notes: Vec<Note>) -> Vec<Note> {
    let mut by_tag: BTreeMap<String, Note> = BTreeMap::new();
    for note in notes {
        let tag = note_tag(&note);
        // `<=`: between 2 notes of 1 kind, the last one stays.
        if by_tag.get(&tag).is_none_or(|kept| note.kind <= kept.kind) {
            by_tag.insert(tag, note);
        }
    }
    let mut out: Vec<Note> = by_tag.into_values().collect();
    out.sort_by_key(|note| note.kind);
    out
}

/// The id of the macOS notification of a note. Notes of 1 stage share it, so a new one replaces the old one.
/// A note without a project or without a stage is a note of the app: its id has the kind.
pub fn note_tag(note: &Note) -> String {
    match (&note.project, note.stage) {
        (Some(project), Some(stage)) => format!("{project}/{}", stage.dir_name()),
        _ => format!("app/{}", note.kind.key()),
    }
}

/// 1 item of the "Needs you" list. A changed count does not change the id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NeedId {
    pub project: String,
    pub stage: StageKind,
    pub action: String,
}

/// The items of `after` that are not in `before`. `None` is the first list after the app starts: it sends nothing.
pub fn new_needs(before: Option<&BTreeSet<NeedId>>, after: &BTreeSet<NeedId>) -> Vec<NeedId> {
    before.map_or_else(Vec::new, |before| after.difference(before).cloned().collect())
}

/// How a run ended, for the run report of its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd {
    Done,
    Failed,
    Cancelled,
}

/// The counts of 1 burst of runs of a stage. `kind` is `RunFailed` when a run failed, else `RunsDone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunsReport {
    pub kind: NoteKind,
    pub done: usize,
    pub failed: usize,
}

impl RunsReport {
    fn new(done: usize, failed: usize) -> Option<Self> {
        let kind = if failed > 0 { NoteKind::RunFailed } else { NoteKind::RunsDone };
        (done + failed > 0).then_some(Self { kind, done, failed })
    }

    /// The app runs 1 of these runs again, so its result does not count. `None`: no other run is in the report.
    pub fn without(self, end: RunEnd) -> Option<Self> {
        match end {
            RunEnd::Done => Self::new(self.done.saturating_sub(1), self.failed),
            RunEnd::Failed => Self::new(self.done, self.failed.saturating_sub(1)),
            RunEnd::Cancelled => Some(self),
        }
    }

    /// The text of the note, for example "2 runs are done. 1 run failed."
    pub fn body(&self) -> String {
        let done = match self.done {
            0 => String::new(),
            1 => "1 run is done.".to_string(),
            n => format!("{n} runs are done."),
        };
        let failed = match self.failed {
            0 => String::new(),
            1 => "1 run failed.".to_string(),
            n => format!("{n} runs failed."),
        };
        format!("{done} {failed}").trim().to_string()
    }
}

/// Counts the runs of 1 stage, so the stage gets 1 note when its last live run ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageRuns {
    live: usize,
    done: usize,
    failed: usize,
}

impl StageRuns {
    pub fn started(&mut self) {
        self.live += 1;
    }

    /// The report is not sent, and the burst goes on.
    pub fn resume(&mut self, report: RunsReport) {
        self.done += report.done;
        self.failed += report.failed;
    }

    /// The app runs this ended run again, so its result does not count.
    pub fn again(&mut self, end: RunEnd) {
        match end {
            RunEnd::Done => self.done = self.done.saturating_sub(1),
            RunEnd::Failed => self.failed = self.failed.saturating_sub(1),
            RunEnd::Cancelled => {}
        }
    }

    /// The report when no run is live after this end; the counts then start again. `None` when only cancelled
    /// runs ended.
    pub fn ended(&mut self, end: RunEnd) -> Option<RunsReport> {
        // An end without a start counts as the end of the last live run.
        self.live = self.live.saturating_sub(1);
        match end {
            RunEnd::Done => self.done += 1,
            RunEnd::Failed => self.failed += 1,
            RunEnd::Cancelled => {}
        }
        if self.live > 0 {
            return None;
        }
        let StageRuns { done, failed, .. } = std::mem::take(self);
        RunsReport::new(done, failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 24, 10, 0, 0).unwrap()
    }
    fn note(kind: NoteKind, project: Option<&str>, stage: Option<StageKind>) -> Note {
        Note { kind, project: project.map(str::to_string), stage, title: "t".into(), body: "b".into() }
    }
    fn ctx(window_active: bool, on_screen: Option<(&str, StageKind)>) -> NotifyCtx<'_> {
        NotifyCtx { window_active, on_screen, bundled: true, now: now() }
    }
    fn acme(kind: NoteKind) -> Note {
        note(kind, Some("acme"), Some(StageKind::Discuss))
    }

    #[test]
    fn defaults_send_everything() {
        let p = NotifyPrefs::default();
        assert!(p.dock_badge && p.mute == Mute::Off && p.in_app_off.is_empty() && p.system_off.is_empty());
        assert_eq!(decide(&acme(NoteKind::RunsDone), &p, &ctx(true, None)), Delivery::Toast);
        assert_eq!(decide(&acme(NoteKind::RunsDone), &p, &ctx(false, None)), Delivery::System);
    }

    #[test]
    fn rule_1_switches() {
        let mut p = NotifyPrefs::default();
        p.in_app_off.insert(NoteKind::RunsDone);
        assert_eq!(decide(&acme(NoteKind::RunsDone), &p, &ctx(true, None)), Delivery::Nothing);
        assert_eq!(decide(&acme(NoteKind::RunsDone), &p, &ctx(false, None)), Delivery::System);
        p.system_off.insert(NoteKind::RunsDone);
        assert_eq!(decide(&acme(NoteKind::RunsDone), &p, &ctx(false, None)), Delivery::Nothing);
        // A badge has no macOS notification. An alert kind has no toast.
        let d = NotifyPrefs::default();
        assert_eq!(decide(&note(NoteKind::Badge, None, None), &d, &ctx(false, None)), Delivery::Nothing);
        assert_eq!(decide(&note(NoteKind::Badge, None, None), &d, &ctx(true, None)), Delivery::Toast);
        assert_eq!(decide(&note(NoteKind::PushFailed, None, None), &d, &ctx(true, None)), Delivery::Nothing);
        assert_eq!(decide(&note(NoteKind::PushFailed, None, None), &d, &ctx(false, None)), Delivery::System);
        assert_eq!(decide(&note(NoteKind::Limit, None, None), &d, &ctx(false, None)), Delivery::System);
    }

    #[test]
    fn rule_2_mute() {
        let mut p = NotifyPrefs { mute: Mute::Until(now() + chrono::Duration::minutes(1)), ..Default::default() };
        assert_eq!(decide(&acme(NoteKind::RunFailed), &p, &ctx(false, None)), Delivery::Nothing);
        p.mute = Mute::Until(now()); // ends exactly now
        assert_eq!(decide(&acme(NoteKind::RunFailed), &p, &ctx(false, None)), Delivery::System);
        p.mute = Mute::UntilTurnedOn;
        assert_eq!(decide(&acme(NoteKind::RunFailed), &p, &ctx(true, None)), Delivery::Nothing);
        p.mute = Mute::Off;
        p.muted_projects.insert("acme".into());
        assert_eq!(decide(&acme(NoteKind::RunFailed), &p, &ctx(false, None)), Delivery::Nothing);
        assert_eq!(
            decide(&note(NoteKind::RunFailed, Some("beta"), Some(StageKind::Discuss)), &p, &ctx(false, None)),
            Delivery::System
        );
        // an app-level note is not muted by a project
        assert_eq!(decide(&note(NoteKind::PushFailed, None, None), &p, &ctx(false, None)), Delivery::System);
        assert_eq!(Mute::for_one_hour(now()), Mute::Until(now() + chrono::Duration::hours(1)));
        let local = Local.with_ymd_and_hms(2026, 12, 24, 23, 30, 0).unwrap();
        let Mute::Until(t) = Mute::until_tomorrow(local) else { panic!() };
        assert_eq!(t.with_timezone(&Local), Local.with_ymd_and_hms(2026, 12, 25, 8, 0, 0).unwrap());
    }

    #[test]
    fn rules_3_to_5_place_and_bundle() {
        let p = NotifyPrefs::default();
        let here = ctx(true, Some(("acme", StageKind::Discuss)));
        assert_eq!(decide(&acme(NoteKind::WaitsOnYou), &p, &here), Delivery::Nothing);
        assert_eq!(
            decide(&note(NoteKind::WaitsOnYou, Some("acme"), Some(StageKind::FeatureLock)), &p, &here),
            Delivery::Toast
        );
        assert_eq!(
            decide(&note(NoteKind::WaitsOnYou, Some("beta"), Some(StageKind::Discuss)), &p, &here),
            Delivery::Toast
        );
        // Not in front: also for the stage on the screen.
        assert_eq!(
            decide(&acme(NoteKind::WaitsOnYou), &p, &ctx(false, Some(("acme", StageKind::Discuss)))),
            Delivery::System
        );
        let mut unbundled = ctx(false, None);
        unbundled.bundled = false;
        assert_eq!(decide(&acme(NoteKind::WaitsOnYou), &p, &unbundled), Delivery::Nothing);
    }

    #[test]
    fn one_note_for_one_burst() {
        let out = coalesce(vec![
            acme(NoteKind::RunsDone),
            acme(NoteKind::WaitsOnYou),
            note(NoteKind::RunsDone, Some("beta"), Some(StageKind::Discuss)),
            acme(NoteKind::RunFailed),
            note(NoteKind::PushFailed, None, None),
            note(NoteKind::Badge, None, None),
            note(NoteKind::Badge, None, None),
        ]);
        let got: Vec<(NoteKind, Option<&str>)> = out.iter().map(|n| (n.kind, n.project.as_deref())).collect();
        assert_eq!(
            got,
            [
                (NoteKind::RunFailed, Some("acme")),
                (NoteKind::RunsDone, Some("beta")),
                (NoteKind::PushFailed, None),
                (NoteKind::Badge, None)
            ]
        );
        assert_eq!(note_tag(&acme(NoteKind::RunFailed)), "acme/01-discuss");
        assert_eq!(note_tag(&acme(NoteKind::RunsDone)), "acme/01-discuss");
        assert_eq!(note_tag(&note(NoteKind::PushFailed, None, None)), "app/push_failed");
        assert!(coalesce(Vec::new()).is_empty());
        // Between 2 notes of 1 kind, the last one stays.
        let newer = Note { body: "new".into(), ..note(NoteKind::Badge, None, None) };
        assert_eq!(coalesce(vec![note(NoteKind::Badge, None, None), newer.clone()]), [newer]);
        // The most important note wins also when it arrives first.
        assert_eq!(coalesce(vec![acme(NoteKind::RunFailed), acme(NoteKind::RunsDone)]), [acme(NoteKind::RunFailed)]);
    }

    #[test]
    fn needs_diff() {
        let id = |p: &str, a: &str| NeedId { project: p.into(), stage: StageKind::Discuss, action: a.into() };
        let before: BTreeSet<NeedId> = [id("acme", "answer_questions")].into();
        let after: BTreeSet<NeedId> =
            [id("acme", "answer_questions"), id("acme", "lock"), id("beta", "rescore")].into();
        assert!(new_needs(None, &after).is_empty()); // the first list is the base
        assert_eq!(new_needs(Some(&before), &after), [id("acme", "lock"), id("beta", "rescore")]);
        assert!(new_needs(Some(&after), &before).is_empty());
    }

    #[test]
    fn kinds_and_prefs_round_trip() {
        assert_eq!(NoteKind::ALL.len(), 7);
        assert_eq!(
            NoteKind::ALL.iter().filter(|k| !k.has_in_app()).copied().collect::<Vec<_>>(),
            [NoteKind::PushFailed, NoteKind::Limit]
        );
        assert_eq!(NoteKind::ALL.iter().filter(|k| !k.has_system()).copied().collect::<Vec<_>>(), [NoteKind::Badge]);
        assert_eq!(NoteKind::WaitsOnYou.label(), "Work waits on you");
        let p = NotifyPrefs {
            in_app_off: [NoteKind::RunsDone].into(),
            system_off: [NoteKind::GatePassed].into(),
            mute: Mute::Until(now()),
            muted_projects: ["acme".to_string()].into(),
            dock_badge: false,
        };
        for mute in [Mute::Off, Mute::Until(now()), Mute::UntilTurnedOn] {
            let p = NotifyPrefs { mute, ..p.clone() };
            let text = toml::to_string(&p).unwrap();
            assert_eq!(toml::from_str::<NotifyPrefs>(&text).unwrap(), p);
        }
        for kind in NoteKind::ALL {
            assert_eq!(toml::Value::try_from(kind).unwrap().as_str(), Some(kind.key()));
        }
        assert_eq!(toml::from_str::<NotifyPrefs>("").unwrap(), NotifyPrefs::default());
        assert!(!toml::from_str::<NotifyPrefs>("dock_badge = false\nfuture = 1\n").unwrap().dock_badge);
    }

    #[test]
    fn run_results_of_a_stage_are_reported_once_when_it_is_idle() {
        let mut s = StageRuns::default();
        s.started();
        s.started();
        s.started();
        assert_eq!(s.ended(RunEnd::Failed), None); // 2 runs are live
        assert_eq!(s.ended(RunEnd::Done), None);
        assert_eq!(s.ended(RunEnd::Done), Some(RunsReport { kind: NoteKind::RunFailed, done: 2, failed: 1 }));
        // The counts start again.
        s.started();
        assert_eq!(s.ended(RunEnd::Done), Some(RunsReport { kind: NoteKind::RunsDone, done: 1, failed: 0 }));
        // Runs that the person cancelled give no note.
        s.started();
        s.started();
        assert_eq!(s.ended(RunEnd::Cancelled), None);
        assert_eq!(s.ended(RunEnd::Cancelled), None);
        assert_eq!(s, StageRuns::default());
        // An end without a start does not panic.
        assert_eq!(
            StageRuns::default().ended(RunEnd::Done),
            Some(RunsReport { kind: NoteKind::RunsDone, done: 1, failed: 0 })
        );
        assert_eq!(
            RunsReport { kind: NoteKind::RunFailed, done: 2, failed: 1 }.body(),
            "2 runs are done. 1 run failed."
        );
        assert_eq!(RunsReport { kind: NoteKind::RunsDone, done: 1, failed: 0 }.body(), "1 run is done.");
        assert_eq!(RunsReport { kind: NoteKind::RunFailed, done: 0, failed: 2 }.body(), "2 runs failed.");
    }
}
