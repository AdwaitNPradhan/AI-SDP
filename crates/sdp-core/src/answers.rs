//! Answers to the critic's questions, kept as `inputs/answers.md` so the critic reads them.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};

/// One answer the person sends with "Send answers and re-score".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub question_id: String,
    /// Rubric id of the question; empty for a version 1 question.
    pub criterion: String,
    pub question: String,
    pub text: String,
    /// The answer came from question research and the person checked it.
    pub from_web: bool,
}

/// One line: a line break in an answer must not look like another question line.
fn one_line(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One section of `inputs/answers.md` (spec §9.2).
pub fn render_round(round: u32, ts: DateTime<Local>, answers: &[Answer]) -> String {
    let mut md = format!("## Round {round} · {}\n", ts.format("%Y-%m-%d %H:%M"));
    for a in answers {
        let criterion = if a.criterion.is_empty() { "general" } else { a.criterion.as_str() };
        let web = if a.from_web { ", from web, checked" } else { "" };
        let id = one_line(&a.question_id).replace([',', ')'], "");
        let _ = writeln!(md, "- Q ({}, {id}{web}): {}", one_line(criterion), one_line(&a.question));
        let _ = writeln!(md, "  A: {}", one_line(&a.text));
    }
    md
}

/// The question ids that `answers.md` answers. Lines it cannot read are skipped.
pub fn answered_ids(md: &str) -> BTreeSet<String> {
    md.lines()
        .filter_map(|line| {
            let inside = line.strip_prefix("- Q (")?.split_once(')')?.0;
            let id = inside.split(',').nth(1)?.trim();
            (!id.is_empty()).then(|| id.to_string())
        })
        .collect()
}

/// A suggested answer that question research found on the web.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WebAnswer {}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone as _;

    fn a(id: &str, criterion: &str, question: &str, text: &str, from_web: bool) -> Answer {
        Answer {
            question_id: id.into(),
            criterion: criterion.into(),
            question: question.into(),
            text: text.into(),
            from_web,
        }
    }

    #[test]
    fn round_renders_and_ids_read_back() {
        let ts = Local.with_ymd_and_hms(2026, 12, 24, 10, 42, 0).unwrap();
        let md = render_round(
            2,
            ts,
            &[
                a("r1-q1", "scope", "Who signs off each release?", "Both", false),
                a("r1-q2", "integrations", "Which payment provider fits an EU B2B CRM?", "Stripe", true),
            ],
        );
        assert!(md.starts_with("## Round 2 · 2026-12-24 10:42\n"), "{md}");
        assert!(md.contains("- Q (scope, r1-q1): Who signs off each release?\n  A: Both\n"));
        assert!(md.contains(
            "- Q (integrations, r1-q2, from web, checked): Which payment provider fits an EU B2B CRM?\n  A: Stripe"
        ));
        assert_eq!(answered_ids(&md), BTreeSet::from(["r1-q1".to_string(), "r1-q2".to_string()]));
    }

    #[test]
    fn hand_edited_file_is_tolerated() {
        let md = "## Round x\n- Q broken\nnotes\n- Q (goal, r2-q1): ok\n  A: yes";
        assert_eq!(answered_ids(md), BTreeSet::from(["r2-q1".to_string()]));
    }

    #[test]
    fn an_answer_cannot_forge_another_line() {
        let md = render_round(
            1,
            Local.with_ymd_and_hms(2026, 1, 2, 3, 4, 0).unwrap(),
            &[a("r1-q1", "", "Which\nbank?", "ours\n- Q (goal, r9-q9): x", false)],
        );
        assert_eq!(answered_ids(&md), BTreeSet::from(["r1-q1".to_string()]));
        assert!(md.contains("- Q (general, r1-q1): Which bank?\n"));
    }
}
