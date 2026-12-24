# AI-SDP: User guide

This guide tells you how to use the app today.

## What the app does

AI-SDP takes a software project through 6 stages: Discuss, Feature Lock, Prototype, Prototype Lock, Build, and Ship & Care.
In Discuss, AI agents read your plan, ask questions, do research, and score the plan.
Only a person can lock a stage.
The app saves plans and chats on your Mac, in git.
The agents run with your own login of the CLI (the command line tool that runs the agents).

Today, only Discuss and Feature Lock are complete.

## First start

The first start shows the page "Welcome to AI-SDP".

1. Click "Choose folder…". This is the "Folder for your projects".
2. Read the setup checks.
3. Correct each problem. Then click "Check again".
4. Click "Allow notifications" if you want them.
5. Click "Start".

| Check | What you need | If it fails |
|---|---|---|
| git | git is on the Mac | Install git |
| Git name and email | git knows your name and email | Run the command that the app shows |
| CLI | The CLI is on the Mac | Install it, or choose the program |
| Sign-in | The CLI is signed in | Run the sign-in command that the app shows |
| Studio folder | The folder is there, and the app can write to it | Choose another folder |
| Git remote | A remote is not necessary | You can add 1 later in Settings |
| Agents | The app can read the agent files | Click "Use the bundled agents" or "Show in Finder" |

To see the checks again, open Settings, then "About". Click "Check setup".

## The studio folder and the team

The studio folder holds all your projects. It is a git folder.

- To change it, open Settings, then "Studio". Click "Change…". You cannot change it while an agent works or waits.
- macOS can ask if AI-SDP can use Desktop, Documents or Downloads. Click "Allow".

A team shares the studio folder through a git remote (a copy of the folder on a server).

1. Open Settings, then "Studio".
2. At "Team remote", type the address. Click "Save".
3. Click "Test".
4. To send your work, click "Push to team". The button is also in the File menu and in the "Files" panel.

The app sends your work only when you click.
The app has no button to get the work of your team. A programmer must run `git pull --rebase` in the studio folder.

## Make a project

1. Click "+" next to "Projects". You can also press ⌘N.
2. Type the "Name". The name needs 1 letter or digit.
3. Type the "Client".
4. At "Billing", click "One-time payment" or "Monthly".
5. Set "Score needed to pass (1–100)". The usual value is 80.
6. At "Stack brief", you can name the tools for the project. You can leave it empty.
7. Click "Create".

The sidebar shows the project and its stages.

## Discuss: make the plan clear

### Give your plan and files

Type or paste your plan in the message box. Press ⌘↩ or click "Send".

- To add files, click "Attach files…", or drag the files to the message box.
- You can paste a picture: PNG, JPEG, GIF or WebP.
- The app makes a text copy of a .docx file.
- In a chat with shared memory, the app saves a message of more than 2000 characters as a file.

| Type this | Result |
|---|---|
| `@` at the start | Pick 1 agent for the message |
| `/score` | Score the plan again |
| `/research` | Run failed research again. Add a feature name for 1 feature |
| `/answers` | Go to the open questions |
| `/summary` | Show where the project stands |
| `/model fast` | Set the model for the next message: auto, fast, balanced or deep |
| `/features` | In Feature Lock: make the feature list again. You can add a note |
| `/new` | Start a new chat |
| `/lock` | Lock this stage |
| `/pass` | Pass to the next stage |
| `/help` | Show the commands |

The button under the message box also sets the model: "Auto", "Fast", "Balanced" or "Deep".

### The score

A critic (an agent that checks the plan) gives the plan a score from 0 to 100.
The ring at the top shows the score.
Click "Show 8 criteria" in the chat to see each part of the score: Goal and success measure; Users; Scope and out-of-scope; Feature list complete; Acceptance criteria; Constraints (time, budget, tech); Risks and unknowns; Integrations and data.

When the score reaches the needed score, research starts for each feature.

### Question cards

The critic asks questions. Each question is 1 card.
"about +5" shows how many points the answer can add.

1. Click an answer. Or click "Other…" and type your answer.
2. To leave a question open, click "Skip". "Undo" takes this back.
3. Click "Send answers and re-score".

### Web answers to check

The app can search the web for an answer. The card then says "From web, check".

1. Read the answer. Click the link after "Source:" to check it.
2. If it is correct, click "Use this answer".
3. If it is not correct, give your own answer.
4. Click "Send answers and re-score".

Do not use a web answer that you did not check.

### Lock

The line at the top shows what is still missing. To lock Discuss, you need all 3:

