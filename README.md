# AI-SDP

A macOS desktop app that takes a software project through 6 stages with AI agents: Discuss, Feature Lock, Prototype, Prototype Lock, Build, and Ship & Care. Agents score the work. People lock the stages. The runs use your own login of the Claude CLI.

The app is in development. [docs/STATUS.md](docs/STATUS.md) says which parts work today.

[docs/USER-GUIDE.md](docs/USER-GUIDE.md) tells you how to use the app.

## What you need

- macOS, and the Xcode Command Line Tools (`xcode-select --install`)
- [Rust](https://rustup.rs). `rust-toolchain.toml` picks the version.
- git, with your name and email set
- the Claude CLI, signed in (`claude auth login`)
- `jq`, only for the app bundle (`brew install jq`)
- `librsvg`, only to make the icon again (`brew install librsvg`)

## Run

```bash
cargo run -p sdp-app
```

The app saves its settings in `~/Library/Application Support/AI-SDP`. To try the app without a change to your own settings, start it with an empty home folder:

```bash
CARGO_HOME="${CARGO_HOME:-$HOME/.cargo}" RUSTUP_HOME="${RUSTUP_HOME:-$HOME/.rustup}" HOME="$(mktemp -d)" cargo run -p sdp-app
```

### When macOS asks for a folder

The app keeps all projects in 1 folder, the studio folder. When this folder is in Desktop, Documents or Downloads, macOS asks 1 time if AI-SDP can use that place. Click **Allow**. With **Don't Allow**, the app cannot read your projects. The files stay safe, and the app tells you what to do:

1. Open **System Settings → Privacy & Security → Files and Folders**.
2. Turn on the folder for AI-SDP.
3. Start AI-SDP again.

A studio folder in another place, for example `~/SDP-studio`, does not cause this question.

`cargo run` shows no macOS notifications and no app icon. Make the app bundle for those.

## Test

```bash
cargo fmt --check
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test --workspace
```

The tests use temp folders and a fake CLI. 5 tests call the real Claude CLI and use your allowance. They run only when you ask for them:

```bash
SDP_LIVE=1 cargo test -p sdp-agents --test live -- --ignored --nocapture
```

## Make the app

```bash
scripts/bundle-macos.sh
```

The app is then in `target/release/bundle/AI-SDP.app`, with an ad-hoc signature for this Mac. The script prints how to open, install and sign it. For a faster debug build, add `--debug`.

To give the app to other people, sign it with an Apple Developer ID and notarize it:

```bash
SDP_SIGN_ID="Developer ID Application: <name>" scripts/bundle-macos.sh
```

To make the icon again from its SVG layers, run `scripts/make-icon.sh`.

## The code

| Folder | Content |
|---|---|
| `crates/sdp-core` | The stages, the gates, the rules and the files of the studio repo. No processes, no UI. |
| `crates/sdp-agents` | Starts the CLI, reads its output, and runs git. |
| `crates/sdp-app` | The app window (GPUI). |
| `.claude/agents` | The 225 agents that come with the app |
| `docs/superpowers/specs` | The design of each part |

## Agent library

You can also use the 225 agents without the app. Each file in `.claude/agents/` has a 1-line `description` and a short body: identity, mission, rules, workflow, deliverables, success metrics and style. Copy the folder into a project, or into `~/.claude/agents/` for all projects.

## License

MIT. See [LICENSE](LICENSE). The agents are adapted from [agency-agents](https://github.com/msitarzewski/agency-agents).
