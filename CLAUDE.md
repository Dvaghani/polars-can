@AGENTS.md
 
## Claude Code only
- Autopilot mode: `docs/AUTOPILOT.md` governs approvals, commits and pushes. Where it differs from
  AGENTS.md's "wait for approval" rule, AUTOPILOT wins; every other AGENTS.md rule still applies.
- Before committing a phase, run the `reviewer` subagent on the diff and fix its blocking findings.
- Skills: `/implement <task>`, `/oracle-test`, `/handoff`.
- You may commit and `git push origin main`. Never tag, release, publish or force-push.
- Commits use the human's git identity, with no AI attribution or trailers of any kind. Messages are one
  line, imperative, at most 50 characters (see "Commit rules" in `docs/AUTOPILOT.md`).
 
