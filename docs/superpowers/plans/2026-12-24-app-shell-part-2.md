# App Shell, Part 2 (pages) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the app its pages (Home, the Office slot, Agents, Settings), a first run with checks, notifications, and tuning that the engine uses.

**Architecture:** Part 1 made the rules and the data types. This part connects them. `Workspace` stays the root view of the work screen; `shell/pages.rs` decides which page it draws. The settings live in 1 GPUI global. The engine gets 1 struct of run limits that can change while it runs. Home data is read off the UI thread, and the same data drives the notes and the Dock badge.

**Tech Stack:** Rust 1.100.1 (edition 2024), GPUI through `gpui-kit = "=1.1.0"`, tokio, toml.

**Spec:** `docs/superpowers/specs/2026-12-24-app-shell-design.md`, sections 9 and 10. Mockups: `docs/design/app-shell-quiet.html`, `docs/design/milestone-2-quiet.html`.

## Global Constraints

- Milestone 2 changes the same app in parallel. Keep edits in `views/workspace.rs`, `views/header.rs` and `views/summary*` small: a field, a call, a match arm. New behaviour goes into `crates/sdp-app/src/shell/` or `crates/sdp-app/src/pages/`.
- Leave out: the XP line, achievements, badge toast, artifact viewer. "Show prompt" is a plain read-only text view.
- Use the tokens of `theme.rs` and the parts of `views/parts/`. No second token set, no new colour, no new dependency.
- An icon that comes from an asset path draws blank in this app. Use a text glyph, a GPUI path, or `svg().data(include_bytes!(…))`.
- Each row, card, switch and button that a person can click has `.id()`, `.role()`, `.aria_label()`, `tab_index(0)` and a `focus_visible` style, and works with Enter or Space.
- Motion only when `cx.reduce_motion()` is false. One centered column of at most 760 px, except the Board and the Agents page.
- All text on the screen is simple English, sentence case, with a fix in each error text.
- No text shows a remote URL or a login name. The app never sets the git name or email.
- A note holds only the project name, the stage name and counts.
- Never pass `--dangerously-skip-permissions`, `--yolo` or `--bare`.
- Tests use temp folders and a fake CLI. No test touches `~/Library/Application Support/AI-SDP`, the global git config or the real `claude`. Never read a `.env` file.
- Blocking work (git, processes, reading all projects) runs in `cx.background_spawn`, not in a render or a click handler.
- Commits: plain messages, no tool attribution, stage by explicit path.

## Review Focus

1. A settings file from a newer version, or with 1 wrong value: the app opens the studio, keeps the other values and makes a copy before the first write. (Task 2)
2. The saved studio folder is gone (a disk that is not connected): the app shows the path and makes no folder. (Task 4)
3. A run ends while its project is archived or its agent file is deleted: no panic, no lost result. (Tasks 5, 8)
4. 2 fast changes of a setting, or a change during a run: the last value wins, and the live run keeps its own limits. (Tasks 2, 3)
5. A long or multi-line error from git or the CLI: at most 3 lines on the screen, with "Show more". (Task 1)

## File Structure

| File | Content |
|---|---|
| `sdp-app/src/shell/pages.rs` | `Page`, `SettingsSection`, `page_title`, `render_page` |
| `sdp-app/src/shell/actions.rs` | GPUI actions, `bind_keys`, `menus`, all from `SHORTCUTS` |
| `sdp-app/src/shell/alerts.rs` | `Alert`, `Alerts`, the alert line, `capped_text` |
| `sdp-app/src/shell/store.rs` | `SettingsStore` (GPUI global) |
| `sdp-app/src/shell/home_model.rs` | `HomeModel`: background read of the Home data |
| `sdp-app/src/shell/notifier.rs` | Collector, toast queue, macOS notifications, badge |
| `sdp-app/src/pages/{home,office,settings,agents,project_settings,about,shortcuts_sheet,palette}.rs` | 1 page or sheet each |
| `sdp-core/src/home.rs` | Pure rules of Home |
| `sdp-agents/src/engine/{limits,home,studio_agents}.rs` | Run limits; Home data; catalog, tuning and their commits |

