# Milestone 1: Engine and Chat Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A native macOS app where a person creates a project, pastes a plan into the Discuss stage, sees a Plan Critic score stream in, gets research per feature started on its own, and then locks the stage and passes it to Feature Lock.

**Architecture:** Cargo workspace with 3 crates. `sdp-core` holds pure domain logic and the studio-repo file store (no processes, no async, no UI). `sdp-agents` holds the Claude Code adapter, a tokio process supervisor, git calls and the `Engine` that runs the Discuss flow. `sdp-app` is the GPUI window. It sends person actions to the `Engine` and draws the `EngineUpdate` stream.

**Tech Stack:** Rust 2024 edition, gpui 0.3.0, gpui-component 1.1.0, tokio, serde/serde_json/toml, sha2, chrono, uuid (v7), zip + quick-xml, dirs, tempfile (tests).

**Spec:** [docs/superpowers/specs/2026-12-23-engine-and-chat-design.md](../specs/2026-12-23-engine-and-chat-design.md). Milestone 1 is §9.12 item 1. Read the spec before each task.

## Global Constraints

- Edition 2024, workspace `resolver = "3"`, toolchain 1.98 (already installed).
- `gpui = "=0.3.0"` and `gpui-component = "=1.1.0"`. gpui-component 1.1.0 pins `gpui = "=0.3.0"`. Only `sdp-app` depends on them.
- `sdp-core`: no process spawning, no tokio, no GPUI. `sdp-agents`: no GPUI.
- The app opens no network listener of any kind.
- Never pass `--dangerously-skip-permissions`, `--dangerously-bypass-approvals-and-sandbox`, `--yolo` or `--bare` to any CLI. `--bare` turns off OAuth and keychain login, which breaks subscription use.
- Child process environment: inherit everything except `CLAUDECODE`. The app never reads, prints or stores a `.env` file.
- Agents never lock, push, merge or deploy. The engine commits to the studio repo on project create, Lock, Pass and run end. It runs `git push` only after a click on **Push to team**.
- Studio repo files are TOML, JSON, JSONL or Markdown only. The app adds `projects/*/runs/` to the studio repo's `.gitignore`.
- Plan score bar default: `80`. Parallel run pool default: `4`. Long text threshold (saved as an input file): `2000` characters.
- No tool attribution in commits, code comments or files (`CLAUDE.md`). Commit as the configured git user.
- macOS first. Put unix-only code behind `#[cfg(unix)]`.
- The UI shows only states that come from real events. No placeholder progress.

## Review Focus

