# Project rules

## No tool attribution
- Never mention the assistant, its model, or its vendor in any commit message, commit trailer, PR title or body, issue, review comment, code comment, tag, release note, or file content.
- No `Co-Authored-By`, `Generated with`, session links, or similar trailers. The repo owner is the only author.
- Commit as the configured git user. Do not change git identity.

## Agent files (`.claude/agents/*.md`)
- Keep `name`, `color`, `emoji`, `vibe`, `tools`, `model` unchanged when editing an agent.
- `description`: one line, max 200 characters, "<what it does>. Use for <triggers>."
- Body: identity line, Mission, Rules, Workflow, Deliverables, Success metrics, Style. Max 6,000 characters.
- Never drop a hard rule ("never", "always", "must") from an agent when compressing it.
