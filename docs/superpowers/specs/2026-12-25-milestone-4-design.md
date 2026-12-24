# AI-SDP — Milestone 4: Design (ship, care and change)

Date: 2026-12-25 · Status: written by the governor in the owner's place, for the owner to check (§13, §14) · Builds on: [milestone 1](2026-12-23-engine-and-chat-design.md) ("M1"), [milestone 2](2026-12-24-milestone-2-design.md) ("M2"), [milestone 3](2026-12-24-milestone-3-design.md) ("M3", in the version of its build branch), [app shell](2026-12-24-app-shell-design.md) and [office view](2026-12-24-office-view-design.md).

## 1. Goal and why

After milestone 3, a project has code that passed its checks on the main branch of the client repo, on this Mac. It stops there. The person ships by hand, in other programs, with no record. A new wish of the client has no place, and a retainer project cannot continue after its first build.

Milestone 4 closes the circle. The app prepares a release, the person ships it with 1 click for each action, and the app keeps the record. After the release, a client's bug, question or change goes into the same project and becomes work with the same gates.

The 6 parts: **Ship & Care** (checks, reviews, gate, notes, tag, deploy, handover pack), **Send** (push and pull request), **Care** (tickets after the release), **Changes** (priced change requests), **Sync stages** (later stages catch up) and **Increments** (a retainer project ships 1 part for each billing cycle). The user is the owner alone (phase 1). Nothing here may block the organisation phase.

## 2. Non-goals

- Invoices, tax, payments, and a price that the app calculates.
- A message to the client. The app makes text to copy. The person sends it.
- On the forge: a merge, a release page, a comment, an issue, or a pull request on a forge other than GitHub.
- An automatic rollback, server monitoring, or setup of a server, a domain or a host account.
- A fix that starts from an old tag (§13.9), other agent CLIs (milestone 5), a background runner.

## 3. Anti-goals (failure even if it works)

- The app pushes, opens a pull request or deploys without a click on a card that shows the exact command, target and content.
- 1 click does 2 of these actions, or an old card sends something that it did not show.
- The app sends the main branch before the release is reviewed and locked.
- An agent gets a tool, a command or a credential for one of these actions.
- A force-push, or a tag that the app moves or deletes.
- The app reads, stores or prints a credential.
- A file or text for the client holds hours, scores, run costs, chats, or model names.
- "Live" or "Sent" on screen when nobody knows it.
- A bug fix, a change or a Sync removes finished work, or edits that a person made in a task folder.
- A person is in a card, box or page with no way back by mouse.

## 4. Constraints

- All constraints of M1, M2 and M3 stay. That includes the CLI base flags, "deny, never ask", the 3 run policies, the sandbox proof, the hardened git, and the rule that the app decides if a check passed.
- M3 §5 says that the app never pushes and makes new branches only under `sdp/`. The exceptions, each after its own click: a push, a pull request, a release tag, a branch `build/…` or `prototype/…` on the remote, the private ref `refs/sdp/remote/…`, and a forward move of the main branch by "Get main from the remote".
- `git` and the forge CLI `gh` run as they are installed. The app asks for no password and saves none.
- Tests never contact a real remote, forge or host. They use a bare repo in a temp folder and a fake `gh`. Old studio files must load (§7.7). The app writes no tool attribution into commits, tags, pull requests or files.

## 5. What exists and is reused

| Need | Reused from | New in milestone 4 |
|---|---|---|
| Gate, next steps, Summary, gate brief | `sdp-core::flow`, `work::gates` | The arm for Ship, new `StepAction` values |
| Review and its pass rule | `ReviewRecord`, `record_passes`, `TaskReview` schema | 2 new purposes with the same shape |
| Task plan, runner, board, merge queue, final review, Land | M3 §9.2 to §9.10 | The same code runs for increments and fixes (§7.1) |
| "Fix findings" and "Add tasks for the gaps" | M3 TaskPlan with `fixes` | Tickets and release findings are `fixes` too |
| Feature list, table, versions, estimate gate | M2 §9.4, `Estimate`, `feature_lock_checks` | The lock of an increment is this stage again |
| Feedback paste, sort, decide | M3 §9.7 | Tickets follow the same pattern |
| Plan revision with frozen Passed tasks | `work::revise` | Sync shows the result before it applies |
| Client-safe files | `frozen_spec`, `test_report`, `md()` | Release notes, handover pack, change text |
| Remote URL rules, error names, redaction | `sdp-agents/src/remote.rs` | A push of exact commits for a client repo |
| Home, notifications, Back, alerts | App shell §10.1, §10.2, §10.7 | New rows and steps, no new system |
| "Ship It" badge, `ChangeRequest` event | `game.rs`, `events.rs` | Nothing. They start to work |

## 6. User flows

Every card has a close button. Every page has the Back button of the app shell. Closing a card never runs, sends or deletes anything.

### 6.1 Ship & Care

**Start.** Pass from Build opens the stage. 3 runs start by themselves on the locked commit of Build: **ReleasePrep** (it drafts the checklist, the notes and the handover details), **ReleaseReview** and **SecurityReview**. They do not wait for Land, because the content is the same (§8.1). A release has both reviews. A small fix can have 1 (§8.7).

```
06 · SHIP & CARE     Needs: a tag · the release is not live                          [Lock]
Release   1.0.0  [Edit]     Commit 4e1c9d2 on main     Target https://acme.example [Edit]
1  Checks and reviews
   ●  Checks          npm run build · npm test          passed
   ●  Release review  Reality Checker                   passed   [Open]
   ◐  Security review Senior SecOps                     running
2  Checklist  5 of 8                                                        [Add an item]
   [x] There is a backup of the live data, or there is no live data yet
   [ ] The secrets are set at the host: DATABASE_URL, MAIL_KEY      [Not needed…]
3  Release notes      Draft                                       [Edit]  [Approve notes]
4  Tag                v1.0.0 is not made yet                                   [Make tag]
5  Go live     Not live   [Deploy…] [I deployed it myself] [My push deploys it] [No deploy]
6  Handover pack      Made when 1 to 5 are ready          [Open]  [Save a copy to a folder…]
7  Send to client     main and v1.0.0 go out after the lock             [Send a branch…]
```

**The person's steps.** Rows can be done in any order, but a button that needs an earlier row is off and says why ("Needs: a green security review").

1. **Release details.** Version, target (a web address or free text) and deploy command. The app suggests the version by rule (§8.2). A person types the deploy command and the target. An agent never fills them in, because its input is untrusted text.
2. **Checklist.** 5 fixed items come from the app: backup, a way to go back, secrets at the host, domain and certificate, and the client's yes to the date. ReleasePrep adds at most 12 items for this product, tagged "Suggested". The person ticks an item, or clicks "Not needed…" and gives a reason. The person can add items, and remove the suggested ones.
3. **Findings.** A review that fails shows its findings with the button **Fix in Build**. A box says: "This unlocks Build with 2 findings as new tasks. Ship & Care goes out of date until you pass Build again. Your checklist and notes stay." Buttons: "Unlock Build and plan the fixes", "Cancel".
4. **Release notes.** 3 lists for the client: New, Changed, Fixed. A 4th list, "Known limits", can be empty. The person edits the text. "Approve notes" is needed for the gate. An edit after that takes the approval away.
5. **Tag.** "Make tag" makes the tag on this Mac only. The text beside it: "The tag stays on this Mac until you push it."
6. **Go live.** 4 ways, and the person selects 1:
   - **Deploy…** opens the action card (§6.2). After the command ends, the card asks: "The command finished without an error. Open the target and look. Is the release live?" with "Yes, it is live" and "No, there is a problem".
   - **My push deploys it** is for a host that deploys when the main branch moves. The gate accepts this plan, because main goes out only after the lock. The row says "Not live yet. Lock, then push main." After the push it asks: "Is the release live?" The person can also answer when the release went out in another way, for example with a push in a terminal.
   - **I deployed it myself** asks for 1 line: "Where and how?" **No deploy** asks for the reason, for example "The client deploys".
