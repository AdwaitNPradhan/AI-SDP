//! XP, levels, the streak and the badges. All of it is calculated from the events each time and
//! never stored, so it cannot drift from what really happened.

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Days, FixedOffset, NaiveDate, Utc};
use serde::Deserialize as _;
use serde_json::Value;

use crate::{Event, EventKind, RunPurpose, StageKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelInfo {
    pub level: u32,
    /// All XP so far.
    pub into: u32,
    /// The XP at which the next level starts.
    pub need: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Badge {
    pub id: &'static str,
    pub title: &'static str,
    /// How to earn it.
    pub rule: &'static str,
    pub earned: Option<DateTime<Utc>>,
}

fn number(data: &Value, key: &str) -> Option<u32> {
    data[key].as_u64().map(|n| u32::try_from(n).unwrap_or(u32::MAX))
}

fn is_research(e: &Event) -> bool {
    // A second try after a reply that the app cannot read is the same piece of work.
    e.kind == EventKind::RunDone
        && e.data["retry"] != true
        && matches!(
            RunPurpose::deserialize(&e.data["purpose"]),
            Ok(RunPurpose::Research { .. } | RunPurpose::QuestionResearch { .. })
        )
}

/// The XP of 1 project. `events` are in the order of time.
pub fn xp(events: &[Event]) -> u32 {
    let mut best: BTreeMap<StageKind, u32> = BTreeMap::new();
    let mut once = BTreeSet::new();
    let mut sum = 0u32;
    for e in events {
        let version = number(&e.data, "version").unwrap_or(0);
        sum = sum.saturating_add(match e.kind {
            // The studio repo is shared, so the numbers have a limit.
            EventKind::AnswersSubmitted => 10 * number(&e.data, "count").unwrap_or(0).min(50),
            EventKind::ScoreRecorded => {
                let total = number(&e.data, "total").unwrap_or(0).min(100);
                let best = best.entry(e.stage).or_default();
                let more = total.saturating_sub(*best);
                *best += more;
                more
            }
            EventKind::RunDone if is_research(e) => 25,
            EventKind::GatePassed if once.insert(("gate", e.stage, version)) => 50,
            EventKind::StageLocked if once.insert(("lock", e.stage, version)) => 100,
            _ => 0,
        });
    }
    sum
}

/// Level n starts at 100·n·(n−1) XP: 0, 200, 600, 1,200…
pub fn level(xp: u32) -> LevelInfo {
    let start = |n: u32| 100u32.saturating_mul(n).saturating_mul(n - 1);
    let mut level = 1;
    while level < 6_000 && start(level + 1) <= xp {
        level += 1;
    }
    LevelInfo { level, into: xp, need: start(level + 1) }
}

/// The days with an answer or a lock, and the first such moment of each day.
fn active_days<'a>(
    events: impl IntoIterator<Item = &'a Event>,
    offset: FixedOffset,
) -> BTreeMap<NaiveDate, DateTime<Utc>> {
    let mut days = BTreeMap::new();
    for e in events {
        if matches!(e.kind, EventKind::AnswersSubmitted | EventKind::StageLocked) {
            let first = days.entry(e.ts.with_timezone(&offset).date_naive()).or_insert(e.ts);
            *first = e.ts.min(*first);
        }
    }
    days
}

/// Days in a row with an answer or a lock. A streak that reached yesterday still counts: today is
/// not over yet.
pub fn streak(events: &[Event], today: NaiveDate, offset: FixedOffset) -> u32 {
    let days = active_days(events, offset);
    let before = |day: NaiveDate| day.checked_sub_days(Days::new(1)).unwrap_or(NaiveDate::MIN);
    let mut day = if days.contains_key(&today) { today } else { before(today) };
    let mut n = 0;
    while day > NaiveDate::MIN && days.contains_key(&day) {
        n += 1;
        day = before(day);
    }
    n
}

/// When the first streak of 7 days was complete.
fn seven_days(events: &[&Event], offset: FixedOffset) -> Option<DateTime<Utc>> {
    let (mut last, mut n) = (None, 0);
    for (day, ts) in active_days(events.iter().copied(), offset) {
        n = if last.is_some_and(|l: NaiveDate| l.succ_opt() == Some(day)) { n + 1 } else { 1 };
        if n == 7 {
            return Some(ts);
        }
        last = Some(day);
    }
    None
}

/// The person looked at every web answer of the plan before the lock, and there was at least 1.
fn no_guesswork(project: &[Event], lock: &Event) -> bool {
    let checked = |id: &Value| {
        let same = |e: &Event| e.kind == EventKind::WebAnswerChecked && e.stage == lock.stage;
        project.iter().any(|e| same(e) && e.ts <= lock.ts && e.data["question_id"] == *id)
    };
    lock.data["web_answers"].as_array().is_some_and(|ids| !ids.is_empty() && ids.iter().all(checked))
}

/// When 3 different stages were locked, in a project that had no stale stage until then.
fn zero_stale(project: &[Event]) -> Option<DateTime<Utc>> {
    let mut stages = BTreeSet::new();
    for e in project {
        match e.kind {
            EventKind::StageStale => return None,
            EventKind::StageLocked => {
                stages.insert(e.stage);
                if stages.len() == 3 {
                    return Some(e.ts);
                }
            }
            _ => {}
        }
    }
    None
}

/// The 8 badges, over the events of all projects. `offset` is the time zone of the person.
pub fn achievements(projects: &[Vec<Event>], offset: FixedOffset) -> Vec<Badge> {
    let mut all: Vec<&Event> = projects.iter().flatten().collect();
    all.sort_by_key(|e| e.ts);
    let first_lock = |good: &dyn Fn(&[Event], &Event) -> bool| {
        let locks = projects.iter().flat_map(|p| p.iter().map(move |e| (p.as_slice(), e)));
        locks.filter(|(p, e)| e.kind == EventKind::StageLocked && good(p, e)).map(|(_, e)| e.ts).min()
    };
    let badge = |id, title, rule, earned| Badge { id, title, rule, earned };
    vec![
        badge("first-lock", "First Lock", "Lock a stage.", first_lock(&|_, _| true)),
        badge(
            "sharp-plan",
            "Sharp Plan",
            "Lock Discuss with a score of 90 or more.",
            first_lock(&|_, e| e.stage == StageKind::Discuss && number(&e.data, "score") >= Some(90)),
        ),
        badge(
            "no-guesswork",
            "No Guesswork",
            "Check every web answer before you lock Discuss.",
            first_lock(&|p, e| e.stage == StageKind::Discuss && no_guesswork(p, e)),
        ),
        badge(
            "clean-sweep",
            "Clean Sweep",
            "Lock a stage with no open question.",
            first_lock(&|_, e| number(&e.data, "open_questions") == Some(0)),
        ),
        badge(
            "researcher",
            "Researcher",
            "Finish 10 research runs.",
            all.iter().filter(|e| is_research(e)).nth(9).map(|e| e.ts),
        ),
        badge("streak-7", "Streak 7", "Answer questions or lock a stage on 7 days in a row.", seven_days(&all, offset)),
        badge(
            "zero-stale",
            "Zero Stale",
            "Lock 3 stages of a project before any stage goes stale.",
            projects.iter().filter_map(|p| zero_stale(p)).min(),
        ),
        badge("ship-it", "Ship It", "Lock Ship & Care.", first_lock(&|_, e| e.stage == StageKind::Ship)),
    ]
}

/// What the person reached, in all projects.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    /// The slug and the XP of each project.
    pub projects: Vec<(String, u32)>,
    pub streak: u32,
    pub badges: Vec<Badge>,
}

