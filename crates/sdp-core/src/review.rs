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

/// The Plan Critic's structured reply (`artifacts/plan-review.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanReview {
    pub summary: String,
    pub criteria: Vec<CriterionScore>,
    pub missing_questions: Vec<String>,
    pub features: Vec<FeatureBrief>,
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
}

impl PlanReview {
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
        md.push_str("\n## Missing questions\n\n");
        for q in &self.missing_questions {
            let _ = writeln!(md, "- {q}");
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
        "required": ["summary", "criteria", "missing_questions", "features"],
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
            "missing_questions": { "type": "array", "items": { "type": "string" } },
            "features": {
                "type": "array",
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
            missing_questions: vec!["Who signs off releases?".into()],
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
        for key in ["summary", "criteria", "missing_questions", "features"] {
            assert!(v.get(key).is_some(), "{key}");
        }
        assert_eq!(serde_json::from_value::<PlanReview>(v).unwrap(), r);
    }

    #[test]
    fn markdown_has_total_and_questions() {
        let md = review_with(|_| 80).to_markdown();
        assert!(md.contains("80/100"));
        assert!(md.contains("Who signs off releases?"));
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
