# AI-SDP: Status

Last update: 2026-12-25 03:29

**The work is not finished.** On `main`: milestones 1 and 2, and since 16:11 the first part of the app shell (Home, the Back button, first run, limits for agent runs). The Settings page, the office view with real data, "You" in the office, and the notifications followed on 25 December. Not on `main`: Agents page, command palette, and the stages from Prototype on.

| Part | State at 03:29 |
|---|---|
| Milestone 2 | **Complete, on `main`: all 23 tasks and the fixes of 4 reviews.** Feature Lock starts its list by itself after Pass; the editable feature table with versions; XP, levels, streak and 8 achievements; the viewer for reports.  No review found a critical fault, and every important fault is fixed. What nobody tried yet is in section 6. |
| App shell | **Part 1 is on `main`:** Home (what needs you, what works, what happened), the Back button on every page, menus and shortcuts, first run with setup checks, a safe settings file, time and money limits for agent runs, the app icon and the script that makes the `.app`. 844 tests pass. A full review by the strongest model found no critical fault, and nothing that blocks. **The Settings page is on `main` since 00:29** (studio folder and team remote, agents and models, cost and limits, look, shortcuts, about). A strong review found 3 faults and a second look found 1 more; all are fixed, each with a test. Not looked at on a screen after the fixes: the question before Remove, the start card with a bad agents folder, a small window, the Tab order, a real remote. **Notifications are on `main` since 01:44:** toasts, macOS notes, mute, the Dock number, a daily cost warning. The real macOS question and the notes were never seen on a screen. **Not built:** agent tuning, Agents page, command palette. Until then, Agents says in plain words that it is not in this build, and what works today. The empty stages from Prototype on say it too. |
| Office view | **On `main` since 01:03, with real projects and agents.** The map is pixel art, all of it our own (a script in the repository draws it): 6 furnished rooms, one for each stage, and small people who walk in, sit down, type and leave. Drag, zoom, a card for each person, a list view, keys, a project menu, and the setting "Office motion". A click on a person opens the chat; Back returns to the same project, view and zoom. A full review by the strongest model found no critical fault; its 2 important faults (too many reads, a lost place after an engine restart) are fixed. 1 read of a project with 50 chats and 501 runs takes 8 ms. **Nobody has seen the page with real data on a screen yet** (the Mac was locked). "You", the owner's own person, walks with the arrow keys, W A S D or a double click |
| Prototype to Ship & Care | **In work, not on `main`.** Milestone 3 has 30 tasks in 5 phases. Phase A (records, gates, checks, 7 tasks) is built, with all corrections of its reviews. Of phase B (the engine that runs the agents, 9 tasks), the safe git layer, the safety rules of the runs, and the prompts and messages are built. Each had an independent review with no critical fault, and a second look at the fixes. They are joined with `main` on 1 branch, and all 1165 tests pass there. 8 more points of a security check and of the second look are in correction. The safety test for each Mac is in work. Of phase C (the screens for Prototype), the task table is built with example data and reviewed; the task board and the setup card are in work. Milestone 4 (Ship & Care) has its design and its plan (43 tasks). Nobody has run a real coding agent with these parts yet. |

**Usage of the account at 03:28 (read from the app):** 79% of the 5-hour allowance, which resets at 04:30; 13% of the weekly limit, which resets on 31 December. Extra usage stays off (the owner keeps the limit). The Mac restarted at about 18:30 on 24 December, so nobody worked until 00:02.

**The Mac has power again since 02:48.** Builds and tests run.

**Next step of each builder (for a restart).** Timers do not survive a restart of the Mac or of the app: 1 message to the governor session starts all of them again.

