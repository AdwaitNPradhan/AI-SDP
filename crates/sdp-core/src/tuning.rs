//! Run settings for an agent and a stage, and the rules that resolve them for a run.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

pub const MAX_INSTRUCTIONS_CHARS: usize = 4000;
pub const MIN_RUN_USD: f64 = 0.10;
pub const MAX_RUN_USD: f64 = 50.0;
pub const MIN_RUN_MINUTES: u32 = 5;
pub const MAX_RUN_MINUTES: u32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort {
    Low,
    Medium,
    High,
    Xhigh,
    Max,
}

impl Effort {
    pub const ALL: [Effort; 5] = [Effort::Low, Effort::Medium, Effort::High, Effort::Xhigh, Effort::Max];

    pub fn as_flag(self) -> &'static str {
        match self {
            Effort::Low => "low",
            Effort::Medium => "medium",
            Effort::High => "high",
            Effort::Xhigh => "xhigh",
            Effort::Max => "max",
        }
    }
}

/// Run settings of 1 scope. An empty field means "not set here".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instructions: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub tools_off: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_minutes: Option<u32>,
}

impl Tuning {
    pub fn is_empty(&self) -> bool {
        *self == Tuning::default()
    }

    /// The tuning without the fields that fail a check, and 1 text for each dropped field.
    pub fn cleaned(&self) -> (Tuning, Vec<String>) {
        let mut clean = self.clone();
        let mut problems = Vec::new();
        if let Some(name) = clean.model.take_if(|name| !valid_model_name(name)) {
            problems.push(format!("Model name `{name}` is not valid."));
        }
        match self.text() {
            None => clean.instructions = None,
            Some(text) if text.chars().count() > MAX_INSTRUCTIONS_CHARS => {
                clean.instructions = None;
                problems.push("Extra instructions are longer than 4,000 characters.".to_string());
            }
            Some(_) => {}
        }
        clean.tools_off.retain(|name| {
            let ok = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if !ok {
                problems.push(format!("Tool name `{name}` is not valid."));
            }
            ok
        });
        if clean.max_usd.take_if(|usd| !(MIN_RUN_USD..=MAX_RUN_USD).contains(usd)).is_some() {
            problems.push("Dollar limit must be from $0.10 to $50.".to_string());
        }
        if clean.max_minutes.take_if(|minutes| !(MIN_RUN_MINUTES..=MAX_RUN_MINUTES).contains(minutes)).is_some() {
            problems.push("Time limit must be from 5 to 120 minutes.".to_string());
        }
        (clean, problems)
    }

    /// The extra instructions without the space around them. `None` when no text is left.
    fn text(&self) -> Option<&str> {
        self.instructions.as_deref().map(str::trim).filter(|text| !text.is_empty())
    }
}

/// Letters, digits and `. _ : [ ] -`; 1 to 80 characters; does not start with `-`.
pub fn valid_model_name(name: &str) -> bool {
    // Only ASCII passes, so the byte count is the character count.
    (1..=80).contains(&name.len())
        && !name.starts_with('-')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || "._:[]-".contains(c))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    Stage,
    Agent,
    AgentInStage,
}

impl Scope {
    pub fn label(self) -> &'static str {
        match self {
            Scope::Stage => "stage",
            Scope::Agent => "agent",
            Scope::AgentInStage => "agent in stage",
        }
    }
}

pub struct TuningInput<'a> {
    /// From `project.toml`.
    pub agent_in_stage: Option<&'a Tuning>,
    /// From `studio.toml`, `[agents.tuning.<id>]`.
    pub agent: Option<&'a Tuning>,
    /// From `studio.toml`, `[stages.<dir>.tuning]`.
    pub stage: Option<&'a Tuning>,
    /// A Score run or a FeatureList run.
    pub gate_run: bool,
    /// The tool list of the run's policy.
    pub policy_tools: &'a [&'a str],
    /// Tools that no scope can turn off.
    pub required_tools: &'a [&'a str],
    pub settings_max_usd: Option<f64>,
    pub settings_max_minutes: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTuning {
    /// `None`: no scope sets a model.
    pub model: Option<(String, Scope)>,
    pub effort: Option<(Effort, Scope)>,
    /// `""` when no scope has instructions.
    pub instructions: String,
    /// In the order of `policy_tools`.
    pub tools: Vec<String>,
    pub max_usd: Option<f64>,
    pub max_minutes: u32,
    /// Scopes that changed this run, sorted, no scope twice.
    pub tuned: Vec<Scope>,
}

