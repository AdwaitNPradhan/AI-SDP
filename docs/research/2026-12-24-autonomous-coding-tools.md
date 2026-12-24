# Autonomous coding tools: research notes

Read on 2026-12-24. All facts come from primary sources: repository files, release data, issue threads, official documents and product sites. Star counts and issue counts are the values on the read date.

How to read this file:

- A code in square brackets, for example [A5], points to a row in section 7, "Sources". Each row has the full URL.
- `#1477` is an issue in the Auto Claude repository. Its URL is `https://github.com/AndyMik90/Aperant/issues/1477`. Replace the number for other issues.
- "Stable" is tag v2.7.6 (2026-02-20). "Beta" is branch `develop`, version 2.8.0-beta.6 (2026-03-23).
- "Unconfirmed" means that no primary source confirmed the item.
- Bold text in the Auto Claude sections is a label or a button name from the app.

Contents: 1. Auto Claude. 2. Comparable tools. 3. Rules of the CLI vendor. 4. Match. 5. Beat. 6. Unconfirmed and not checked. 7. Sources.

---

## 1. Auto Claude (new name: Aperant)

### 1.1 Identity and status

- The old repository URL redirects to `AndyMik90/Aperant`. The README title says that Aperant was Auto Claude before. [A1] [A2]
- The reason for the new name is unconfirmed. The CLI vendor forbids its product names inside the name of another product. [V1] That rule is only a possible reason.
- Numbers: 14,636 stars, 1,862 forks, 14 open issues, about 700 issues in total. The repository started on 2025-12-04. The last push was on 2026-06-14. [A54]
- The 2.x desktop app is in maintenance mode. The owner rebuilds version 3.0 in a different repository. Pull requests are paused. No release date is public. [A2]
- The last release is 2.8.0-beta.6 from 2026-03-23. No release followed in the next 9 months. [A7]
- The project builds itself with its own tool. Many commit titles start with `auto-claude:` and a spec number. [A6]

### 1.2 Two architectures

The repository has 2 different designs. Most users run the stable one.

| Topic | Stable 2.7.6 | Beta 2.8.0 |
|---|---|---|
| Agent engine | Python backend on the Claude Agent SDK. The SDK drives the Claude Code CLI. | Own TypeScript agent loop on the Vercel AI SDK v6. Task agents do not use the CLI. |
| Providers | Claude subscription. Also custom endpoints that speak the same API. | Claude API, OpenAI, Google, Bedrock, Azure, Mistral, Groq, xAI, Ollama, OpenRouter, z.ai. |
| Shell safety | OS sandbox plus an allowlist. | Denylist that allows by default. No sandbox call found in the shell tool file. |
| Project folder | `.auto-claude/` | `.aperant/` |
| Python | Required. A Python 3.12 runtime is inside the app. | Optional. Only the memory sidecar uses it. |

Sources: [A3] [A4] [A6] [A36] [A46] [A47].

### 1.3 Feature list

| Feature | What the user sees | What it does | Sources |
|---|---|---|---|
| Kanban board | Columns **Planning**, **Queue**, **In Progress**, **AI Review**, **Human Review**, **Done**. The In Progress header shows running/max. The user can reorder cards, collapse, resize and lock columns, and select many cards. | Tracks each task through the pipeline. Moves a card when a phase ends. Starts a queued task when a slot is free. Tasks with an error show in Human Review. Tasks with a PR show in Done. | [A14] [A15] [A19] |
| New task dialog | Description with `@` file references. Optional title. Class fields: category, priority, complexity, impact. Images and screenshots. Base branch. Switches: **Use isolated workspace (recommended)**, **Require human review before coding**, Fast Mode. Agent profile, model and thinking level. | Creates a spec folder and starts the spec pipeline. Writes a title if the field is empty. | [A15] [A25] |
| Task detail | Phase bar (Plan, Code, QA), a log per phase, subtask list, Files tab, percent done. State labels: Planning, Coding, Rate Limited, Auth Required, Reviewing, Fixing, Complete, Failed, Stuck, Needs Recovery, Needs Resume. Buttons: Start, Stop, Recover, Resume. | Shows the live state of a run. Lets the user stop or recover it. | [A15] |
| Agent Terminals | A grid of up to 12 terminals per project. | Each terminal is a real shell that runs the `claude` CLI. One click sends task context to a terminal. One command starts the CLI in all terminals. A terminal can have its own worktree. Sessions come back after a restart. A small model names the tabs. A setting skips all permission prompts. | [A2] [A14] [A16] [A23] |
| Worktrees | A list of all task worktrees with search and bulk actions. | Open in IDE or terminal, delete, merge. | [A14] |
| Insights | A chat panel. | Answers questions about the codebase. Can propose tasks. Default: Sonnet, medium thinking. | [A2] [A20] |
| Roadmap | A board with columns Under Review, Planned, In Progress, Done. Each feature has a MoSCoW priority, complexity and impact. | An agent studies the project and its users. A second agent researches competitors and user complaints, with sources. A third agent proposes features. A feature can become a task and then follows the task state. | [A2] [A21] [A31] |
| Ideation | Idea lists in 6 types: code improvements, UI/UX, documentation, security, performance, code quality. Each idea has effort and impact tags. | Agents scan the code and propose ideas. The user dismisses, archives or converts an idea to a task. | [A21] |
| Changelog | A wizard. Source: completed tasks, git history or branch comparison. Format: Keep a Changelog, simple list or GitHub release. Audience: technical, user-facing or marketing. | Writes release notes. | [A21] |
| Context | A sidebar view with this name. | Content unconfirmed. | [A14] |
| Memory | A wizard step and a settings page. | Keeps session insights, a codebase map, patterns and known traps. Uses a knowledge graph (Graphiti) on an embedded graph database. Docker is not necessary. Falls back to files. Embeddings come from a local Ollama model or a cloud provider. Agents read and write memory through MCP tools. | [A2] [A3] [A12] [A18] |
| GitHub Issues | An issue list in the app. | Imports issues. An agent investigates, labels, finds duplicates and spam, and groups issues. An issue can become a task. | [A3] [A14] |
| GitHub PRs | A PR list with review state. | Several agents review a PR (security, logic, quality, fit to the codebase). A validator checks each finding against evidence. The review waits for CI. The app posts the review and can review again after new commits. | [A3] [A6] [A14] |
| GitLab | Views for issues and merge requests. | The same functions through the `glab` CLI. A self-hosted URL is possible. | [A14] [A16] |
| Linear | A project setting with a key. | Syncs tasks. Sends state updates: QA approved, stuck, needs a human. | [A16] [A33] |
| MCP Overview | A list of MCP servers per project with switches. | Servers: Context7 (library documents), Graphiti memory, Linear, Electron automation, Puppeteer browser automation, own build-progress tools. Custom servers are possible. | [A14] |
| Accounts | A settings page with several Claude accounts, custom API endpoints, a priority order and thresholds. | Changes the account automatically before or after a limit. | [A16] [A27] [A28] |
| Claude Code badge | A sidebar badge: installed, outdated or missing. | Installs and updates the CLI. Changes the version. Goes back to an older version. | [A14] |
| Settings | Appearance (7 colour themes, light and dark), UI scale 75% to 200%, language (English, French), IDE and terminal, agent settings, tool paths, updates, notifications, debug and logs. | — | [A16] [A22] |