| Builder | Branch, last commit | Next step |
|---|---|---|
| Build stages, engine | `build-b5` (`b2cb579`: git layer, safety rules, messages and `main` joined, 1165 tests pass), `build-a7` (safety test, B3) | 1. The 8 points of `task-B5-fix3.md` on `build-b5`; 2. finish B3 and review it; 3. merge `build-a7` and `gov-main` into `build-b5`; 4. the task engine there, B6 to B9, then the first part of C1. The first session of this part waits for the owner |
| Build stages, screens | `build-ui` (task table, `8582634`), `build-c4` (task board), `build-c2` in the folder `build-a7fix` (setup card) | All with example data. Task table: the 8 points of `task-C3-fix1.md`. Task board and setup card: finish, then 1 review each. Then join the 3 branches. The real data comes after B6 and C1 |
| Ship & Care | plan in `docs/superpowers/plans/2026-12-25-milestone-4.md` | The design and the plan are ready: 43 tasks in 5 phases, each phase lands alone. The governor read the rules, the 17 choices and the 2 deploy tasks, and accepted them. The start waits for milestone 3 on `main`. The owner said yes to the deploy command, with 1 click for each deploy. 3 questions are open, with a default each (section 14 of the design) |
| App shell | `app-shell-design-8caf6c` (`38363f9`) | Agents page: 2 reviews done. The corrections of the critical fault (chat text lost after a cancelled git rebase) are written, and the last checks run. Then the governor checks the page, and it lands. Then agent tuning, command palette |
| Release safety | on `main` | Done: a clear text when macOS refuses the studio folder. The view of code changes with notes (task C5) is on `main` too, but no page opens it before task C4. |
| Governor | `gov-main` = `main` | Review and land each finished part; then the release app, README and the final UI review |

## 1. Where the product stands

| Part of the vision | State | Where |
|---|---|---|
| Paste a plan and drop documents into a chat | Done | Milestone 1, on `main` |
| An agent scores how precise the plan is | Done | Milestone 1 (rubric of 8 criteria, bar 80) |
| Feature research starts by itself | Done | Milestone 1 (starts when the score reaches the bar) |
| Lock, Pass, and Unlock with a reason | Done | Milestone 1 and `ffd96b2` |
| Question cards, answers, re-score, web answers to check | Done | Milestone 2, phase A, on `main` |
| Gate checklist, next steps, Summary | Done | Milestone 2, phase A, on `main` |
| Auto model choice that respects the subscription limit | Done | Milestone 2, phase A, on `main` |
| Several chats in a stage, message actions, `@` and `/` pop-ups | Done | Milestone 2, phase B, on `main` |
| Feature Lock sets time, approach and order for each feature | Done | Milestone 2, phase C, on `main` |
| XP, levels, streak, achievements; artifact viewer | Done | Milestone 2, phase D, on `main` |
| The "Quiet" look, light and dark | Done for the pages that exist | Milestone 2, phase A, on `main` |
| Home page, first run, logo, script for the `.app` bundle | Done | App shell part 1, on `main` |
| Settings page | Done | App shell, on `main` |
| Notifications | Done | App shell, on `main` |
| Agents page, command palette | In work | Branch `app-shell-design-8caf6c` |
| Building follows by itself (Prototype, Prototype Lock, Build) | In work: plan reviewed, tasks 1 to 6 of 30 built | Milestone 3 (section 4) |
| Ship & Care, change requests, Sync stages, retainer increments | Ordered; the design is written | Milestone 4 |
| Codex and other agent CLIs | Not started | Milestone 5 |
| **Office view**: an interactive office map of the agents, in the style of Gather (new must-have from the owner, 04:25) | Done with real data and "You"; not looked at on a screen yet | `docs/superpowers/specs/2026-12-24-office-view-design.md` (section 12); on `main` |
| **Back button on every page** (request of the owner, 15:15: "dont wanna get stuck just because i went into the chat screen") | Done: it goes back to the exact place before, and to Home when there is no earlier place; text that is not sent stays. Tested by program; nobody pressed it with a real mouse yet. The office view gets it too | On `main` |
| Productivity numbers and the 3D studio | Not started | Later. The events that they need are recorded since milestone 1. |
| Signing and notarization | Left to the owner | Needs the owner's Apple Developer ID |

## 2. Tonight

