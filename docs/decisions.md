# Decisions

One entry per decision. Keep each to 3–6 lines. Never delete an entry; mark it superseded.
Format: `## D-NNN Title — proposed | accepted | superseded by D-NNN (YYYY-MM-DD)`

## D-001 License — proposed
MIT OR Apache-2.0 dual license.
Why: Rust ecosystem norm; compatible with polars (MIT) and cantools (MIT, test-only dependency).

## D-002 Build stack — proposed
Rust core + pyo3-polars expression plugin, built with maturin. Python environment managed by uv.

## D-003 Test oracle — proposed
cantools is the reference decoder in tests (dev dependency only).
Disagreements are checked against the DBC definition, not settled in cantools' favour by default.

## D-004 Fixtures — proposed
Only public DBCs and logs in the repo. Never employer or customer data.
Do not copy code from GPL projects into this repo.