7. **Handover pack.** "Open" lists the files, each opens in the viewer, and has the details that a person can edit: how to run it, services, names of variables, care terms. "Save a copy to a folder…" shows the file list and the folder, then copies. A check box "Include the code as a .zip file" is on when there is no remote, else off.
8. **Lock.** The person locks, "Ship It" is earned, and Care opens (§6.3). The note in the chat: "Release 1.0.0 is locked. New work goes into Care or Changes."
9. **Send to client.** The main branch and the tag go out only from the locked stage. The row then says "main: 14 commits not sent (seen at 10:42)" with "Push…" and "Look again". Before the lock, "Send a branch…" sends another branch (§6.2). With no remote it says: "This code folder has no remote. That is fine: you can give the client the handover pack with the code."

After the lock, Push, Deploy, "Is the release live?" and "Save a copy" still work. They write only to `outside/`, not to files of the stage. A locked Ship & Care stage can be unlocked with a reason, for example after a rollback. The other stages of a shipped unit cannot be unlocked while Ship & Care is locked.

### 6.2 Outside actions: push, pull request, deploy

All 3 use 1 card, the **action card**. A deploy opens from Ship & Care. A push opens from these places:

| What goes out | From | Branch on the remote |
|---|---|---|
| The release, with its tag | Ship & Care, only when it is locked | The main branch |
| The build, so that the client can review it | A locked Build, and Ship & Care | `build/<unit id>` |
| The prototype, so that the client can see it | A locked Prototype Lock | `prototype/<unit id>` |

Until the release reviews pass, each push and pull request card says: **"This code has no release review yet."** The main branch is refused until the lock: "The app sends main only after the release is locked." The name of another branch always starts with `build/` or `prototype/`, and the person can edit the rest. So a push cannot reach `main`, `master` or `production` by a typed name.

```
Push to the client                                                                     ×
Target    github.com/acme/crm     branch main     tag v1.0.0
Command   git push --porcelain --atomic … origin 4e1c9d2…:refs/heads/main 77ab…:refs/tags/v1.0.0
On the remote now   main is at 81ab03f. The tag is not there.              seen at 10:42
Will be sent        14 commits · 61 files · +4,120 −310                         [Show diff]
   4e1c9d2  Merge task t12  2 h ago    0b77e1a  Contact export (round 2)  3 h ago   … 12 more
A push can start a deploy at your host. Your own git sign-in is used. Git hooks do not run.
                                                        [Cancel]   [Push 14 commits now]
```

- **Opening the card sends nothing.** It asks the remote for the place of the branch and the tag (`git ls-remote`). While it waits: "Looking at the remote…" with Cancel.
- **The click sends what the card shows, or nothing.** The engine reads everything again. If a value changed: "Something changed since you opened this card. Look at it again." The card then shows the new values.
- After it ends: "Sent. main is at 4e1c9d2 on github.com/acme/crm." The line stays in the list "Sent and deployed" of the stage, with the time and the person.

**Pull request.** For a client who reviews the build on the forge. It is 2 actions with 1 click each: "1 Push the branch", then "2 Open the pull request". The second card shows the repo, the base, the head branch, the title, the full text (the person can edit it) and the check box "Draft". Until the release reviews pass, it adds: "If you merge it now, your host can deploy code that has no release review." After it opens, the stage shows the address with "Open in browser" and "Look again". When the forge says that it is merged, the step is "Get main from the remote". This fetches and moves the local main branch forward only. The person merges on the forge, not in the app. When the work is on the main branch of this Mac already, the card adds: "Your main branch on this Mac has this work already. Merge it on GitHub with a merge commit, not with a squash. Else the 2 main branches differ."

**A possible key.** The app looks for keys in everything that goes out (§8.8). A hit blocks the send. The card shows file and line, never the value: "There is a possible key in `src/mail.ts`, line 14 (commit 0b77e1a)." The person can fix it, or click "This line is no secret…" and give a reason. The mark counts only for this exact line. When the line is in an older commit, the card adds: "A fix in a new commit does not help, because the old commit goes out too. Make a new key at the service. When the old key is dead, mark the line and say so."

| Case | Text on the card | Way on |
|---|---|---|
| No remote | This code folder has no remote. To add one, run this in the folder: `git remote add origin <address>` | Copy command · Look again · Close |
| The remote has no main branch yet | A pull request needs a main branch on the remote. The first release makes it. | Push the branch · Close |
| Git reads from 1 address and pushes to another | The remote has different addresses to read and to push. The app cannot check what it sends. | Copy command · Look again · Close |
| `gh` is not installed | Pull requests need the GitHub CLI (`gh`). It is not on this Mac. | Push the branch · Copy title and text · Look again |
| `gh` is not signed in | The GitHub CLI is not signed in for github.com. Run `gh auth login` in a terminal. | Copy command · Look again |
| Another forge | The app can open pull requests on GitHub only. Push the branch, then open the request at your host. | Push the branch · Copy title and text |
| The remote has other commits | The remote has commits that you do not have. The app never overwrites them. | Get main from the remote · Close |
| "Get main" finds that both sides have own commits | Your main branch and the remote have different commits. The app changes nothing. Solve it in a terminal. | Show both lists · Look again · Close |
| The same commits are there | Nothing to send. The remote has it all. | Close |
| Sign-in failed | Git could not sign in to github.com. Try the same push in a terminal. | Copy command · Close |

**Deploy card.** It shows the command, the folder, the commit, the target, and "since your last deploy: the command changed from … to …". It shows the script behind the command, and the scripts `pre…` and `post…` around it. For any other command it says: "The app cannot see what this command starts." Then this text: "This command runs on your Mac with your own rights, outside the sandbox. It can run code from the project, and it can use files in the folder that git does not track (3 here)." with "Show names". Buttons: "Cancel", "Deploy 1.0.0 now". While it runs, the card shows the output and "Stop". Stop asks: "Stop the deploy? The target can be in a half-finished state." Buttons: "Stop it", "Let it run". A deploy command that holds a value is refused at "Edit": "`API_KEY=…` puts a value into a file that your team shares. Set it in the settings of your host."

### 6.3 Care

A **Care** row shows under the project in the sidebar after the first locked release. Before that, a care link says: "Care starts after the first release. Until then, use the feedback card in Prototype Lock."

```
‹ Back   Acme CRM · Care                                                       [New ticket]
NEW
  T-004  "The export is empty"          by mail, Mia     today      Sorting…
DECIDE
  T-003  Bug · high    Login fails on old phones         f1 Login   [Plan a fix] [More ▾]
  T-002  Change        Add a dark theme                             [Make a change request] [More ▾]
  T-005  Question      How do I add a user?                         [Answer] [More ▾]
IN WORK
  T-001  Bug           Wrong date in the report          Fix 1 · Build: 2 of 3 tasks passed
RELEASED, TELL THE CLIENT
  T-006  Bug           Typo on the start page            in 1.0.1   [Copy text] [Close]
CLOSED 12  ▸
```

1. **New ticket** takes pasted text or a dropped text file, who sent it, and the date.
2. **CareSort** runs by itself for a new ticket. It suggests the kind, the feature, how bad it is, a short title, and a reply. The person can change each one. "More ▾" has: change the kind, edit, close with a reason.
3. **Question:** "Answer" opens the draft reply. The person edits it, copies it, sends it in their own mail program, and clicks "Mark as answered".
4. **Bug:** "Plan a fix" puts the ticket into the next **fix**. A bar at the bottom says "2 bugs selected" with "Start Fix 2". A fix has only Build and Ship & Care. The tickets become tasks through the planner, and the runner of M3 starts by itself when the setup did not change. The start card warns when it is true: "The main branch has work that is not released yet: Increment 2. This fix will ship it too." Buttons: "Start the fix", "Cancel".
5. **Change:** "Make a change request" opens a filled change (§6.4).
6. When the release of a fix is locked and live, or needs no deploy, its tickets move to "Released, tell the client". "Copy text" gives a short reply with the version. "Close" ends it. A closed ticket can be opened again.

### 6.4 Changes

A **Changes** row shows under the project after Feature Lock is locked. A change comes from 4 places: "New change", a ticket, a feedback item with the decision "Later", or the refusal text of Unlock on Discuss and Feature Lock, which now has the button "Make a change request".