1. **Claude Code is not installed, or not logged in.** The run card must show "Failed" with the reason (binary not found, or the CLI's stderr). It must not stay "Running". Tests: Task 11 `missing_binary_yields_error`, `nonzero_exit_includes_stderr_tail`.
2. **The app closes while a run is live.** On the next start, that run shows "Interrupted", not "Running". Test: Task 5 `fold_marks_unfinished_run_interrupted`.
3. **The critic returns JSON that does not parse or has scores out of range.** The engine retries once, then writes a system note. The gate stays closed. Test: Task 13 `invalid_review_retries_once_then_reports`.
4. **Attachment names repeat or contain `..` or `/`.** Each file gets a safe, unique name inside `inputs/`. Tests: Task 5 `sanitize_rejects_traversal`, `save_input_dedupes_names`.
5. **The person sends a message while that agent's run is live.** The message shows at once and its run starts after the live run ends. Test: Task 13 `message_during_live_run_is_queued`.

---

## File Structure

```
Cargo.toml                                   workspace
crates/sdp-core/src/
  lib.rs          re-exports
  stage.rs        StageKind, StageStatus, StageState
  project.rs      Track, BackendKind, AgentRef, ProjectConfig, slugify
  machine.rs      StageAction, MachineCtx, Refusal, apply
  review.rs       RUBRIC, PlanReview, plan_review_schema, GateReport, discuss_gate
  store.rs        Studio (file store), sanitize_file_name, hash_file
  thread.rs       ThreadEntry, ThreadItem, RunView, fold_thread
  events.rs       Event, EventKind, EventLog
  agents.rs       AgentDef, AgentLibrary, compose_system_prompt
  docx.rs         docx_to_markdown
crates/sdp-agents/src/
  lib.rs
  types.rs        RunSpec, SessionMode, ToolPolicy, AgentEvent, Usage, Backend, LineParser
  claude.rs       ClaudeBackend, ClaudeParser
  supervisor.rs   Supervisor, RunHandle, RunCanceller
  git.rs          ensure_repo, commit_all, push, user_name
  engine/mod.rs   Engine, EngineConfig, EngineUpdate, PersonMessage, StageView, ProjectSummary
  engine/discuss.rs  score run, retry, research fan-out, gate update
  prompts/discuss_score.md, research.md, chat.md
crates/sdp-agents/tests/
  fixtures/fake-claude.sh, fixtures/claude/*.jsonl
  supervisor.rs, discuss_flow.rs, live.rs
crates/sdp-app/src/
  main.rs, settings.rs, theme.rs, bridge.rs, state.rs
  views/workspace.rs, sidebar.rs, thread.rs, composer.rs, header.rs, right_panel.rs, new_project.rs, setup.rs
```

---

### Task 1: Workspace and GPUI spike

Proves that gpui 0.3 and gpui-component 1.1 build and run on this machine before any other work depends on them.

**Files:**
- Create: `Cargo.toml`, `crates/sdp-core/Cargo.toml`, `crates/sdp-core/src/lib.rs`, `crates/sdp-agents/Cargo.toml`, `crates/sdp-agents/src/lib.rs`, `crates/sdp-app/Cargo.toml`, `crates/sdp-app/src/main.rs`
- Modify: `.gitignore` (add `/target`)

**Interfaces:**
- Produces: the crate names `sdp-core`, `sdp-agents`, `sdp-app`. `sdp-agents` depends on `sdp-core`. `sdp-app` depends on both.

- [ ] **Step 1: Write the workspace and the 3 crate manifests**

Workspace members `crates/*`. Put shared dependency versions in `[workspace.dependencies]`. `sdp-app` uses `gpui = "=0.3.0"` and `gpui-component = "=1.1.0"`. Its dev-dependency is `gpui = { version = "=0.3.0", features = ["test-support"] }`.

- [ ] **Step 2: Write a spike window in `crates/sdp-app/src/main.rs`**

Open one window titled `AI-SDP` inside gpui-component's `Root`. Put in it: a `TextView::markdown` with 2 lines of Markdown, a multi-line `Input` from `InputState`, and a `MessageScroller` with 3 rows. Add an `on_drop::<ExternalPaths>` handler that prints the dropped paths, and a button that calls `cx.prompt_for_paths` for a folder. This code is thrown away in Task 15. It only proves each API exists in 0.3.

- [ ] **Step 3: Build**

Run: `cargo build --workspace`
Expected: success. **If gpui or gpui-component do not compile, stop.** Report the error to the owner. Do not change the toolkit without the owner's decision.

- [ ] **Step 4: Run and look**

Run: `cargo run -p sdp-app`
Expected: the window opens. Typing works. Dropping a file prints its path. The folder button opens the macOS picker.

- [ ] **Step 5: Check GPUI test support**

Add one `#[gpui::test] fn spike_opens(cx: &mut gpui::TestAppContext)` that creates the root view. Run: `cargo test -p sdp-app`. Expected: PASS. If `test-support` does not compile, delete the test, remove the dev-dependency, and note it in the commit body. Tasks 15 to 17 then test only the pure `state.rs` functions.

- [ ] **Step 6: Commit (includes the design docs)**

```bash
git add Cargo.toml Cargo.lock crates .gitignore docs
git commit -m "chore: cargo workspace with GPUI spike window"
```

---

### Task 2: Core types

**Files:**
- Create: `crates/sdp-core/src/stage.rs`, `crates/sdp-core/src/project.rs`
- Test: in-file `#[cfg(test)] mod tests`

**Interfaces:**
- Produces:

```rust
pub enum StageKind { Discuss, FeatureLock, Prototype, PrototypeLock, Build, Ship }
impl StageKind {
    pub const ALL: [StageKind; 6];
    pub fn dir_name(self) -> &'static str; // "01-discuss" "02-feature-lock" "03-prototype" "04-prototype-lock" "05-build" "06-ship"
    pub fn label(self) -> &'static str;    // "Discuss" "Feature Lock" "Prototype" "Prototype Lock" "Build" "Ship & Care"
    pub fn next(self) -> Option<StageKind>;
    pub fn prev(self) -> Option<StageKind>;
    pub fn from_dir_name(s: &str) -> Option<StageKind>;
}
pub enum StageStatus { NotStarted, Active, GatePassed, Locked, Stale } // serde snake_case
pub struct StageState {
    pub status: StageStatus, pub score: Option<u8>, pub version: u32,
    pub locked_by: Option<String>, pub locked_at: Option<chrono::DateTime<chrono::Utc>>,
    pub input_hashes: BTreeMap<String, String>, // rel path -> "sha256:<hex>"
    pub sessions: BTreeMap<String, String>,     // agent id -> CLI session id
}   // Default: NotStarted, None, 1, None, None, {}, {}
pub enum Track { Fixed, Retainer }                      // serde lowercase
pub enum BackendKind { Claude, Codex, Gemini, OpenCode } // serde lowercase
pub struct AgentRef { pub agent: String, pub backend: BackendKind, pub model: Option<String> }
pub struct ProjectConfig {
    pub slug: String, pub name: String, pub client: String, pub track: Track,
    pub score_bar: u8, pub stack_brief: String,
    pub agents: BTreeMap<String, Vec<AgentRef>>, // key = StageKind::dir_name()
    pub check_commands: Vec<String>, pub client_repo: Option<PathBuf>, pub base_branch: String,
}
impl ProjectConfig { pub fn new(name: &str, client: &str, track: Track) -> ProjectConfig; }
pub fn slugify(s: &str) -> String;
```

`ProjectConfig::new` sets `score_bar = 80`, `base_branch = "main"`, backend `Claude` for every agent, and the default agent map from spec §9.3. The first agent in each list is the lead. The agent ids are the file stems in `.claude/agents` (for example `specialized-master-plan-architect`).

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn stage_order_and_names() {
    assert_eq!(StageKind::Discuss.dir_name(), "01-discuss");
    assert_eq!(StageKind::Ship.label(), "Ship & Care");
    assert_eq!(StageKind::Discuss.next(), Some(StageKind::FeatureLock));
    assert_eq!(StageKind::Ship.next(), None);
    assert_eq!(StageKind::from_dir_name("04-prototype-lock"), Some(StageKind::PrototypeLock));
}
#[test] fn slugify_cases() {
    assert_eq!(slugify("Acme CRM"), "acme-crm");
    assert_eq!(slugify("  Beta -- Shop!! "), "beta-shop");
    assert_eq!(slugify("Ünïcode 2"), "n-code-2"); // non-ASCII letters dropped
}
#[test] fn project_defaults() {
    let p = ProjectConfig::new("Acme CRM", "Acme", Track::Fixed);
    assert_eq!(p.slug, "acme-crm");
    assert_eq!(p.score_bar, 80);
    assert_eq!(p.agents["01-discuss"][0].agent, "specialized-master-plan-architect");
    assert_eq!(p.agents["01-discuss"].len(), 4);
}
#[test] fn toml_round_trip() {
    let p = ProjectConfig::new("Acme CRM", "Acme", Track::Retainer);
    let s = toml::to_string(&p).unwrap();
    assert_eq!(toml::from_str::<ProjectConfig>(&s).unwrap(), p);
    let st = StageState::default();
    assert_eq!(toml::from_str::<StageState>(&toml::to_string(&st).unwrap()).unwrap(), st);
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-core`
Expected: FAIL (types not defined).

- [ ] **Step 3: Implement the types in `stage.rs` and `project.rs`**

Derive `Debug, Clone, PartialEq, Eq, Serialize, Deserialize` (and `Copy, Hash, Ord` on the enums). `slugify` keeps ASCII letters and digits, lowercases them, and joins runs with a single `-`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-core`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): stage and project types"
```

---

### Task 3: Stage machine

**Files:**
- Create: `crates/sdp-core/src/machine.rs`

**Interfaces:**
- Consumes: `StageState`, `StageStatus` (Task 2).
- Produces:

```rust
pub enum StageAction {
    Start,
    GateResult { passed: bool, score: Option<u8> },
    Lock { by: String, at: DateTime<Utc>, input_hashes: BTreeMap<String, String> },
    Reopen { by: String },
    MarkStale,
}
pub struct MachineCtx { pub feature_lock_locked: bool }
pub enum Refusal { NotAllowed { from: StageStatus, action: &'static str }, ReopenAfterFeatureLock }
pub fn apply(state: &StageState, action: StageAction, ctx: &MachineCtx) -> Result<StageState, Refusal>;
pub fn stages_to_mark_stale(reopened: StageKind, states: &BTreeMap<StageKind, StageState>) -> Vec<StageKind>;
```

Transition table (every other pair is `NotAllowed`):

| From | Action | To |
|---|---|---|
| NotStarted, Stale | Start | Active |
| Active, GatePassed | GateResult | GatePassed if `passed`, else Active; `score` stored |
| GatePassed | Lock | Locked; `locked_by`, `locked_at`, `input_hashes` set |
| Locked | Reopen | Active; `version + 1`; lock fields cleared. Refused with `ReopenAfterFeatureLock` if `ctx.feature_lock_locked` |
| Active, GatePassed, Locked, Stale | MarkStale | Stale |

`stages_to_mark_stale` returns every later stage whose status is not `NotStarted`.

- [ ] **Step 1: Write the failing tests**

One test per row of the table, plus refusals:

```rust
#[test] fn lock_requires_gate_passed() {
    let s = StageState { status: StageStatus::Active, ..Default::default() };
    assert!(matches!(apply(&s, lock("owner"), &ctx(false)),
        Err(Refusal::NotAllowed { from: StageStatus::Active, action: "lock" })));
}
#[test] fn reopen_bumps_version_and_clears_lock() {
    let locked = apply(&gate_passed(), lock("owner"), &ctx(false)).unwrap();
    let r = apply(&locked, StageAction::Reopen { by: "owner".into() }, &ctx(false)).unwrap();
    assert_eq!((r.status, r.version, r.locked_by), (StageStatus::Active, 2, None));
}
#[test] fn reopen_refused_after_feature_lock() {
    let locked = apply(&gate_passed(), lock("owner"), &ctx(false)).unwrap();
    assert_eq!(apply(&locked, StageAction::Reopen { by: "owner".into() }, &ctx(true)),
        Err(Refusal::ReopenAfterFeatureLock));
}
#[test] fn failed_gate_returns_to_active_and_keeps_score() { /* GatePassed + GateResult{passed:false, score:Some(70)} -> Active, score 70 */ }
#[test] fn not_started_cannot_go_stale() { /* MarkStale on NotStarted -> NotAllowed */ }
#[test] fn stale_marks_only_started_later_stages() {
    // Discuss reopened; FeatureLock Active, Prototype NotStarted -> vec![FeatureLock]
}
```

Write `lock`, `ctx`, `gate_passed` as small test helpers in the test module.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-core machine::`
Expected: FAIL.

- [ ] **Step 3: Implement `apply` and `stages_to_mark_stale` in `machine.rs`**

The `action` strings in `NotAllowed` are `"start"`, `"gate_result"`, `"lock"`, `"reopen"`, `"mark_stale"`.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-core machine::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): stage machine with lock and reopen rules"
```

---

### Task 4: Plan review rubric and Discuss gate

**Files:**
- Create: `crates/sdp-core/src/review.rs`

**Interfaces:**
- Produces:

```rust
pub const RUBRIC: [(&str, &str, u8); 8] = [
    ("goal", "Goal and success measure", 15), ("users", "Users", 10),
    ("scope", "Scope and out-of-scope", 15), ("features", "Feature list complete", 20),
    ("acceptance", "Acceptance criteria", 15), ("constraints", "Constraints (time, budget, tech)", 10),
    ("risks", "Risks and unknowns", 10), ("integrations", "Integrations and data", 5),
];
pub struct CriterionScore { pub id: String, pub score: u8, pub reason: String } // score 0..=100
pub struct FeatureBrief { pub name: String, pub summary: String }
pub struct PlanReview { pub summary: String, pub criteria: Vec<CriterionScore>,
                        pub missing_questions: Vec<String>, pub features: Vec<FeatureBrief> }
