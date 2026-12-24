# App Shell, Part 1: Rules, Data, Icon and Bundle. Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build every part of the app shell that does not need milestone 2: the rules and data models (tuning, studio config, agent catalog, notification rules, git remote, shell settings, setup checks, Agents page model, shortcuts), the macOS icon set and the `AI-SDP.app` bundle.

**Architecture:** Rules are pure functions in `sdp-core` with unit tests. Git remote calls live in a new module `sdp-agents::remote`. App-side models live in a new module `sdp-app::shell`. Part 2 of the plan wires them into the views after milestone 2 is on `main`.

**Tech Stack:** Rust 1.100.1 (edition 2024), serde, toml, chrono, tempfile (tests), objc2-app-kit 0.3 (Dock badge), bash with `rsvg-convert`, `iconutil`, `codesign`, `plutil`.

**Spec:** `docs/superpowers/specs/2026-12-24-app-shell-design.md` (read §9, §10.4 to §10.8, §10.11, §10.13).

## Global Constraints

- **New files only, plus the one-line edits that each task lists.** Never edit `crates/sdp-app/src/views/*`, `settings.rs`, `theme.rs`, `state.rs`, `crates/sdp-agents/src/engine/*`, `claude.rs`, `types.rs` or `git.rs` in this part. Milestone 2 rewrites them at the same time.
- No tool, assistant, model or vendor attribution in a commit message, a code comment or a file. No `Co-Authored-By`. Commit as the configured git user.
- Stage files by path (`git add <path>`). Never `git add -A` or `git add .`: other workers write in the same worktree.
- Tests use `tempfile` folders. No test reads or writes the real settings folder (`dirs::data_dir()`), the owner's studio folder, or a `.env` file. No test calls the real `claude` CLI or the network.
- Never pass `--dangerously-skip-permissions`, `--yolo` or `--bare` anywhere.
- `sdp-core` has no process spawning, no async runtime and no UI.
- Every text that a person can see is simple English: short sentences, digits for numbers, no contractions.
- Before each commit: `cargo fmt` and `cargo clippy -p <crate> --all-targets -- -D warnings` are clean. `rustfmt.toml` sets `max_width = 120`.
- Test commands: `cargo test -p sdp-core <filter>`, `cargo test -p sdp-agents <filter>`, `cargo test -p sdp-app <filter>`.
- Commit messages: `feat(core): …`, `feat(agents): …`, `feat(app): …`, `build: …`. One commit for each task.

## Review Focus

1. **The app starts from Finder or the Dock.** The PATH is then `/usr/bin:/bin:/usr/sbin:/sbin`, and the `claude` program is in a folder such as `~/.local/bin`. Expected: the app finds the program in a fixed list of folders, and never runs a shell file to do so. Tests: Task 13 (`the_path_wins_then_the_extra_folders_in_order`, `run_path_adds_only_folders_that_exist_once`).
2. **A file from git with hostile or broken content.** A `studio.toml` with 1 MB of instructions, an unknown key, or a tuning for a missing agent; an agent file that is a symbolic link to a private file, is larger than 64 KB, or has the id of a bundled agent. Expected: the app loads, drops the bad value, lists 1 problem, and never reads a file outside the studio. Tests: Task 1 (`cleaned_drops_bad_fields`), Task 2 (`unknown_keys_and_bad_values_do_not_fail`), Task 3 (`link_big_file_and_clash_are_skipped`).
3. **A remote URL that makes git run a program.** `ext::sh -c …`, a value that starts with `-`, or such a URL written into `.git/config` outside the app. Expected: refused, and no program runs. Tests: Task 5 (`refuses_unsafe_urls`, `git_refuses_a_transport_set_outside_the_app`).
4. **A tuning that tries to widen a run.** It names a tool that is not in the policy, turns off the needed tool, or sets a limit above the Settings limit; the policy is one that this code has never seen. Expected: the tools are a subset of the policy, the needed tool stays, the lowest limit wins. Test: Task 1 (`tools_only_shrink_for_every_policy`).
5. **An old or damaged settings file.** A `settings.toml` from milestone 1 without the new keys, or with `run_minutes = 0` and `new_project_score_bar = 250`. Expected: it loads with defaults and clamped values. Tests: Task 6.

## File Map

| File | New or changed | Holds |
|---|---|---|
| `crates/sdp-core/src/tuning.rs` | new | `Tuning`, `Effort`, `Scope`, `resolve` |
| `crates/sdp-core/src/studio_config.rs` | new | the `studio.toml` model |
| `crates/sdp-core/src/agent_catalog.rs` | new | agents from 2 folders, groups, the person's own agents |
| `crates/sdp-core/src/notify.rs` | new | note kinds, switches, mute, `decide`, the burst rule |
| `crates/sdp-core/src/agents.rs` | 1 word | `parse_agent` becomes `pub(crate)` |
| `crates/sdp-core/src/project.rs` | 1 function | `pub fn default_agents(stage)` |
| `crates/sdp-core/src/lib.rs` | 8 lines | module list |
| `crates/sdp-agents/src/remote.rs` | new | remote URL rules, set, test, remove, checked push |
| `crates/sdp-agents/src/lib.rs` | 2 lines | module list |
| `crates/sdp-app/src/shell/mod.rs` | new | module list of the app shell |
| `crates/sdp-app/src/shell/prefs.rs` | new | `ShellPrefs`: the new settings keys |
| `crates/sdp-app/src/shell/checks.rs` | new | setup checks |
| `crates/sdp-app/src/shell/dock_badge.rs` | new | the Dock badge |
| `crates/sdp-app/src/shell/agents_model.rs` | new | rows, filters and "used in" for the Agents page |
| `crates/sdp-app/src/shell/shortcuts.rs` | new | the one shortcuts table |
| `crates/sdp-app/src/shell/programs.rs` | new | finds a program when the PATH is short |
| `crates/sdp-app/src/main.rs` | 1 line | `mod shell;` |
| `crates/sdp-app/Cargo.toml` | 4 lines | macOS crates for the badge |
| `crates/sdp-app/assets/icon/*` | new | icon layers and `AppIcon.icns` |
| `scripts/make-icon.sh`, `scripts/bundle-macos.sh` | new | icon set and `.app` bundle |

Tasks 1 to 4 change `crates/sdp-core/src/lib.rs`, so they run one after the other. Task 5, Task 11 and Task 12 touch other files and can run at the same time as the core tasks. Tasks 6 to 10 start after Task 4 and Task 5. Task 13 follows Task 10.

---

### Task 1: Tuning rules (`sdp-core::tuning`)

**Files:**
- Create: `crates/sdp-core/src/tuning.rs`
- Modify: `crates/sdp-core/src/lib.rs` (add `pub mod tuning;` and `pub use tuning::*;` in alphabetical order)

**Interfaces:**
- Consumes: nothing.
- Produces:

```rust
pub const MAX_INSTRUCTIONS_CHARS: usize = 4000;
pub const MIN_RUN_USD: f64 = 0.10;
pub const MAX_RUN_USD: f64 = 50.0;
pub const MIN_RUN_MINUTES: u32 = 5;
pub const MAX_RUN_MINUTES: u32 = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Effort { Low, Medium, High, Xhigh, Max }
impl Effort {
    pub const ALL: [Effort; 5] = [Effort::Low, Effort::Medium, Effort::High, Effort::Xhigh, Effort::Max];
    pub fn as_flag(self) -> &'static str; // "low" | "medium" | "high" | "xhigh" | "max"
}

/// Run settings of 1 scope. An empty field means "not set here".
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Tuning {
    #[serde(default, skip_serializing_if = "Option::is_none")] pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub effort: Option<Effort>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub instructions: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")] pub tools_off: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub max_usd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub max_minutes: Option<u32>,
}
impl Tuning {
    pub fn is_empty(&self) -> bool;
    /// The tuning without the fields that fail a check, and 1 text for each dropped field.
    pub fn cleaned(&self) -> (Tuning, Vec<String>);
}

/// Letters, digits and `. _ : [ ] -`; 1 to 80 characters; does not start with `-`.
pub fn valid_model_name(name: &str) -> bool;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope { Stage, Agent, AgentInStage }
impl Scope { pub fn label(self) -> &'static str; } // "stage" | "agent" | "agent in stage"

pub struct TuningInput<'a> {
    pub agent_in_stage: Option<&'a Tuning>, // from project.toml
    pub agent: Option<&'a Tuning>,          // from studio.toml, [agents.tuning.<id>]
    pub stage: Option<&'a Tuning>,          // from studio.toml, [stages.<dir>.tuning]
    pub gate_run: bool,                     // a Score run or a FeatureList run
    pub policy_tools: &'a [&'a str],        // the tool list of the run's policy
    pub required_tools: &'a [&'a str],      // tools that no scope can turn off
    pub settings_max_usd: Option<f64>,
    pub settings_max_minutes: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTuning {
    pub model: Option<(String, Scope)>,   // None: no scope sets a model
    pub effort: Option<(Effort, Scope)>,
    pub instructions: String,             // "" when no scope has instructions
    pub tools: Vec<String>,               // in the order of policy_tools
    pub max_usd: Option<f64>,
    pub max_minutes: u32,
    pub tuned: Vec<Scope>,                // scopes that changed this run, sorted, no scope twice
}

pub fn resolve(input: &TuningInput) -> ResolvedTuning;
```

Rules for `resolve` (spec §10.6):
1. **A gate run reads only the `AgentInStage` scope.** For a gate run, treat `agent` and `stage` as `None` in every rule below. A shared tuning for chat work must not change a score. The Settings limits always apply.
2. Model and effort: the first scope that sets the field wins, in the order `AgentInStage`, `Agent`, `Stage`.
3. Instructions: every scope applies. Join the trimmed, non-empty texts with `"\n\n"` in the order `Stage`, `Agent`, `AgentInStage`.
4. Tools: `policy_tools` minus the union of `tools_off` of the scopes. A tool in `required_tools` always stays. A name that is not in `policy_tools` changes nothing.
5. `max_usd`: the lowest value of the scopes and `settings_max_usd`. Ignore a value that is not finite or is not above 0. `None` when no value is left.
6. `max_minutes`: the lowest value of `settings_max_minutes` and the scopes.
7. `tuned`: a scope is listed when it set the winning model or effort, added instructions, removed at least 1 tool from the result, or set a limit that is lower than the Settings limit and equal to the result.

Rules for `cleaned`. It drops a field and adds exactly this text:
- model fails `valid_model_name`: ``Model name `{name}` is not valid.``
- instructions longer than 4,000 characters (count `chars()`): `Extra instructions are longer than 4,000 characters.` Instructions that are empty after `trim()` are dropped with no text.
- a tool name that is empty or has a character outside `A-Z a-z 0-9 _`: ``Tool name `{name}` is not valid.`` (only that name is dropped)
- `max_usd` not finite or outside 0.10 to 50: `Dollar limit must be from $0.10 to $50.`
- `max_minutes` outside 5 to 120: `Time limit must be from 5 to 120 minutes.`

- [ ] **Step 1: Write the failing tests** in `crates/sdp-core/src/tuning.rs` (`#[cfg(test)] mod tests`)

```rust
fn t() -> Tuning { Tuning::default() }
const READ: &[&str] = &["Read"];
const WEB: &[&str] = &["WebSearch", "WebFetch"];
fn input<'a>(ais: Option<&'a Tuning>, agent: Option<&'a Tuning>, stage: Option<&'a Tuning>) -> TuningInput<'a> {
    TuningInput { agent_in_stage: ais, agent, stage, gate_run: false, policy_tools: WEB,
        required_tools: &["WebSearch"], settings_max_usd: None, settings_max_minutes: 30 }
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
            let names: Vec<&str> = policy.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, n)| *n).collect();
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
fn a_gate_run_reads_only_the_agent_in_stage_scope() {
    let stage = Tuning { model: Some("fast".into()), instructions: Some("Stage.".into()), max_usd: Some(0.5), max_minutes: Some(10), ..t() };
    let agent = Tuning { effort: Some(Effort::Max), tools_off: ["WebFetch".to_string()].into(), ..t() };
    let mut i = input(None, Some(&agent), Some(&stage));
    i.gate_run = true;
    i.settings_max_usd = Some(4.0);
    let r = resolve(&i);
    assert_eq!((r.model.clone(), r.effort, r.instructions.as_str()), (None, None, ""));
    assert_eq!(r.tools, ["WebSearch", "WebFetch"]);
    assert_eq!((r.max_usd, r.max_minutes), (Some(4.0), 30)); // only the Settings limits
    assert!(r.tuned.is_empty());
    let ais = Tuning { model: Some("deep".into()), instructions: Some("Be strict.".into()), tools_off: ["WebFetch".to_string()].into(), max_minutes: Some(12), ..t() };
    i.agent_in_stage = Some(&ais);
    let r = resolve(&i);
    assert_eq!(r.model, Some(("deep".to_string(), Scope::AgentInStage)));
    assert_eq!((r.instructions.as_str(), r.max_minutes), ("Be strict.", 12));
    assert_eq!(r.tools, ["WebSearch"]);
    assert_eq!(r.tuned, [Scope::AgentInStage]);
}

#[test]
fn model_names() {
    for ok in ["auto", "deep", "sonnet", "claude-opus-4-1", "model.v2:latest", "name[1m]", "a_b"] { assert!(valid_model_name(ok), "{ok}"); }
    let long = "x".repeat(81);
    for bad in ["", "-x", "--model", "a b", "x;y", "a/b", "é", long.as_str()] { assert!(!valid_model_name(bad), "{bad}"); }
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
    assert_eq!(problems, [
        "Model name `--dangerous` is not valid.",
        "Extra instructions are longer than 4,000 characters.",
        "Tool name `` is not valid.",
        "Tool name `Bad Tool` is not valid.",
        "Dollar limit must be from $0.10 to $50.",
        "Time limit must be from 5 to 120 minutes.",
    ]);
    let (clean, problems) = Tuning { instructions: Some("  \n".into()), max_usd: Some(0.10), max_minutes: Some(120), ..t() }.cleaned();
    assert_eq!((clean.instructions, clean.max_usd, clean.max_minutes), (None, Some(0.10), Some(120)));
    assert!(problems.is_empty());
    let exactly = Tuning { instructions: Some("y".repeat(4000)), ..t() };
    assert!(exactly.cleaned().1.is_empty());
}

#[test]
fn toml_round_trip_and_empty_tuning_writes_nothing() {
    assert!(t().is_empty());
    assert_eq!(toml::to_string(&t()).unwrap(), "");
    let full = Tuning { model: Some("deep".into()), effort: Some(Effort::Xhigh), instructions: Some("Name the file.".into()),
        tools_off: ["WebFetch".to_string()].into(), max_usd: Some(2.0), max_minutes: Some(20) };
    let text = toml::to_string(&full).unwrap();
    assert!(text.contains("effort = \"xhigh\""), "{text}");
    assert_eq!(toml::from_str::<Tuning>(&text).unwrap(), full);
    assert_eq!(Effort::ALL.map(Effort::as_flag), ["low", "medium", "high", "xhigh", "max"]);
    assert_eq!([Scope::Stage, Scope::Agent, Scope::AgentInStage].map(Scope::label), ["stage", "agent", "agent in stage"]);
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-core tuning`
Expected: the build fails, because `Tuning` and `resolve` do not exist.

