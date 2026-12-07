# polars-can — SPEC

> DRAFT. Confirm or change every item in the Phase 1 interview, then delete this line.

## Mission
Decode raw CAN frames stored in a Polars DataFrame into physical signal values using a DBC file,
as a native Polars expression implemented in Rust. Decoding a 10M-frame log should not be the bottleneck.

## Users
- Engineers analysing vehicle and HiL logs in Python (Parquet data lakes, CI test evaluation)
- Student racing teams, robotics, fleet telematics

## Input contract (v0.1)
A DataFrame or LazyFrame with:
- `id`: UInt32 arbitration ID (extended IDs without the 0x80000000 flag) — confirm
- `data`: Binary payload, 0–8 bytes (CAN FD up to 64 bytes comes in v0.2)
- Other columns (timestamp, channel) pass through untouched.

## API (v0.1)
```python
pc.decode(data: str | pl.Expr, *, id: str | pl.Expr, dbc: str | Path, message: str) -> pl.Expr
```
- Returns a Struct column with one field per signal of `message`.
- Rows whose `id` is not the message's ID → null.
- Field dtype: always Float64 in v0.1 — confirm.
- Payload too short for a signal → null for that signal, not an error — confirm.
- Invalid DBC, or a message name not in the DBC → Python exception that names the file and the problem.

## Correctness
Physical values match cantools for every valid DBC signal (relative tolerance 1e-9).
Where we disagree with cantools, the DBC definition decides, and the case gets its own test.

## Non-goals for v0.1
Multiplexed signals, CAN FD, value tables/enums, encoding, reading BLF/ASC/MF4 files, J1939, ARXML,
live bus access, GUI.

## Performance target
At least 20× faster than a cantools per-frame decode loop on 10M frames on a laptop. Confirm after the first benchmark.

## Roadmap
- v0.1 decode standard CAN
- v0.2 multiplexing, CAN FD, value tables → Categorical
- v0.3 `scan_blf`, `scan_asc`, `scan_candump`
- v0.4 J1939, helpers to align signals that arrive at different rates

## Open questions
- DBC parser crate: dbc-rs or can-dbc (decided in Phase 2)
- How to parse each DBC once per process instead of once per batch
- One Struct per message, or also a wide `pc.decode_all(df, dbc)` helper
