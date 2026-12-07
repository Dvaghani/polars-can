# polars-can — agent rules

Rust-backed Polars expression plugin that decodes raw CAN frames into signal columns using a DBC file.
Mission, scope, API: `docs/SPEC.md`. Current state and next step: `docs/HANDOFF.md`.

## Before any task (read before write)
1. Read `docs/HANDOFF.md` and the part of `docs/SPEC.md` the task touches.
2. Read every file you will change, in full, plus its tests. Grep for an existing helper before writing a new one.
3. State a short plan: files to touch, tests to add, what is out of scope.
   Wait for approval if the task changes the public API, adds a dependency, or touches more than 5 files.

## Commands
- Build into the venv: `uv run maturin develop`
- All checks: `scripts/check.sh` (fmt, clippy, cargo test, ruff, pytest). Must pass before you say "done".
- Rust tests only: `cargo test`
- Python tests only: `uv run pytest -q`
- Benchmark: `uv run maturin develop --release && uv run --no-sync python bench/bench_decode.py`, then `cargo clean --release`

## Layout
- `src/decode/` — pure Rust: bit extraction, scaling. No Polars types here.
- `src/dbc.rs` — DBC loading, caching and checks of the requested message. No Polars types here.
- `src/expr.rs` — Polars expression glue only. No decode logic here.
- `bench/` — benchmark against cantools (`bench/bench_decode.py`).
- `python/polars_can/` — thin Python API (registration + type hints). No logic.
- Rust unit tests live in-file under `#[cfg(test)]`. Python tests in `tests/python/`.
- `tests/fixtures/` — small public DBC files and logs. Each file < 1 MB.

## Hard rules (no junk code)
- Smallest diff that solves the task. Do not touch unrelated code, formatting, or names.
- No dead code, commented-out code, unused imports, debug prints, or placeholder functions.
- No TODO/FIXME unless it names an issue: `// TODO(#12): ...`
- No speculative abstraction: no traits, generics, config options, or modules "for later".
  Three similar lines are better than a premature helper.
- No new dependency (Cargo or Python) without asking. If approved, record it in `docs/decisions.md`.
- Rust library code: no `unwrap()`, `expect()` or `panic!` outside tests; return errors. No `unsafe`.
- Python: type hints on public functions; no bare `except`.
- Error messages say what to fix and name the message, signal and CAN ID (hex). See `docs/taste.md`.
- Do not invent APIs. If unsure how polars, pyo3-polars or a crate works, read its docs or its source
  under `~/.cargo/registry/src`, and say what you checked.
- Ideas outside the current task go to `docs/inbox.md` as one line. Do not implement them.

## Tests
- Every behavior change comes with a test that fails without the change. Write the test first.
- Never delete, skip, xfail, loosen a tolerance on, or rewrite an existing test to make it pass.
  If a test looks wrong, stop and ask.
- Decoding is cross-checked against cantools (`tests/python/test_oracle.py`, skill `oracle-test`).
- Do not mock the decoder. Fixtures are real DBC text.
- Never put employer or customer DBCs or logs in the repo. Public sources only.

## Done means
`scripts/check.sh` passes, the diff is self-reviewed against the hard rules, `docs/HANDOFF.md` is updated.
Then report: what changed, which tests prove it, and anything you are unsure about.
Never claim something passed without showing the command output.

## Lessons (append one line each time the agent repeats a mistake)
- (none yet)