| Time | Event |
|---|---|
| 03:16 | Milestone 2 spec and plan on local `main` (`ed07be4`, `2ee4180`). |
| 03:50 to 03:57 | Milestone 2 tasks A1 to A3 done on branch `milestone-2` (tokens, fonts, drawn parts, restyle). |
| 04:00 | Governor started. Research on Auto Claude and similar tools started. Baseline check of `main` started. |
| 04:05 to 04:11 | Milestone 2 tasks A4 to A6 done (gate checks, critic schema with question objects, answers and re-score). |
| 04:10 | Both builders got their landing rules. |
| 04:13 | `main` at `2ee4180` is green (format, strict lint, 123 tests) and pushed to `origin`. |
| 04:15 | Milestone 3 spec written and committed on branch `governor-230289` (`0bc305b`). A fresh reviewer now reads it as a builder. |
| 04:18 | App shell spec approved in the owner's place (section 3, items 8 to 13). |
| 04:25 | New must-have from the owner: an interactive office view of the agents, like Gather, "to an extent". Study of the 3 reference folders and of the drawing limits started. |
| 04:24 | Office view spec committed (`f6c5598`). Both studies are in `docs/research/`. A fresh reviewer reads the spec as a builder. The plan is in work. |
| 04:27 | The first session did not start a builder session for the office view (the app does not let the governor start sessions, and the first session must not do it in its place). The governor builds the office view with subagents on branch `office-view`. |
| 04:31 | Research on Auto Claude and 9 other tools is done (section 5). The milestone 3 spec got 6 changes from it (`fcca8a8`). |
| 04:41 | The fresh reviewer of the milestone 3 spec found 7 open questions, 5 contradictions and 8 safety holes. Its main claims were checked against the official CLI documents. The spec has a fix for each (`0111787`, calls 25 to 37). |
| 04:45 | The fresh reviewer of the office view spec found 6 open questions and 10 places where the map could show something untrue. The spec has a fix for each (`3dc26e8`). |
| 04:46 | Milestone 2: 10 of 23 tasks are done on its branch (question cards work). The app shell spec is committed on its branch, and its plan is in work. |
| 04:55 | Early review of the milestone 2 code (tasks A1 to A9) by 3 fresh reviewers: no blocker, 10 things to fix before it lands, 19 small ones. The builder has the list. A real run of the app on `main` with an empty home folder found 3 first-run faults; the app shell builder has them. |
| 05:00 | The docs are on `main` and pushed (`2ee4180..e189080`, docs only). The research notes are now in `docs/research/`. The disk was almost full; see section 7. |
| 05:05 | The usage allowance of the account ran out (it was used up in less than 1 hour by 3 sessions with many parallel subagents). Every session stopped: the governor, both builders and their subagents. The plan for the office view and the plan for milestone 3 part 1 were in work and were cut off. |
| 11:13 | The sessions work again (the allowance came back at 09:10). The governor set 2 rules to make the allowance last: milestone 2 has priority, and each session runs at most 1 subagent at a time. |
| 11:24 | The disk was full a second time and a build failed for it. The governor freed 9 GB (decision 25). |
| 11:30 | Office view: phase A of the plan is written (4 tasks, the pure rules). The first builder works on it. |
| 11:41 | Office view: the 4 tasks of phase A are built (39 tests). The review of task 3 found 1 fault (2 runs with the same start time could change places); it is fixed. Look check of milestone 2 in light and dark: it works; 3 small findings went to its builder. |
| 11:47 | Usage read from the app: 71% of the 5-hour allowance is used (resets 16:10). New rules for the builders (decision 26). The app shell builder pauses after its task in hand. Office view: a clean-up task added 10 tests (49 pass). |
| 11:54 | Usage: 81%. Office view: phase A is complete and reviewed (49 tests); the branch now holds milestone 2 up to its formatted, lint-clean commit `a8196cc`; task 1 of phase B is built. A timer is set for 16:14 to continue after the allowance comes back. |
| 11:58 | The owner answered: keep the limit. Extra usage stays off; the work continues in steps after each reset. |
| 12:04 | The office view plan is complete (18 tasks) and committed. |
| 13:31 | The owner wrote "continue please". Usage is at 0% (resets 18:20). The governor cancelled its 2 timers, released the app shell builder, set the build lock and the pace rule, and started task 2 of the office map page. Milestone 2 continues from `51cad41`. |
| 13:35 | The owner saw the first office map and rejected it. The governor first prepared art from `pixel-office` (MIT licence). |
| 13:40 | The owner decided: "redesign to avoid copyrights. even the sprites." The governor deleted that art before any commit, and drew its own rooms and people with a script. |
| 13:50 | The new office map is committed on `office-view` (`6e80724`). The app shell builder continues with part 1. |
| 14:10 | Milestone 2, phases A and B, landed on `main` with 2 fixes from the review. Usage is above the line; the office view pauses after its task in hand. |
| 14:41 | Usage 49%, the line is 29%. The app shell pauses after its task in hand. |
| 15:05 | All of milestone 2 landed on `main` after 2 more reviews and their fixes. The app shell starts again. |
| 15:15 | The owner asked for a way back from every page. The app shell builder has the order. |
| 15:41 | Milestone 2 is complete: the last review fixes are on `main`. Its builder waits; milestone 3 starts after the review of its plan. |
| 15:52 | **Security fix on `main`.** Before it, the error text of a failed run could hold a web address with a login in it; the app saved that text in the chat file, committed it, and "Push to team" could send it. Found by the review of the app shell. Now each error text is cleaned before it is shown or saved. Limits: a plain API key that stands alone is not found, and a secret that is already in the git history stays there. 1 test that failed on a busy computer is corrected too. |
| 16:05 | The owner asked for all stages from Prototype to the end, in a new session. It started. |
| 16:11 | Part 1 of the app shell is on `main`, before the Settings page, because the owner waits for the Back button. |
| 25 Dec, 01:15 | The session of the build stages hangs since 00:23: its file calls do not return. A macOS permission window for the Desktop folder (opened by a test copy of the app at 00:20) is the likely cause; not proven. The app refused to stop that session, because a message of the owner waits there. Task A7 moved to the branch `build-a7` with all unsaved work. Rule: no app start while the screen is locked, and no test home below the Desktop. |
| 25 Dec, 01:45 | Notifications and "You" landed on `main` (`7022609`), 823 tests. |
| 25 Dec, 01:55 | Phase A of the build stages: all points of 2 reviews corrected (796 tests on its branch, run by the helper). A security check and the last review found 3 more gaps in the rule for test commands; the fixes are in work. |
| 25 Dec, 02:04 | A refused studio folder now gives a clear text and 2 buttons, on `main` with the view of code changes. 844 tests. Not tried with a real refusal by macOS. |
| 25 Dec, 02:07 | Sandbox exits test: `open` and local sockets are blocked. `launchctl` answers, and it is not proven that it starts no job, so the app must prove it on each Mac before the first code run. The Mac is at 17% battery with no charger: at 15% the heavy builds stop. |
| 25 Dec, 02:20 | The battery reached 15% with no charger. All builders saved their work and stopped the builds. |
| 25 Dec, 02:46 | Work goes on without builds: 2 second reviews by reading, and the plan of milestone 4. |
| 25 Dec, 02:48 | The Mac has power. All builders build and test again. |
| 25 Dec, 02:52 | `main` and phase A of the build stages joined on `build-ui`: 1025 tests pass, format and strict lint are clean (run by the governor). |

