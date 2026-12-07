# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phases 0–4b done: `pc.decode` decodes rows into a Struct of Float64 fields (SPEC row table fully tested).
- Tests: 79 Rust, 58 pytest. Placeholder `_payload_len` deleted.
- Disk after 4b: `target/` 3.1 GB, 8.1 GB free.

## Done last session
- Phase 0 (`9789cbf`), 4a (`8515f1e`, CI green), 4b (this commit).
- 4b: `decode` body in `src/expr.rs`; pure `frame_matches` in `src/decode/mod.rs`; duplicate signal names rejected;
  `check_message` returns signal names → kwarg `signals` (D-027); polars integer dtype features (D-026);
  edge-case ordering D-028. cantools 45.3.1 cross-check of every hand value in `tests/python/test_decode.py`:
  ABS Speed 100.0, Temp −45.0, Counter 5 (4-byte payload: Counter missing), Engine Rpm 1000.0, Std A 7,
  Ext B 15, Tiny Level 9 — all agree.

## Next step (one concrete task)
Phase 5 — oracle tests (docs/AUTOPILOT.md, `.claude/skills/oracle-test/SKILL.md`): hypothesis property tests vs
cantools (single signals, multi-signal messages, short payloads), opendbc golden-file test with Parquet expected
output, `max_examples=300`.
- Row loop uses `ChunkedArray::get(row)` (O(chunks) per call); fine now, revisit in Phase 6 performance work.

## Open questions for the human
- None.

## Gotchas learned
- `.git/hooks/commit-msg` is not executable, so git ignores it (agent must not fix the human's hooks).
- `cargo` isn't on the agent shell PATH; `check.sh`/`format.sh` source `~/.cargo/env`. Ad hoc:
  `. "$HOME/.cargo/env" && cargo …`.
- The Stop hook runs `check.sh`, so it fails while tests sit on stubs awaiting approval: say so and stop.
- `pola-rs/pyo3-polars` is archived; source and examples live in `pola-rs/polars` under `pyo3-polars/`.
- `#[polars_expr]` nests the original fn inside the FFI wrapper; unit-test a plain fn instead.
- Harmless noise: "failed to get allocator capsule" (cargo test), maturin "missing PyInit__polars_can".
- `uv run` never rebuilds Rust; run `uv run maturin develop` after Rust changes (`check.sh` does).
- polars 2.2.0: `Array[UInt8, n].cast(pl.Binary)` fails; cast to `pl.List(pl.UInt8)` first.
- Cross-check bit math with cantools: DBC string → `load_string(..., strict=False)` →
  `decode_message(id, data, scaling=False, decode_choices=False)`.
