# AI-SDP — Milestone 2: Design

Date: 2026-12-24 · Status: draft for owner approval · Builds on: [milestone 1 design](2026-12-23-engine-and-chat-design.md) (called "M1 spec" below) and the code at `2c1b2d4`.

Visual reference: [docs/design/milestone-2-quiet.html](../../design/milestone-2-quiet.html) (the chosen "Quiet" mockup; open it in a browser).

## 1. Intent

The owner ran milestone 1 by hand. The run showed that the app records the work well, but the person must do too much steering. Milestone 2 makes the app guide the work. The goal of the product is automated build and ship, so every stage must know what has to happen next and start the work that does not need a person.

Concretely, the owner wants the app to behave like Claude Code and the Claude app: questions you can click, pop-ups in the composer, artifacts you can open, chapters you can jump to, and actions on every message. The app must also choose models that respect subscription limits. The look must be calm and quiet, with only light hints of science and game.

Users: the owner alone (phase 1). Nothing here may block the organisation phase (M1 spec §1).

## 2. Goals

Guidance and the Discuss loop

1. **Question cards.** The plan critic's questions become cards. Each card has 2 to 4 suggested answers and a free-text field. One action sends all answers and starts a re-score.
2. **Self-research.** The app researches every question that the web can answer, also when the score is below the bar. The answer fills the card, marked "From web, check". The person confirms it.
3. **Gate checklist.** Every stage header lists its gate checks, with the missing checks first ("Needs: score 80 (now 72) · research 2 of 5"). A stage that has no gate in this version says so.
4. **Next steps and Summary.** The app lists what to do now and in which order, with the expected score gain. A **Summary** button shows the whole project: the state of each stage, the runs that are running and waiting, what waits on the person, and the next steps.
5. **Chat agents know the gate.** An agent never says "ready to lock" when the gate is not met.

Models

6. **Auto model choice.** "Auto" is the default. Each stage, run purpose and agent gets a level (Fast, Balanced, Deep) that is efficient, precise and cost-effective. The level becomes lower when the subscription limit is near. The person can override it. Each run shows the model it used, its time, its tokens and its cost.

Chats and composer

7. **Several chats in each stage**, with shared memory by default and separate memory on request. A new chat can start from 2 chats together.
8. **Message actions:** time, Copy, Retry, Edit, Fork.
9. **Chapter scroll markers** on the thread.
10. **Composer pop-ups:** `@` shows agents, `/` shows commands, and chips above the box show the next steps.

Feature Lock

11. **Feature Lock runs by itself.** After Pass from Discuss, an agent run writes the full feature list with an estimate. The list shows as a table that the person can edit. A gate checks the list. Then the person locks.

Views and look

12. **Compact runs view:** one row for each agent, one circle for each run, and the true run status.
13. **Research as artifacts:** each research result opens in a viewer with an outline, the sources and actions.
14. **New look "Quiet"**, with a light theme first and a dark theme.
15. **Game layer:** XP, levels, streaks, an achievements page and a toast when you earn a badge.

## 3. Non-goals (this milestone)

- Change requests and Sync stages. These move to milestone 3, together with the rest of M1 spec §9.12 item 2.
- Gates for Prototype, Prototype Lock, Build and Ship & Care. These stages show "No gate in this version", and Lock stays off.
- The Codex, Gemini CLI and OpenCode adapters. The model levels are designed so that they can map to these backends later (§9.5).
- "Unlock with a reason". This exists already (built in a separate session; Locked → Active through `StageAction::Reopen`).
- The 3D visualizer.

## 4. Anti-goals (failure even if it works)

- An agent locks, passes, unlocks, or sends a web answer into the plan without a person's click.
- The screen gets busy again: a dashboard of readouts, a neon look, or motion that does not come from a real event.
- A number on screen that does not come from real data: fake progress, invented XP, or a score gain shown as certain (it is an estimate, so the label says "about").
- Auto picks a model that makes the score jump between runs for the same plan.
- XP that rewards speed over quality.
- Text from the untrusted plan reaches a web-enabled run in a form that can carry out more than today's capped amount.