## 3. Decisions made in the owner's place

Each line is a decision that the owner can change. The reason is after the dash.

1. **Milestone 3 is the build engine** (Prototype, Prototype Lock, Build) — it is the largest gap against "building follows", and it is the part that makes the app comparable to Auto Claude.
2. **Ship & Care, change requests, Sync stages and retainer increments are milestone 4** — they need the build engine first.
3. **The milestone 2 builder builds milestone 3** — it knows the engine code. A new session could not be started from the governor session (the app refused it over Remote Control).
4. **No builder edits a file that another builder owns before that builder has landed** — this prevents lost work. The app shell writes only new files until milestone 2 is on `main`.
5. **Every milestone gets 2 reviews**: one fresh whole-branch review by the builder before it lands, and one by the governor after it lands.
6. **The release `.app` is ad-hoc signed** — signing with a Developer ID and notarization stay with the owner.
7. **Notifications come only from real events** (a run needs you, a run failed, a gate passed, the limit reset, a badge) — the spec forbids invented activity.

8. **App shell: agents and tunings live in the studio repo, in git** — the team gets them with a push, and a score jump can be traced to a tuning change.
9. **App shell: Home is for all projects; Summary stays for one project.** Home is built from the Summary rules, so the 2 views cannot disagree.
10. **App shell: a toast is 1 quiet line in the top bar** — it covers no button.
11. **App shell: the Agents page may change the agents of a stage** — the owner asked only to see them; a screen is safer than a file edit.
12. **App shell: first-run checks, shortcuts sheet, command palette, About, project settings and a menu bar are in.** A usage page, search across chats and automatic updates are later.
13. **Logo: the designer's recommended concept is used.** The other concepts stay on `docs/design/app-logo.html`, so the owner can change it.
14. **Build runs use the Claude CLI's own sandbox, and the app proves the sandbox with a real test before the first coding run** — a wrong setting could turn the sandbox off without a sign. If the proof fails, the app does not code. **The owner should check this decision first.** The CLI's own documents say that this sandbox "isn't a security boundary": a run can send the code that it can read to an approved package host, and the macOS Keychain is not covered. The spec blocks what it can (no secrets readable, own package caches for each project, the Keychain tool blocked and tested, approval on this machine only) and the setup card says the rest in plain words. So build runs are for plans and clients that the owner trusts. The stronger option, a virtual machine, needs a copy of the login token, which the vendor's rules do not allow. Details: milestone 3 spec, §8.25 and §9.4.
15. **Passed tasks merge by themselves into a branch that the app owns. Only the owner's click moves code to the main branch.** Nothing is pushed.

