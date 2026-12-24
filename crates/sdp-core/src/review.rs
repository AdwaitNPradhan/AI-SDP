use std::collections::BTreeSet;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Plan Critic rubric: (id, label, weight). Weights sum to 100.
pub const RUBRIC: [(&str, &str, u8); 8] = [
    ("goal", "Goal and success measure", 15),
    ("users", "Users", 10),
    ("scope", "Scope and out-of-scope", 15),
    ("features", "Feature list complete", 20),
    ("acceptance", "Acceptance criteria", 15),
    ("constraints", "Constraints (time, budget, tech)", 10),
    ("risks", "Risks and unknowns", 10),
    ("integrations", "Integrations and data", 5),
];

/// The most features that a review may list. One research run starts for each feature.
pub const MAX_FEATURES: usize = 60;
/// The most characters in the text of a question and in 1 suggested answer.
pub const QUESTION_MAX: usize = 500;
pub const OPTION_MAX: usize = 120;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CriterionScore {
    pub id: String,
    /// 0..=100; the engine applies the weight.
    pub score: u8,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureBrief {
    pub name: String,
    pub summary: String,
}

/// A question whose answer would raise the score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// "r{round}-q{n}"; the critic keeps the id when it asks the same question again.
    pub id: String,
    pub text: String,
    /// Rubric id the answer helps. Empty for questions from a version 1 review.
    pub criterion: String,
    /// About how many points the answer is worth (0..=20).
    #[serde(default)]
    pub gain: u8,
    /// Up to 4 short suggested answers.
    #[serde(default)]
    pub options: Vec<String>,
    /// Public web sources can answer it, so the app may research it.
    #[serde(default)]
    pub web: bool,
}

/// The Plan Critic's structured reply (`artifacts/plan-review.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "RawReview")]
pub struct PlanReview {
    pub summary: String,
    pub criteria: Vec<CriterionScore>,
    pub questions: Vec<Question>,
    pub features: Vec<FeatureBrief>,
}

/// What is on disk: version 2 has `questions`, version 1 had `missing_questions` (plain strings).
#[derive(Deserialize)]
struct RawReview {
    summary: String,
    criteria: Vec<CriterionScore>,
    #[serde(default)]
    questions: Option<Vec<Question>>,
    #[serde(default)]
    missing_questions: Vec<String>,
    features: Vec<FeatureBrief>,
}