## 5. Constraints

- All M1 spec constraints stay: own CLI login on each machine, no network port, read-only tools for runs that read untrusted input, no `--dangerously-skip-permissions` or `--bare`, CLI flags `-p --output-format stream-json --verbose --include-partial-messages --setting-sources "" --strict-mcp-config`.
- Subscription limits matter: the app must not start runs that the person did not need.
- GPUI through `gpui-kit = "=1.1.0"`. The look can use only what GPUI draws: fills, linear gradients, borders, rounded corners, shadows, paths, text.
- Fonts are bundled in the binary, so they must have an open licence (Instrument Sans and JetBrains Mono are both OFL).
- Old studio files must still load: a `plan-review.json` from milestone 1 has `missing_questions` as plain strings.
- `CLAUDE.md`: no tool attribution in commits, files or PRs.

## 6. Approaches considered

| | Approach | Trade-off | Result |
|---|---|---|---|
| **1** | **The app rules decide the flow; agents write the content.** Pure functions in `sdp-core` compute gate checks, next steps, Summary, Auto levels, XP and when research starts, from the stage files and events. Agents only do work that needs judgment: score, questions, options, research and the feature list. Built in place on M1, in 4 phases. | No token cost for decisions, results that do not change from run to run, and easy unit tests. Rules need code for each new stage. | **Chosen by the owner** |
| 2 | A conductor agent decides the flow after each event. | Flexible, but every decision costs tokens and limit, results vary, and testing is hard. Against "subscription limits matter". | Not chosen |
| 3 | Redesign first: a full component kit in the new look, then rebuild all views, then the features. | Clean result, but nothing useful for a long time, and the views get rebuilt before the feature needs are known. | Not chosen |

Look: a design bake-off made 4 mockups. Round 1 (`awwwards`, `impeccable`) was rejected as overloaded and too cyberpunk. In round 2, the owner chose **Quiet** (minimal chat, close to T3 Chat) over **Paper** (editorial, close to the reference apps).

## 7. Decisions made by the owner

1. Web answers **fill the card, and the person confirms them**. There is no automatic re-score loop.
2. The game layer is the full version: **XP, streaks and an achievements page**.
3. Chats in one stage have **shared memory by default**. A chat can be marked "separate". "New chat from…" combines 2 chats through a short brief that the person can edit.
4. Research results are **artifacts that you can open**. Runs show as **circle nodes**. The thread has **chapter scroll markers**, and each message has actions (fork, retry, edit, copy).
5. **Feature Lock runs by itself** after Pass and shows a list that the person can edit.
6. A **Summary** button shows the full status of the project.
7. Every stage **shows what it needs** before Lock.
8. Approach 1. Look **Quiet**.
9. **Every typed message to the critic re-scores**, as in milestone 1. The cards and `/score` also re-score.
10. **Interrupted automatic runs:** a run that waits for the subscription limit starts by itself when the limit resets, while the app is open. A run stopped by quit or crash does not restart. It shows "Interrupted" with Retry, and the next steps list it.

## 8. Calls made by the designer (owner to check)

