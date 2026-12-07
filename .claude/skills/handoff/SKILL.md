---
name: handoff
description: End-of-session save point. Rewrites docs/HANDOFF.md, records decisions and lessons, and proposes a commit message. Run only when the human types /handoff.
disable-model-invocation: true
---

# Handoff (save point)

The next session starts with no memory of this one. It will read `docs/HANDOFF.md` and nothing else first.

1. Run `git status` and `git diff --stat` so the summary matches what really changed.
2. Rewrite `docs/HANDOFF.md`. Keep it under 60 lines.
   - **State**: what works now, in 2–4 bullets.
   - **Done last session**: bullets with file paths.
   - **Next step**: ONE concrete task that a fresh session can start immediately.
   - **Open questions for the human**: anything you were unsure about.
   - **Gotchas learned**: facts that cost time this session and would cost time again.
3. If a decision was made (crate choice, API shape, dtype rule), add an entry to `docs/decisions.md`.
4. If the human had to correct the same mistake twice, add one line to "Lessons" in `AGENTS.md`.
   If `AGENTS.md` is over 150 lines, say so and propose what to move into a skill.
5. Run `scripts/check.sh` and include the result.
6. Propose a commit message (imperative, under 72 chars, plus a short body). Do not commit.