- [ ] **Step 3: Implement the types and functions of the Interfaces block**, then add the 2 lines to `lib.rs`.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-core tuning && cargo clippy -p sdp-core --all-targets -- -D warnings && cargo fmt --check`
Expected: 9 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core/src/tuning.rs crates/sdp-core/src/lib.rs
git commit -m "feat(core): tuning model and the rules that resolve it for a run"
```

---

### Task 2: Studio config (`studio.toml`)

**Files:**
- Create: `crates/sdp-core/src/studio_config.rs`
- Modify: `crates/sdp-core/src/project.rs` (add 1 function after the `DEFAULT_AGENTS` constant), `crates/sdp-core/src/lib.rs` (2 lines)

**Interfaces:**
- Consumes: `Tuning`, `Tuning::cleaned` (Task 1); `StageKind::{ALL, dir_name, from_dir_name, label}`; `StoreError::{Io, Toml}`.
- Produces:

```rust
// project.rs
/// The agents of a stage for a new project when studio.toml names none. The first is the lead.
pub fn default_agents(stage: StageKind) -> &'static [&'static str];

// studio_config.rs
pub const STUDIO_FILE: &str = "studio.toml";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StudioConfig {
    #[serde(default, skip_serializing_if = "AgentsSection::is_empty")] pub agents: AgentsSection,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub stages: BTreeMap<String, StageDefaults>, // key: stage dir name
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AgentsSection {
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")] pub off: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub tuning: BTreeMap<String, Tuning>,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct StageDefaults {
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub agents: Vec<String>,
    #[serde(default, skip_serializing_if = "Tuning::is_empty")] pub tuning: Tuning,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigProblem { pub place: String, pub text: String }

impl StudioConfig {
    /// Reads `<studio_root>/studio.toml`. A missing file is the default config.
    pub fn load(studio_root: &Path) -> Result<StudioConfig, StoreError>;
    /// Writes the file. Removes the file when the config is the default.
    pub fn save(&self, studio_root: &Path) -> Result<(), StoreError>;
    /// The config with every bad value dropped, and 1 problem for each dropped value.
    pub fn cleaned(&self, agent_exists: &dyn Fn(&str) -> bool) -> (StudioConfig, Vec<ConfigProblem>);
    pub fn is_off(&self, agent_id: &str) -> bool;
    pub fn agent_tuning(&self, agent_id: &str) -> Option<&Tuning>;   // None when missing or empty
    pub fn stage_tuning(&self, stage: StageKind) -> Option<&Tuning>; // None when missing or empty
    /// Agents of a stage for a new project: the listed agents that exist, else `default_agents(stage)`.
    pub fn stage_agents(&self, stage: StageKind, agent_exists: &dyn Fn(&str) -> bool) -> Vec<String>;
}
```

Rules for `cleaned`:
- A stage key that `StageKind::from_dir_name` does not know is dropped: place `stages.{key}`, text `This stage does not exist.`
- Each tuning goes through `Tuning::cleaned`. Each text becomes a problem with the place `agents.tuning.{id}` or `stages.{dir}.tuning`. An agent tuning that is empty after the checks is removed.
- A tuning or an `off` entry for an agent that does not exist **stays** in the config (the file may be newer than the agent folder) and gives the problem: place `agents.tuning.{id}` or `agents.off`, text ``Agent `{id}` does not exist.``
- An agent in `stages.{dir}.agents` that does not exist stays and gives: place `stages.{dir}.agents`, text ``Agent `{id}` does not exist.``

- [ ] **Step 1: Write the failing tests** in `studio_config.rs`

```rust
const EXAMPLE: &str = r#"
[agents]
off = ["sales-outbound-strategist"]

[agents.tuning.engineering-code-reviewer]
model = "deep"
effort = "high"
instructions = "Name the file and the line for each finding."
tools_off = ["WebFetch"]
max_usd = 2.0
max_minutes = 20

[stages.01-discuss]
agents = ["specialized-master-plan-architect", "product-trend-researcher"]

[stages.01-discuss.tuning]
model = "balanced"
"#;
fn all_exist(_: &str) -> bool { true }

#[test]
fn example_of_the_spec_loads_and_round_trips() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(STUDIO_FILE), EXAMPLE).unwrap();
    let c = StudioConfig::load(d.path()).unwrap();
    assert!(c.is_off("sales-outbound-strategist") && !c.is_off("engineering-code-reviewer"));
    let t = c.agent_tuning("engineering-code-reviewer").unwrap();
    assert_eq!((t.model.as_deref(), t.effort, t.max_usd, t.max_minutes), (Some("deep"), Some(Effort::High), Some(2.0), Some(20)));
    assert_eq!(c.stage_tuning(StageKind::Discuss).unwrap().model.as_deref(), Some("balanced"));
    assert_eq!(c.stage_tuning(StageKind::Build), None);
    assert_eq!(c.stage_agents(StageKind::Discuss, &all_exist), ["specialized-master-plan-architect", "product-trend-researcher"]);
    c.save(d.path()).unwrap();
    assert_eq!(StudioConfig::load(d.path()).unwrap(), c);
    assert!(c.cleaned(&all_exist).1.is_empty());
}

#[test]
fn a_missing_file_is_the_default_and_the_default_writes_no_file() {
    let d = tempfile::tempdir().unwrap();
    let c = StudioConfig::load(d.path()).unwrap();
    assert_eq!(c, StudioConfig::default());
    assert!(!c.is_off("x"));
    assert_eq!(c.stage_agents(StageKind::Ship, &all_exist), default_agents(StageKind::Ship));
    std::fs::write(d.path().join(STUDIO_FILE), "[agents]\noff = [\"a\"]\n").unwrap();
    c.save(d.path()).unwrap();
    assert!(!d.path().join(STUDIO_FILE).exists());
}

#[test]
fn stage_agents_skip_missing_agents_and_fall_back() {
    let mut c = StudioConfig::default();
    c.stages.insert("01-discuss".into(), StageDefaults { agents: vec!["gone".into(), "product-manager".into()], ..Default::default() });
    let exists = |id: &str| id != "gone";
    assert_eq!(c.stage_agents(StageKind::Discuss, &exists), ["product-manager"]);
    c.stages.get_mut("01-discuss").unwrap().agents = vec!["gone".into()];
    assert_eq!(c.stage_agents(StageKind::Discuss, &exists), default_agents(StageKind::Discuss));
}

#[test]
fn unknown_keys_and_bad_values_do_not_fail() {
    let d = tempfile::tempdir().unwrap();
    let text = format!(
        "future_key = 1\n[agents]\noff = [\"gone\"]\n[agents.tuning.gone]\nmodel = \"deep\"\n\
         [agents.tuning.product-manager]\nmodel = \"-x\"\ninstructions = \"{}\"\n\
         [stages.99-nothing]\nagents = [\"product-manager\"]\n[stages.02-feature-lock]\nagents = [\"gone\"]\n\
         [stages.02-feature-lock.tuning]\nmax_minutes = 500\n",
        "y".repeat(1_000_000)
    );
    std::fs::write(d.path().join(STUDIO_FILE), text).unwrap();
    let raw = StudioConfig::load(d.path()).unwrap();
    let (clean, problems) = raw.cleaned(&|id| id != "gone");
    assert_eq!(clean.agent_tuning("product-manager"), None);
    assert!(!clean.stages.contains_key("99-nothing"));
    assert_eq!(clean.stage_tuning(StageKind::FeatureLock), None);
    let texts: Vec<(&str, &str)> = problems.iter().map(|p| (p.place.as_str(), p.text.as_str())).collect();
    assert_eq!(texts, [
        ("agents.off", "Agent `gone` does not exist."),
        ("agents.tuning.gone", "Agent `gone` does not exist."),
        ("agents.tuning.product-manager", "Model name `-x` is not valid."),
        ("agents.tuning.product-manager", "Extra instructions are longer than 4,000 characters."),
        ("stages.02-feature-lock.agents", "Agent `gone` does not exist."),
        ("stages.02-feature-lock.tuning", "Time limit must be from 5 to 120 minutes."),
        ("stages.99-nothing", "This stage does not exist."),
    ]);
}

#[test]
fn broken_toml_is_an_error_with_the_file_name() {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(STUDIO_FILE), "[agents\noff = 3").unwrap();
    let err = StudioConfig::load(d.path()).unwrap_err().to_string();
    assert!(err.contains("studio.toml"), "{err}");
}

#[test]
fn default_agents_match_a_new_project() {
    let p = ProjectConfig::new("X", "Y", Track::Fixed);
    for stage in StageKind::ALL {
        let ids: Vec<&str> = p.agents[stage.dir_name()].iter().map(|a| a.agent.as_str()).collect();
        assert_eq!(ids, default_agents(stage));
    }
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-core studio_config`
Expected: the build fails, because `StudioConfig` does not exist.

- [ ] **Step 3: Implement.** `default_agents` reads the existing `DEFAULT_AGENTS` constant. The problem list is sorted by place, then by the order in which the checks found the texts (a `BTreeMap` walk gives this order). A TOML parse error becomes `StoreError::Toml(format!("studio.toml: {e}"))`.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-core studio_config && cargo test -p sdp-core project && cargo clippy -p sdp-core --all-targets -- -D warnings && cargo fmt --check`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core/src/studio_config.rs crates/sdp-core/src/project.rs crates/sdp-core/src/lib.rs
git commit -m "feat(core): studio.toml for agent switches, tunings and stage defaults"
```

---

### Task 3: Agent catalog (`sdp-core::agent_catalog`)

**Files:**
- Create: `crates/sdp-core/src/agent_catalog.rs`
- Modify: `crates/sdp-core/src/agents.rs` (`fn parse_agent` becomes `pub(crate) fn parse_agent`), `crates/sdp-core/src/lib.rs` (2 lines)

**Interfaces:**
- Consumes: `AgentDef`, `AgentLibrary`, `parse_agent(id, text) -> Option<AgentDef>`, `slugify`, `StoreError`.
- Produces:

```rust
pub const MAX_AGENT_FILE_BYTES: u64 = 64 * 1024;
pub const MAX_AGENT_ID_CHARS: usize = 64;
pub const MAX_AGENT_DESCRIPTION_CHARS: usize = 200;
pub const OTHER_GROUP: &str = "other";

#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum AgentSource { Bundled, Studio }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct CatalogAgent { pub def: AgentDef, pub source: AgentSource, pub group: String }
#[derive(Debug, Clone, PartialEq, Eq)] pub struct CatalogProblem { pub file: String, pub text: String }

#[derive(Debug, Clone, Default)]
pub struct AgentCatalog { pub agents: Vec<CatalogAgent>, pub problems: Vec<CatalogProblem> } // agents sorted by id

impl AgentCatalog {
    /// `base_dir`: the bundled agents (or the folder that the person chose). `studio_agents_dir`: `<studio>/agents`, may be missing.
    pub fn load(base_dir: &Path, studio_agents_dir: &Path) -> Result<AgentCatalog, StoreError>;
    pub fn get(&self, id: &str) -> Option<&CatalogAgent>;
    pub fn contains(&self, id: &str) -> bool;
}

/// The part of the id before the first dash, when 2 or more ids share it. Else "other".
pub fn group_of(id: &str, all_ids: &[&str]) -> String;
/// "engineering" -> "Engineering", "other" -> "Other".
pub fn group_label(group: &str) -> String;
/// Lowercase letters, digits and single dashes; 1 to 64 characters; starts and ends with a letter or a digit.
pub fn valid_agent_id(id: &str) -> bool;

pub struct NewAgent<'a> { pub name: &'a str, pub description: &'a str, pub prompt: &'a str }

#[derive(Debug, thiserror::Error)]
pub enum AgentFileError {
    #[error("Give the agent a name.")] EmptyName,
    #[error("The name must have a letter or a digit.")] NoId,
    #[error("Use a shorter name. The name gives an id of more than 64 characters.")] IdTooLong,
    #[error("An agent with the id `{0}` already exists. Use another name.")] IdTaken(String),
    #[error("The description must be 1 line of at most 200 characters.")] BadDescription,
    #[error("The name and the description cannot contain \" or \\.")] BadCharacter,
    #[error("Write the prompt of the agent.")] EmptyPrompt,
    #[error("The file is larger than 64 KB.")] TooLarge,
    #[error("The file must start with front matter: a `---` line, `name:` and `description:` lines, and a `---` line.")] NoFrontMatter,
    #[error("The file name must be an id: lowercase letters, digits and dashes, and end in .md.")] BadFileName,
    #[error("Only your own agents can be changed.")] NotYours,
    #[error(transparent)] Io(#[from] std::io::Error),
}

/// Writes `<studio_agents_dir>/<id>.md`. Returns the id. `taken` says whether an id is already in the catalog.
pub fn write_agent(studio_agents_dir: &Path, agent: &NewAgent, taken: &dyn Fn(&str) -> bool) -> Result<String, AgentFileError>;
/// Replaces the text of an agent that the person owns. The id stays.
pub fn update_agent(studio_agents_dir: &Path, id: &str, agent: &NewAgent) -> Result<(), AgentFileError>;
/// Copies a `.md` file into the folder after the same checks. Returns the id.
pub fn import_agent(studio_agents_dir: &Path, file: &Path, taken: &dyn Fn(&str) -> bool) -> Result<String, AgentFileError>;
pub fn delete_agent(studio_agents_dir: &Path, id: &str) -> Result<(), AgentFileError>;
```

