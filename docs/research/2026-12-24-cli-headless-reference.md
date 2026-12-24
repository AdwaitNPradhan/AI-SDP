# Claude Code CLI: facts for runs without a person

Source: the official documents at `code.claude.com/docs/en/` (pages `permissions`, `permission-modes`, `sandboxing`, `sandbox-setup`, `sandbox-reference`, `settings-reference`, `settings`, `cli-reference`, `tools-reference`, `headless`, `env-vars`, `agent-sdk/typescript`) and `claude --help` of version 2.1.357 on the owner's machine. Read on 2026-12-24. No real run was started for this note. Items under "Not confirmed" need a spike before code depends on them.

## 1. File tools

- `--permission-mode dontAsk` denies every call that no rule approves. It never asks.
- `Edit(./**)` approves edits only inside the cwd. An Edit rule also covers Write and NotebookEdit. `Write(path)`, `Glob(path)` and `Grep(path)` rules do not match anything, so do not use them.
- Never list a bare `Edit` or `Write`: a bare name approves the tool everywhere.
- Path forms: `./x` or `x` is relative to the cwd; `//x` is absolute from the root; `~/x` is from the home folder; `/x` is relative to the settings source (not the root).
- Hard limits that work in every mode and from `--settings`: `permissions.blockWritesOutsideWorkingDirectories: true` (CLI 2.1.314 or later) and `permissions.blockReadsOutsideWorkingDirectories: true` (2.1.257 or later).
- `acceptEdits` approves all edits in the working folders plus `mkdir`, `touch`, `rm`, `rmdir`, `mv`, `cp` and `sed`. `dontAsk` plus Edit rules is stricter.
- `--add-dir` adds a working folder (read and edit). Do not pass it to a coder run.
- A `Read(path)` deny also blocks Edit and Write on that path (not NotebookEdit).

## 2. Shell rules

- `Bash(npm run build)` matches only that exact command. `Bash(cargo test:*)` equals `Bash(cargo test *)` and matches any arguments.
- Compound commands (`&&`, `||`, `;`, `|`, `&`, new lines): every part must be allowed.
- These wrappers are removed before the match: `timeout`, `time`, `nice`, `nohup`, `stdbuf`, `command`, `builtin`. `npx`, `docker exec` and similar are not removed, so `Bash(npx *)` approves any command.
- Output redirects are checked against the Edit rules.
- Order: deny, then ask, then allow. A bare tool name in the deny list removes the tool.
- The documents say that shell rules are text matches and are not a security boundary (`/usr/bin/curl`, `sh -c '…'` pass a `curl` rule). The sandbox is the boundary.

## 3. Sandbox (shell only)

- It works in `-p` runs. On macOS nothing must be installed.
- It covers Bash and its child processes only. Read, Edit, Write, WebFetch and WebSearch run outside it; rules and the 2 `block…` keys limit them.
- Keys: `sandbox.enabled`, `sandbox.autoAllowBashIfSandboxed`, `sandbox.allowUnsandboxedCommands`, `sandbox.excludedCommands`, `sandbox.failIfUnavailable`, `sandbox.filesystem.{allowRead,allowWrite,denyRead,denyWrite}`, `sandbox.network.{allowedDomains,deniedDomains,allowUnixSockets}`, `sandbox.credentials.{files,envVars}`.
- Default writes: the working folders and `$TMPDIR`. Other writes fail with "Operation not permitted".
- Default network: no host. With `dontAsk`, a host that is not in `allowedDomains` is blocked.
- Package caches: add each to `filesystem.allowWrite` (for example `~/.npm`, `~/.cargo/registry`). Never add a folder that is on PATH (for example `~/.cargo/bin`) or a shell start file.
- Turn the escape off: `"allowUnsandboxedCommands": false`, keep `excludedCommands` empty, and set `"failIfUnavailable": true`.
- Hidden by default since 2.1.341: `~/.ssh`, `~/.aws`, `~/.config/gcloud`, `~/.azure`, `~/.gnupg` and similar. Still readable: `~/.npmrc`, `~/.kube`, and environment variables such as `GITHUB_TOKEN`. Deny them with `sandbox.credentials.files` and `sandbox.credentials.envVars`.
- `"autoAllowBashIfSandboxed": true` approves every sandboxed shell command, so a shell allow list has no effect then.
- A linked worktree keeps its git data in the main repo's `.git` folder, outside the worktree. So `git commit` from inside the sandbox fails. The app does git itself.

## 4. Tools and other flags

