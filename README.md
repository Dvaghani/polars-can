# polars-can

Decode raw CAN frames in a Polars DataFrame into physical signal values with a DBC file, as a native
Polars expression written in Rust.

## Install

```sh
pip install polars-can
```

Requires Python ≥ 3.11 and polars ≥ 2.2 (tested with polars 2.2.0).

## Example

```python
import polars as pl
import polars_can as pc

frames = pl.scan_parquet("log.parquet")  # columns: timestamp, id (integer), data (Binary)

abs_01 = (
    frames.with_columns(abs=pc.decode("data", id="id", dbc="vehicle.dbc", message="ABS_01"))
    .filter(pl.col("abs").is_not_null())  # keep the ABS_01 frames
    .select("timestamp", pl.col("abs").struct.unnest())
    .collect()
)
```

`pc.decode` returns a Struct column with one Float64 field per signal of the message, in DBC order.
Rows that are not the message are null. Other columns pass through untouched.

## Input contract

- **`id`**: any integer dtype. Flag bits follow SocketCAN `can_id`. Bit 31 (extended frame) is
  stripped before matching, so bare and flagged 29-bit IDs both match. Frames with bit 30 (RTR) or
  bit 29 (error frame) never match. A negative ID or one above 0xFFFFFFFF is an error.
- **`data`**: Binary. Convert other dtypes like this:
  - `List[UInt8]`: `pl.col("data").cast(pl.Binary)`
  - `Array[UInt8, n]`: `pl.col("data").cast(pl.List(pl.UInt8)).cast(pl.Binary)`
- **`is_extended`** (optional): a Boolean column. With it, a frame must match both the ID and the
  standard/extended kind. You need it to decode a message whose bare ID is shared by a standard and an
  extended message in the same DBC.
- **Payload length**: a payload too short for a signal makes that signal null. Bytes past the last
  signal are ignored.
- **Errors**: DBC and message problems raise as soon as `pc.decode(...)` is called. These include
  unknown message, invalid DBC, and unsupported features. Data problems (negative ID, a flag that
  disagrees with `is_extended`) raise on `collect`.

## Benchmark

`bench/bench_decode.py` generates a DBC of 20 messages × 10 signals, with mixed byte orders and
signedness and signals of 1–12 bits. Its random 8-byte frames are spread over those IDs, so every
frame belongs to a known message. Before timing, it checks that both sides give the same values
on 10,000 frames. It decodes all 20 messages, one `select` per
message, each producing a full-length Struct column. The comparison is a cantools per-frame loop
that builds the same columns.

| frames | polars-can (frames/s) | cantools (frames/s) | speedup |
|---|---|---|---|
| 1,000,000 | 2,872,218 | 59,028 | 49× |
| 10,000,000 | 2,433,894 | 59,028 (scaled from 1M) | 41× |

Machine: Intel Core i5-10500H (6 cores, 12 threads), 15 GiB RAM, Fedora Linux 45. Software: polars
2.2.0, cantools 45.3.1, Python 3.15. cantools was measured on 1M frames and scaled linearly for 10M.

To reproduce:

```sh
uv run maturin develop --release && uv run --no-sync python bench/bench_decode.py
```

## Limitations (v0.1)

- **Supported signals**: classic CAN (≤ 8 bytes), non-multiplexed integer signals, Intel and
  Motorola byte order, signed and unsigned. The physical value is raw × factor + offset.
- **Float64 output**: raw values above 2^53, such as 64-bit counters, lose precision.
- **Unsupported features raise**: requesting a message with multiplexed signals, IEEE float signals
  (`SIG_VALTYPE_`), more than 8 bytes, or a signal that does not fit the message raises an error.
  Other messages in the same DBC still decode.
- **Shared bare IDs**: without `is_extended`, a standard and an extended frame with the same bare ID
  cannot be told apart.
- **DBC parser**: DBCs are parsed with [can-dbc](https://github.com/oxibus/can-dbc), which fails on a few
  valid files (e.g. hexadecimal multiplexer switch values). The error then names the file and says
  can-dbc failed.

Out of scope for v0.1:
- multiplexing, CAN FD, IEEE float signals, value tables/enums
- encoding
- reading BLF/ASC/MF4 files
- J1939, ARXML
- live bus access
- min/max clamping, unit conversion

## How it is tested

- **Oracle tests**: [hypothesis](https://hypothesis.readthedocs.io) generates random signal layouts
  and payloads, and every value is compared with [cantools](https://github.com/cantools/cantools)
  at a relative tolerance of 1e-9. This covers single signals of every length from 1 to 64 bits,
  both byte orders, signed and unsigned, messages with 2–6 signals, and short payloads.
- **Golden files**: two DBCs from [opendbc](https://github.com/commaai/opendbc) (MIT), each with a
  random log of 1,000 frames, decoded by cantools and stored as Parquet (`tests/fixtures/`).
- **Unit tests**: Rust unit tests for bit extraction and DBC checks, and Python tests for every row
  rule above.

## License

Licensed under either of [MIT](https://github.com/Dvaghani/polars-can/blob/main/LICENSE-MIT) or
[Apache-2.0](https://github.com/Dvaghani/polars-can/blob/main/LICENSE-APACHE), at your option.