Rules:
- `load`: the base folder is read with `AgentLibrary`-like rules (every `*.md` with front matter). A missing studio folder is an empty layer. In the studio folder, each entry that ends in `.md` is checked in this order, and a failed check adds 1 problem with the file name and skips the file:
  1. `fs::symlink_metadata` says it is a symbolic link: `Skipped: the file is a link.`
  2. larger than 64 KB: `Skipped: the file is larger than 64 KB.`
  3. the file stem fails `valid_agent_id`: `Skipped: the file name is not a valid id.`
  4. the id exists in the base folder: `Same id as a bundled agent. Rename the file.`
  5. no front matter: `Skipped: the file has no front matter.`
- The base layer wins on an id clash (spec §9.18).
- The file that `write_agent` writes is exactly: `---\nname: "{name}"\ndescription: "{description}"\n---\n\n{prompt}\n` with `name`, `description` and `prompt` trimmed. The id is `slugify(name)`.
- `update_agent` and `delete_agent` refuse an id that fails `valid_agent_id` (`BadFileName`) and a file that does not exist in the studio folder (`NotYours`). This also stops a path such as `../x`.
- `write_agent` and `import_agent` return `IdTaken` when `taken(id)` is true or the file `<id>.md` already exists in the studio folder.
- The description is 1 line of 1 to 200 characters.
- `update_agent` replaces the `name:` line and the `description:` line in their places, keeps every other front-matter line, and replaces the body. It adds a missing `name:` or `description:` line at the end of the front matter. `import_agent` copies the bytes of the file and changes nothing in it. The app reads only `name`, `description` and the body of an agent file; other front-matter lines stay in the file.

- [ ] **Step 1: Write the failing tests** in `agent_catalog.rs`

```rust
fn agent_file(name: &str) -> String { format!("---\nname: {name}\ndescription: Does a thing. Use for tests.\n---\n\nBody of {name}.\n") }
fn dirs() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let (base, studio) = (d.path().join("base"), d.path().join("studio-agents"));
    std::fs::create_dir_all(&base).unwrap();
    for id in ["engineering-code-reviewer", "engineering-software-architect", "product-manager", "zk-steward"] {
        std::fs::write(base.join(format!("{id}.md")), agent_file(id)).unwrap();
    }
    (d, base, studio)
}

#[test]
fn two_layers_load_with_groups() {
    let (_d, base, studio) = dirs();
    // A missing studio folder is fine.
    let c = AgentCatalog::load(&base, &studio).unwrap();
    assert_eq!(c.agents.len(), 4);
    std::fs::create_dir_all(&studio).unwrap();
    std::fs::write(studio.join("my-critic.md"), agent_file("My Critic")).unwrap();
    std::fs::write(studio.join("notes.txt"), "not an agent").unwrap();
    let c = AgentCatalog::load(&base, &studio).unwrap();
    let ids: Vec<&str> = c.agents.iter().map(|a| a.def.id.as_str()).collect();
    assert_eq!(ids, ["engineering-code-reviewer", "engineering-software-architect", "my-critic", "product-manager", "zk-steward"]);
    assert_eq!(c.get("my-critic").unwrap().source, AgentSource::Studio);
    assert_eq!(c.get("my-critic").unwrap().def.name, "My Critic");
    assert_eq!(c.get("engineering-code-reviewer").unwrap().group, "engineering");
    assert_eq!(c.get("product-manager").unwrap().group, "other"); // only 1 agent starts with "product"
    assert_eq!(c.get("zk-steward").unwrap().group, "other");
    assert!(c.problems.is_empty() && c.contains("zk-steward") && !c.contains("nobody"));
    assert_eq!((group_label("engineering"), group_label("other")), ("Engineering".to_string(), "Other".to_string()));
}

#[cfg(unix)]
#[test]
fn link_big_file_and_clash_are_skipped() {
    let (d, base, studio) = dirs();
    std::fs::create_dir_all(&studio).unwrap();
    let secret = d.path().join("secret.md");
    std::fs::write(&secret, agent_file("Secret")).unwrap();
    std::os::unix::fs::symlink(&secret, studio.join("linked.md")).unwrap();
    std::fs::write(studio.join("big.md"), format!("{}{}", agent_file("Big"), "x".repeat(70_000))).unwrap();
    std::fs::write(studio.join("product-manager.md"), agent_file("Fake Manager")).unwrap();
    std::fs::write(studio.join("Bad Name.md"), agent_file("Bad")).unwrap();
    std::fs::write(studio.join("no-front.md"), "just text").unwrap();
    let c = AgentCatalog::load(&base, &studio).unwrap();
    assert_eq!(c.agents.len(), 4);
    assert_eq!(c.get("product-manager").unwrap().source, AgentSource::Bundled);
    assert_eq!(c.get("product-manager").unwrap().def.name, "product-manager");
    let p: Vec<(&str, &str)> = c.problems.iter().map(|p| (p.file.as_str(), p.text.as_str())).collect();
    assert_eq!(p, [
        ("Bad Name.md", "Skipped: the file name is not a valid id."),
        ("big.md", "Skipped: the file is larger than 64 KB."),
        ("linked.md", "Skipped: the file is a link."),
        ("no-front.md", "Skipped: the file has no front matter."),
        ("product-manager.md", "Same id as a bundled agent. Rename the file."),
    ]);
}

#[test]
fn ids() {
    for ok in ["a", "my-critic", "agent-2", "x1"] { assert!(valid_agent_id(ok), "{ok}"); }
    let long = "a".repeat(65);
    for bad in ["", "-a", "a-", "a--b", "My-Agent", "a_b", "a b", "../x", "a/b", "é", long.as_str()] { assert!(!valid_agent_id(bad), "{bad}"); }
    assert!(valid_agent_id(&"a".repeat(64)));
    let all = ["design-ui", "design-ux", "solo-agent", "plain"];
    assert_eq!(all.map(|id| group_of(id, &all)), ["design", "design", "other", "other"]);
}

#[test]
fn write_update_import_and_delete_an_own_agent() {
    let (d, base, studio) = dirs();
    let taken = |id: &str| id == "product-manager";
    let new = NewAgent { name: " My Critic: v2 ", description: "Finds weak points. Use for plan reviews.", prompt: "You are a critic.\n" };
    let id = write_agent(&studio, &new, &taken).unwrap();
    assert_eq!(id, "my-critic-v2");
    assert_eq!(std::fs::read_to_string(studio.join("my-critic-v2.md")).unwrap(),
        "---\nname: \"My Critic: v2\"\ndescription: \"Finds weak points. Use for plan reviews.\"\n---\n\nYou are a critic.\n");
    let c = AgentCatalog::load(&base, &studio).unwrap();
    let a = c.get("my-critic-v2").unwrap();
    assert_eq!((a.def.name.as_str(), a.def.description.as_str(), a.def.body.as_str()),
        ("My Critic: v2", "Finds weak points. Use for plan reviews.", "You are a critic.\n"));
    // Refusals.
    let bad = |n: &'static str, desc: &'static str, p: &'static str| write_agent(&studio, &NewAgent { name: n, description: desc, prompt: p }, &taken).unwrap_err();
    assert!(matches!(bad("  ", "d", "p"), AgentFileError::EmptyName));
    assert!(matches!(bad("!!!", "d", "p"), AgentFileError::NoId));
    assert!(matches!(bad("Product Manager", "d", "p"), AgentFileError::IdTaken(id) if id == "product-manager"));
    assert!(matches!(bad("My Critic v2", "d", "p"), AgentFileError::IdTaken(_))); // the file exists
    assert!(matches!(bad("A", "two\nlines", "p"), AgentFileError::BadDescription));
    assert!(matches!(bad("A", Box::leak("d".repeat(201).into_boxed_str()), "p"), AgentFileError::BadDescription));
    assert!(matches!(bad("Say \"hi\"", "d", "p"), AgentFileError::BadCharacter));
    assert!(matches!(bad("A", "d", " \n"), AgentFileError::EmptyPrompt));
    assert!(matches!(bad(Box::leak("a".repeat(65).into_boxed_str()), "d", "p"), AgentFileError::IdTooLong));
    // Update keeps the id.
    update_agent(&studio, "my-critic-v2", &NewAgent { name: "Critic", description: "New text.", prompt: "Changed." }).unwrap();
    assert!(std::fs::read_to_string(studio.join("my-critic-v2.md")).unwrap().contains("name: \"Critic\""));
    // Other front-matter lines stay.
    std::fs::write(studio.join("with-extras.md"), "---\nname: Old\ncolor: blue\ndescription: Old text.\ntools: Read, Grep\n---\n\nOld body.\n").unwrap();
    update_agent(&studio, "with-extras", &NewAgent { name: "New", description: "New text.", prompt: "New body." }).unwrap();
    assert_eq!(std::fs::read_to_string(studio.join("with-extras.md")).unwrap(),
        "---\nname: \"New\"\ncolor: blue\ndescription: \"New text.\"\ntools: Read, Grep\n---\n\nNew body.\n");
    assert!(matches!(update_agent(&studio, "product-manager", &new).unwrap_err(), AgentFileError::NotYours));
    assert!(matches!(update_agent(&studio, "../base/zk-steward", &new).unwrap_err(), AgentFileError::BadFileName));
    // Import.
    let src = d.path().join("imported-agent.md");
    std::fs::write(&src, agent_file("Imported")).unwrap();
    assert_eq!(import_agent(&studio, &src, &taken).unwrap(), "imported-agent");
    assert!(matches!(import_agent(&studio, &src, &taken).unwrap_err(), AgentFileError::IdTaken(_)));
    let plain = d.path().join("plain.md");
    std::fs::write(&plain, "no front matter").unwrap();
    assert!(matches!(import_agent(&studio, &plain, &taken).unwrap_err(), AgentFileError::NoFrontMatter));
    let upper = d.path().join("Upper.md");
    std::fs::write(&upper, agent_file("U")).unwrap();
    assert!(matches!(import_agent(&studio, &upper, &taken).unwrap_err(), AgentFileError::BadFileName));
    let big = d.path().join("big-one.md");
    std::fs::write(&big, format!("{}{}", agent_file("Big"), "x".repeat(70_000))).unwrap();
    assert!(matches!(import_agent(&studio, &big, &taken).unwrap_err(), AgentFileError::TooLarge));
    // Delete.
    delete_agent(&studio, "imported-agent").unwrap();
    assert!(!studio.join("imported-agent.md").exists());
    assert!(matches!(delete_agent(&studio, "imported-agent").unwrap_err(), AgentFileError::NotYours));
    assert!(matches!(delete_agent(&studio, "../base/zk-steward").unwrap_err(), AgentFileError::BadFileName));
    assert!(base.join("zk-steward.md").exists());
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-core agent_catalog`
Expected: the build fails, because `AgentCatalog` does not exist.

- [ ] **Step 3: Implement.** Problems are sorted by file name. `import_agent` reads the file size with `symlink_metadata` before it reads the text, and refuses a link with `BadFileName`.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-core agent && cargo clippy -p sdp-core --all-targets -- -D warnings && cargo fmt --check`
Expected: all pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core/src/agent_catalog.rs crates/sdp-core/src/agents.rs crates/sdp-core/src/lib.rs
git commit -m "feat(core): agent catalog with studio agents, groups and file checks"
```

---

### Task 4: Notification rules (`sdp-core::notify`)

**Files:**
- Create: `crates/sdp-core/src/notify.rs`
- Modify: `crates/sdp-core/src/lib.rs` (2 lines)

**Interfaces:**
- Consumes: `StageKind`, `chrono::{DateTime, Utc, Local}`.
- Produces:

```rust
/// The order is the importance for the burst rule: the first is the most important.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind { RunFailed, GatePassed, WaitsOnYou, RunsDone, PushFailed, Limit, Badge }
impl NoteKind {
    pub const ALL: [NoteKind; 7];
    pub fn label(self) -> &'static str;   // settings row: "A run failed", "A gate passed", "Work waits on you", "Runs are done", "Push failed", "Limit and budget", "Badge earned"
    pub fn has_in_app(self) -> bool;      // false for PushFailed and Limit: the alert line shows them
    pub fn has_system(self) -> bool;      // false for Badge
    pub fn is_alert(self) -> bool;        // PushFailed, Limit
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note { pub kind: NoteKind, pub project: Option<String>, pub stage: Option<StageKind>, pub title: String, pub body: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", content = "until", rename_all = "snake_case")]
pub enum Mute { #[default] Off, Until(DateTime<Utc>), UntilTurnedOn }
impl Mute {
    pub fn is_muted(&self, now: DateTime<Utc>) -> bool;       // Until(t): muted while now < t
    pub fn for_one_hour(now: DateTime<Utc>) -> Mute;
    pub fn until_tomorrow(now: DateTime<Local>) -> Mute;      // the next day at 08:00 local time
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NotifyPrefs {
    pub in_app_off: BTreeSet<NoteKind>,   // kinds whose "In app" switch is off
    pub system_off: BTreeSet<NoteKind>,   // kinds whose "macOS" switch is off
    pub muted_projects: BTreeSet<String>,
    pub dock_badge: bool,                 // default true
    pub mute: Mute,                       // last: TOML writes a table after the plain keys
}

pub struct NotifyCtx<'a> { pub window_active: bool, pub on_screen: Option<(&'a str, StageKind)>, pub bundled: bool, pub now: DateTime<Utc> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery { Nothing, Toast, System }

pub fn decide(note: &Note, prefs: &NotifyPrefs, ctx: &NotifyCtx) -> Delivery;
/// 1 note for each (project, stage): the most important one. Notes without a stage: 1 for each kind (the last one). Sorted by importance.
pub fn coalesce(notes: Vec<Note>) -> Vec<Note>;
/// The id of the macOS notification of a note. Notes of 1 stage share it, so a new one replaces the old one.
pub fn note_tag(note: &Note) -> String;   // "{project}/{stage dir}" or "app/{kind in snake_case}"

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NeedId { pub project: String, pub stage: StageKind, pub action: String }
/// The items of `after` that are not in `before`. `None` is the first list after the app starts: it sends nothing.
pub fn new_needs(before: Option<&BTreeSet<NeedId>>, after: &BTreeSet<NeedId>) -> Vec<NeedId>;

/// How a run ended, for the run report of its stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunEnd { Done, Failed, Cancelled }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunsReport { pub kind: NoteKind, pub done: usize, pub failed: usize } // kind: RunFailed when failed > 0, else RunsDone
impl RunsReport { pub fn body(&self) -> String; }                                 // "2 runs are done. 1 run failed."
/// Counts the runs of 1 stage, so the stage gets 1 note when its last live run ends.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StageRuns { live: usize, done: usize, failed: usize }
impl StageRuns {
    pub fn started(&mut self);
    /// The report when no run is live after this end; the counts then start again. `None` when only cancelled runs ended.
    pub fn ended(&mut self, end: RunEnd) -> Option<RunsReport>;
}
```