```
‹ Back   Acme CRM · Changes                                                   [New change]
KEPT FROM CLIENT FEEDBACK
  "Can we also have invoices as PDF?"      [Make a change request] [Drop]
CR-002  Dark theme                                                    Waits for your decision
  What changes     + f12 Theme switch     ~ f1 Login: scope changed     − nothing
  Effect           About 3 more working days · 11 h (internal)          2 tasks already passed for f1
  Price for the client   [ 1,200.00 ] [EUR]    or  [x] No extra price
  When             ( ) Now: Prototype, Prototype Lock and Build must be updated
                   (•) In a later increment: nothing that you have now changes
  How did the client agree?  [ mail from Mia, 3 January        ]
  [Open the feature rows]  [Copy text for the client]  [Decline]  [Approve]
CR-001  Export as CSV          Approved 28 Dec · in Increment 2
```

1. The person writes the wish, 1 or more sentences. **ChangeEstimate** runs by itself and proposes rows to add, to change and to drop, with size, effort, approach, risk, order and days. Its open questions show under the wish. The person edits the wish and clicks "Estimate again".
2. The person edits the rows in the feature table of M2. The price is typed by the person. The app never derives it from hours.
3. "Copy text for the client" shows the text first (§8.6). It has no hours.
4. **Approve** is off until each row is complete, a price or "No extra price" is set, and the agreement line is filled. "Decline" asks for a reason. A declined change can be opened again. "Take back approval" works until a unit or the feature list has the change. After that, a new change is the way.
5. **Now** writes a new version of the feature list and marks the later stages out of date. Sync (§6.5) is the next step. It is possible only while Ship & Care of the main unit is not locked. **Later** changes nothing that exists. The change waits on the Increments page. The default is Later when Build has started, else Now.

### 6.5 Sync stages

A stage is out of date when an earlier stage was unlocked, or when a change was applied. **Sync stages (n)** shows in the header of the changed stage, in each stage that is out of date, and in the Summary.

```
Sync stages                                                                            ×
Feature Lock changed: version 2 → 3 (CR-002)       + f12 Theme switch    ~ f1 Login
1  Prototype        Out of date    Keeps 9 passed tasks                 [Update this stage]
2  Prototype Lock   Waits for Prototype. Keeps your 6 feedback decisions
3  Build            Waits for Prototype Lock. Keeps 4 passed tasks
Nothing is deleted. Work that is replaced stays in the branches sdp/acme-crm/kept/…
```

1. The person updates 1 stage at a time, in order. The button is off while a run of the stage is live ("Wait for 1 run, or stop it"). After "Update this stage" the new inputs wait beside the old ones, and the planner makes a **proposal**. Nothing uses them yet.
2. The proposal shows as "Keep 9 · Change 1 · Add 2 · Remove 0", with the task table. Buttons: "Use this plan", "Plan again with a note…", "Not now". "Not now" keeps the proposal, and the stage stays out of date.
3. "Use this plan" swaps the new inputs and the plan in. The stage is Active and the runner continues. The person locks it when its gate passes. Then the next stage can update.
4. When nothing that a stage uses has changed, the row says "Nothing changed for this stage" with "Mark as up to date". No run starts, no work repeats, and the person locks again.
5. "Pass to next stage" into a stage that is out of date does the same as "Update this stage", so there are not 2 ways with 2 results.

### 6.6 Increments

An increment is a part of the product with its own **Lock, Build and Ship & Care**. The first increment is the Build and Ship & Care of the project itself, with Prototype Lock as its lock, so nothing moves. Increment 2 and later, and fixes, are small units under the project.

**Plan.** On a retainer project, Prototype Lock shows the increment card. The person sets the first day of the first cycle, the cycle length (1 month by default) and the hours for each cycle (internal). The app splits the features by rule (§8.4). The person moves features with a menu on each row ("Move to Increment 3"). Increment 1 of this plan is the scope of the first Build, so Build shows no scope card (M3 §9.8). A retainer project with no plan still gets that card.

```
‹ Back   Acme CRM · Increments                            Cycle: monthly from 1 Jan 2027 [Edit]
1  Shipped 1.0.0     1 Jan to 31 Jan 2027    f1 Login · f2 Contacts · f3 Deals          [Open]
2  Build             1 Feb to 28 Feb 2027    f4 Import · f5 Reports     7 of 12 tasks   [Open]
3  Planned           1 Mar to 31 Mar 2027    f6 Billing                       [Start increment 3]
Fix 1  Shipped 1.0.1                         T-001                                      [Open]
NOT PLANNED YET
   CR-002  Dark theme     + f12 Theme switch    ~ f1 Login                    [Move to… ▾]
```

1. "Start increment 3" makes the unit and opens its Lock stage. The feature list run of M2 refreshes the estimates for its rows only. The person checks, locks and passes. Name and scope of a feature are read only here, because a scope change needs a change request.
2. Build of an increment plans and runs as in M3. There is no scope card, because the lock has set the scope.
3. Increment 3 can be in Lock while increment 2 is in Build. Its Build can start when every feature that it needs is on the main branch. Else Pass says: "f6 needs f5, which is not on the main branch yet (Increment 2)." with "Open increment 2".
4. A unit that is not shipped 1 day after its cycle shows "Past its cycle". The person can move features that are still in Lock to another increment. Nothing moves by itself. "Edit" at the cycle changes the dates of all increments and says how many.
5. "Move to…" offers planned increments, a new one, and an increment whose Lock is still open. A change moves as 1 piece, with all its rows. "Not planned yet" lists each approved change that no unit has, also one that only changes a feature.
6. A fixed project gets the page when a change was approved for later. There are no cycles, and the person makes increment 2 from the changes under "Not planned yet".

## 7. Data model

### 7.1 Units

A **unit** is a set of stages with its own files, runs and branches. The engine keys everything with a project id (a string) and a stage. Milestone 4 keeps that: each unit is a project folder of its own that names its parent.

| Unit | Id and folder | Stages |
|---|---|---|
| Project, with increment 1 | `projects/acme-crm/` | All 6 |
| Increment n ≥ 2 | `projects/acme-crm-i02/` | Lock (`02-feature-lock`), Build, Ship & Care |
| Fix n | `projects/acme-crm-f01/` | Build, Ship & Care |

- The `project.toml` of a unit has a `[unit]` part with `parent = "acme-crm"`. This part makes it a unit, never its folder name. So `check_slug`, `project_dir`, chats, runs, events, task files, commits, `.gitignore`, start-up recovery, `cost_of_days`, branches (`sdp/acme-crm-i02/build`) and worktrees work as they are.
- **Settings come from the parent.** `Studio::read_project(unit)` takes the name, client, track, agents, `code`, `[release]`, `[retainer]` and `archived` from the parent's file of now, and shows "Acme CRM · Increment 2". A writer of these fields writes to the parent. The code folder, the package caches and the approvals of `local.toml` are under the parent's id too. `max_parallel` and 1 merge at a time count over all units of the project.
- **New code for units:** `UnitPart` with `stages()`, `next_in(stage)` and `label()`, in place of `StageKind::ALL` and `next()` for Pass, Summary, Home, the sidebar and Sync; the label "Lock" for `FeatureLock`; `Studio::units_of(parent)` for the groups in the sidebar, Home and the office; and the sums of `progress` (XP) and `cost_today` over a project with its units. `create_unit` starts Lock or Build, not Discuss.

| Case | What happens |
|---|---|
| The parent gets a new name | The folder names stay (app shell §10.10). The units show the new name at once |
| The parent is archived | Its units hide and come back with it. This is refused while a run or an outside action of any unit is live. Costs still count. A unit alone cannot be archived |
| The parent's folder is deleted, or gets another name by hand | The app itself never deletes a project. The unit shows as "Its project acme-crm is not there", read only. Its costs still count. Way out: put the folder back, or "Show in Finder" |
| A normal project already has the name `acme-crm-i02` | It stays a normal project. The new unit takes the next free folder name, `acme-crm-i02-2`. Its number stays 2, because the number comes from `[unit]`. The other way round, a new project with the name of a unit is refused, as for each name that exists |

