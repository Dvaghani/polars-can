---
name: implement
description: Read-before-write, test-first workflow for implementing one task in polars-can. Use whenever asked to implement, add, change or fix code in this repo.
---

# Implement one task

Work on exactly one task. If the request contains several, do the first and list the rest in your report.

## 1. Understand
- Restate the task in one sentence. If two readings are plausible, ask which one is meant.
- Read `docs/HANDOFF.md`, the relevant part of `docs/SPEC.md`, and `docs/taste.md`.

## 2. Read before write
- Read every file you expect to change, in full, plus its tests.
- Grep for existing functions that already do part of the job: `rg -n "<keyword>" src python tests`.
- If the task depends on a library API (polars, pyo3-polars, a DBC crate), open its docs or its source
  under `~/.cargo/registry/src` and note what you checked. Never guess a signature.

## 3. Plan (short)
- Files to touch, tests to add, and what is explicitly out of scope.
- Stop and wait for approval if the task changes the public API, adds a dependency, or touches more than 5 files.

## 4. Test first
- Write the smallest test that fails without the change.
- Run it and show that it fails for the expected reason, not a typo or import error.
- If the human asked to see tests first, stop here and wait.

## 5. Implement
- Write the minimum code that makes the test pass. Follow the hard rules in `AGENTS.md`.
- Run `scripts/check.sh` and fix the cause of any failure. Never weaken a test.

## 6. Self-review
Run `git diff` and remove anything that fails this checklist:
- [ ] Every changed line is needed for this task
- [ ] No dead or commented-out code, debug prints, unused imports, or stray TODOs
- [ ] No new trait, generic, option or module that only one call site uses
- [ ] No `unwrap`/`expect`/`panic!`/`unsafe` in library code
- [ ] Errors name the message, signal and CAN ID
- [ ] Ideas outside the task went into `docs/inbox.md`, not into the code

## 7. Independent review
Run the `reviewer` subagent. Fix blocking findings. If you disagree with a finding, say why in your report.

## 8. Close
Update `docs/HANDOFF.md` (state, next step). Report: what changed, which tests prove it,
the `scripts/check.sh` output summary, and anything you are unsure about. Do not commit.
