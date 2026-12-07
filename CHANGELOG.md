# Changelog

## 0.1.0

First release.

- `pc.decode(data, *, id, dbc, message, is_extended=None)`: a Polars expression that decodes one DBC message into a
  Struct column with one Float64 field per signal, in DBC order. Rows of other messages are null.
- Classic CAN (≤ 8 bytes), non-multiplexed integer signals, Intel and Motorola byte order, signed and unsigned,
  physical value = raw × factor + offset.
- `id` follows SocketCAN `can_id`: the extended flag (bit 31) is stripped before matching; RTR and error frames never
  match. The optional `is_extended` column tells standard and extended messages with the same bare ID apart.
- DBC and message errors are raised when `pc.decode(...)` is called; each DBC is parsed once per process.
- About 40× faster than a cantools per-frame loop (see README).

Limitations: multiplexed signals, IEEE float signals and CAN FD messages raise an error. Float64 output loses
precision for raw values above 2^53. Without `is_extended`, a standard and an extended frame with the same bare ID
cannot be told apart. A few valid DBCs fail to parse in can-dbc (e.g. hexadecimal multiplexer switch values).
Tested with polars 2.2.0.