- **Start of an increment.** The engine writes `inputs/frozen-spec.md` (a copy from the project) and the first `estimate.json`: the rows of its features from the feature list, with the changes of this unit and of earlier units laid over them, and the new rows of its changes. Then the FeatureList revision runs. At Pass, `build-scope.json` is written by rule from `[unit]`. **Start of a fix:** Build opens at once. Its `build-scope.json` has only tickets.
- **Build of a unit** differs from M3 in 3 points. The build branch is cut from the tip of the main branch. TaskPlan gets the unit's estimate, the frozen spec and the text of its tickets (untrusted). The scope for the plan and the final review is: its features, and as `fixes` its tickets and its changes to built features (§8.3), each as `ScopeFeature { id: "T-003", name: <title> }`. So "built" means "fixed" for a ticket, and `test_report` must find a task by `fixes` also.
- **Known ids.** f4 can need f1, which another unit built. So in a unit, `feature_lock_checks` and `PlanScope.features` get the ids of the project's list (§8.3), not only its own rows. `must_cover` holds its own features and the new features of its changes. A fix has no estimate: `must_cover` is empty, and its plan must cover only its tickets.

### 7.2 Files

```
projects/<slug>/
  project.toml                      + [release], [retainer]
  stages/06-ship/artifacts/         release.json · release-prep.json · release-notes.md
                                    release-review.json · security-review.json · handover/…
  stages/NN/artifacts/tasks.proposed.json     a Sync proposal that the person did not use yet
  stages/NN/inputs/next/…           the new inputs that wait with it
  changes/CR-001.toml
  care/T-001.toml
  outside/<id>.toml                 1 record for each push, pull request and deploy
  not-secrets.toml                  lines that a person marked as "no secret"
  increments.json                   increments that did not start
projects/<slug>-i02/, …-f01/        project.toml with [unit], stages/ events/ runs/ outside/
```

M1 named `changes/CR-NNN.md`, `increments.json` in Prototype Lock, and care tickets in `06-ship/`. The new places are: TOML, because the app reads the change; the project folder, because the plan and the tickets change after those stages are locked. `changes/`, `care/`, `not-secrets.toml` and `increments.json` are only in the parent.

### 7.3 Formats

```toml
# project.toml (new parts, all optional)
[release]
deploy = "npx some-host deploy --prod"   # typed by a person; validate_command of M3, and no NAME=value
target = "https://acme.example"
remote = "origin"
currency = "EUR"                         # the first value for a new price
care_terms = "…"                         # typed by a person, for the handover pack
[retainer]
first_day = 2027-01-01
cycle_months = 1
hours_per_cycle = 60                     # internal

# project.toml of a unit; slug = "acme-crm-i02"
[unit]
parent = "acme-crm"
kind = "increment"                       # or "fix"
number = 2
cycle = 2                                # increments of a retainer only
features = ["f4", "f5"]
changes = ["CR-002"]                     # brings its rows: the new f12, and the change to f1
tickets = ["T-003"]                      # an increment can take bugs too
started_at = "2027-01-30T09:00:00Z"

# changes/CR-002.toml
id = "CR-002"
title = "Dark theme"
text = "…"                               # the client's wish, untrusted
source = "ticket:T-002"                  # or feedback:<item id>, or person
state = "priced"                         # draft | priced | approved | declined
place = "later"                          # now | later
dropped = []                             # ids of features that go away
no_price = false
price = { amount = 120000, currency = "EUR" }   # smallest unit of the currency, a whole number
agreed = "mail from Mia, 3 January"
decided = { by = "Sam", at = "2027-01-03T10:00:00Z" }
[[rows]]                                 # FeatureEstimate of M2 (id, name, …); a new id adds, a known id changes
```

- **`care/T-003.toml`:** `id`, `kind` (`bug`, `question` or `change`; missing = not sorted), `severity` (`low`, `medium`, `high`), `title`, `text` (untrusted), `from`, `received` (a date), `feature`, `reply`, and `closed = { reason, at }` (missing = open).
- **`outside/o-20270112T101500-3f9c.toml`:** `kind` (`push`, `pull_request`, `deploy`, or `by_hand` for an answer with no action of the app), `unit`, `stage`, `by`, `machine` (the machine id of M3), `shown` (hash of what the card showed), `command` and `target` (without user names or tokens), `branch`, `commit`, `state` (`running`, `done`, `failed`, `stopped`, `unknown`), `exit`, `message` (first line of the error, redacted), `url` (of a pull request), `live = { yes, by, at }` (the answer of the person), `started_at`, `ended_at`.
- **`not-secrets.toml`:** `[[line]]` with `file`, `line_hash` (SHA-256 of the line), `reason`, `by`, `at`. It never holds the line.
- **`release.json`:** version, `checklist: [{ id, text, by: "app"|"agent"|"person", state: "open"|"done"|"not_needed", reason, who, at }]`, `notes_approved` (hash of `release-notes.md`), and `go_live: { how: "command"|"by_hand"|"push"|"none", note, by, at }`. The commit and the tag are not stored. They are read from git each time.
- **`increments.json`:** `{ version, increments: [{ number, cycle, features: [ids], changes: [ids] }] }`. It holds only increments that did not start. "Start" moves the row into `[unit]`, and Pass into Build moves increment 1 into `build-scope.json`. So a feature has 1 place.
- `Estimate` gets `applied: Vec<String>` (change ids). `FeatureEstimate` gets `dropped_by: Option<String>`. A dropped feature stays in the list, struck through, so tasks that name it stay valid. It is not in totals, in coverage or in `must_cover`.

### 7.4 1 source for each fact

| Fact | Source |
|---|---|
| State of a ticket | Rule over `kind`, `closed`, the unit whose `tickets` names it, and if that release is live |
| Where a feature or a change is built | `build-scope.json` (increment 1), else the `[unit]` that names it, else `increments.json`, else "Not planned yet". A new feature of a change is where the change is |
| If a change is in the feature list | `Estimate.applied` |
| Hours of a feature | The `estimate.json` of the unit that builds it, else the project's list (§8.3) |
| Dates of a cycle | Rule over `[retainer]` and the cycle number. Always counted from `first_day`, so a 31st does not drift |
| Version | `release.json` |
| Tag, release commit | Git, read each time (§8.1) |
| Price | The `price` of the change. Nowhere else |
| Extra days of a change | Rule over the rows of the change and the list before it |
| If a release is live | For "by_hand": `go_live`. For "command" and "push": the newest `live` answer in an `outside/` record with the release content. Else not live |
| What was sent | `outside/` records. "On the remote now" is read from the remote, and shows its time |

### 7.5 Ids and local state

- The app gives every id: the next free number over all files, also broken ones. New feature ids (`f<n>`) are free over the feature list and all changes. Ids in an agent's reply are replaced.
- In `<app data>/local.toml` (M3 §9.1), `approved_setup` (1 hash) becomes `approved_setups` (a list, at most 20), because 2 units can have different scripts on their branches. The old key reads as a list with 1 entry. An approval counts only for exactly that content. New there: `last_deploy` (the command and the script facts, for "changed since your last deploy"), `live_deploy` (record id, process group id, start time) and `remote_seen` (commit and time of the last look).

### 7.6 A broken file

A file that does not parse is never written over, and it never stops the rest.

| File | Effect | Way out |
|---|---|---|
| `release.json`, a review file | Its gate checks are red: "release.json cannot be read" | Show in Finder · "Start it again" (the old file is kept as `release.broken-1.json`) |
| `CR-NNN.toml`, `T-NNN.toml` | 1 row: "CR-002 cannot be read". A unit that names it cannot lock | Show in Finder |
| `project.toml` of a unit, or one whose `parent` is a unit | It shows with its folder name as "cannot be read", as a broken project does today. No work starts there. Its folder name stays taken | Show in Finder |
| `increments.json` | The page shows units that started, and "The plan cannot be read" | Show in Finder · "Plan again" (the old file is kept) |
| `outside/*.toml` | The line shows "cannot be read". The deploy it names does not count as live | Show in Finder |
| `not-secrets.toml` | No line counts as marked, so a hit blocks again | Show in Finder |

### 7.7 Old projects

- No new folder or key is needed to load. Missing means empty. A project that stands in Ship & Care from milestone 3 opens with the first step "Prepare the release".
- A retainer project whose Build has started keeps it as increment 1. Features outside its build scope show under "Not planned yet". Its locked Prototype Lock is not opened again. The plan is a step on the Increments page.
- Feedback items with the decision "Later" show on the Changes page from their file. They are not copied. An item leaves the list when a change names it as its source, or when the person drops it. "Drop" makes a declined change with that source, because the files of a locked stage do not change.