---

### Task 1: Navigation, menus, alert line

**Files:** Create `shell/pages.rs`, `shell/actions.rs`, `shell/alerts.rs`, `pages/mod.rs`, `pages/office.rs`, `pages/shortcuts_sheet.rs`. Modify `main.rs`, `views/workspace.rs`, `views/sidebar.rs`, `shell/shortcuts.rs` (add a row for `escape` = "Close").

**Interfaces — Produces:**
- `pub enum Page { Home, Office, Stage, Agents, Settings(SettingsSection), ProjectSettings(String) }` (`Clone, PartialEq, Eq, Debug`), `pub enum SettingsSection { General, Look, Studio, Models, Limits, Notifications, Shortcuts, About }` with `ALL` and `label()`.
- `Workspace` fields `pub page: Page`, `pub alerts: Alerts`, `pub sheet_open: bool`; `pub fn open_page(&mut self, page: Page, cx)`. `open_page` closes the New project form, the Summary and the pickers. `open_chat` sets `page = Page::Stage`.
- `pub fn render_page(ws: &mut Workspace, t: Tokens, window: &mut Window, cx) -> AnyElement` is the only place that maps a `Page` to a view. `Page::Stage` calls the present stage code of `render_main`.
- `pub enum AlertId { Push, GitIdentity, Claude, StudioFolder, SettingsFile, StudioFile, Limit, Budget }` in order of importance; `pub enum AlertAction { AddRemote, Copy(String), ShowFile(PathBuf), OpenSettings(SettingsSection), CheckAgain, None }`; `pub struct Alert { id, text: String, action: AlertAction, details: Option<String> }`; `Alerts::{raise, clear, close, first, len, iter}`. `raise` replaces the alert with the same id.
- `pub fn needs_more(text: &str) -> bool`: true for more than 3 lines or more than 240 characters.

**Behaviour:** The app opens on Home. For now Home, Agents and Settings show their title and 1 line of text; Tasks 5, 6 and 9 fill them. Office shows "Office view comes here". The sidebar has Home and Office at the top, Agents and Settings at the bottom. A click on the mark opens Home. The top bar shows the page title on pages other than a stage. The bottom notice bar uses the 3-line cap with "Show more", and gets a close button. `NextStage`, `PrevStage`, `ToggleRightPanel` and the Summary do nothing on other pages. The menus and `bind_keys` read `SHORTCUTS`; milestone 2 keys stay the same. An action with no feature yet (palette, mute) is not in the menus until its task adds it.

- [ ] **Step 1: Write the failing tests.** In `pages.rs`: `the_app_opens_on_home`; `each_go_to_shortcut_opens_its_page` (`cmd-1` Home, `cmd-2` Office, `cmd-3` Agents, `cmd-,` Settings); `a_click_on_a_project_opens_its_stage_from_any_page`; `the_new_project_form_closes_when_a_page_opens`; `stage_keys_do_nothing_on_home`. In `alerts.rs`: `an_alert_with_the_same_id_replaces_the_old_one`; `the_most_important_alert_is_first`; `a_long_text_needs_more` (4 lines → true, 241 characters → true, 3 short lines → false). In `actions.rs`: `every_key_of_the_table_has_an_action` and `no_key_is_bound_twice`.
- [ ] **Step 2: Run** `cargo test -p sdp-app` **and see them fail.**
- [ ] **Step 3: Write the code.**
- [ ] **Step 4: Run the tests, clippy and fmt; all pass. Update milestone 2 tests that expect the first project to be open at start: they call `select` first.**
- [ ] **Step 5: Commit** `feat(app): pages, menus and the alert line`.

### Task 2: Settings that do not lose data

**Files:** Create `shell/store.rs`. Modify `settings.rs`, `main.rs`, `shell/checks.rs` (use the store value for the program).

