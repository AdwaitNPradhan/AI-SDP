# AI-SDP — App shell: Design

Date: 2026-12-24 · Status: approved by the governor in the owner's place (2026-12-24) · Builds on: [milestone 1 design](2026-12-23-engine-and-chat-design.md) ("M1 spec"), [milestone 2 design](2026-12-24-milestone-2-design.md) ("M2 spec") and the code at `2ee4180`.

Visual references (open them in a browser): [docs/design/app-shell-quiet.html](../../design/app-shell-quiet.html) shows the pages in the Quiet look. [docs/design/app-logo.html](../../design/app-logo.html) shows the logo and icon proposal.

## 1. Intent

The owner asked for the parts of the app that sit around the stage chats: "home page, settinggs page, and other necessary stuff, with notifications, alerts, agents, finetunings and the app logo".

Today the app opens on the first project. Its 4 settings live in a file that no screen shows. A push to the team stops with "no remote", and the only fix is a terminal. Nobody can browse the 225 agents. Nothing tells the owner that a run ended while another window was in front. The app has no icon and no name in the Dock.

This design makes AI-SDP a complete Mac app. The owner opens it and sees what needs them. They change how the app and its agents work on a screen, not in a file. The app calls them back when work waits. Every page keeps the Quiet look of the M2 spec.

Users: the owner alone (phase 1). Nothing here may block the organisation phase (M1 spec §1).

## 2. Goals

1. **Home.** The app opens on a Home page for all projects. It shows what needs the person now, each project with its stage and runs, and the recent activity.
2. **Settings.** One page holds everything that is now a fixed value or a file edit: the studio folder and its git remote, the agents folder, models, cost and run limits, the look, and notifications.
3. **Push that works.** The person adds the git remote in Settings. Each push problem says what to do.
4. **Notifications and alerts.** The app tells the person in the app and through macOS when work waits on them, a run failed, runs are done, a gate passed, a push failed or a limit is reached. One switch mutes the notifications.
5. **Agents page.** The person browses all agents, sees which stage uses which agent, turns agents on and off, adds their own agents, and changes the agents of a stage.
6. **Tuning.** The person sets the model, the effort, extra instructions and tool limits for an agent, for a stage, and for one agent in one stage. Each run shows the tuning that it used.
7. **Logo and icon.** The app gets a mark in the Quiet look, a macOS icon set, and a real `AI-SDP.app`.
8. **The rest of a Mac app.** A menu bar, first-run checks, a keyboard shortcuts sheet, a command palette, an About page and project settings.

## 3. Non-goals

- A change to what the M2 spec decides. The Summary sheet, next steps, chips, run circles, XP and the Quiet tokens stay as they are.
- Model training. "Fine-tuning" means run settings here (§7.1).
- A setting that adds a tool to a run.
- Automatic push. Pull and merge inside the app.
- An inbox page or a bell icon. A usage dashboard. Search across chats.
- Shortcuts that the person can change.
- Automatic updates, notarization and a signed release. Windows and Linux packages.
- Settings for the Codex, Gemini CLI and OpenCode backends.
- Delete of a project. Archive is enough (§10.10).

## 4. Anti-goals (failure even if it works)

- One burst of runs sends more than 1 banner.
- A setting widens the tools of a run, or removes a safety flag of the CLI call.
- A tuning changes a score and leaves no visible trace.
- Home becomes a dashboard: charts, counters, or numbers that the person does not need to act.
- A number on a screen does not come from real data.
- A notification shows plan text, a question or an answer. A notification holds only the project name, the stage name and counts.
- The app pushes, pulls or changes the git identity without a click.
- A new settings key makes an old `settings.toml` or `project.toml` fail to load.
- An agent file or a tuning that came through git makes the app read a file outside the studio repo.

## 5. Constraints

All constraints of the M1 spec and the M2 spec stay. These facts are new. They were checked on the owner's machine on 2026-12-24, except where a line says something else:

- **GPUI already sends system notifications.** `gpui` 0.3.0 has `App::show_system_notification`, and `gpui-component` 1.1.0 has `Notification::system()` with a click handler. No new crate is needed. A notification with the same id replaces the earlier one. A click brings the app to the front.
- On macOS the app must run from a bundled `.app`. Under plain `cargo run` GPUI writes 1 log line and sends nothing. The first notification makes macOS ask for permission. GPUI asks for banners and sound only, not for the Dock badge, and it sets no sound.
- GPUI shows a banner also when the app is in front. So the app itself must decide when to send one.
- GPUI has no call for the Dock badge and no call that reads the notification permission.
- Not checked yet: whether a bundle with an ad-hoc signature gets the permission question on macOS 27, and whether macOS keeps the permission after a new build (§10.15).
- From macOS 26, the system gives every app icon the same rounded shape. Apple accepts a square 1024 px picture or a layered Icon Composer file. Reports say that the Dock puts an icon of another shape on a grey plate. Xcode 27.2 with `actool` and Icon Composer is on the machine.
- An unlock writes no event today. It writes a line in the thread and a commit.
- `gpui-component` 1.1.0 already has these parts: a settings page (`setting`), a command palette (`command`), a sheet, key labels (`kbd`), tables, switches and a searchable list.
- GPUI has `App::set_menus` (menu bar), `App::on_reopen`, `App::open_url` and `App::reveal_path`.
- Claude CLI 2.1.357 has `--effort <low|medium|high|xhigh|max>`, `--max-budget-usd <amount>` (print mode only), `--fallback-model <model>` and `claude auth status --json`.
- A run has few tools today. `ToolPolicy::ReadOnly` gives `Read`. `ToolPolicy::Research` gives `WebSearch` and `WebFetch`.
- The app has no bundle today: no `Info.plist`, no icon file.
- The agent files have the front matter `name`, `description`, `color`, `emoji`, `vibe`. `AgentDef` reads `name`, `description` and the body.
- Chrome and `rsvg-convert` are on the machine, so the build can make icon PNG files from SVG.
- A separate session builds milestone 2 in the same files (`workspace.rs`, `sidebar.rs`, `main.rs`, `settings.rs`, `engine/mod.rs`). So this work starts after the milestone 2 phase that each part needs (§10.12).