## 8. Rules (`sdp-core`)

New modules: `unit`, `release`, `change`, `care`, `increment`, `sync`, `outside`, `keys`. All are pure and have unit tests for each rule.

### 8.1 Release commit

- The **release commit** is the newest commit on the first-parent line of the local main branch (last 50) that has the same tree as the `locked_commit` of Build. So Land, a merge commit and a squash merge on the forge all work, and the content is exactly what was reviewed.
- None found, and `locked_commit` is not in main: "The build is not on the main branch yet." None found, but it is in main: "Main has the build together with other changes. Unlock Build, update from main, and lock again." The fact `landed` of M3 uses the same rule.
- **A tag is right when its commit has the tree of `locked_commit`.** The same rule holds for the commit of the folder at a deploy. So a pull request that merges after the tag makes a new commit, but no new version.

### 8.2 Version

With no tag of the form `v<a>.<b>.<c>` in the repo, the version is 1.0.0. Else it counts from the highest one, also when the client made it: a unit with features or changes adds 1 to the second number, and a unit with only tickets adds 1 to the third. The person can type another version of this form. A tag that exists with other content is refused: "v1.0.0 has other content. Use a new version, for example 1.0.1." The app never moves or deletes a tag.

### 8.3 Changes

- **The project's list** is the feature list with all approved changes laid over it, in the order of the decisions. Known ids and free numbers come from it.
- `change::check(cr, list) -> Vec<String>`, always against the project's list of now: the resulting list must pass `feature_lock_checks`. A dropped feature must not be needed by another one that stays. `change::apply(cr, estimate) -> Estimate` is idempotent. When `applied` names the change, it returns the list unchanged.
- `change::effect(cr, …)` gives the added days, the hours, the stages that go out of date, and the count of Passed tasks of each feature that changes.
- **A change to finished work always makes a task.** A Passed task is frozen (M3 call 29), and an old Passed task satisfies `must_cover`. So each changed or dropped feature that has a Passed task in this stage, or was built by an earlier unit, gives 1 id of the form `CR-002:f1`. It goes into `PlanScope.fixes` and into the scope of the final review. A drop asks for the removal.

### 8.4 Increment split

Input: features of the feature list that are not dropped, `hours_per_cycle`. In dependency order, then in `order`, each feature goes into the current increment while the hours fit. Else a new one starts. A feature larger than a cycle gets its own increment and the note "Larger than 1 cycle". No agent run. `increment::check` tests each move of the person: each feature and each change is in at most 1 increment, no feature is before one that it needs, and no change is before a feature that it changes.

### 8.5 Sync

- `sync::changes(stage)` compares the inputs that the stage uses now (`inputs/from-…`) with the files of the earlier stage. Inputs in `inputs/next/` do not count as used, so "Not now" or a crash loses nothing. For a feature list it compares row by row and gives ids. Hours, order and days alone do not count as a change for Prototype, Prototype Lock and Build. The date in the frozen spec does not count. For Build, a prototype commit that is not in the build branch is a change too.
- A stage of a shipped unit is never out of date. `sync::order(unit)` gives the stages that are Stale, in order. Only the first one whose earlier stage is Locked can update.

### 8.6 Client text

`release::notes`, `release::handover`, `change::client_text`, `care::reply_text` and `release::pull_request_text` build text from named fields through `md()` (M3 `reports.rs`), as `frozen_spec` does. No function takes a whole record, so hours, scores and costs have no way in. A named field can still hold free text, so the key scan reads each result before a copy, a save or a send. The price of a change is client data and shows only in the text of that change. The pull request text has: the version or unit name, the features or tickets, the check results, and the trace table.

### 8.7 Which reviews

`release::reviews(unit, files, touches)`: a release has both reviews. A fix has only ReleaseReview when all of these are true. Else SecurityReview starts too.
- There is an earlier release tag, and the difference between it and the release content has fewer than 10 files. This counts work of other units that the fix ships too.
- No changed path is a package or lock file, a migration or a schema, or has a word for sign-in, payment or permission (a fixed list in the module).
- ReleaseReview answers `touches: []`. It must name each of the 5 areas that the change touches: sign-in, payments, permissions, dependencies, stored data. A missing answer counts as all 5.
- Then the row says "Security review: not needed (4 files, none of the 5 areas)" with "Run it".

### 8.8 Possible keys

`keys::find(text) -> Vec<{ line, rule }>` never returns the value. The rules are a fixed list: private key blocks, known token forms (cloud, forge, payment and mail services), an address with a password in it, and a quoted value of 16 or more characters after a name like `password`, `secret`, `token` or `api_key`. A scan can miss a key, so no text says that there are none. The card says "No known key form in 812 added lines. 3 files were not read (binary or above 5 MB)."

## 9. Engine

### 9.1 Runs

| Purpose | Agent (default) | Level · effort | Policy · folder | Input in the message | Output |
|---|---|---|---|---|---|
| `ReleasePrep` | Ship lead | Balanced (a mid model) · medium | `ReadCode` · ship worktree | Features and tickets of the unit with their client-safe fields, task titles, the version, the notes before | `{ checklist: [text], notes: { new, changed, fixed, known }, handover: { run, services, env_names } }` |
| `ReleaseReview` | `testing-reality-checker` | Deep (a strong model) · high | `Check` · ship worktree | Scope, checks to run, the diff list since the last release tag | The review shape of M3 with `features`, and `touches` (§8.7) |
| `SecurityReview` | `security-senior-secops` | Deep · high | `ReadCode` · ship worktree | Stack, package files, the diff list since the last release tag | The review shape of M3 |
| `ChangeEstimate { change }` | Feature Lock lead | Deep · high | `ReadOnly` · `changes/` | The wish (marked as untrusted), the feature list, the frozen spec | `{ title, rows: [feature row], dropped: [id], questions: [text], notes }` |
| `CareSort { ticket }` | Ship lead | Balanced · medium | `ReadOnly` · `care/` | The ticket (untrusted), features with scope in and out, the last release notes | `{ kind, severity, title, feature, reply }` |

- `Level` is the existing one. The effort is the default of `Tuning.effort` for the purpose, and the person's tuning wins. No run here needs the strongest model or a higher effort. ReleaseReview, SecurityReview and ChangeEstimate are gate runs (`is_gate_run`). Their level does not go down near the limit.
- A reply that does not parse gets 1 retry. Then the card shows "The draft could not be made" with Retry and "Fill it in yourself".
- The last release tag is the highest version tag in the history of the commit. With none, both reviews get the list of all files and the text "This is the first release: review the whole code", with no diff.
- The release runs belong to the `locked_commit` of Build. When it changes, the reviews are "for an older commit" and run again. The checklist, the notes and the handover details of the person stay. A new ReleasePrep only fills empty fields and adds items.
- `ChangeEstimate` runs in the Feature Lock stage of the main unit, and `CareSort` in its Ship & Care stage. They may start while that stage is Locked, because they write only to `changes/` and `care/`. So `release_held` and `drop_waiting`, which drop the waiting runs of a Locked stage, must let these 2 purposes through. The Main chat of that stage shows their run cards.
- A SecurityReview runs no commands. Its pass rule is `review_passes` without the part about checks: verdict pass and no blocker. Split that function, do not copy it. `env_names` holds names of variables. The prompt says: "Never write a value." The engine drops an entry that is not `[A-Z][A-Z0-9_]*`.

### 9.2 Tool policy

- No new policy. The 5 purposes use the policies of M2 and M3 with their arguments, sandbox, environment and proof. So the raw text of a ticket or a change goes only to runs that cannot write, run a command or use the web (`ReadOnly`, `ReadCode`). The coder gets the task text of the planner.
- `git push`, `gh` and the deploy command are never in an allow list. `Setup.checks` and `install` refuse a command that equals `[release].deploy`: "This command has an effect outside this Mac. Put it in the release."

### 9.3 Outside actions (`engine/outside.rs`)