16. **(The look was changed by the owner, see 27.) Office view: a 2D map drawn by the app with plain shapes, in the Quiet look.** No pixel art, no 3D, no image files. Each stage is a room and each agent is a character. A character moves only when a real run changes. The owner has a character too ("You"). The map only opens things; it has no Lock, Pass or Stop.
17. **The governor builds the office view with subagents, and a fresh reviewer checks it** — no new builder session could be started (see 04:27). The rules part starts now, because it adds only new files. The map part starts when milestone 2 is on `main`.

18. **Milestone 3 changes 1 rule of milestone 1: Prototype, Prototype Lock and Build can be unlocked with a reason, also after Feature Lock.** Discuss and Feature Lock stay closed after Feature Lock, because they hold the scope. Reason: a build stage that was locked too early had no way back.
19. **New scope from client feedback cannot be fixed at once in Prototype Lock.** It can only be kept for later or dropped, because milestone 1 decided that a scope change after Feature Lock is a priced change request.
20. **For a retainer project, the owner selects the features of a build by hand** until milestone 4 brings real increments.
21. **The office map never shows a number of its own.** Each count, text, time and cost comes from the same source as the chat, the Summary and Home. A live run shows no cost and no timer on the map, because the cost is known only at the end.
22. **Feature research can search the web but can no longer open any page that it wants.** A line in a client's plan, or a web page, could tell the research agent to open an address that carries the plan text to another server. Milestone 2 made question research search-only for this reason; this decision does the same for feature research. Cost: a research report rests on search results, not on full pages. Page fetch can come back as a setting that is off by default.
23. **A plan review can list at most 60 features.** Each feature starts 1 research run, and a plan text could ask for 300.
24. **For the office view, a mid model types the code that the plan already holds in full, and a strong model reviews each task.** The plan itself (with the complete code and tests) came from the strongest model. Reason: the usage allowance ran out once; typing needs no design judgment; the tests and the reviews catch a typing fault. The builders of milestone 2 and of the app shell keep their own settings.
25. **The governor deleted 2 build caches to free the disk**: its own (6 GB, 04:57) and the old debug cache of the main checkout (7 GB, 11:25, after the disk was full a second time and no build used it). The release build of the main checkout stays, because a running app uses it. A build makes a cache again when it needs it.
26. **Builders use a mid model for mechanical tasks, and the app shell builder pauses when the allowance is short.** The first rule was "strongest model for every builder". The usage numbers show that this rule stops all work after about 50 minutes in each 5-hour window. New rule: a mid model writes code when the task brief already holds the complete code or the task is mechanical; the strongest model stays for tasks that need judgment and for the reviews of engine, safety and data code. Each session runs 1 helper at a time and makes fewer turns. When the allowance is short, milestone 2 gets it first, because every other part waits for it. Proof from the office view: 5 tasks built this way, 49 tests pass, and the strong reviewers still found the 1 real fault. The owner can reverse this with 1 word; then the governor goes back to the strongest model everywhere.
27. **Office view: pixel art, all of it our own** — decided by the owner at 13:35 and 13:40. No picture, sprite or code from another project is used, also not from projects with a free licence. The script `crates/sdp-app/assets/office/make.py` draws everything, so the owner can change a room or a person there. The owner saw the result and wrote "keep it for now".
28. **The sessions select the model and the effort for each task** — the owner said: "self optimize the effort and model then". This replaces decisions 24 and 26. A mid model does tasks that the plan fully specifies, tests, small fixes and reviews of small changes. A strong model does engine work, work with a risk of data loss, drawing code, and the reviews of these. The strongest model does only the review of a whole branch before it lands and the final UI and UX review. The pace has a line: 25% of the allowance at 14:30, 45% at 15:30, 65% at 16:30, 85% at 17:30. Above the line, the office view stops first, then the app shell. No test and no review is skipped to save allowance.