### 1.4 Pipeline of one task (stable)

Flow: task → spec → plan → code → QA review ↔ QA fix → human review → merge. [A3]

| Phase | Agent | Passes and limits | Result | Sources |
|---|---|---|---|---|
| 1. Complexity check | An AI assessor. Keyword rules are the fallback. | 1 pass. | Tier SIMPLE, STANDARD or COMPLEX. | [A5] [A29] |
| 2. Spec creation | Gatherer (requirements), researcher, writer, critic, validator. A context phase writes `context.json`. | SIMPLE: 3 phases in the guide, 4 in the code. STANDARD: 6 in the guide, 7 to 8 in the code. COMPLEX: 8 in the guide, 9 in the code. A failed phase runs again (3 tries seen in a log). | `spec.md`, `requirements.json`, `research.json`, `context.json`. | [A5] [A29] [A30] [A31] #1864 |
| 3. Planning | Planner. | Plan validation runs again on failure (3 retries in the beta code). | `implementation_plan.json`: phases, subtasks, one verification step per subtask, workflow type, advice on parallel workers. Also `init.sh`. | [A31] [A49] |
| 4. Plan approval (optional) | Human. | Off unless the task asks for it. The app passes an auto-approve flag in all other cases. | The human approves the spec and plan, or sends feedback. | [A15] [A25] [A43] |
| 5. Coding | Coder. It can start subagents. | 1 session per subtask. Max 5 tries per subtask, then the subtask is "stuck". Tool-concurrency errors: 5 retries with a delay from 2 s to 32 s. | Commits on the task branch. | [A32] [A33] |
| 6. QA review | QA reviewer. | Max 50 loop passes. | `qa_report.md` with a verdict: approved or rejected. | [A31] [A34] |
| 7. QA fix | QA fixer. | Runs after each rejection. Then the reviewer runs again. | `QA_FIX_REQUEST.md` is the input. Commits are the output. | [A31] [A34] |
| 8. Human review | Human. | — | Merge, stage, PR or discard. | [A17] |

Spec phases by tier in the code [A29] [A30]:

- SIMPLE: discovery → historical context → quick spec → validation.
- STANDARD: discovery → historical context → requirements → research (only if flagged) → context → spec → plan → validation.
- COMPLEX: the STANDARD list, with research always on, plus a self-critique step after the spec.

Facts about the spec agents [A31] [A25] [A43]:

- The researcher checks only the libraries, integrations and dependencies that the requirements name. It reads library documents first and then searches the web.
- The critic uses deep thinking, corrects the spec and writes a critique report.
- The gatherer can ask questions in the interactive mode of the command line. The desktop app does not pass the interactive flag in the code that was read. So the app does not ask the user questions before the spec.

What stops the QA loop [A34] [A35]:

1. The reviewer approves.
2. The loop reaches 50 passes.
3. The agent fails 3 times in a row with no verdict.
4. The same issue comes back 3 times (text similarity 0.8 or more). Then the task goes to a human.

What the QA reviewer does [A31]: it loads the spec and the plan, and checks that all subtasks are complete. It starts the development environment. It runs unit, integration and end-to-end tests. It checks the UI with screenshots and console output through Electron or Puppeteer automation. It checks the database. It reviews the code and checks third-party API use against library documents.

Human controls in a run [A5] [A32] [A34]:

- A `PAUSE` file or Ctrl+C pauses the run.
- A `HUMAN_INPUT.md` file gives extra instructions to the agent.
- Feedback from the review screen (text, files, screenshots) goes to the fixer before other work.

Human review and merge:

- The task arrives in Human Review with a reason: Completed, Has Errors, QA Issues, Approve Plan or Stopped. [A17]
- The human opens the worktree in an IDE or terminal, reads the diff and sends feedback. [A17]
- Actions: **Merge to** `<branch>`, **Merge with AI**, **Stage to** `<branch>` (stage, do not commit, review in the IDE), **Create Pull Request** (push, optional draft, description written by AI), **Discard**, **Mark as Done**, **View Comparison**. [A15] [A17]
- Badges before the merge: ready to merge, branch behind, branch diverged, files renamed, changes already in the target branch, changes superseded. [A17]
- Steps on screen: analyze → detect conflicts → resolve conflicts → validate → complete. [A17]
- Internals: the tool records how each file changed. It tries rule-based merges first. It calls an AI resolver only for real conflicts. Limits: 5 AI merges at the same time, no AI for files above 5,000 lines, lock timeout 300 s. [A38] [A39]
- A plain merge uses `git merge --no-ff`. The stage action adds a no-commit mode. [A37]
- After the merge the user keeps or deletes the worktree. [A17]

