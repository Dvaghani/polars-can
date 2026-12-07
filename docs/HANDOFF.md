# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phases 0–5 done and pushed. `pc.decode` decodes rows into a Struct of Float64 fields; oracle (hypothesis vs
  cantools) and opendbc golden tests pass.
- Tests: 79 Rust, 68 pytest. Disk after Phase 5: `target/` 3.1 GB, 8.1 GB free.

## Done last session
- Phase 0 (`9789cbf`), 4a (`8515f1e`), 4b (`bc3def9`): CI green on each.
- Phase 5: `tests/python/test_oracle.py` (single, multi-signal, short payloads, 64-bit; D-029),
  `tests/python/test_golden.py` + `tests/fixtures/` (opendbc `toyota_prius_2010_pt.dbc`, `vw_mqb.dbc`, commit
  `7ee5b97b`, MIT; `make_golden.py`, `golden/*.parquet`). No disagreement with cantools.
- 4b cantools cross-check of every hand value in `tests/python/test_decode.py`: ABS Speed 100.0, Temp −45.0,
  Counter 5 (4-byte payload: Counter missing), Engine Rpm 1000.0, Std A 7, Ext B 15, Tiny Level 9 — all agree.

## Next step (one concrete task)
Phase 6 — performance, benchmark, README (docs/AUTOPILOT.md). `bench/bench_decode.py` with a generated DBC
(20 messages × 10 signals), 1M and 10M frames, vs a cantools loop; `uv run maturin develop --release`;
`cargo clean --release` afterwards. Target ≥ 20× (D-012). Then `README.md`.
- Row loop uses `ChunkedArray::get(row)` (O(chunks) per call) and walks bits per row; candidates for Phase 6.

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