## 6. Approaches considered

| | Approach | Trade-off | Result |
|---|---|---|---|
| **1** | **Pages in the one window, rules in `sdp-core`.** Home, Agents, Settings and the small pages show in the main area, next to the M2 sidebar. Pure functions decide the tuning of a run, who gets which notification, and what Home lists. Settings of this Mac stay in `settings.toml`. Everything about agents goes in the studio repo. The pages use the parts that `gpui-component` already has. | One window to learn. The rules cost no tokens and are easy to test. The work touches files that milestone 2 also touches, so the order matters. | **Designer's pick** (§8.1) |
| 2 | Separate windows for Settings and Agents, as many Mac apps do. | More native. But 3 windows must stay in step, each needs its own layout, and it is far from the T3 Chat feel that the owner asked for. | Not chosen |
| 3 | No pages. The person edits TOML files, and agents stay in Finder. Add only the remote and notifications. | Cheapest. But it does not give the Home page, the Agents page or tuning on a screen, which the owner asked for. | Not chosen |

## 7. Decisions made by the owner

1. **Fine-tuning means run settings:** the model, the effort, extra instructions and tool limits, for each agent and for each stage.
2. The app opens on the **Home page** with projects, what needs the person now, and recent activity.
3. Notifications cover: run done or failed, gate passed, waiting on the person, push failed. There is **a way to mute** them. They show in the app and through macOS.
4. The Agents page lets the person **browse** the bundled agents, **see** which stage uses which agent, turn agents **on and off**, and **add their own**.
5. The look is **Quiet**, as in the M2 spec. No cyberpunk feel.

## 8. Decisions made by the governor in the owner's place

The owner was away. The owner asked a governor session to decide in the owner's place. The owner can change each decision later.

1. **Agents and tunings live in the studio repo, in git.** The file `studio.toml`, the folder `agents/` and each `project.toml` hold them. The team gets them with a push, and each change is a commit, so a score jump can be traced to a tuning change.
2. **Home is for all projects, Summary stays for one project.** Home is built from the M2 Summary of each project, so the 2 views cannot disagree. Home does not replace the Summary button.
3. **A toast is 1 quiet line in the top bar** for 4 seconds. It covers no button.
4. **The Agents page also changes the agents of a stage** (add, remove, make lead), for one project and for new projects.
5. **Other pages:** first-run checks, the shortcuts sheet, the command palette, About, project settings and the menu bar are in. A full usage page, search across chats and automatic updates are later.
6. **The logo is concept A, "Lock point", on the green plate.** The proposal page keeps the other concepts, so the owner can change the choice.
7. **Signing and notarization stay with the owner.** The build makes a release `AI-SDP.app` with an ad-hoc signature (§10.8).
8. **Settings of this Mac, and the badges that the person has seen, live in the app settings folder.** They never go into the studio repo.
9. **Notifications come only from real events.**
10. **The work lands in 2 steps if phase 3 is late:** first phases 0 to 2, then phase 3 (§10.15).

## 9. Calls made by the designer (owner to check)

1. **A more exact scope wins.** For model and effort the order is: the composer choice for one message → this agent in this stage → this agent → this stage → the Settings level for the purpose → Auto. A stage tuning is the default of the stage, and an agent tuning beats it. (An earlier message to the owner had stage before agent. This order is easier to explain.)
2. **Not every field overrides.** Extra instructions of all scopes apply together. Tools that any scope removes stay removed. The lowest dollar limit and the lowest time limit win.
3. **Gate runs obey only the tuning for the agent in that stage** (in `project.toml`). The agent tuning and the stage tuning of the studio do not change a score run or a feature-list run. This keeps M2 spec §8.2: one edit cannot move the scores of every project.
4. The tuning panel also has **a dollar limit and a time limit** for each run. The owner named 4 fields. The tool limit does little today (§10.6), and the owner cares about cost.
5. **"If the model is busy, use the next level down"** is 1 switch in Settings, not a tuning field. It is off by default and never applies to gate runs.
6. **Settings are for this Mac. The Agents page is for the studio.** Each page says where it saves.
7. **Off agents** do not show in the `@` pop-up or in a stage picker. An agent that a stage uses cannot be turned off.
8. A person's own agent always gets **its own id**. To change a bundled agent, the person duplicates it and puts the copy in the stage.
9. **No alert for a failed run.** The M2 run card, the M2 next step and Home already show it. Alerts are for problems of the app: push, sign-in, the studio folder, the limit and the budget.
10. **macOS notifications go out only when AI-SDP is not the front app.** In the front app, the toast line shows, but not for the stage that is on the screen.
11. **No sound.** GPUI sets none, and the look is quiet.
12. **Closing the window hides it.** The app and its runs keep working, and a click on the Dock icon shows the window again. Quit asks first when runs are live.
13. **The number of web questions for each score can only go down** (0 to 5). A higher number would raise the risk that M2 spec §9.3 accepted.
14. **The CLI call gets 3 optional flags:** `--effort`, `--max-budget-usd` and `--fallback-model`. The flag list of the M1 and M2 specs stays, and no flag is removed. One small function of its own adds the 3 flags, so this change does not collide with the run policies of milestone 3.
15. The bundle id is **`com.fleapo.ai-sdp`**. macOS ties the notification permission to it, so it must not change later.
16. **Archive, not delete,** for projects.
17. **The day budget pauses only the runs that the app starts by itself.** A run that the person starts with a click always runs.
18. **A bundled agent wins over a studio agent with the same id.** A file from git cannot replace the agent that scores a plan.
19. **Off only hides an agent.** A stage that already uses the agent keeps it, so a change from a teammate cannot stop a run.
20. **No zoom setting now.** The M2 layout uses fixed sizes, so a zoom would scale only a part of the screen.

## 10. Design

### 10.1 Shell: pages, sidebar, top bar, menu bar, window

The main area shows 1 page at a time. The pages are: Home, a stage (the M1 and M2 view), New project, Agents, Settings, Achievements (M2) and Project settings. The sidebar and the top bar stay.

