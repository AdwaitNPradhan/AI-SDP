# AI-SDP — Engine and Chat: Design

Date: 2026-12-23 · Status: draft for owner approval · Scope: project 1 of 3 (engine + chat). The 3D visualizer and the design bake-off come after this.

Related: [docs/BRIEF.md](../../BRIEF.md) (the refined brief for the whole product).

## 1. Intent

The owner runs client software projects. Today a client project takes months. The owner wants a desktop tool that moves each project through a fixed, agent-driven SDLC, with hard checkpoints, so a small team ships in days.

Two kinds of client:

- **Fixed (one-time payment):** wants the product built and handed over. One pass through six stages.
- **Retainer (monthly billing):** after the prototype is locked, the work is split into increments that ship one billing cycle at a time.

Users: first the owner alone; then the owner's organisation — developers (run stages, review agent output) and business owners/managers (read status, estimates and scope; lock stages).

## 2. Goals

1. A project moves through six stages: **Discuss → Feature Lock → Prototype → Prototype Lock → Build → Ship & Care**. Retainer projects branch into increments after Prototype Lock.
2. Each stage has a chat thread. The person pastes a plan and drops documents into it.
3. Agents do the stage work on the person's own logins: Claude Code (Claude subscription) and Codex (ChatGPT login) first; Gemini CLI and OpenCode next.
4. Each stage has a gate. **Pass to next stage** is enabled only when the gate passes.
5. **Sync stages**: when an earlier stage changes after later stages exist, the change is pushed down and each later stage shows what it must redo.
6. Every agent run and stage change is recorded as an event, so the later 3D visualizer and productivity numbers have true data.
7. Pure Rust native desktop app. Fast, secure, no open network port.

## 3. Non-goals (this project)

