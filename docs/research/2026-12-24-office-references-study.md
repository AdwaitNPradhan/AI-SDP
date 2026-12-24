# What the 3 reference projects teach (ideas only)

Read on 2026-12-24 in `/Users/fleapo/Desktop/selfProjects/AI-SDP/` (git-ignored folders). Nothing was copied.

| Folder | What it is | Licence | Reuse |
|---|---|---|---|
| `agents-office` | Three.js, 3D isometric, runs the agents itself | PolyForm Noncommercial + extra terms: no rebrand, may not be adapted to show another agent system | No code, no art. Ideas only. |
| `botoffice` | Documents and screenshots of a closed app | No licence file | Nothing. Ideas only. |
| `pixel-office` | Next.js + Electron, sprites on side-view pictures | MIT (sprites from pixel-agents, MIT) | Allowed with notices, but we copy nothing. |

None of them is a top-down map with free walking. The map, the paths and the art of AI-SDP are our own design.

Ideas worth taking:
1. "Needs you" is the strongest cue: the character stands in a clear place with a mark, and a counter at the top takes you to it with a click.
2. Stable ids for characters, so nobody flickers in and out.
3. Walk only on slow, real changes. A character finishes its walk before it starts the next one.
4. Labels and detail follow the zoom.
5. Draw only when something changed.
6. One click from a character to the real chat.

Mistakes to avoid:
1. Invented activity: random poses, random emoji, timers shown as progress, fake workers next to real ones.
2. Long bubbles that cover people.
3. A character that walks across the building for each tool call.
4. Agents hidden without a sign when the seats are full.
5. Core functions hidden behind furniture, and games (shop, coins, pets) around a work tool.