```
┌ top bar 48 px ──────────────────────────────────────────────────────────┐
│ ◔ AI-SDP   Home        · Beta Shop · Feature Lock: ready to lock ·  5h 38% │
├ sidebar 248 px ┬─────────────────────────────────────────────────────────┤
│ Home           │                                                         │
│ Projects     + │   one page                                              │
│  Acme CRM      │                                                         │
│   ● Discuss 72 │                                                         │
│   ○ Feature …  │                                                         │
│  Beta Shop     │                                                         │
│                │                                                         │
│ Agents         │                                                         │
│ Settings       │                                                         │
│ Lv 3 · 420/600 │                                                         │
└────────────────┴─────────────────────────────────────────────────────────┘
```

- **Sidebar.** A **Home** row is at the top. It shows the count of things that need the person, when the count is not 0. The projects follow, as in M2. The rows **Agents** and **Settings** are at the bottom, above the M2 XP line. The open page has the selected style of the M2 chat row. Archived projects do not show.
- **Top bar.** The mark and "AI-SDP" are at the left, and a click opens Home. Next comes the project name on a stage page, or the page title on other pages. The middle holds the toast line (§10.7). The right side keeps the M2 controls on a stage page. On every page it shows "Muted" when notifications are muted, and the M2 limit readout.
- **Alert line.** One line under the top bar shows the most important alert, with its action and a close button. "+2 more" opens Home (§10.7).
- **Menu bar** (`App::set_menus`):

  | Menu | Items |
  |---|---|
  | AI-SDP | About AI-SDP · Settings… `⌘,` · Mute notifications `⌘⇧M` · Hide `⌘H` · Quit `⌘Q` |
  | File | New Project `⌘N` · Push to Team |
  | Edit | Undo · Redo · Cut · Copy · Paste · Select All |
  | View | Home `⌘1` · Agents `⌘2` · Command Palette `⌘K` · Next Stage `⌘]` · Previous Stage `⌘[` · Right Panel `⌘I` |
  | Help | Keyboard Shortcuts `⌘/` |

- **One place for pages.** A new file `crates/sdp-app/src/pages.rs` holds the `Page` type and the 1 function that opens a page. The workspace asks it which view to draw. A new page or a new stage view plugs in there. A stage page keeps its own tabs, for example the Tasks tab of milestone 3.
- **One shortcuts table.** A new file `crates/sdp-app/src/shortcuts.rs` holds every shortcut once: keys, label, group and action. `bind_keys`, the menus, the shortcuts sheet and the command palette all read it. The 4 shortcuts of milestone 1 move into it. The shortcuts that the M2 spec leaves to its builder (pop-ups, Summary, chapters) go into the same table.
- **Window.** The app remembers the window size and place. Closing the window hides it (§9.12). `App::on_reopen` shows it again. When runs are live, Quit asks: "3 runs are working. Quit and stop them?" Then the M2 quit handler cancels them.

### 10.2 Home

Home answers 3 questions in this order: what needs me, where is each project, what happened.

```
Home

Needs you  3
  Acme CRM · Discuss          Answer 3 questions · about +9          ›
  Acme CRM · Discuss          Check 1 web answer                     ›
  Beta Shop · Feature Lock    Ready to lock                          ›

Projects                                              + New project
  Acme CRM    Acme Ltd    ●─○─○─○─○─○   Discuss · 72 of 80   ◐○○   2 min ago
  Beta Shop   Beta GmbH   ●─◐─○─○─○─○   Feature Lock · ready to lock   Yesterday

Recent
  Today
  10:42   Acme CRM · Discuss     Scored 72 (round 2)
  10:40   Acme CRM · Discuss     Research done: Payments for EU B2B
  Yesterday
  17:05   Beta Shop · Discuss    Locked (version 1)
```

- **Layout.** One centered column of at most 760 px, the same as the thread. No cards, few lines: the sections are type and space, as in the mockup.
- **Needs you.** For each project, Home takes `Engine::summary(project)` (M2) and keeps every next step whose action is not `StepAction::None`. A click does what the M2 chip does: it opens the stage and starts the step. Order: Lock and Pass first, then questions, web answers, re-score, retry, and the rest. Home shows 6 rows, and "and 4 more" opens the full list. With nothing to do, the section says "Nothing waits on you." and, when runs are live, "2 runs are working."
- **Projects.** One row for each project that is not archived, the newest activity first. A row has: the name and the client; the 6 stage dots (M2 part `stage_dots`, drawn in a row); the current stage with its score or its first missing gate check (from `Summary.stages`); the run dots of live and waiting runs (M2 part `run_dots`); and the time of the last activity. A click opens the current stage. The row menu has Summary (the M2 sheet), Project settings, Mute notifications and Show in Finder. "Show archived (2)" is under the list.
- **Current stage.** The first stage that is Active, GatePassed or Stale. If there is none, the last Locked stage. If there is none, Discuss.
- **Recent.** The last 12 events of all projects, grouped by day. "Show more" loads 50. A click opens the place. Only these event kinds show:

  | Event | Line |
  |---|---|
  | `StageEntered` | Started {stage} |
  | `ScoreRecorded` (M2) | Scored {total} (round {n}) |
  | `AnswersSubmitted` (M2) | Sent {count} answers |
  | `FeatureListSaved` (M2) | Saved the feature list (version {n}) |
  | `GatePassed` | Gate passed |
  | `StageLocked` | Locked (version {n}) |
  | `StageReopened` (new in this design) | Unlocked: {reason} |
  | `StageStale` | Went out of date |
  | `RunDone` of a research run | Research done, with the title of the run when the record has one |
  | `RunFailed` | Run failed: {agent} |

  `Engine::reopen` writes the new event `StageReopened` with the reason. Older unlocks do not show in Recent.