A burst is all the runs of 1 stage until that stage has no live run. The stage then gets 1 note with the counts. Home and the sidebar show a failed run at once; only the note waits. `RunsReport::body` joins the parts that are not 0 with 1 space: `1 run is done.` or `{n} runs are done.`, then `1 run failed.` or `{n} runs failed.`

`decide`, in this order (spec §10.7):
1. `in_app` = `kind.has_in_app()` and the kind is not in `in_app_off`. `system` = `kind.has_system()` and the kind is not in `system_off`. Both false: `Nothing`.
2. `prefs.mute.is_muted(now)`, or the project of the note is in `muted_projects`: `Nothing`.
3. `window_active` and (the note has the project and stage of `on_screen`, or `kind.is_alert()`): `Nothing`.
4. `window_active`: `Toast` when `in_app`, else `Nothing`.
5. Else: `System` when `system` and `ctx.bundled`, else `Nothing`.

`StageKind` derives `Ord` and `Hash`, so `NeedId` derives them too.

- [ ] **Step 1: Write the failing tests** in `notify.rs`

```rust
use chrono::TimeZone;
fn now() -> DateTime<Utc> { Utc.with_ymd_and_hms(2026, 12, 24, 10, 0, 0).unwrap() }
fn note(kind: NoteKind, project: Option<&str>, stage: Option<StageKind>) -> Note {
    Note { kind, project: project.map(str::to_string), stage, title: "t".into(), body: "b".into() }
}
fn ctx(window_active: bool, on_screen: Option<(&str, StageKind)>) -> NotifyCtx<'_> {
    NotifyCtx { window_active, on_screen, bundled: true, now: now() }
}
fn acme(kind: NoteKind) -> Note { note(kind, Some("acme"), Some(StageKind::Discuss)) }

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
    assert_eq!(decide(&note(NoteKind::RunFailed, Some("beta"), Some(StageKind::Discuss)), &p, &ctx(false, None)), Delivery::System);
    assert_eq!(decide(&note(NoteKind::PushFailed, None, None), &p, &ctx(false, None)), Delivery::System); // an app-level note is not muted by a project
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
    assert_eq!(decide(&note(NoteKind::WaitsOnYou, Some("acme"), Some(StageKind::FeatureLock)), &p, &here), Delivery::Toast);
    assert_eq!(decide(&note(NoteKind::WaitsOnYou, Some("beta"), Some(StageKind::Discuss)), &p, &here), Delivery::Toast);
    // Not in front: also for the stage on the screen.
    assert_eq!(decide(&acme(NoteKind::WaitsOnYou), &p, &ctx(false, Some(("acme", StageKind::Discuss)))), Delivery::System);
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
    assert_eq!(got, [(NoteKind::RunFailed, Some("acme")), (NoteKind::RunsDone, Some("beta")), (NoteKind::PushFailed, None), (NoteKind::Badge, None)]);
    assert_eq!(note_tag(&acme(NoteKind::RunFailed)), "acme/01-discuss");
    assert_eq!(note_tag(&acme(NoteKind::RunsDone)), "acme/01-discuss");
    assert_eq!(note_tag(&note(NoteKind::PushFailed, None, None)), "app/push_failed");
    assert!(coalesce(Vec::new()).is_empty());
}

#[test]
fn needs_diff() {
    let id = |p: &str, a: &str| NeedId { project: p.into(), stage: StageKind::Discuss, action: a.into() };
    let before: BTreeSet<NeedId> = [id("acme", "answer_questions")].into();
    let after: BTreeSet<NeedId> = [id("acme", "answer_questions"), id("acme", "lock"), id("beta", "rescore")].into();
    assert!(new_needs(None, &after).is_empty()); // the first list is the base
    assert_eq!(new_needs(Some(&before), &after), [id("acme", "lock"), id("beta", "rescore")]);
    assert!(new_needs(Some(&after), &before).is_empty());
}

#[test]
fn kinds_and_prefs_round_trip() {
    assert_eq!(NoteKind::ALL.len(), 7);
    assert_eq!(NoteKind::ALL.iter().filter(|k| !k.has_in_app()).copied().collect::<Vec<_>>(), [NoteKind::PushFailed, NoteKind::Limit]);
    assert_eq!(NoteKind::ALL.iter().filter(|k| !k.has_system()).copied().collect::<Vec<_>>(), [NoteKind::Badge]);
    assert_eq!(NoteKind::WaitsOnYou.label(), "Work waits on you");
    let p = NotifyPrefs {
        in_app_off: [NoteKind::RunsDone].into(), system_off: [NoteKind::GatePassed].into(),
        mute: Mute::Until(now()), muted_projects: ["acme".to_string()].into(), dock_badge: false,
    };
    let text = toml::to_string(&p).unwrap();
    assert_eq!(toml::from_str::<NotifyPrefs>(&text).unwrap(), p);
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
    assert_eq!(StageRuns::default().ended(RunEnd::Done), Some(RunsReport { kind: NoteKind::RunsDone, done: 1, failed: 0 }));
    assert_eq!(RunsReport { kind: NoteKind::RunFailed, done: 2, failed: 1 }.body(), "2 runs are done. 1 run failed.");
    assert_eq!(RunsReport { kind: NoteKind::RunsDone, done: 1, failed: 0 }.body(), "1 run is done.");
    assert_eq!(RunsReport { kind: NoteKind::RunFailed, done: 0, failed: 2 }.body(), "2 runs failed.");
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-core notify`
Expected: the build fails, because `NoteKind` does not exist.

- [ ] **Step 3: Implement.** `NotifyPrefs::default()` is written by hand, because `dock_badge` is `true`.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-core notify && cargo clippy -p sdp-core --all-targets -- -D warnings && cargo fmt --check`
Expected: 8 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core/src/notify.rs crates/sdp-core/src/lib.rs
git commit -m "feat(core): notification kinds, mute and the rules that route a note"
```

---

### Task 5: Git remote rules and a checked push (`sdp-agents::remote`)

**Files:**
- Create: `crates/sdp-agents/src/remote.rs`
- Modify: `crates/sdp-agents/src/lib.rs` (add `pub mod remote;` and `pub use remote::*;`)

**Interfaces:**
- Consumes: `GitError` (from `git.rs`, unchanged). This module has its own small command runner, because the runner of `git.rs` is private and must not change now.
- Produces:

```rust
pub const ALLOWED_PROTOCOLS: &str = "https:ssh:file";

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RemoteUrlError {
    #[error("Type the URL of the remote.")] Empty,
    #[error("The URL cannot start with `-`.")] StartsWithDash,
    #[error("The URL cannot contain `::`.")] TransportHelper,
    #[error("Use an https:// URL, an ssh:// URL, the form user@host:path, or a full folder path.")] NotAllowed,
}
pub fn check_remote_url(url: &str) -> Result<(), RemoteUrlError>;
/// The host for display, for example "github.com". None for a folder path. Never the user or the path.
pub fn remote_host(url: &str) -> Option<String>;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PushProblem {
    #[error("The studio repo has no remote.")] NoRemote,
    #[error("Git could not sign in to the remote.")] SignIn,
    #[error("The remote has changes that you do not have.")] Behind,
    #[error("Git did not answer in time.")] Timeout,
    #[error("Push failed: {0}")] Other(String), // the first line of the git error
}

pub fn remote_url(root: &Path) -> Result<Option<String>, GitError>;          // URL of `origin`, None when there is none
pub fn set_remote(root: &Path, url: &str) -> Result<(), PushProblem>;        // checks the URL, then `remote add` or `remote set-url`
pub fn remove_remote(root: &Path) -> Result<(), GitError>;                   // no error when there is none
pub fn test_remote(root: &Path, timeout: Duration) -> Result<(), PushProblem>; // `git ls-remote --heads origin`
pub fn current_branch(root: &Path) -> Option<String>;
/// Commits that are not on the upstream branch. With no upstream: all commits of HEAD. 0 for a repo with no commit.
pub fn unpushed_count(root: &Path) -> usize;
/// `git push -u origin HEAD` when the branch has no upstream, else `git push`.
pub fn push_checked(root: &Path, timeout: Duration) -> Result<(), PushProblem>;
pub fn classify_push_error(stderr: &str) -> PushProblem;
```

Rules:
- `check_remote_url` on the trimmed value, in this order: empty → `Empty`; starts with `-` → `StartsWithDash`; contains `::` → `TransportHelper`; then accept exactly these forms, else `NotAllowed`: `https://<host>/…`; `ssh://<host>/…`; `<user>@<host>:<path>` (no `/` before the `:`, user and host are `A-Z a-z 0-9 . _ -`, path not empty); an absolute path (starts with `/`). A value with a space, a control character or a newline is `NotAllowed`. `set_remote` returns `PushProblem::Other(<the error text>)` for a refused URL.
- Every git call of this module sets `GIT_TERMINAL_PROMPT=0`, `GIT_ALLOW_PROTOCOL=https:ssh:file` and `LC_ALL=C`, and takes its input from the null device.
- A call with a timeout starts the child, polls `try_wait` every 50 ms, and kills the child at the deadline (`PushProblem::Timeout`).
- `classify_push_error`: a text that contains `Authentication failed`, `Permission denied`, `could not read Username`, `terminal prompts disabled` or `Host key verification failed` → `SignIn`. A text that contains `[rejected]`, `fetch first` or `non-fast-forward` → `Behind`. Else `Other(first line that is not empty, without a leading "fatal: " or "error: ")`.
- `push_checked` returns `NoRemote` when `git remote` prints nothing.

- [ ] **Step 1: Write the failing tests** in `remote.rs`

```rust
use std::process::Command;
const T: Duration = Duration::from_secs(20);
fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(root).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}
/// A temp repo with a local identity and 1 commit.
fn studio() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    git(d.path(), &["init", "-q"]);
    for (k, v) in [("user.name", "Test Person"), ("user.email", "test@example.invalid"), ("commit.gpgsign", "false")] { git(d.path(), &["config", k, v]); }
    std::fs::write(d.path().join("a.txt"), "1").unwrap();
    git(d.path(), &["add", "a.txt"]);
    git(d.path(), &["commit", "-q", "-m", "one"]);
    d
}
fn bare() -> tempfile::TempDir { let d = tempfile::tempdir().unwrap(); git(d.path(), &["init", "--bare", "-q"]); d }

#[test]
fn accepts_the_4_safe_forms() {
    for ok in ["https://github.com/acme/studio.git", "ssh://git@github.com/acme/studio.git", "git@github.com:acme/studio.git", "/Users/me/studio.git", "  https://example.com/x  "] {
        assert_eq!(check_remote_url(ok), Ok(()), "{ok}");
    }
    assert_eq!(remote_host("https://user@github.com/acme/studio.git").as_deref(), Some("github.com"));
    assert_eq!(remote_host("ssh://git@gitlab.example.com:2222/a/b.git").as_deref(), Some("gitlab.example.com"));
    assert_eq!(remote_host("git@github.com:acme/studio.git").as_deref(), Some("github.com"));
    assert_eq!(remote_host("/Users/me/studio.git"), None);
}

#[test]
fn refuses_unsafe_urls() {
    assert_eq!(check_remote_url("   "), Err(RemoteUrlError::Empty));
    assert_eq!(check_remote_url("-oProxyCommand=touch /tmp/x"), Err(RemoteUrlError::StartsWithDash));
    assert_eq!(check_remote_url("--upload-pack=touch /tmp/x"), Err(RemoteUrlError::StartsWithDash));
    assert_eq!(check_remote_url("ext::sh -c 'touch /tmp/x'"), Err(RemoteUrlError::TransportHelper));
    assert_eq!(check_remote_url("fd::17"), Err(RemoteUrlError::TransportHelper));
    for bad in ["http://github.com/a/b.git", "git://github.com/a/b.git", "ftp://x/y", "file:///tmp/x", "relative/path", "github.com/acme/studio", "a b@host:path", "user@host:", "https://", "https://exa mple.com/x", "git@host:pa\nth"] {
        assert_eq!(check_remote_url(bad), Err(RemoteUrlError::NotAllowed), "{bad}");
    }
}

#[test]
fn set_change_test_and_remove_a_remote() {
    let (d, r1, r2) = (studio(), bare(), bare());
    assert_eq!(remote_url(d.path()).unwrap(), None);
    assert_eq!(push_checked(d.path(), T), Err(PushProblem::NoRemote));
    let url1 = r1.path().to_string_lossy().to_string();
    set_remote(d.path(), &url1).unwrap();
    assert_eq!(remote_url(d.path()).unwrap().as_deref(), Some(url1.as_str()));
    test_remote(d.path(), T).unwrap();
    let url2 = r2.path().to_string_lossy().to_string();
    set_remote(d.path(), &url2).unwrap(); // set-url, not a second add
    assert_eq!(remote_url(d.path()).unwrap().as_deref(), Some(url2.as_str()));
    assert!(matches!(set_remote(d.path(), "ext::sh -c x"), Err(PushProblem::Other(t)) if t == "The URL cannot contain `::`."));
    assert_eq!(remote_url(d.path()).unwrap().as_deref(), Some(url2.as_str()));
    remove_remote(d.path()).unwrap();
    remove_remote(d.path()).unwrap(); // a second call is fine
    assert_eq!(remote_url(d.path()).unwrap(), None);
    set_remote(d.path(), "/this/folder/does/not/exist").unwrap();
    assert!(matches!(test_remote(d.path(), T), Err(PushProblem::Other(_))));
}

#[test]
fn first_push_sets_the_upstream_and_counts_follow() {
    let (d, r) = (studio(), bare());
    assert_eq!(unpushed_count(d.path()), 1);
    set_remote(d.path(), &r.path().to_string_lossy()).unwrap();
    push_checked(d.path(), T).unwrap();
    assert_eq!(unpushed_count(d.path()), 0);
    let branch = current_branch(d.path()).unwrap();
    assert_eq!(git(d.path(), &["rev-parse", "--abbrev-ref", "@{u}"]), format!("origin/{branch}"));
    std::fs::write(d.path().join("a.txt"), "2").unwrap();
    git(d.path(), &["commit", "-q", "-am", "two"]);
    assert_eq!(unpushed_count(d.path()), 1);
    push_checked(d.path(), T).unwrap();
    assert_eq!(git(r.path(), &["log", "-1", "--format=%s"]), "two");
    assert_eq!(unpushed_count(tempfile::tempdir().unwrap().path()), 0); // not a repo
}

#[test]
fn a_remote_with_newer_commits_is_behind() {
    let (d, r) = (studio(), bare());
    set_remote(d.path(), &r.path().to_string_lossy()).unwrap();
    push_checked(d.path(), T).unwrap();
    let other = tempfile::tempdir().unwrap();
    git(other.path(), &["clone", "-q", &r.path().to_string_lossy(), "."]);
    for (k, v) in [("user.name", "Other"), ("user.email", "o@example.invalid"), ("commit.gpgsign", "false")] { git(other.path(), &["config", k, v]); }
    std::fs::write(other.path().join("b.txt"), "x").unwrap();
    git(other.path(), &["add", "b.txt"]);
    git(other.path(), &["commit", "-q", "-m", "theirs"]);
    git(other.path(), &["push", "-q"]);
    std::fs::write(d.path().join("a.txt"), "mine").unwrap();
    git(d.path(), &["commit", "-q", "-am", "mine"]);
    assert_eq!(push_checked(d.path(), T), Err(PushProblem::Behind));
}

#[test]
fn git_refuses_a_transport_set_outside_the_app() {
    let d = studio();
    let marker = d.path().join("marker");
    // Written straight into the config, as an edit outside the app would do.
    git(d.path(), &["remote", "add", "origin", &format!("ext::touch {}", marker.display())]);
    assert!(test_remote(d.path(), T).is_err());
    assert!(push_checked(d.path(), T).is_err());
    assert!(!marker.exists(), "git ran the program of the URL");
}

#[test]
fn classify() {
    assert_eq!(classify_push_error("remote: Invalid username or password.\nfatal: Authentication failed for 'https://x/'"), PushProblem::SignIn);
    assert_eq!(classify_push_error("git@github.com: Permission denied (publickey).\nfatal: Could not read from remote repository."), PushProblem::SignIn);
    assert_eq!(classify_push_error("fatal: could not read Username for 'https://github.com': terminal prompts disabled"), PushProblem::SignIn);
    assert_eq!(classify_push_error(" ! [rejected]        main -> main (fetch first)\nerror: failed to push some refs"), PushProblem::Behind);
    assert_eq!(classify_push_error("\nfatal: unable to access 'https://x/': Could not resolve host: x\n"), PushProblem::Other("unable to access 'https://x/': Could not resolve host: x".into()));
    assert_eq!(PushProblem::Behind.to_string(), "The remote has changes that you do not have.");
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-agents remote`
Expected: the build fails, because `remote` does not exist.

