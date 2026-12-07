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

## D-006 `id` input and extended IDs — superseded by D-019 (2026-12-07)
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
Result (Phase 6, `bench/bench_decode.py`, release build; i5-10500H, 12 logical cores, 15 GiB, Linux, polars 2.2.0,
cantools 45.3.1): all 20 messages × 10 signals, one `select` per message: 2.4–2.9M frames/s at 1M and 10M frames vs
cantools 53–59k frames/s (measured on 1M, scaled for 10M) → 41–49× over three runs. Target met. Two changes got there: `extract_raw` reads
the bytes a signal spans as one integer (a test compares it with the old bit-by-bit walk for start bits 0–80, lengths 0–65, both byte orders,
signed and unsigned, and payloads of 0–10 bytes), and the row
loop iterates Arrow chunks directly and fills `Vec<f64>` + validity bitmaps instead of `ChunkedArray::get(row)` and
`Vec<Option<f64>>` (the latter was most of the gain: 6× → 41–49×). The floor is writing the output: every message
produces a full-length Struct (10 × 8 bytes per row).

## D-013 Toolchain versions — accepted (2026-12-07)
Rust: polars 0.55, pyo3-polars 0.28 (derive), pyo3 0.29 with `abi3-py311` (one wheel per OS); edition 2024.
Python: `polars>=2.2`, `requires-python>=3.11`, maturin `>=1.16,<2`. Only polars 2.2.0 is tested.
Why: Rust crates lag Python polars (last crate release 2026-08), but polars checks only the plugin FFI version:
polars-ffi 0.55.2 exports 0.1 and polars main accepts FFI major 0 (`polars-plan/.../function_expr/plugin.rs`).

## D-014 DBC parser: can-dbc — accepted (2026-12-07)
can-dbc 10.0.0 (MIT OR Apache-2.0), pinned `=10.0.0` when added in Phase 3/4. Parses 120/120 opendbc and 89/90
cantools test DBCs. dbc-rs rejected: skips `SIG_VALTYPE_` and fails whole files on overlap/min>max/caps (46/120).
can-dbc validates nothing, so we validate the requested message ourselves (length 1–64, fits the message, start bit).
can-dbc truncates unflagged IDs to u16 (`message_id.rs:51`), so we read raw `BO_` IDs ourselves as the source of truth.

## D-015 Unflagged DBC IDs above 0x7FF are extended — accepted (2026-12-07)
Real DBCs (e.g. opendbc `vw_mqbevo.dbc`, `0x12dd54a7`) write extended IDs without the 0x80000000 flag.
An unflagged ID above 0x7FF cannot be standard, so it is treated as extended.