- **No projects.** Home shows the mark, "Start your first project", 1 sentence and the New project button.
- **Rules.** A new module `crates/sdp-core/src/home.rs` has pure functions: `needs_you(project, stage, steps) -> Vec<NeedItem>`, `order_needs`, `current_stage(stages)` and `activity_line(event) -> Option<String>`. `Engine::home()` and `Engine::recent(limit)` build the data. This design reads `Summary.next` as the steps of the current stage. If milestone 2 builds it in another way, `Engine::home()` calls `flow::next_steps` for each open stage. Home costs no tokens. It updates from the same `EngineUpdate` batches as the Summary, and only for the project that changed. The events for Recent load off the UI thread, so the first frame does not wait for them.

### 10.3 Settings

The page uses the `setting` part of `gpui-component`: a list of sections at the left, a search field, and groups of rows. Each row has a label, a short help text and 1 control. A change saves at once. The page says at the top: "These settings are for this Mac."

| Section | Setting | Default | Notes |
|---|---|---|---|
| **General** | Theme | System | System, Light, Dark. |
| | Score needed to pass, for new projects | 80 | 1 to 100. The New project form starts with it. |
| **Studio** | Studio folder | (set at first run) | Change… and Show in Finder. A change restarts the engine. The app refuses it while runs are live. |
| | Commits as | (read from git) | Read-only. The app never sets the git name. |
| | Branch | (read from git) | Read-only. |
| | Remote | none | A URL field with Save, Test and Remove (§10.4). |
| | Push | | "4 commits are not pushed." and the Push to team button. |
| **Agents and models** | Agents folder | Bundled with the app | Or a folder that the person chooses. This exists today as `agents_dir`. |
| | Claude program | `claude` | Shows the path that was found, the version and "Signed in" or "Not signed in". Check runs the test again. |
| | Default model | Auto | Auto, Fast, Balanced, Deep (M2 `default_model`). |
| | Level for each purpose | Auto | Chat, Research, Question research, Chat brief (M2 `purpose_levels`). Score and Feature list show "Deep (fixed)". |
| | Model for each level | `haiku`, `sonnet`, `opus` | 3 text fields with Reset. A change of the Deep model warns: "Scores before and after this change cannot be compared." |
| | If the model is busy | Wait | Or "Use the next level down" (`--fallback-model`). Never for gate runs. |
| **Cost and limits** | Runs at the same time | 4 | 1 to 8. |
| | Time limit for one run | 30 min | 5 to 120. Today this is the fixed `RUN_TIMEOUT`. |
| | Dollar limit for one run | Off | $0.10 to $50 (`--max-budget-usd`). |
| | Today and the last 7 days | | A readout only: "Today about $1.84 · 23 runs. Last 7 days about $9.12." The cost of a day is the sum of the cost of all runs that ended on that day, in local time, from the run records. |
| | Warn me when today's cost passes | Off | An alert and a notification, once a day. |
| | Pause automatic runs when today's cost passes | Off | Automatic runs are the research runs that the app starts by itself after a score. They wait, and a next step says "Start 3 research runs (paused by today's budget)". A click starts them. |
| | Web questions to research for each score | 5 | 0 to 5. 0 turns it off. |
| | When the limit is near, Auto uses a lower level | On | The M2 rule, as a switch. |
| **Notifications** | See §10.7. | | |
| **Shortcuts** | The list of §10.10, read-only. | | |
| **About** | See §10.10. | | |

Every new key has a default, so an old `settings.toml` loads. New limits apply to the next run (`Engine::set_limits`). A change of the studio folder, the agents folder or the Claude program builds the engine again, and the app refuses it while runs are live.

### 10.4 Studio remote and push

- **Save** runs `git remote add origin <url>`, or `git remote set-url origin <url>` when `origin` exists. The app accepts only these forms: `https://…`, `ssh://…`, `user@host:path`, and an absolute folder path. It refuses a URL that starts with `-` or contains `::`, because git can run a program for such a URL.
- **Test** runs `git ls-remote --heads origin` with a 15-second limit and shows "Connected" or the reason.
- **Push** stays a click (M1 spec §8). When the branch has no upstream, the push is `git push -u origin HEAD`. Later pushes are a plain `git push`. A push has a 60-second limit.
- The app never asks for a password and never stores one. Git uses the person's own key or credential helper. `GIT_TERMINAL_PROMPT=0` stays, so git fails and does not wait.
- The git calls for the remote run with `GIT_ALLOW_PROTOCOL=https:ssh:file`. So git itself refuses every other transport, also for a URL that was changed outside the app.
- **Push problems become an alert** with 1 action:

  | Problem | Alert text | Action |
  |---|---|---|
  | No remote | The studio repo has no remote. | Add remote (opens Settings › Studio) |
  | Sign-in failed | Git could not sign in to the remote. Run this once in a terminal: `git -C <studio> push` | Copy command |
  | The remote has newer commits | The remote has changes that you do not have. Run this in a terminal: `git -C <studio> pull --rebase` | Copy command |
  | Other | Push failed: {first line of the git error} | Show details |

- The count of commits that are not pushed shows on the Push button: "Push to team (4)".

### 10.5 Agents page

The page says at the top: "Saved in the studio repo. Your team gets it when you push."

```
Agents   225 agents · 3 yours · 14 off        [ Library | By stage ]   Search…   + New agent

All · In use · Yours · Off                  │  Master Plan Architect                       On ●
                                            │  specialized-master-plan-architect · Specialized · Bundled
Specialized  17                        On ● │  Plans and scores a plan before any code is written. Use for …
  Master Plan Architect   lead in Discuss   │  Show prompt
  MCP Builder                               │
Engineering  66                        On ● │  Used in
  Code Reviewer                             │    New projects · Discuss (lead)
  …                                         │    Acme CRM · Discuss (lead)
Other  37                              On ● │
                                            │  Tuning · everywhere                       Reset
                                            │    Model   Auto ▾        Effort  Auto ▾
                                            │    Extra instructions  [                    ]
                                            │    Tools   ☑ Read (needed)
                                            │    Limits  $ off per run · 30 min
                                            │    Score runs do not use this. Set it for one stage.
                                            │  Tuning · in one stage
                                            │    Acme CRM · Discuss    Deep · effort high      Edit
                                            │
                                            │  Last 30 days: 42 runs · middle time 38 s · about $4.60
                                            │  Mention in chat · Duplicate · Show file
```