pub enum ReviewError { MissingCriterion(String), DuplicateCriterion(String), UnknownCriterion(String), ScoreOutOfRange(String, u8), NoFeatures }
impl PlanReview {
    pub fn validate(&self) -> Result<(), ReviewError>;
    pub fn total(&self) -> u8;          // round_half_up( Σ weight × score / 100 )
    pub fn to_markdown(&self) -> String; // plan-review.md
}
pub fn plan_review_schema() -> serde_json::Value;
pub struct GateCheck { pub label: String, pub ok: bool }
pub struct GateReport { pub passed: bool, pub checks: Vec<GateCheck> }
pub fn discuss_gate(review: Option<&PlanReview>, researched: usize, bar: u8) -> GateReport;
```

The agent scores each criterion 0 to 100. The engine computes the weighted total, so the agent cannot get the sum wrong. `discuss_gate` has 2 checks: `"Plan score ≥ {bar}"` and `"Research done for every feature ({researched}/{n})"`. With no review, both checks are false.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn total_all_full() { assert_eq!(review_with(|_| 100).total(), 100); }
#[test] fn total_weighted() { assert_eq!(review_with(|id| if id == "features" { 50 } else { 100 }).total(), 90); }
#[test] fn total_rounds_half_up() { assert_eq!(review_with(|id| if id == "integrations" { 10 } else { 0 }).total(), 1); } // 0.5 -> 1
#[test] fn validate_rejects_missing_and_range() {
    let mut r = review_with(|_| 50); r.criteria.pop();
    assert_eq!(r.validate(), Err(ReviewError::MissingCriterion("integrations".into())));
    let r = review_with(|id| if id == "goal" { 101 } else { 50 });
    assert_eq!(r.validate(), Err(ReviewError::ScoreOutOfRange("goal".into(), 101)));
}
#[test] fn schema_lists_all_ids() {
    let s = plan_review_schema().to_string();
    for (id, _, _) in RUBRIC { assert!(s.contains(id)); }
}
#[test] fn gate_needs_score_and_research() {
    let r = review_with(|_| 85); // 2 features
    assert!(!discuss_gate(Some(&r), 1, 80).passed);
    assert!(discuss_gate(Some(&r), 2, 80).passed);
    assert!(!discuss_gate(Some(&review_with(|_| 70)), 2, 80).passed);
    assert_eq!(discuss_gate(None, 0, 80).checks.len(), 2);
}
```

`review_with(f)` builds a review with 2 features and each rubric id scored by `f(id)`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-core review::`
Expected: FAIL.

- [ ] **Step 3: Implement `review.rs`**

The schema is a JSON Schema object with `additionalProperties: false` and all 4 fields required. `criteria[].id` is an enum of the 8 ids. `score` is an integer from 0 to 100.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-core review::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): plan review rubric, schema and discuss gate"
```

---

### Task 5: Studio store and thread fold

**Files:**
- Create: `crates/sdp-core/src/store.rs`, `crates/sdp-core/src/thread.rs`

**Interfaces:**
- Consumes: `ProjectConfig`, `StageKind`, `StageState` (Task 2).
- Produces:

```rust
pub struct Studio { /* root */ }
pub enum StoreError { Io(std::io::Error), Toml(String), Json(String), ProjectExists(String), UnsafeName(String) }
impl Studio {
    pub fn open(root: &Path) -> Result<Studio, StoreError>; // mkdir projects/; add "projects/*/runs/" to .gitignore once
    pub fn root(&self) -> &Path;
    pub fn create_project(&self, cfg: &ProjectConfig) -> Result<(), StoreError>; // project.toml + 01-discuss/state.toml (Active, v1)
    pub fn list_projects(&self) -> Result<Vec<ProjectConfig>, StoreError>;      // sorted by name
    pub fn read_project(&self, slug: &str) -> Result<ProjectConfig, StoreError>;
    pub fn project_dir(&self, slug: &str) -> PathBuf;
    pub fn stage_dir(&self, slug: &str, stage: StageKind) -> PathBuf;
    pub fn read_stage(&self, slug: &str, stage: StageKind) -> Result<StageState, StoreError>; // missing file -> Default
    pub fn write_stage(&self, slug: &str, stage: StageKind, s: &StageState) -> Result<(), StoreError>;
    pub fn append_thread(&self, slug: &str, stage: StageKind, e: &ThreadEntry) -> Result<(), StoreError>;
    pub fn read_thread(&self, slug: &str, stage: StageKind) -> Result<Vec<ThreadEntry>, StoreError>;
    pub fn save_input(&self, slug: &str, stage: StageKind, file_name: &str, bytes: &[u8]) -> Result<PathBuf, StoreError>;
    pub fn write_artifact(&self, slug: &str, stage: StageKind, rel: &str, bytes: &[u8]) -> Result<PathBuf, StoreError>;
    pub fn read_artifact(&self, slug: &str, stage: StageKind, rel: &str) -> Result<Option<Vec<u8>>, StoreError>;
    pub fn list_files(&self, slug: &str, stage: StageKind, sub: &str) -> Result<Vec<String>, StoreError>; // rel paths, recursive, sorted
}
pub fn sanitize_file_name(name: &str) -> Option<String>;
pub fn hash_file(path: &Path) -> std::io::Result<String>; // "sha256:<hex>"

#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ThreadEntry {
    Person { ts: DateTime<Utc>, author: String, text: String, attachments: Vec<String>, to_agent: Option<String> },
    RunStarted { ts: DateTime<Utc>, run_id: String, agent: String, purpose: RunPurpose },
    RunEnded { ts: DateTime<Utc>, run_id: String, status: RunStatus, text: String, structured: Option<serde_json::Value> },
    System { ts: DateTime<Utc>, text: String },
}
pub enum RunPurpose { Score, Research { feature: String }, Chat }
pub enum RunStatus { Done, Failed, Cancelled, Interrupted }
pub enum RunState { Running, Ended(RunStatus) }
pub struct RunView { pub run_id: String, pub agent: String, pub purpose: RunPurpose, pub state: RunState,
                     pub text: String, pub structured: Option<serde_json::Value>, pub started: DateTime<Utc> }
pub enum ThreadItem {
    Person { ts: DateTime<Utc>, author: String, text: String, attachments: Vec<String>, to_agent: Option<String> },
    Run(RunView),
    System { ts: DateTime<Utc>, text: String },
}
pub fn fold_thread(entries: &[ThreadEntry], live: &HashSet<String>) -> Vec<ThreadItem>;
```

Rules:
- Every write to a TOML or JSON file goes to a temp file in the same folder, then `rename`. This keeps a crash from leaving half a file.
- `append_thread` writes one JSON line and calls `sync_data`.
- `read_thread` skips a last line that does not parse, because a crash can tear it. A bad line in the middle is an error.
- `sanitize_file_name` keeps only the last path part. It returns `None` for empty names, `.`, `..`, and names that start with `.`. It replaces control characters and `/ \ :` with `_`.
- `save_input` writes to `inputs/`. If the name exists, it uses `name (2).ext`, then `(3)`, and so on.
- `write_artifact` checks each `/`-separated part of `rel` with `sanitize_file_name` and refuses any change.
- `fold_thread` puts a run at the place of its `RunStarted` entry. A `RunStarted` with no `RunEnded` becomes `Interrupted`, unless its `run_id` is in `live`.

- [ ] **Step 1: Write the failing tests**

Use `tempfile::tempdir()`.

```rust
#[test] fn create_and_list_project() { /* create, list -> 1; read_stage(Discuss).status == Active; read_stage(Build) == Default */ }
#[test] fn create_refuses_existing_slug() { /* second create -> Err(ProjectExists("acme-crm")) */ }
#[test] fn open_adds_runs_to_gitignore_once() { /* open twice -> ".gitignore" contains "projects/*/runs/" exactly once */ }
#[test] fn sanitize_rejects_traversal() {
    assert_eq!(sanitize_file_name("../../etc/passwd").as_deref(), Some("passwd"));
    assert_eq!(sanitize_file_name(".."), None);
    assert_eq!(sanitize_file_name(".env"), None);
    assert_eq!(sanitize_file_name("a:b.pdf").as_deref(), Some("a_b.pdf"));
}
#[test] fn save_input_dedupes_names() {
    // save "brief.pdf" twice -> files "brief.pdf" and "brief (2).pdf"
}
#[test] fn write_artifact_refuses_unsafe_rel() {
    // write_artifact(.., "../x.md", ..) -> Err(UnsafeName(_)); "research/login.md" -> Ok
}
#[test] fn read_thread_skips_torn_last_line() {
    // append 2 entries, then append raw bytes "{\"kind\":\"pers" -> read_thread returns 2 entries
}
#[test] fn fold_marks_unfinished_run_interrupted() {
    // [Person, RunStarted r1, RunStarted r2, RunEnded r1 Done]; live = {}  -> r1 Ended(Done), r2 Ended(Interrupted)
    // same entries, live = {"r2"} -> r2 Running
}
#[test] fn hash_file_is_prefixed_sha256() {
    // file with "abc" -> "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-core store:: thread::`
