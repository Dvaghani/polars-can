# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phases 0–4a done and pushed: debug builds shrunk (D-025), DBC side verified (72 Rust tests, 24 pytest).
- `pc.decode(data, *, id, dbc, message, is_extended=None)` exists: DBC/message errors raise at build time,
  `collect_schema()` gives the Struct of Float64 fields, but collecting errors ("not implemented yet (Phase 4b)").
- Placeholder `pc._payload_len` still in `src/expr.rs` (delete in 4b).
- Disk after 4a: `target/` 2.1 GB, 9.1 GB free.

## Done last session
- Phase 0: `[profile.dev]` line tables only, deps without debug info (D-025).
- Phase 4a verified: `scripts/check.sh` green, reviewer: no blocking findings. D-022 notes the shared `.so` cache.

## Next step (one concrete task)
Phase 4b (docs/AUTOPILOT.md: no approval wait).
- **4b — the expression.** Replace the stub body of `decode` in `src/expr.rs`: row matching, flag bits
  (D-019), `is_extended`, Struct output (`StructChunked::from_series`), delete the placeholder + `tests/python/test_placeholder.py`, and the
  remaining row tests: happy path (hand-calc comments), wrong ID → null, LazyFrame + collect, other columns
  pass through, RTR / error frame / extended RTR → null, null `is_extended` → null, short payload → that
  signal null, errors for negative id, non-Binary data, flag disagreeing with `is_extended`.
  Schema comes from the DBC at planning time; the body loads it again per batch. The body must check the
  message's signal names/order match the output schema, else error `DBC file changed during the query:
  <path>`. Test it; first check whether `collect` re-runs the output-type fn (then a rewrite between
  `collect_schema` and `collect` would not trigger it) and find a reliable trigger.
- Reviewer nit carried over: reject duplicate signal names in the requested message (error naming message,
  signal, ID) with a test; the Struct would otherwise get duplicate field names.
- Details: the body gets the checked message from `dbc::message(...)` (same cache): bare `id`, `extended`,
  and per signal `extract_raw` args + factor/offset for `physical`. `id` column rules: SPEC + D-019.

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