1. Each question carries a rubric criterion, an estimated gain in points, 0 to 4 options and a `web` flag. All of these come from the same critic run, so the extra cost is nil.
2. **Gate runs** (Score and FeatureList) use the model of the agent in `project.toml` if it is set, or else Deep. The composer choice and the Settings choice do not change them, so the score does not jump because of the model. The model switch shows "critic: Deep (fixed)" when the message goes to the critic.
3. Question research has a cap of **5 runs for each score round**. It gets only the cleaned question text (at most 200 characters, with no URLs and no control characters), never the plan.
4. Answers go to `inputs/answers.md`, in one dated section for each round. A re-score continues the critic's session.
5. Next steps, Summary and gate checks are rules, not agent runs.
6. XP is calculated from events each time. It is never stored, so it cannot drift. A lock gives XP once for each stage version, so unlock and lock again gives no extra XP.
7. Typed `/lock` and `/pass` count as the person's click.
8. Runs that the app starts by itself (score, research, feature list) write to the **Main** chat of the stage.
9. Feature Lock dates are **day numbers from the start** (day 1, day 2, …), not calendar dates, until the project gets a start date (a later task).
10. The milestone includes 4 small fixes from the M1 review, because the new loop makes them visible (§9.14).
11. **A second Pass into Feature Lock revises the list.** It does not start over. This happens when Discuss is unlocked and passed again while Feature Lock is not locked. The run gets the earlier `estimate.json`. It keeps the feature ids and the person's edits unless the new Discuss input contradicts them, and it lists its changes in `notes`. A Stale Feature Lock cannot lock (M1 machine), so an old estimate cannot pass.
12. **Repeated questions keep their id.** The critic gets the open questions of the earlier round and reuses the id when it asks the same question again. Web answers stay with their id, and only new web questions are researched. The cards of a new round replace the cards of the earlier round.
13. **One scoring context.** Score runs always use the stage's shared critic session, and their results show in the Main chat. In a chat with separate memory, a message to the critic is a plain chat and does not score. This keeps the separate chat out of the stage score.

## 9. Design

### 9.1 Stage flow rules (`sdp-core`, new module `flow`)

One pure module computes everything that guides the person. Its input is a snapshot (`FlowInput`): the project config, the state of each stage, the latest review, the answers, the web answers, the research files, the feature estimate, the live and queued runs, and the limit status. The engine builds the snapshot. The UI and the prompts read the outputs:

- `gate(stage) -> GateReport`. This extends today's `discuss_gate` to every stage. Each `GateCheck` has a label, `ok`, and a short "needs" text. The checks are:
  - **Discuss:** the plan score is at or above the bar; the latest score round succeeded (§9.14); research exists for every feature.
  - **Feature Lock:** `estimate.json` exists; every feature has effort, approach, order, risk and start and end days; every `depends_on` names a known feature; the dependencies have no loop.
  - **The other 4 stages:** 1 check that never passes, labelled "No gate in this version".
- `next_steps(project) -> Vec<Step>`. Each step has a kind, a label, an optional gain and an action. The ordered rules for Discuss are:
  1. Answer the open person questions (sum of their gains).
  2. Check the web answers.
  3. Re-score (when answers were sent after the last score).
  4. Wait for the research that is running (shows a count, with no action).
  5. Retry failed research.
  6. Lock (when the gate passed).
  7. Pass to Feature Lock.

  The rules for Feature Lock are: wait for the feature list; fill the missing fields (from the gate checks); Lock; Pass. The other stages show "No automated steps in this version".
- `summary(project) -> Summary`. This gives each stage with its state, its score and its first missing check; the runs that are running and waiting, grouped by agent; "Waiting on you"; the next steps; today's cost and the limit status.
- `gate_brief(stage) -> String`. This is a short text block that goes into every chat prompt (§9.6).

Every function has unit tests for each rule.

### 9.2 Question cards, answers and re-score

**Critic schema v2** (`crates/sdp-core/src/review.rs`). `PlanReview` replaces `missing_questions: Vec<String>` with:

```rust
pub struct Question { pub id: String, pub text: String, pub criterion: String, pub gain: u8, pub options: Vec<String>, pub web: bool }
```

The rules are:
- `criterion` is a rubric id.
- `gain` is the estimated points from 0 to 20, and the UI shows it as "about +N".
- `options` has 0 to 4 items.
- `web` is true only when public web sources can answer the question. Questions about the client's own choices ("who signs off") are never web questions.