## D-016 Known limitation: can-dbc parse failures — accepted (2026-12-07)
can-dbc fails on some valid DBCs, e.g. hexadecimal multiplexer switch values (oxibus/can-dbc#90), which fails
the whole file. Such errors must say the parse failed in can-dbc (with its message), not that the DBC is invalid.

## D-017 Plugin layout — accepted (2026-12-07)
cdylib `_polars_can`, maturin module `polars_can._polars_can`, `python-source = "python"`; Python finds the `.so`
via `register_plugin_function(plugin_path=<package dir>)`. No `#[pymodule]` yet (maturin warns; harmless).
`#[polars_expr]` nests the original fn inside the FFI wrapper, so logic lives in a plain fn the tests can call.
Update (Phase 4a): the `#[pymodule]` now exists, see D-024.

## D-018 Dependencies and CI — accepted (2026-12-07)
Runtime: polars, pyo3, pyo3-polars (Rust); polars (Python). Dev: cantools, hypothesis, maturin, pytest, ruff.
CI: ubuntu-latest runs `scripts/check.sh` with actions/checkout@v7, dtolnay/rust-toolchain@stable,
Swatinem/rust-cache@v2, astral-sh/setup-uv@v10.4.2 (setup-uv publishes no `v10` major tag; checked via `git ls-remote`).

## D-019 `id` flag bits follow SocketCAN — accepted (2026-12-07)
Any integer dtype → UInt32; the full UInt32 range is accepted, only negative values are an error.
Bits follow SocketCAN `can_id` (`linux/can.h`: `CAN_EFF_FLAG` 0x80000000, `CAN_RTR_FLAG` 0x40000000,
`CAN_ERR_FLAG` 0x20000000; bits 0–28 = ID). Bit 31 is stripped as before (D-006 matching rules otherwise unchanged).
Rows with bit 30 (RTR) or bit 29 (error frame) set never match → null struct; they carry no signal data.
Why: logs from SocketCAN tools store raw `can_id`; erroring on these rows would make real logs undecodable.

## D-020 Scripts load `~/.cargo/env` when present — accepted (2026-12-07)
Hook shells don't have `~/.cargo/bin` on PATH, so `check.sh` and `format.sh` source rustup's `~/.cargo/env` if the file exists (no-op in CI).

## D-021 Decode core API — accepted (2026-12-07)
`src/decode/mod.rs`: `ByteOrder { Intel, Motorola }` (DBC `@1`/`@0`), `Raw { Unsigned(u64), Signed(i64) }` (exact up to
64 bits), `extract_raw(payload, start_bit: u16, length: u8, ByteOrder, signed) -> Option<Raw>` (None = payload too
short or length outside 1..=64; no panics), `physical(Raw, factor, offset) -> f64` as `raw * factor + offset`
(two roundings like cantools, no `mul_add`). Plain per-bit loop; optimise only after the Phase 6 benchmark.

## D-022 DBC cache — accepted (2026-12-07)
Each DBC is parsed once per process. `pc.decode` resolves `dbc` to an absolute path in Python; the Rust cache is keyed
by that path and reused while the file's mtime AND size are unchanged, else the file is parsed again.
The `#[pymodule]` check function and the expression call the same Rust load + validate code and share the cache.
Known limitation: a rewrite within the same mtime tick that keeps the same file size is not noticed.
The Python import and the polars plugin load the same `.so` path, so they share one copy of the cache. Correctness
does not depend on that: both paths run the same code, a second copy would only parse the file once more.

## D-023 `serde` dependency — accepted (2026-12-07)
`serde` with `derive`, added in Phase 4 to deserialize the expression kwargs (`dbc`, `message`); pyo3-polars parses
kwargs with `serde::Deserialize` (`pyo3-polars/src/derive.rs`, `_parse_kwargs`). Already a transitive dependency.

## D-024 Build-time checks via `#[pymodule]` — accepted (2026-12-07)
`#[pymodule] mod _polars_can` exports `check_message(dbc, message, has_is_extended)`; `pc.decode` calls it after
`Path(dbc).resolve(strict=True)` (missing file → `FileNotFoundError`). DBC/message problems → `ValueError`; the
expression's output-type fn calls the same `dbc::message` and returns them as `ComputeError` on collect.
Text: UTF-8 (leading BOM skipped), else cp1252 like cantools. A message with no signals is an error.
polars gets the `dtype-struct` feature for the Struct output dtype.

## D-025 Smaller debug builds — accepted (2026-12-07)
`[profile.dev]` keeps only line tables for our crate and no debug info for dependencies: polars' full debug info
filled the disk (`target/` reached 11 GB). Backtraces still show file and line for our code.

## D-026 Every integer `id` dtype — accepted (2026-12-07)
polars is built with `default-features = false`, so Int8/Int16/Int128 and UInt8/UInt16/UInt128 columns made the
plugin panic. The `dtype-i8`, `dtype-i16`, `dtype-i128`, `dtype-u8`, `dtype-u16`, `dtype-u128` features fix it.
`Cargo.lock` gains ~100 entries (reqwest, object_store, …) that are optional crates behind polars' weak `?`
features; `cargo tree --target all` lists the same 244 compiled crates before and after, so nothing new is built.

## D-027 Output fields fixed when `pc.decode` is called — accepted (2026-12-07)
`check_message` returns the message's signal names and `pc.decode` passes them as the `signals` kwarg. The output
Struct uses them. The output-type fn and the body load the DBC again (cache, D-022) and raise
`DBC file changed during the query: <path>` if the signal names or order differ, so a DBC edited between building
and collecting (or mid-query) never yields fields that disagree with the schema. `collect` does re-run the
output-type fn, so the Python test hits that path; a Rust test drives the body's check directly.

## D-028 Row and message edge cases — accepted (2026-12-07)
- A row with any null input (`id`, `data`, or a given `is_extended`) is a null struct before any other check, so a
  flagged `id` that disagrees with `is_extended` raises only on rows that are otherwise complete.
- An RTR or error frame (bit 30/29) is a null struct even when its bit 31 disagrees with `is_extended`.
- Two signals with the same name in the requested message are an error naming the signal, message and ID: the
  Struct cannot hold duplicate fields (polars would reject it with an error that names no signal).
- `id` values above 0xFFFFFFFF, and literals (`pl.lit`) passed as `id`/`data`, are errors naming the message.

## D-029 Oracle and golden tests — accepted (2026-12-07)
- `tests/python/test_oracle.py`: hypothesis vs cantools 45.3.1, `max_examples=300` locally and in CI. Each signal's
  start bit is drawn where a signal of its length fits 8 bytes (in its byte order's bit sequence), with lengths
  biased to edges up to 64; uniform start/length almost never fit long signals and tripped hypothesis'
  `filter_too_much` on fresh CI databases. Multi-signal messages add signals one at a time (3 tries each) and keep
  one only if cantools (`strict=True`) still accepts the message, so cantools decides validity (e.g. overlaps).
  Short payloads compare with `decode(..., allow_truncated=True)`: a signal cantools leaves out must be null.
  A fixed test covers 64-bit signals in both byte orders, signed and unsigned. 30 fresh seeds: no failures.
- Golden files: opendbc `toyota_prius_2010_pt.dbc` (Motorola) and `vw_mqb.dbc` (Intel), see `tests/fixtures/README.md`.
  `vw_mqbevo.dbc` was the first choice but cantools refuses to load it (unflagged IDs above 0x7FF, which D-015 reads
  as extended), so it can't be the oracle there. cantools loads with `sort_signals=None` to keep DBC signal order.
- No disagreement with cantools found. No new dev dependency.

## D-030 Wheel platforms and packaging — accepted (2026-12-07)
polars 2.2.0 is pure Python; its native code ships as `polars-runtime-32` 2.2.0, with abi3 wheels for: manylinux
x86_64 and aarch64, musllinux x86_64 and aarch64, macOS x86_64 (10.12+) and arm64 (11.0+), Windows x86_64 and arm64
(PyPI file list checked 2026-12-07). `.github/workflows/release.yml` builds one `abi3-py311` wheel for each of these
8 platforms plus an sdist. Built wheels are installed into a fresh venv and tested on ubuntu x86_64 and aarch64, macOS
arm64 and x86_64, Windows x64 and arm64; musllinux wheels are built but not tested (GitHub's JavaScript actions do not
run in Alpine containers). Publishing runs only on `v*` tags, with PyPI trusted publishing (`environment: pypi`,
`id-token: write`, no tokens). Actions: checkout@v7, setup-python@v7, PyO3/maturin-action@v1, upload-artifact@v7,
download-artifact@v8, pypa/gh-action-pypi-publish@release/v1 (all checked with `git ls-remote`).
Runners: macos-15 (arm64) and macos-15-intel (x86_64); `macos-14` is retired ("configuration not supported").
`pyproject.toml` uses `license = "MIT OR Apache-2.0"` with `license-files`; no `License ::` classifiers, since PEP 639
forbids them next to a license expression. Python classifiers 3.11–3.14; CI tests 3.11 and 3.14 on all three OSes.
