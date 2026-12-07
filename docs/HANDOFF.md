# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phases 1–2 committed (`0afbf3c`); CI green on GitHub. Plugin skeleton loads in Python polars 2.2.0.
- Placeholder `pc._payload_len` still in `src/expr.rs` (delete in Phase 4). No decode code yet.
- Phase 3 plan written and verified against cantools, **not yet approved**. No Phase 3 code written.

## Done last session
- Phase 3 plan (below) and its API recorded as D-021 (proposed) in `docs/decisions.md`.
- All 23 planned expected values cross-checked with cantools 45.3.1 (`scaling=False`): 23/23 match.

## Next step (one concrete task)
Get the human's OK on the Phase 3 plan below, then `/implement` Phase 3 (PROMPTS.md): write the tests with
stub bodies, show `cargo test` failing for the right reason, show the tests, wait for OK, then implement.
- Files: `src/decode/mod.rs` (new: functions + all tests), `src/lib.rs` (`pub mod decode;` — public so
  clippy's dead_code doesn't fire before Phase 4 uses it), `docs/HANDOFF.md`.
- API (D-021): `extract_raw(payload, start_bit: u16, length: u8, ByteOrder, signed) -> Option<Raw>`,
  `physical(Raw, factor, offset) -> f64`. Plain per-bit loop; `payload.get(byte)?` gives None when short.
- Tests (DBC notation `start|len@order±`, payload hex → expected; each gets a hand-calc comment):
  - Intel: `0|16@1+` 34 12 → 4660; `4|8@1+` 34 12 → 35 (crossing); `7|1@1+` 80 → 1;
    `63|1@1+` 00×7 80 → 1; `0|64@1+` 0123456789ABCDEF → 0xEFCDAB8967452301; FF×8 → u64::MAX;
    `0|8@1-` 80 → −128, 7F → 127; `4|12@1-` 00 80 → −2048, F0 7F → 2047; `0|64@1-` → i64::MIN/MAX.
  - Motorola: `7|16@0+` 12 34 → 4660; `3|8@0+` 0A B0 → 171; `0|2@0+` 01 80 → 3; `0|1`,`7|1`,`63|1`@0+ → 1;
    `7|64@0+` 0123456789ABCDEF → 0x0123456789ABCDEF; `7|16@0-` 80 00 → −32768, 7F FF → 32767;
    `7|64@0-` 80 00… → i64::MIN, 7F FF… → i64::MAX.
  - None: short payloads (intel `8|8` on 1 byte, motorola `7|16` on 1 byte, intel `0|16` on 1 byte,
    `0|1` on empty), motorola `56|8@0+` on 8 bytes (runs into byte 8), length 0 and 65.
  - `physical`: Unsigned(100), 0.5, −40 → 10.0; Signed(−128), 0.25, 0 → −32.0; Unsigned(u64::MAX), 1, 0 → 2^64.
- Out of scope: can-dbc, Polars glue, DBC validation, `id` flag rules, performance.

## Carry into Phase 4
- Read raw `BO_` IDs ourselves (tiny tested parser); they win over can-dbc's u16 wrap (D-014). Unflagged
  ID > 0x7FF → extended (D-015). Test: opendbc `vw_mqbevo.dbc` `BO_ 401604687 CAMERA_NEW_9: 8` = 0x17F0004F,
  which can-dbc turns into `Standard(0x004F)`.
- `VECTOR__INDEPENDENT_SIG_MSG` = `BO_ 3221225472` (0xC0000000) → can-dbc `Extended(0x0)`. DBC IDs with
  bit 30 or 29 set are not real frames: reject or skip; test it.
- `id` column per D-019: tests for RTR, error frame, extended RTR (0xC0000000 | id), null `is_extended`.
- Validate the requested message ourselves: length 1–64, fits the message length, start bit in range.
- can-dbc parse errors say the parse failed in can-dbc (D-016), e.g. hex mux values (can-dbc#90).
- Build-time errors likely need a `#[pymodule]` fn; `output_type_func_with_kwargs` runs at schema time.

## Open questions for the human
- Approve the Phase 3 plan / D-021 (single file `src/decode/mod.rs`, `pub mod decode`, `Raw` enum)?

## Gotchas learned
- `cargo` isn't on the agent shell PATH; `check.sh`/`format.sh` source `~/.cargo/env`. Ad hoc:
  `PATH="$HOME/.cargo/bin:$PATH" cargo …`.
- `pola-rs/pyo3-polars` is archived; source and examples live in `pola-rs/polars` under `pyo3-polars/`.
- `#[polars_expr]` nests the original fn inside the FFI wrapper; unit-test a plain fn instead.
- Harmless noise: "failed to get allocator capsule" (cargo test), maturin "missing PyInit__polars_can".
- `uv run` never rebuilds Rust; run `uv run maturin develop` after Rust changes (`check.sh` does).
- polars 2.2.0: `Array[UInt8, n].cast(pl.Binary)` fails; cast to `pl.List(pl.UInt8)` first.
- Cross-check bit math with cantools quickly: build a DBC string, `load_string(..., strict=False)`,
  `decode_message(id, data, scaling=False, decode_choices=False)`.