- This file is the only place that starts a push, a `gh` command or a deploy.
- `prepare(kind, unit, stage) -> Outgoing` reads and shows. `send(outgoing_id, shown) -> ()` acts. `shown` is the hash over the command, target, branch, commits, tag, title, text and the place of the remote branch. For a deploy it covers the command, target, HEAD, `check_facts` of the folder, and the names of files that git does not track or ignores. `send` prepares again and refuses when the hash differs. An `Outgoing` lives in memory, works 1 time, and ends after 10 minutes or when the card closes.
- Only a click handler of the action card calls `send`. Typed commands (`/push`, `/pr`, `/deploy`) open the card, as `/land` does.
- 1 outside action at a time for each project with its units, outside the run pool. Land, "Get main" and "Make tag" are refused while a deploy runs, because they change what it reads. The engine does not hold its `io` lock while it waits for a network or a process.
- **Order of writes:** save the record with `running` and commit the studio repo, then start the process, then save the result. So a crash leaves a trace, and never the reverse.

**Push.** `git -c push.pushOption= -c push.gpgSign=false push --porcelain [--atomic] --no-follow-tags --no-verify <remote> <commit>:refs/heads/<branch> [<tag object>:refs/tags/v…]`, as an argument list.
- **What may go out:** the commit is the release commit for the main branch, and only when Ship & Care is Locked and its gate is green now. For a `build/` or `prototype/` branch it is the `locked_commit` of Build or Prototype Lock (§6.2). `prepare` and `send` both test this.
- Commit and tag object are full hashes, not names. No `+`, no `--force`, no `--force-with-lease`, no `--mirror`, no `--delete`. So git refuses a push that is not a forward move. The app refuses it before, when the remote branch is at a commit that this repo does not have or that is not an ancestor.
- `--atomic` is used only with a tag. When the server does not support it, nothing is sent, and the card offers the branch first and then the tag, with 1 click each.
- It uses the person's own git config, because the sign-in lives there. This is the 1 exception to the hardened git of M3. The rest of the hardening stays: fixed `--git-dir`, `core.hooksPath=/dev/null`, `core.fsmonitor=false`, `push.recurseSubmodules=no`, `GIT_TERMINAL_PROMPT=0`, `GIT_ALLOW_PROTOCOL=https:ssh:file`. Hooks are off because a hook folder can point into the project, where an agent wrote the files.
- `git ls-remote` reads the fetch address. So `git remote get-url --all` and `git remote get-url --push --all` must give the same single address, and it must pass `check_remote_url`. Else the card refuses with the reason. The label shows host and path, never the user part, because it can be a token.
- Before the card shows, the engine scans each commit to send: the added lines (§8.8), and the file names of the commit guard of M3 (`.env`, key files). "Show diff" hides the text of a hit. A file with such a name has no line to mark: "`.env` is in commit 0b77e1a. The app does not send it. Take it out of the history in a terminal."
- Time limit 10 minutes for a push, 60 seconds for a look. After a time limit or a stop, the engine does not know the result. The state is `unknown`, and "Look at the remote" reads the truth with `ls-remote`.

**Pull request.** Head branch: `build/<unit id>` (§6.2), checked with `validate_branch`. `gh pr create --repo <host>/<owner>/<name> --base <main> --head <branch> --title <t> --body-file <file> [--draft]`, in an empty temp folder, with `GH_PROMPT_DISABLED=1`. "Look again" is `gh pr view <url> --json state,mergedAt,headRefOid`. With no saved address, it is `gh pr list --repo … --head <branch> --state all --json number,url,state,headRefOid`, and the entry with the sent commit counts. `gh auth status --active --hostname <host>` is read by its exit code only, and its output is dropped. The key scan reads title and text.

**Get main from the remote.** `git fetch --no-tags --no-recurse-submodules --no-auto-gc --no-write-fetch-head --refmap= <remote> +refs/heads/<main>:refs/sdp/remote/<main>` (the `+` moves only this private ref on this Mac; the git setup is that of a push). Then `pull_main(commit)`, a new function: Land moves only to `locked_commit`, and this one moves to the fetched commit. It shares with Land the fast-forward and the refusals about the folder, not the rule about the commit.

**Deploy.** It starts `$SHELL -l -i +m -c <command>` in the person's code folder, with no input. `-i` reads `.zshrc` too, so the tools and the link files of the host are found, as when the person types it. `+m` keeps all processes in 1 group, so Stop ends them. A shell other than zsh or bash is replaced by `/bin/zsh`. The app runs no agent this way (app shell §9.21). `validate_command` (M3) allows 1 command with no chaining. The environment is that of the person without the login variables of the CLI.
- `release::check_deploy` refuses a word of the form `NAME=value` and a hit of the key scan, because `project.toml` is shared.
- Refused, with the reason, when: the row "Checks and reviews", the checklist, the notes or the tag is not ready; the commit of the folder does not have the release content; a tracked file has changes; another deploy of this project runs.
- After the start, the engine saves `live_deploy` in `local.toml`. While that group lives with the same start time, no new deploy starts, also after a restart.
- The output goes to `runs/<id>/deploy.log`, which git ignores, and to the card. It goes to no agent, event or notification. Exit code 0 is "finished", never "live". The person says "live". Time limit 30 minutes.

**Tag.** `git tag -a v1.0.0 -m "<project name> 1.0.0" <commit>` with the hardened git, `tag.gpgsign=false`, and the person's name and email through `-c`. **The .zip file** is `git archive --format=zip` of the tag, never a copy of the folder, so a file that git does not track cannot get in. The key scan reads all its text files and all files of the pack before the copy.

### 9.4 Ship worktree and machine

- `<app data>/worktrees/<unit>/_ship` is a detached worktree at the `locked_commit` of Build. Reviews run there, with the guards and the clean-up of a `Check` run in M3. It is removed at Lock. The Lock of Ship & Care stores the release commit as its `locked_commit`.
- `StageAction::Reopen`: the machine of today allows it after Feature Lock only for the 3 build stages. Ship & Care joins them. It is refused for every other stage of a unit whose Ship & Care is Locked: "This release is locked. New work goes into Care or Changes." In an increment, the Lock stage can be unlocked with a reason.
- `StageAction::Amend { by, at, input_hashes }` is new: Locked → Locked with `version + 1`. Only an approved change may use it, on Feature Lock.

### 9.5 Sync in the engine

- `engine/sync.rs`: `update(unit, stage)` writes the new inputs to `inputs/next/` and starts the planner. `use_plan(unit, stage)` does the rest. A stage with no plan of its own does both in 1 click. Each stage reuses what it already has for a second Pass:

| Stage | What runs | What stays |
|---|---|---|
| Feature Lock (only before its lock) | FeatureList revision (M2 §8.11) | Ids, edits, all versions |
| Prototype | TaskPlan revision, as a proposal | Passed tasks, branch, setup approval |
| Prototype Lock | Nothing until a new fix is decided. Quality review and frozen spec are made again | Feedback and decisions |
| Build | TaskPlan, as a proposal. It gets the new inputs and the diff of the prototype. New features of a change join `build-scope.json`. After "Use this plan", the new `locked_commit` of the prototype merges into the build branch through the merge queue (M3 "Update from main"), before any new task starts. A conflict makes a fix task | Passed tasks. The branch is never cut again |
| Ship & Care | The reviews. ReleasePrep fills gaps | Checklist, notes, records of what was sent |

- `tasks.proposed.json` holds the plan, the version that it is based on, and the hashes of the inputs in `inputs/next/`. "Use this plan" runs `work::revise` again. It is refused when the base version or the earlier stage moved: "Plan again". When the plan in use is the proposal itself (a crash), only the steps after it are left.
- **Order of "Use this plan":** the new plan version, then the swap of the inputs, then the state Active. In Build, the gate has 1 more check, "The locked prototype is in the build". Its step merges again after a crash.
- **No loss:** before a changed or removed task loses its worktree, the engine commits its open files and renames the branch to `sdp/<unit>/kept/<task>-v<plan version>`. When a commit guard refuses, the folder stays too. `git worktree move` puts it at `<app data>/worktrees/<unit>/kept-<task>-v<n>`, because a restarted task needs the old path, and the card shows the new one. When git refuses the move (a changed `.git` file), the engine renames the folder and runs `git worktree prune`. The app never deletes these branches and folders. "Mark as up to date" needs `sync::changes` to be empty. It starts the stage with no run and computes the gate again.