impl From<RawReview> for PlanReview {
    fn from(raw: RawReview) -> PlanReview {
        let questions = raw.questions.unwrap_or_else(|| {
            let old = raw.missing_questions.into_iter().enumerate();
            old.map(|(i, text)| Question {
                id: format!("r1-q{}", i + 1),
                text,
                criterion: String::new(),
                gain: 0,
                options: vec![],
                web: false,
            })
            .collect()
        });
        PlanReview { summary: raw.summary, criteria: raw.criteria, questions, features: raw.features }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReviewError {
    #[error("criterion `{0}` is missing")]
    MissingCriterion(String),
    #[error("criterion `{0}` appears more than once")]
    DuplicateCriterion(String),
    #[error("criterion `{0}` is not in the rubric")]
    UnknownCriterion(String),
    #[error("criterion `{0}` has score {1}; scores run from 0 to 100")]
    ScoreOutOfRange(String, u8),
    #[error("the review lists no features")]
    NoFeatures,
    #[error("more than {max} features; group small items", max = MAX_FEATURES)]
    TooManyFeatures,
    #[error("question `{0}` has gain {1}; gain runs from 0 to 20")]
    BadGain(String, u8),
    #[error("question `{0}` has more than 4 options")]
    TooManyOptions(String),
    #[error("question id `{0}` appears more than once")]
    DuplicateQuestion(String),
    #[error("question id `{0}` is not valid: use 1 to 24 characters of a-z, 0-9 and `-`, like r2-q1")]
    BadQuestionId(String),
    #[error("{0} is longer than {1} characters")]
    TooLong(String, usize),
}

impl PlanReview {
    /// The check for a new reply of the critic. A stored review from before the cap still loads,
    /// because `validate` does not count the features.
    pub fn validate_new(&self) -> Result<(), ReviewError> {
        if self.features.len() > MAX_FEATURES {
            return Err(ReviewError::TooManyFeatures);
        }
        self.validate()
    }

    pub fn validate(&self) -> Result<(), ReviewError> {
        let mut seen = BTreeSet::new();
        for c in &self.criteria {
            if !RUBRIC.iter().any(|(id, _, _)| *id == c.id) {
                return Err(ReviewError::UnknownCriterion(c.id.clone()));
            }
            if !seen.insert(c.id.as_str()) {
                return Err(ReviewError::DuplicateCriterion(c.id.clone()));
            }
        }
        if let Some((id, _, _)) = RUBRIC.iter().find(|(id, _, _)| !seen.contains(id)) {
            return Err(ReviewError::MissingCriterion((*id).to_string()));
        }
        if let Some(c) = self.criteria.iter().find(|c| c.score > 100) {
            return Err(ReviewError::ScoreOutOfRange(c.id.clone(), c.score));
        }
        if self.features.is_empty() {
            return Err(ReviewError::NoFeatures);
        }
        let mut ids = BTreeSet::new();
        for q in &self.questions {
            // The id names a file and goes into messages for agents.
            let plain = q.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
            if q.id.is_empty() || q.id.len() > 24 || !plain {
                return Err(ReviewError::BadQuestionId(q.id.chars().take(40).collect()));
            }
            // Version 1 questions carry no criterion.
            if !q.criterion.is_empty() && !RUBRIC.iter().any(|(id, _, _)| *id == q.criterion) {
                return Err(ReviewError::UnknownCriterion(q.criterion.clone()));
            }
            if q.gain > 20 {
                return Err(ReviewError::BadGain(q.id.clone(), q.gain));
            }
            if q.options.len() > 4 {
                return Err(ReviewError::TooManyOptions(q.id.clone()));
            }
            if !ids.insert(q.id.as_str()) {
                return Err(ReviewError::DuplicateQuestion(q.id.clone()));
            }
        }
        self.check_lengths()
    }

    /// The values go to git and to the views as they are, so a very long one is refused.
    fn check_lengths(&self) -> Result<(), ReviewError> {
        let check = |text: &str, max: usize, field: &dyn Fn() -> String| {
            if text.chars().count() > max { Err(ReviewError::TooLong(field(), max)) } else { Ok(()) }
        };
        check(&self.summary, 4000, &|| "the summary".into())?;
        for c in &self.criteria {
            check(&c.reason, 1000, &|| format!("the reason of `{}`", c.id))?;
        }
        for q in &self.questions {
            check(&q.text, QUESTION_MAX, &|| format!("the text of question `{}`", q.id))?;
            for option in &q.options {
                check(option, OPTION_MAX, &|| format!("an option of question `{}`", q.id))?;
            }
        }
        for (f, n) in self.features.iter().zip(1..) {
            check(&f.name, 120, &|| format!("the name of feature {n}"))?;
            check(&f.summary, 1000, &|| format!("the summary of feature {n}"))?;
        }
        Ok(())
    }

    /// Weighted total, rounded half up. Unknown ids count as 0.
    pub fn total(&self) -> u8 {
        let sum: u32 = self
            .criteria
            .iter()
            .filter_map(|c| {
                RUBRIC.iter().find(|(id, _, _)| *id == c.id).map(|(_, _, w)| *w as u32 * c.score.min(100) as u32)
            })
            .sum();
        ((sum + 50) / 100) as u8
    }

    pub fn to_markdown(&self) -> String {
        let mut md = String::new();
        let _ = writeln!(md, "# Plan review: {}/100\n\n{}\n", self.total(), self.summary);
        md.push_str("| Criterion | Weight | Score | Reason |\n|---|---|---|---|\n");
        for (id, label, weight) in RUBRIC {
            if let Some(c) = self.criteria.iter().find(|c| c.id == id) {
                let _ = writeln!(md, "| {label} | {weight} | {} | {} |", c.score, c.reason.replace('|', "\\|"));
            }
        }
        md.push_str("\n## Questions\n\n");
        for q in &self.questions {
            let _ = writeln!(md, "- {} (about +{})", q.text, q.gain);
            for o in &q.options {
                let _ = writeln!(md, "  - {o}");
            }
        }
        md.push_str("\n## Features\n\n");
        for f in &self.features {
            let _ = writeln!(md, "- **{}**: {}", f.name, f.summary);
        }
        md
    }
}

/// JSON Schema the critic's reply must match (`--json-schema`).
pub fn plan_review_schema() -> Value {
    let ids: Vec<&str> = RUBRIC.iter().map(|(id, _, _)| *id).collect();
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["summary", "criteria", "questions", "features"],
        "properties": {
            "summary": { "type": "string" },
            "criteria": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["id", "score", "reason"],
                    "properties": {
                        "id": { "type": "string", "enum": ids },
                        "score": { "type": "integer", "minimum": 0, "maximum": 100 },
                        "reason": { "type": "string" }
                    }
                }
            },
            "questions": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["id", "text", "criterion", "gain", "options", "web"],
                    "properties": {
                        "id": { "type": "string", "minLength": 1 },
                        "text": { "type": "string", "minLength": 1 },
                        "criterion": { "type": "string", "enum": ids },
                        "gain": { "type": "integer", "minimum": 0, "maximum": 20 },
                        "options": { "type": "array", "maxItems": 4, "items": { "type": "string" } },
                        "web": { "type": "boolean" }
                    }
                }
            },
            "features": {
                "type": "array",
                "maxItems": MAX_FEATURES,
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["name", "summary"],
                    "properties": {
                        "name": { "type": "string" },
                        "summary": { "type": "string" }
                    }
                }
            }
        }
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateCheck {
    pub label: String,
    pub ok: bool,
    /// Short words for what is still missing, such as "score 80 (now 72)".
    #[serde(default)]
    pub needs: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GateReport {
    pub passed: bool,
    pub checks: Vec<GateCheck>,
}

/// Discuss gate from a review alone. The engine uses `flow::gate`, which also knows a failed score round.
pub fn discuss_gate(review: Option<&PlanReview>, researched: usize, bar: u8) -> GateReport {
    let mut cfg = crate::ProjectConfig::new("x", "x", crate::Track::Fixed);
    cfg.score_bar = bar;
    let stages = std::collections::BTreeMap::new();
    let (answered, web_answers) = (BTreeSet::new(), std::collections::BTreeMap::new());
    let input = crate::FlowInput {
        cfg: &cfg,
        stages: &stages,
        review,
        researched,
        estimate: None,
        answered: &answered,
        web_answers: &web_answers,
        runs: &[],
        limit: None,
        paused: 0,
        not_started: 0,
    };
    crate::gate(crate::StageKind::Discuss, &input)
}

/// Where a feature's research is kept. The slug keeps it readable; the hash of the full name keeps
/// features apart whose slugs match ("C++ SDK", "C# SDK") or are empty (non-Latin names).
pub fn research_file(feature: &str) -> String {
    use sha2::{Digest, Sha256};
    let slug = crate::slugify(feature);
    let hash = Sha256::digest(feature.as_bytes());
    let short: String = hash.iter().take(4).map(|b| format!("{b:02x}")).collect();
    format!("research/{}-{short}.md", if slug.is_empty() { "feature" } else { &slug })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn review_with(f: impl Fn(&str) -> u8) -> PlanReview {
        PlanReview {
            summary: "A CRM for a small sales team.".into(),
            criteria: RUBRIC
                .iter()
                .map(|(id, _, _)| CriterionScore { id: (*id).into(), score: f(id), reason: format!("{id} ok") })
                .collect(),
            questions: vec![Question {
                id: "r1-q1".into(),
                text: "Who signs off releases?".into(),
                criterion: "acceptance".into(),
                gain: 4,
                options: vec![],
                web: false,
            }],
            features: vec![
                FeatureBrief { name: "Login".into(), summary: "Email login".into() },
                FeatureBrief { name: "Billing".into(), summary: "Monthly invoices".into() },
            ],
        }
    }

    #[test]
    fn rubric_weights_sum_to_100() {
        assert_eq!(RUBRIC.iter().map(|(_, _, w)| *w as u32).sum::<u32>(), 100);
    }

    #[test]
    fn total_all_full() {
        assert_eq!(review_with(|_| 100).total(), 100);
        assert_eq!(review_with(|_| 0).total(), 0);
    }

    #[test]
    fn total_weighted() {
        assert_eq!(review_with(|id| if id == "features" { 50 } else { 100 }).total(), 90);
    }

    #[test]
    fn total_rounds_half_up() {
        assert_eq!(review_with(|id| if id == "integrations" { 10 } else { 0 }).total(), 1);
    }

    #[test]
    fn validate_rejects_missing_and_range() {
        assert_eq!(review_with(|_| 50).validate(), Ok(()));
        let mut r = review_with(|_| 50);
        r.criteria.pop();
        assert_eq!(r.validate(), Err(ReviewError::MissingCriterion("integrations".into())));
        let r = review_with(|id| if id == "goal" { 101 } else { 50 });
        assert_eq!(r.validate(), Err(ReviewError::ScoreOutOfRange("goal".into(), 101)));
    }

    #[test]
    fn validate_rejects_duplicate_unknown_and_no_features() {
        let mut r = review_with(|_| 50);
        r.criteria.push(CriterionScore { id: "goal".into(), score: 1, reason: String::new() });
        assert_eq!(r.validate(), Err(ReviewError::DuplicateCriterion("goal".into())));
        let mut r = review_with(|_| 50);
        r.criteria[0].id = "vibes".into();
        assert_eq!(r.validate(), Err(ReviewError::UnknownCriterion("vibes".into())));
        let mut r = review_with(|_| 50);
        r.features.clear();
        assert_eq!(r.validate(), Err(ReviewError::NoFeatures));
    }

    #[test]
    fn schema_lists_all_ids() {
        let s = plan_review_schema().to_string();
        for (id, _, _) in RUBRIC {
            assert!(s.contains(id), "{id}");
        }
        assert_eq!(plan_review_schema()["additionalProperties"], serde_json::json!(false));
    }

    #[test]
    fn json_round_trip_matches_schema_field_names() {
        let r = review_with(|_| 70);
        let v = serde_json::to_value(&r).unwrap();
        for key in ["summary", "criteria", "questions", "features"] {
            assert!(v.get(key).is_some(), "{key}");
        }
        assert_eq!(serde_json::from_value::<PlanReview>(v).unwrap(), r);
    }

    fn q(criterion: &str, gain: u8, options: usize) -> Question {
        Question {
            id: "r1-q9".into(),
            text: "Which bank?".into(),
            criterion: criterion.into(),
            gain,
            options: (0..options).map(|i| format!("Option {i}")).collect(),
            web: false,
        }
    }

    fn with_question(q: Question) -> PlanReview {
        let mut r = review_with(|_| 80);
        r.questions.push(q);
        r
    }

    #[test]
    fn v1_review_loads_as_questions() {
        let r: PlanReview =
            serde_json::from_str(r#"{"summary":"s","criteria":[],"missing_questions":["Who pays?"],"features":[]}"#)
                .unwrap();
        assert_eq!(r.questions[0].text, "Who pays?");
        assert_eq!(r.questions[0].id, "r1-q1");
        assert!(!r.questions[0].web);
        assert!(r.questions[0].options.is_empty());
    }

    #[test]
    fn validate_rejects_bad_questions() {
        assert!(with_question(q("goal", 5, 2)).validate().is_ok());
        assert!(matches!(with_question(q("nope", 5, 2)).validate(), Err(ReviewError::UnknownCriterion(_))));
        assert!(matches!(with_question(q("goal", 21, 2)).validate(), Err(ReviewError::BadGain(_, 21))));
        assert!(matches!(with_question(q("goal", 5, 5)).validate(), Err(ReviewError::TooManyOptions(_))));
        let mut odd = with_question(q("goal", 5, 2));
        odd.questions[1].id = "../x".into();
        assert!(matches!(odd.validate(), Err(ReviewError::BadQuestionId(_))));
        let mut twice = with_question(q("goal", 5, 2));
        twice.questions.push(q("users", 1, 0));
        assert!(matches!(twice.validate(), Err(ReviewError::DuplicateQuestion(_))));
    }

    /// A long value goes to git and can freeze a view. The message names the field for the critic.
    #[test]
    fn validate_rejects_long_text() {
        let long = |n: usize| "x".repeat(n);
        let with = |set: &dyn Fn(&mut PlanReview, usize), n: usize| {
            let mut r = with_question(q("goal", 5, 2));
            set(&mut r, n);
            r.validate()
        };
        type Set = Box<dyn Fn(&mut PlanReview, usize)>;
        let fields: [(&str, usize, Set); 6] = [
            ("the summary", 4000, Box::new(move |r, n| r.summary = long(n))),
            ("the reason of `goal`", 1000, Box::new(move |r, n| r.criteria[0].reason = long(n))),
            ("the text of question `r1-q9`", 500, Box::new(move |r, n| r.questions[1].text = long(n))),
            ("an option of question `r1-q9`", 120, Box::new(move |r, n| r.questions[1].options[0] = long(n))),
            ("the name of feature 1", 120, Box::new(move |r, n| r.features[0].name = long(n))),
            ("the summary of feature 1", 1000, Box::new(move |r, n| r.features[0].summary = long(n))),
        ];
        for (field, max, set) in &fields {
            assert_eq!(with(set, *max), Ok(()), "{field}");
            let message = with(set, max + 1).unwrap_err().to_string();
            assert_eq!(message, format!("{field} is longer than {max} characters"));
        }
    }

    #[test]
    fn at_most_60_features() {
        let with = |n: usize| {
            let mut r = review_with(|_| 80);
            r.features = (0..n).map(|i| FeatureBrief { name: format!("Feature {i}"), summary: "s".into() }).collect();
            r
        };
        assert_eq!(with(60).validate_new(), Ok(()));
        let refused = with(61).validate_new().unwrap_err();
        assert_eq!(refused.to_string(), "more than 60 features; group small items");
        assert_eq!(plan_review_schema()["properties"]["features"]["maxItems"], 60);
        assert_eq!(with(61).validate(), Ok(()), "a stored review from before the cap still loads");
    }

    #[test]
    fn schema_limits_questions() {
        let s = plan_review_schema();
        let item = &s["properties"]["questions"]["items"]["properties"];
        assert_eq!(item["gain"]["maximum"], 20);
        assert_eq!(item["options"]["maxItems"], 4);
        assert_eq!(item["criterion"]["enum"].as_array().unwrap().len(), RUBRIC.len());
    }

    #[test]
    fn markdown_has_total_and_questions() {
        let md = review_with(|_| 80).to_markdown();
        assert!(md.contains("80/100"));
        assert!(md.contains("Who signs off releases?"));
        assert!(with_question(q("goal", 5, 2)).to_markdown().contains("Which bank? (about +5)"));
        assert!(md.contains("Goal and success measure"));
    }

    #[test]
    fn gate_needs_score_and_research() {
        let r = review_with(|_| 85);
        assert!(!discuss_gate(Some(&r), 1, 80).passed);
        let g = discuss_gate(Some(&r), 2, 80);
        assert!(g.passed);
        assert_eq!(g.checks[0].label, "Plan score ≥ 80");
        assert_eq!(g.checks[2].label, "Research done for every feature");
        assert!(!discuss_gate(Some(&review_with(|_| 70)), 2, 80).passed);
        let none = discuss_gate(None, 0, 80);
        assert_eq!(none.checks.len(), 3);
        assert!(!none.passed && none.checks.iter().filter(|c| !c.ok).count() == 2);
    }

    #[test]
    fn research_files_never_collide() {
        let pairs = [("C++ SDK", "C# SDK"), ("लॉगिन", "बिलिंग"), ("Login", "login!")];
        for (a, b) in pairs {
            assert_ne!(research_file(a), research_file(b), "{a} / {b}");
        }
        let f = research_file("Login");
        assert!(f.starts_with("research/login-") && f.ends_with(".md"), "{f}");
        assert_eq!(f, research_file("Login"));
        assert!(research_file("लॉगिन").starts_with("research/feature-"));
    }
}
