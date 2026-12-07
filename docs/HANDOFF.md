# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phase 2 done: plugin skeleton builds and loads in Python polars 2.2.0; `scripts/check.sh` passes locally.
- One placeholder expression `pc._payload_len(data)` (Binary → UInt32 byte length). Delete it in Phase 4.
- No decoding logic yet. can-dbc is chosen (D-014) but not added to Cargo.toml yet.

## Done last session
- Research: versions (D-013), can-dbc vs dbc-rs on 120 opendbc + 90 cantools DBCs (D-014), plugin layout (D-017).
- `Cargo.toml`, `Cargo.lock`, `pyproject.toml`, `uv.lock`, `src/lib.rs`, `src/expr.rs` (+ Rust test),
  `python/polars_can/__init__.py`, `tests/python/test_placeholder.py`, `.github/workflows/ci.yml`.
- `docs/decisions.md` D-013..D-018; `docs/inbox.md` +3 lines.
- `scripts/check.sh`, `scripts/hooks/format.sh`: source `~/.cargo/env` if present (stop hook failed: cargo not found).
- Reviewer subagent: no blocking findings; nits fixed (no indexing panic, CI `permissions: contents: read`).

## Next step (one concrete task)
Phase 3: pure Rust decode core. Use the Phase 3 prompt in `PROMPTS.md` (tests first, show them before implementing).

## Carry into Phase 4 (from the human's Phase 2 notes)
- Read the raw ID of every `BO_` line ourselves (tiny tested parser, that field only); it wins over can-dbc,
  which wraps unflagged IDs to u16 (D-014). Unflagged ID > 0x7FF → extended (D-015).
  Test case: opendbc `vw_mqbevo.dbc` `BO_ 401604687 CAMERA_NEW_9: 8` = 0x17F0004F, which can-dbc turns
  into `Standard(0x004F)`, a valid-looking standard ID that would silently match wrong frames.
- Vector's pseudo-message `VECTOR__INDEPENDENT_SIG_MSG` is `BO_ 3221225472` (0xC0000000); can-dbc maps it
  to `Extended(0x0)`, a real-looking ID. DBC IDs with bit 30 or 29 set are not real frames; the raw-ID
  reader must reject or skip them; test it.
- `id` column per D-019: tests for an RTR frame, an error frame, an extended RTR frame (0xC0000000 | id),
  and a null `is_extended` (all → null struct). Not written yet: `pc.decode` doesn't exist until Phase 4.
- Validate the requested message ourselves: signal length 1–64, fits the message length, start bit in range.
- can-dbc parse errors say the parse failed in can-dbc (D-016), e.g. hex mux values (can-dbc#90).
- Build-time errors (SPEC) likely need a `#[pymodule]` function; the `output_type_func_with_kwargs`
  dtype function also runs at schema resolution, before any data is read.

## Open questions for the human
- Is CI green on GitHub? Not run yet; only `scripts/check.sh` locally.

## Gotchas learned
- `cargo` is in `~/.cargo/bin`, not on the agent/hook shell's PATH. `check.sh` and `format.sh` now source
  `~/.cargo/env` if it exists; for ad-hoc `cargo` calls use `PATH="$HOME/.cargo/bin:$PATH"`.
- `pola-rs/pyo3-polars` is archived; source and examples now live in `pola-rs/polars` under `pyo3-polars/`.
- `#[polars_expr]` moves the original fn inside the FFI wrapper; unit-test a plain fn instead.
- `cargo test` prints "failed to get allocator capsule": harmless, no Python polars in the test process.
- maturin warns about missing `PyInit__polars_can`: harmless, polars loads the `.so` directly.
- `uv run` reinstalls the cached editable wheel (only a `.pth`) but never rebuilds Rust:
  run `uv run maturin develop` after Rust changes (`check.sh` does).
- polars 2.2.0: `Array[UInt8, n].cast(pl.Binary)` fails; cast to `pl.List(pl.UInt8)` first.
