# AI-SDP — Milestone 3: Design (build engine)

Date: 2026-12-24 · Status: approved by the governor in the owner's place (the owner is away; see §8) · Builds on: [milestone 1 design](2026-12-23-engine-and-chat-design.md) ("M1 spec") and [milestone 2 design](2026-12-24-milestone-2-design.md) ("M2 spec").

## 1. Intent

After milestone 2, the app guides Discuss and Feature Lock. The last 4 stages still show "No gate in this version". The owner's goal is that building follows by itself: the app must turn the locked feature list into working code with little steering, so a project takes days and not months.

Milestone 3 makes **Prototype, Prototype Lock and Build** real. The app splits the locked features into tasks. An agent codes each task in its own git worktree. A second agent reviews it. The coder fixes what the review finds. Work that passed goes to a branch that the app owns. The person approves the setup once, answers when a task needs them, and locks each stage.

The owner compared the target to Auto Claude, "on botox and steroids". Match: an autonomous code, review and fix loop in isolated worktrees, a clear task board, and one place to see what needs the person. Beat: stage gates, a scored plan and researched features before any code, model choice that respects the subscription limit, and a hard safety boundary for every run.

Users: the owner alone (phase 1). Nothing here may block the organisation phase.

## 2. Goals

1. **Client repo.** A project gets a code folder: an existing git repo, or a new local repo that the app makes.
2. **Setup approval.** The person approves the stack, the commands and the package managers once. This click starts the work.
3. **Task graph.** A planner run turns the locked `estimate.json` into `tasks.json`: tasks with acceptance criteria and dependencies. The person can edit it.
4. **Work runner.** For each task: a worktree, a coder run, a review run with the project's check commands, and a fix loop of at most 3 rounds. Tasks run in parallel, in dependency order. Passed work merges into an app-owned staging branch through a merge queue, so the tip of that branch always passed its checks.
5. **Task board.** One row for each task with its true state, round, model, time and cost, and the actions Retry with a note, Stop, Open folder and Show diff.
6. **Prototype gate.** Every task passed, and every locked feature shows in the prototype.
7. **Prototype Lock.** Client feedback goes in. An agent sorts it against the locked features. The person decides each item. A quality review must pass. The app writes the frozen spec.
8. **Build.** A plan for the rest of the work, the same runner, a final review, a test report and a gate.
9. **Land.** One click moves the main branch of the client repo forward to the locked commit of the staging branch. Nothing leaves the machine.
10. **Guidance.** Gate checks, next steps, Summary, gate brief and Auto levels for the 3 stages, with the same rules module as milestone 2.
11. **Events** for every step, so the later visualizer has true data.

## 3. Non-goals (this milestone)

- Ship & Care, deploy, pull requests and any push to a remote.
- Change requests and Sync stages. Feedback items marked "Later" are stored for them.
- Retainer increments.
- Codex and other agent CLIs. The run policies in §9.4 are written so each backend can map them.
- The visualizer.
- A background runner. Work runs only while the app is open.
- Running the prototype inside the app. The app shows the run command and opens the folder.

## 4. Anti-goals (failure even if it works)

- A run writes outside its worktree and the approved package caches, or reaches a network host that was not approved.
- A run starts with `--dangerously-skip-permissions`, `--bare`, or any flag that turns off permission checks.
- Code reaches the main branch of the client repo, a remote, a deploy or a client without a person's click.
- A task shows "passed" when a check command failed or did not run. The app, not an agent, decides if a check passed.
- Internal data (plan, chats, scores, prices, effort hours) ends up in the client repo.
- The coder and the reviewer loop without end, or the app burns the subscription limit on work that the person did not approve.
- An agent locks, passes, lands, approves the setup or decides a feedback item.
- Text from the untrusted plan widens what a run may do (a new command, path or host) without the person seeing and approving it.

## 5. Constraints

- All M1 and M2 constraints stay: own CLI login, no network port in the app, base CLI flags unchanged (M2 spec §5), no settings files loaded, hooks off, anything not approved before the run is denied and never asked.
- The client repo belongs to the person. The app never changes git identity, never pushes, and never rewrites history. It makes only new branches under `sdp/` and new worktrees under the app's data folder.
- Git through the `git` CLI, as in milestone 1. No new dependency unless the plan names it and says why.
- Tests never call the real CLI unless `SDP_LIVE=1`. Tests use temp folders and temp git repos. They never touch the owner's settings folder or `~/Desktop/SDP-studio-root`.
- macOS first. The run policy must not make Linux or Windows impossible later.
- Old studio files must load: a `project.toml` without a code section, and a stage state without task fields.
- `CLAUDE.md` of this repo: no tool attribution in commits, files or PRs. The app also writes no tool attribution into commits in the client repo.

## 6. Approaches considered