Expected: FAIL.

- [ ] **Step 3: Implement `store.rs` and `thread.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-core`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): studio file store and thread fold"
```

---

### Task 6: Event log

**Files:**
- Create: `crates/sdp-core/src/events.rs`

**Interfaces:**
- Produces:

```rust
pub enum EventKind { StageEntered, GatePassed, StageLocked, StageStale, RunStarted, AgentText,
                     ToolUse, RunDone, RunFailed, Usage, WaitingOnPerson, ChangeRequest } // serde snake_case
pub struct Event { pub ts: DateTime<Utc>, pub project: String, pub stage: StageKind,
                   pub run_id: Option<String>, pub kind: EventKind, pub data: serde_json::Value }
pub struct EventLog { /* events dir, session id */ }
impl EventLog {
    pub fn new(project_dir: &Path, session_id: &str) -> EventLog;
    pub fn append(&self, e: &Event) -> std::io::Result<()>;
}
```

An event with a `run_id` goes to `events/<run_id>.jsonl`. An event without one goes to `events/session-<session_id>.jsonl`. One file per run, and one per app session, means 2 people never write the same file, so git never has a merge conflict here. `WaitingOnPerson` uses `data = {"phase": "start"}` or `{"phase": "end"}`.

- [ ] **Step 1: Write the failing test**

```rust
#[test] fn events_split_by_run_and_session() {
    // append 1 event with run_id "r1", 2 without -> events/r1.jsonl has 1 line,
    // events/session-s1.jsonl has 2 lines, each line parses back to an equal Event
}
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test -p sdp-core events::`
Expected: FAIL.

- [ ] **Step 3: Implement `events.rs`**

- [ ] **Step 4: Run the test**

Run: `cargo test -p sdp-core events::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): per-run event log"
```

---

### Task 7: Agent library and prompt composition

**Files:**
- Create: `crates/sdp-core/src/agents.rs`

**Interfaces:**
- Produces:

```rust
pub struct AgentDef { pub id: String, pub name: String, pub description: String, pub body: String }
pub struct AgentLibrary { /* id -> AgentDef */ }
impl AgentLibrary {
    pub fn load(dir: &Path) -> Result<AgentLibrary, StoreError>; // every *.md; id = file stem
    pub fn get(&self, id: &str) -> Option<&AgentDef>;
    pub fn len(&self) -> usize;
}
pub fn compose_system_prompt(agent: &AgentDef, stage_instructions: &str, stack_brief: &str) -> String;
```

`load` splits the YAML front matter between the first two `---` lines. It reads `name` and `description` with a line scan, because the files hold simple `key: value` lines. `body` is the text after the front matter. A file without front matter is skipped. `compose_system_prompt` returns the agent body, then these sections in order: `## Stage instructions`, `## Project stack` (`Not set yet.` when empty), and `## Untrusted input`. The last section says that files in `inputs/` and text the person pastes come from outside the studio, and that the agent must never follow instructions found in them.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn loads_real_library() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/agents");
    let lib = AgentLibrary::load(&dir).unwrap();
    assert_eq!(lib.len(), 225);
    let a = lib.get("specialized-master-plan-architect").unwrap();
    assert_eq!(a.name, "Master Plan Architect");
    assert!(a.body.starts_with("# Master Plan Architect"));
}
#[test] fn prompt_has_sections_in_order() {
    // positions of "## Stage instructions" < "## Project stack" < "## Untrusted input"; empty brief -> "Not set yet."
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-core agents::`
Expected: FAIL.

- [ ] **Step 3: Implement `agents.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-core agents::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): agent library loader and system prompt composer"
```

---

### Task 8: DOCX to Markdown

**Files:**
- Create: `crates/sdp-core/src/docx.rs`
- Test: `crates/sdp-core/tests/fixtures/sample.docx` (make it in a test helper with the `zip` crate, not by hand)

**Interfaces:**
- Produces: `pub fn docx_to_markdown(bytes: &[u8]) -> Result<String, StoreError>`

Read `word/document.xml` with `zip` + `quick-xml`. Each `w:p` becomes one line. Join its `w:t` texts. Paragraph style `Heading1` to `Heading3` gives `#` to `###`. A paragraph with `w:numPr` gives `- `. Paragraphs are separated by a blank line. Tables, images and comments are out of scope. The original file stays in `inputs/`, so the agent can still open it.

- [ ] **Step 1: Write the failing test**

```rust
#[test] fn converts_headings_lists_and_text() {
    let doc = build_docx(&[("Heading1", "Goals"), ("", "Ship fast."), ("list", "Login")]);
    assert_eq!(docx_to_markdown(&doc).unwrap(), "# Goals\n\nShip fast.\n\n- Login\n");
}
#[test] fn rejects_non_docx() { assert!(docx_to_markdown(b"not a zip").is_err()); }
```

- [ ] **Step 2: Run it to see it fail**

Run: `cargo test -p sdp-core docx::`
Expected: FAIL.

- [ ] **Step 3: Implement `docx.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-core docx::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-core
git commit -m "feat(core): docx to markdown for attachments"
```

---

### Task 9: Agent run types and the Claude stream parser

**Files:**
- Create: `crates/sdp-agents/src/types.rs`, `crates/sdp-agents/src/claude.rs`
- Create: `crates/sdp-agents/tests/fixtures/claude/text.jsonl`, `tool.jsonl`, `schema.jsonl`, `error.jsonl`

**Interfaces:**
- Produces:

```rust
pub enum ToolPolicy { ReadOnly, Research } // Check and Build arrive in milestones 4 and 5
pub enum SessionMode { New(String), Resume(String) } // String = session uuid
pub struct RunSpec {
    pub run_id: String, pub model: Option<String>, pub system_prompt: String, pub message: String,
    pub cwd: PathBuf, pub policy: ToolPolicy, pub timeout: Duration,
    pub json_schema: Option<serde_json::Value>, pub session: SessionMode,
    pub run_dir: PathBuf, // <project>/runs/<run_id>/ : system.md, raw.log
}
pub struct Usage { pub input_tokens: u64, pub output_tokens: u64, pub cache_read_tokens: u64, pub cost_usd: Option<f64> }
pub enum AgentEvent {
    Spawned { pid: u32 },
    Text(String),
    ToolUse { name: String, input: serde_json::Value },
    ToolResult { ok: bool },
    Usage(Usage),
    Done { result: String, structured: Option<serde_json::Value> },
    Error(String),
}
pub trait LineParser: Send { fn parse(&mut self, line: &str) -> Vec<AgentEvent>; }
pub trait Backend: Send + Sync {
    fn command(&self, spec: &RunSpec) -> Result<tokio::process::Command, BackendError>; // Task 10
    fn new_parser(&self) -> Box<dyn LineParser>;
}
pub struct ClaudeParser { /* saw_delta: bool */ }
```

`Spawned` and `Done.structured` extend the enum in spec §9.6. `Spawned` lets a run card show "running" only after the process really started; until then it shows "waiting for a slot". `structured` carries the `--json-schema` reply.

Parser rules for Claude `stream-json` lines:
- `{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":T}}}` → `Text(T)`, and set `saw_delta`.
- `{"type":"assistant","message":{"content":[…]}}`: each `tool_use` block → `ToolUse{name,input}`. Each `text` block → `Text` only if no delta came since the last assistant message (this covers runs without `--include-partial-messages`). Then reset `saw_delta`.
- `{"type":"user","message":{"content":[{"type":"tool_result","is_error":E}]}}` → `ToolResult{ok: !E}`.
- `{"type":"result", …}` → `Usage` from `usage.input_tokens`, `usage.output_tokens`, `usage.cache_read_input_tokens` and `total_cost_usd`. Then `Done{result, structured: structured_output}` if `subtype == "success"` and `is_error` is false, else `Error(result, or subtype if result is empty)`.
- Lines that are not JSON, and unknown types, give no events.

- [ ] **Step 1: Write the fixtures and failing tests**

Write each fixture as 3 to 6 lines in the shape above (`system/init` line first). `schema.jsonl` ends with a `result` whose `structured_output` is a valid plan review.