New ids are `r{round}-q{n}`. The re-score message lists the open questions of the earlier round with their ids, and the critic reuses an id when it asks the same question (§8.12). Deserialisation accepts the old `missing_questions` strings and turns them into questions that have no options, no gain and `web: false`. The prompt `discuss_score.md` changes to match, and it adds: "Do not ask again a question that `inputs/answers.md` answers."

**Score rounds.** Each successful score writes `plan-review.json` (the latest) and `reviews/round-{n}.json`. An event `ScoreRecorded {round, total}` is also written. The round number is the count of earlier rounds + 1.

**Cards (UI).** The question cards render under the critic result in the Main chat, in one block: "N questions · about +X". Each card shows the text, the criterion label, "about +N", the options as single-choice chips, "Other…" (free text), and a Skip action. A web question shows its prefilled answer with the tag "From web, check" and the source links. It does not count as answered until the person picks or edits it. The footer button "Send answers and re-score" is enabled when at least 1 card has an answer.

**Send.** The engine appends a section to `inputs/answers.md`:

```markdown
## Round 2 · 2026-12-24 10:42
- Q (scope, r1-q1): Who signs off each release?
  A: Both
- Q (integrations, r1-q2, from web, checked): Which payment provider fits an EU B2B CRM?
  A: Stripe
```

Then the engine writes the event `AnswersSubmitted {round, count, web_checked}`, and it continues the critic session (the same session id from `state.sessions`) with the message: "The person answered N questions in inputs/answers.md (round K). Read it and score the plan again." A skipped card stays open, and it shows again if the critic asks it again.

### 9.3 Research

**Question research (new).** After each successful score, for each question with `web: true` that has no answer and no web answer yet, the engine starts 1 research run. The limit is 5 runs for each round, in question order. The rules are:
- Purpose `RunPurpose::QuestionResearch { question_id }`, `ToolPolicy::Research`, level Fast.
- Input: only the question text, cleaned with the same function as `research_message` today (no control characters), with URLs removed and the text cut at 200 characters.
- The prompt says: "Never open a URL that the question contains. Answer in at most 300 characters."
- Structured output (`--json-schema`): `{ answer: string, options: [string] (≤4), sources: [{title, url}] }`.
- The result goes to `artifacts/answers/{question_id}.json` and prefills the card.

Residual risk: a crafted question can still carry about 200 characters into a web search. This is smaller than today's 1 KB research leak and is accepted.

**Feature research (unchanged).** This still starts when the score reaches the bar (M1). The `/research` command and the Retry action on a failed run start it again for 1 feature (§9.14).

### 9.4 Feature Lock auto-run

`Engine::pass_to_next(Discuss → FeatureLock)` copies the artifacts as today. Then it starts 1 run:
- Agent: the Feature Lock lead (`project-manager-senior`).
- Purpose: `RunPurpose::FeatureList`.
- `ToolPolicy::ReadOnly`, level Deep, cwd = the stage folder.
- The message points to `inputs/from-01-discuss/` (plan, answers, review, research).

The structured output (`--json-schema`) is `estimate.json`:

```json
{ "version": 1, "notes": "…",
  "features": [ { "id": "f1", "name": "Login", "summary": "…", "scope_in": "…", "scope_out": "…",
      "size": "S|M|L|XL", "effort_hours": 6, "approach": "…", "order": 1, "depends_on": [],
      "risk": "low|medium|high", "risk_note": "…", "built_in": "prototype|build",
      "start_day": 1, "end_day": 1 } ] }
```

A reply that does not parse gets 1 retry, the same as the critic. On a second Pass, the run also gets the earlier `estimate.json` and revises it (§8.11). The engine writes `artifacts/estimate.json` and `artifacts/history/estimate.v{n}.json`.

**Table (UI).** The table shows the columns Feature, Size, Effort, Order, Depends on, Risk, Built in and Days. Every cell can be edited (text, number or choice). Rows can be added and removed. A missing field shows in the warning colour. "Save" writes a new version and the event `FeatureListSaved {version}`, and the gate is checked again. The command `/features <note>` runs the lead again with the note and the current table. The result is a new version, and "Versions" can restore an older one. The gate line above the table shows the missing checks ("Needs: size for 1 of 4 features").