29. **The folder for the code of a client has no default.** The person picks it. If the person picks it after Prototype got its Pass, the planner starts at that moment.
30. **At Lock, the app deletes the branch of a task only when its work is fully inside the locked version.** Each other branch stays, with a note.
31. **Each test run starts with an empty download folder.** Else an agent that writes code could put a false result there. Cost: each test run downloads its packages again and takes longer.
32. **A change that is too long never passes unseen.** The reviewer always gets each removed line. If these do not fit, the task must be split.
33. **"Retry" can carry a note of the person, and the agent reads it.** The screen says so.
34. **The app may start the deploy command, with 1 click for each deploy** — decided by the owner on 25 December ("Yes, each time"). The app shows the exact command, the target and a warning first. No saved approval, no automatic repeat, no start by an agent, no second start after a crash.

All decisions inside milestone 3 are in its spec, under "Calls made by the governor" (37 calls). All decisions inside the office view are in its spec, under the same heading (18 calls).

## 4. What comes next

1. Milestone 2 lands on `main`. The governor checks it (format, strict lint, all tests, a run of the app) and pushes.
2. The app shell lands on `main`. Same checks. Release `.app` built. Push. The final review of the look and the use has 1 fixed check: from every screen, and from every box on top of it, a person gets back to Home with the mouse only.
3. Milestone 3 (spec: `docs/superpowers/specs/2026-12-24-milestone-3-design.md`, in work): client repo, task graph, a runner that codes each task in its own git worktree, a review loop with at most 3 rounds, gates for Prototype, Prototype Lock and Build, and a task board.
4. **Office view** (must-have; spec: `docs/superpowers/specs/2026-12-24-office-view-design.md`): a 2D office map inside the app. Each stage is a room. Each agent is a character that sits, waits or walks when its real run changes state. Pan, zoom, hover, click, keys, and a list view. Own pixel art. Phases: rules (done), map (works with demo data), list and keys, the owner's own character, real data (after milestone 2 lands).
5. Milestone 4 (plan: `docs/superpowers/plans/2026-12-25-milestone-4.md`): Ship & Care, change requests, Sync stages, retainer increments, pull requests, the deploy command.
6. Milestone 5: Codex adapter, productivity numbers, and the 3D studio if the owner still wants it after the office view.

## 5. Research: match and beat

The full note has 522 lines and 80 sources: [docs/research/2026-12-24-autonomous-coding-tools.md](research/2026-12-24-autonomous-coding-tools.md). No tool was installed or run; all facts come from text sources.

**What the research found**

