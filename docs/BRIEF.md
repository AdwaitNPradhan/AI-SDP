# AI-SDP — Refined Brief (draft 0.1, 2026-12-23)

Items marked *(proposed)* are suggestions to confirm or change. Everything else comes from the owner's request.

## One line

A desktop app that runs a six-stage, agent-driven SDLC for client projects and shows the work live in a 3D studio, so a small team ships client projects in days, not months.

## Users

- **Phase 1:** the owner, alone.
- **Phase 2:** the organisation. Developers run stages and review agent output. Business owners and managers read status, estimates and scope, and lock stages.

## Two delivery tracks

- **Fixed (one-time payment):** Discuss → Feature Lock → Prototype → Prototype Lock → Build → Ship & Care. Done once.
- **Retainer (monthly billing):** the same up to Prototype Lock. Then a planner agent splits the locked features into increments. Each increment runs its own Lock → Build → Ship loop, one or more per billing cycle.

## Stages

| # | Stage | Input | Agents do | Output | Gate to pass |
|---|-------|-------|-----------|--------|--------------|
| 1 | Discuss | Pasted plan + documents | **Plan Critic** scores the plan for clarity, completeness and feasibility, and lists missing questions. When the score clears the bar, **Research** agents start feature research on their own. | Scored plan, open questions, research notes | Score at or above bar *(proposed: 80/100)* and a person approves |
| 2 | Feature Lock | Scored plan + research | **Estimator** gives each feature an effort, a build approach, an order, dependencies and risk; builds the timeline. | Versioned feature list, estimate, schedule | Client or manager sign-off. After lock, a change is a change request. |
| 3 | Prototype | Locked features | Agents build a clickable prototype on a branch. | Running prototype, demo notes | Prototype covers every locked feature *(proposed check)* |
| 4 | Prototype Lock | Prototype + client feedback | Capture feedback, diff it against the locked features, freeze the scope. Retainer track: produce the increment plan. | Frozen spec (+ increment plan) | Sign-off |
| 5 | Build | Frozen spec | Split into a task graph; parallel agent workers, each in its own git worktree; tests; review agent. | Merged code, test report | All tasks done, checks green, review passed |
| 6 | Ship & Care | Built code | Release checklist, deploy, docs, handover; then bug and change intake. | Release, handover pack, care tickets | Release approved by a person |

## Chat screen (the core interaction)

- Paste a plan. Drop files (PDF, DOCX, Markdown, images).
- **Pass to next stage** — enabled when the gate passes.
- **Sync stages** — when an earlier stage changes after later stages exist: push the change down and show what each later stage must redo.
- Each stage keeps its own thread and its own artifacts. *(proposed)* Artifacts are plain files in a separate internal studio repo (one folder per project), never in the client repo; teammates see them through git.

## Visualizer

- 3D studio: one zone per stage. Agents are figures that carry work between zones.
- Live: who works on what, stage progress, gate scores, blockers, "waiting on a person", time spent against the estimate.
- Productivity: cycle time per stage, estimate accuracy, agent idle and blocked time, plan usage.
- *(proposed)* Every motion in the scene comes from a real event (agent output stream, gate result, git activity). No decorative fake activity.

## Agent backends

- Claude Code on a Claude subscription login; Codex CLI on a ChatGPT login; an adapter for others (Gemini CLI, OpenCode).
- Model choice per stage and per agent.
- Each person's own logins, on their own machine.

## Platform and quality bars

- Rust desktop app. macOS first *(proposed)*, then Windows and Linux.
- **Performance** *(proposed)*: cold start under 1.5 s; 3D at 60 fps on an M-series laptop; idle CPU near 0.
- **Security** *(proposed)*: no open network port; every agent run limited to its project folder or worktree; secrets never in prompts or logs; a person approves every outward action (push, deploy, message to a client).
- **Responsive** *(proposed)*: layout works from 1280 px to 3440 px wide; on a weak GPU the 3D view falls back to a 2D board.

## Design process

1. Build the key screens two ways: with the `awwwards` skill and with the `impeccable` skill.
2. Compare side by side: clarity, feel, speed, accessibility.
3. Pick one or fuse the two. Then make new 3D assets in the chosen style.

## Hard constraints

- **Original code and assets only.** `agents-office` is under PolyForm Noncommercial 1.0.0 plus terms that forbid renaming it, rebranding it, or adapting it to front another agent system. Take ideas from it, not code, assets or name.
- `pixel-office` is MIT: its code can be reused if its licence notice is kept.
- `botoffice` holds only a README (closed-source app): ideas only.

## Not in version 1 *(proposed)*

- A shared team server, a client portal, billing and invoices.

## Open decisions

- Build order of the three parts: stage engine + chat, 3D visualizer, design bake-off.
