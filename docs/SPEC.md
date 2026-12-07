# polars-can — SPEC

## Mission
Decode raw CAN frames stored in a Polars DataFrame into physical signal values using a DBC file,
as a native Polars expression implemented in Rust. Decoding a 10M-frame log should not be the bottleneck.

## Users
- Primary: engineers analysing vehicle and HiL logs in Python (Parquet data lakes, CI test evaluation).
  They drive the LazyFrame focus and the 10M-frame performance target.
- Secondary: student racing teams, robotics, fleet telematics.

## Scope (v0.1)
Classic CAN, one DBC message per `pc.decode` call, non-multiplexed integer signals,
Intel (little-endian) and Motorola (big-endian) byte order, signed and unsigned,
physical value = raw × factor + offset.

## Input contract
A DataFrame or LazyFrame with these columns (names are free, they are passed to `pc.decode`):
- `id`: any integer dtype, cast to UInt32. The full UInt32 range is accepted; only a negative value is
  an error on collect. Flag bits follow SocketCAN `can_id` (`linux/can.h`):
  - bit 31 (0x80000000, `CAN_EFF_FLAG`): extended frame. Stripped before matching, from the column and
    from the DBC, so both log export styles (bare 29-bit ID or flagged ID) match.
  - bit 30 (0x40000000, `CAN_RTR_FLAG`, remote frame) or bit 29 (0x20000000, `CAN_ERR_FLAG`, error frame):
    the row carries no signal data and never matches → null struct.
  - A non-integer dtype is an error that names the dtype.
- `is_extended` (optional): Boolean, true for 29-bit frames. See "Extended IDs".
- `data`: Binary payload. Any other dtype is an error that names the dtype and gives the conversion:
  - `List[UInt8]` → `pl.col("data").cast(pl.Binary)`
  - `Array[UInt8, n]` → `pl.col("data").cast(pl.List(pl.UInt8)).cast(pl.Binary)`
  (both verified on polars 2.2.0, 10M rows in < 0.1 s.)
- Other columns (timestamp, channel, …) pass through untouched.

## Extended IDs
- Without `is_extended`: match on the bare ID (flag stripped on both sides).
- With `is_extended`: match on (bare ID, is_extended) exactly against (bare DBC ID, DBC extended flag).
  If an `id` value carries the 0x80000000 flag, it must agree with `is_extended`, else error on collect
  naming the CAN ID (hex).
- A standard and an extended message with the same bare ID in one DBC is never a load error.
  Only `pc.decode` of such a colliding message without `is_extended` raises an error that names both
  messages and tells the user to pass `is_extended`.

## API
```python
pc.decode(
    data: str | pl.Expr,
    *,
    id: str | pl.Expr,
    dbc: str | Path,
    message: str,
    is_extended: str | pl.Expr | None = None,
) -> pl.Expr
```
- `message` is the message name as written in the DBC.
- Returns a Struct column with one field per signal of `message`, named after the signal, in DBC order.
- Every field is Float64.

## Row-level behavior
| Row | Result |
|---|---|
| `id` matches `message` | Struct with one value per signal |
| Payload too short for a signal | That signal is null; the other signals still decode |
| Payload longer than needed | Bytes past the last signal are ignored |
| `id` does not match `message` | Null struct |
| `id` or `data` is null | Null struct |
| `is_extended` given and null | Null struct |
| `id` has bit 30 (RTR) or bit 29 (error frame) set, flagged extended or not | Null struct |

Phase 4 tests cover every row, including an RTR frame, an error frame, an extended RTR frame
(0xC0000000 | id) and a null `is_extended`.

## DBC loading and errors
- Any valid real-world DBC loads, including files with multiplexed messages, CAN FD messages,
  IEEE float signals and standard/extended ID collisions. Only the requested message is checked.
- Invalid DBC syntax → Python exception naming the file and the problem.
- `message` not in the DBC → exception naming the message and the file.
- The requested message uses an unsupported feature → exception naming the message, the signal,
  the CAN ID (hex) and the feature. Unsupported in v0.1:
  multiplexed signals (multiplexor or multiplexed), IEEE float signals (`SIG_VALTYPE_`),
  message length > 8 bytes (CAN FD), a signal that does not fit the message length.
- Never return wrong values: anything we cannot decode exactly is an error, not a guess.
- DBC and message errors are raised as early as possible: when the expression is built
  (`pc.decode(...)` call), at the latest on `collect`. Data errors (negative `id`, flag disagreeing with
  `is_extended`) are raised on `collect`.
- Error messages follow `docs/taste.md`.

## Correctness
- Physical values match cantools for every supported signal (relative tolerance 1e-9).
- Float64 semantics: the result is the Float64 value of raw × factor + offset. cantools returns a Python
  int when factor and offset are integers. The oracle compares against `float(cantools_value)` with the same
  1e-9 tolerance. This is exact for |value| ≤ 2^53 and the documented behavior above it (never loosened).
- Short payloads are cross-checked against cantools' truncated decoding (check which option the pinned
  cantools version offers, e.g. `allow_truncated=True`, before relying on it).
- Where we disagree with cantools, the DBC definition decides, and the case gets its own test.

## Known limitations (v0.1)
- Float64 output: raw values above 2^53 (e.g. 64-bit counters) lose precision.
  Integer output for integer-scaled signals is in `docs/inbox.md` for v0.2.
- Without `is_extended`, a standard and an extended frame with the same bare ID are indistinguishable.

## Non-goals for v0.1
Multiplexed signals, IEEE float signals, CAN FD, value tables/enums, encoding, reading BLF/ASC/MF4 files,
J1939, ARXML, live bus access, GUI. No clamping or validation against DBC min/max. No unit conversion.

## Performance target
At least 20× faster than a cantools per-frame decode loop on 10M frames on a laptop.
Confirm or revise after the Phase 6 benchmark.

## License
MIT OR Apache-2.0 (see `docs/decisions.md` D-001).

## Roadmap
- v0.1 decode classic CAN
- v0.2 multiplexing, CAN FD, IEEE float signals, value tables → Categorical
- v0.3 `scan_blf`, `scan_asc`, `scan_candump`
- v0.4 J1939, helpers to align signals that arrive at different rates

## Open questions (Phase 2)
- DBC parser crate: dbc-rs or can-dbc. It must load DBCs with multiplexing, CAN FD and `SIG_VALTYPE_`
  without failing, and expose each message's extended flag.
- How to parse each DBC once per process instead of once per batch.
- How to raise DBC/message errors when the expression is built (Python-side call into Rust at
  `pc.decode` time) rather than on `collect`.