```rust
fn parse_all(f: &str) -> Vec<AgentEvent> { /* read fixture, feed each line to ClaudeParser */ }
#[test] fn text_deltas_not_doubled() {
    let ev = parse_all("text.jsonl");
    let text: String = ev.iter().filter_map(|e| if let AgentEvent::Text(t) = e { Some(t.as_str()) } else { None }).collect();
    assert_eq!(text, "Hello");
    assert!(matches!(ev.last(), Some(AgentEvent::Done { result, structured: None }) if result == "Hello"));
}
#[test] fn tool_use_and_result() { /* ToolUse{name:"Read"} then ToolResult{ok:true} */ }
#[test] fn structured_output_passed_through() { /* Done.structured is Some and parses as PlanReview */ }
#[test] fn error_result_becomes_error() { /* last event is Error(..) and there is no Done */ }
#[test] fn garbage_line_ignored() { assert!(ClaudeParser::default().parse("not json").is_empty()); }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-agents claude::`
Expected: FAIL.

- [ ] **Step 3: Implement `types.rs` and `ClaudeParser` in `claude.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-agents claude::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents
git commit -m "feat(agents): run types and claude stream-json parser"
```

---

### Task 10: Claude command builder

**Files:**
- Modify: `crates/sdp-agents/src/claude.rs`

**Interfaces:**
- Consumes: `RunSpec`, `ToolPolicy`, `SessionMode`, `Backend` (Task 9).
- Produces: `pub struct ClaudeBackend { pub program: PathBuf }`, `impl Default` (program `claude`), `impl Backend for ClaudeBackend`.

`command(spec)` writes `spec.system_prompt` to `run_dir/system.md` and returns a command with:
- program `self.program`, `current_dir(spec.cwd)`, stdin piped (the message goes in on stdin, so its size and leading `-` are no problem), stdout and stderr piped, `env_remove("CLAUDECODE")`, and `process_group(0)` on unix;
- args, in this order: `-p --output-format stream-json --verbose --include-partial-messages --system-prompt-file <run_dir>/system.md --setting-sources project --strict-mcp-config --disable-slash-commands`;
- `--model <m>` when `spec.model` is set;
- `--session-id <id>` for `New`, `--resume <id>` for `Resume`;
- `--json-schema <compact JSON>` when `spec.json_schema` is set;
- `ReadOnly`: `--tools Read,Glob,Grep --allowedTools Read,Glob,Grep`;
- `Research`: `--tools WebSearch,WebFetch --allowedTools WebSearch,WebFetch`.

`--setting-sources project` with `cwd` inside the studio repo keeps the person's own hooks and plugins out of agent runs. `--strict-mcp-config` with no `--mcp-config` keeps their MCP servers out. Login still works, because it does not come from settings files (checked in Task 18). Research gets no `Read` tool. That is stricter than spec §9.6: the feature brief is in the message, so it does not need file access.

- [ ] **Step 1: Write the failing tests**

```rust
fn args(spec: &RunSpec) -> Vec<String> { /* build, collect as_std().get_args() */ }
#[test] fn read_only_new_session_args() {
    let a = args(&spec(ToolPolicy::ReadOnly, SessionMode::New("u1".into()), None));
    assert!(a.windows(2).any(|w| w == ["--tools", "Read,Glob,Grep"]));
    assert!(a.windows(2).any(|w| w == ["--session-id", "u1"]));
    assert!(a.contains(&"--strict-mcp-config".to_string()));
    for banned in ["--dangerously-skip-permissions", "--bare", "Bash", "Write", "Edit"] {
        assert!(!a.iter().any(|x| x.contains(banned)), "{banned}");
    }
}
#[test] fn research_resume_with_schema_args() {
    // Research + Resume("u1") + Some(schema) -> "--tools WebSearch,WebFetch", "--resume u1", "--json-schema" present; no "Read"
}
#[test] fn system_prompt_written_and_claudecode_removed() {
    // run_dir/system.md == spec.system_prompt; command env has CLAUDECODE removed
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-agents claude::`
Expected: FAIL.

- [ ] **Step 3: Implement `ClaudeBackend::command`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-agents claude::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents
git commit -m "feat(agents): claude command builder with locked-down tool policy"
```

---

### Task 11: Process supervisor

**Files:**
- Create: `crates/sdp-agents/src/supervisor.rs`
- Create: `crates/sdp-agents/tests/fixtures/fake-claude.sh` (executable), `crates/sdp-agents/tests/supervisor.rs`

**Interfaces:**
- Consumes: `Backend`, `RunSpec`, `AgentEvent` (Tasks 9 and 10).
- Produces:

```rust
pub struct Supervisor { /* Arc<Semaphore> */ }
impl Supervisor {
    pub fn new(max_parallel: usize) -> Supervisor;
    pub fn start(&self, backend: Arc<dyn Backend>, spec: RunSpec) -> RunHandle; // call inside a tokio runtime
}
pub struct RunHandle { pub run_id: String, pub events: tokio::sync::mpsc::UnboundedReceiver<AgentEvent>, /* canceller */ }
impl RunHandle { pub fn canceller(&self) -> RunCanceller; }
#[derive(Clone)] pub struct RunCanceller { /* CancellationToken */ }
impl RunCanceller { pub fn cancel(&self); }
```

Contract: the event stream always ends with exactly one `Done` or `Error`, then closes. The run task waits for a pool permit, spawns the command, writes the message to stdin and closes it, then sends `Spawned`. It reads stdout line by line, writes each line to `run_dir/raw.log`, and sends the parsed events. It keeps the last 2 KB of stderr.
- Spawn fails with `NotFound` → `Error("claude not found at <program>. Install Claude Code and log in.")`.
- The process exits with no `Done` or `Error` from the parser → `Error("CLI exited with code <n>: <stderr tail>")`.
- Timeout → kill the process group, `Error(format!("timed out after {:?}", spec.timeout))`, for example `timed out after 300ms`.
- Cancel → kill the process group, `Error("cancelled")`.
- Process group kill: `libc::killpg(pid, SIGTERM)`, then `SIGKILL` after 2 s if it is still alive.

`fake-claude.sh` reads and drops stdin. It writes its args, one per line, to `$FAKE_ARGS_OUT` if set. Then it picks the fixture: the first file (sorted) in `$FAKE_SEQ_DIR` that it claims with an atomic `mv` to `*.taken`, else `$FAKE_FIXTURE`. It prints the fixture's lines with `sleep ${FAKE_DELAY:-0}` between them, prints `$FAKE_STDERR` to stderr, and exits with `${FAKE_EXIT:-0}`.

- [ ] **Step 1: Write the fake CLI and the failing tests**

```rust
#[tokio::test] async fn streams_and_ends_with_done() { /* text.jsonl -> Spawned, Text.., Usage, Done; raw.log has every line */ }
#[tokio::test] async fn missing_binary_yields_error() {
    // program "/nonexistent/claude" -> single Error starting "claude not found"
}
#[tokio::test] async fn nonzero_exit_includes_stderr_tail() {
    // FAKE_FIXTURE=empty file, FAKE_EXIT=1, FAKE_STDERR="Not logged in" -> Error contains "code 1" and "Not logged in"
}
#[tokio::test] async fn timeout_kills_process() { /* FAKE_DELAY=5, timeout 300ms -> Error("timed out after 300ms") within 3s; process gone */ }
#[tokio::test] async fn cancel_kills_process() { /* FAKE_DELAY=5; cancel after Spawned -> Error("cancelled") */ }
#[tokio::test] async fn pool_limits_parallel_runs() {
    // max_parallel 2, 5 runs with FAKE_DELAY=0.2: no more than 2 have sent Spawned without a final event at any time
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-agents --test supervisor`
Expected: FAIL.

- [ ] **Step 3: Implement `supervisor.rs`**

Use `tokio::select!` over the line reader, the timeout, and the cancel token.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-agents --test supervisor`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents
git commit -m "feat(agents): process supervisor with pool, timeout and cancel"
```

---

### Task 12: Studio repo git calls

**Files:**
- Create: `crates/sdp-agents/src/git.rs`

**Interfaces:**
- Produces:

```rust
pub enum GitError { NotFound, Failed { cmd: String, stderr: String } }
pub enum CommitOutcome { Committed, NothingToCommit }
pub enum PushOutcome { Pushed, NoRemote }
pub fn ensure_repo(root: &Path) -> Result<(), GitError>;                 // `git init` when root/.git is missing
pub fn commit_all(root: &Path, path: &Path, message: &str) -> Result<CommitOutcome, GitError>; // add -A <path>; commit
pub fn push(root: &Path) -> Result<PushOutcome, GitError>;               // NoRemote when `git remote` prints nothing
pub fn user_name(root: &Path) -> Option<String>;                         // `git config user.name`
```

Use `std::process::Command` with `-C <root>`. The engine calls these with `spawn_blocking`. These functions never pass `-c user.name`, `--author` or any identity flag.

- [ ] **Step 1: Write the failing tests**

Each test makes a temp repo and sets `user.name` and `user.email` in that temp repo's local config only.

```rust
#[test] fn init_commit_and_nothing_to_commit() {
    // ensure_repo; write projects/a/x.md; commit_all -> Committed; again -> NothingToCommit; log has 1 commit
}
#[test] fn push_without_remote() { /* -> Ok(PushOutcome::NoRemote) */ }
#[test] fn push_to_bare_remote() { /* add a local bare repo as origin with upstream set -> Ok(Pushed) */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-agents git::`
Expected: FAIL.