- **Library view.** The list is at the left (360 px) and the chosen agent is at the right. The search matches the name, the id and the description. The filters are All, In use, Yours and Off.
- **Groups.** The group of an agent is the part of its id before the first dash ("engineering", "design"). A group needs 2 agents or more. The other agents go in "Other". A group header has a count and a switch for the whole group. The switch skips agents that a stage uses.
- **One agent.** The right side shows: the name, the id, the group, the source (Bundled or Yours) and the On switch; the description; "Show prompt" (the M2 viewer, read-only for a bundled agent); "Used in"; the tuning (§10.6); 1 line of real numbers from the run records of the last 30 days; and the actions Mention in chat, Duplicate, Edit, Delete and Show file. Edit and Delete are for the person's own agents only. Delete is refused while a stage uses the agent.
- **On and off** (§9.7). An off agent does not show in the `@` pop-up or in a stage picker. A typed `@id` of an off agent gets the answer "That agent is off. Turn it on in Agents." The switch of an agent in use is disabled and says where it is used. All agents start on. Off only hides an agent (§9.19). When a `studio.toml` from a teammate turns off an agent that a stage uses, the stage keeps it, and the page says "Off, but used in Acme CRM · Discuss".
- **New agent.** The form has: Name; Description (1 line, at most 200 characters, "<what it does>. Use for <triggers>."); Prompt (Markdown); and "Start from" (blank, or a copy of an agent). "Import file…" takes a `.md` file with front matter. The app writes `<studio>/agents/<id>.md` and commits it. The id is the slug of the name. It has only lowercase letters, digits and dashes, at most 64 characters, and it must not equal a bundled id.
- **By stage view.** A selector chooses "New projects" or 1 project. The view has 6 rows, 1 for each stage. Each row shows the agents of the stage as chips, with the lead first and marked. A row has "Add agent" (the same search list). A chip menu has Make lead, Remove, and Tune in this stage. A stage keeps at least 1 agent. A change for a project writes its `project.toml`. A change for new projects writes `studio.toml`. Today those defaults are the fixed list `DEFAULT_AGENTS`. A new project skips an agent of the `studio.toml` list that does not exist. If no agent is left for a stage, the stage gets its agents from `DEFAULT_AGENTS`. A change of the lead of Discuss or Feature Lock in a project that has a score warns: "Scores before and after this change cannot be compared."
- **Loading.** The library is the bundled agents (or the chosen folder) plus `<studio>/agents/`. If the 2 have the same id, the bundled agent wins (§9.18). The page lists the studio file under "Problems" with the text "Same id as a bundled agent. Rename the file." The loader skips a symbolic link and a file over 64 KB (§10.13).
- Each save is 1 commit in the studio repo with a plain message, for example `Add agent my-critic`, `Turn off 11 agents`, `Change agents of 01-discuss (acme-crm)`.

### 10.6 Tuning

A tuning has 6 fields. Each field can be empty, which means "not set here".

| Field | Values | How the run uses it |
|---|---|---|
| Model | Auto, Fast, Balanced, Deep, or an exact model name | `--model`, through the M2 `ModelChoice` |
| Effort | Auto, low, medium, high, xhigh, max | `--effort`. Auto passes no flag. |
| Extra instructions | Text, at most 4,000 characters | Added to the system prompt file, after the stage instructions and before the M2 gate brief |
| Tools off | A set of tool names | Removed from the tools of the run's policy |
| Dollar limit | $0.10 to $50 | `--max-budget-usd` |
| Time limit | 5 to 120 minutes | The run timeout |

**3 scopes, 2 places.**

| Scope | Where it is saved | Set on |
|---|---|---|
| This agent, everywhere | `studio.toml`, `[agents.tuning.<agent-id>]` | Agents page, an agent |
| This stage, all agents | `studio.toml`, `[stages.<stage-dir>.tuning]` | Agents page, By stage, a stage row |
| This agent in this stage | `project.toml`, in the agent's entry of that stage (where `model` is today) | Agents page, a chip in By stage |

**Rules** (a pure function `tuning::resolve` in `sdp-core`, with a unit test for each rule):

1. **Model and effort:** the first scope that sets the field wins, in this order: the composer choice for one message (model only) → agent in stage → agent → stage → the Settings level for the purpose → Auto (M2 `auto_level`).
2. **Extra instructions:** every scope applies. The order in the prompt is stage, agent, agent in stage.
3. **Tools:** the run gets the tools of its policy minus every tool that any scope turns off. The result is never larger than the policy. `tuning::resolve` takes the tool list of the policy as input and has no fixed list. So the rule also holds for a policy that comes later (milestone 3 adds 2). A needed tool cannot be turned off: `Read` for a read-only run and `WebSearch` for a research run. So today 1 switch does something: `WebFetch` off makes a researcher use search results only.
4. **Dollar limit and time limit:** the lowest value of all scopes and of Settings wins.
5. **Gate runs** (Score and FeatureList) take the model, the effort and the extra instructions only from "agent in stage". With none set, the model is Deep, as in M2 spec §8.2. Rule 4 applies to them too.
6. **Near the limit,** the M2 rule lowers the level only when the result of rule 1 is Auto.
7. A tuning for an agent or a stage that does not exist is ignored. The Agents page lists it under "Not used", with Remove.

**Trace.**

- The M2 run readout gets the effort when it is set, and the word "tuned" when any scope applied: "balanced · sonnet · high · 41 s · 12.4k tok · $0.18 · tuned". A hover says which scope set each field.
- `ThreadEntry::RunStarted` gets `effort` and `tuned` (the names of the scopes). Old lines load without them.
- The `ScoreRecorded` event stores the model, the effort and whether a tuning applied. When these differ from the earlier round, the score card says: "The tuning changed since the last round."
- Before the person saves a tuning that changes a gate run, the panel warns: "Scores before and after this change cannot be compared."
- A run that a dollar limit or a time limit stopped ends as failed, with the reason "Stopped: dollar limit" or "Stopped: time limit".

**Checks on input.** An exact model name has only letters, digits and `. _ : [ ] -`, at most 80 characters, and does not start with `-`. Tool names must be in the policy list.

