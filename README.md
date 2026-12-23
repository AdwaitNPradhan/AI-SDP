# AI-SDP

A library of 225 compact subagent definitions in `.claude/agents/`.

Each file has a one-line routing `description` and a short body: identity, mission, rules, workflow, deliverables, success metrics, and style. The bodies are compressed so that each call loads fewer tokens. The role, rules, and output formats of each agent stay the same.

## Use

Copy `.claude/agents/` into a project, or into `~/.claude/agents/` to use the agents in all projects.

## License

MIT. See [LICENSE](LICENSE). Adapted from [agency-agents](https://github.com/msitarzewski/agency-agents).