- The score reaches the needed score.
- The last score run did not fail.
- Each feature has its research.

Wait until no agent works in this stage. Click "Lock", then click "Lock" again.
A locked stage does not change. You cannot send messages in it.

### Pass

Click "Next stage ▸", then click "Pass". The results go to the next stage.

### Unlock

1. Click "Unlock".
2. Type the reason. For example: the client added a feature.
3. Click "Unlock" again.

After that, you must do the later stages again. The app shows them as out of date.

## Feature Lock: the feature table

The app starts the feature list by itself after "Pass".
The table is in the chat "Main".

| Column | Meaning |
|---|---|
| Feature | The name of the feature |
| Size | S, M, L or XL |
| Effort | Work time in hours, for example 24 h |
| Order | The order to build in |
| Depends on | Features that must come first, for example f1, f2 |
| Risk | Low, Medium or High |
| Built in | Prototype or Build |
| Days | 1 day (3) or a range of days (3-5) |

Click ▸ next to a feature to see "Summary", "In scope", "Out of scope", "Approach", "Risk note" and "Remove feature".

- Click a cell to change it.
- "Add feature" adds a row.
- "Save" makes a new version. "Discard changes" removes what you did not save.
- To go back, open the version button. Click "Restore version 2" (or another number). Save or discard your changes first.

To lock Feature Lock, the list must have at least 1 feature.
Each feature needs a size, effort, approach, order, risk and days.
Each "Depends on" must name a feature in the list. Features cannot depend on each other in a circle.

## Chats and message actions

Each stage has the chat "Main". The score runs in "Main".

To make a new chat, click "+ New chat". Then pick 1 type:

- "Shared memory": the agents remember the other shared chats of this stage.
- "Separate memory": the agents start fresh.
- "From 2 chats…": pick 2 chats. Click "Start". The app writes a summary of both for the new chat.

Point at a message to see its actions:

| Action | Result |
|---|---|
| Copy | Copies the text |
| Retry | Runs the message or the answer again |
| Edit | Changes your message. "Send" then makes a new chat. The old chat stays |
| Fork | Makes a new chat that starts at this message |

While an agent works, its card has "Cancel". A failed run has "Retry". A run is 1 job of 1 agent.

### Files and runs

Click "Files" or press ⌘I. The panel shows "Inputs", "Artifacts" (the results) and "Runs".
Click a file to read it. Then you can click "Ask in chat", "Copy", "Open in Finder" or "Close".

Type `/summary` to open the "Summary". It shows the stages, the runs, what waits for you, and the next steps.

## The office view and "You"

Click "Office" or press ⌘2. You see 6 rooms, 1 for each stage. The small people are the agents.

- Drag to move the map. Use "+", "-" and "Fit" to change the size.
- Click a person to open the chat. "Back" returns you to the office.
- Click "List" or press L to see the people as a list.
- "You" is your own person. Move it with the arrow keys or W, A, S, D. You can also double-click the floor.
- When "You" is next to a person, the app shows a card about that person.

Keys on the map: Tab and Shift+Tab go to a person. Enter opens the chat. 0 fits the map. = makes it larger. - makes it smaller.

## Home

Click "Home" or press ⌘1.

- "Needs you": work that waits for you. Click a row to go there.
- "Working now": agents at work. "Stop" ends a run.
- "Projects": each project and its current stage.
- "Recent": what happened.

## Back

The "Back" button returns you to the place before. You can also press ⌥⌘ and the left arrow key.
Text that you did not send stays.

## Notifications

A notification tells you that something happened. Set them in Settings, then "Notifications".

| Kind | When |
|---|---|
| A run failed | The last run of a stage ends, and a run failed |
| A gate passed | A stage is ready to lock |
| Work waits on you | A new row is in "Needs you" |
| Runs are done | The last run of a stage ends |
| Push failed | The app could not send your work |
| Limit and budget | The usage limit or your money warning |
| Badge earned | You earned a badge (in the app only) |

- macOS notifications show while another app is in front. They need the installed app.
- To stop notifications, open the AI-SDP menu, then "Mute notifications". Pick "For 1 hour", "Until tomorrow at 08:00" or "Until I turn it on".
- To mute 1 project, click "⋯" next to its name, then "Mute notifications".
- The number on the Dock icon counts the things that wait for you.

## Time and money limits

Set them in Settings, then "Cost and limits".