### 10.7 Notifications and alerts

There are 4 ways to tell the person something. Each has 1 job.

| Way | Job | Where |
|---|---|---|
| **Toast line** | Something happened in a place that you do not look at. | 1 line in the middle of the top bar for 4 seconds. A click opens the place. The next toast waits in a queue of at most 3. |
| **macOS notification** | The same, while another app is in front. | Notification Center, through `Notification::system()`. A click brings the app to the front and opens the place. |
| **Alert** | The app has a problem that the person must fix. | 1 line under the top bar until it is fixed or closed. Home lists all alerts at the top of "Needs you". |
| **Dock badge** | A count of what waits on you. | The Dock icon. |

**Kinds** (Settings › Notifications has 1 row for each kind, with a switch for "In app" and a switch for "macOS"):

| Kind | Example text | In app | macOS |
|---|---|---|---|
| Work waits on you | Acme CRM · Discuss — 3 questions wait for you | on | on |
| A run failed | Acme CRM · Discuss — a research run failed | on | on |
| Runs are done | Acme CRM · Discuss — research done, 5 of 5 | on | on |
| A gate passed | Beta Shop · Feature Lock — gate passed, ready to lock | on | on |
| Push failed | Push failed: the studio repo has no remote | — (alert line) | on |
| Limit and budget | The subscription limit is reached. Runs start again at 15:00. Later: Runs can start again. | — (alert line) | on |
| Badge earned (M2) | Badge unlocked: First Lock | on | — |

**Where a note comes from.** After each batch of engine updates, the app builds the "Needs you" list of the changed project again and compares it with the list before. A new item is a "Work waits on you" note. An item has an id made of the project, the stage and the action, so a changed count is not a new item. The first list after the app starts is the base and sends nothing. Run ends, gate changes, push results and M2 limit events give the other kinds. "Runs are done" is sent once, when the last live run of a stage ends, not for each run. The M2 badge toast uses the same toast line.

**Who gets it** (a pure function `notify::decide`, with a unit test for each rule, in this order):

1. Both switches of the kind are off → nothing.
2. Notifications are muted, or the project is muted → nothing.
3. The window is in front and the person already sees it → nothing. This is true for a note about the stage on the screen, and for a kind that shows in the alert line.
4. The window is in front → toast line, if "In app" is on.
5. The window is not in front → macOS notification, if "macOS" is on and the app runs from a bundle. Else nothing.

**One note for one burst.** The app collects notes for 2 seconds. Then it sends 1 note for each stage: the most important one (run failed, then gate passed, then work waits on you, then runs are done). A macOS notification has 1 id for each stage, so a new one replaces the old one.

**Mute.** "Mute notifications" has 3 choices: for 1 hour, until tomorrow (08:00), and until I turn it on. It is in the AI-SDP menu, in Settings, in the command palette and on `⌘⇧M`. While it is on, the top bar shows "Muted" and a click ends it. A project can be muted from its row menu. Mute stops toast lines and macOS notifications. Alerts, Home and the Dock badge stay, because they do not interrupt.

**Alerts.** The alerts are: push failed (§10.4), the Claude program is missing or not signed in, the studio folder is missing, the subscription limit is reached, and today's budget is passed. An alert has an id, so a new alert of the same id replaces the old one. Alerts live in memory. At start, the checks of §10.9 make them again.

**Dock badge.** The badge shows the count of "Needs you" items plus alerts, and nothing at 0. Settings has a switch for it. It needs 1 small macOS call (`NSApplication.dockTile.badgeLabel`) through `objc2-app-kit`, which is already in `Cargo.lock`. This is the only new platform code of this design. Risk: GPUI does not ask macOS for the badge permission, so macOS can hide the badge. A spike checks this (§10.15). If the badge does not show, it is cut, and the count on the Home row of the sidebar does its job.

**Permission.** The first macOS notification makes macOS ask. Settings › Notifications has "Send a test notification" and "Open System Settings", because the app cannot read the permission. When the app does not run from a bundle, this section says: "macOS notifications need the installed app, AI-SDP.app in Applications."

**Words.** A notification holds only the project name, the stage name and counts (§4).

### 10.8 Logo, app icon and the app bundle

- **Logo.** The proposal page shows the concepts. The owner picks 1 (§8.6). The mark is drawn from arcs, circles and lines, has no gradient, works in 1 colour and stays clear at 16 px. The wordmark is "AI-SDP" in Instrument Sans 600.
- **In the app.** The mark shows at 20 px in the top bar, and larger on Home with no projects, on the first-run page and on About. A new drawn part `parts/logo_mark` draws it with a GPUI path, like the M2 `score_ring`, so it follows the theme.
- **Icon sources.** `crates/sdp-app/assets/icon/` holds 2 SVG layers: a full-bleed background and a foreground mark. The 2 layers can also feed Apple's Icon Composer later.
- **Icon set.** A script puts the 2 layers together as a square 1024 px picture with a full background, because macOS cuts the rounded shape itself. It makes the PNG files with `rsvg-convert`: 16, 32, 128, 256 and 512 px, each at 1x and 2x. `iconutil` makes `AppIcon.icns` from them. Below 64 px the script uses a simpler form of the mark, when the proposal page shows that the full form is not clear.
- **Icon check.** A spike looks at the icon in the Dock of macOS 27 (§10.15). If the Dock shows a grey plate around the icon, the builder makes an Icon Composer file from the same 2 layers. `xcrun actool` compiles it to `Assets.car`, and `Info.plist` gets `CFBundleIconName`.
- **Bundle.** A script `scripts/bundle-macos.sh` builds the release binary and makes:

  ```
  AI-SDP.app/Contents/
    Info.plist            CFBundleIdentifier com.fleapo.ai-sdp, CFBundleName AI-SDP, CFBundleExecutable sdp-app,
                          CFBundleIconFile AppIcon, CFBundlePackageType APPL, CFBundleShortVersionString and
                          CFBundleVersion (the workspace version), LSMinimumSystemVersion,
                          NSHighResolutionCapable true, NSPrincipalClass NSApplication
    MacOS/sdp-app
    Resources/AppIcon.icns
  ```

  It then signs the bundle ad hoc (`codesign --force --sign -`) and, with `--install`, copies it to `/Applications`. No new crate is needed. If the spike shows that macOS forgets the notification permission after each build, the script signs with a local certificate that the owner makes once. The script reads the certificate name from an environment variable.