- [ ] **Step 3: Implement.** `set_remote` passes the URL after the remote name as its own argument (`["remote", "add", "origin", url]`), never through a shell.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-agents remote && cargo clippy -p sdp-agents --all-targets -- -D warnings && cargo fmt --check`
Expected: 7 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents/src/remote.rs crates/sdp-agents/src/lib.rs
git commit -m "feat(agents): git remote rules, remote test and a checked push"
```

---

### Task 6: Shell settings (`sdp-app::shell::prefs`)

**Files:**
- Create: `crates/sdp-app/src/shell/mod.rs`, `crates/sdp-app/src/shell/prefs.rs`
- Modify: `crates/sdp-app/src/main.rs` (add the line `mod shell;` after `mod settings;`)

**Interfaces:**
- Consumes: `sdp_core::{NotifyPrefs, valid_model_name, MIN_RUN_USD, MAX_RUN_USD, MIN_RUN_MINUTES, MAX_RUN_MINUTES}`.
- Produces:

```rust
// shell/mod.rs starts with:
//! The app shell: pages around the stage chats, their settings and their models.
#![allow(dead_code)] // part 2 of the plan wires these modules into the views and removes this line
pub mod prefs;

// shell/prefs.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice { #[default] System, Light, Dark }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum HomeView { #[default] List, Board }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LevelModels { pub fast: String, pub balanced: String, pub deep: String } // "haiku", "sonnet", "opus"

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlace { pub x: f32, pub y: f32, pub width: f32, pub height: f32 }

/// The settings keys that the app shell adds to `settings.toml`. Every key has a default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ShellPrefs {
    pub theme: ThemeChoice,                 // System
    pub home_view: HomeView,                // List
    pub new_project_score_bar: u8,          // 80
    pub claude_program: String,             // "claude"
    pub busy_fallback: bool,                // false
    pub run_minutes: u32,                   // 30
    pub run_usd: Option<f64>,               // None
    pub day_warn_usd: Option<f64>,          // None
    pub day_pause_usd: Option<f64>,         // None
    pub question_research_max: u8,          // 5
    pub lower_level_near_limit: bool,       // true
    pub level_models: LevelModels,
    pub notifications: NotifyPrefs,
    pub window: Option<WindowPlace>,        // None
}
impl ShellPrefs {
    /// The same settings with every value inside its range.
    pub fn clamped(self) -> ShellPrefs;
}
```

`clamped`: `new_project_score_bar` to 1..=100; `run_minutes` to 5..=120; `run_usd` to 0.10..=50, and `None` when it is not finite or not above 0; `day_warn_usd` and `day_pause_usd` are `None` when not finite or not above 0; `question_research_max` at most 5; an empty `claude_program` becomes `"claude"`; a level model that fails `valid_model_name` becomes its default; a `window` with a width or height that is not finite or is below 200 becomes `None`.

Fields with a table value (`level_models`, `notifications`, `window`) come last in the struct, because TOML writes plain keys before tables.

- [ ] **Step 1: Write the failing tests** in `prefs.rs`

```rust
/// Stands for `Settings` after part 2: the old keys and the new keys in 1 file.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct File { studio_repo: std::path::PathBuf, max_parallel: usize, default_model: String, #[serde(flatten)] shell: ShellPrefs }

#[test]
fn defaults() {
    let p = ShellPrefs::default();
    assert_eq!((p.theme, p.new_project_score_bar, p.claude_program.as_str(), p.busy_fallback), (ThemeChoice::System, 80, "claude", false));
    assert_eq!((p.run_minutes, p.run_usd, p.day_warn_usd, p.day_pause_usd), (30, None, None, None));
    assert_eq!((p.question_research_max, p.lower_level_near_limit, p.window), (5, true, None));
    assert_eq!((p.level_models.fast.as_str(), p.level_models.balanced.as_str(), p.level_models.deep.as_str()), ("haiku", "sonnet", "opus"));
    assert_eq!(p.notifications, sdp_core::NotifyPrefs::default());
    assert_eq!(p.home_view, HomeView::List);
    assert_eq!(p.clone().clamped(), p);
}

#[test]
fn an_old_settings_file_loads_with_defaults() {
    let old = "studio_repo = \"/tmp/studio\"\nmax_parallel = 4\ndefault_model = \"opus\"\n";
    let f: File = toml::from_str(old).unwrap();
    assert_eq!(f.shell, ShellPrefs::default());
    assert_eq!(f.max_parallel, 4);
}

#[test]
fn all_keys_round_trip_in_one_file() {
    let mut shell = ShellPrefs { theme: ThemeChoice::Dark, home_view: HomeView::Board, new_project_score_bar: 70, run_usd: Some(1.5), day_pause_usd: Some(10.0),
        window: Some(WindowPlace { x: 10.0, y: 20.0, width: 1200.0, height: 800.0 }), ..Default::default() };
    shell.level_models.deep = "opus-next".into();
    shell.notifications.muted_projects.insert("acme".into());
    shell.notifications.dock_badge = false;
    let f = File { studio_repo: "/tmp/studio".into(), max_parallel: 2, default_model: "auto".into(), shell };
    let text = toml::to_string(&f).unwrap();
    assert!(text.contains("theme = \"dark\"") && text.contains("home_view = \"board\"") && text.contains("[notifications]") && text.contains("[level_models]"), "{text}");
    assert_eq!(toml::from_str::<File>(&text).unwrap(), f);
}

#[test]
fn values_out_of_range_are_clamped_and_unknown_keys_do_not_fail() {
    let text = "studio_repo = \"/s\"\nmax_parallel = 4\ndefault_model = \"auto\"\nfuture_key = true\n\
        new_project_score_bar = 250\nrun_minutes = 0\nrun_usd = 900.0\nday_warn_usd = -1.0\nquestion_research_max = 40\nclaude_program = \"\"\n\
        [level_models]\nfast = \"--bare\"\n[window]\nx = 0.0\ny = 0.0\nwidth = 5.0\nheight = 700.0\n";
    let p = toml::from_str::<File>(text).unwrap().shell.clamped();
    assert_eq!((p.new_project_score_bar, p.run_minutes, p.run_usd, p.day_warn_usd), (100, 5, Some(50.0), None));
    assert_eq!((p.question_research_max, p.claude_program.as_str(), p.level_models.fast.as_str(), p.window), (5, "claude", "haiku", None));
    let low = ShellPrefs { new_project_score_bar: 0, run_minutes: 999, run_usd: Some(0.01), ..Default::default() }.clamped();
    assert_eq!((low.new_project_score_bar, low.run_minutes, low.run_usd), (1, 120, Some(0.10)));
    assert_eq!(ShellPrefs { run_usd: Some(f64::NAN), ..Default::default() }.clamped().run_usd, None);
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-app prefs`
Expected: the build fails, because `shell` does not exist.

- [ ] **Step 3: Implement.** `Default` for `ShellPrefs` and `LevelModels` is written by hand.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-app prefs && cargo clippy -p sdp-app --all-targets -- -D warnings && cargo fmt --check`
Expected: 4 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app/src/shell/mod.rs crates/sdp-app/src/shell/prefs.rs crates/sdp-app/src/main.rs
git commit -m "feat(app): shell settings with defaults for every new key"
```

---

### Task 7: Setup checks (`sdp-app::shell::checks`)

**Files:**
- Create: `crates/sdp-app/src/shell/checks.rs`
- Modify: `crates/sdp-app/src/shell/mod.rs` (add `pub mod checks;`)

**Interfaces:**
- Consumes: `sdp_agents::{remote_url, remote_host}` (Task 5).
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum CheckId { Git, GitIdentity, ClaudeCli, ClaudeSignIn, StudioFolder, Remote, Agents }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum CheckState { Good, Info, Bad }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check { pub id: CheckId, pub state: CheckState, pub text: String, pub blocks_start: bool }

pub struct RunOutput { pub success: bool, pub stdout: String }
pub trait CommandRunner { fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput>; } // None: not found, or no answer in time
pub struct SystemRunner { pub timeout: Duration }                                          // Default: 5 seconds

pub struct ChecksInput<'a> {
    pub claude_program: &'a str,
    pub studio: Option<&'a Path>,
    pub agents: Result<(usize, usize), String>, // (all agents, the person's own agents) or the load error
}
pub fn run_checks(input: &ChecksInput, runner: &dyn CommandRunner) -> Vec<Check>; // always the 7 checks, in the order of CheckId
pub fn can_start(checks: &[Check]) -> bool;                                         // no check with Bad and blocks_start
pub fn parse_version(stdout: &str) -> Option<String>;                               // the first token that starts with a digit and has a dot
/// Runs `<claude> auth status --json` and reads only the field `loggedIn`. Nothing else of the answer is kept.
pub fn signed_in(claude_program: &str, runner: &dyn CommandRunner) -> Option<bool>;
```

The checks, their commands and their exact texts:

| Check | Command | Good | Not good |
|---|---|---|---|
| `Git` | `git --version` | `git {version}` | Bad, blocks: `Install git.` |
| `GitIdentity` | `git -C <studio> config user.name` and `git -C <studio> config user.email` (both without `-C <studio>` when no studio is set or the folder is not there) | `commits as {name}` | Bad, blocks. No name: ``Set your name: `git config --global user.name "Your Name"` `` No email: ``Set your email: `git config --global user.email "you@example.com"` `` Neither: ``Set your name and email: `git config --global user.name "Your Name"` and `git config --global user.email "you@example.com"` `` |
| `ClaudeCli` | `<claude_program> --version` | `Claude CLI {version}` | Bad, blocks: `Install Claude Code, or choose the program.` |
| `ClaudeSignIn` | `<claude_program> auth status --json` | `signed in` | Bad, does not block: ``Run `claude auth login` in a terminal.`` When the answer cannot be read: Info `The sign-in could not be checked.` When `ClaudeCli` is Bad: Info `Needs the Claude CLI.` |
| `StudioFolder` | none | `{path}` | No folder set: Bad, blocks: `Choose a folder.` Missing: Bad, blocks: `The studio folder {path} is not there. Choose it again, or choose another folder.` Not writable: Bad, blocks: `The app cannot write to this folder.` |
| `Remote` | `sdp_agents::remote_url` | `Remote: {host}` (for a folder path: `Remote: a folder on this Mac`) | Info: `No git remote yet. You can add it later in Settings.` |
| `Agents` | none | `{all} agents, {yours} yours` | Bad, does not block: the error text |

The write test creates and removes the file `.sdp-write-test` in the studio folder. `SystemRunner` starts the program with a null input, without the `CLAUDECODE` environment variable, and kills it at the timeout. `GitIdentity` blocks, because a commit fails without a name or without an email. A value is missing when the command fails or prints only white space. No check text shows the email. The check never makes a folder: a studio folder that is not there stays a problem until the person chooses a folder.

- [ ] **Step 1: Write the failing tests** in `checks.rs`

```rust
use std::collections::HashMap;
/// Answers from a table. The key is the program and its arguments joined by 1 space.
struct Fake(HashMap<String, (bool, String)>);
impl Fake {
    fn new(rows: &[(&str, bool, &str)]) -> Fake { Fake(rows.iter().map(|(k, ok, out)| (k.to_string(), (*ok, out.to_string()))).collect()) }
}
impl CommandRunner for Fake {
    fn run(&self, program: &str, args: &[&str]) -> Option<RunOutput> {
        let key = std::iter::once(program).chain(args.iter().copied()).collect::<Vec<_>>().join(" ");
        self.0.get(&key).map(|(success, stdout)| RunOutput { success: *success, stdout: stdout.clone() })
    }
}
fn texts(checks: &[Check]) -> Vec<(CheckId, CheckState, &str)> { checks.iter().map(|c| (c.id, c.state, c.text.as_str())).collect() }

