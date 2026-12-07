# Decisions

One entry per decision. Keep each to 3–6 lines. Never delete an entry; mark it superseded.
Format: `## D-NNN Title — proposed | accepted | superseded by D-NNN (YYYY-MM-DD)`

## D-001 License — accepted (2026-12-07)
MIT OR Apache-2.0 dual license.
Why: Rust ecosystem norm; compatible with polars (MIT) and cantools (MIT, test-only dependency).

## D-002 Build stack — accepted (2026-12-07)
Rust core + pyo3-polars expression plugin, built with maturin. Python environment managed by uv.

## D-003 Test oracle — accepted (2026-12-07)
cantools is the reference decoder in tests (dev dependency only).
Disagreements are checked against the DBC definition, not settled in cantools' favour by default.

## D-004 Fixtures — accepted (2026-12-07)
Only public DBCs and logs in the repo. Never employer or customer data.
Do not copy code from GPL projects into this repo.

## D-005 Users and v0.1 scope — accepted (2026-12-07)
Primary users: vehicle/HiL log engineers (Parquet, CI). Secondary: racing teams, robotics, telematics.
v0.1: classic CAN, one message per call, non-multiplexed integer signals, Intel + Motorola, signed/unsigned,
raw × factor + offset. IEEE float signals are a v0.1 non-goal and move to v0.2.

## D-006 `id` input and extended IDs — accepted (2026-12-07)
Any integer dtype → UInt32; negative or > 0x9FFFFFFF is an error. The 0x80000000 flag is stripped on both sides.
Optional `is_extended` Boolean column: if given, match on (bare ID, is_extended) exactly; a flagged `id` must agree.
Std/ext collisions in a DBC never fail loading; only decoding a colliding message without `is_extended` errors.
Why: works with both log export styles and never silently decodes the wrong message.

## D-007 `data` input is Binary only — accepted (2026-12-07)
Other dtypes are an error with the conversion one-liner. Verified on polars 2.2.0 (10M rows, byte-exact, < 0.1 s):
`List[UInt8]`: `.cast(pl.Binary)`. `Array[UInt8, n]`: direct cast fails; `.cast(pl.List(pl.UInt8)).cast(pl.Binary)` works.
Why: one input path keeps the Rust glue small; conversion is cheap.

## D-008 Python API and output shape — accepted (2026-12-07)
`pc.decode(data, *, id, dbc, message, is_extended=None) -> pl.Expr`; `dbc` is a path, `message` a name.
Returns one Struct column, one field per signal in DBC order. A wide `decode_all` helper is in the inbox.

## D-009 Float64 output — accepted (2026-12-07)
Every signal field is Float64. Known limitation: raw values above 2^53 lose precision.
Oracle compares against `float(cantools_value)` at rel 1e-9 (cantools returns int for integer scaling).
Integer output for integer-scaled signals is in the inbox for v0.2.

## D-010 Row-level nulls — accepted (2026-12-07)
Payload too short for a signal → that signal is null. Other ID, null `id`/`data`/`is_extended` → null struct.
Payload bytes past the last signal are ignored.

## D-011 Lenient DBC load, strict decode — accepted (2026-12-07)
Any valid real-world DBC loads (multiplexing, CAN FD, float signals, ID collisions). Only the requested message is
checked: unsupported features raise an error naming message, signal, CAN ID (hex) and feature.
Raised when the expression is built if possible, at the latest on collect. Never return wrong values.

## D-012 Performance target — accepted (2026-12-07)
≥ 20× faster than a cantools per-frame loop on 10M frames on a laptop. Revisit after the Phase 6 benchmark.