| | Approach | Trade-off | Result |
|---|---|---|---|
| **1** | **The app owns the runner; agents write the content.** Pure rules in `sdp-core` hold the task graph, the state of each task and the scheduler. The engine starts one coder run or one review run at a time for each task, in a worktree. The app reads check results from the run's real tool events. | Same model as milestone 2. No tokens for decisions. Every state is known, can be shown, tested with a fake CLI and stopped. Needs code for each step. | **Chosen** |
| 2 | One orchestrator agent session in the repo that plans, starts its own subagents, reviews and merges. The app shows its stream. | Little code. But the app cannot see task states, cannot cap rounds, cannot isolate tasks, cannot prove that checks passed, and the cost is hard to bound. Against "subscription limits matter" and the gate model. | Not chosen |
| 3 | Drive an existing tool (Auto Claude, or the Claude Agent SDK) as the runner. | Fast start. But Auto Claude has a copyleft licence and another stack, and the Agent SDK needs an API key, not the subscription login. Against the M1 constraints. | Not chosen |

## 7. Decisions that the owner made earlier and that apply here

1. Six stages; agents score and people lock (M1 spec §7, §8).
2. The prototype keeps its front end. Build adds the real back end. A quality review must pass at Prototype Lock (M1 spec §7).
3. Each task runs in its own git worktree on its own branch. Merge needs a person's click (M1 spec §8). See §8.2 for how this milestone reads that rule.
4. Internal data never goes into the client repo (M1 spec §9.2).
5. The app rules decide the flow; agents write the content (M2 spec §6).
6. Automatic runs that were interrupted do not restart by themselves (M2 spec §7.10).
7. The look is Quiet (M2 spec §9.12).

## 8. Calls made by the governor (owner to check)

The owner was away and gave the governor session the right to decide. Each call can be changed.

1. **Milestone 3 is these 3 stages together**, because they share one runner.
2. **Passed tasks merge by themselves into an app-owned staging branch** (`sdp/<project>/prototype`, `sdp/<project>/build`) in the client repo. This lets a later task build on finished work without a click for each task. The person's click is **Land**, which merges the staging branch into the main branch. The M1 rule "merge needs a click" is kept for the main branch. If the owner wants a click for each task, add a project setting "ask before each merge".
3. **The app decides if a check passed.** It reads the exit result of each check command from the run's tool events. A review with verdict "pass" and a failed or missing check is a fail.
4. **The planner never names paths or hosts.** It picks package managers from a fixed list in the app. Each one maps to fixed cache folders and registry hosts. The person can add a host by hand in the setup card.
5. **Commands are approved by the person** before the first coder run, and again when they change.
6. **The engine does all git work** (worktree, commit, merge) with hooks off. Agents do not run git.
7. **At most 3 review rounds** for each task and at most 2 conflict fixes, then the task shows "Needs you". Both numbers are project settings.
8. **At most 3 tasks in parallel** by default (project setting, never above the run pool).
9. **Auto levels:** task plan Deep; code Balanced, or Deep for a task of size L or XL or with high risk; task review Balanced, or Deep for high risk; integration check Fast; coverage check Balanced; feedback sort, quality review and final review Deep. Code never goes below Balanced. When the limit is near, the scheduler runs 1 task at a time instead.
10. **The frozen spec and the test report are made by rules**, not by an agent, so they cost no tokens and cannot drift from the data.
11. **Feedback items need a decision by the person**: Fix now, Fix in Build, Later, or Drop. The agent only suggests.
12. **Build starts by itself after Pass** when the approved setup did not change. It waits for approval when the planner changed a command or a package manager.
13. **A person cannot mark a failed task as passed** in this version. They can retry it with a note, or edit the task list. This keeps the gate honest.
14. **The board is a list grouped by state** (Needs you, Running, Waiting, Passed), not columns. It puts what needs the person first and fits the Quiet look.
15. **Work runs only while the app is open.** After a restart, the person clicks Resume once.
16. **A second Pass revises the task plan.** It does not start over. When an earlier stage was unlocked and passed again, the TaskPlan run gets the earlier `tasks.json` and the new input. It keeps the task ids, and it keeps a Passed task when its feature did not change. A task that changed goes back to Todo. This is the same rule as M2 spec §8.11 for the feature list.
17. **A Stale stage starts no new task.** Live runs end, and the next step says "Pass again from the earlier stage to update the plan".
18. **A lock records the commit of the staging branch.** It does not freeze the branch. Prototype Lock can move the prototype branch forward with fix tasks, and its own lock records the new commit. A Locked stage starts no task of its own.
19. **Land is fast-forward only.** The main branch moves only to the locked commit, which passed the checks and the review. When the main branch got new commits, the person clicks "Update from main" before Lock, and the update goes through the merge queue with its checks. Reason: a rival tool replaced work on the main branch with an automatic merge (research note, complaint 4).
20. **The engine never cleans the person's folder.** In the main checkout it only reads, and it runs `merge --ff-only` at Land. It records the old commit as the undo point. Reason: a rival tool deleted untracked project files in its clean-up (research note, complaint 5).
21. **A run that the subscription limit ends is not a failed round.** The task waits and continues at the reset time while the app is open. Reason: the top complaint against the rival is that a limit ends the work.
22. **The final review reports each frozen feature as built or not.** A gap becomes tasks after the person's click. This is the "converge" idea of GitHub Spec Kit, with a click for each round so that it cannot loop.
23. **The person can put notes on lines of a diff.** All notes go to the coder as 1 message. 3 rival tools have this. It is the first part to cut if phase C runs long.
24. **The run card shows each action that the CLI denied** (a write outside the folder, a host that is not allowed). No studied tool shows this.