Beta differences: the beta has a QA loop file with the same 3 limits (50, 3, 3). Its build orchestrator also has a path with only 3 QA cycles. Which path the app uses is unconfirmed. Subtask retries: 3. Session cap: 500 steps. [A48] [A49] [A51]

### 1.5 How it runs agents

Engine:

- Stable: the Claude Agent SDK for Python. The SDK drives the Claude Code CLI. The project rules forbid direct API calls. Terminals run the CLI directly. [A3] [A12] [A36]
- Beta: an own agent loop in TypeScript on the Vercel AI SDK. Sessions run in worker threads. There are 8 built-in tools and a subagent tool. [A4]

Sign-in:

- The app needs a Claude Pro or Max subscription and the Claude Code CLI. [A2]
- Command-line route: run `claude setup-token`, then put the token in the variable `CLAUDE_CODE_OAUTH_TOKEN`. [A5] [A11]
- App route: a login flow in an embedded terminal. The app keeps tokens in the OS keychain, uses one config folder per account, and refreshes tokens. [A6] [A18]
- Other route: "API profiles" for custom endpoints that speak the same API (a vendor API key, z.ai, OpenRouter), with a model name map. [A16] [A55]
- Beta: the app reads the subscription token from the keychain and calls the model API directly. Task agents do not go through the CLI. It also supports a ChatGPT subscription login. [A44] [A45]
- The beta method does not match the vendor rules in section 3. This is a plain reading, not legal advice.

Parallel limits:

- Tasks: default 3 per project, range 1 to 10. Other tasks wait in Queue and start automatically. [A15] [A24]
- Terminals: 12 per project. [A23]
- AI merges: 5 at the same time. [A38]
- Beta executor: 3 at the same time by default, staggered starts, and a back-off from 30 s to 300 s after a rate limit. [A50]

Model and thinking level:

- 4 phases have their own setting: spec, planning, coding, QA. [A20] [A42]

| Profile | Model | Thinking level: spec / planning / coding / QA |
|---|---|---|
| Auto (Optimized), the app default | Opus in all phases | high / high / low / low |
| Complex Tasks | Opus | high / high / high / high |
| Balanced | Sonnet | medium / medium / medium / medium |
| Quick Edits | Haiku | low / low / low / low |
| Custom | The user chooses per phase | The user chooses per phase |

- Backend fallback with no profile: Sonnet, with thinking medium / high / medium / high. [A42]
- Thinking budgets: low 1,024 tokens, medium 4,096, high 16,384. [A42]
- Other defaults: Insights uses Sonnet and medium. Ideation and Roadmap use Opus and high. GitHub issues and PRs use Opus and medium. Utility work (tab names, merges) uses Haiku and low. [A20]
- The Auto profile is a fixed preset. The app does not choose a model from the task. [A20]
- The model list is hardcoded. A user cannot select a newer model. #2034
- A user can override the profile for one task. [A15]
- The beta adds a provider choice per phase. [A4]

Rate limits:

- The backend reads the reset time from the error. If the wait is 2 hours or less, it writes a pause file and waits. The card shows **Rate Limited**. A resume file from the app ends the wait early. [A15] [A32] [A33]
- If the wait is more than 2 hours, the task fails. [A32]
- After a sign-in failure the task waits up to 24 hours for a new login. The card shows **Auth Required**. [A32]
- In February 2026 a new CLI stream line (`rate_limit_event`) crashed tasks, because the SDK did not know the type. Users went back to an older CLI. The issue was closed as not planned. #1864

Several accounts:

- The user adds several subscription accounts and sets a priority order. [A16] [A28]
- A monitor checks usage every 30 seconds. It calls a usage endpoint of the vendor with the login token. Its fallback is the output of the CLI `/usage` command. [A27]
- Change before a limit: at 95% of the session limit or 99% of the weekly limit (defaults). Change after a limit: on an unexpected rate limit or a sign-in failure. [A16] [A28]
- API endpoints count as unlimited. They are the last fallback. [A28]
- Open bug: the change from a subscription account to an API profile was built but not connected. #1798
- The vendor says that plan limits assume normal use by one person. [V1] It is unconfirmed whether automatic rotation of accounts is allowed.

### 1.6 Safety model

Stable:

- The README names 3 layers: an OS sandbox for shell commands, file access only inside the project folder, and a command allowlist built from the detected stack. [A2]
- The backend writes a settings file into the project or worktree. The file turns the sandbox on and approves shell commands that run in the sandbox. Edits are accepted automatically. [A36]
- File tools can touch only the project or worktree path, the spec folder, and the `.auto-claude/` folder of the main project. [A36]
- A pre-tool hook checks every shell command. It splits the command into parts and checks each command name against the security profile of the project. Sensitive commands get extra validators. A blocked command returns a clear reason. [A41]
- The allowlist has 126 base commands plus sets for the detected stack (19 languages, 22 package managers, 123 frameworks, 20 databases and more). The user adds commands in a `.auto-claude-allowlist` file. [A40] [A41]
- Each agent type gets only the tools that it needs. MCP tools are allowed only for required servers. The turn cap is 1,000. File checkpoints are on. Web fetch and web search are allowed. [A36]
- Write locations: `.auto-claude/worktrees/tasks/<spec>/` on branch `auto-claude/<spec>`, and specs in `.auto-claude/specs/`. [A37]
- The user can turn the isolated workspace off. Then the agent edits the project folder directly. [A15] [A25]
- No permission prompt appears in a run. Human clicks are: start, optional plan approval, final review. [A17] [A25]
- Terminals have a setting that skips all permission prompts. [A16]
- Part of the isolation is only a prompt rule. The coder and fixer prompts tell the agent to stay in the worktree. [A6] [A31]
- Error reports (Sentry) are on by default. A switch exists in the wizard and in settings. [A18] [A22]