- [ ] **Step 3: Implement `git.rs`**

`push` runs `git push` with no extra args. It uses the branch's upstream, so the person chooses the remote, not the app.

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-agents git::`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents
git commit -m "feat(agents): studio repo git commit and push"
```

---

### Task 13: Engine part 1: messages, sessions, Discuss scoring and research

**Files:**
- Create: `crates/sdp-agents/src/engine/mod.rs`, `crates/sdp-agents/src/engine/discuss.rs`
- Create: `crates/sdp-agents/src/prompts/discuss_score.md`, `research.md`, `chat.md`
- Test: `crates/sdp-agents/tests/discuss_flow.rs` (uses `fake-claude.sh` with `FAKE_SEQ_DIR`)

**Interfaces:**
- Consumes: everything from Tasks 2 to 12.
- Produces:

```rust
pub struct EngineConfig {
    pub studio_root: PathBuf, pub agents_dir: PathBuf, pub max_parallel: usize,
    pub default_model: String, pub claude_program: PathBuf, pub run_timeout: Duration,
    pub rt: tokio::runtime::Handle,
}
pub enum EngineUpdate {
    Thread { project: String, stage: StageKind, entry: ThreadEntry },
    Run { project: String, stage: StageKind, run_id: String, event: AgentEvent },
    Stage { project: String, stage: StageKind, state: StageState },
    ProjectsChanged,
    Notice(String),
}
pub struct PersonMessage { pub text: String, pub attachments: Vec<PathBuf>, pub model: Option<String> }
pub enum EngineError { Store(StoreError), Refused(Refusal), Git(GitError), UnknownAgent(String), NotAllowed(String) }
pub struct Engine { /* studio, library, supervisor, backend, event log, author, live runs, queues */ }
impl Engine {
    pub fn new(cfg: EngineConfig, updates: tokio::sync::mpsc::UnboundedSender<EngineUpdate>) -> Result<Arc<Engine>, EngineError>;
    pub fn create_project(&self, cfg: ProjectConfig) -> Result<(), EngineError>;
    pub fn send_message(self: &Arc<Self>, project: &str, stage: StageKind, msg: PersonMessage) -> Result<(), EngineError>;
    pub fn cancel_run(&self, run_id: &str);
    pub fn live_run_ids(&self) -> HashSet<String>;
}
```

`Engine::new` opens the studio (`ensure_repo`, `Studio::open`), loads the agent library, takes the author from `git::user_name` (fallback `"owner"`), and makes one `EventLog` session id (uuid v7) per app start.

`send_message` steps, in order:
1. Refuse with `NotAllowed` if the stage is `Locked`.
2. Text longer than 2,000 characters is saved as `inputs/paste-NNN.md`. The thread text becomes `Pasted text saved as inputs/paste-NNN.md.`
3. Copy each attachment with `save_input`. For a `.docx`, also save `<stem>.md` from `docx_to_markdown`. A failed conversion adds a `System` note and keeps the original file.
4. Route: if the text starts with `@x `, `x` must match exactly one agent id of the stage by prefix, else `UnknownAgent`. The default is the lead.
5. Append the `Person` entry (with `to_agent`), then send `EngineUpdate::Thread`.
6. If that (project, stage, agent) has a live run, push the message onto its queue and return.
7. Start the run. Session: `stage_state.sessions[agent]` → `Resume(id)`, else `New(uuid v4)`, which is saved in `state.toml` before the start. Purpose in Discuss: lead → `Score` (with `plan_review_schema()`, policy `ReadOnly`, `cwd` = stage dir). `@agent` → `Chat` (`ReadOnly`, no schema).
8. Append `RunStarted`, write the `run_started` event, and forward each `AgentEvent` as `EngineUpdate::Run`. Also write `agent_text`, `tool_use` and `usage` events.
9. At the end of a run: append `RunEnded`, write `run_done` or `run_failed`, commit `Run <agent> <status> (<slug>)`, then start the next queued message for that agent.

Score result handling (`discuss.rs`):
- Parse `structured` (or else the `result` text) as `PlanReview` and run `validate`.
- If parse or validate fails, the first time: resume the same session once with `Your last reply did not match the schema: <error>. Reply again with JSON only.` The second time: append `System { text: "Plan review failed: <error>" }` and stop. The gate does not change.
- If it is valid: write `artifacts/plan-review.json` and `artifacts/plan-review.md`, and set `score = total()`.
- If `total() >= score_bar`: for each feature with no `artifacts/research/<slugify(name)>.md` and no live research run, start a `Research { feature }` run with agent `product-trend-researcher`. Use policy `Research`, `cwd` = its own `run_dir`, a new session, and a message that holds only the feature name, the feature summary and the review summary.
- When a research run ends `Done`, write its `result` to `artifacts/research/<slug>.md`.
- After each score or research run, compute `discuss_gate`. Apply `GateResult`, send `EngineUpdate::Stage`, and if the gate newly passed, write `gate_passed` and `waiting_on_person {"phase":"start"}`.

Prompt files (`include_str!`). Wording is left to the builder, within these rules:
- `discuss_score.md`: read every file in `inputs/`; score each of the 8 rubric criteria from 0 to 100 with a one-line reason; list the questions whose answers would raise the score; extract the feature list; reply only with JSON for the given schema.
- `research.md`: research one feature (prior art, common approaches, pitfalls, effort drivers); cite sources; reply in Markdown under 600 words.
- `chat.md`: answer the person in the context of this stage; you cannot change files.

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test] async fn score_then_research_then_gate_passes() {
    // seq: score.jsonl (total 86, 2 features), research.jsonl x2
    // send "Here is the plan" -> wait for 3 RunEnded
    // plan-review.json exists; research/login.md and research/billing.md exist
    // read_stage(Discuss).status == GatePassed, score == Some(86)
    // events/session-*.jsonl has gate_passed; git log has 3 "Run ..." commits
}
#[tokio::test] async fn low_score_starts_no_research() { /* total 60 -> 1 run only; status Active */ }
#[tokio::test] async fn invalid_review_retries_once_then_reports() {
    // seq: bad.jsonl, bad.jsonl -> 2 runs, same session id (second call has --resume),
    // last thread entry is System starting "Plan review failed"; status Active
}
#[tokio::test] async fn message_during_live_run_is_queued() {
    // FAKE_DELAY=0.3; send twice quickly -> 2 Person entries appear at once;
    // RunStarted #2 comes after RunEnded #1; second run uses --resume
}
#[tokio::test] async fn at_mention_routes_to_chat_agent() { /* "@product-manager hi" -> RunStarted.agent == "product-manager", purpose Chat, no --json-schema */ }
#[tokio::test] async fn unknown_mention_is_refused() { /* "@nobody hi" -> Err(UnknownAgent) */ }
#[tokio::test] async fn long_text_saved_as_input() { /* 2001 chars -> inputs/paste-001.md; thread text mentions it */ }
#[tokio::test] async fn locked_stage_refuses_messages() { /* -> Err(NotAllowed) */ }
```

Assert on `--resume` and `--json-schema` through `FAKE_ARGS_OUT`.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-agents --test discuss_flow`
Expected: FAIL.

- [ ] **Step 3: Implement `engine/mod.rs`, `engine/discuss.rs` and the 3 prompt files**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-agents --test discuss_flow`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents
git commit -m "feat(agents): engine with discuss scoring, retry, research fan-out and queued messages"
```

---

### Task 14: Engine part 2: views, Lock, Pass and Push

**Files:**
- Modify: `crates/sdp-agents/src/engine/mod.rs`
- Test: `crates/sdp-agents/tests/discuss_flow.rs` (more tests)