### 9.5 Models

**Levels.** `enum Level { Fast, Balanced, Deep }` in `sdp-core`. `enum ModelChoice { Auto, Level(Level), Exact(String) }`. Each backend maps a level to a model. Claude maps Fast to `haiku`, Balanced to `sonnet` and Deep to `opus`. A later Codex adapter adds its own map, and nothing else changes.

**Auto table** (`flow::auto_level(purpose)`):

| Purpose | Level | Why |
|---|---|---|
| Score (critic) | Deep | Scores must stay the same from run to run |
| FeatureList | Deep | Gate artifact |
| Research (feature) | Balanced | Reading and summing up the web |
| QuestionResearch | Fast | Short factual answer |
| Chat | Balanced | General talk |
| ChatBrief (combine 2 chats) | Fast | Summary only |

**Limit-aware.** The Claude CLI prints `rate_limit_event` lines in the stream. The adapter parses them into `AgentEvent::Limit { status, resets_at, used_pct }`. A spike records a real event and confirms the field names. The engine keeps the latest value. When the status is a warning, Auto lowers the level by 1 for every purpose except Score and FeatureList. When the status says "rejected", new runs wait, and the Summary says when the limit resets. If the CLI sends no such data, Auto uses the table only.

**Override order:** the choice in the composer for this message → the model of the agent in `project.toml` → a level set for the purpose in Settings → Auto. Gate runs do not use this order (§8.2).

**Waiting for the limit.** When the status is "rejected", the engine keeps new runs in its queue and starts them when `resets_at` comes, while the app is open. Runs stopped by quit or crash end as `Interrupted` (M1 status). They show Retry, and `next_steps` lists them. They do not restart by themselves (§7.10). `Settings.default_model` becomes `ModelChoice` with the default Auto. An old value of `"opus"` (the M1 default) reads as Auto.

**Readouts.** The adapter reads the model from the stream's `system`/`init` line. `ThreadEntry::RunStarted` gets the optional fields `level` and `model`, and `RunEnded` gets `usage { tokens, cost_usd, duration_ms }`. Old lines without these fields still load. The run card shows "fast · haiku · 41 s · 12.4k tok · $0.18". The top bar shows the limit ("5h 38%") when the CLI gives it, or else today's cost.

### 9.6 Chats

**Files.** The existing `stages/NN/thread.jsonl` is the **Main** chat, so no migration is needed. Each new chat is `stages/NN/chats/{chat-id}/thread.jsonl` plus `chat.toml`, which holds the title, `memory = "shared" | "separate"`, the creation time, `sessions` (for separate chats only) and `brief` (optional).

**Memory.** A shared chat uses the stage's session map (`state.sessions`, as today), so an agent remembers what was said to it in every shared chat. A separate chat uses its own `sessions` map. The queue key for each agent becomes (project, stage, session id), so 2 chats that share 1 session run one after the other, and each reply goes back to the chat that sent the message.

**New chat.** The "+ New chat" menu has 3 choices:
1. Shared (the default).
2. Separate.
3. "From 2 chats…". The person picks 2 chats. A Fast run (`RunPurpose::ChatBrief`, read-only, no web) reads both thread files and writes a brief of at most 600 words. The new chat is separate. It opens with the brief already in the composer, so the person edits it and sends it as the first message.

**Message actions.** These show on hover under each message:
- **Time:** "Just now", "10:42", or the date for older messages.
- **Copy:** copies the message text.
- **Retry:** on an agent reply, sends the same person message again into the same session. The agent sees its earlier reply. On a score, research or feature-list run, it starts that purpose again.
- **Edit:** on a person message only. It puts the text in the composer. On send, it makes a new separate chat forked at the point before that message, and it sends the edited text there. The old chat stays as it was.
- **Fork:** makes a new separate chat whose agent session continues from this point. A fork from a shared chat includes what the agent heard in the other shared chats, because that is what shared memory means. It uses Claude `--resume <id> --fork-session`. To fork at an earlier message, it uses `--resume-session-at <message-uuid>` if the CLI supports it (spike). Otherwise it falls back to a ChatBrief of the thread up to that message.