#[test]
fn all_good() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().to_string_lossy().to_string();
    let fake = Fake::new(&[
        ("git --version", true, "git version 2.54.0\n"),
        (&format!("git -C {s} config user.name"), true, "Test Person\n"),
        (&format!("git -C {s} config user.email"), true, "person@example.invalid\n"),
        ("claude --version", true, "2.1.357 (Claude Code)\n"),
        ("claude auth status --json", true, r#"{"loggedIn": true, "email": "someone@example.invalid", "orgName": "Org"}"#),
    ]);
    let checks = run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((225, 3)) }, &fake);
    assert_eq!(texts(&checks), [
        (CheckId::Git, CheckState::Good, "git 2.54.0"),
        (CheckId::GitIdentity, CheckState::Good, "commits as Test Person"),
        (CheckId::ClaudeCli, CheckState::Good, "Claude CLI 2.1.357"),
        (CheckId::ClaudeSignIn, CheckState::Good, "signed in"),
        (CheckId::StudioFolder, CheckState::Good, s.as_str()),
        (CheckId::Remote, CheckState::Info, "No git remote yet. You can add it later in Settings."),
        (CheckId::Agents, CheckState::Good, "225 agents, 3 yours"),
    ]);
    assert!(can_start(&checks));
    assert!(!d.path().join(".sdp-write-test").exists());
    // No check text holds a part of the account.
    assert!(checks.iter().all(|c| !c.text.contains("example.invalid") && !c.text.contains("Org")));
}

#[test]
fn nothing_installed_and_no_folder() {
    let checks = run_checks(&ChecksInput { claude_program: "claude", studio: None, agents: Err("The agents folder is missing.".into()) }, &Fake::new(&[]));
    assert_eq!(texts(&checks), [
        (CheckId::Git, CheckState::Bad, "Install git."),
        (CheckId::GitIdentity, CheckState::Bad, "Set your name and email: `git config --global user.name \"Your Name\"` and `git config --global user.email \"you@example.com\"`"),
        (CheckId::ClaudeCli, CheckState::Bad, "Install Claude Code, or choose the program."),
        (CheckId::ClaudeSignIn, CheckState::Info, "Needs the Claude CLI."),
        (CheckId::StudioFolder, CheckState::Bad, "Choose a folder."),
        (CheckId::Remote, CheckState::Info, "No git remote yet. You can add it later in Settings."),
        (CheckId::Agents, CheckState::Bad, "The agents folder is missing."),
    ]);
    assert!(!can_start(&checks));
    assert_eq!(checks.iter().filter(|c| c.blocks_start).map(|c| c.id).collect::<Vec<_>>(),
        [CheckId::Git, CheckId::GitIdentity, CheckId::ClaudeCli, CheckId::StudioFolder]);
}

#[test]
fn not_signed_in_does_not_block_and_a_strange_answer_is_info() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().to_string_lossy().to_string();
    let base = [("git --version", true, "git version 2.54.0"), ("claude --version", true, "2.1.357 (Claude Code)")];
    let (name, email) = (format!("git -C {s} config user.name"), format!("git -C {s} config user.email"));
    let mut rows = base.to_vec();
    rows.push((name.as_str(), true, "Test Person"));
    rows.push((email.as_str(), true, "person@example.invalid"));
    rows.push(("claude auth status --json", false, r#"{"loggedIn": false}"#));
    let input = ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((225, 0)) };
    let checks = run_checks(&input, &Fake::new(&rows));
    assert_eq!(texts(&checks)[3], (CheckId::ClaudeSignIn, CheckState::Bad, "Run `claude auth login` in a terminal."));
    assert!(can_start(&checks));
    rows.pop();
    rows.push(("claude auth status --json", true, "not json"));
    assert_eq!(texts(&run_checks(&input, &Fake::new(&rows)))[3], (CheckId::ClaudeSignIn, CheckState::Info, "The sign-in could not be checked."));
    assert_eq!(signed_in("claude", &Fake::new(&[("claude auth status --json", true, r#"{"loggedIn": "yes"}"#)])), None);
}

#[test]
fn folder_problems_and_a_remote() {
    let d = tempfile::tempdir().unwrap();
    let missing = d.path().join("missing");
    let fake = Fake::new(&[]);
    let c = run_checks(&ChecksInput { claude_program: "claude", studio: Some(&missing), agents: Ok((1, 0)) }, &fake);
    let gone = format!("The studio folder {} is not there. Choose it again, or choose another folder.", missing.display());
    assert_eq!(texts(&c)[4], (CheckId::StudioFolder, CheckState::Bad, gone.as_str()));
    assert!(!missing.exists(), "a check never makes the folder");
    // A real repo with a remote.
    let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(d.path()).args(args).output().unwrap().status.success());
    git(&["init", "-q"]);
    git(&["remote", "add", "origin", "git@github.com:acme/studio.git"]);
    let c = run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) }, &fake);
    assert_eq!(texts(&c)[5], (CheckId::Remote, CheckState::Good, "Remote: github.com"));
    git(&["remote", "set-url", "origin", "/some/folder.git"]);
    let c = run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) }, &fake);
    assert_eq!(texts(&c)[5], (CheckId::Remote, CheckState::Good, "Remote: a folder on this Mac"));
}

#[test]
fn the_identity_needs_a_name_and_an_email() {
    let d = tempfile::tempdir().unwrap();
    let s = d.path().to_string_lossy().to_string();
    let (name, email) = (format!("git -C {s} config user.name"), format!("git -C {s} config user.email"));
    let input = ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) };
    let only_name = run_checks(&input, &Fake::new(&[(name.as_str(), true, "Test Person\n")]));
    assert_eq!(texts(&only_name)[1], (CheckId::GitIdentity, CheckState::Bad, "Set your email: `git config --global user.email \"you@example.com\"`"));
    let only_email = run_checks(&input, &Fake::new(&[(name.as_str(), true, "  \n"), (email.as_str(), true, "person@example.invalid\n")]));
    assert_eq!(texts(&only_email)[1], (CheckId::GitIdentity, CheckState::Bad, "Set your name: `git config --global user.name \"Your Name\"`"));
    assert!(only_name[1].blocks_start && only_email[1].blocks_start);
    // A studio folder that is not there: git runs without `-C`, so the answer is about the person, not the folder.
    let missing = d.path().join("missing");
    let gone = ChecksInput { claude_program: "claude", studio: Some(&missing), agents: Ok((1, 0)) };
    let fake = Fake::new(&[("git config user.name", true, "Test Person\n"), ("git config user.email", true, "person@example.invalid\n")]);
    assert_eq!(texts(&run_checks(&gone, &fake))[1], (CheckId::GitIdentity, CheckState::Good, "commits as Test Person"));
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    let d = tempfile::tempdir().unwrap();
    std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
    let c = run_checks(&ChecksInput { claude_program: "claude", studio: Some(d.path()), agents: Ok((1, 0)) }, &Fake::new(&[]));
    std::fs::set_permissions(d.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(texts(&c)[4], (CheckId::StudioFolder, CheckState::Bad, "The app cannot write to this folder."));
}

#[test]
fn versions_and_the_system_runner() {
    assert_eq!(parse_version("git version 2.54.0").as_deref(), Some("2.54.0"));
    assert_eq!(parse_version("2.1.357 (Claude Code)\n").as_deref(), Some("2.1.357"));
    assert_eq!(parse_version("git version 2.39.5 (Apple Git-154)").as_deref(), Some("2.39.5"));
    assert_eq!(parse_version("no version here"), None);
    let runner = SystemRunner::default();
    assert!(runner.run("this-program-does-not-exist-sdp", &[]).is_none());
    assert!(runner.run("git", &["--version"]).unwrap().success);
    // A program that does not end is stopped.
    let quick = SystemRunner { timeout: Duration::from_millis(200) };
    let start = std::time::Instant::now();
    assert!(quick.run("sleep", &["5"]).is_none());
    assert!(start.elapsed() < Duration::from_secs(3));
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-app checks`
Expected: the build fails, because `checks` does not exist.

- [ ] **Step 3: Implement.** `signed_in` parses the JSON with `serde_json` and returns `value.get("loggedIn")?.as_bool()`. It never logs the output.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-app checks && cargo clippy -p sdp-app --all-targets -- -D warnings && cargo fmt --check`
Expected: 7 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app/src/shell/checks.rs crates/sdp-app/src/shell/mod.rs
git commit -m "feat(app): setup checks for git, the CLI, the studio folder and agents"
```

---

### Task 8: Dock badge (`sdp-app::shell::dock_badge`)

**Files:**
- Create: `crates/sdp-app/src/shell/dock_badge.rs`
- Modify: `crates/sdp-app/src/shell/mod.rs` (add `pub mod dock_badge;`), `crates/sdp-app/Cargo.toml`

**Interfaces:**
- Produces:

```rust
/// The text of the badge: None for 0, the number up to 99, then "99+".
pub fn badge_label(count: usize) -> Option<String>;
/// Sets or clears the badge of the Dock icon. Does nothing off the main thread and on other systems.
pub fn set_badge(count: usize);
```

- [ ] **Step 1: Write the failing test** in `dock_badge.rs`

```rust
#[test]
fn labels() {
    assert_eq!(badge_label(0), None);
    assert_eq!(badge_label(1).as_deref(), Some("1"));
    assert_eq!(badge_label(99).as_deref(), Some("99"));
    assert_eq!(badge_label(100).as_deref(), Some("99+"));
    set_badge(0); // off the main thread: does nothing and does not panic
}
```

- [ ] **Step 2: Run the test to see it fail**

Run: `cargo test -p sdp-app dock_badge`
Expected: the build fails, because `dock_badge` does not exist.

- [ ] **Step 3: Implement.** Add to `crates/sdp-app/Cargo.toml` (the versions that `Cargo.lock` already holds through GPUI, so no new crate is downloaded):

```toml
[target.'cfg(target_os = "macos")'.dependencies]
objc2 = "0.6.5"
objc2-app-kit = { version = "0.3.2", default-features = false, features = ["NSApplication", "NSDockTile", "NSResponder"] }
objc2-foundation = { version = "0.3.2", default-features = false, features = ["NSString"] }
```

The macOS body: `let Some(mtm) = objc2::MainThreadMarker::new() else { return };` then `NSApplication::sharedApplication(mtm).dockTile().setBadgeLabel(label.as_deref())` with an `NSString` made from `badge_label(count)`. If a feature name of the crates differs, read the crate's `Cargo.toml` in `~/.cargo/registry/src/` and use the name that it has. Run `cargo tree -p sdp-app -d | grep objc2` after the change: no second version of `objc2`, `objc2-app-kit` 0.3 or `objc2-foundation` 0.3 may appear.

- [ ] **Step 4: Run the test to see it pass**

Run: `cargo test -p sdp-app dock_badge && cargo clippy -p sdp-app --all-targets -- -D warnings && cargo fmt --check`
Expected: 1 test passes, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app/src/shell/dock_badge.rs crates/sdp-app/src/shell/mod.rs crates/sdp-app/Cargo.toml Cargo.lock
git commit -m "feat(app): Dock badge for the count of things that need the person"
```

---

### Task 9: Agents page model (`sdp-app::shell::agents_model`)

**Files:**
- Create: `crates/sdp-app/src/shell/agents_model.rs`
- Modify: `crates/sdp-app/src/shell/mod.rs` (add `pub mod agents_model;`)

**Interfaces:**
- Consumes: `sdp_core::{AgentCatalog, CatalogAgent, AgentSource, StudioConfig, ProjectConfig, StageKind, group_label, OTHER_GROUP}` (Tasks 2 and 3).
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)] pub enum AgentFilter { #[default] All, InUse, Yours, Off }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsedIn { pub project: Option<String>, pub place: String, pub stage: StageKind, pub lead: bool }
impl UsedIn { pub fn text(&self) -> String; } // "Acme CRM · Discuss (lead)", "New projects · Build" or "Built in · Discuss"

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentRow { pub id: String, pub name: String, pub description: String, pub source: AgentSource, pub off: bool, pub used_in: Vec<UsedIn> }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRows { pub group: String, pub label: String, pub total: usize, pub on: usize, pub rows: Vec<AgentRow> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AgentCounts { pub total: usize, pub yours: usize, pub off: usize }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageAgent { pub id: String, pub name: String, pub lead: bool, pub exists: bool, pub off: bool, pub fixed: bool }

pub struct AgentsModel<'a> {
    pub catalog: &'a AgentCatalog,
    pub studio: &'a StudioConfig,
    pub projects: &'a [ProjectConfig],
    pub fixed: &'a [(StageKind, &'a str)], // agents that the engine always uses for a stage
}
impl AgentsModel<'_> {
    pub fn counts(&self) -> AgentCounts;
    /// Every place that uses the agent: the built-in uses first, then the stages of new projects, then each project by name, each in stage order.
    pub fn used_in(&self, agent_id: &str) -> Vec<UsedIn>;
    /// Groups by label with "Other" last. Rows by name. A group with no row after the filter is left out.
    pub fn groups(&self, filter: AgentFilter, query: &str) -> Vec<GroupRows>;
    /// Ok when no stage uses the agent. Else the places as text, joined by ", ".
    pub fn can_turn_off(&self, agent_id: &str) -> Result<(), String>;
    /// The ids of a group that a group switch turns off: every agent that is on and not in use.
    pub fn group_switch_off(&self, group: &str) -> Vec<String>;
    /// The agents of each of the 6 stages, for new projects (`None`) or for 1 project (its slug).
    pub fn stage_rows(&self, project: Option<&str>) -> Vec<(StageKind, Vec<StageAgent>)>;
}
```

Rules:
- "New projects" use `studio.stage_agents(stage, exists)` where `exists` is `catalog.contains`. A project uses `project.agents[stage.dir_name()]`. The first agent of a stage is the lead.
- `groups`: `total` and `on` count the whole group before the filter and the search. The filter `InUse` keeps agents with a non-empty `used_in`; `Yours` keeps `AgentSource::Studio`; `Off` keeps agents that are off.
- Search: the query is split at white space. Every word must be in the name, the id or the description, without regard to case. An empty query keeps all.
- `stage_rows` for a project also lists an agent that is not in the catalog: `exists` is false and `name` is the id.
- `fixed` lists the agents that the engine always uses for a stage, whatever the stage list holds (today: the research agent of Discuss). A fixed agent counts as in use (place `Built in`, project `None`, not the lead) and cannot be turned off. `stage_rows` lists it after the agents of the stage with `fixed: true` and `lead: false`. If the stage list already holds it, that row gets `fixed: true` and no second row is added.

- [ ] **Step 1: Write the failing tests** in `agents_model.rs`

```rust
use sdp_core::*;
fn catalog() -> (tempfile::TempDir, AgentCatalog) {
    let d = tempfile::tempdir().unwrap();
    let (base, studio) = (d.path().join("base"), d.path().join("agents"));
    std::fs::create_dir_all(&base).unwrap();
    std::fs::create_dir_all(&studio).unwrap();
    let file = |name: &str, desc: &str| format!("---\nname: {name}\ndescription: {desc}\n---\n\nBody.\n");
    for stage in StageKind::ALL { for id in default_agents(stage) { std::fs::write(base.join(format!("{id}.md")), file(id, "A bundled agent.")).unwrap(); } }
    std::fs::write(base.join("sales-coach.md"), file("Sales Coach", "Coaches sales reps. Use for call reviews.")).unwrap();
    std::fs::write(base.join("sales-engineer.md"), file("Sales Engineer", "Runs demos. Use for POC plans.")).unwrap();
    std::fs::write(base.join("zk-steward.md"), file("ZK Steward", "Keeps notes.")).unwrap();
    std::fs::write(studio.join("my-critic.md"), file("My Critic", "Finds weak points.")).unwrap();
    (d, AgentCatalog::load(&base, &studio).unwrap())
}