Known failures:

- #1477 (open): the clean-up after a QA rejection deleted untracked files in the main project.
- #1343 (open): the AI merge replaced newer work on the main branch.
- #1539 (open): on Windows a worktree with untracked files cannot be deleted.
- The 2.7.5 release repaired file leaks between worktrees. [A6]

Beta:

- The shell validator is a denylist. It allows every command that is not on the block list and that no validator refuses. [A46]
- The shell tool starts commands as a plain child process. A text search found no sandbox call in that file. A sandbox in another part of the beta is unconfirmed. [A47]
- The beta also has a path containment check and a secret scanner. [A4]

### 1.7 Onboarding and first run

Needs [A2]:

1. A Claude Pro or Max subscription.
2. The Claude Code CLI.
3. A git repository for the project.

Wizard steps [A18]:

1. Welcome.
2. Sign-in method: subscription or API profile.
3. Sign in. Add more accounts if necessary.
4. CLI check: find, install or update the Claude Code CLI.
5. Developer tools: select the IDE and the terminal.
6. Privacy: error reports on or off.
7. Memory: on or off, and the embedding provider.
8. Done: create a task or open the settings.

The user can skip the wizard and run it again from Settings. [A18]

For each project: open a folder, initialise it (this creates `.auto-claude/`), and connect GitHub (`gh`), GitLab (`glab`) or Linear if necessary. [A2] [A16]

Section 1.9, item 2 lists the setup failures that users report.

### 1.8 Stack, licence, platforms, releases, updates

Stack, stable [A3] [A12] [A13]:

- Desktop: Electron 39, React 19, TypeScript, Zustand, Tailwind 4, Radix UI, xterm.js, Vite, XState for the task state machine, node-pty, i18next.
- Backend: Python 3.12, claude-agent-sdk, Graphiti with an embedded graph database, pydantic, Sentry.
- Tests: Vitest and Playwright.

Stack, beta [A4]: 1 Electron app. The agent layer is TypeScript on the Vercel AI SDK. Python is only an optional memory sidecar.

Licence [A2] [A9] [A10]:

- AGPL-3.0. Use is free. If you change the code and distribute it, or run it as a network service, your code must be AGPL-3.0 too.
- A commercial licence is available for closed-source use.
- Contributors sign a CLA. It lets the owner license their work under other licences too.
- Meaning for our app: ideas, flows and UI patterns are free to reuse. Do not copy or adapt its code or its prompt files into a product that is not AGPL-3.0. This is a plain reading, not legal advice.

