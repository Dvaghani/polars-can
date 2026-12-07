# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phases 0–6 done and pushed. `pc.decode` decodes 41–49× faster than a cantools loop (D-012); README written.
- Tests: 80 Rust, 69 pytest (oracle vs cantools, opendbc golden files). Disk after Phase 6: `target/` 3.1 GB
  (release build cleaned), 8.0 GB free.

## Done last session
- Phase 0 (`9789cbf`), 4a (`8515f1e`), 4b (`bc3def9`), 5 (`6504faa`): CI green on each.
- Phase 6: `extract_raw` reads the spanned bytes as one integer (test vs the old bit walk); row loop iterates
  Arrow chunks and fills `Vec<f64>` + bitmaps; `bench/bench_decode.py` (checks both sides agree before timing);
  `README.md` with the benchmark table.

## Next step (one concrete task)
Phase 7 — packaging and CI for all platforms (docs/AUTOPILOT.md): license files, `pyproject.toml` metadata, wheel
platform list from polars 2.2.0's PyPI files (D-decision), `release.yml` (workflow_dispatch build + test,
tag publish via trusted publishing), CI test matrix (ubuntu/macos/windows × Python 3.11 + newest), CHANGELOG,
final whole-repo reviewer pass, then HANDOFF "v0.1.0 ready" with the human-only steps.
- README "License" section: link `LICENSE-MIT` / `LICENSE-APACHE` once they exist.
- SPEC "Open questions (Phase 2)" are answered by D-014, D-022, D-024: clean up in the final pass.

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
- Benchmark: `uv run maturin develop --release && uv run --no-sync python bench/bench_decode.py`, then
  `cargo clean --release`.
- `uv run` never rebuilds Rust; run `uv run maturin develop` after Rust changes (`check.sh` does).
- polars 2.2.0: `Array[UInt8, n].cast(pl.Binary)` fails; cast to `pl.List(pl.UInt8)` first.
- Cross-check bit math with cantools: DBC string → `load_string(..., strict=False)` →
  `decode_message(id, data, scaling=False, decode_choices=False)`.
