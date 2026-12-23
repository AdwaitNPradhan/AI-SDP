# AI-SDP: Status

Last update: 2026-12-24 04:15 (night run, owner away). This file is the morning view. It says what is done, what is in work, what comes next, and which decisions were made in the owner's place.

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
| Building follows by itself (Prototype, Prototype Lock, Build) | Spec in work | Milestone 3 (section 4) |
| Ship & Care, change requests, Sync stages, retainer increments | Not started | Milestone 4 |
| Codex and other agent CLIs | Not started | Milestone 5 |
| Visualizer that shows productivity | Not started | Milestone 5 or 6. The events that it needs are recorded since milestone 1. |
| Signing and notarization | Left to the owner | Needs the owner's Apple Developer ID |

## 2. Tonight

| Time | Event |
|---|---|
| 03:16 | Milestone 2 spec and plan on local `main` (`ed07be4`, `2ee4180`). |
| 03:50 to 03:57 | Milestone 2 tasks A1 to A3 done on branch `milestone-2` (tokens, fonts, drawn parts, restyle). |
| 04:00 | Governor started. Research on Auto Claude and similar tools started. Baseline check of `main` started. |
| 04:10 | Both builders got their landing rules. Milestone 3 spec started. |

Sessions that work now:

- **Milestone 2 builder**: branch `milestone-2`, 23 tasks in 4 phases. It lands on local `main`, then it builds milestone 3.
- **App shell builder**: branch `claude/app-shell-design-8caf6c`. It writes only new files until milestone 2 lands. Then it merges, lands, does the final UI, UX, DX and flow review, and builds the release `.app`.
- **Governor** (this file): research, gap list, specs for the next milestones, checks, and the push of `main`.

## 3. Decisions made in the owner's place

Each line is a decision that the owner can change. The reason is after the dash.

1. **Milestone 3 is the build engine** (Prototype, Prototype Lock, Build) — it is the largest gap against "building follows", and it is the part that makes the app comparable to Auto Claude.
2. **Ship & Care, change requests, Sync stages and retainer increments are milestone 4** — they need the build engine first.
3. **The milestone 2 builder builds milestone 3** — it knows the engine code. A new session could not be started from the governor session (the app refused it over Remote Control).
4. **No builder edits a file that another builder owns before that builder has landed** — this prevents lost work. The app shell writes only new files until milestone 2 is on `main`.
5. **Every milestone gets 2 reviews**: one fresh whole-branch review by the builder before it lands, and one by the governor after it lands.
6. **The release `.app` is ad-hoc signed** — signing with a Developer ID and notarization stay with the owner.
7. **Notifications come only from real events** (a run needs you, a run failed, a gate passed, the limit reset, a badge) — the spec forbids invented activity.

Decisions inside milestone 3 are in its spec, under "Calls made by the governor".

## 4. What comes next

1. Milestone 2 lands on `main`. The governor checks it (format, strict lint, all tests, a run of the app) and pushes.
2. The app shell lands on `main`. Same checks. Release `.app` built. Push.
3. Milestone 3 (spec: `docs/superpowers/specs/2026-12-24-milestone-3-design.md`, in work): client repo, task graph, a runner that codes each task in its own git worktree, a review loop with at most 3 rounds, gates for Prototype, Prototype Lock and Build, and a task board.
4. Milestone 4: Ship & Care, change requests, Sync stages, retainer increments, pull requests.
5. Milestone 5: Codex adapter, then the visualizer (a 2D studio board from real events first; the 3D studio after it).

## 5. Research: match and beat

In work. The full note will be in the shared notes folder and its summary will be here.

## 6. Checks

| Check | `main` at `2ee4180` |
|---|---|
| `cargo fmt --check` | running |
| `cargo clippy --workspace --all-targets -- -D warnings` | running |
| `cargo test --workspace` | running (the builder's baseline: 123 passed, 0 failed) |

## 7. What the owner must do

- Sign and notarize the `.app` with the Apple Developer ID (steps will be in `README.md`).
- Read section 3 and change any decision that is wrong.