#[test]
fn counts_and_used_in() {
    let (_d, catalog) = catalog();
    let mut studio = StudioConfig::default();
    studio.agents.off.insert("sales-coach".into());
    let mut acme = ProjectConfig::new("Acme CRM", "Acme Ltd", Track::Fixed);
    acme.agents.get_mut("01-discuss").unwrap().push(AgentRef { agent: "my-critic".into(), backend: BackendKind::Claude, model: None });
    let projects = [acme];
    let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &projects, fixed: &[] };
    assert_eq!(m.counts(), AgentCounts { total: catalog.agents.len(), yours: 1, off: 1 });
    let lead: Vec<String> = m.used_in("specialized-master-plan-architect").iter().map(UsedIn::text).collect();
    assert_eq!(lead, ["New projects · Discuss (lead)", "Acme CRM · Discuss (lead)"]);
    assert_eq!(m.used_in("my-critic").iter().map(UsedIn::text).collect::<Vec<_>>(), ["Acme CRM · Discuss"]);
    assert!(m.used_in("zk-steward").is_empty());
    // "engineering-code-reviewer" is in 2 stages of each place.
    assert_eq!(m.used_in("engineering-code-reviewer").len(), 4);
    assert_eq!(m.can_turn_off("zk-steward"), Ok(()));
    assert_eq!(m.can_turn_off("my-critic"), Err("Acme CRM · Discuss".to_string()));
}

#[test]
fn groups_filters_and_search() {
    let (_d, catalog) = catalog();
    let mut studio = StudioConfig::default();
    studio.agents.off.insert("sales-coach".into());
    let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &[], fixed: &[] };
    let all = m.groups(AgentFilter::All, "");
    let labels: Vec<&str> = all.iter().map(|g| g.label.as_str()).collect();
    assert_eq!(labels.last(), Some(&"Other"));
    assert!(labels[..labels.len() - 1].is_sorted());
    let sales = all.iter().find(|g| g.group == "sales").unwrap();
    assert_eq!((sales.total, sales.on), (2, 1));
    assert_eq!(sales.rows.iter().map(|r| (r.name.as_str(), r.off)).collect::<Vec<_>>(), [("Sales Coach", true), ("Sales Engineer", false)]);
    let off = m.groups(AgentFilter::Off, "");
    assert_eq!(off.len(), 1);
    assert_eq!((off[0].total, off[0].rows.len()), (2, 1));
    let yours = m.groups(AgentFilter::Yours, "");
    assert_eq!(yours.iter().flat_map(|g| &g.rows).map(|r| r.id.as_str()).collect::<Vec<_>>(), ["my-critic"]);
    assert!(m.groups(AgentFilter::InUse, "").iter().flat_map(|g| &g.rows).all(|r| !r.used_in.is_empty()));
    // Search: every word, any case, in name, id or description.
    let ids = |q: &str| m.groups(AgentFilter::All, q).iter().flat_map(|g| g.rows.clone()).map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(ids("SALES demos"), ["sales-engineer"]);
    assert_eq!(ids("zk-stew"), ["zk-steward"]);
    assert_eq!(ids("weak POINTS"), ["my-critic"]);
    assert!(ids("no such agent").is_empty());
    assert_eq!(ids("  "), ids(""));
}

#[test]
fn group_switch_skips_agents_in_use_and_stage_rows_show_problems() {
    let (_d, catalog) = catalog();
    let mut studio = StudioConfig::default();
    studio.stages.insert("06-ship".into(), StageDefaults { agents: vec!["sales-engineer".into(), "gone".into()], ..Default::default() });
    let mut acme = ProjectConfig::new("Acme CRM", "Acme Ltd", Track::Fixed);
    acme.agents.insert("03-prototype".into(), vec![AgentRef { agent: "gone".into(), backend: BackendKind::Claude, model: None }]);
    let projects = [acme];
    let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &projects, fixed: &[] };
    assert_eq!(m.group_switch_off("sales"), ["sales-coach"]); // sales-engineer is the lead of Ship for new projects
    let new = m.stage_rows(None);
    assert_eq!(new.len(), 6);
    assert_eq!(new[5].0, StageKind::Ship);
    assert_eq!(new[5].1, [StageAgent { id: "sales-engineer".into(), name: "Sales Engineer".into(), lead: true, exists: true, off: false, fixed: false }]);
    let rows = m.stage_rows(Some("acme-crm"));
    assert_eq!(rows[2].1, [StageAgent { id: "gone".into(), name: "gone".into(), lead: true, exists: false, off: false, fixed: false }]);
    assert!(m.stage_rows(Some("no-such-project")).iter().all(|(_, a)| a.is_empty()));
}