- Auto Claude has a new name, Aperant. Its licence is AGPL-3.0, so its code cannot be used here. Version 2 is in maintenance mode (last release in March 2026). Version 3 is a closed alpha with paid plans. It moves to "plan, build, ship and maintain", which is the area of this product's Ship & Care stage.
- Its flow for one task: size → spec → plan → code (1 session for each subtask) → review and fix loop → human review → merge. Its only plan gate is off by default. It asks no questions before the spec. Its model choice is a fixed preset.
- Its users complain most about: runs that end at the subscription limit, a fragile setup, sign-in failures, an automatic merge that replaced work on the main branch, a clean-up that deleted files, no restart of one phase, and only 1 repository for each project.
- Of 9 other tools (Vibe Kanban, Conductor, Kiro, GitHub Spec Kit, BMAD, Claude Squad, Nimbalyst, OpenHands, Task Master), none has hard gates with a score. Only Kiro selects models by itself, and it does not explain how.
- The rules of the CLI vendor: a product must start the unmodified CLI, must not read or keep the login token, and must not use the name of the CLI or of the vendor in its own name. This product agrees with these rules. The Auto Claude beta does not. See section 7 for 1 open point.

**Match**: what a credible tool in this class has

| # | Item | State here |
|---|---|---|
| M1, M4 | Task board with true states, live log, changed files | Milestone 3 (spec): a list grouped by state, task detail, diff |
| M2 | Cap for parallel tasks, queue starts by itself | Milestone 3 (spec): 3 by default |
| M3 | A worktree and a branch for each task; main changes only on a click | Milestone 3 (spec) |
| M5, M6 | One agent session for each task, with a check; hard limits on every loop | Milestone 3 (spec): 3 review rounds, 2 conflict fixes, then "Needs you" |
| M7 | The reviewer runs the tests and gives a verdict | Milestone 3 (spec): the app reads the check results itself. Start of the app and screenshots: later |
| M8 | Human feedback goes to the fix agent | Milestone 3 (spec): "Retry with a note", feedback card |
| M9, M10, M12 | Review screen, merge state, checks before the merge | Milestone 3 (spec): diff, Land card with what will land. Draft pull request: milestone 4 |
| M11 | Notes on diff lines go back to the agent | Milestone 3 (spec, added tonight) |
| M13, M20 | App preview pane; terminals inside the app | Later; terminals are not planned |
| M14 | Model and effort presets, override for each run | Milestone 2 (in work) and app shell tuning (in work) |
| M15, M16 | Limit shown, pause, automatic resume at the reset | Milestone 2 (in work); for build tasks milestone 3 (spec, added tonight) |
| M17 | Stop and resume for each task | Milestone 3 (spec). Extra instructions to a running agent: later |
| M18, M19 | First-run checks: CLI found, version, sign-in | App shell (in work) |
| M21 | Project memory between sessions | Partly: every stage keeps its files, its locked results and its events. Agent memory files: later |
| M22, M23 | GitHub issues in, pull request out, release notes | Milestone 4 |
| M24 | Signed installers and update channels | Owner (signing); automatic updates: later |
| M25 | Clear choice for error reports | Not needed: the app sends nothing to anyone |
| M26 | Themes, UI scale, translations | Light and dark: milestone 2. Scale and translations: later |
| M27 | Archive and restore | App shell (in work): archive of a project |

**Beat**: where this product can win

