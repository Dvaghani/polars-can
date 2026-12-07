# polars-can — blueprint

A Rust-backed Polars plugin that decodes CAN frames with a DBC file, built with Claude Code
so the output stays small, tested and free of junk code.

## 1. What this kit contains

| File | Job | Loaded |
|---|---|---|
| `AGENTS.md` | House rules: read-before-write, no junk, test rules, commands, layout | every session |
| `CLAUDE.md` | `@AGENTS.md` plus Claude-only notes (reviewer, skills, no commits) | every session |
| `docs/SPEC.md` | Mission, scope, API, non-goals | when a task touches it |
| `docs/HANDOFF.md` | Save point: state + ONE next step. A new session starts here | session start |
| `docs/decisions.md` | Why things are the way they are (crate choice, dtypes, license) | on demand |
| `docs/taste.md` | Good vs bad examples: API, errors, tests | on demand |
| `docs/inbox.md` | Parking lot for ideas, so they don't turn into scope creep | on demand |
| `.claude/skills/implement` | `/implement`: understand → read → plan → test first → minimal code → self-review → reviewer | on demand |
| `.claude/skills/oracle-test` | Property tests against cantools (hypothesis) | on demand |
| `.claude/skills/handoff` | `/handoff`: rewrite the save point, log decisions and lessons | you trigger it |
| `.claude/agents/reviewer.md` | Read-only reviewer with fresh context. Didn't write the code, so it isn't grading itself | after each task |
| `.claude/settings.json` | Hooks: auto-format on edit; run all checks when Claude stops. Blocks commit/push/rm -rf | always |
| `scripts/check.sh` | The single definition of "green": fmt, clippy, cargo test, ruff, pytest. CI runs it too | hooks, CI, you |
| `evals/` | Bad diffs the reviewer must catch. Tests your agent setup, not your library | weekly |
| `PROMPTS.md` | Copy-paste prompts for each phase | you |

The rule of thumb: AGENTS.md holds what must be true **every** time (keep it under 150 lines).
Procedures go in skills, and anything that must always happen goes in a hook, not a polite request.

## 2. Phase 0 — setup (you, about 1 hour)
1. Check the name is free on pypi.org and crates.io. If not, rename everywhere before Phase 2.
2. Install: Rust (`rustup`), `uv`, `maturin` (`uv tool install maturin`), Claude Code.
3. Create the GitHub repo and put this kit in it:
   ```bash
   cd polars-can
   chmod +x scripts/*.sh scripts/hooks/*.sh
   git init && git add -A && git commit -m "Add agent starter kit"
   ```
4. Open Claude Code in the folder and run `/hooks` and `/agents` once to check both are picked up.

## 3. The phases

| Phase | Outcome | Sessions |
|---|---|---|
| 1 Spec interview | SPEC.md final, decisions accepted. No code | 1 |
| 2 Research + skeleton | Plugin builds, CI green, crate choice recorded | 1–2 |
| 3 Pure Rust decode | Bit extraction + scaling with hand-checked unit tests | 1–2 |
| 4 Polars expression | `pc.decode(...)` works on DataFrame and LazyFrame | 1–2 |
| 5 Oracle tests | Hypothesis vs cantools + golden file | 1 |
| 6 Bench, README, release CI | Benchmark table, README, wheel builds | 1–2 |
| → v0.1.0 on PyPI | You tag and publish | — |

Prompts for each phase are in `PROMPTS.md`.

## 4. The session loop
```
new session → "Read docs/HANDOFF.md. Continue…" → plan → you OK it
   → /implement (tests first; you approve tests in Phases 3–5)
   → hooks format + run checks → reviewer subagent → report
   → /handoff → YOU read the diff → YOU commit → close session
```
One phase or task per session. Long sessions drift; the handoff file makes a fresh start cheap.

## 5. Your rules (the part no file can enforce)
1. **Review tests before implementation.** Tests are the spec. If they're wrong, everything built on them is wrong.
2. **Read every diff before committing.** If you can't explain a line, ask why it's there or delete it.
3. **Commit after every green step.** Git is your undo button.
4. **Trust output, not claims.** "All tests pass" without command output doesn't count.
5. **Check Motorola (big-endian) values yourself** against a tool you trust. This is where CAN decoders break.
6. **Public data only.** No DBCs or logs from former employers or customers, ever, not even in a private branch.
   comma.ai's opendbc is a good public source (check its license).
7. **No GPL code copied in.** Some BLF readers are GPL-derived; matters in v0.3.
8. **Grow the setup only from repetition.** Same correction twice → one line in Lessons.
   Same multi-step request three times → a new skill. Add a second subagent only when one clearly isn't enough.
9. **Keep AGENTS.md short.** Over 150 lines → move content into a skill or docs file.
10. **Re-run the evals** after you edit the reviewer, and add a case every time junk slips through.

## 6. When v0.1 is out
- Post on r/CAN, r/Python, Polars Discord, LinkedIn, with the benchmark table.
- Add the project to the awesome-canbus list via a PR.
- Open issues for v0.2 items so contributors can find them.