- **Release.** The bundle from the script is the build that the owner gets. The script prints the steps that stay with the owner: how to open the app the first time, and how to sign and notarize it with an Apple Developer ID. `README.md` has the commands to build, test, run and bundle.
- **`cargo run` still works.** It has no macOS notifications, no badge and the default Dock icon.

### 10.9 First run and "Check setup"

The first-run page grows from 1 step to 1 card with checks. The same checks are in Settings › About as "Check setup".

```
◔  Welcome to AI-SDP

Folder for your projects      ~/Studio                      Choose folder…
AI-SDP keeps plans and chats there, in git.

✓  git 2.54 · commits as Your Name
✓  Claude CLI 2.1.357 · signed in
–  No git remote yet. You can add it later in Settings.

Tell me when work waits on me                        Allow notifications

                                                              Start
```

| Check | Good | Not good |
|---|---|---|
| git | "git {version}" | "Install git." Start stays off. |
| git name | "commits as {name}" | "Set your name: `git config --global user.name "…"`" |
| Claude CLI | "Claude CLI {version}" | "Install Claude Code, or set its path in Settings." Start stays off. |
| Claude sign-in | "signed in" | "Run `claude auth login` in a terminal." Start works, and an alert stays until the person signs in. |
| Studio folder | The folder exists and the app can write to it | The reason |
| Remote | "Remote: {host}" | "No git remote yet." This is information only. |
| Agents | "225 agents, 3 yours" | The load error |
| Notifications | (bundle) "Send a test notification" | "Needs the installed app." |

The sign-in check reads only "signed in or not" from `claude auth status --json`. The app does not show, log or store the account.

### 10.10 Other pages

- **Keyboard shortcuts sheet** (`⌘/`). A sheet lists every row of the shortcuts table in groups: General, Go to, Chat, Stage. It uses the `kbd` part.
- **Command palette** (`⌘K`). It uses the `command` part. The entries are: Home, Agents, Settings and its sections, Achievements; each project (opens its current stage) and each stage of the open project; the actions New project, Summary, Push to team, Mute, Theme and Keyboard shortcuts; and, on a stage page, the M2 `/` commands.
- **About.** The mark, "AI-SDP", the version and the commit; Check setup (§10.9); the folders (settings file, agents, studio) each with Show in Finder; and the licences. The licences are the 2 OFL texts of the bundled fonts, which milestone 2 already ships. A list of crate licences is needed before the app goes outside the organisation (§12).
- **Project settings.** A page with: Name (the folder name does not change), Client, Score needed to pass, Stack brief, and Archive. A change of the score in a project that has a score warns: "The gate changes. The scores stay." Archive sets `archived = true` in `project.toml`. The app refuses it while runs are live. Home has "Show archived" to bring a project back. The client repo, the base branch and the check commands wait for the milestones that use them.

### 10.11 Files (changes to M1 spec §9.2)

```
<data dir>/AI-SDP/settings.toml         this Mac. New keys, all with defaults:
                                        theme, new_project_score_bar, claude_program, level_models,
                                        busy_fallback, run_minutes, run_usd, day_warn_usd, day_pause_usd,
                                        question_research_max, lower_level_near_limit,
                                        [notifications] (in_app, system, mute_until, muted_projects, dock_badge),
                                        [window] (size and place)
<studio>/studio.toml                    shared, in git. New file.
<studio>/agents/<id>.md                 the person's own agents. New folder.
<studio>/projects/<slug>/project.toml   new: archived; effort, instructions, tools_off, max_usd, max_minutes
                                        in each agent entry
```

```toml
# <studio>/studio.toml
[agents]
off = ["sales-outbound-strategist"]

[agents.tuning.engineering-code-reviewer]
model = "deep"                 # auto | fast | balanced | deep | an exact name
effort = "high"                # low | medium | high | xhigh | max
instructions = "Name the file and the line for each finding."
tools_off = ["WebFetch"]
max_usd = 2.0
max_minutes = 20

[stages.01-discuss]
agents = ["specialized-master-plan-architect", "product-trend-researcher"]   # for new projects; the first is the lead

[stages.01-discuss.tuning]
model = "balanced"
```

A missing `studio.toml` means: no agent is off, the stage agents are today's `DEFAULT_AGENTS`, and there is no tuning. The app commits `studio.toml` and `agents/` with `git::commit_all` for that path only, as it does for a project folder.

### 10.12 What each part needs from milestone 2

| Part | Needs from milestone 2 (plan task) | Can be built |
|---|---|---|
| Logo files, icon set, bundle script | Nothing. New files only. | Now, next to milestone 2 |
| Shell: pages, sidebar rows, top bar, menu bar, shortcuts table, window | The Quiet layout (A1, A3). The Achievements page (D2) becomes 1 of the pages when it exists. | After phase A |
| Settings page | `ModelChoice`, `purpose_levels`, the level map (A9); the limit rule (A10); the question research cap (A7) | After phase A |
| Studio remote and push | Nothing from milestone 2, but it edits `engine/mod.rs` and `right_panel.rs` | After phase A |
| Toast line and alerts | The top bar (A3). The M2 badge toast (D2) moves to the toast line. | After phase A |
| First run, About | Tokens and fonts with their `OFL.txt` (A1) | After phase A |
| Home | `Engine::summary`, `Step`, `StepAction` (A11); `flow::gate` (A4); the parts `stage_dots` and `run_dots` (A2); `retry_run` (A12); the new events (A5, A6, C2) when they exist | After phase A |
| Notifications | The "Needs you" list of Home; limit events (A10) | After phase A, with Home |
| Command palette | The `/` commands (B6) are added when they exist | After phase A |
| Agents page | The `@` pop-up must hide off agents (B6); the viewer for "Show prompt" (D3) or a plain text view | After phase B |
| Tuning | `ModelChoice` and `Engine::model_for` (A9); `RunStarted` fields and the readout (A10); score rounds and `ScoreRecorded` (A5); the gate brief (B6) | After phase B |