**Gate in prompts.** Every chat run gets `flow::gate_brief(stage)` after the agent prompt. An example is "Gate for Discuss: 1 of 3 checks met. Missing: plan score ≥ 80 (now 72); research for 3 of 5 features." The brief ends with the rule: "Never say the stage is ready to lock unless every check is met. Only the person locks."

### 9.7 Composer

- **`@` pop-up:** it opens when `@` starts a word. It lists the stage agents first (the lead is marked), then "All agents (225)". The person can filter by name and description, move with the arrow keys and select with Enter. The choice inserts `@agent-id`. An agent that is not in the stage gets `ToolPolicy::ReadOnly` and level Balanced.
- **`/` pop-up:** it opens when `/` is the first character. The commands run in the app and never go to an agent:

  | Command | What it does |
  |---|---|
  | `/score` | Re-score now |
  | `/research [feature\|failed]` | Start research again |
  | `/answers` | Scroll to the open question cards |
  | `/summary` | Open the Summary |
  | `/model auto\|fast\|balanced\|deep` | Set the level for the next message |
  | `/features <note>` | Feature Lock only: run the feature list again |
  | `/new` | Start a new chat |
  | `/lock` | Lock the stage |
  | `/pass` | Pass to the next stage |
  | `/help` | Show the commands |

  A command that is not allowed now shows the reason from the gate checks.
- **Chips:** the first 3 items of `next_steps` show above the box. A click does the step.
- **Model switch:** "Auto ▾" opens Auto, Fast, Balanced and Deep. A choice applies to this message only.

### 9.8 Right panel: runs as circles, artifacts and viewer

- **Runs:** 1 row for each agent (its short name), with 1 circle for each run, newest on the right:
  - hollow = waiting
  - ring = running
  - full = done
  - red = failed
  - grey = cancelled

  The status comes from the engine's live and queued runs, which is the same source as the run cards. This fixes the bug where waiting runs showed as "Running". A hover shows the agent, purpose, level, model, time and cost. A click scrolls to the card.
- **Artifacts:** 1 line each, with the feature name or question text from the review, never the file name. Long names end in "…".
- **Viewer:** a click on a research result or `plan-review.md` opens it in a pane that replaces the right panel and is wider (it can be resized). The viewer shows:
  - an outline of the headings
  - the rendered Markdown
  - a list of sources (only http and https links can be clicked, as today)
  - the actions Copy, Open in Finder, and "Ask in chat" (which puts `@product-trend-researcher about "<title>": ` in the composer)

  `estimate.json` opens the Feature Lock table instead.

### 9.9 Thread chapters (scroll markers)

`flow::chapters(thread) -> Vec<Chapter>` is a pure function over the thread entries. A chapter starts at:
- the first person message
- each score round ("Score 72, round 2")
- each answers round
- the first research run after a score
- Lock, Unlock and Pass
- each person message after 30 minutes or more of no activity

A thin rail at the left edge of the thread shows 1 short dash for each chapter, placed by its position. A hover or click opens a list of chapters, and a click scrolls to that chapter.

### 9.10 Summary panel

The **Summary** button in the top bar (or `/summary`) opens a sheet over the center column with `flow::summary` (§9.1). It has 4 parts:
1. Stages: 1 line each with the state, the score and the first missing check.
2. Runs: the running and waiting runs by agent.
3. Waiting on you: questions, web answers to check, and a Lock or Pass that is ready.
4. Next steps.

Each line can be clicked to go to its place. The sheet costs no tokens and updates live.