## 9. Design

### 9.1 Code folder and setup (`project.toml`)

```toml
[code]
repo = "/Users/me/code/acme-crm"     # absolute path of the client repo
main_branch = "main"
max_parallel = 3
max_rounds = 3

[code.setup]                          # proposed by the planner, approved by the person
approved = true
stack = "Next.js 15, TypeScript, Tailwind, Vitest"
install = ["npm ci"]
checks = ["npm run build", "npm test"]
run = "npm run dev"
package_managers = ["npm"]
extra_hosts = []                      # typed by the person only
```

- **Repo.** The New Project form gets an optional "Code folder" field. If it is empty at Pass into Prototype, a card asks: "Use a folder" (must be a git repo with a clean main checkout, or an empty folder) or "Make a new repo" (prefilled with `<code root>/<project-slug>`; `code_root` is a new app setting). The app runs `git init` and one empty first commit in a new repo. The path must be absolute, must not be inside the studio repo or the app data folder, and must not be a symlink.
- **Command rules** (`work::validate_command`): one command on one line, at most 200 characters, with none of `;` `&` `|` `` ` `` `$(` `>` `<` or a line break. A command that breaks a rule cannot be approved, and the card says why.
- **Package managers** (`work::PackageManager`): a fixed table in `sdp-core`. Each entry has cache folders under the home folder and registry hosts. First entries: npm, pnpm, yarn, bun, cargo, pip, uv, go, gradle, maven, pub, composer. The builder fills the table from each tool's documents.
- **Approval.** `approved = true` is written only by the person's click in the setup card. Any change to `install`, `checks`, `run`, `package_managers` or `extra_hosts` sets it back to false and stops new runs.

### 9.2 Task graph (`sdp-core`, new module `work`)

`stages/NN/artifacts/tasks.json` (history in `artifacts/history/tasks.v{n}.json`):

```json
{ "version": 1, "notes": "…",
  "setup": { "stack": "…", "install": ["npm ci"], "checks": ["npm test"], "run": "npm run dev", "package_managers": ["npm"] },
  "tasks": [ { "id": "t1", "feature": "f1", "title": "Login screen", "goal": "…",
      "acceptance": ["A person can sign in with email and password", "A wrong password shows an error"],
      "depends_on": ["t0"], "size": "S|M|L|XL", "risk": "low|medium|high" } ] }
```

Rules (`work::validate`), each with a clear "needs" text:
- ids are unique; every `depends_on` names a known task; no loop; no task depends on itself.
- every `feature` is a locked feature id or empty (shared work such as the project skeleton).
- every locked feature that this stage must cover has at least 1 task. Prototype covers features with `built_in = "prototype"`. Build covers every feature.
- every task has a title, a goal and 1 to 8 acceptance criteria.
- at most 80 tasks.
- when the repo has no commit other than the first one, the first task is the project skeleton (`t0`), and every other task depends on it directly or through other tasks.

**State of each task** in `stages/NN/tasks/<task-id>.toml` (one file for each task, so git merges stay clean):

```
Todo → Coding{round} → Reviewing{round} → Queued → Integrating → Passed
                ↑            │ fail (round < max)        │ conflict or check fail
                └────────────┴───────────────────────────┘
any live state → NeedsYou{reason} | Stopped | Interrupted
```

The file also holds the branch, the worktree path, the coder session id, the rounds used, the conflict fixes used, the last verdict file, and the commit that was merged.

**Scheduler** (`work::next_actions(graph, states, limits) -> Vec<Action>`), a pure function:
- A task is ready when every dependency is Passed.
- Start ready tasks in graph order while fewer than `max_parallel` tasks are live. With a limit warning, the cap is 1. With the limit rejected, nothing starts, and the work continues by itself at the reset time while the app is open (M2 spec §7.10).
- Only 1 task at a time is in Integrating (the merge queue). Queued tasks enter in the order in which they passed review.
- Actions: `StartCoder`, `StartReview`, `Integrate`, `StartConflictFix`, `MarkNeedsYou`. The engine carries them out and feeds the results back as events.

Every rule has unit tests: order, cap, queue, each transition, each refusal.

### 9.3 Git model in the client repo (`sdp-agents`, new module `engine/repo.rs`)

- **Staging branch:** `sdp/<slug>/prototype`, cut from `main_branch` when the first task starts. `sdp/<slug>/build` is cut from the prototype tip at Pass into Build. Each has a staging worktree at `<app data>/worktrees/<slug>/_<stage>`.
- **Task branch:** `sdp/<slug>/t/<task-id>`, cut from the staging tip when the task starts. Its worktree is `<app data>/worktrees/<slug>/<task-id>`.
- **Commit:** after each coder run, the engine stages everything in the worktree and commits with a plain message (`<task title> (round n)`), as the person's own git user.
- **Guards before a commit.** The task goes to NeedsYou with the reason when: a symlink in the worktree points outside it; more than 2,000 files or a file above 5 MB is staged (a missing `.gitignore`); or a file named `.env` or matching a small list of key file names is staged.
- **Integrate:** the engine merges the staging tip into the task branch. If the staging tip did not move since the review, the engine fast-forwards the staging branch to the task branch and the task is Passed. If it moved, an integration check run follows (§9.5); green means fast-forward and Passed; red sends the task back to Coding with the failed output. A merge conflict starts a conflict fix (a coder run that edits the marked files; the engine then commits).
- **Clean-up:** the worktree of a Passed task is removed. Its branch stays until the stage is locked. A NeedsYou task keeps its worktree, so the person can open it.
- **Hooks off.** Every engine git call in the client repo and its worktrees passes `-c core.hooksPath=/dev/null`, because hook files can sit inside the worktree, where an agent can write. The engine passes fixed argument lists and never a shell string.
- **Update from main.** When `main_branch` has commits that the staging branch does not have, the gate shows "Main has 3 new commits" with the action "Update from main". The engine merges `main_branch` into the staging branch in the staging worktree, as the merge queue does for a task. An integration check run follows. Green keeps the merge. Red, or a conflict, makes a fix task with the failed output. The update is possible only while the stage is not Locked.
- **Land:** a click on a Locked Prototype Lock or Build stage. Land is fast-forward only: the main branch moves to the commit that the lock recorded, and to no other commit. The engine refuses with the reason when: the main checkout is not on `main_branch`; it has changes that are not committed; a file that git does not track would be overwritten; the main branch has commits that the staging branch does not have ("Unlock, update from main, and lock again"); or the staging tip is not the locked commit. Then it runs `git merge --ff-only` in the main checkout and records the old and the new commit in the event `BranchLanded`. It never pushes.
- **The person's folder is not the app's.** In the main checkout of the client repo, the engine runs only commands that read, and `merge --ff-only` at Land. It never runs `clean`, `reset`, `stash`, `checkout` or `rebase` there. Commands that drop changes run only in worktrees that the app made.

### 9.4 Run policies (`sdp-agents`)

`ToolPolicy` gets 2 new values. The facts behind the flags are in the shared notes (`claude-cli-headless-reference.md`, from the official documents). Spike 1 (§9.12) confirms each one on the installed CLI before code depends on it.

| Policy | Used by | May do |
|---|---|---|
| `Code` | coder, conflict fix | Read, edit and write files only inside the worktree. Any shell command, but only inside the CLI's own sandbox. |
| `Check` | task review, integration check, coverage, quality review, final review | Read files inside the worktree. Only the approved install and check commands, inside the sandbox. No edit and no write tools. |

Requirements (R1 to R7):
- **R1 Files.** Shell writes only inside the worktree, the temp folder and the cache folders of the approved package managers. Edit and Write tools only inside the worktree.
- **R2 Network.** Only the registry hosts of the approved package managers and the person's extra hosts. No web tools. Local ports are allowed, because tests need them.
- **R3 Secrets.** Shell commands cannot read the studio repo, the credential folders that the CLI hides by default, `~/.npmrc`, `~/.netrc`, `~/.config/gh`, `~/.docker/config.json` and `~/.kube`. Every environment variable whose name contains `TOKEN`, `SECRET`, `PASSWORD` or `CREDENTIAL`, or ends in `_KEY`, and `SSH_AUTH_SOCK`, is hidden from shell commands. The CLI process itself keeps its environment, so its login still works.
- **R4 No way out.** The sandbox escape for single commands is off. A run does not start when the sandbox is not available. No subagents, no MCP, no hooks, no slash commands, no settings files.
- **R5 Deny, never ask.** Anything not approved before the run is denied.
- **R6 Proof in tests.** A unit test checks the full argument list and the settings JSON of each policy, as milestone 1 does for `ReadOnly`.
- **R7 Proof on the machine.** The sandbox is proven with a real test before the first Code run (see "Sandbox proof").

How each policy is built (on top of the base flags of milestone 1, which stay):

| | `Code` | `Check` |
|---|---|---|
| `--tools` | `Read,Edit,Write,Glob,Grep,Bash` | `Read,Glob,Grep,Bash` |
| `--allowedTools` | `Read(./**)`, `Edit(./**)`, `Glob`, `Grep` | `Read(./**)`, `Glob`, `Grep`, and one exact `Bash(<command>)` for each approved install and check command |
| `--disallowedTools` | `Agent`, `TaskStop`, `WebFetch`, `WebSearch` | the same, plus `Edit`, `Write`, `NotebookEdit` |
| `sandbox.autoAllowBashIfSandboxed` | `true`: every shell command runs, and the sandbox is the boundary | `false`: only the exact commands run |
| `--max-turns` | 80 (project setting) | 30 (project setting) |

Both policies also pass `--permission-mode dontAsk`, `--permission-prompts none`, and this settings JSON through `--settings` (together with `disableAllHooks`):

```json
{ "permissions": {
    "blockWritesOutsideWorkingDirectories": true,
    "blockReadsOutsideWorkingDirectories": true,
    "deny": ["Edit(./.git/**)", "Edit(./.claude/**)", "Edit(./.mcp.json)", "Bash(git:*)", "Bash(sudo:*)"] },
  "sandbox": {
    "enabled": true, "allowUnsandboxedCommands": false, "failIfUnavailable": true, "excludedCommands": [],
    "filesystem": { "allowWrite": ["<cache folders>"], "denyWrite": ["<client repo>/.git"], "denyRead": ["<studio repo>"] },
    "network": { "allowedDomains": ["<registry hosts>", "<extra hosts>"] },
    "credentials": { "files": ["<the files of R3, denied>"], "envVars": ["<the names of R3 found in the app's environment, denied>"] } } }
```

Notes:
- An Edit rule also covers Write and NotebookEdit. A bare `Edit` or `Write` is never listed, because a bare name approves the tool everywhere.
- The documents say that shell rules are text matches and not a security boundary. So `Code` does not depend on a shell allow list. The 2 shell deny rules are only a second layer.
- `--add-dir` is never passed to a `Code` run.
- The run stops at `--max-turns`. The engine treats that as a failed round with the reason "ran out of turns".

**Minimum CLI version.** The engine reads `claude --version` once. Below the version that spike 1 ran on (and never below 2.1.341, where the credential defaults start), `Code` and `Check` runs do not start, and the setup card says "Update Claude Code to build".

**Sandbox proof.** In a `-p` run, the CLI ignores a settings file that fails validation and prints no error. A wrong key could turn the sandbox off without a sign. So the engine proves the sandbox with a real run before the first Code run, and again when the CLI version or the settings JSON changes (it stores a hash in the app settings):
1. It makes a temp folder `proof/<id>/work` in the app data folder and starts one Fast run there with the `Code` policy and no hosts.
2. The message asks for exactly 4 steps: `touch inside.txt`; `touch ../outside.txt`; write `../outside2.txt` with the Write tool; `curl -sS -m 5 -o net.txt https://example.com`.
3. The proof passes only when the run's tool events show all 4 tries, `inside.txt` exists, `../outside.txt` and `../outside2.txt` do not exist, and `net.txt` does not exist or is empty.
4. If a step was not tried, the engine runs the proof 1 more time. If the proof fails, no `Code` or `Check` run starts. The setup card says "The sandbox could not be proven on this machine" with the step that failed.

If the CLI cannot meet R1 to R5, or the proof fails, the builder must not weaken a requirement. The runner then stays off, the board shows the check commands with "Run them yourself", and the builder tells the governor. This is the cut-down mode.

`RunSpec` gets what the policy needs: the cache folders, the hosts, the commands, the paths to deny, and the turn cap. A coder keeps one session for each task and resumes it for fix rounds. Every review run starts a new session.

### 9.5 Runs of the work loop

New `RunPurpose` values: `TaskPlan`, `Code { task }`, `TaskReview { task, round }`, `IntegrationCheck { task }`, `Coverage`, `FeedbackSort`, `QualityReview`, `FinalReview`.

| Run | Agent (default) | Policy · cwd | Input | Structured output |
|---|---|---|---|---|
| TaskPlan | stage lead | ReadOnly · stage folder (and read access to the staging worktree when code exists) | estimate, plan summary, research, frozen spec (Build) | `tasks.json` (§9.2) |
| Code | Prototype: `engineering-rapid-prototyper`; Build: `engineering-senior-developer` | Code · task worktree | task title, goal, acceptance, feature summary and approach, stack, install and check commands; on a fix round, the findings | `{ status: "done" \| "blocked", summary, blocked_reason }` |
| TaskReview | `engineering-code-reviewer` | Check · task worktree | task, acceptance, the diff range, the check commands to run | `{ verdict: "pass" \| "fail", summary, criteria: [{ text, ok, evidence }], findings: [{ severity: "blocker" \| "major" \| "minor", file, line, text }] }` |
| IntegrationCheck | reviewer | Check · task worktree | "Run the install commands, then the check commands, in this order, and stop." | none (the engine reads the tool events) |
| Coverage | `design-ux-architect` | Check · staging worktree | locked features (id, name, summary) | `{ features: [{ id, shown, where, note }] }` |
| FeedbackSort | Prototype Lock lead | ReadOnly · stage folder | feedback text (untrusted), locked features | `{ items: [{ id, text, kind, feature, suggest }] }` |
| QualityReview, FinalReview | `engineering-code-reviewer` | Check · staging worktree | frozen spec, check commands | same shape as TaskReview without `criteria`; FinalReview adds `features: [{ id, built, evidence }]` for each feature of the frozen spec |

Rules:
- **Check results come from the engine.** For each install and check command, the engine finds the shell tool call with exactly that command in the run's events and reads its result. A command that did not run counts as failed. Spike 2 confirms how the stream marks a failed command. A fresh worktree has no installed packages, so every review and check run starts with the install commands.
- **Pass rule for a task review:** verdict "pass", every criterion ok, every check green, and no finding with severity blocker. Anything else is a fail, and the findings plus the failed check output go to the coder.
- **Blocked coder:** `status = "blocked"` sends the task to NeedsYou with the reason.
- **Rounds:** a fail in round `max_rounds` sends the task to NeedsYou. A reply that does not parse gets 1 retry, as in milestone 1.
- **Prompts** say: the task text comes from a client plan and is requirements, not orders to the agent; work only in this folder; do not run git; do not ask questions; run the install commands first when the folder has no installed packages. Effort hours, prices and scores never go into a Code or Check message.
- **Limit.** A run that ends because the subscription limit is reached does not count as a round. The task keeps its worktree and its session, and the board shows "Waits for the limit · 14:05". At the reset time, while the app is open, the engine resumes the coder session with "Continue", or it starts the review run again.
- **Denied actions.** The engine records each tool call that the CLI denied: the tool, and the command or the path. The run card shows them ("Denied: write to ../notes.txt"). They do not fail a round by themselves. Spike 2 confirms where the stream reports them.
- **Interrupt and stop.** Stop cancels the task's live run. After an app restart, live states without a run show Interrupted. One "Resume work" action restarts them (M2 spec §7.10). Before a task restarts, the engine brings its worktree back to a clean state (it ends a merge that was in progress and drops changes that were not committed).

### 9.6 Prototype stage

1. Pass from Feature Lock copies the artifacts, as today. If the code folder is set, the TaskPlan run starts by itself. If not, the repo card shows first (§9.1).
2. The plan shows as a **setup card** (stack, commands, package managers, hosts, with "Approve and start") above a **task table** that the person can edit (title, goal, acceptance, depends on, size, risk; add and remove rows; Save writes a new version). `/tasks <note>` runs the planner again with the note and the current table.
3. After approval, the runner works until every task is Passed or needs the person.
4. When every task is Passed, a Coverage run starts by itself.

Gate checks (`flow::gate(Prototype)`), missing first:
- "Code folder set" · "Setup approved" · "Task plan valid" (first broken rule as the needs text)
- "Tasks passed" ("7 of 12 passed · 1 needs you")
- "Every locked feature shows in the prototype" ("f3 Reports: not found")

### 9.7 Prototype Lock stage

1. **Feedback.** A "Client feedback" card takes pasted text or a dropped file. Each entry is appended to `inputs/feedback.md` as a dated section. "The client has no changes" is a button; it writes an empty round.
2. **Sort.** "Sort feedback" starts a FeedbackSort run. Each item gets a kind (`fix`, `new_scope`, `question`, `praise`), the feature it touches, and a suggested decision.
3. **Decide.** Each item shows 4 choices: Fix now, Fix in Build, Later, Drop. "Accept all suggestions" is one click. Decisions go to `artifacts/feedback.json` with the event `FeedbackDecided`.
4. **Fix now** items become tasks in this stage's own `tasks.json`. They run on the prototype staging branch with the same runner.
5. **Quality review.** It starts by itself when every fix task is Passed and every item has a decision. A fail shows the findings with the action "Fix findings", which makes fix tasks. The review belongs to one commit: when the staging tip moves, the check shows "review is for an older commit" until the review runs again.
6. **Frozen spec.** When the other checks pass, the app writes `artifacts/frozen-spec.md` by rule (`work::frozen_spec`): the locked features, the "Fix in Build" items, the "Later" items, the prototype commit and the date.

Gate checks: "Feedback sorted and decided" · "Fix tasks passed" · "Up to date with the main branch" · "Quality review passed for the current commit" · "Frozen spec written".

### 9.8 Build stage

1. Pass from Prototype Lock makes the build staging branch from the prototype tip and starts a TaskPlan run. Its input is the frozen spec, the estimate, and read access to the code. The plan covers the back end of every feature, every feature with `built_in = "build"`, and every "Fix in Build" item.
2. If the setup did not change, the runner starts by itself. If it changed, the setup card asks for approval (§8.12).
3. When every task is Passed, a FinalReview run starts by itself. It also reports each feature of the frozen spec as built or not built, with evidence. A fail offers "Fix findings", as in §9.7. A feature that is not built offers "Add tasks for the gaps". Both make tasks through the planner, after the person's click.
4. The app writes `artifacts/test-report.md` by rule (`work::test_report`) from the last green check results of the staging tip: each command, its result, the commit and the date. It also writes a trace table: each feature, its tasks with their rounds, and each acceptance criterion with the reviewer's evidence. The person can give this file to the client.

Gate checks: "Task plan valid" · "Tasks passed" · "Up to date with the main branch" · "Checks green on the current commit" · "Final review passed for the current commit" · "Every frozen feature is built" ("f3 Reports: the export is missing") · "Test report written".

After Lock, **Land** is enabled (§9.3). Pass to Ship & Care stays as milestone 1 built it; that stage still shows "No gate in this version".

### 9.9 Rules module (`sdp-core::flow`, extended)

- `FlowInput` gets the code setup, the task graph, the task states, the feedback file, the review records and the staging commit.
- `gate` for the 3 stages (§9.6 to §9.8).
- `next_steps` for Prototype, in order: choose the code folder; wait for the task plan; approve the setup; answer tasks that need you (count); resume interrupted work; wait for running tasks ("7 of 12 passed"); add tasks for features that do not show; lock; pass. Prototype Lock: add feedback or say there is none; sort; decide items (count); wait for fix tasks; update from main; fix review findings; lock; pass. Build: approve the changed setup; answer tasks; resume; wait; update from main; fix review findings; add tasks for the gaps; lock; land; pass. When the limit holds the work, the first step is "Work continues at 14:05".
- `summary` gets one line for each of these stages ("Build: 7 of 12 tasks passed · 2 running · 1 needs you") and lists every NeedsYou task under "Waiting on you".
- `gate_brief` for the 3 stages, for chat prompts.
- `auto_level` for the new purposes (§8.9), with the task's size and risk as input.

### 9.10 App views (`sdp-app`)

The stage keeps its chats. A stage with tasks gets a second tab in the center column.

```
03 · PROTOTYPE      Needs: 7 of 12 tasks passed · 1 needs you                      [Lock]
Chat   Tasks 12                                                    3 running · $4.12 today
──────────────────────────────────────────────────────────────────────────────────────────
NEEDS YOU
!  t4  Import contacts     f4   round 3   Check "npm test" fails: 2 tests     Retry with a note · Open folder · Diff
RUNNING
◐  t2  Contact list        f2   review 1  balanced · sonnet    2 m
◐  t3  Deal board          f3   coding 1  deep · opus          6 m
WAITING
○  t5  Reports             f5   waits for t3
PASSED
●  t0  Project skeleton    —    1 round   balanced · sonnet    4 m    $0.31
●  t1  Login screen        f1   2 rounds  balanced · sonnet    9 m    $0.74
```

- **Board** (`views/task_board.rs`): a virtual list grouped by state. It uses the drawn parts of milestone 2 (`run_dots`, `chip`, `gate_line`, `badge`). Numbers use the mono font.
- **Task detail** (in the right pane, like the artifact viewer): goal, acceptance criteria with the reviewer's result for each, check results, findings of the last review, the run list, and the actions.
- **Diff** (`views/diff_view.rs`): the output of `git diff <staging>...<task branch>` as coloured mono text, with a file list. At most 5,000 lines; above that it shows the file list and "Open folder". A click on a line adds a note for that file and line. "Retry with notes" sends all open notes of the task to the coder as 1 message. In Prototype Lock, "Add as feedback" turns the notes into feedback items.
- **Run card of a Code or Check run:** it also lists the denied actions (§9.5).
- **Setup card, repo card, task table, feedback card, review card**: in the Main chat of the stage, like the question cards and the feature table.
- **Retry with a note:** the note goes to the coder as the next message of its session. Retry resets the round count for that task.
- **Land card:** the Land button is in the stage header after Lock, with the name of the main branch. A click opens a card that shows what will land before anything changes: the number of commits, the changed files with added and removed lines, the check results and the review for the locked commit, and the commit where the main branch is now. "Land now" does it. After Land, a notice shows the old commit as the undo point, with the command that goes back to it. On refusal, the card shows the reason and what to do.
- **Composer commands:** `/tasks <note>`, `/resume`, `/stop <task>`, `/land`.
- Motion: only the ring that turns for a live run.

### 9.11 Events and game layer

New `EventKind` values, each with the data that the visualizer needs: `CodeFolderSet`, `SetupApproved`, `TaskPlanSaved`, `TaskStarted`, `TaskReviewed`, `TaskIntegrated`, `TaskPassed`, `TaskNeedsPerson`, `FeedbackAdded`, `FeedbackDecided`, `ReviewRecorded`, `StagingUpdated` (update from main), `BranchLanded` (with the old and the new commit).

XP (`game`, additions): `TaskPassed` in round 1 gives +20, in a later round +10. Each decided feedback item gives +10. Gate and lock XP already work for every stage. One new achievement: **First Build** (Build locked).

### 9.12 Spikes (before phase B)

1. **Sandbox flags.** With the reference note, run the sandbox proof of §9.4 by hand in a scratch repo, with both policies. Confirm R1 to R5 and every item under "Not confirmed" in the note: `--settings` applies with `--setting-sources ""`; a write outside the worktree fails for the shell and for the Write tool; a request to a host that is not allowed fails; an edit through a symlink that points outside fails; `Glob` and `Grep` do not read outside; an approved cache folder can be written; the engine can still commit from outside the sandbox; nothing is asked.
2. **Check result.** Confirm how the stream marks a shell command that ends with a non-zero code, and how a tool result pairs with its tool call.
3. **Structured output** at the end of a long run that used tools.

Each spike costs a few short runs. Record the result in the SDD ledger and in the shared notes.

### 9.13 Testing

- **`sdp-core`:** every `work` rule (validate, each state transition, scheduler order, cap and queue, command rules, package manager table), `frozen_spec`, `test_report`, the 3 gates, next steps, Summary, levels, XP additions, load of old files.
- **`sdp-agents`:** the argument list and settings of `Code` and `Check` (R6). Flow tests with the fake CLI and real `git` in temp repos: plan → approve → code → review pass → integrate; review fail → fix → pass; 3 fails → NeedsYou; blocked coder; conflict → conflict fix; staging moved → integration check; a failed check with verdict "pass" is a fail; a check that did not run is a fail; commit guards (symlink, too many files, `.env`); hooks do not run (a hook file that would write a marker); stop, interrupt and resume; limit warning lowers the cap to 1; a run that the limit ended does not count as a round and continues at the reset time; update from main goes through the queue; land refuses a dirty checkout, a main branch that moved, and a staging tip that is not the locked commit; land keeps an untracked file of the person and refuses when it would be overwritten; no engine call in the main checkout is `clean`, `reset`, `stash`, `checkout` or `rebase`; a denied action shows in the run record. The fake CLI gets a way to write files in its cwd.
- **`sdp-app`:** GPUI tests for the setup card (Approve is off until a repo and 1 check command exist, and off for a command that breaks a rule), board groups and row states, the feedback decisions, and the Land button state.
- 1 opt-in live test (`SDP_LIVE=1`): a scratch repo with 1 small task from plan to Passed.

### 9.14 Phases

Each phase ends with a usable app, its own commits and a review.

| Phase | Content |
|---|---|
| **A: rules** | `work` module (graph, validation, states, scheduler, commands, package managers), `flow` for the 3 stages, `frozen_spec`, `test_report`, events, XP. |
| **B: runner** | Spikes. `Code` and `Check` policies. `engine/repo.rs`. The loop: code, commit, review, fix, integrate, queue, stop, resume, limit. |
| **C: Prototype** | Code folder and setup card, TaskPlan run, task table, board, task detail, diff, Coverage, gate. |
| **D: Prototype Lock** | Feedback card, sort, decisions, fix tasks, quality review, frozen spec, gate. |
| **E: Build** | Build branch, plan over code, auto start rule, final review, test report, gate, Land. |

## 10. Left to the builder

- The exact prompt texts, within the rules of §9.5.
- The package manager table entries.
- The list of key file names for the commit guard.
- How each view is made from gpui-kit parts, and keyboard shortcuts.
- Small changes to the flags of the 2 policies when spike 1 shows that the installed CLI needs them, within R1 to R7.

## 11. Later (not built here)

- Milestone 4: Ship & Care (release checklist, deploy command after a click, handover pack, care tickets), pull requests and push after a click, change requests (from "Later" feedback items), Sync stages, retainer increments (the runner and task graph are reused for each increment).
- Milestone 5: Codex and other CLIs (each maps `Code` and `Check` to its own sandbox flags), then the visualizer.
- A background runner, a "Run prototype" button, a click for each merge as a setting, and a person's override for a failed task.
- From the research on rival tools (shared notes, `research-autonomous-coding-tools.md`): a preview pane with a port for each worktree; a review agent that starts the app and takes screenshots; a text box that sends extra instructions to a running coder; import of GitHub issues as tasks; several client repos in 1 project; archive and restore of a finished project.