### 9.6 Locks, restart and cancel

Approving a change for Now writes in this order: the change as `approved`, the stale marks, the feature list with `applied`, the Amend, then 1 commit. Each step can run again: the Amend is skipped when the Locked state already has the hash of the new feature list. Starting a unit writes its `project.toml` last, after its first stage. A folder with no `project.toml` is not a project, and the next start uses it again.

| The app closes in the middle of | After the restart |
|---|---|
| ReleasePrep, a review, ChangeEstimate, CareSort | "Interrupted" with Retry (M2 rule). It does not start by itself |
| A push | The record is `unknown`: "The app closed while it sent. Look at the remote." The click reads the truth |
| Opening a pull request | The same, but the click asks `gh pr list`, finds the request and saves its address. None found: "It was not opened" |
| A deploy that still runs | "Still running since 10:42" with Stop. No new deploy starts. Its output is not on the card any more |
| A deploy that ended, or whose process is not known | The record is `unknown`: "The app closed while the deploy ran. Open the target, then say what happened." Buttons: "It is live", "It is not live" |
| Making a tag | Git has it or not. The row reads git |
| Approving a change | The step "Finish applying CR-002". It is idempotent |
| Sync before "Use this plan" | The old inputs and the old plan are in use. The stage is still out of date. The proposal is there, or "Update this stage" works again |
| Sync during "Use this plan" | The stage is still out of date. "Use this plan" does the steps that are left. Kept branches do no harm |

- Only the machine that is in a record changes `running` to `unknown`. On another Mac the line says "Runs on <machine name>".
- **Quit** with an outside action live asks: "A deploy is running. Quit and stop it?" with "Quit and stop" and "Keep the app open". **Cancel** of an agent run is the existing one. Cancel of an outside action before `send` drops the card. After `send`, it ends the process group and sets `stopped` for a deploy, `unknown` for a push.
- A unit that did not start any task can be removed: "Take back this increment" returns its features and changes to the plan, and its tickets to "Decide". Its folder stays with `taken_back = true` in `[unit]` and does not show, so its costs still count. After the first task, it can only be finished or emptied by change requests.

## 10. Gate of Ship & Care

`flow::gate(Ship)` reads `ShipFacts`, which the engine fills from the files and from git of now. Missing first, as today.

| Check | Needs text (example) |
|---|---|
| Build is on the main branch | the build on the main branch |
| Checks green for the locked commit | `npm test` failed |
| Release review passed | review is for an older commit |
| Security review passed, or not needed (§8.7) | the review did not pass: Blocker: … |
| Checklist complete | 3 open checklist items |
| Release notes approved | your approval of the release notes |
| Tag made | the tag v1.0.0 |
| Release is live, goes live with the push, or needs no deploy | the release live, or the reason for no deploy |
| Handover pack written | the handover pack |

- The check results come from the `Check` run of ReleaseReview, by the rule of M3. An agent's word is not enough.
- The app writes the handover pack by rule when all other checks are green, and again when a source changes. Files: `README.md` (version, tag and its date, what it is, how to run it, services, names of variables, how to go back, care terms), `features.md`, `release-notes.md`, `test-report.md`, `change-list.md` (approved changes, with no price). A check compares the files with what the rule writes now.
- Push and pull request are not in the gate, because a client can have no remote, and because main goes out only after the lock. Lock computes the gate again and refuses when it is not green (M3).
- Prototype Lock of a retainer project gets 1 more check: "Increments planned". It does not apply to a stage that was locked before milestone 4.
- The lock of an increment uses `feature_lock_checks` with the known ids of §7.1. Its Pass (not its Lock) also needs the Build of increment 1 and every feature that it depends on to be on the main branch.

**Next steps for Ship & Care**, in order: land the build, or get main after the pull request · fill in the release details · wait for the reviews · fix review findings · finish the checklist (count) · approve the notes · make the tag · go live · say if the release is live · lock. After Lock: push main, when the push deploys it · say if the release is live · sort or decide tickets · tell the client about released tickets · start the next increment.

## 11. Errors and edge cases

| Case | What the app does |
|---|---|
| The content of the release changes after the tag | The tag row is red: "Use a new version". The old tag stays |
| A deploy failed | The row shows "Failed: exit code 1" with "Show output" and "Deploy…". The gate stays red |
| "No, there is a problem" after a deploy or a push | Not live. Steps: deploy again, "Fix in Build", or do it by hand. After the lock, the way is to unlock Ship & Care with a reason, or a fix |
| The folder is ahead of the release (another unit landed) | "Your code folder is at 9f2c1aa, after this release. Deploying would send more than was reviewed." Ways on: deploy it yourself and record it, or ship the newer unit |
| Land while another unit waits for its release | The Land card warns: "Increment 1 is not live yet. After this Land, the app cannot deploy it alone." |
| Protected main branch on the forge | The push after the lock fails. The text of git shows (redacted) with "Open a pull request instead". It sends `build/<unit id>`. After the merge and "Get main", the tag is still right (§8.1), and "Push…" sends only the tag |
| The pull request was closed and not merged | "Closed without a merge" with "Open again on GitHub" and "Land on this Mac instead" |
| 2 pushes at once, or a push by a teammate between card and click | The hash check stops it, or git refuses. Nothing is overwritten |
| A change is approved for Now while tasks run | The stages go out of date, no new task starts, and live runs end (M3 call 17). Their work stays in their worktrees |
| A change drops a feature of an increment that did not start | It goes out of `increments.json`. An increment with no feature and no change is removed from the plan |
| A ticket is in a fix, and the person changes its kind | Refused: "This ticket is in Fix 1. Take it out first." It can be taken out while the fix has no task |
| The planner finds that a bug is really new scope | The coder or planner says `blocked`. The task needs the person, with "Make a change request" |
| Another Mac pulls the studio repo | Tags, code folder and approvals are of that Mac. The stage says "This release runs on <machine name>" (M3 rule), read only |

## 12. Home, sidebar, office view, notifications

- **Sidebar.** Under the project: its stages, then each unit that is not shipped as 1 row that opens ("Increment 2 · Build"), then `Increments`, `Changes 1`, `Care 3`. A row shows only when it can have content (§6). The number is the count of things that wait for the person.
- **Home, Needs you.** New rows from the next steps of each unit, and: "Acme CRM · Care: 2 tickets to decide", "Acme CRM · Changes: CR-002 waits for your decision", "Acme CRM: 2 stages are out of date". New `StepAction` values: `PrepareRelease`, `FinishChecklist`, `ApproveNotes`, `MakeTag`, `GoLive`, `PushRelease`, `ConfirmLive`, `OpenOutside(id)`, `SyncStages`, `PlanIncrements`, `StartIncrement(n)`, `OpenChange(id)`, `OpenCare`. Each has an id in `home.rs` and `waits_on_person() = true`.
- **Home, Projects.** A unit that is not shipped is its own line and its own Board card. A project whose units are all shipped stands in Ship & Care with "Released 1.0.1 · 3 tickets".
- **Recent.** New event kinds with their lines: `ReleaseTagged` "Tagged 1.0.0", `ReleaseLive` "Release 1.0.0 is live", `OutsideEnded` "Pushed to github.com" / "Deploy failed", `TicketAdded`, `TicketClosed`, `UnitStarted` "Started Increment 2", `StageSynced`. `ChangeRequest` (it exists) gets the data `{ id, state }`. An event never holds client text, a price or an address with a user name.
- **Office view.** Release and care runs are normal runs, so their people work in the Ship & Care room. The map shows 1 unit at a time. The project menu lists units. A room that is not in the unit is dim with "Not in this increment". The front spot gets the fixed labels "Go live", "Tickets", "Out of date". A push or deploy is not an agent, so no person moves for it. The name plate of the room says "Deploying" while it is true.
- **Notifications.** No new kind. A finished push or deploy is "Runs are done" or "A run failed" with the texts "Acme CRM · Ship & Care — deploy finished, look at it" and "— deploy failed". New tickets and changes are "Work waits on you".
- **XP.** Gate and lock XP work for units, and count for the parent. "Ship It" is earned by the first lock of Ship & Care in any unit. No new badge and no XP for tickets.