/// The settings of 1 run. The most exact scope wins for the model and the effort; tools and limits only shrink.
pub fn resolve(input: &TuningInput) -> ResolvedTuning {
    // A shared tuning for chat work must not change a score.
    let (agent, stage) = if input.gate_run { (None, None) } else { (input.agent, input.stage) };
    // In the order of `Scope`: the most exact scope is last, and `tuned` comes out sorted.
    let scopes: Vec<(Scope, &Tuning)> =
        [(Scope::Stage, stage), (Scope::Agent, agent), (Scope::AgentInStage, input.agent_in_stage)]
            .into_iter()
            .filter_map(|(scope, tuning)| Some((scope, tuning?)))
            .collect();

    let model = scopes.iter().rev().find_map(|(scope, t)| Some((t.model.clone()?, *scope)));
    let effort = scopes.iter().rev().find_map(|(scope, t)| Some((t.effort?, *scope)));
    let instructions = scopes.iter().filter_map(|(_, t)| t.text()).collect::<Vec<_>>().join("\n\n");

    let removes = |t: &Tuning, tool: &str| t.tools_off.contains(tool) && !input.required_tools.contains(&tool);
    let tools = input
        .policy_tools
        .iter()
        .copied()
        .filter(|tool| !scopes.iter().any(|(_, t)| removes(t, tool)))
        .map(str::to_string)
        .collect();

    let usd_ok = |usd: &f64| usd.is_finite() && *usd > 0.0;
    let settings_usd = input.settings_max_usd.filter(usd_ok);
    let max_usd = scopes.iter().filter_map(|(_, t)| t.max_usd).filter(usd_ok).chain(settings_usd).reduce(f64::min);
    let max_minutes = scopes.iter().filter_map(|(_, t)| t.max_minutes).fold(input.settings_max_minutes, u32::min);

    let tuned = scopes
        .iter()
        .filter(|(scope, t)| {
            model.as_ref().is_some_and(|(_, winner)| winner == scope)
                || effort.is_some_and(|(_, winner)| winner == *scope)
                || t.text().is_some()
                || input.policy_tools.iter().any(|tool| removes(t, tool))
                || t.max_usd.is_some_and(|usd| max_usd == Some(usd) && settings_usd.is_none_or(|limit| usd < limit))
                || t.max_minutes.is_some_and(|minutes| minutes == max_minutes && minutes < input.settings_max_minutes)
        })
        .map(|(scope, _)| *scope)
        .collect();

    ResolvedTuning { model, effort, instructions, tools, max_usd, max_minutes, tuned }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Tuning {
        Tuning::default()
    }
    const READ: &[&str] = &["Read"];
    const WEB: &[&str] = &["WebSearch", "WebFetch"];
    fn input<'a>(ais: Option<&'a Tuning>, agent: Option<&'a Tuning>, stage: Option<&'a Tuning>) -> TuningInput<'a> {
        TuningInput {
            agent_in_stage: ais,
            agent,
            stage,
            gate_run: false,
            policy_tools: WEB,
            required_tools: &["WebSearch"],
            settings_max_usd: None,
            settings_max_minutes: 30,
        }
    }

    #[test]
    fn nothing_set_gives_the_policy_and_the_settings_limits() {
        let r = resolve(&input(None, None, None));
        assert_eq!((r.model, r.effort, r.instructions.as_str()), (None, None, ""));
        assert_eq!(r.tools, ["WebSearch", "WebFetch"]);
        assert_eq!((r.max_usd, r.max_minutes), (None, 30));
        assert!(r.tuned.is_empty());
    }

    #[test]
    fn model_and_effort_take_the_most_exact_scope() {
        let stage = Tuning { model: Some("balanced".into()), effort: Some(Effort::Low), ..t() };
        let agent = Tuning { model: Some("deep".into()), ..t() };
        let ais = Tuning { effort: Some(Effort::High), ..t() };
        let r = resolve(&input(Some(&ais), Some(&agent), Some(&stage)));
        assert_eq!(r.model, Some(("deep".to_string(), Scope::Agent)));
        assert_eq!(r.effort, Some((Effort::High, Scope::AgentInStage)));
        assert_eq!(r.tuned, [Scope::Agent, Scope::AgentInStage]);
        let r = resolve(&input(None, None, Some(&stage)));
        assert_eq!(r.model, Some(("balanced".to_string(), Scope::Stage)));
        assert_eq!(r.effort, Some((Effort::Low, Scope::Stage)));
    }

    #[test]
    fn instructions_of_all_scopes_join_in_order() {
        let stage = Tuning { instructions: Some(" Stage text. ".into()), ..t() };
        let agent = Tuning { instructions: Some("Agent text.".into()), ..t() };
        let ais = Tuning { instructions: Some("Exact text.".into()), ..t() };
        let r = resolve(&input(Some(&ais), Some(&agent), Some(&stage)));
        assert_eq!(r.instructions, "Stage text.\n\nAgent text.\n\nExact text.");
        assert_eq!(r.tuned, [Scope::Stage, Scope::Agent, Scope::AgentInStage]);
    }

    #[test]
    fn tools_only_shrink_for_every_policy() {
        let off = |names: &[&str]| Tuning { tools_off: names.iter().map(|s| s.to_string()).collect(), ..t() };
        // A needed tool stays, a tool outside the policy changes nothing.
        let a = off(&["WebFetch", "WebSearch", "Bash"]);
        let r = resolve(&input(None, Some(&a), None));
        assert_eq!(r.tools, ["WebSearch"]);
        assert_eq!(r.tuned, [Scope::Agent]);
        // Every policy list, also one that this code has never seen.
        let policies: [&[&str]; 4] = [READ, WEB, &["Read", "Edit", "Write", "Glob", "Grep", "Bash"], &[]];
        for policy in policies {
            for mask in 0..(1u32 << policy.len()) {
                let names: Vec<&str> =
                    policy.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, n)| *n).collect();
                let s = off(&names);
                let extra = off(&["Bash", "Agent", "NotInAnyPolicy"]);
                let mut i = input(Some(&extra), None, Some(&s));
                i.policy_tools = policy;
                i.required_tools = &policy[..policy.len().min(1)];
                let r = resolve(&i);
                assert!(r.tools.iter().all(|x| policy.contains(&x.as_str())), "{policy:?} {names:?} -> {:?}", r.tools);
                assert!(i.required_tools.iter().all(|x| r.tools.iter().any(|y| y == x)));
            }
        }
    }

    #[test]
    fn the_lowest_limit_wins() {
        let stage = Tuning { max_usd: Some(5.0), max_minutes: Some(60), ..t() };
        let agent = Tuning { max_usd: Some(2.0), max_minutes: Some(20), ..t() };
        let mut i = input(None, Some(&agent), Some(&stage));
        i.settings_max_usd = Some(3.0);
        let r = resolve(&i);
        assert_eq!((r.max_usd, r.max_minutes), (Some(2.0), 20));
        assert_eq!(r.tuned, [Scope::Agent]);
        // A scope cannot raise a Settings limit.
        let high = Tuning { max_usd: Some(40.0), max_minutes: Some(120), ..t() };
        let mut i = input(Some(&high), None, None);
        i.settings_max_usd = Some(1.0);
        let r = resolve(&i);
        assert_eq!((r.max_usd, r.max_minutes), (Some(1.0), 30));
        assert!(r.tuned.is_empty());
        // A broken number is ignored.
        let bad = Tuning { max_usd: Some(f64::NAN), ..t() };
        assert_eq!(resolve(&input(Some(&bad), None, None)).max_usd, None);
    }

    #[test]
    fn edges_of_the_limits() {
        // A scope dollar limit of 0 or below is ignored.
        for usd in [0.0, -1.0] {
            let scope = Tuning { max_usd: Some(usd), ..t() };
            assert_eq!(resolve(&input(Some(&scope), None, None)).max_usd, None, "scope {usd}");
        }
        // A Settings dollar limit that is not finite or not above 0 is ignored.
        for usd in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            let mut i = input(None, None, None);
            i.settings_max_usd = Some(usd);
            assert_eq!(resolve(&i).max_usd, None, "settings {usd}");
        }
        let tuned = |scope: Tuning, settings_usd: Option<f64>| {
            let mut i = input(Some(&scope), None, None);
            i.settings_max_usd = settings_usd;
            resolve(&i).tuned
        };
        // A scope limit equal to the Settings limit does not count.
        assert_eq!(tuned(Tuning { max_usd: Some(3.0), ..t() }, Some(3.0)), []);
        assert_eq!(tuned(Tuning { max_minutes: Some(30), ..t() }, None), []);
        // A scope limit with no Settings limit counts.
        assert_eq!(tuned(Tuning { max_usd: Some(3.0), ..t() }, None), [Scope::AgentInStage]);
        // A tool that is required and "turned off" does not count.
        assert_eq!(tuned(Tuning { tools_off: ["WebSearch".to_string()].into(), ..t() }, None), []);
    }

    #[test]
    fn a_gate_run_reads_only_the_agent_in_stage_scope() {
        let stage = Tuning {
            model: Some("fast".into()),
            instructions: Some("Stage.".into()),
            max_usd: Some(0.5),
            max_minutes: Some(10),
            ..t()
        };
        let agent = Tuning { effort: Some(Effort::Max), tools_off: ["WebFetch".to_string()].into(), ..t() };
        let mut i = input(None, Some(&agent), Some(&stage));
        i.gate_run = true;
        i.settings_max_usd = Some(4.0);
        let r = resolve(&i);
        assert_eq!((r.model.clone(), r.effort, r.instructions.as_str()), (None, None, ""));
        assert_eq!(r.tools, ["WebSearch", "WebFetch"]);
        assert_eq!((r.max_usd, r.max_minutes), (Some(4.0), 30)); // only the Settings limits
        assert!(r.tuned.is_empty());
        let ais = Tuning {
            model: Some("deep".into()),
            instructions: Some("Be strict.".into()),
            tools_off: ["WebFetch".to_string()].into(),
            max_minutes: Some(12),
            ..t()
        };
        i.agent_in_stage = Some(&ais);
        let r = resolve(&i);
        assert_eq!(r.model, Some(("deep".to_string(), Scope::AgentInStage)));
        assert_eq!((r.instructions.as_str(), r.max_minutes), ("Be strict.", 12));
        assert_eq!(r.tools, ["WebSearch"]);
        assert_eq!(r.tuned, [Scope::AgentInStage]);
    }

    #[test]
    fn model_names() {
        for ok in ["auto", "deep", "sonnet", "claude-opus-4-1", "model.v2:latest", "name[1m]", "a_b"] {
            assert!(valid_model_name(ok), "{ok}");
        }
        let long = "x".repeat(81);
        for bad in ["", "-x", "--model", "a b", "x;y", "a/b", "é", long.as_str()] {
            assert!(!valid_model_name(bad), "{bad}");
        }
        assert!(valid_model_name(&"x".repeat(80)));
    }

    #[test]
    fn cleaned_drops_bad_fields() {
        let raw = Tuning {
            model: Some("--dangerous".into()),
            effort: Some(Effort::High),
            instructions: Some("x".repeat(4001)),
            tools_off: ["WebFetch".to_string(), "Bad Tool".to_string(), String::new()].into(),
            max_usd: Some(60.0),
            max_minutes: Some(3),
        };
        let (clean, problems) = raw.cleaned();
        assert_eq!(clean, Tuning { effort: Some(Effort::High), tools_off: ["WebFetch".to_string()].into(), ..t() });
        assert_eq!(
            problems,
            [
                "Model name `--dangerous` is not valid.",
                "Extra instructions are longer than 4,000 characters.",
                "Tool name `` is not valid.",
                "Tool name `Bad Tool` is not valid.",
                "Dollar limit must be from $0.10 to $50.",
                "Time limit must be from 5 to 120 minutes.",
            ]
        );
        let (clean, problems) =
            Tuning { instructions: Some("  \n".into()), max_usd: Some(0.10), max_minutes: Some(120), ..t() }.cleaned();
        assert_eq!((clean.instructions, clean.max_usd, clean.max_minutes), (None, Some(0.10), Some(120)));
        assert!(problems.is_empty());
        let exactly = Tuning { instructions: Some("y".repeat(4000)), ..t() };
        assert!(exactly.cleaned().1.is_empty());
        // The count is of the trimmed text, the text that a run sends.
        let spaced = Tuning { instructions: Some(format!("{}{}", "y".repeat(3990), " ".repeat(20))), ..t() };
        assert_eq!(spaced.cleaned(), (spaced.clone(), Vec::new()));
    }

    #[test]
    fn toml_round_trip_and_empty_tuning_writes_nothing() {
        assert!(t().is_empty());
        assert_eq!(toml::to_string(&t()).unwrap(), "");
        let full = Tuning {
            model: Some("deep".into()),
            effort: Some(Effort::Xhigh),
            instructions: Some("Name the file.".into()),
            tools_off: ["WebFetch".to_string()].into(),
            max_usd: Some(2.0),
            max_minutes: Some(20),
        };
        let text = toml::to_string(&full).unwrap();
        assert!(text.contains("effort = \"xhigh\""), "{text}");
        assert_eq!(toml::from_str::<Tuning>(&text).unwrap(), full);
        assert_eq!(Effort::ALL.map(Effort::as_flag), ["low", "medium", "high", "xhigh", "max"]);
        assert_eq!(
            [Scope::Stage, Scope::Agent, Scope::AgentInStage].map(Scope::label),
            ["stage", "agent", "agent in stage"]
        );
    }
}
