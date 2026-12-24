use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::StageKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Track {
    Fixed,
    Retainer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackendKind {
    Claude,
    Codex,
    Gemini,
    OpenCode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentRef {
    /// File stem in the agent library, e.g. `specialized-master-plan-architect`.
    pub agent: String,
    pub backend: BackendKind,
    pub model: Option<String>,
}

/// Contents of `projects/<slug>/project.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectConfig {
    pub slug: String,
    pub name: String,
    pub client: String,
    pub track: Track,
    pub score_bar: u8,
    /// Home and the sidebar do not show an archived project.
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub stack_brief: String,
    /// Stage dir name -> agents; the first agent of each list is the stage lead.
    pub agents: BTreeMap<String, Vec<AgentRef>>,
    #[serde(default)]
    pub check_commands: Vec<String>,
    pub client_repo: Option<PathBuf>,
    pub base_branch: String,
}

/// Default agents per stage (spec §9.3).
const DEFAULT_AGENTS: [(StageKind, &[&str]); 6] = [
    (
        StageKind::Discuss,
        &["specialized-master-plan-architect", "product-trend-researcher", "research-synthesist", "product-manager"],
    ),
    (
        StageKind::FeatureLock,
        &["project-manager-senior", "product-sprint-prioritizer", "engineering-software-architect"],
    ),
    (StageKind::Prototype, &["engineering-rapid-prototyper", "design-ux-architect"]),
    (
        StageKind::PrototypeLock,
        &["design-ui-finish-gate-reviewer", "testing-evidence-collector", "engineering-code-reviewer"],
    ),
    (
        StageKind::Build,
        &[
            "agents-orchestrator",
            "engineering-senior-developer",
            "engineering-code-reviewer",
            "testing-test-automation-engineer",
        ],
    ),
    (StageKind::Ship, &["engineering-devops-automator", "testing-reality-checker", "security-senior-secops"]),
];

/// The agents of a stage for a new project when studio.toml names none. The first is the lead.
pub fn default_agents(stage: StageKind) -> &'static [&'static str] {
    DEFAULT_AGENTS.iter().find(|(s, _)| *s == stage).expect("every stage is listed").1
}

impl ProjectConfig {
    pub fn new(name: &str, client: &str, track: Track) -> ProjectConfig {
        let agents = DEFAULT_AGENTS
            .iter()
            .map(|(stage, ids)| {
                let refs = ids
                    .iter()
                    .map(|id| AgentRef { agent: (*id).to_string(), backend: BackendKind::Claude, model: None })
                    .collect();
                (stage.dir_name().to_string(), refs)
            })
            .collect();
        ProjectConfig {
            slug: slugify(name),
            name: name.to_string(),
            client: client.to_string(),
            track,
            score_bar: 80,
            archived: false,
            stack_brief: String::new(),
            agents,
            check_commands: Vec::new(),
            client_repo: None,
            base_branch: "main".to_string(),
        }
    }
}

/// Lowercase ASCII letters and digits joined by single dashes; every other character separates.
pub fn slugify(s: &str) -> String {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .map(|part| part.to_ascii_lowercase())
        .collect::<Vec<_>>()
        .join("-")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_cases() {
        assert_eq!(slugify("Acme CRM"), "acme-crm");
        assert_eq!(slugify("  Beta -- Shop!! "), "beta-shop");
        assert_eq!(slugify("Ünïcode 2"), "n-code-2");
    }

    #[test]
    fn project_defaults() {
        let p = ProjectConfig::new("Acme CRM", "Acme", Track::Fixed);
        assert_eq!(p.slug, "acme-crm");
        assert_eq!(p.score_bar, 80);
        assert_eq!(p.base_branch, "main");
        assert_eq!(p.agents["01-discuss"][0].agent, "specialized-master-plan-architect");
        assert_eq!(p.agents["01-discuss"].len(), 4);
        assert_eq!(p.agents.len(), 6);
        assert!(p.agents.values().flatten().all(|a| a.backend == BackendKind::Claude));
    }

    #[test]
    fn toml_round_trip() {
        let p = ProjectConfig::new("Acme CRM", "Acme", Track::Retainer);
        let s = toml::to_string(&p).unwrap();
        assert!(s.contains("track = \"retainer\""));
        assert_eq!(toml::from_str::<ProjectConfig>(&s).unwrap(), p);
    }
}