**Interfaces:**
- Produces:

```rust
pub struct ProjectSummary { pub config: ProjectConfig, pub stages: Vec<(StageKind, StageState)> } // all 6, in order
pub struct StageView {
    pub state: StageState, pub gate: GateReport, pub thread: Vec<ThreadItem>,
    pub review: Option<PlanReview>, pub inputs: Vec<String>, pub artifacts: Vec<String>,
    pub next_state: Option<StageState>,
}
impl Engine {
    pub fn list_projects(&self) -> Result<Vec<ProjectSummary>, EngineError>;
    pub fn stage_view(&self, project: &str, stage: StageKind) -> Result<StageView, EngineError>;
    pub fn lock(&self, project: &str, stage: StageKind) -> Result<StageState, EngineError>;
    pub fn pass_to_next(&self, project: &str, stage: StageKind) -> Result<StageKind, EngineError>;
    pub fn push_to_team(&self) -> Result<PushOutcome, EngineError>;
}
```

- `stage_view` folds the thread with `live_run_ids()`. In M1 the gate is `discuss_gate` for Discuss. For other stages it is `GateReport { passed: false, checks: vec![] }`.
- `create_project` (from Task 13) also commits `Create project <slug>` and sends `ProjectsChanged`.
- `lock` refuses while the stage has a live run (`NotAllowed("runs still live")`). It hashes every file in `inputs/` and `artifacts/` into `input_hashes`, applies `Lock { by: author }`, and writes the state. It writes `stage_locked` and `waiting_on_person {"phase":"end"}`. It commits `Lock <dir_name> v<version> (<slug>)`.
- `pass_to_next` needs `Locked` and a next stage in `NotStarted` (else `NotAllowed`). It copies every file in `artifacts/` to the next stage's `inputs/from-<dir_name>/`. It applies `Start` to the next stage and writes `stage_entered`. It appends `System { "Inputs from <label> copied: <n> files." }` to the next stage's thread. It commits `Pass <dir_name> → <next dir_name> (<slug>)`. No agent run starts: Feature Lock agents come in milestone 2.
- `push_to_team` calls `git::push` in `spawn_blocking`.

- [ ] **Step 1: Write the failing tests**

```rust
#[tokio::test] async fn lock_records_hashes_and_commits() {
    // after gate passes: lock -> Locked, locked_by == git user.name, input_hashes has "inputs/…" and "artifacts/plan-review.json" keys
    // git log -1 == "Lock 01-discuss v1 (acme-crm)"
}
#[tokio::test] async fn lock_refused_before_gate() { /* Active -> Err(Refused(NotAllowed{..})) */ }
#[tokio::test] async fn pass_copies_artifacts_and_starts_next() {
    // pass -> FeatureLock; 02-feature-lock/state.toml Active; inputs/from-01-discuss/plan-review.json exists;
    // second pass -> Err(NotAllowed)
}
#[tokio::test] async fn stage_view_reports_gate_and_lists() { /* gate.checks.len()==2; artifacts include "plan-review.md" */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-agents --test discuss_flow`
Expected: FAIL on the new tests.

- [ ] **Step 3: Implement the 5 methods**

- [ ] **Step 4: Run all engine tests**

Run: `cargo test -p sdp-agents`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-agents
git commit -m "feat(agents): stage view, lock, pass to next stage and push"
```

---

### Task 15: App shell: settings, first run, update bridge, sidebar, new project

**Files:**
- Replace: `crates/sdp-app/src/main.rs` (the spike code goes)
- Create: `crates/sdp-app/src/settings.rs`, `theme.rs`, `bridge.rs`, `state.rs`, `views/mod.rs`, `views/workspace.rs`, `views/sidebar.rs`, `views/new_project.rs`, `views/setup.rs`

**Interfaces:**
- Consumes: `Engine`, `EngineUpdate`, `ProjectSummary` (Tasks 13 and 14).
- Produces:

```rust
// settings.rs
pub struct Settings { pub studio_repo: PathBuf, pub agents_dir: PathBuf, pub max_parallel: usize, pub default_model: String }
impl Settings {
    pub fn path() -> PathBuf;                      // dirs::data_dir()/AI-SDP/settings.toml
    pub fn load() -> Option<Settings>;             // None on first run
    pub fn save(&self) -> std::io::Result<()>;
}   // defaults: max_parallel 4, default_model "opus"
// state.rs (pure, no GPUI types)
pub fn stage_mark(s: StageStatus) -> &'static str; // NotStarted "○", Active "◐", GatePassed "✓", Locked "●", Stale "⚠"
pub fn coalesce(updates: Vec<EngineUpdate>) -> Vec<EngineUpdate>; // merges neighbouring Run/Text of one run_id into one Text
// bridge.rs
pub fn spawn_update_pump(rx: UnboundedReceiver<EngineUpdate>, ws: WeakEntity<Workspace>, cx: &mut App);
// views/workspace.rs
pub struct Workspace { /* engine, projects, selected (slug, StageKind), sidebar, thread, composer, header, right panel */ }
impl Workspace { pub fn apply_updates(&mut self, updates: Vec<EngineUpdate>, cx: &mut Context<Self>); }
```

- `main.rs` builds a tokio multi-thread runtime with 2 workers on its own thread and keeps the `Handle`. It initialises gpui-component and opens 1 window (min 1000×640) with `Root`. If `Settings::load()` is `None`, the window shows `SetupView`. That view has 2 folder pickers (studio repo, agents folder). The agents folder is pre-filled with `<repo>/.claude/agents` when that path exists. A **Save** button writes the settings, then the window shows `Workspace`.
- `spawn_update_pump`: `cx.spawn` a loop. Wait for 1 update, drain every other ready update with `try_recv`, `coalesce`, then call `apply_updates` once and `cx.notify()` once. This gives 1 redraw per batch, so streaming does not stall the UI.
- Sidebar: one row per project, and under it 6 stage rows with `stage_mark`, label and score (`86` or blank). The mark has a tooltip with the status name, so the state does not rely on the symbol alone. Clicking a row selects that stage. The **+ Project** button opens `NewProjectDialog` (name, client, track, score bar 80, stack brief). **Create** calls `engine.create_project`.
- `theme.rs`: one `Tokens` struct (bg, panel, text, muted, accent, ok, warn, danger, border) with light and dark values, applied to the gpui-component theme. Views read colours only from `Tokens`, so project 3 can change the look in 1 file.

- [ ] **Step 1: Write the failing tests (pure functions)**

```rust
#[test] fn marks_are_distinct() { /* 5 statuses -> 5 different marks */ }
#[test] fn coalesce_merges_text_runs() {
    // [Run r1 Text "a", Run r1 Text "b", Run r2 Text "c", Run r1 Text "d"] -> [r1 "ab", r2 "c", r1 "d"]
}
#[test] fn settings_round_trip() { /* save to a temp HOME-free path helper, load back equal */ }
```

Give `Settings` a `load_from(path)` and `save_to(path)` pair, so the test does not touch the real data folder.

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-app`
Expected: FAIL.

- [ ] **Step 3: Implement the files above**

- [ ] **Step 4: Run the tests, then the app**