**Interfaces — Produces:**
- `Settings` gets `#[serde(flatten)] pub prefs: ShellPrefs`, or an equal form that writes the keys of spec §10.11 at the top level.
- `pub enum Loaded { Missing, Read { settings: Settings, problems: Vec<String> }, NoStudio { problems: Vec<String> } }`, `Settings::load_from(&Path) -> Loaded`. Key by key: a bad value gets its default and its key is in `problems`. A file that is not TOML gives `NoStudio`.
- `pub struct SettingsStore { pub settings: Settings, pub problems: Vec<String>, path: PathBuf, .. }`, `impl Global`. `SettingsStore::settings(cx) -> &Settings`; `SettingsStore::change(cx, impl FnOnce(&mut Settings)) -> Result<(), String>`.
- Before the first write over a file that had problems, `change` copies it to `settings.toml.bak`; if the copy fails, it does not write. A write goes to a temp file in the same folder and then `rename`.
- At the start of `main`, before any thread: set `PATH` to `programs::run_path(…)`. `EngineConfig.claude_program` is `resolve_program(&prefs.claude_program)`, or the text of the setting when nothing is found.
- Theme from `prefs.theme`; window size and place from `prefs.window` when finite and on a screen, saved when the window closes or the app quits.

- [ ] **Step 1: Write the failing tests:** `an_old_file_loads_with_defaults`; `one_bad_value_keeps_the_others`; `a_newer_level_name_gets_the_default_and_a_problem`; `text_that_is_not_toml_is_not_a_first_run`; `the_first_write_makes_a_copy`; `no_copy_means_no_write` (a folder at the `.bak` path); `unknown_keys_stay_in_the_file`; `the_last_of_two_changes_is_on_disk`; `a_window_place_that_is_nan_is_not_used`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All checks pass.**
- [ ] **Step 5: Commit** `feat(app): settings store that keeps what it cannot read`.

### Task 3: Run limits, flags, push and commit problems in the engine

**Files:** Create `crates/sdp-agents/src/engine/limits.rs`. Modify `engine/mod.rs`, `engine/discuss.rs`, `claude.rs`, `types.rs`, `supervisor.rs`, `git.rs`; callers in `main.rs`, `test_util.rs`, `views/workspace.rs` (`push_to_team`), `views/right_panel.rs`.

**Interfaces — Produces:**
- `pub struct RunLimits { max_parallel: usize, default_model: ModelChoice, purpose_levels: BTreeMap<String, Level>, level_models: [String; 3], busy_fallback: bool, run_minutes: u32, run_usd: Option<f64>, day_pause_usd: Option<f64>, question_research_max: u8, lower_level_near_limit: bool }`, with `Default` = today's values. `EngineConfig` holds `limits: RunLimits` in place of `max_parallel`, `default_model`, `purpose_levels` and `run_timeout`. `Engine::set_limits(&self, RunLimits)` is for the next runs; a live run keeps its own. `Supervisor::set_max_parallel(usize)`.
- `RunSpec` gets `effort: Option<Effort>`, `max_usd: Option<f64>`, `fallback_model: Option<String>`. `fn limit_args(spec: &RunSpec) -> Vec<String>` in `claude.rs` is the only place with `--effort`, `--max-budget-usd` and `--fallback-model`. A gate run never gets a fallback.
- `EngineUpdate::Problem(EngineProblem)`, `pub enum EngineProblem { GitIdentity, Commit { first_line: String, details: String }, StudioFile(String) }`. A commit that fails because git has no name or email sends `GitIdentity` 1 time until a commit works.
- `Engine::push_to_team(&self) -> Result<(), PushProblem>` through `remote::push_checked` with 60 seconds. `Engine::studio_root(&self) -> &Path`.
- `Engine::cost_of_days(&self, days: u32) -> Result<Vec<(NaiveDate, f64, usize)>, EngineError>` for all projects, in local time, newest first.
- Day budget: when today's cost is at or over `day_pause_usd`, research runs that the app starts by itself wait. `StepAction::StartHeld` with the label "Start 3 research runs (paused by today's budget)" starts them.

