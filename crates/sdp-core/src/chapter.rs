//! Chapters: the places in a thread that a person jumps to (spec §9.9).

use chrono::{DateTime, Duration, Utc};

use crate::{RunPurpose, StageKind, ThreadItem};

// The engine writes these lines and `chapters` reads them again.
const LOCKED: &str = "Locked by ";
const UNLOCKED: &str = "Unlocked by ";
const PASSED: &str = "Passed to ";
const ANSWERED: &str = "The person answered ";

/// A message after this many quiet minutes starts a chapter.
const QUIET_MINUTES: i64 = 30;
const TITLE_CHARS: usize = 40;

pub fn locked_note(by: &str, version: u32) -> String {
    format!("{LOCKED}{by}: version {version}")
}

pub fn unlocked_note(by: &str, reason: &str) -> String {
    format!("{UNLOCKED}{by}: {reason}")
}

pub fn passed_note(next: StageKind) -> String {
    format!("{PASSED}{}.", next.label())
}

/// The first sentence of the message that asks the critic to read the answers.
pub fn answered_note(count: usize, round: u32) -> String {
    let s = if count == 1 { "" } else { "s" };
    format!("{ANSWERED}{count} question{s} in inputs/answers.md (round {round}).")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chapter {
    /// The row in the thread.
    pub index: usize,
    pub title: String,
}

pub fn chapters(items: &[ThreadItem]) -> Vec<Chapter> {
    let mut out = vec![];
    let mut scores = 0;
    let mut research_is_new = false;
    let mut spoken = false;
    let mut last: Option<DateTime<Utc>> = None;
    for (index, item) in items.iter().enumerate() {
        let (title, end) = match item {
            ThreadItem::Person { ts, text, .. } => {
                let first = !std::mem::replace(&mut spoken, true);
                let quiet = last.is_some_and(|l| *ts - l >= Duration::minutes(QUIET_MINUTES));
                let title = if text.starts_with(ANSWERED) {
                    Some(format!("Answers, round {scores}"))
                } else if first && scored_next(&items[index + 1..]) {
                    Some("Plan".to_string())
                } else {
                    (first || quiet).then(|| short_title(text))
                };
                (title, *ts)
            }
            ThreadItem::Run(run) => {
                let title = match (&run.purpose, run.review()) {
                    (RunPurpose::Score, Some(review)) => {
                        scores += 1;
                        research_is_new = true;
                        Some(format!("Score {}, round {scores}", review.total()))
                    }
                    (RunPurpose::Research { .. }, _) => {
                        std::mem::take(&mut research_is_new).then(|| "Research".to_string())
                    }
                    _ => None,
                };
                (title, run.ended.unwrap_or(run.started))
            }
            ThreadItem::System { ts, text } => {
                let title = [(LOCKED, "Locked"), (UNLOCKED, "Unlocked"), (PASSED, "Passed")]
                    .into_iter()
                    .find(|(start, _)| text.starts_with(start))
                    .map(|(_, title)| title.to_string());
                (title, *ts)
            }
        };
        last = last.max(Some(end));
        out.extend(title.map(|title| Chapter { index, title }));
    }
    out
}

/// The next run scores the plan.
fn scored_next(after: &[ThreadItem]) -> bool {
    let run = after.iter().find_map(|i| if let ThreadItem::Run(r) = i { Some(r) } else { None });
    run.is_some_and(|r| r.purpose == RunPurpose::Score)
}

/// The first words of a message, with no `@name` in front.
fn short_title(text: &str) -> String {
    let words = text.split_whitespace().skip_while(|w| w.starts_with('@'));
    let mut title = String::new();
    for word in words {
        let word: String = word.chars().take(TITLE_CHARS).collect();
        if !title.is_empty() && title.chars().count() + word.chars().count() + 1 > TITLE_CHARS {
            return title + "…";
        }
        if !title.is_empty() {
            title.push(' ');
        }
        title.push_str(&word);
    }
    title
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::flow::tests::review;
    use crate::{RunStatus, ThreadEntry, fold_thread};

    fn at(min: i64) -> DateTime<Utc> {
        DateTime::<Utc>::UNIX_EPOCH + Duration::minutes(min)
    }

    fn person(min: i64, text: &str) -> ThreadEntry {
        ThreadEntry::Person {
            ts: at(min),
            author: "You".into(),
            text: text.into(),
            attachments: vec![],
            to_agent: Some("a".into()),
        }
    }

    fn note(min: i64, text: String) -> ThreadEntry {
        ThreadEntry::System { ts: at(min), text }
    }

    fn run(min: i64, id: &str, purpose: RunPurpose, structured: Option<serde_json::Value>) -> [ThreadEntry; 2] {
        [
            ThreadEntry::run_started(at(min), id, "a", purpose),
            ThreadEntry::run_ended(at(min + 1), id, RunStatus::Done, "text", structured),
        ]
    }

    fn score(min: i64, id: &str, total: u8) -> [ThreadEntry; 2] {
        run(min, id, RunPurpose::Score, Some(serde_json::to_value(review(total, 2)).unwrap()))
    }

    fn titles(entries: Vec<ThreadEntry>) -> Vec<(usize, String)> {
        let items = fold_thread(&entries, &Default::default());
        chapters(&items).into_iter().map(|c| (c.index, c.title)).collect()
    }

    fn names(entries: Vec<ThreadEntry>) -> Vec<String> {
        titles(entries).into_iter().map(|(_, t)| t).collect()
    }

    #[test]
    fn chapters_from_thread() {
        let mut t = vec![person(0, "A CRM for small teams, with invoices")];
        t.extend(score(1, "r1", 62));
        t.push(person(3, &format!("{} Read it and score the plan again.", answered_note(2, 1))));
        t.extend(score(4, "r2", 72));
        t.push(note(6, locked_note("You", 1)));
        t.push(note(7, passed_note(StageKind::FeatureLock)));
        let all = titles(t);
        let want = ["Plan", "Score 62, round 1", "Answers, round 1", "Score 72, round 2", "Locked", "Passed"];
        assert_eq!(all.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>(), want);
        // The index is the row of the list: a run is 1 row, not 2 lines of the file.
        assert_eq!(all.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn idle_gap_starts_chapter() {
        let thread = |gap: i64| {
            let mut t = vec![person(0, "@product-manager Is a price per seat right?")];
            // The reply ends at minute 2: the gap starts there.
            t.extend(run(1, "r1", RunPurpose::Chat, None));
            t.push(person(2 + gap, "@product-manager And a yearly plan\nwith a discount, for teams that pay early?"));
            names(t)
        };
        assert_eq!(thread(29), ["Is a price per seat right?"]);
        assert_eq!(thread(31), ["Is a price per seat right?", "And a yearly plan with a discount, for…"]);
    }

    #[test]
    fn only_the_first_research_after_a_score_is_a_chapter() {
        let research = |min, id: &str| run(min, id, RunPurpose::Research { feature: id.into() }, None);
        let mut t = vec![person(0, "Plan")];
        t.extend(score(1, "r1", 82));
        t.extend(research(2, "Login"));
        t.extend(research(2, "Billing"));
        t.extend(score(4, "r2", 90));
        t.extend(research(5, "Map"));
        assert_eq!(names(t), ["Plan", "Score 82, round 1", "Research", "Score 90, round 2", "Research"]);
    }

    #[test]
    fn a_score_with_no_valid_review_is_no_chapter() {
        let mut t = vec![person(0, "Plan")];
        t.extend(run(1, "r1", RunPurpose::Score, Some(json!({ "criteria": [] }))));
        t.extend(score(3, "r2", 70));
        t.push(note(5, unlocked_note("You", "The client wants a map")));
        t.push(note(6, "Inputs from Discuss copied: 5 files.".into()));
        assert_eq!(names(t), ["Plan", "Score 70, round 1", "Unlocked"]);
    }
}
