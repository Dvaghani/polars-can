# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phases 1–2 committed (`0afbf3c`); CI green. Plugin skeleton loads in Python polars 2.2.0.
- Phase 3 done (uncommitted): pure decode core in `src/decode/mod.rs`, 37 unit tests, `scripts/check.sh` green.
- Placeholder `pc._payload_len` still in `src/expr.rs` (delete in Phase 4). No Polars decode expression yet.

## Done last session
- `src/decode/mod.rs`: `ByteOrder`, `Raw`, `extract_raw`, `physical` (D-021). Tests written first, shown
  failing on stubs, approved by the human (incl. their two 3-byte cases), then implemented. Then, at the
  human's request: signed 1-bit tests (Intel + Motorola → -1) added; min/max and 3-byte tests renamed to
  state the result (names only).
- `scripts/hooks/stop_check.sh`: on failure, says to stop (not implement) while tests await approval.
- `src/lib.rs`: `pub mod decode;` (public so dead_code doesn't fire before Phase 4 uses it).
- `docs/decisions.md`: D-021 accepted; D-022 DBC cache and D-023 `serde` from the human's Phase 4 answers.

## Next step (one concrete task)
`/implement` Phase 4 (PROMPTS.md) with the answers below. Plan first, wait for OK (public API, deps, > 5 files).
- Signature exactly as SPEC, **including `is_extended`** (collision error, flag-vs-`is_extended` error,
  null `is_extended` → null struct). Deps approved: `can-dbc = "=10.0.0"` (D-014), `serde` + derive (D-023).
- `#[pymodule]` check function called by `pc.decode` raises DBC/message errors at build time. It calls the
  same Rust load + validate code as the expression (one code path, same cache).
- `pc.decode` resolves `dbc` to an absolute path in Python. Cache keyed by path, reused while mtime AND size
  are unchanged (D-022). The "rewritten DBC is picked up" test sets the new mtime with `os.utime`.
- Files: `Cargo.toml`/`.lock`, `src/dbc.rs` (new: load, cache, raw `BO_` IDs, validation), `src/expr.rs`
  (replace placeholder), `src/lib.rs`, `python/polars_can/__init__.py`, delete
  `tests/python/test_placeholder.py`, new `tests/python/test_decode.py`, docs.
- Pytest: happy path (hand-calc comments), unknown message (error at `pc.decode`, names message + file),
  wrong ID → null, LazyFrame + collect, other columns pass through, RTR / error frame / extended RTR → null,
  null `is_extended` → null, vw_mqbevo extended ID, short payload → that signal null, errors for negative
  id, non-Binary data, each unsupported feature, collision without `is_extended`, cache picks up rewrite.
  Rust tests for the `BO_` ID parser and the "fits the message" check.
- Details: raw `BO_` IDs (same order as can-dbc `messages`) win over can-dbc's u16 wrap (D-014); unflagged
  ID > 0x7FF → extended (D-015); test `BO_ 401604687 CAMERA_NEW_9: 8` = 0x17F0004F (can-dbc: `Standard(0x4F)`).
  `VECTOR__INDEPENDENT_SIG_MSG` = `BO_ 3221225472` (0xC0000000): DBC IDs with bit 30/29 set aren't real
  frames, requesting one is an error. Validate the requested message: size ≤ 8 bytes (reject CAN FD), no
  multiplexing, no float (`Dbc::extended_value_type_for_signal`), length 1–64, signal fits, start bit in
  range. can-dbc parse errors say can-dbc failed (D-016); entry `Dbc::try_from(&str)`. Struct output:
  `StructChunked::from_series` (polars-core 0.55.2).

## Open questions for the human
- None.

## Gotchas learned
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