`Workspace` turns each `PushProblem` and `EngineProblem` into the alert text and action of spec §10.4.

- [ ] **Step 1: Write the failing tests** (fake CLI): `limits_become_flags`; `a_gate_run_has_no_fallback_model`; `new_limits_do_not_change_a_live_run`; `more_places_start_a_waiting_run`; `fewer_places_do_not_stop_live_runs`; `a_missing_git_identity_is_one_problem` (set `GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1` and `user.useConfigOnly=true` in the temp repo only); `the_day_budget_holds_research_and_a_click_starts_it`; `a_level_uses_its_model_from_the_limits`. In the app: `each_push_problem_has_its_alert`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All workspace checks pass.**
- [ ] **Step 5: Commit** `feat(agents): run limits, budget and clear git problems`.

### Task 4: First run and "Check setup"

**Files:** Modify `views/setup.rs`, `main.rs`. Create `pages/about.rs` with `render_checks`, which both places use.

**Behaviour:** Spec §10.9 in full. The checks run in the background with `SystemRunner`; the card shows "Checking…" on each row until then. Start is off until `can_start`. "Check again" runs all. When the saved studio folder is not there, `AppRoot` opens this card with the text "The studio folder {path} is not there. Choose it again, or choose another folder." and `Engine::new` is not called. `Loaded::NoStudio` opens the card with "The settings file could not be read. Choose the studio folder again." After the start, a Claude program that is missing or not signed in raises the alert `Claude`, and `problems` raises `SettingsFile` with "Show the file".

- [ ] **Step 1: Write the failing tests** with a fake `CommandRunner`: `start_is_off_until_the_checks_pass`; `a_missing_git_name_blocks_start_and_shows_the_command`; `not_signed_in_does_not_block_start`; `a_missing_studio_folder_shows_its_path_and_makes_no_folder`; `check_again_reads_new_results`; `a_late_answer_of_an_old_check_is_ignored`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All checks pass.**
- [ ] **Step 5: Commit** `feat(app): first run with setup checks`.

### Task 5: Home

**Files:** Create `crates/sdp-core/src/home.rs`, `crates/sdp-agents/src/engine/home.rs`, `shell/home_model.rs`, `pages/home.rs`. Modify `lib.rs`, `sidebar.rs` (the count on the Home row), `project.rs` (`#[serde(default)] pub archived: bool`).

**Interfaces — Produces:**
- Core: `pub struct NeedItem { project: String, project_name: String, stage: StageKind, text: String, action: StepAction }` with `id() -> NeedId`; `needs_you`, `order_needs`, `current_stage`, `activity_line(&Event) -> Option<String>`, `board` as in spec §10.2. `state::current_stage` in the app calls the core function.
- Engine: `home(&self) -> Result<HomeData, EngineError>`, `pub struct HomeData { needs: Vec<NeedItem>, working: Vec<WorkingRun>, waiting: usize, projects: Vec<HomeProject> }`; `recent(&self, limit: usize) -> Vec<RecentLine>`. A project that cannot be read is skipped, and `HomeData.problems` names it.
- App: `HomeModel` entity with `refresh(cx)`: 1 read at a time in the background; a call during a read starts 1 more read after it. `Workspace::apply_updates` calls `refresh` 1 time for each batch that is not only text.

**Behaviour:** The layout, the order and the empty state of spec §10.2, List view only. A click on a need opens the stage and runs the step through `run_step`; Lock and Pass open their question and do not act. "Working now" updates its times 1 time each second while a run is live and Home is open. Stop calls `cancel_run`.

- [ ] **Step 1: Write the failing tests.** Core: 1 test for each row of the activity table and for each `StepAction` (needs the person or not), the order, `current_stage` in its 3 cases, 1 column for each project in `board`. Engine: `home_skips_a_broken_project_and_names_it`; `recent_is_newest_first_and_stops_at_the_limit`; `an_archived_project_is_not_on_home`. App: `a_need_opens_its_stage`; `lock_on_home_asks_first`; `no_projects_shows_the_start_text`; `updates_during_a_read_give_one_more_read`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All workspace checks pass.**
- [ ] **Step 5: Commit** `feat: Home shows what needs you, what works and what happened`.