pub fn progress(projects: Vec<(String, Vec<Event>)>, now: DateTime<FixedOffset>) -> Progress {
    let (names, events): (Vec<String>, Vec<Vec<Event>>) = projects.into_iter().unzip();
    let badges = achievements(&events, *now.offset());
    let xps: Vec<u32> = events.iter().map(|e| xp(e)).collect();
    let streak = streak(&events.concat(), now.date_naive(), *now.offset());
    Progress { projects: names.into_iter().zip(xps).collect(), streak, badges }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::StageKind::{Build, Discuss, FeatureLock, Prototype, Ship};
    use chrono::{FixedOffset, NaiveDate, TimeZone, Utc};
    use serde_json::{Value, json};

    fn ev(kind: EventKind, stage: StageKind, data: Value) -> Event {
        let ts = Utc.with_ymd_and_hms(2026, 12, 24, 12, 0, 0).unwrap();
        Event { ts, project: "p".into(), stage, run_id: None, kind, data }
    }
    fn at(mut e: Event, day: u32, hour: u32) -> Event {
        e.ts = Utc.with_ymd_and_hms(2026, 12, day, hour, 0, 0).unwrap();
        e
    }
    fn answers(n: u32) -> Event {
        ev(EventKind::AnswersSubmitted, Discuss, json!({ "round": 1, "count": n, "web_checked": 0 }))
    }
    fn score(round: u32, total: u32) -> Event {
        ev(EventKind::ScoreRecorded, Discuss, json!({ "round": round, "total": total }))
    }
    fn done(purpose: RunPurpose) -> Event {
        ev(EventKind::RunDone, Discuss, json!({ "agent": "a", "purpose": purpose }))
    }
    fn research_done() -> Event {
        done(RunPurpose::Research { feature: "Login".into() })
    }
    fn gate_passed(version: u32) -> Event {
        ev(EventKind::GatePassed, Discuss, json!({ "score": 85, "version": version }))
    }
    fn locked(stage: StageKind, version: u32) -> Event {
        ev(EventKind::StageLocked, stage, json!({ "version": version }))
    }
    fn d(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).unwrap()
    }
    fn utc() -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }
    fn earned(projects: &[Vec<Event>]) -> Vec<&'static str> {
        achievements(projects, utc()).iter().filter(|b| b.earned.is_some()).map(|b| b.id).collect()
    }

    #[test]
    fn xp_table() {
        let events =
            [answers(3), score(1, 62), score(2, 72), score(3, 70), research_done(), gate_passed(1), locked(Discuss, 1)];
        // The first score counts from 0, and a lower score takes nothing away.
        assert_eq!(xp(&events), 30 + 62 + 10 + 25 + 50 + 100);
        assert_eq!(xp(&[done(RunPurpose::QuestionResearch { question_id: "q1".into() })]), 25);
        assert_eq!(xp(&[done(RunPurpose::Chat), done(RunPurpose::Score)]), 0);
        // The second try after a reply that the app cannot read is the same piece of work.
        let mut again = research_done();
        again.data["retry"] = json!(true);
        assert_eq!(xp(&[research_done(), again]), 25);
    }

    #[test]
    fn xp_once_per_version_and_stage() {
        assert_eq!(xp(&[locked(Discuss, 1), locked(Discuss, 1), locked(Discuss, 2), locked(FeatureLock, 1)]), 300);
        assert_eq!(xp(&[gate_passed(1), gate_passed(1), gate_passed(2)]), 100);
        let other = ev(EventKind::ScoreRecorded, Build, json!({ "total": 40 }));
        assert_eq!(xp(&[score(1, 62), other]), 102, "each stage has its own best score");
    }

    /// The files come from a shared repo: a wild number must not give wild XP or a crash.
    #[test]
    fn odd_data_is_safe() {
        assert_eq!(xp(&[score(1, 4_000_000_000), answers(u32::MAX), answers(u32::MAX)]), 100 + 2 * 500);
        assert_eq!(xp(&[ev(EventKind::ScoreRecorded, Discuss, json!("text")), locked(Discuss, 0)]), 100);
    }

    #[test]
    fn levels() {
        assert_eq!((level(0).level, level(199).level, level(200).level), (1, 1, 2));
        assert_eq!((level(599).level, level(600).level, level(1200).level), (2, 3, 4));
        assert_eq!(level(420), LevelInfo { level: 2, into: 420, need: 600 });
    }

    #[test]
    fn streak_counts_days_in_a_row() {
        let on = |days: &[u32]| -> Vec<Event> { days.iter().map(|day| at(answers(1), *day, 12)).collect() };
        let mixed = [on(&[22, 24]), vec![at(locked(Discuss, 1), 23, 9)]].concat();
        assert_eq!(streak(&mixed, d(24), utc()), 3);
        assert_eq!(streak(&on(&[22, 24]), d(24), utc()), 1);
        assert_eq!(streak(&on(&[22, 23]), d(24), utc()), 2, "today is not over yet");
        assert_eq!(streak(&on(&[21, 22]), d(24), utc()), 0);
        assert_eq!(streak(&[at(score(1, 80), 24, 12)], d(24), utc()), 0, "only answers and locks count");
        // 20:00 UTC on day 23 is day 24 in India.
        let ist = FixedOffset::east_opt(19_800).unwrap();
        assert_eq!(streak(&[at(answers(1), 23, 20), at(answers(1), 23, 3)], d(24), ist), 2);
    }

    #[test]
    fn badges_of_a_locked_plan() {
        let lock = |score: u32, web: &[&str], open: u32| {
            let data = json!({ "version": 1, "score": score, "web_answers": web, "open_questions": open });
            at(ev(EventKind::StageLocked, Discuss, data), 24, 12)
        };
        let check =
            |id: &str, hour| at(ev(EventKind::WebAnswerChecked, Discuss, json!({ "question_id": id })), 24, hour);
        let all = achievements(&[], utc());
        let ids = ["first-lock", "sharp-plan", "no-guesswork", "clean-sweep", "researcher", "streak-7", "zero-stale"];
        assert_eq!(all.iter().map(|b| b.id).collect::<Vec<_>>(), [&ids[..], &["ship-it"]].concat());
        assert!(all.iter().all(|b| b.earned.is_none() && !b.rule.is_empty()));

        let best = vec![check("q1", 9), check("q2", 10), lock(92, &["q1", "q2"], 0)];
        assert_eq!(earned(&[best]), ["first-lock", "sharp-plan", "no-guesswork", "clean-sweep"]);
        assert_eq!(earned(&[vec![lock(89, &[], 2)]]), ["first-lock"], "no web answer is no proof of care");
        assert_eq!(earned(&[vec![check("q1", 9), lock(89, &["q1", "q2"], 1)]]), ["first-lock"]);
        assert_eq!(earned(&[vec![lock(89, &["q1"], 1), check("q1", 13)]]), ["first-lock"], "checked too late");
        // The feature list has no questions, so its lock proves nothing about them.
        assert_eq!(earned(&[vec![locked(FeatureLock, 1)]]), ["first-lock"]);
        assert_eq!(earned(&[vec![locked(Ship, 1)]]), ["first-lock", "ship-it"]);
    }

    #[test]
    fn badges_over_time() {
        let runs = |n: usize| vec![research_done(); n];
        assert_eq!(earned(&[runs(9)]), Vec::<&str>::new());
        assert_eq!(earned(&[runs(4), runs(6)]), ["researcher"]);

        let days = |n: u32| (1..=n).map(|day| at(answers(1), day, 12)).collect::<Vec<_>>();
        assert_eq!(earned(&[days(6)]), Vec::<&str>::new());
        let week = achievements(&[days(9)], utc());
        let badge = week.iter().find(|b| b.id == "streak-7").unwrap();
        assert_eq!(badge.earned, Some(at(answers(1), 7, 12).ts), "the date is the day it was reached");

        let three = [Discuss, FeatureLock, Prototype].map(|s| at(locked(s, 1), 10, 12)).to_vec();
        let stale = |day| at(ev(EventKind::StageStale, FeatureLock, json!({})), day, 12);
        assert_eq!(earned(std::slice::from_ref(&three)), ["first-lock", "zero-stale"]);
        assert_eq!(earned(&[[vec![stale(9)], three.clone()].concat()]), ["first-lock"]);
        assert_eq!(earned(&[[three, vec![stale(11)]].concat()]), ["first-lock", "zero-stale"], "a badge stays");
        let twice = vec![locked(Discuss, 1), locked(Discuss, 2), locked(FeatureLock, 1)];
        assert_eq!(earned(&[twice]), ["first-lock"], "3 stages, not 3 locks");
    }
}