### 9.11 Game layer (`sdp-core`, new module `game`)

XP comes only from events. The module reads `events/*.jsonl` for a project, and the result is never stored.

| Event | XP |
|---|---|
| Each answered question in `AnswersSubmitted` | +10 |
| `ScoreRecorded` above the best earlier total of that stage | +1 for each point above that best |
| Research run done | +25 |
| `GatePassed` (once for each stage version) | +50 |
| `StageLocked` (once for each stage version) | +100 |

- **Level:** level n needs 200 more XP than level n−1. Level 2 starts at 200 XP, level 3 at 600 XP, level 4 at 1,200 XP. Each project has its level, and the achievements page shows the total for all projects.
- **Streak:** the count of local calendar days in a row with at least 1 `AnswersSubmitted` or `StageLocked` in any project.
- **Achievements** (across all projects; each is a rule over the events):
  1. **First Lock:** any stage locked.
  2. **Sharp Plan:** Discuss locked with a score of 90 or more.
  3. **No Guesswork:** Discuss locked, and every web answer in it was checked by the person.
  4. **Clean Sweep:** a stage locked with 0 open questions.
  5. **Researcher:** 10 research runs done.
  6. **Streak 7:** a streak of 7 days.
  7. **Zero Stale:** 3 stages locked in a project that never had a stale stage.
  8. **Ship It:** Ship & Care locked. This cannot be earned in this milestone, and it shows as "not yet".
- **Toast:** when a badge is new since the last app start, a small toast shows for 4 seconds. The list of badges that the person has seen lives in the app settings, not in the studio repo.
- **UI:** 1 small line at the bottom of the sidebar ("Lv 3 · 420/600 XP · 4-day streak") and an **Achievements** page with 8 badges. An earned badge shows its date, and a badge not yet earned shows its rule.

The new events are `ScoreRecorded`, `AnswersSubmitted`, `WebAnswerChecked` and `FeatureListSaved`. An unlock writes the existing event of the reopen action.

### 9.12 Look: "Quiet"

The reference is `docs/design/milestone-2-quiet.html`.

- **Tokens** (`crates/sdp-app/src/theme.rs`):

  | Token | Light | Dark |
  |---|---|---|
  | bg | `#FCFCFB` | `#151617` |
  | side | `#F3F3F1` | `#111213` |
  | soft | `#F1F1EF` | `#222426` |
  | card | `#FFFFFF` | `#1D1F21` |
  | line | `#E7E7E3` | `#303336` |
  | ink | `#1D1E20` | `#ECEDEE` |
  | mute | `#5D6167` | `#A3A8AE` |
  | accent | `#0F6B5C` | `#62C5AF` |
  | on-accent | `#FFFFFF` | `#0A201B` |
  | wash | `#E6F1EE` | `#1A312C` |
  | warn | `#80500A` on `#FCF0D8` | `#E9BC6E` on `#34290F` |

  Red is for failed runs only. `Tokens` gets these fields, plus radii (8 for buttons, 12 for cards) and a soft card shadow.
- **Type:** Instrument Sans (400, 500, 600) for text and JetBrains Mono for every number, with tabular figures. Both are OFL. They are bundled with `include_bytes!` and registered at start. The base size is 14 px.
- **Layout:**
  - top bar 48 px
  - sidebar 248 px: projects, the stages as vertical dots, the chats under the active stage, the XP line
  - a centered thread column of at most 760 px
  - a right panel that is closed by default
  - hierarchy through space and type weight, with few borders
- **Drawn parts** (new, in `crates/sdp-app/src/views/parts/`):
  - `score_ring`: a ring with a tick at the bar
  - `stage_dots`
  - `run_dots`
  - `badge`
  - `chip`
  - `gate_line`: the "Needs:" sentence

  The ring uses a GPUI path. Everything else uses divs.
- **Motion:** the only motion is a ring that turns for a running run and a fade for the toast. Both come from real state.