### Task 6: Settings page

**Files:** Create `pages/settings.rs`. Modify `main.rs` (restart of the engine), `views/new_project.rs` (the score of the setting).

**Behaviour:** Spec §10.3 and §10.4. The rows are our own: a label, a help text and 1 control from gpui-component (`Switch`, `Button` with `dropdown_menu`, `Input`). The `setting` part of the library uses asset icons, so it is not used. The sections are at the left; a search field filters rows by label and help text over all sections. A text field saves on Enter and on blur; a wrong value shows its rule under the field and is not saved. A change calls `SettingsStore::change`, then `Engine::set_limits`. A change of the studio folder, the agents folder or the Claude program emits `WorkspaceEvent::Restart`; with live runs the page refuses: "Wait for the 2 live runs to end, or stop them first." The Remote field is empty after a save and the page shows only `remote_host`. The section About uses `pages/about.rs`. Notifications has the rows of Task 7; until then the section is not in the list.

- [ ] **Step 1: Write the failing tests:** `a_switch_saves_at_once`; `a_wrong_number_is_not_saved` (0 and 9 for "Runs at the same time"); `a_new_limit_reaches_the_engine`; `the_studio_folder_cannot_change_during_a_run`; `the_remote_row_shows_the_host_only`; `the_search_finds_a_row_in_another_section`; `a_refused_url_shows_why`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All checks pass.**
- [ ] **Step 5: Commit** `feat(app): Settings page with the studio remote`.

### Task 7: Notifications, mute and the Dock badge

**Files:** Create `shell/notifier.rs`. Modify `pages/settings.rs` (section Notifications), `main.rs` (top bar: toast line, "Muted"), `views/workspace.rs` (1 call for each batch), `shell/actions.rs` (Mute).

**Interfaces:** Consumes `notify::*`, `HomeModel`, `dock_badge::set_badge`, `Alerts`. Produces `Notifier::{on_updates, on_needs, tick}` and `Notifier::mute(Mute, cx)`.

**Behaviour:** Spec §10.7 in full, without the badge note of milestone 2. The order is: collect for 2 seconds, `decide` for each note, then `coalesce` for each delivery. The first `HomeData` after the start is the base and sends nothing. A click on a macOS notification brings the window to the front and opens the place. The badge is needs plus alerts. The macOS call is behind a trait `Deliver`, so a test sees what would be sent.

- [ ] **Step 1: Write the failing tests:** `the_first_list_sends_nothing`; `five_runs_of_one_stage_give_one_note`; `a_note_for_the_open_stage_is_not_shown`; `mute_stops_toasts_but_not_alerts`; `a_muted_project_is_quiet`; `the_toast_queue_holds_three`; `a_background_window_gets_the_system_note`; `outside_a_bundle_nothing_goes_to_macos`; `a_note_has_no_message_text`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All checks pass.**
- [ ] **Step 5: Commit** `feat(app): notifications, mute and the Dock badge`.

### Task 8: Catalog and tuning in the engine

**Files:** Create `crates/sdp-agents/src/engine/studio_agents.rs`. Modify `engine/mod.rs` (`library`, `model_for`, `start_run`), `project.rs` (`AgentRef` gets `#[serde(flatten)] tuning`, old files load), `thread.rs` and `events.rs` (`effort`, `tuned`, with defaults), `types.rs` (`ToolPolicy::tools()` and `required_tools()`), `claude.rs` (the tools of the spec), `composer.rs` and `popups.rs` (an off agent).

**Interfaces — Produces:**
- `Engine::catalog() -> Arc<AgentCatalog>`, `studio_config() -> StudioConfig` (raw), `config_problems()`, `edit_studio(message: &str, f: impl FnOnce(&mut StudioConfig)) -> Result<(), EngineError>`, `set_stage_agents(project: Option<&str>, stage, Vec<AgentRef>)`, `add_agent`, `edit_agent`, `delete_agent`, `import_agent`. Each edit takes the `io` lock, reads the raw file, writes it, commits only that path, and loads the catalog again.
- `RunSpec.tools: Vec<String>` from `ResolvedTuning.tools`; the CLI gets these and never a tool that is not in the policy.

