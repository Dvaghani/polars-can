# Prompts — copy-paste into Claude Code

Use one fresh session per phase. Run `/handoff` at the end of every session, review the diff, then commit yourself.

---

## Every session: start
```
Read docs/HANDOFF.md. Continue with the next step. Plan first and wait for my OK before writing code.
```

## Every session: end
```
/handoff
```

---

## Phase 1 — Spec interview (no code)
```
Read AGENTS.md, docs/SPEC.md and docs/decisions.md. SPEC.md is a draft.
Interview me one question at a time, at most 12 questions, to confirm or change: target users,
v0.1 scope, the input contract (id/data dtypes, extended IDs), the Python API shape, output dtypes,
behavior for short payloads and unknown IDs, non-goals, performance target, and license.
Give your recommendation with each question.
After the interview: rewrite docs/SPEC.md (under 150 lines, remove the DRAFT line), mark the decisions
in docs/decisions.md accepted or changed, and set the next step in docs/HANDOFF.md to Phase 2.
Do not create any code.
```

## Phase 2 — Research + skeleton
```
Read docs/HANDOFF.md and docs/SPEC.md.
Task: the smallest working project skeleton. Before writing any file, research and report, with the
links or ~/.cargo/registry paths you actually read:
1. Current polars and pyo3-polars versions and which ones work together.
2. The minimal official example of a pyo3-polars expression plugin, including how an expression
   with kwargs declares its output dtype.
3. dbc-rs vs can-dbc for DBC parsing: decode support, multiplexing, CAN FD, license, last release,
   open issues about big-endian signals.
Propose a choice for each and wait for my OK.
Then create: Cargo.toml, pyproject.toml (maturin backend, uv, dev deps: pytest, hypothesis, cantools, ruff),
src/lib.rs + src/expr.rs with ONE placeholder expression that proves the plugin pipeline works
(it gets deleted in Phase 4), python/polars_can/__init__.py, one Rust test, one pytest,
.github/workflows/ci.yml that runs scripts/check.sh on ubuntu-latest.
No decoding logic. Make scripts/check.sh pass and show its output. Record decisions in docs/decisions.md.
```

## Phase 3 — Pure Rust decode core
```
/implement Phase 3: in src/decode/, pure functions with no Polars types that
(a) extract a raw value from a payload given start bit, length, byte order (Intel / Motorola exactly
as the DBC format defines start bits) and signedness, and (b) apply factor and offset.
Write the unit tests first and show them to me before implementing. Include: Intel and Motorola
signals crossing byte boundaries, length 1, length 64, start bits 0/7/63, signed min and max values,
payload too short. Each expected value gets a comment with the hand calculation.
```
Before approving, check at least two Motorola expected values yourself against a known tool
(asammdf, CANoe, cantools in a Python shell).

## Phase 4 — Polars expression
```
/implement Phase 4: expose pc.decode(data, *, id, dbc, message) exactly as in docs/SPEC.md,
returning a Struct column with one field per signal. Rows with a different ID → null.
Parse each DBC once per process, cached by path + mtime; record the approach in docs/decisions.md.
Delete the Phase 2 placeholder expression and its tests.
Add pytest tests for: the happy path, unknown message name (clear error), wrong-ID rows → null,
LazyFrame + collect, and other columns passing through.
```

## Phase 5 — Oracle tests
```
/oracle-test for everything in v0.1: hypothesis property tests against cantools, plus one golden-file
test using a public DBC in tests/fixtures/ (tell me the source and license of the DBC you pick).
If polars-can and cantools disagree, do NOT change our code to match. Report the minimal failing case
and which one is right according to the DBC definition, then wait for me.
```

## Phase 6 — Benchmark, README, release workflow
```
Read docs/HANDOFF.md.
1. Create bench/bench_decode.py: generate a realistic DBC (about 20 messages × 10 signals) and 1M and
   10M random frames; compare pc.decode with a cantools loop that builds the same DataFrame.
   Print a table with frames/s and the machine specs. Don't tune anything yet.
2. Write README.md: one-sentence pitch, install, a 10-line example, the benchmark table, limitations,
   and a "how it is tested" section (oracle tests against cantools).
3. Run `maturin generate-ci github` and adapt it to a release workflow that builds wheels for
   linux, macOS and Windows on tag push. Do not publish anything. I will set up PyPI trusted publishing myself.
```

---

## When something goes wrong
- Agent repeats a mistake you corrected before:
  `Add one line to the Lessons section of AGENTS.md so this doesn't happen again: <the mistake>.`
- Agent grows the scope:
  `Stop. Revert everything not needed for <task>. Put the extra ideas in docs/inbox.md.`
- You don't understand a line in the diff:
  `Explain line <file:line>. Why is it needed for this task? If it isn't, remove it.`
- Session getting long or confused: run `/handoff`, start a new session, use the start prompt.