#[test]
fn fixed_agents_count_as_in_use() {
    let (_d, catalog) = catalog();
    let studio = StudioConfig::default();
    let fixed = [(StageKind::Discuss, "zk-steward"), (StageKind::Discuss, "product-manager")];
    let m = AgentsModel { catalog: &catalog, studio: &studio, projects: &[], fixed: &fixed };
    assert_eq!(m.used_in("zk-steward").iter().map(UsedIn::text).collect::<Vec<_>>(), ["Built in · Discuss"]);
    assert_eq!(m.can_turn_off("zk-steward"), Err("Built in · Discuss".to_string()));
    assert!(!m.group_switch_off("other").contains(&"zk-steward".to_string()));
    let discuss = &m.stage_rows(None)[0].1;
    // "product-manager" is in the Discuss list already: its row is marked, and no second row is added.
    assert_eq!(discuss.iter().filter(|a| a.id == "product-manager").map(|a| (a.fixed, a.lead)).collect::<Vec<_>>(), [(true, false)]);
    assert_eq!(discuss.last().unwrap(), &StageAgent { id: "zk-steward".into(), name: "ZK Steward".into(), lead: false, exists: true, off: false, fixed: true });
    assert_eq!(m.used_in("product-manager").iter().map(UsedIn::text).collect::<Vec<_>>(), ["Built in · Discuss", "New projects · Discuss"]);
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-app agents_model`
Expected: the build fails, because `agents_model` does not exist.

- [ ] **Step 3: Implement** the model as plain functions over the 3 borrowed inputs. No caching.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-app agents_model && cargo clippy -p sdp-app --all-targets -- -D warnings && cargo fmt --check`
Expected: 4 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app/src/shell/agents_model.rs crates/sdp-app/src/shell/mod.rs
git commit -m "feat(app): rows, filters, search and used-in for the Agents page"
```

---

### Task 10: The one shortcuts table (`sdp-app::shell::shortcuts`)

**Files:**
- Create: `crates/sdp-app/src/shell/shortcuts.rs`
- Modify: `crates/sdp-app/src/shell/mod.rs` (add `pub mod shortcuts;`)

**Interfaces:**
- Produces:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShortcutId { Settings, MuteNotifications, Hide, Quit, NewProject, PushToTeam, Home, Office, Agents, CommandPalette, NextStage, PrevStage, RightPanel, KeyboardShortcuts, SendMessage }
#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum ShortcutGroup { General, GoTo, Stage, Chat }
impl ShortcutGroup { pub const ALL: [ShortcutGroup; 4]; pub fn label(self) -> &'static str; } // "General", "Go to", "Stage", "Chat"

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut { pub id: ShortcutId, pub keys: Option<&'static str>, pub label: &'static str, pub group: ShortcutGroup }

pub const SHORTCUTS: &[Shortcut];
pub fn shortcut(id: ShortcutId) -> &'static Shortcut;
/// "cmd-shift-m" -> "⌘⇧M", "cmd-enter" -> "⌘↩", "cmd-," -> "⌘,".
pub fn display_keys(keys: &str) -> String;
```

The table (the keys are GPUI keystrokes):

| Id | Keys | Label | Group |
|---|---|---|---|
| `Settings` | `cmd-,` | Settings | General |
| `MuteNotifications` | `cmd-shift-m` | Mute notifications | General |
| `CommandPalette` | `cmd-k` | Command palette | General |
| `KeyboardShortcuts` | `cmd-/` | Keyboard shortcuts | General |
| `NewProject` | `cmd-n` | New project | General |
| `PushToTeam` | none | Push to team | General |
| `Hide` | `cmd-h` | Hide AI-SDP | General |
| `Quit` | `cmd-q` | Quit AI-SDP | General |
| `Home` | `cmd-1` | Home | GoTo |
| `Office` | `cmd-2` | Office | GoTo |
| `Agents` | `cmd-3` | Agents | GoTo |
| `NextStage` | `cmd-]` | Next stage | Stage |
| `PrevStage` | `cmd-[` | Previous stage | Stage |
| `RightPanel` | `cmd-i` | Right panel | Stage |
| `SendMessage` | `cmd-enter` | Send the message | Chat |

`display_keys`: split at `-`; `cmd` → `⌘`, `shift` → `⇧`, `alt` → `⌥`, `ctrl` → `⌃`, `enter` → `↩`; a single letter becomes upper case; every other key stays. The order of the output is `⌃⌥⇧⌘` then the key. A key that is itself `-` (as in `cmd--`) stays `-`.

- [ ] **Step 1: Write the failing tests** in `shortcuts.rs`

```rust
#[test]
fn every_id_once_and_no_key_twice() {
    use std::collections::HashSet;
    let ids: HashSet<ShortcutId> = SHORTCUTS.iter().map(|s| s.id).collect();
    assert_eq!((ids.len(), SHORTCUTS.len()), (15, 15));
    let keys: Vec<&str> = SHORTCUTS.iter().filter_map(|s| s.keys).collect();
    assert_eq!(keys.iter().collect::<HashSet<_>>().len(), keys.len(), "a key is used twice");
    assert_eq!(keys.len(), 14);
    assert_eq!((shortcut(ShortcutId::Office).keys, shortcut(ShortcutId::Agents).keys), (Some("cmd-2"), Some("cmd-3")));
    for g in ShortcutGroup::ALL { assert!(SHORTCUTS.iter().any(|s| s.group == g), "{g:?} is empty"); }
    assert_eq!(shortcut(ShortcutId::Settings).keys, Some("cmd-,"));
    assert_eq!(shortcut(ShortcutId::PushToTeam).keys, None);
    assert_eq!(ShortcutGroup::ALL.map(ShortcutGroup::label), ["General", "Go to", "Stage", "Chat"]);
}

#[test]
fn keys_for_display() {
    assert_eq!(display_keys("cmd-,"), "⌘,");
    assert_eq!(display_keys("cmd-shift-m"), "⇧⌘M");
    assert_eq!(display_keys("cmd-enter"), "⌘↩");
    assert_eq!(display_keys("cmd-]"), "⌘]");
    assert_eq!(display_keys("ctrl-alt-shift-cmd-k"), "⌃⌥⇧⌘K");
    assert_eq!(display_keys("cmd--"), "⌘-");
    assert_eq!(display_keys("cmd-1"), "⌘1");
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-app shortcuts`
Expected: the build fails, because `shortcuts` does not exist.

- [ ] **Step 3: Implement** the table as a `const` slice in the order of the table above.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-app shortcuts && cargo clippy -p sdp-app --all-targets -- -D warnings && cargo fmt --check`
Expected: 2 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app/src/shell/shortcuts.rs crates/sdp-app/src/shell/mod.rs
git commit -m "feat(app): one table for every keyboard shortcut"
```

---

### Task 11: Icon set

**Files:**
- Create: `crates/sdp-app/assets/icon/background.svg`, `foreground.svg`, `foreground-small.svg`, `AppIcon.icns`, `scripts/make-icon.sh`

**Interfaces:**
- Consumes: the chosen logo, concept A on the green plate: `docs/design/logo/icon-bg-green.svg`, `icon-a-fg-green.svg`, and the small form inside `icon-a-green-small.svg`.
- Produces: `crates/sdp-app/assets/icon/AppIcon.icns` with the 10 pictures of a macOS icon set. `scripts/make-icon.sh [--style full|classic]` rebuilds it. The default style is `full`.

Rules:
- `background.svg` is a copy of `icon-bg-green.svg`. `foreground.svg` is a copy of `icon-a-fg-green.svg`. `foreground-small.svg` has the same 1024 view box and holds only the mark group of `icon-a-green-small.svg` (the `<g transform="translate(131.98 145.9) scale(15.54)">` with its path and circle). Keep the `<title>` elements. No other text in the files.
- Style `full`: a square 1024 px picture, the background on all of it and the foreground on top. macOS 26 and later cut the rounded shape themselves.
- Style `classic`: the picture of `docs/design/logo/icon-a-green.svg`: the rounded body of 824 px with its shadow on a clear 1024 px canvas. The script builds it from the same 3 layer files and the body path, clip and shadow filter of that file. It does not read `docs/`.
- Sizes: 16, 32, 64, 128, 256, 512 and 1024 px, made with `rsvg-convert -w <n> -h <n>`. The 16 and 32 px pictures use `foreground-small.svg`. The others use `foreground.svg`.
- Icon set names: `icon_16x16.png` (16), `icon_16x16@2x.png` (32), `icon_32x32.png` (32), `icon_32x32@2x.png` (64), `icon_128x128.png` (128), `icon_128x128@2x.png` (256), `icon_256x256.png` (256), `icon_256x256@2x.png` (512), `icon_512x512.png` (512), `icon_512x512@2x.png` (1024).
- The script works in a temp folder (`mktemp -d`), removes it at exit, uses `set -euo pipefail`, and stops with a clear message when `rsvg-convert` or `iconutil` is missing (`brew install librsvg`).

- [ ] **Step 1: Write the check first.** Add to the end of `scripts/make-icon.sh` a self-check that runs after the build: it unpacks the new file with `iconutil -c iconset` into the temp folder and fails unless the 10 names exist and `sips -g pixelWidth` gives 16, 32, 32, 64, 128, 256, 256, 512, 512 and 1024. Write this check and the argument handling before the build steps, and run the script.

Run: `bash scripts/make-icon.sh`
Expected: it fails with the message of the check, because nothing builds the file yet.

- [ ] **Step 2: Write the 3 layer files and the build steps.**

- [ ] **Step 3: Run the script for both styles**

Run: `bash scripts/make-icon.sh --style classic && bash scripts/make-icon.sh --style full && ls -la crates/sdp-app/assets/icon/`
Expected: each run ends with `AppIcon.icns: 10 pictures, ok`. The folder has the 3 SVG files and `AppIcon.icns`.

- [ ] **Step 4: Look at the result.** Make a 256 px PNG of each style in a temp folder with `sips -s format png --resampleWidth 256 <icns> --out <png>` and read both pictures. The mark is centered, the plate is green `#0F6B5C`, the ring and the dot are paper white, and nothing is cut.

- [ ] **Step 5: Commit** (the committed `AppIcon.icns` is the `full` style)

```bash
git add scripts/make-icon.sh crates/sdp-app/assets/icon
git commit -m "build: app icon layers, icon set and the script that makes it"
```

---

### Task 12: The `.app` bundle and the bundle checks

**Files:**
- Create: `scripts/bundle-macos.sh`

**Interfaces:**
- Consumes: `crates/sdp-app/assets/icon/AppIcon.icns` (Task 11), the binary `sdp-app`.
- Produces: `scripts/bundle-macos.sh [--debug] [--out <dir>] [--no-build]` makes `<dir>/AI-SDP.app`. The default `<dir>` is `target/release/bundle` (`target/debug/bundle` with `--debug`). Part 2 documents it in `README.md`.

Rules (spec §10.8):
- Steps of the script: build (`cargo build --release -p sdp-app`, or the debug profile with `--debug`; skipped with `--no-build`); remove the old bundle; make `Contents/MacOS` and `Contents/Resources`; copy the binary to `Contents/MacOS/sdp-app` and the icon to `Contents/Resources/AppIcon.icns`; write `Contents/Info.plist`; `plutil -lint`; sign; verify; print the result.
- `Info.plist` keys: `CFBundleIdentifier` `com.fleapo.ai-sdp`; `CFBundleName` and `CFBundleDisplayName` `AI-SDP`; `CFBundleExecutable` `sdp-app`; `CFBundleIconFile` `AppIcon`; `CFBundlePackageType` `APPL`; `CFBundleInfoDictionaryVersion` `6.0`; `CFBundleShortVersionString` and `CFBundleVersion` = the workspace version, read with `cargo metadata --no-deps --format-version 1`; `LSMinimumSystemVersion` = the `minos` value of the binary (read with `vtool -show-build` or `otool -l`); `NSHighResolutionCapable` true; `NSPrincipalClass` `NSApplication`; `LSApplicationCategoryType` `public.app-category.developer-tools`.
- Sign: `codesign --force --sign "${SDP_SIGN_ID:--}" --identifier com.fleapo.ai-sdp <app>`. With no `SDP_SIGN_ID` this is an ad-hoc signature. Verify: `codesign --verify --strict <app>`.
- The script never copies the app to `/Applications` and never changes a system setting.
- The last lines that the script prints are exactly these, with the real path:

```
Built: <path>/AI-SDP.app
To open it the first time: right-click the app in Finder, choose Open, then Open.
To install it: drag AI-SDP.app into the Applications folder.
To sign and notarize it later (needs an Apple Developer ID): SDP_SIGN_ID="Developer ID Application: <name>" scripts/bundle-macos.sh, then xcrun notarytool submit.
```

- [ ] **Step 1: Write the check first.** Write `scripts/bundle-macos.sh` with the argument handling and a final self-check, and no build steps. The self-check fails unless: `plutil -lint` passes; `/usr/libexec/PlistBuddy -c "Print :CFBundleIdentifier"` gives `com.fleapo.ai-sdp`; `Print :CFBundleShortVersionString` gives the workspace version; the files `Contents/MacOS/sdp-app` (executable) and `Contents/Resources/AppIcon.icns` exist; `codesign --verify --strict` passes.

Run: `bash scripts/bundle-macos.sh --debug --no-build`
Expected: it fails with the message of the self-check.

- [ ] **Step 2: Write the build steps.**

- [ ] **Step 3: Build the debug bundle and the release bundle**

Run: `bash scripts/bundle-macos.sh --debug && bash scripts/bundle-macos.sh`
Expected: each run ends with the 4 lines above. `codesign -dv target/release/bundle/AI-SDP.app 2>&1 | grep Identifier` prints `Identifier=com.fleapo.ai-sdp`. A second run of the same command also passes.

- [ ] **Step 4: Start the bundled app in a scratch home and stop it.** This proves that the binary starts from the bundle and that macOS knows its bundle id. Never start it with the real home folder.

```bash
SCRATCH="$(mktemp -d)"; HOME="$SCRATCH" target/release/bundle/AI-SDP.app/Contents/MacOS/sdp-app & APP_PID=$!
sleep 4; lsappinfo info -only bundleID -app "$APP_PID" || true; kill "$APP_PID"; rm -rf "$SCRATCH"
```

Expected: `lsappinfo` prints `"CFBundleIdentifier"="com.fleapo.ai-sdp"`. Report it in the task report if it prints something else. Do not click anything in the window.

- [ ] **Step 5: Look at the icon as macOS draws it.** For the `full` style and for the `classic` style: make the icon (`bash scripts/make-icon.sh --style <style>`), build a bundle with `--debug --no-build --out <temp folder>/<style>`, and write the icon that the system shows for the bundle to a PNG. Save this file as `<temp folder>/icon.swift` and run `swift <temp folder>/icon.swift <temp folder>/<style>/AI-SDP.app <temp folder>/<style>.png`:

```swift
import AppKit
let args = CommandLine.arguments
let icon = NSWorkspace.shared.icon(forFile: args[1])
icon.size = NSSize(width: 512, height: 512)
let rep = NSBitmapImageRep(data: icon.tiffRepresentation!)!
try! rep.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[2]))
```

Read both PNG files. Choose the style that shows the green plate with the rounded shape of other macOS 27 icons and with no grey plate around it. If the choice is `classic`, make `classic` the default style of `scripts/make-icon.sh`. Run `bash scripts/make-icon.sh` with the default style at the end, so the committed `AppIcon.icns` is the chosen style. Write in the task report which style was chosen and what each picture showed.

- [ ] **Step 6: Commit**

```bash
git add scripts/bundle-macos.sh scripts/make-icon.sh crates/sdp-app/assets/icon/AppIcon.icns
git commit -m "build: script that makes the signed AI-SDP.app bundle"
```

---

### Task 13: Find programs when the PATH is short (`sdp-app::shell::programs`)

An app that starts from Finder or the Dock gets the PATH `/usr/bin:/bin:/usr/sbin:/sbin`. The `claude` program is then not found. The app searches a fixed list of folders. It never runs the login shell or a shell file: that would give each run every secret that the shell exports.

**Files:**
- Create: `crates/sdp-app/src/shell/programs.rs`
- Modify: `crates/sdp-app/src/shell/mod.rs` (add `pub mod programs;`)

**Interfaces:**
- Produces:

```rust
/// Folders where a program can be when the PATH is short, in search order.
pub fn extra_dirs(home: &Path) -> Vec<PathBuf>;
/// The first file with this name that can run: in the folders of `path_var`, then in `extra`.
pub fn find_program(name: &str, path_var: Option<&OsStr>, extra: &[PathBuf]) -> Option<PathBuf>;
/// A value of the settings: a full path is used as it is when it can run; a plain name is searched.
pub fn resolve_program(setting: &str, path_var: Option<&OsStr>, extra: &[PathBuf]) -> Option<PathBuf>;
/// `path_var`, then each folder of `extra` that exists and is not in it yet.
pub fn run_path(path_var: Option<&OsStr>, extra: &[PathBuf]) -> OsString;
```

`extra_dirs(home)` is, in this order: `<home>/.local/bin`, `<home>/.claude/local`, `/opt/homebrew/bin`, `/usr/local/bin`, `<home>/.npm-global/bin`, `<home>/.bun/bin`, `<home>/.volta/bin`, `<home>/.cargo/bin`, `/usr/bin`, `/bin`.

A file can run when it is a file (after links are followed) and has an execute bit. `find_program` returns `None` for an empty name and for a name with a `/`. Part 2 of the plan calls `run_path` once at the start of `main` and `resolve_program` for the `claude_program` setting.

- [ ] **Step 1: Write the failing tests** in `programs.rs`

```rust
use std::os::unix::fs::PermissionsExt;
fn exe(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let p = dir.join(name);
    std::fs::write(&p, "#!/bin/sh\n").unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

#[test]
fn the_path_wins_then_the_extra_folders_in_order() {
    let d = tempfile::tempdir().unwrap();
    let (a, b, c) = (d.path().join("a"), d.path().join("b"), d.path().join("c"));
    std::fs::create_dir_all(&a).unwrap();
    let (in_b, in_c) = (exe(&b, "tool"), exe(&c, "tool"));
    let path = std::env::join_paths([&a, &c]).unwrap();
    assert_eq!(find_program("tool", Some(&path), &[b.clone()]), Some(in_c));
    assert_eq!(find_program("tool", Some(OsStr::new("")), &[b.clone(), c.clone()]), Some(in_b.clone()));
    assert_eq!(find_program("tool", None, &[a.clone()]), None);
    // A file that cannot run and a folder with the name do not count.
    std::fs::write(a.join("tool"), "x").unwrap();
    std::fs::set_permissions(a.join("tool"), std::fs::Permissions::from_mode(0o644)).unwrap();
    std::fs::create_dir_all(d.path().join("e/tool")).unwrap();
    assert_eq!(find_program("tool", None, &[a.clone(), d.path().join("e"), b.clone()]), Some(in_b));
    // A name with a folder part is not searched.
    assert_eq!(find_program("../b/tool", None, &[a.clone()]), None);
    assert_eq!(find_program("", None, &[b]), None);
}

#[test]
fn a_setting_is_a_full_path_or_a_name() {
    let d = tempfile::tempdir().unwrap();
    let b = d.path().join("b");
    let in_b = exe(&b, "tool");
    assert_eq!(resolve_program(in_b.to_str().unwrap(), None, &[]), Some(in_b.clone()));
    assert_eq!(resolve_program(" tool ", None, &[b.clone()]), Some(in_b));
    assert_eq!(resolve_program("/no/such/tool", None, &[b.clone()]), None); // a full path is not searched
    assert_eq!(resolve_program("", None, &[b]), None);
}

#[test]
fn run_path_adds_only_folders_that_exist_once() {
    let d = tempfile::tempdir().unwrap();
    let (a, b, missing) = (d.path().join("a"), d.path().join("b"), d.path().join("missing"));
    std::fs::create_dir_all(&a).unwrap();
    std::fs::create_dir_all(&b).unwrap();
    let path = std::env::join_paths([&a]).unwrap();
    let out = run_path(Some(&path), &[a.clone(), b.clone(), missing, b.clone()]);
    assert_eq!(std::env::split_paths(&out).collect::<Vec<_>>(), [a, b.clone()]);
    assert_eq!(std::env::split_paths(&run_path(None, &[b.clone()])).collect::<Vec<_>>(), [b]);
}

#[test]
fn extra_folders_start_in_the_home_folder() {
    let dirs = extra_dirs(Path::new("/Users/someone"));
    assert_eq!(dirs[0], Path::new("/Users/someone/.local/bin"));
    assert_eq!(dirs.len(), 10);
    assert!(dirs.contains(&PathBuf::from("/opt/homebrew/bin")) && dirs.contains(&PathBuf::from("/usr/local/bin")));
    assert!(dirs.iter().all(|d| d.is_absolute()));
}
```

- [ ] **Step 2: Run the tests to see them fail**

Run: `cargo test -p sdp-app programs`
Expected: the build fails, because `programs` does not exist.

- [ ] **Step 3: Implement** with `std::env::split_paths` and `std::env::join_paths`.

- [ ] **Step 4: Run the tests to see them pass**

Run: `cargo test -p sdp-app programs && cargo clippy -p sdp-app --all-targets -- -D warnings && cargo fmt --check`
Expected: 4 tests pass, no warnings.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app/src/shell/programs.rs crates/sdp-app/src/shell/mod.rs
git commit -m "feat(app): find the CLI in fixed folders when the PATH is short"
```