**Rules:** Clean each tuning (`Tuning::cleaned`) before `resolve`, also from `project.toml`. A gate run with no model is Deep. The choice of the composer wins for the model of 1 message. A failed write leaves the file and the memory as they were. A `studio.toml` that cannot be read raises `StudioFile`, runs use the defaults, and `edit_studio` refuses.

- [ ] **Step 1: Write the failing tests** (fake CLI): `a_tuned_run_passes_effort_and_budget`; `a_gate_run_ignores_agent_and_stage_tunings`; `the_composer_choice_wins`; `tools_off_shrink_the_tools`; `a_tool_outside_the_policy_is_never_passed`; `a_hand_edited_project_file_is_cleaned`; `an_old_project_file_loads`; `an_edit_commits_one_path_only`; `an_unreadable_studio_file_is_not_written`; `a_live_run_survives_a_delete_of_its_agent`; `an_off_agent_is_not_in_the_pop_up`; `the_thread_says_tuned`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All workspace checks pass.**
- [ ] **Step 5: Commit** `feat: agent catalog and tuning in the engine`.

### Task 9: Agents page

**Files:** Create `pages/agents.rs`, `pages/tuning_panel.rs`, `pages/agent_form.rs`.

**Behaviour:** Spec §10.5 and §10.6 (panel, warnings, "Not used" with Remove). Keep the result of `AgentsModel::groups` in the page and compute it again only when the filter, the search or the catalog changes. The list of 225 rows uses `uniform_list`. Edit and Delete show only for `AgentSource::Studio`. Each error of a save shows next to its field or button.

- [ ] **Step 1: Write the failing tests:** `the_search_and_the_filters_change_the_list`; `an_agent_in_use_cannot_be_turned_off`; `a_group_switch_skips_agents_in_use`; `a_new_agent_is_in_the_list_and_in_git`; `delete_is_refused_while_a_stage_uses_the_agent`; `a_saved_tuning_is_in_studio_toml`; `a_stage_keeps_one_agent`; `a_change_of_the_lead_warns_when_there_is_a_score`; `a_bundled_agent_has_no_edit`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All checks pass.**
- [ ] **Step 5: Commit** `feat(app): Agents page with tuning`.

### Task 10: Palette, project settings, window, Board

**Files:** Create `pages/palette.rs`, `pages/project_settings.rs`. Modify `pages/home.rs` (Board, "Show archived", row menu), `main.rs` (close hides, reopen, quit question), `shell/actions.rs`.

**Behaviour:** Spec §10.10 and the Window rule of §10.1. The Board is last. If the time ends, it is the part that is cut.

- [ ] **Step 1: Write the failing tests:** `the_palette_opens_a_project`; `the_palette_runs_an_action`; `archive_is_refused_during_a_run`; `an_archived_project_comes_back`; `quit_asks_when_runs_are_live`; `the_board_choice_is_saved`.
- [ ] **Step 2: See them fail. Step 3: Write the code. Step 4: All checks pass.**
- [ ] **Step 5: Commit** `feat(app): command palette, project settings and the Board`.

### Task 11: Whole-app review and landing

- [ ] Merge the newest `milestone-2` or `main`; run the 3 checks.
- [ ] Whole-branch code review (most capable model), 1 fix wave, 1 scoped re-review.
- [ ] Run the debug bundle with the dev seed and a scratch HOME. Take pictures of each page and state in light and dark. Review them with the impeccable skill and a fresh reviewer against `docs/design/milestone-2-quiet.html`. Fix the findings with tests.
- [ ] Check `README.md` against the app. Merge into local `main` with no force. Do not push.
- [ ] Release bundle 1 time, with 4 GiB or more free. Report the commit id, the path and what was not checked.