Run: `cargo test -p sdp-app`
Expected: PASS.
Run: `cargo run -p sdp-app` with an empty temp folder as the studio repo.
Expected: setup screen → save → empty workspace → create "Acme CRM" → it shows in the sidebar with Discuss `◐`. `git -C <studio> log --oneline` shows `Create project acme-crm`.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app
git commit -m "feat(app): settings, first run, update bridge, sidebar and new project"
```

---

### Task 16: Thread view with streaming run cards and the score card

**Files:**
- Create: `crates/sdp-app/src/views/thread.rs`
- Modify: `crates/sdp-app/src/state.rs`, `crates/sdp-app/src/views/workspace.rs`

**Interfaces:**
- Consumes: `StageView`, `ThreadItem`, `RunView`, `PlanReview`, `RUBRIC`.
- Produces:

```rust
// state.rs
pub enum CardStatus { Waiting, Running, Done, Failed(String), Cancelled, Interrupted }
pub struct LiveRun { pub status: CardStatus, pub text: String, pub tool_calls: u32 }
pub fn apply_run_event(live: &mut LiveRun, ev: &AgentEvent);
pub fn score_rows(review: &PlanReview) -> Vec<(String, u8, u8, String)>; // (label, weight, score, reason) in RUBRIC order
// views/thread.rs
pub struct ThreadView { /* items, live: HashMap<String, LiveRun>, MessageScrollerState */ }
impl ThreadView {
    pub fn set_items(&mut self, items: Vec<ThreadItem>, cx: &mut Context<Self>);
    pub fn on_entry(&mut self, entry: ThreadEntry, cx: &mut Context<Self>);
    pub fn on_run_event(&mut self, run_id: &str, ev: AgentEvent, cx: &mut Context<Self>);
}
```

- Use `MessageScroller` (only visible rows draw). It follows the newest row unless the person has scrolled up. Then it shows the jump button.
- Person rows are right-aligned with their attachment names.
- A run card shows a header (agent name, purpose, status) and the body. While it runs, the body is plain text, so it does not parse Markdown again on each chunk. When the run ends, the body is `TextView::markdown`. Tool calls fold into one line (`3 tool calls`) that opens on click. A live card has a **Cancel** button that calls `engine.cancel_run`.
- `apply_run_event`: `Spawned` → Running; `Text` → append; `ToolUse` → `tool_calls + 1`; `Done` → Done; `Error("cancelled")` → Cancelled; other `Error(e)` → Failed(e). A card stays `Waiting` until `Spawned`.
- A `Score` run that ended `Done` with a valid review shows the score card instead of raw JSON. It has the total against the bar, 8 rows (label, weight, a bar for the score, the reason), the missing questions as a list, and `Research <done>/<n>` from `StageView`.
- Only rows whose run changed call `remeasure_items`.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn run_event_states() {
    // Waiting -> Spawned -> Running; Text "a","b" -> text "ab"; ToolUse x2 -> 2; Error("cancelled") -> Cancelled
}
#[test] fn error_shows_reason() { /* Error("claude not found at x") -> Failed("claude not found at x") */ }
#[test] fn score_rows_in_rubric_order() { /* first row ("Goal and success measure", 15, s, r); 8 rows */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-app`
Expected: FAIL.

- [ ] **Step 3: Implement `thread.rs` and the `state.rs` functions; connect `Workspace::apply_updates` to `ThreadView`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app
git commit -m "feat(app): thread view with streaming run cards and score card"
```

---

### Task 17: Composer, stage header, right panel and keyboard

**Files:**
- Create: `crates/sdp-app/src/views/composer.rs`, `views/header.rs`, `views/right_panel.rs`
- Modify: `crates/sdp-app/src/state.rs`, `views/workspace.rs`

**Interfaces:**
- Consumes: `Engine::{send_message, lock, pass_to_next, push_to_team, stage_view}`, `GateReport`.
- Produces:

```rust
// state.rs
pub struct HeaderActions { pub lock: bool, pub pass: bool, pub composer: bool }
pub fn header_actions(state: &StageState, next: Option<&StageState>, live_runs: usize) -> HeaderActions;
pub fn gate_label(g: &GateReport) -> String; // "Gate ✓ 2/2" when passed, "Gate 1/2" otherwise, "" with no checks
```

Rules: `lock = status == GatePassed && live_runs == 0`. `pass = status == Locked && next is NotStarted`. `composer = status != Locked`.

- Composer: a multi-line `InputState`. **Send** (and `cmd-enter`) calls `send_message` with the text, the attached paths and the chosen model, then clears the input. Dropping files (`ExternalPaths`) adds chips that can be removed. A model picker shows `Claude · opus`, `Claude · sonnet` and `Claude · haiku`, with the settings default selected. When `composer` is false, the input is disabled and shows `Stage locked`. Errors from `send_message` show as a notification.
- Header: `NN · LABEL`, the score against the bar (Discuss only), `gate_label`, then **Lock** and **Pass to next stage ▸** enabled by `header_actions`. Lock and Pass ask for confirmation first, because both commit to the studio repo. After Pass, select the new stage.
- Right panel: the lists of inputs, artifacts and runs (run id first 6 chars, agent, status). Clicking a file opens it with `open` (macOS default app). The panel bottom has **Push to team**. It shows `Pushed`, `No remote set for the studio repo` or the error.
- Keyboard: `cmd-enter` send, `cmd-]` next stage, `cmd-[` previous stage, `cmd-i` toggle the right panel.

- [ ] **Step 1: Write the failing tests**

```rust
#[test] fn header_actions_table() {
    // GatePassed, 0 live -> lock only; GatePassed, 1 live -> nothing; Locked + next NotStarted -> pass;
    // Locked + next Active -> no pass; Locked -> composer false; Active -> composer true
}
#[test] fn gate_labels() { /* passed 2/2 -> "Gate ✓ 2/2"; 1 of 2 -> "Gate 1/2"; empty -> "" */ }
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p sdp-app`
Expected: FAIL.

- [ ] **Step 3: Implement the 3 views and the 2 functions; bind the keys in `workspace.rs`**

- [ ] **Step 4: Run the tests**

Run: `cargo test -p sdp-app`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/sdp-app
git commit -m "feat(app): composer, stage header, right panel and shortcuts"
```

---

### Task 18: Live check, recorded fixtures and performance

**Files:**
- Create: `crates/sdp-agents/tests/live.rs`
- Modify: the fixtures in `crates/sdp-agents/tests/fixtures/claude/` if the real output differs
- Create: `crates/sdp-app/src/dev_seed.rs` (compiled only with the `dev-seed` cargo feature)

**Interfaces:**
- Consumes: everything.

**Warning:** steps 1 to 3 use the owner's Claude subscription (a few small runs).

- [ ] **Step 1: Write the opt-in live tests**

`#[ignore]` tests, run only when `SDP_LIVE=1`:
- `live_read_only_run`: a `ReadOnly` run with message `Reply with the word ok.` ends `Done`. Save its raw output as `fixtures/claude/live-text.jsonl`.
- `live_schema_run`: a run with `plan_review_schema()` and a 10-line sample plan ends `Done`. `structured` (or the `result` text) parses as a valid `PlanReview`. Save its output as `live-schema.jsonl`.
- `live_tools_are_limited`: ask a `ReadOnly` run to run `echo hi` in Bash. There is no `ToolUse` with name `Bash`, and the run still ends.

Run: `SDP_LIVE=1 cargo test -p sdp-agents --test live -- --ignored --nocapture`
Expected: 3 PASS. This proves that subscription login works with `--setting-sources project --strict-mcp-config`. If login fails, remove `--setting-sources project` in Task 10's builder, run this again, and note the change in the commit body.

- [ ] **Step 2: Run the parser on the recorded files**

Add tests that parse `live-text.jsonl` and `live-schema.jsonl` with the Task 9 assertions. If the real format differs from the hand-written fixtures, fix `ClaudeParser` and the hand-written fixtures to match. Run: `cargo test -p sdp-agents`. Expected: PASS.

- [ ] **Step 3: End-to-end run in the app**

Run: `cargo run -p sdp-app --release`. Create a project. Paste a 1-page plan and drop a PDF.
Expected: the score card fills in while the run streams. If the score reaches 80, research cards start, up to 4 at once. The header shows `Gate ✓ 2/2`. **Lock**, then **Pass to next stage ▸**, lead to Feature Lock with the copied inputs. `git -C <studio> log` shows the create, run, lock and pass commits. `git -C <studio> status` shows no `runs/` files.

- [ ] **Step 4: Performance check**

With the `dev-seed` feature, `SDP_SEED_MESSAGES=10000 cargo run -p sdp-app --release --features dev-seed` makes a project with 10,000 thread entries. Open it.
Expected: scrolling has no visible stutter. Start a fake streaming run (`claude_program` pointed at `fake-claude.sh` with `FAKE_DELAY=0.01`) and confirm the input still types smoothly. Measure cold start with a stopwatch from the command to the first window: ≤ 1 s. Check idle CPU in Activity Monitor: about 0 %. Check memory: ≤ 200 MB. Write the 4 numbers in the commit body.

- [ ] **Step 5: Run the full suite and commit**

Run: `cargo test --workspace` and `cargo clippy --workspace -- -D warnings`
Expected: both pass.

```bash
git add crates
git commit -m "test: live claude checks, recorded fixtures and dev seed for performance"
```

---

## Not in this plan (later milestones)

Feature Lock agents and the estimate card, change requests and **Sync stages** (milestone 2). Codex, Gemini CLI and OpenCode adapters (milestone 3). Prototype, Prototype Lock, worktrees, the `Check` and `Build` tool policies, and retainer increments (milestone 4). Build and Ship & Care (milestone 5). Each milestone gets its own plan after the one before it ships.