This work adds 1 variant to the M2 type `StepAction`: `StartHeld`, for the research runs that the budget paused. It adds 1 event kind: `StageReopened`.

### 10.13 Security and privacy

- **Tools can only shrink.** `tuning::resolve` never returns a tool outside the policy of the run. A test proves it for every policy.
- **Extra instructions cannot remove a rule.** They sit before the M2 gate brief and the "plans are untrusted data" text in the system prompt. The CLI flags enforce the tool limits, not the prompt.
- **Files from git are data.** `studio.toml` and `agents/*.md` can come from a teammate. The agent loader skips symbolic links and files over 64 KB, so an agent file cannot pull a private file into a prompt. Agent ids and model names are checked (§10.5, §10.6).
- **A teammate's tuning cannot spend without a limit.** The limits in Settings belong to this Mac and always apply.
- **Values from git pass the same checks as the forms.** A value in `studio.toml` or `project.toml` that fails a check is ignored, and the Agents page lists it under "Problems".
- **A teammate's agent or tuning is as trusted as the teammate.** Its text becomes a part of a system prompt. The review step for the team phase is later (§12).
- **Remote URL.** Only the 4 safe forms are accepted, and git gets the list of allowed transports (§10.4).
- **No secrets.** The app does not ask for, show or store a git password, a token or the Claude account.
- **Notifications** hold no plan text (§4). The person can also hide previews in macOS.
- No network listener. Push and the remote test are git calls that the person starts with a click.

### 10.14 Testing

- **`sdp-core`:** unit tests for `tuning::resolve` (each rule of §10.6, the gate-run rule, "tools never grow"); for `home` (which steps need the person, the order, the current stage, each activity line); for `notify::decide` (each rule of §10.7, mute until a time, a muted project) and the burst rule; for `studio.toml` (round trip, a missing file, unknown agents); for the agent groups; and for the load of an old `project.toml` and an old `settings.toml`.
- **`sdp-agents`:** tests through the fake CLI that a tuned run passes `--effort` and `--max-budget-usd`, that a gate run ignores the agent and stage tunings, that the budget pause holds research runs and a click starts them; git tests with a local bare repo for: remote add, set-url, test, first push with upstream, a refused URL, and each push problem of §10.4; the agent loader skips a symbolic link.
- **`sdp-app`:** GPUI tests for: the app opens on Home; a Home row opens its stage; the Agents filter and the switch of an agent in use; a save of a tuning writes the right file; the settings round trip; the toast queue; and the shortcuts table has no key twice.
- **By hand, in the bundled app:** a macOS notification shows and its click opens the stage; the Dock badge counts; the icon looks right in the Dock in light and dark.

Every test uses a temp folder. No test touches the owner's settings folder or the owner's studio folder. No test calls the real CLI, unless `SDP_LIVE=1` is set.

### 10.15 Phases

Each phase ends with a usable app and its own commits. Until milestone 2 is on `main`, this work adds only new files and pure logic with tests. It changes `workspace.rs`, `sidebar.rs`, `main.rs` and `settings.rs` only after the merge of `main`. If phase 3 is late, the work lands in 2 steps: first phases 0 to 2, then phase 3.

| Phase | Content | Starts after |
|---|---|---|
| **0: icon and bundle** | Logo files, icon set, the `AI-SDP.app` script, and the spikes that need the bundle | Now |
| **1: shell and settings** | Pages and sidebar rows, top bar, menu bar, shortcuts table and sheet, window behaviour; the Settings page without the day budget and the notification rows; studio remote and push; toast line and alerts; first-run checks; About | Milestone 2 phase A |
| **2: Home and notifications** | Home; notes, the burst rule, macOS notifications, mute, Dock badge and their Settings rows; the day budget; project settings and archive; command palette | Phase 1 |
| **3: agents and tuning** | `studio.toml`; the Agents page (library, on and off, the person's agents, by stage); the tuning rules, CLI flags, panel and trace | Phase 2 and milestone 2 phase B |

Spikes. Each spike is a small throwaway test before the phase that needs its answer.

| Spike | Before phase | If the answer is no |
|---|---|---|
| The `.icns` icon looks right in the Dock of macOS 27, with no grey plate. | 0 | Icon Composer file and `actool` (§10.8) |
| A bundle with an ad-hoc signature gets the permission question. A notification shows, and a click opens the app. The permission stays after a new build. | 0 | Sign with a local certificate (§10.8) |
| The Dock badge shows. | 0 | Cut the badge (§10.7) |
| `claude auth status --json` says whether the person is signed in. | 1 | Show only "Claude CLI found". The first run shows the sign-in error of the CLI. |
| `--effort` works with each of the 3 level models. | 3 | The panel hides the effort values that a model refuses. |
| The stream says when `--max-budget-usd` stops a run and when `--fallback-model` acts. | 3 | The run ends as failed with the text of the CLI, and the readout shows the model that the stream names. |

## 11. Left to the builder

- How each page is made from `gpui-component` parts, and the pixel details, which follow the mockup.
- The exact texts of the alerts, toasts and checks, within the rules above.
- Whether an old `notice` text of milestone 1 becomes a toast line or an alert.
- The field names of `claude auth status --json` and the stream lines for a stopped or a fallback run, from the spikes.
- How `Engine::recent` reads the events fast enough (for example together with the M2 XP read).
- The macOS icon grid numbers and whether the small icon sizes need the simpler mark.

## 12. Later (not built here)

- A full usage page (cost by day, project and agent).
- Search across chats.
- Automatic updates, a signed and notarized release, and the list of crate licences.
- The team phase: a review step for tunings and agents that arrive through a pull, roles for who may change them, and pull inside the app.
- An Icon Composer icon with dark and tinted forms.
- A zoom setting, when the layout sizes follow the text size.
- Settings for other backends, and tool limits for the build stages when those stages get write tools.