- The 3D visualizer (project 2; a separate Bevy window that reads this project's events).
- The awwwards / impeccable design bake-off and new 3D assets (project 3). This project ships a clean, plain theme that project 3 replaces.
- A shared team server, a client portal, billing and invoices.
- Windows and Linux builds. macOS first; the code must not block the other two.

## 4. Anti-goals (failure even if it "works")

- An agent locks a stage, merges code, deploys, or messages a client without a person's click.
- The app opens a network port, or an agent run can write outside its project folder, its worktree, or the package caches listed in §9.6.
- The UI shows activity that did not happen (fake progress, decorative motion).
- Internal data (chats, estimates, prices, scores) ends up in a client repo.
- The tool copies code, assets or the name from `agents-office` (licence: PolyForm Noncommercial plus no-rebrand and no-adaptation terms).
- Chat stutters while agents stream output.

## 5. Constraints

- **Subscriptions only work through each person's own logged-in CLI on their own machine.** So every person runs the app locally. One shared server on one login is not allowed and not built.
- Toolchain on the owner's machine (checked): Rust 1.98, Claude Code 2.1, Codex CLI 0.147, Gemini CLI 0.55, OpenCode 1.19, git 2.54, gh 2.103, Apple M4.
- Crate versions (checked on crates.io): `gpui` 0.3.0 (pre-1.0, API can change), `gpui-component` 1.1.0.
- Original code and assets only. `pixel-office` (MIT) may be read for ideas; any copied code keeps its MIT notice.
- Agent prompts come from the owner's library in `.claude/agents/*.md` (225 agents). Rules in `CLAUDE.md` apply: no tool attribution in commits, files or PRs.

## 6. Approaches considered

| | Approach | Trade-off | Result |
|---|---|---|---|
| A | Tauri 2: Rust core + web UI (React) | Easiest top-tier design (the design skills output web code), Three.js for 3D. Two languages; relies on the system web view. | Not chosen |
| **B** | **Pure Rust native UI** | One language, best raw speed, no web view. Design skills give a spec + HTML reference that is then rebuilt natively (one extra step). Fewer ready-made parts. | **Chosen by the owner** |
| C | Rust background server + browser UI | Managers could open it in a browser. Needs an open port (the security hole we want to avoid); not a desktop app. | Not chosen |

Toolkit inside B:

| Toolkit | Trade-off | Result |
|---|---|---|
| **GPUI 0.3 + gpui-component 1.1** | Zed-grade text rendering, GPU drawn, 60+ components (Markdown, code editor, virtual list, dock, themes), Tailwind-like styling. 0.x API; no 3D. | **Chosen by the owner** |
| iced 0.14 | Elm state model, `shader` widget can embed 3D in the same window. Plainer look, fewer components, thin animation. | Not chosen |
| Slint 1.19 | Stable, live-preview markup. Weaker rich text for chat; free licence needs a visible credit. | Not chosen |

Consequence of GPUI: the 3D view (project 2) runs as a separate Bevy window fed by the same event files.

## 7. Decisions made by the owner

- Six stages and two tracks as in §2.
- **Prototype keeps its front end.** The prototype's UI code becomes the product's front end; Build adds the real back end. A quality review must pass at Prototype Lock before that code moves on.
- Pure Rust native UI with GPUI + gpui-component.
- Order: engine + chat first; then 3D visualizer; then design bake-off.
- Backends: Claude Code, Codex, and other agent CLIs, on each person's own login.

## 8. Calls made by the designer (owner to check)

- **Agents score, people lock.** An agent never sets a stage to Locked.
- **Plan score bar: 80/100**, set per project.
- **Studio repo commits:** the app commits to the studio repo on Lock, Reopen, Pass, change-request sign-off and run end, with a plain message (for example `Lock 02-feature-lock v1 (acme-crm)`). It never pushes on its own: **Push to team** is a button. In phase 1 one person edits a project at a time; per-person thread files for phase 2 are a later task.
- **Git host:** client repos are on GitHub in v1, so pull requests use `gh`. Other hosts are a later task. (The owner did not answer this; change it if wrong.)
- **Build:** each task runs in its own git worktree on its own branch. Agents commit there. Merge, deploy and client messages need a click each.
- **Attachments are not parsed by the app**, except DOCX → Markdown. PDFs and images are copied into the stage's `inputs/` folder and the agent reads them by path (both CLIs can read these).
- Gemini CLI and OpenCode adapters come after Claude Code and Codex work end to end.
- **Reopen:** a Locked stage can be reopened by a person (Locked → Active, `version` + 1, later stages go Stale) only while Feature Lock is not yet locked. After Feature Lock is locked, every scope change is a change request, including a change to the Discuss plan. In phase 1 the owner is the only person who locks or reopens; roles come with phase 2.
- **Typed messages:** each stage has a lead agent (first in its agent list). A typed message goes to the lead; `@agent` sends it to another agent of that stage. Each (stage, agent) pair keeps one CLI session and resumes it (Claude `--resume <session-id>`, Codex `exec resume`), so a thread is a real multi-turn conversation. The person can type while a run is live; the message waits and goes in when that agent's run ends.
- **Increments may overlap:** increment N+1 can be in Lock while increment N is in Build. So the core models a stage instance as (increment or none, stage). A change request never reopens a shipped increment; it becomes new scope in a later increment.
- **Merges:** task branches open pull requests into `main` (or the branch named in `project.toml`). The person merges with a click.
- **Deploy in v1:** a checklist item, plus an optional per-project deploy command that the engine runs after a click.

## 9. Design

### 9.1 Workspace layout

```
Cargo workspace (repo root)
  crates/sdp-core     domain types, stage machine, gates, sync, studio-repo file store, events. No UI, no process code.
  crates/sdp-agents   backend trait, CLI adapters, process supervisor (tokio).
  crates/sdp-app      GPUI app: windows, views, theme. Depends on the two crates above.
```

`sdp-core` and `sdp-agents` must build and test without GPUI, so the later Bevy visualizer and any future CLI can reuse them.

### 9.2 Project files (in a separate internal studio repo)

The owner decided: internal data never goes into a client repo. One internal git repo per organisation (the **studio repo**, path set in the app's settings) holds one folder per project. The client repo holds only product code. This also works at Discuss, before any client repo exists. `project.toml` records the client repo path once there is one (from Prototype on). Worktrees for Prototype and Build tasks are made from the client repo and placed in the app's data folder (`~/Library/Application Support/AI-SDP/worktrees/<project>/<task>`), outside both repos.

```
<studio repo>/projects/<project-slug>/
  project.toml          name, client, track (fixed | retainer), score bar, stage → agent map, backend per agent
  stages/
    01-discuss/
      state.toml        status, score, version, locked_by, locked_at, input hashes
      thread.jsonl      chat messages (one JSON object per line)
      inputs/           pasted plan (plan.md) and attachments
      artifacts/        plan-review.md + plan-review.json, research/<feature>.md
    02-feature-lock/    estimate.md + estimate.json, features.v1.json …
    03-prototype/
    04-prototype-lock/  feedback.md, frozen-spec.md, increments.json (retainer)
    05-build/           tasks.json (task graph), per-task status
    06-ship/            release checklist, handover pack, care tickets
  increments/NN/        retainer only: own lock/build/ship sub-stages, same shape
  changes/CR-NNN.md     change requests against locked scope
  events/<run-id>.jsonl one file per run → no git merge conflicts
  runs/                 raw CLI output (added to .gitignore by the app)
```

Text files only (TOML, JSON, JSONL, Markdown), so diffs and reviews stay readable.

### 9.3 Stage machine

States per stage: `NotStarted → Active → GatePassed → Locked`, plus `Stale` (an upstream artifact changed after this stage used it).

- **Gate passed** = the stage's required artifacts exist **and** its checks pass (table below).
- **Lock** = a person's click on a GatePassed stage. Locking writes `version`, `locked_by`, `locked_at` and the SHA-256 of every input it used.
- **Reopen** = a person's click on a Locked stage, allowed only under the rule in §8. It sets the stage to Active, adds 1 to `version`, and marks every later stage that used it as Stale.
- **Pass to next stage** = enabled on a Locked stage. It creates the next stage, copies the locked artifacts in as inputs, and starts that stage's first agent run.
- After Feature Lock, a change to a locked feature is a **change request** (`changes/CR-NNN.md`): the estimator prices it, a person signs it off, then the feature list gets a new version.

| Stage | Default agents (from `.claude/agents`) | Required artifacts | Gate check |
|---|---|---|---|
| Discuss | `specialized-master-plan-architect` (critic), `product-trend-researcher`, `research-synthesist`, `product-manager` | plan-review.json, research notes per feature | score ≥ bar |
| Feature Lock | `project-manager-senior`, `product-sprint-prioritizer`, `engineering-software-architect` | estimate.json (per feature: effort, approach, order, dependencies, risk, dates) | every feature has an estimate; no unresolved dependency cycle |
| Prototype | `engineering-rapid-prototyper`, `design-ux-architect` | prototype branch, demo notes | every locked feature appears in the prototype (agent check against features.json) |
| Prototype Lock | `design-ui-finish-gate-reviewer`, `testing-evidence-collector`, `engineering-code-reviewer` | feedback.md, frozen-spec.md, code-quality review = PASS | review PASS (front end is kept, so it must be build-grade) |
| Build | `agents-orchestrator`, `engineering-senior-developer`, `engineering-code-reviewer`, `testing-test-automation-engineer` | tasks.json all done, test report | all tasks merged, checks green, review PASS |
| Ship & Care | `engineering-devops-automator`, `testing-reality-checker`, `security-senior-secops` | release checklist complete, handover pack | reality check PASS |

The agent map is per project in `project.toml`. Several default agents are written for one stack (for example Laravel or Next.js). The engine adds the project's stack brief to every run; neutral variants of these agents are a later task.

Gate agents return structured JSON. Claude Code: `--output-format stream-json`, final message parsed as JSON; Codex: `--output-schema <file>`. A reply that does not parse counts as "gate not passed" and is shown to the person, never silently retried more than once.

Plan Critic rubric (weights sum to 100): goal and success measure 15 · users 10 · scope and out-of-scope 15 · feature list complete 20 · acceptance criteria 15 · constraints (time, budget, tech) 10 · risks and unknowns 10 · integrations and data 5. Output: score, per-criterion score and reason, missing questions. When the score reaches the bar, research runs start on their own (one per feature, in parallel up to the pool limit).

### 9.4 Sync stages

Each locked stage records the hashes of the upstream artifacts it used. When an upstream artifact changes (new version, accepted change request), every downstream stage whose inputs no longer match becomes **Stale**. **Sync stages (n)** appears on the changed stage. Clicking it runs one "delta" pass per stale stage: the agent gets the old and new upstream files and lists what in this stage must change. The person accepts the list; the stage goes back to Active with those items pre-filled in its thread.

### 9.5 Retainer track

At Prototype Lock on a retainer project, `product-sprint-prioritizer` splits the frozen spec into increments (`increments.json`: features per increment, order, target cycle). Each increment gets its own Lock → Build → Ship sub-stages under `increments/NN/`, with the same gates.

### 9.6 Agent backends (`sdp-agents`)

One trait for every CLI:

```rust
trait Backend {
    fn start(&self, spec: RunSpec) -> Result<RunHandle>; // RunHandle streams AgentEvent and can cancel
}
enum AgentEvent { Text(String), ToolUse { name: String, input: Value }, ToolResult { ok: bool }, Usage(Usage), Done { result: String }, Error(String) }
```

`RunSpec` = backend, model, agent prompt (agent file body + stage instructions + stack brief), user message, working directory, tool policy, timeout, optional JSON schema.

| Backend | Command (non-interactive, streaming) |
|---|---|
| Claude Code | `claude -p <msg> --output-format stream-json --verbose --system-prompt-file <file> --allowedTools/--disallowedTools … --model …` |
| Codex | `codex exec --json -C <dir> -s <sandbox> -m <model> [--output-schema <file>] <msg>` |
| Gemini CLI | `gemini -p <msg> -m <model>` + its JSON output flag (verify in spike) |
| OpenCode | `opencode run` + its JSON output flag (verify in spike) |

Process supervisor: tokio; a pool with a max number of parallel runs (default 4); timeout per run; cancel kills the process group; stdout parsed line by line into `AgentEvent`; every event also appended to `<project>/events/<run-id>.jsonl`; raw output to `<project>/runs/`.

Tool policy per stage:

| Run kind | Claude Code | Codex |
|---|---|---|
| Plan Critic, estimator, sync delta (they read the pasted plan and documents) | `Read, Glob, Grep` only. No web, no `Bash`, `Edit`, `Write`. | `-s read-only`, network off |
| Research | `WebSearch, WebFetch, Read`. Input is only the extracted feature list and the critic's summary, never the raw pasted documents. | `-s read-only`, network on |
| Check runs (Prototype Lock and Ship reviewers, Build test runs) | read tools + `Bash` limited to the project's declared check commands (allowlist from `project.toml`, for example `Bash(npm test:*)`). No `Edit`, `Write`. | `-s workspace-write` in a throwaway copy of the worktree |
| Prototype and Build tasks | `--permission-mode acceptEdits`, `Bash` allowed, cwd = worktree, Claude Code sandbox on | `-s workspace-write -C <worktree>`, network on |

Writable outside the worktree, for build runs only: the package caches (`~/.npm`, `~/.pnpm-store`, `~/.cargo/registry`, `~/.cache`). Docker is not available to agents in v1.

Never used: `--dangerously-skip-permissions`, `--dangerously-bypass-approvals-and-sandbox`, `--yolo`. `git push`, `gh pr create`, merge and deploy are done by the engine itself, only after a person's click.

### 9.7 Chat and UI (`sdp-app`)

```
┌───────────────┬──────────────────────────────────────────────┬──────────────┐
│ PROJECTS      │  02 · FEATURE LOCK        Gate ✓ 4/4  [Lock] │ ARTIFACTS    │
│ ▸ Acme CRM    │  ───────────────────────────────────────────  │ estimate.md  │
│   01 Discuss ●│  you  ▸ pasted plan.md, brief.pdf             │ features.v1  │
│   02 Lock    ◐│  estimator ▸ running… (stream)                │ RUNS         │
│   03 Proto   ○│   ┌ Estimate ───────────────────────────┐     │ #a91 done    │
│   …           │   │ Login      6h  low risk   day 1     │     │ #a92 live    │
│ ▸ Beta Shop   │   │ Billing   14h  med risk   day 2–3   │     │              │
│               │   └─────────────────────────────────────┘     │              │
│ [+ Project]   │  ┌ message, paste, drop files ───────────┐    │              │
│               │  │                              [Send ▸] │    │              │
│               │  └───────────────── Claude · opus ▾ ─────┘    │              │
│               │        [Sync stages (2)]   [Pass to next stage ▸]            │
└───────────────┴──────────────────────────────────────────────┴──────────────┘
```

- Left: projects; under each, the six stages with a state mark (not started, active, gate passed, locked, stale) and the score.
- Centre: the stage thread. Virtual list (only visible rows render). Agent runs show as cards that stream text; tool calls fold. Structured artifacts render as cards (score card with criteria bars and missing questions; estimate table).
- Composer: multi-line input; paste text (long pastes become `inputs/plan.md`); drag-and-drop files (copied to `inputs/`); backend and model picker.
- Right (toggle): the stage's artifacts, inputs and run list.
- Stage header: gate status, **Lock**, **Pass to next stage**, **Sync stages (n)**.
- Keyboard: send, next/previous stage, toggle the right panel.

Theme: plain light and dark tokens in one theme module, so project 3 replaces the look without touching views.

### 9.8 Security

- No network listener of any kind. The app's only network traffic is what the agent CLIs do themselves.
- Agent runs: working directory fixed to the project folder or a worktree; tool policy as in §9.6; environment passed through except `CLAUDECODE` (the CLI refuses to nest) — the app never reads, prints or stores `.env` files.
- Pasted plans and documents are untrusted data. The system prompt says so. The runs that read them raw have no web, shell or write tools, so injected text cannot send data out or change files. Research runs have web access but never see the raw documents (§9.6).
- File names from attachments and agent output are sanitised (no `..`, no absolute paths) before any write.
- `runs/` is git-ignored in the studio repo; it can hold tool output with sensitive text.

### 9.9 Performance targets

- Cold start to usable window: ≤ 1 s on the M4.
- Chat scroll and streaming: 120 fps, no frame over 16 ms, with 10,000 messages in a thread.
- Idle CPU ≈ 0 % (no polling loops; file and process events only). Idle memory ≤ 200 MB.

### 9.10 Events (for the visualizer and productivity numbers)

Every event: `{ ts, project, stage, run_id?, kind, data }`. Kinds: `stage_entered`, `gate_passed`, `stage_locked`, `stage_stale`, `run_started`, `agent_text`, `tool_use`, `run_done`, `run_failed`, `usage`, `waiting_on_person` (start and end), `change_request`. Productivity numbers later come only from these: cycle time per stage, estimate vs actual, agent busy/idle/blocked time, time spent waiting on a person.

### 9.11 Testing

- `sdp-core`: unit tests for the stage machine (every allowed and refused transition), gate checks, Sync (hash mismatch → Stale), change requests, file store round-trip.
- `sdp-agents`: each adapter tested against recorded JSONL fixtures through a fake CLI script, so tests spend no tokens. One opt-in live test per backend.
- `sdp-app`: GPUI test context for the stage header buttons (enabled/disabled by state) and composer attach.

### 9.12 Milestones

1. Workspace, studio-repo store, stage machine, Claude Code adapter, app shell with projects, thread, composer, streaming run cards; Discuss stage with Plan Critic score and auto research; Lock and Pass.
2. Feature Lock (estimate artifact and card), change requests, Sync stages.
3. Codex adapter, backend and model per agent; then Gemini CLI and OpenCode.
4. Prototype and Prototype Lock (worktree, quality review), retainer increments.
5. Build (task graph, parallel worktrees, review, PRs after a click) and Ship & Care.

## 10. Left to the builder

- Exact crate choices beyond GPUI (tokio, serde, toml, sha2, zip + quick-xml for DOCX, `git2` or the `git` CLI for worktrees).
- Prompt texts for each stage, within the rules above.
- Which gpui-component parts make each view.
- Exact JSON output flags of Gemini CLI and OpenCode (verify in a spike before milestone 3).
