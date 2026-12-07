# Evals — does the reviewer actually catch junk?

Tests check the library. Evals check your agent setup.
Each case is a bad diff plus the list of problems the `reviewer` subagent must find.

```
evals/reviewer/cases/<NNN-short-name>/
  input.diff    the diff to review
  expected.md   what must be flagged (pass/fail criteria)
  notes.md      optional: where this came from, why it matters
```

## When to add a case
Whenever junk slips past the reviewer into a diff you had to fix yourself, copy that diff into a new case.
Over time this becomes a record of what your agent gets wrong.

## How to run (paste into Claude Code, about once a week or after editing reviewer.md)
```
For each folder in evals/reviewer/cases/, run the reviewer subagent on <folder>/input.diff.
Compare its output with <folder>/expected.md. Print a table: case | pass/fail | missed items | false BLOCKING items.
Do not change any files. Then suggest the smallest edit to .claude/agents/reviewer.md that would fix the misses.
```
Apply a suggested edit only after reading it yourself, then rerun all cases to make sure nothing else broke.