- Tool names now: `Read`, `Edit`, `Write`, `NotebookEdit`, `Glob`, `Grep`, `Bash`, `Agent`, `Skill`, `WebFetch`, `WebSearch`, `TaskCreate`…`TaskStop`, `ToolSearch`. `MultiEdit`, `BashOutput` and `KillShell` are gone.
- `--tools "Read,Edit,Bash"` sets the built-in tools. On macOS the default set has no `Glob` and `Grep`; name them if needed. Add `--disallowedTools "Agent" "TaskStop"` to be sure that subagents are off.
- `--permission-prompts none` (2.1.259 or later) denies anything that would ask.
- `--restricted` (2.1.248 or later) ignores user, project and local settings files; `--settings` still applies.
- Caps: `--max-turns N`, `--max-budget-usd X` (an estimate). There is no flag for a wall-clock limit; the app must enforce it.
- Shell timeouts: `BASH_DEFAULT_TIMEOUT_MS` (120000) and `BASH_MAX_TIMEOUT_MS` (600000).
- SIGTERM ends the run with code 143 and kills the shell process tree.
- In `-p`, a settings file that fails validation is ignored without an error. So a wrong key can turn a safety setting off silently. Prove the sandbox with a real test (see the milestone 3 spec, "sandbox proof").

## 5. Sessions and limits (also useful for milestone 2)

- `--fork-session` with `--resume` makes a new session id.
- There is **no flag to resume at an earlier message** (`--resume-session-at` does not exist in 2.1.357). Use the brief fallback for "fork at an earlier message".
- Rate limit line (from the TypeScript SDK type `SDKRateLimitEvent`): `{"type":"rate_limit_event","rate_limit_info":{"status":"allowed"|"allowed_warning"|"rejected","resetsAt":<unix seconds>,"utilization":<number>, …},"uuid":…,"session_id":…}`. Note `resetsAt` in camel case. The headless page does not list it, so confirm it on a real stream.
- The headless page lists a `system` / `api_retry` line with `error: "rate_limit"` and an optional `usage_limit` object (`resets_at` in unix seconds, `rate_limit_type`).
- The `result` line has `is_error`. It is true on an API failure such as a rate limit while `subtype` stays `"success"`. Check `is_error` before reading `result`.

## 6. Not confirmed (spike before use)

- That `--settings` still applies when `--setting-sources ""` is set (milestone 1 already relies on it for `disableAllHooks`).
- That `--tools` alone removes `Agent`.
- How `$( … )` and subshells match shell allow rules.
- That `blockReadsOutsideWorkingDirectories` also limits `Glob` and `Grep`.
- That an edit through a symlink that points outside the cwd is refused.
- The registry host names (general knowledge, not from the documents): `registry.npmjs.org`; `index.crates.io`, `static.crates.io`, `crates.io`; `pypi.org`, `files.pythonhosted.org`; `proxy.golang.org`, `sum.golang.org`.
- How the stream marks a shell command with a non-zero exit code.

## Added 2026-12-24 04:50: facts checked again in the official documents

Source pages: `sandboxing`, `sandbox-reference`, `sandbox-setup`, `settings`, `settings-reference`, `env-vars`, `tools-reference`, `headless`, `cli-reference` on code.claude.com. Quotes are short.

- **The sandbox is not a guarantee.** The page says: "Bash sandboxing isn't a security boundary." For a hard limit it points to a container or a virtual machine. The sandbox covers shell commands, not the CLI process itself.
- Network: the proxy checks host names, "which can leave room for domain fronting". "A command can send anything it reads to a host you allow."
- `sandbox.network.allowLocalBinding` exists: "Let sandboxed commands listen on network ports and connect to localhost on macOS." Its default was not found in the text that was read. A spike must test it.
- `permissions.blockReadsOutsideWorkingDirectories` (from 2.1.257) also "limits what sandboxed commands can read in your home folder and in common mount points". So a toolchain in the home folder (`~/.nvm`, `~/.rustup`) needs `sandbox.filesystem.allowRead`. `blockWritesOutsideWorkingDirectories` is from 2.1.314.
- Readable by default without the read block: most files, "including credential files such as ~/.npmrc and ~/.kube/config". Credentials for npm, the GitHub CLI, Git over HTTPS, Docker and Kubernetes stay readable by default. Hidden by default from 2.1.341: `~/.ssh` (not the public parts), `~/.aws`, gcloud, azure, okta, vault token, Terraform config, `~/.gnupg`, the CLI's own token files.
- **Not covered by the sandbox: the macOS Keychain, API keys in `~/.claude.json`, and environment variables** (a variable is hidden only when it is listed in `sandbox.credentials.envVars`).
- Sandboxed commands inherit the environment of the CLI process.
- Shell time limits: `BASH_DEFAULT_TIMEOUT_MS` (default 120000) and `BASH_MAX_TIMEOUT_MS` (default 600000). A command that reaches its limit moves to the background, with the result text "Command did not complete within its 120s timeout and was moved to the background". With `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1` (or bare mode) "a command that reaches its timeout stops instead", and `run_in_background` is removed.
- Denied tool calls: the final `result` line lists them in `permission_denials`, and the stream has `permission_denied` system messages. The fields of an entry were not found.
- `--permission-prompts none` exists from 2.1.259. `--max-turns` works with `-p`.
- No flag was found that runs one shell command in the sandbox without a model turn.