| # | Item | State here |
|---|---|---|
| B1 | Stage gates in code; unlock with a reason and a record | Done (milestone 1) |
| B2 | A rubric score for the pasted plan, for each criterion | Done (milestone 1) |
| B3 | A question card for each gap; answers go back into the score | Done (milestone 2) |
| B4 | Web research for each feature with sources, into an editable estimate table | Done (milestones 1 and 2) |
| B5 | Automatic model choice for each run, with an override | Done for the first 2 stages (milestone 2); levels for build runs: milestone 3, on its branch |
| B6, B7 | No fixed model list; only the official CLI; the login token is never read | Done by design: the app passes only the CLI's own model names and starts the CLI as it is |
| B8 | Unknown lines of the CLI do not break a run; each new CLI version is tested | Done for unknown lines (milestone 1). Milestone 3 (spec) proves the sandbox again for each new CLI version |
| B9 | Work continues at the limit reset | Done for the first 2 stages (milestone 2) and the notification; build runs: milestone 3 |
| B10 | Restart from any stage with earlier results kept | Unlock: done. Stale stages and the second pass: milestone 3 (spec) |
| B11 | Safe merge: fast-forward only, nothing cleaned, an undo point | Milestone 3 (spec, added tonight) |
| B12, B14 | Evidence at each gate; feature → task → check → result | Milestone 3 (spec): check results read by the app, and a trace table in the test report |
| B13 | A prototype stage with a lock before the build | Milestone 3 (spec) |
| B15 | Compare the code with the locked features and add tasks for gaps | Milestone 3 (spec, added tonight) |
| B16 | Process depth from size and risk | Later. Today the level of each run follows size and risk; the 6 stages are fixed |
| B17 | Show the parallel build | The office view is on `main`; the task board: milestone 3 |
| B18 | Outputs for the client: locked features, estimate, test report, release notes | Milestones 2 and 3; release notes in milestone 4 |
| B19 | Ship & Care in the same project record | Milestone 4 |
| B20 | Several repositories in 1 project | Later |
| B21, B22 | Sandbox on for every run, proven by a real test; denied actions shown | Milestone 3 (spec) |
| B23 | Keyboard and screen reader | Shortcuts, roles and the list view of the office: on `main`. Never tried with a screen reader |
| B24 | One native app with no Python or Node runtime; clear repair steps | Done by design; first-run checks: on `main` |
| B25 | Tokens, time and model for each run, task and stage | Done for each run (milestone 2); for each task: milestone 3 |
| B26 | A notification when something waits for the person | Done; never seen on a screen |

Ideas taken from rivals tonight: notes on diff lines (Vibe Kanban, Conductor, Kiro), a check list before the merge (Conductor), the gap loop after the build (GitHub Spec Kit), and "built" and "done" as 2 states with a person between them (BMAD), which the lock already gives.

## 6. Checks

| Check | `main` at the code of the merge of `build-ui` (milestone 2, app shell part 1, Settings page, office view, notifications) |
|---|---|
| `cargo fmt --check` | green |
| `cargo clippy --workspace --all-targets -- -D warnings` | green |
| `cargo test --workspace` | green: 844 passed, 0 failed, 7 ignored (1 is a speed test; 5 are live tests that need `SDP_LIVE=1`; **they did not run**) |
| App run, light and dark | chat, question cards, live runs, Summary, command pop-up, feature table, achievements and report viewer looked at in captures, with demo data. Not tried by hand: clicks and typing |
| Pushed to `origin/main` | yes |

Known limits on `main`: a copied chat also remembers messages that came after the copy point (accepted; the chat says so); the Save button of the feature table can appear only after the open cell closes; 3 tests of the usage limit depend on time and can fail on a very slow computer. **Not tried by anyone:** the copy of a chat with the real CLI, the button "Cancel the waiting run" on screen, the Tab key on the file rows, and an edit of the feature table by hand. From the app shell: a chat file that cannot be read counts as no cost, so the money limit of a day can let too much through by that chat; 2 copies of the app that change settings in the same moment can lose 1 change.

For the owner to decide later: events do not record who did an action, so after a sync the locks of a teammate also give you XP and badges.


## 7. What the owner must do

- ~~Decide how to use the usage allowance of the account.~~ **Decided by the owner at 11:58: keep the limit** (extra usage stays off). So the work runs in steps of about 50 minutes in each 5-hour window, with a stop between them.
- **Free disk space.** The disk was at 100% at 04:56 (2 GB free of 460 GB). The governor deleted its own build folder (6 GB) and told the builders to build without debug information. A full build folder of this workspace is 6 to 7 GB, and each worktree has its own.
- Sign and notarize the `.app` with the Apple Developer ID (steps will be in `README.md`).
- **Check the bundle id of the app: `com.fleapo.ai-sdp`.** The app shell builder chose it; macOS reads it from the debug bundle. A change after the first release makes macOS treat the app as a new app (settings and permissions start again), so change it now if it is wrong. The bundle script needs the tool `jq` on the Mac that builds.
- Read section 3 and change any decision that is wrong. Start with decision 14 (how safe a build run is).
- Check 1 point with the vendor of the CLI: its rules say that a product that starts the CLI needs the vendor's commercial terms. The research note (section 3) has the details. This is a plain reading of a public page, not legal advice.
- Optional: tell the first session "start a builder for the office view". It then starts a separate builder session, and the governor only directs and reviews.