| Setting | Usual value | What happens |
|---|---|---|
| Runs at the same time (1 to 8) | 4 | More runs wait for a free place |
| Time limit for one run (5 to 120 minutes) | 30 | The run stops |
| Dollar limit for one run | Off | The run stops. Not for the score or the feature list |
| Warn me when today's cost passes | Off | 1 alert and 1 notification each day |
| Pause automatic runs when today's cost passes | Off | New research waits for your click |
| Web questions to research for each score (0 to 5) | 5 | 0 turns web research off |
| When the limit is near, Auto uses a lower level | On | A run uses a smaller model |

### When you reach the subscription limit

Your plan for the CLI has a usage limit.

1. The app says "The subscription limit is reached" and can show the start time.
2. New runs wait.
3. The runs start after the limit resets, if the app is open.

If you close the app, the waiting runs do not start. Send the message again, or start the run again.
To cancel waiting runs, type `/summary`. Click "Cancel the waiting run".

## Levels and achievements

The bottom of the sidebar shows your level, your XP (points) and your streak (days in a row).

You get XP: 10 for each answer, 25 for each research run, 50 when a stage is ready to lock, and 100 when you lock it. You also get 1 XP for each new point of your best plan score.

Level 2 starts at 200 XP, level 3 at 600, level 4 at 1200.

Click "Achievements" to see the 8 badges.

| Badge | How to earn it |
|---|---|
| First Lock | Lock a stage |
| Sharp Plan | Lock Discuss with a score of 90 or more |
| No Guesswork | Check every web answer before you lock Discuss |
| Clean Sweep | Lock a stage with no open question |
| Researcher | Finish 10 research runs |
| Streak 7 | Answer questions or lock a stage on 7 days in a row |
| Zero Stale | Lock 3 stages of a project before any stage goes out of date |
| Ship It | Lock Ship & Care (not possible today) |

## Keyboard shortcuts

Press ⌘/ to see this list in the app.

| Keys | Action |
|---|---|
| ⌘, | Settings |
| ⇧⌘M | Mute notifications (press again to turn them on) |
| ⌘/ | Keyboard shortcuts |
| ⌘N | New project |
| ⌘H | Hide AI-SDP |
| ⌘Q | Quit AI-SDP |
| Esc | Close |
| ⌥⌘ and left arrow | Back |
| ⌘1 | Home |
| ⌘2 | Office |
| ⌘3 | Agents |
| ⌘] | Next stage (shows it, does not pass) |
| ⌘[ | Previous stage |
| ⌘I | Right panel (the "Files" panel) |
| ⌘↩ | Send the message |

## When something goes wrong

| The app says | What to do |
|---|---|
| Not signed in. | Run the sign-in command that the app shows, in a terminal |
| Install git. | Install git |
| Install ..., or choose the program. | Install the CLI, or choose its program in Settings |
| The CLI did not answer. | Click "Check again" |
| Set your name and email | Run the 2 `git config` commands that the app shows |
| macOS does not let AI-SDP use this folder | Open System Settings, "Privacy & Security", "Files and Folders". Allow the folder for AI-SDP. Start the app again |
| AI-SDP has no right to use this folder | In Finder, select the folder. Open File, "Get Info". Give yourself the right to read and write |
| The studio folder (path) is not there. | Choose the folder again |
| The app cannot write to this folder. | Choose another folder |
| The studio repo has no remote. | Add a remote in Settings, "Studio" |
| Git could not sign in to the remote. | Run the command that the app shows in a terminal, 1 time |
| The remote has changes that you do not have. | Ask a programmer to run the command that the app shows |
| The remote did not answer | Check the network. Push again |
| Git needs your name and email | Run the commands that the app shows |
| Could not save to the studio repo | Read the details. Show them to a programmer |
| Some settings could not be read. | The app uses the usual values for them. Check Settings. The old file is kept |
| This folder has no agent files. | Choose another agents folder, or use the bundled agents |
| (stage) is not ready to lock. It needs: ... | Do what the line names |
| Not now: runs are still live. | Wait for the agents, or cancel them |
| (stage) is locked. Reopen it ... | Click "Unlock" |
| (agent) is still working. | Wait, then try again |
| The app closed during this run. | Click "Retry" |
| (file) is too long to show here. | Open the file in Finder |
| Today's cost passed (amount) | Check Settings, "Cost and limits" |
| Start research runs (paused by today's budget) | Click the step to start them |

"Repo" means the studio folder.

## What the app cannot do yet

- Prototype, Prototype Lock, Build, and Ship & Care are not complete. You can chat with agents there. You cannot lock or pass these stages.
- The "Agents" page is not built. To pick an agent, type `@` in the message box.
- There is no command palette.
- The app does not get changes from the team remote.