### 9.13 Files and events (changes to M1 spec §9.2 and §9.10)

```
stages/NN/
  thread.jsonl                  Main chat (unchanged)
  chats/{chat-id}/thread.jsonl  other chats
  chats/{chat-id}/chat.toml     title, memory, sessions, brief
  inputs/answers.md             answer rounds (Discuss)
  artifacts/reviews/round-{n}.json
  artifacts/answers/{question-id}.json   web answers
  artifacts/estimate.json        Feature Lock (current)
  artifacts/history/estimate.v{n}.json
```

New `EventKind` values are `ScoreRecorded`, `AnswersSubmitted`, `WebAnswerChecked` and `FeatureListSaved`. New `RunPurpose` values are `QuestionResearch { question_id }`, `FeatureList` and `ChatBrief`.

### 9.14 Fixes from the M1 review that are in this milestone

1. **A failed re-score kept an old "gate passed".** A score run that fails or does not validate now sets `score_failed = true` in the stage state. The Discuss gate check "latest score round succeeded" then fails until a good score.
2. **Failed research could only be retried by a re-score.** The run card now has a Retry action, and `/research failed` exists.
3. **The right panel showed waiting runs as "Running".** It now reads the live status (§9.8).
4. **Claude processes kept running after quit.** On quit, the app cancels every live run (the process group is killed) before it exits.

These stay deferred: engine calls on the UI thread behind the io lock, and the residual research leak (§9.3).

### 9.15 Testing

- **`sdp-core`:** unit tests for every `flow` rule (gate checks for each stage, the order of next steps, Summary, chapters, the Auto level with and without a limit warning), for `game` (XP table, once-per-version, levels, streak across days, each achievement), for the v2 schema (including the load of an old review), and for the estimate gate (missing fields, unknown dependency, loop).
- **`sdp-agents`:** recorded JSONL fixtures for question research, the feature list, the brief and `rate_limit_event`; engine flow tests for: send answers → re-score; score → question research capped at 5; pass → feature-list run; a failed re-score blocks the gate; shared and separate chat sessions; fork. No test spends tokens, except the opt-in live tests.
- **`sdp-app`:** GPUI tests for the card send button (enabled or not), the `@` and `/` filters, the chips, the run-dot states, and the table edit and save.

### 9.16 Phases

Each phase ends with a usable app and its own commits.

| Phase | Content |
|---|---|
| **A: look and Discuss loop** | Tokens, fonts and the drawn parts. Restyle the existing views to Quiet. The `flow` gate checks for every stage in the header. Critic schema v2. Question cards, answers and re-score. Question research. Next steps, chips and Summary. Levels, Auto, limit parsing and run readouts. Run circles. Fixes 1 to 4. |
| **B: chats** | Several chats, shared and separate memory, "From 2 chats", message actions, chapter markers, the `@` and `/` pop-ups, and the gate brief in prompts. |
| **C: Feature Lock** | The auto-run after Pass, `estimate.json`, the table that the person can edit, versions, `/features` and the gate. |
| **D: game layer and viewer** | XP, levels, streak, achievements page, toast, and the research artifact viewer. |

Spikes before the phase that needs them: the `rate_limit_event` fields (A); `--fork-session` and a way to resume at a message (B).

## 10. Left to the builder

- The exact prompt texts (critic v2, question research, feature list, chat brief), within the rules above.
- How each new view is made from gpui-kit parts, and the pixel details, which follow the mockup.
- The exact rule for "about +N" when 2 questions touch the same criterion. A plain sum is fine, because the label says "about".
- The field names of `rate_limit_event` and the fork flags, from the spikes.
- Keyboard shortcuts for the pop-ups, the Summary and the chapters.

## 11. Later (not built here)

- **Codex and other agent CLIs:** add a `Level → model` map and a structured-output flag for each backend. `flow` and `game` do not change.
- Change requests and Sync stages (milestone 3). Gates for the later stages.
- A calendar start date for Feature Lock days.
