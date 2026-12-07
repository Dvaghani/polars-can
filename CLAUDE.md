@AGENTS.md

## Claude Code only
- Before reporting a coding task done, run the `reviewer` subagent on the diff and fix its blocking findings.
- Skills: `/implement <task>`, `/oracle-test`, `/handoff`.
- Use plan mode for anything that touches the public API.
- You may not commit or push. The human reviews and commits.