## 13. Calls made by the governor (owner to check)

1. **A deploy runs in the person's own code folder, with the person's rights, outside the sandbox.** Reason: host tools keep their link and variable files there, and need the person's sign-in. A clean copy would lack them and could ship a broken build without an error. If wrong: code that an agent wrote runs with full access to the Mac. The card says it, and the reviews must pass first. The safe way is "My push deploys it": the host builds, not this Mac. **Read this one first.**
2. **A push uses the person's own git config, with hooks off, and main goes out only after the release is locked.** Reason: the sign-in is in that config, and a push of main can deploy. If wrong: a setting in that config acts in the push, or a client waits for the lock. Another branch can go out before.
3. **"Live" is said by the person, not by an exit code.** If wrong: 1 more click for each release.
4. **An increment or a fix is a project folder of its own (`projects/acme-crm-i02/`) that names its parent, and increment 1 is the project itself.** Reason: paths, chats, runs, costs, recovery, branches and commits work as they are, and old projects need no migration. If wrong: a place that lists projects and forgets the parent shows a unit as a project of its own. That is ugly, but nothing is lost.
5. **A bug fix has no Lock stage.** Reason: a fix is no new scope, so there is nothing to price. If wrong: a large "bug" gets built with no estimate. "Make a change request" is beside it.
6. **A change goes in at once only before Ship & Care is locked, and "later" is the default after Build has started.** If wrong: a person must select "Now" more often.
7. **The split into increments is a rule, not an agent run** (M1 §9.5 named an agent). Reason: hours, order and dependencies are data. If wrong: the person moves some features by hand.
8. **Sync has no "delta" run of its own** (M1 §9.4 had one). A rule shows the difference, and the planner's revision is the delta. If wrong: 1 more purpose is easy to add.
9. **A fix starts from the main branch, not from the last tag.** The start card warns when main has work that is not released. If wrong: an urgent fix must wait, or it ships together with an increment. A fix from a tag is a later task.
10. **Every changed plan of a Sync is a proposal until a click.** This differs from the second Pass of M3, which starts by itself. If wrong: 1 more click.
11. **Build cannot be unlocked after its release is locked.** This limits M3 call 31. If wrong: unlock Ship & Care first, with a reason.
12. **The release commit is found by content (same tree).** Reason: squash and merge commits on a forge make new hashes. If wrong: a merge that mixed in other work stops the release, and Build must be updated.
13. **A person types the deploy command, the target and each price.** No agent and no rule fills them in. If wrong: a little typing.
14. **A release has 2 reviews, both with a strong model. A small fix has 1 (§8.7).** If wrong: a security problem in a small fix gets only the release review. A rule on files and the reviewer's own answer must both say "small".
15. **A possible key blocks every send.** The person fixes it or marks the exact line with a reason. If wrong: false alarms cost some clicks.

## 14. Questions for the owner

1. **May the app start your deploy command on your Mac with your rights (call 1)?** **Answered on 25 December: "Yes, each time".** The conditions: the card shows the exact command, the target and a warning first (the command runs with your full rights and can run code that an agent wrote). Each deploy needs its own click. No saved approval, no automatic repeat, no start by an agent, and no second start after a crash. Deploy by hand stays as the second way.
2. **Do all your clients use GitHub?** M1 asked this and it is still open. Recommendation: GitHub only for pull requests now. A push works everywhere.
3. **For a fixed project, are bug fixes after the release free, and for how long?** Recommendation: the app does not decide it. You type the care terms 1 time, and they are printed in each handover pack.
4. **What is a billing cycle for a retainer?** Recommendation: 1 calendar month from the first day that you set for each project.

## 15. Tests

- **`sdp-core`:** each rule of §8, each gate check red and green, `ShipFacts::default()` passes nothing, each `StepAction` has a Home id, load of old files, each broken file of §7.6, cycle dates from 31 January, idempotent `apply`, split with a feature larger than a cycle. **Units:** each case of the table in §7.1; settings come from the parent; f4 needs f1 of another unit; a fix with no estimate passes its Build gate; costs of a unit are in the sums.
- **Reviews and keys:** 9 and 10 files, each of the 5 areas, a missing `touches`, no earlier tag. Each key rule, a line that changed after its mark, and that no value is in a result, error, event or file.
- **Client text:** 1 test for each function of §8.6 with planted hours, scores, costs, chats and model names in every field that the client must not see (the pattern of `reports.rs`), and a planted key in a free text field that blocks.
- **`sdp-agents`, outside actions**, with a bare repo and a fake `gh`: nothing is sent when the card opens; main is refused before the lock from each place; a typed branch name keeps its `build/` or `prototype/`; a moved remote, a moved branch or an edited command between card and click sends nothing; a second `send` with the same card is refused; a remote that is ahead is never overwritten; the argument list of a push has no `+`, `--force`, `--mirror` or `--delete`; a hook in the project does not run; a token in the remote address is in no text, event or file; `.env` in a commit blocks; a key in an older commit blocks; 2 different addresses, no remote, no `gh`, not signed in, another forge; a time limit gives `unknown`, and "Look at the remote" solves it. Outside `engine/outside.rs`, no product code holds the words of a push, a `gh` call or a deploy start. The studio push of `remote.rs` is the 1 named exception.
- **Policies:** for all 5 purposes, the full argument list, as M3 R6. No list allows `git`, `gh` or the deploy command. **Deploy** with harmless scripts: refused with other content, with changed tracked files and with `NAME=value`; a new ignored file between card and click refuses; exit 1; stop ends the group; a restart while it lives blocks a second one; the output is in no event; the .zip has no file that git does not track.
- **Flows:** release → finding → Fix in Build → lock → release; "My push deploys it" → lock → push → live; tag, then a merged pull request, and the tag stays right; merge commit and squash merge give the right release commit; change Now → Sync of 3 stages with Passed tasks kept, with "Not now" and a crash at each write; a changed feature with a Passed task gets a new task; a repeated Amend adds 1 version; a task folder with edits of a person is in the kept branch, and the restarted task has its path; increment 3 in Lock while 2 is in Build; `max_parallel` holds over 2 units; bug → fix → released → closed; each row of the restart table.
- **`sdp-app` (GPUI):** every new card and page closes with a click and goes back to the place before; the send button is off while the card loads; Approve and Lock states; an action card opened twice sends 1 time. The opt-in live test makes 1 ReleasePrep run. No live test pushes or deploys.

## 16. Phases

| Phase (each lands alone on `main`) | Content | Useful alone because |
|---|---|---|
| **A: Release** | `release`, `ShipFacts`, gate, steps, 3 runs, ship worktree, checklist, notes, tag, `keys`, "I deployed it myself", handover pack, Lock, reopen rule, "Fix in Build" | A project can finish. Push and deploy are by hand |
| **B: Outside actions** | `outside`, action card, push, pull request, get main, deploy, "My push deploys it", quit question | Sending is 1 click for each action |
| **C: Changes and Sync** | `change`, `sync`, Changes page, ChangeEstimate, Amend, proposals, kept branches. "Later" changes are stored and wait | Scope can change after a lock |
| **D: Units and increments** | `unit`, `units_of`, plan, split, cycles, Increments page, unit rows on Home, sidebar and office | A retainer goes on. Later changes become work |
| **E: Care** | Tickets, CareSort, replies, fixes, the rule for 1 review | Work after the release |

Before phase B, 1 spike of about 1 hour, with a private test repo of the person and only if the person agrees: `gh pr create` in an empty folder, `gh pr list` and `gh pr view`, the exit codes of `gh auth status --active` (also in an older `gh`), and the error of a server with no `--atomic`. Without it, the builder uses the documents of both tools and marks the code. Milestone 3 must be on `main` first. Phases A to C use the main unit only.

## 17. Left to the builder

The prompt texts, within §9.1. How the cards are made from gpui-kit parts, and the shortcuts. The layout of the handover files, and the words of errors that are not in this document, in the same simple English.

## 18. Later (not built here)

GitHub issues as tickets (STATUS row M22), a fix from a tag, an automatic rollback, a release page on the forge, other forges, a report for each billing cycle, invoices, several code folders in 1 project, screenshots of the running app in the release review, and other agent CLIs (milestone 5).