Platforms [A7]: Windows (installer), macOS for Apple Silicon and Intel (dmg and zip), Linux (AppImage, deb, Flatpak). WSL is not supported (#802).

Releases [A7] [A8]:

- 37 releases from 2025-12-13 to 2026-03-23. Versions 2.7.0 to 2.7.6 came in 2 months.
- Flow: a script sets the version on `develop`. A PR goes to `main`. A workflow blocks the release if the CHANGELOG entry is missing. A second workflow builds, signs and notarizes, scans the files with VirusTotal, and publishes them with checksums.
- Download counters: 5.73 million for 2.7.6 and 2.05 million for 2.7.5. These numbers probably include updater traffic. Real install numbers are unconfirmed.

Updates [A14] [A16] [A26]:

- electron-updater reads GitHub Releases.
- The first check is 3 seconds after start. Later checks are every 4 hours.
- Channels: stable and beta. The user opts in to beta in Settings. A path from beta back to stable exists.
- A banner shows the new version and a button to update and restart. The update installs when the app quits.
- One report says the app became very slow after an automatic update. #977

### 1.9 Top complaints and missing features

Votes and comments are from the issue list and from the Discussions page sorted by top. [A52]

1. **Rate limits end runs.** A new CLI event crashed tasks on Max plans (#1864: 17 votes, 20 comments). No pause and continue at the end of the 5-hour window (#1899). A Discussion asks for automatic resume after the reset (12 votes).
2. **Setup is fragile.** CLI not found (#582 with 29 comments, #1410, #1331, #978, #562, #1491). `gh` not found (#156, #233, #1045). Python path (#458). Ollama not found (#129, #438). Wizard loop (#1775, #1882). Installer error (#2033).
3. **Sign-in fails.** Expired tokens (#1532, #1223, #1518). Several accounts cannot be added (#481). Prepaid API accounts are not accepted (#1768, open). Sign-in fails for scheduled tasks after a restart (#1603, open). No paste in the login dialog on Windows (#1527, open).
4. **Merge is unsafe or weak.** AI merge replaced work on main (#1343, open). **Merge with AI** only analyzes (#1854). PR or merge is not possible (#1448).
5. **Data loss.** The clean-up deleted untracked project files (#1477, open; other users confirm).
6. **The human gate fails and tasks stick.** The plan approval option shows no approve button (#1231, #216). Tasks hang in Human Review or stop after the plan (#214, #184, #480, #585). A Discussion asks for a "Replan" action in Human Review (15 votes).
7. **No restart or continue of one phase.** The request was closed as not planned (#1649). Resume can crash (#1562).
8. **Only 1 repository per project.** The request was closed as not planned (#1505, 11 votes). A Discussion has 8 votes.
9. **Model and provider limits.** The model list is hardcoded (#2034, open). Discussions ask for other providers (44 votes), a GLM plan (41), several CLI agents (16), Codex (8) and Bedrock (8). Thinking budget bugs (#1323, #1212, #1249).
10. **Packaging, speed and platforms.** The beta fails on a missing module (#1944 with 10 votes, #1950, #1983, #1967). Lag after update (#977). No WSL (#802, open). macOS download gave a 404 (#1301, open). Terminals do not work with screen readers (#1046, open).

Also requested in Discussions [A52]: use of Claude Skills (27 votes), a server version with a web UI (17), a phone companion app (15), custom board columns with trigger prompts (7), Jira (8), a settings page for the command allowlist (6).

Project health: one issue asks if the project is dying (#1986, March 2026). A bot closes idle issues after 60 + 14 days. Pull requests are paused. [A2]

### 1.10 Where the product goes next

From the product site [A53]:

- The new version is in a closed alpha. A Director agent selects tasks, coordinates other agents (Claude Code and Codex are named) and checks their results. The user sets the level of human oversight.
- Bugs come in from Sentry, PostHog, Linear and Jira. The tool sorts them and repairs them. It can merge automatically if the user allows it.
- Interfaces: chat, voice and terminal. A phone can connect through the local network or Tailscale.
- Prices: Free (open-source core on your own machines). Pro at 49 USD each month (remote relay, public roadmap, hosted documents). Team at 79 USD each month for the owner.
- Meaning: the rival moves to a product that plans, builds, ships and maintains, with care after release. This is the same area as a Ship & Care stage.

---

## 2. Comparable tools

The 6 closest tools come first. The last 3 rows have less depth.

| Tool | Form, licence, state | Best at | Gates and model choice | One idea to take | Sources |
|---|---|---|---|---|---|
| Vibe Kanban | Local web app in Rust and TypeScript. Start: `npx vibe-kanban`. Apache-2.0. 29,076 stars. The company announced its shutdown on 2026-04-10. The project continues as open source, local only. | The review loop. Each workspace gives an agent a branch, a terminal and a dev server. The diff takes inline comments that go back to the agent. A built-in browser preview has devtools and device emulation. Supports 10+ agents. | No gates seen. The human reviews the diff. No model routing seen. | Inline diff comments that go to the agent as one message, plus a preview pane per workspace. | [R1] [R2] |
| Conductor | Mac desktop app. Free now. The makers plan a charge for collaboration features. Open-source state unconfirmed. | The workspace life cycle. 1 workspace = worktree + new branch + terminal + diff. A workspace can start from a branch, a PR, a GitHub issue or a Linear issue. Setup scripts and a port per workspace. Archive and restore with chat history. It uses the CLI login that is already on the machine. | Plan Mode: the human approves the plan or sends feedback. A Checks tab is the last pass before merge: git state, CI, deployments, comments, todos. Manual model picker with effort controls. The documents say the isolation is "not a security boundary". | A Checks tab as the merge gate. Also a `.context` folder for handoff notes that git does not commit. | [R3] [R4] [R5] [R6] [R7] [R8] [R9] [R10] |
| Kiro | IDE, CLI, web and mobile product with paid credits. Free tier: 50 credits. Pro: 20 USD each month. Licence unconfirmed. | Spec-driven work. A spec is 3 files: requirements, design, tasks. Requirements use the EARS form (WHEN … THE SYSTEM SHALL …). An analysis step finds conflicts and gaps before design. The user comments on passages and sends all comments together. Independent tasks run in waves at the same time. | The normal flow has approval points between the 3 files. The pages do not describe them in detail. A Quick Spec mode skips them. An Auto model option routes each task to a model. The page does not explain how. | EARS acceptance criteria, a requirements analysis before design, and waves of independent tasks. | [R11] [R12] [R13] [R14] [R15] |
| GitHub Spec Kit | Command-line kit of templates and commands for many agents. No UI. MIT. 156,694 stars. | A tool-neutral spec method with named files: constitution → specify → clarify → plan → checklist → tasks → analyze → implement → converge. | 3 gates. The implement step asks before it continues if a checklist item is open. The analyze step reports conflicts and gaps. The converge step compares code with spec, plan and tasks, adds tasks for gaps, and repeats until it reports that the work converged. Model choice is not its job. | The converge loop. Also the idea check that ends in go, needs clarification or kill. | [R16] [R17] |
| BMAD-METHOD | A set of skills that run inside Claude Code, Codex, Cursor and others. No UI. MIT per the README. 57,262 stars. | An agile method with roles (analyst, PM, architect, developer, reviewer). 4 paths by scope and stakes: trivial, 1 session, epic, project. A build session aims at about 500 changed lines. | A build always stops at "built". Only a human marks a story done. An epic closes after a retrospective and a validation. Large organisations use 5 formal sign-offs. No model routing seen. | Set the process depth from scope and stakes. Keep "built" and "done" as 2 states with a human sign-off between them. | [R18] [R19] |
| Claude Squad | Terminal UI in Go. Uses tmux and git worktrees. AGPL-3.0. 9,014 stars. | The lightest way to run many CLI agents at the same time. Preview and diff tabs. Commit and push from the UI. | No gates seen. An auto-accept flag for background tasks. No model routing seen. | Pause = commit the work and stop the session. Resume starts it again later. | [R20] |
| Nimbalyst (replaces Crystal) | Electron desktop app plus an iOS companion. MIT. 2,232 stars. Crystal was deprecated in February 2026. | Visual work with agents. Editors for markdown, mockups, diagrams, data models and code. The user accepts or rejects each agent edit as a red/green diff inside the rendered document. Session board. Worktree per session. | The gate is accept or reject per edit. No plan gate found in the pages read. | Accept or reject agent edits inside a rendered document (useful for a feature table or a prototype). Phone alerts when an agent waits. | [R21] [R22] |
| OpenHands | Self-hosted web control centre (the README calls it Agent Canvas). MIT. 96,202 stars. | Remote and Docker backends. Automations that run on a schedule or on a webhook, with Slack, GitHub and Linear. Runs its own agent or other CLI agents. | Not studied. The README warns that the install with no sandbox gives the agent full file access. | Scheduled and webhook automations for the care phase after release. | [R23] |
| Task Master | CLI and MCP server that runs inside an editor or agent. MIT with Commons Clause. 28,653 stars. | It turns a requirements document into tasks with dependencies. It has a complexity report and a research command. It can use the Claude Code CLI login with no API key. | No gates seen. 3 model roles: main, research, fallback. The user sets them. | A fallback model role, and a complexity report next to a command that splits tasks. | [R24] |

Not researched: Devin, Cline, Roo Code and the Aider architect mode.

---

## 3. Rules of the CLI vendor that shape this product class

Source: [V1], read on 2026-12-24. This section is a plain reading, not legal advice.

- Subscription sign-in is for buyers of a plan. Its purpose is normal use of the CLI and of the vendor's own apps.
- A developer who builds a product, also with the Agent SDK, should use API keys.
- A third-party app must not offer the vendor's consumer login inside the app. It must not route requests through plan credentials for its users. It must not collect, keep or pass on login credentials or session tokens.
- An end user can sign in to the unmodified CLI with their own subscription. This is also true when a product runs that CLI.
- A product that installs or runs the CLI needs the vendor's Commercial Terms. The binary must stay unmodified. The product must not remove a sign-in method. The product must not pay for usage or resell it.
- A product can say in plain text that it runs the CLI. It must not use the CLI name or the vendor name in its own product name, feature name, company name or logo.
- Plan limits assume normal use by one person.
- The vendor can enforce these rules with no notice.

What this means:

- This design agrees with the page: the app starts the official CLI as a child process, and the user signs in through the CLI.
- Auto Claude stable uses the Agent SDK with a subscription token and calls a usage endpoint with that token. Auto Claude beta calls the model API with the token. Neither matches the page's guidance for third-party products. It is unconfirmed whether the vendor acts on this.
- Open point for the owner: an app that starts the user's CLI is probably a product that runs the CLI. Then the Commercial Terms apply. Confirm this with the vendor.

---

## 4. Match

Things that Auto Claude or a rival does. A credible product in this class must have them.

- M1. Show a task board with columns for plan, queue, running, AI review, human review and done, with a running/max counter. (Auto Claude)
- M2. Add a cap for parallel tasks per project (default 3, range 1 to 10) and start queued tasks automatically. (Auto Claude)
- M3. Give each build task its own worktree and branch in an app folder; change the main branch only when a human merges. (Auto Claude, Conductor, Vibe Kanban, Claude Squad)
- M4. Show for each task: a phase bar, a live log per phase, the subtask list, the changed files and percent done. (Auto Claude)
- M5. Split each task into subtasks with one verification step each, and run one agent session per subtask. (Auto Claude)
- M6. Limit each loop: 5 tries per subtask, 50 QA passes, stop after 3 errors in a row, stop when one issue comes back 3 times; then send the task to a human. (Auto Claude)
- M7. Make the QA agent run the tests, start the app, take screenshots and write a report with an approved or rejected verdict. (Auto Claude)
- M8. Send human feedback (text, files, screenshots) to the fix agent before other work. (Auto Claude)
- M9. Build a review screen with these actions: open in IDE, view diff, merge, stage with no commit, create a draft PR, discard. (Auto Claude)
- M10. Show merge badges before the merge button: branch behind, diverged, already merged, superseded. (Auto Claude)
- M11. Let the person comment on diff lines and send all comments to the agent as one message. (Vibe Kanban, Conductor, Kiro)
- M12. Add a checks panel before merge: git state, CI result, review comments, open todos. (Conductor)
- M13. Add an app preview pane per workspace with its own port. (Vibe Kanban, Conductor)
- M14. Give presets for model and effort per phase, and an override per task. (Auto Claude)
- M15. Show Rate Limited and Auth Required on the card; pause, read the reset time and resume automatically. (Auto Claude)
- M16. Show session (5-hour) and weekly usage where the CLI reports it, and warn before a threshold. (Auto Claude)
- M17. Add Stop, Pause, Resume and Recover per task, and a text box that sends extra instructions to a running agent. (Auto Claude, Claude Squad)
- M18. Build a first-run wizard: find the CLI, check its version, check the login, select IDE and terminal, set the privacy choice; allow a second run from settings. (Auto Claude)
- M19. Show a CLI state badge (installed, old, missing) with update and a way back to an older version. (Auto Claude)
- M20. Add embedded terminals per worktree that come back after a restart. (Auto Claude, Conductor, Nimbalyst)
- M21. Keep project memory between sessions (patterns, known traps, codebase map); use files first. (Auto Claude)
- M22. Import GitHub issues as tasks, and create a PR from a task with a drafted description. (Auto Claude, Conductor)
- M23. Write release notes from finished tasks with a choice of audience and format. (Auto Claude)
- M24. Ship signed and notarized installers with checksums, stable and beta update channels, an update banner, and a path back to stable. (Auto Claude)
- M25. Make error reports a clear choice in the wizard and in settings. (Auto Claude)
- M26. Support themes, UI scale and translated text from the first release. (Auto Claude)
- M27. Archive a finished workspace and restore it later with its chat history. (Conductor)

---

## 5. Beat

Gaps in all studied tools. A staged, gated, research-first tool with automatic model choice can win on them.

- B1. Enforce stage gates in code: a stage cannot start before the earlier gate is locked; an unlock needs a reason and writes a log entry. (Auto Claude has one gate; it is off by default and it failed in #1231 and #216.)
- B2. Score each pasted plan against a rubric and show the score per criterion before spec work starts. (Not seen in a studied tool.)
- B3. Ask one question card for each gap in the plan and write the answers back into the plan. (The Auto Claude app asks no questions; Spec Kit has a clarify command but no UI.)
- B4. Research each feature on the web with cited sources and fill an editable estimate table from the result. (Auto Claude research checks only libraries; no studied tool makes an estimate table.)
- B5. Select model and effort automatically per task and phase from size and risk; show the reason; allow an override. (The Auto profile of Auto Claude is a fixed preset; Kiro routes but does not explain.)
- B6. Read the model list from the CLI at run time. (#2034: hardcoded list.)
- B7. Run only the official unmodified CLI, and never read, keep or send the login token. (Vendor rules; the Auto Claude beta calls the API with the token.)
- B8. Skip unknown stream line types with a log entry, and test each new CLI version before the app accepts it. (#1864.)
- B9. Predict the 5-hour limit, save a checkpoint before it, show a countdown and resume at the reset time. (#1899; Discussion with 12 votes.)
- B10. Let the person restart or continue from any phase or stage with earlier results kept, and add a "replan" action in review. (#1649; Discussion with 15 votes.)
- B11. Make the merge safe: never clean the person's main folder, update from the newest main first, show a dry-run diff, keep an undo point. (#1477, #1343.)
- B12. Require evidence at each gate (test output, build output, screenshots) and keep it with the gate record. (Not seen in a studied tool.)
- B13. Add a prototype stage with a lock before the build. (Not seen in a studied tool.)
- B14. Write acceptance criteria in a testable form, link each to a QA check, and show feature → task → test → result. (Kiro has the form; the link to QA results was not seen.)
- B15. After the build, compare the code with the locked feature list and add tasks for gaps until no gap remains. (Spec Kit converge is command-line only.)
- B16. Set the process depth automatically from size and risk: a short path for small work, the full path for large work. (BMAD paths are a human choice; Auto Claude tiers cover the spec only.)
- B17. Draw the parallel build: waves of independent tasks, their dependencies and the phase of each worktree. (Kiro runs waves; Auto Claude shows only a board.)
- B18. Make outputs for the client: feature lock document, estimate table, sign-off log, release notes. (No studied tool aims at client projects.)
- B19. Add a Ship & Care stage: bug intake and triage after release in the same project record. (Aperant plans this in a closed alpha; no local tool ships it now.)
- B20. Support a client project with several repositories. (#1505, closed as not planned.)
- B21. Keep the OS sandbox and deny-by-default rules on in each run, and prove them with a test at start. (The Auto Claude beta allows by default; Conductor states that its isolation does not give security.)
- B22. Show each blocked command and each refused write in the task log. (Not seen in a studied tool.)
- B23. Make logs and terminals work with screen readers and the keyboard. (#1046.)
- B24. Ship one native binary with no Python or Node runtime, and give a clear repair step when git, `gh` or the CLI is missing. (#582, #156, #458.)
- B25. Report tokens, time and model per task and per stage. (Not seen in the Auto Claude sources.)
- B26. Send a notification when a gate or an agent waits for the person: desktop first, phone later. (Nimbalyst has phone alerts; Aperant plans phone access.)

---

## 6. Unconfirmed and not checked

Unconfirmed:

- The reason for the name change from Auto Claude to Aperant.
- A sandbox in the Auto Claude beta outside the shell tool file.
- Which QA path the beta app uses (50 passes or 3 cycles).
- Whether the vendor allows automatic rotation of subscription accounts, and whether it acts against direct API calls with a subscription token.
- Real install numbers behind the download counters.
- The content of the **Context** view.
- Conductor: open-source state and a limit on parallel workspaces.
- Kiro: licence, and how the Auto model option decides.
- Nimbalyst: how it starts the CLI agents and which login it uses.
- BMAD: the README says MIT, but GitHub detects no licence.
- Details of Aperant 3.0 beyond the README and the product site.

Not checked:

- No tool was installed or run. All facts come from text sources.
- Only the first page of Auto Claude Discussions (the top 25) was read.
- Devin, Cline, Roo Code and the Aider architect mode were not researched. OpenHands and Task Master were read from the README only.
- The spec phase counts differ between the guide and the code. Both are given in section 1.4.

---

## 7. Sources

Auto Claude / Aperant. "Stable" rows are at tag v2.7.6. "Develop" rows are at branch `develop`.

| Code | What | URL |
|---|---|---|
| A1 | Old repository URL (redirects to the new name) | https://github.com/AndyMik90/Auto-Claude |
| A2 | README, develop | https://github.com/AndyMik90/Aperant/blob/develop/README.md |
| A3 | Project rules file, stable | https://github.com/AndyMik90/Aperant/blob/v2.7.6/CLAUDE.md |
| A4 | Project rules file, develop | https://github.com/AndyMik90/Aperant/blob/develop/CLAUDE.md |
| A5 | CLI guide, stable | https://github.com/AndyMik90/Aperant/blob/v2.7.6/guides/CLI-USAGE.md |
| A6 | Changelog | https://github.com/AndyMik90/Aperant/blob/develop/CHANGELOG.md |
| A7 | Releases (dates, assets, counters) | https://github.com/AndyMik90/Aperant/releases |
| A8 | Release process | https://github.com/AndyMik90/Aperant/blob/develop/RELEASE.md |
| A9 | Licence | https://github.com/AndyMik90/Aperant/blob/develop/LICENSE |
| A10 | Contributor licence agreement | https://github.com/AndyMik90/Aperant/blob/develop/CLA.md |
| A11 | Backend README, stable | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/README.md |
| A12 | Backend dependencies, stable | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/requirements.txt |
| A13 | Desktop dependencies, stable | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/package.json |
| A14 | UI text: navigation | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/i18n/locales/en/navigation.json |
| A15 | UI text: tasks | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/i18n/locales/en/tasks.json |
| A16 | UI text: settings | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/i18n/locales/en/settings.json |
| A17 | UI text: task review | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/i18n/locales/en/taskReview.json |
| A18 | UI text: onboarding | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/i18n/locales/en/onboarding.json |
| A19 | Task constants (columns, states) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/constants/task.ts |
| A20 | Model and profile constants | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/constants/models.ts |
| A21 | Constants folder (ideation, roadmap, changelog) | https://github.com/AndyMik90/Aperant/tree/v2.7.6/apps/frontend/src/shared/constants |
| A22 | App config constants | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/constants/config.ts |
| A23 | Terminal store (limit of 12) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/renderer/stores/terminal-store.ts |
| A24 | Queue settings (parallel cap) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/renderer/components/QueueSettingsModal.tsx |
| A25 | Agent manager (flags for the runners) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/main/agent/agent-manager.ts |
| A26 | App updater | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/main/app-updater.ts |
| A27 | Usage monitor | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/main/claude-profile/usage-monitor.ts |
| A28 | Account scorer | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/main/claude-profile/profile-scorer.ts |
| A29 | Spec complexity tiers | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/spec/complexity.py |
| A30 | Spec phases README | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/spec/phases/README.md |
| A31 | Agent prompt files | https://github.com/AndyMik90/Aperant/tree/v2.7.6/apps/backend/prompts |
| A32 | Agent base (retry and pause limits) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/agents/base.py |
| A33 | Coder loop | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/agents/coder.py |
| A34 | QA loop | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/qa/loop.py |
| A35 | QA report (recurring issue rule) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/qa/report.py |
| A36 | SDK client setup (sandbox, permissions) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/core/client.py |
| A37 | Worktree manager | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/core/worktree.py |
| A38 | Workspace README (merge limits) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/core/workspace/README.md |
| A39 | Merge system folder | https://github.com/AndyMik90/Aperant/tree/v2.7.6/apps/backend/merge |
| A40 | Command registry README | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/project/command_registry/README.md |
| A41 | Shell security hook | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/security/hooks.py |
| A42 | Phase config (models, thinking budgets) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/phase_config.py |
| A43 | Spec runner (command-line flags) | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/backend/runners/spec_runner.py |
| A44 | Beta: sign-in resolver | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/auth/resolver.ts |
| A45 | Beta: subscription token fetch | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/providers/oauth-fetch.ts |
| A46 | Beta: shell validator | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/security/bash-validator.ts |
| A47 | Beta: shell tool | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/tools/builtin/bash.ts |
| A48 | Beta: QA loop | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/orchestration/qa-loop.ts |
| A49 | Beta: build orchestrator | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/orchestration/build-orchestrator.ts |
| A50 | Beta: parallel executor | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/orchestration/parallel-executor.ts |
| A51 | Beta: session runner | https://github.com/AndyMik90/Aperant/blob/develop/apps/desktop/src/main/ai/session/runner.ts |
| A52 | Discussions, sorted by top | https://github.com/AndyMik90/Aperant/discussions?discussions_q=sort%3Atop |
| A53 | Product site | https://aperant.com |
| A54 | Repository record (stars, dates, licence) | https://api.github.com/repos/AndyMik90/Aperant |
| A55 | API profile constants | https://github.com/AndyMik90/Aperant/blob/v2.7.6/apps/frontend/src/shared/constants/api-profiles.ts |

Comparable tools and vendor rules.

| Code | What | URL |
|---|---|---|
| R1 | Vibe Kanban README | https://github.com/BloopAI/vibe-kanban |
| R2 | Vibe Kanban shutdown notice | https://www.vibekanban.com/blog/shutdown |
| R3 | Conductor home | https://www.conductor.build/ |
| R4 | Conductor: workspaces and branches | https://www.conductor.build/docs/concepts/workspaces-and-branches |
| R5 | Conductor: workflow | https://www.conductor.build/docs/concepts/workflow |
| R6 | Conductor: checks | https://www.conductor.build/docs/reference/checks |
| R7 | Conductor: agent modes | https://www.conductor.build/docs/concepts/agent-modes |
| R8 | Conductor: FAQ | https://www.conductor.build/docs/faq |
| R9 | Conductor: parallel agents | https://www.conductor.build/docs/concepts/parallel-agents |
| R10 | Conductor: harnesses | https://www.conductor.build/docs/reference/harnesses |
| R11 | Kiro: specs | https://kiro.dev/docs/specs/ |
| R12 | Kiro: feature specs | https://kiro.dev/docs/specs/feature-specs/ |
| R13 | Kiro: documents home | https://kiro.dev/docs/ |
| R14 | Kiro: models | https://kiro.dev/docs/models/ |
| R15 | Kiro: pricing | https://kiro.dev/pricing/ |
| R16 | Spec Kit README | https://github.com/github/spec-kit |
| R17 | Spec Kit quick start | https://github.github.io/spec-kit/quickstart.html |
| R18 | BMAD-METHOD README | https://github.com/bmad-code-org/BMAD-METHOD |
| R19 | BMAD: how it works | https://docs.bmad-method.org/start/how-bmad-works/ |
| R20 | Claude Squad README | https://github.com/smtg-ai/claude-squad |
| R21 | Crystal README (deprecation notice) | https://github.com/stravu/crystal |
| R22 | Nimbalyst README | https://github.com/nimbalyst/nimbalyst |
| R23 | OpenHands README | https://github.com/OpenHands/OpenHands |
| R24 | Task Master README | https://github.com/eyaltoledano/claude-task-master |
| V1 | CLI vendor: legal and compliance page | https://code.claude.com/docs/en/legal-and-compliance |
