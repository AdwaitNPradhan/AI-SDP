# AI-SDP: Status

Last update: 2026-12-24 04:40 (night run, owner away). This file is the morning view. It says what is done, what is in work, what comes next, and which decisions were made in the owner's place.

## 1. Where the product stands

| Part of the vision | State | Where |
|---|---|---|
| Paste a plan and drop documents into a chat | Done | Milestone 1, on `main` |
| An agent scores how precise the plan is | Done | Milestone 1 (rubric of 8 criteria, bar 80) |
| Feature research starts by itself | Done | Milestone 1 (starts when the score reaches the bar) |
| Lock, Pass, and Unlock with a reason | Done | Milestone 1 and `ffd96b2` |
| Question cards, answers, re-score, web answers to check | In work | Milestone 2, phase A |
| Gate checklist, next steps, Summary | In work | Milestone 2, phase A |
| Auto model choice that respects the subscription limit | In work | Milestone 2, phase A |
| Several chats in a stage, message actions, `@` and `/` pop-ups | In work | Milestone 2, phase B |
| Feature Lock sets time, approach and order for each feature | In work | Milestone 2, phase C |
| XP, levels, streak, achievements; artifact viewer | In work | Milestone 2, phase D |
| The "Quiet" look, light and dark | In work | Milestone 2, phase A (first 3 tasks done) |
| Home page, settings, notifications, agents page, logo, `.app` bundle | In work | App shell session |
| Building follows by itself (Prototype, Prototype Lock, Build) | Spec written, plan next | Milestone 3 (section 4) |
| Ship & Care, change requests, Sync stages, retainer increments | Not started | Milestone 4 |
| Codex and other agent CLIs | Not started | Milestone 5 |
| **Office view**: an interactive office map of the agents, in the style of Gather (new must-have from the owner, 04:25) | Spec written, plan in work | `docs/superpowers/specs/2026-12-24-office-view-design.md`; branch `office-view` (section 4) |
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
| 04:15 | Milestone 3 spec written and committed on branch `claude/governor-230289` (`0bc305b`). A fresh reviewer now reads it as a builder. |
| 04:18 | App shell spec approved in the owner's place (section 3, items 8 to 13). |
| 04:25 | New must-have from the owner: an interactive office view of the agents, like Gather, "to an extent". Study of the 3 reference folders and of the drawing limits started. |
| 04:30 | Office view spec committed (`f6c5598`). Both studies are in the shared notes. A fresh reviewer reads the spec as a builder. The plan is in work. |
| 04:35 | The first session did not start a builder session for the office view (the app does not let the governor start sessions, and the first session must not do it in its place). The governor builds the office view with subagents on branch `office-view`. |

Sessions that work now:

- **Milestone 2 builder**: branch `milestone-2`, 23 tasks in 4 phases. It lands on local `main`, then it builds milestone 3.
- **App shell builder**: branch `claude/app-shell-design-8caf6c`. It writes only new files until milestone 2 lands. Then it merges, lands, does the final UI, UX, DX and flow review, and builds the release `.app`.
- **Governor** (this file): research, gap list, specs for the next milestones, checks, and the push of `main`. It also builds the office view with subagents, in the worktree `.claude/worktrees/office-view`.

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
14. **Build runs use the Claude CLI's own sandbox, and the app proves the sandbox with a real test before the first coding run** — a wrong setting could turn the sandbox off without a sign. If the proof fails, the app does not code.
15. **Passed tasks merge by themselves into a branch that the app owns. Only the owner's click moves code to the main branch.** Nothing is pushed.

16. **Office view: a 2D map drawn by the app with plain shapes, in the Quiet look.** No pixel art, no 3D, no image files. Each stage is a room and each agent is a character. A character moves only when a real run changes. The owner has a character too ("You"). The map only opens things; it has no Lock, Pass or Stop.
17. **The governor builds the office view with subagents, and a fresh reviewer checks it** — no new builder session could be started (see 04:35). The rules part starts now, because it adds only new files. The map part starts when milestone 2 is on `main`.

All decisions inside milestone 3 are in its spec, under "Calls made by the governor". All decisions inside the office view are in its spec, under the same heading.

## 4. What comes next

1. Milestone 2 lands on `main`. The governor checks it (format, strict lint, all tests, a run of the app) and pushes.
2. The app shell lands on `main`. Same checks. Release `.app` built. Push.
3. Milestone 3 (spec: `docs/superpowers/specs/2026-12-24-milestone-3-design.md`, in work): client repo, task graph, a runner that codes each task in its own git worktree, a review loop with at most 3 rounds, gates for Prototype, Prototype Lock and Build, and a task board.
4. **Office view** (must-have; spec: `docs/superpowers/specs/2026-12-24-office-view-design.md`): a 2D office map inside the app. Each stage is a room. Each agent is a character that sits, waits or walks when its real run changes state. Pan, zoom, hover, click, keys, and a list view. Original art in the Quiet look. 4 phases: rules (now), map (after milestone 2 lands), list and keys, the owner's own character. It is in the final review. If it is not finished and green tonight, the rest is pushed without it and this file says so.
5. Milestone 4: Ship & Care, change requests, Sync stages, retainer increments, pull requests.
6. Milestone 5: Codex adapter, productivity numbers, and the 3D studio if the owner still wants it after the office view.

## 5. Research: match and beat

In work. The full note will be in the shared notes folder and its summary will be here.

## 6. Checks

| Check | `main` at `2ee4180` |
|---|---|
| `cargo fmt --check` | green |
| `cargo clippy --workspace --all-targets -- -D warnings` | green |
| `cargo test --workspace` | green: 123 passed, 0 failed, 4 ignored (the 4 are live tests that need `SDP_LIVE=1`) |
| Pushed to `origin/main` | yes, `2ee4180` |

## 7. What the owner must do

- Sign and notarize the `.app` with the Apple Developer ID (steps will be in `README.md`).
- Read section 3 and change any decision that is wrong.
- Optional: tell the first session "start a builder for the office view". It then starts a separate builder session, and the governor only directs and reviews.
