"""Row-level behavior of `pc.decode` on collect (SPEC "Row-level behavior", "Extended IDs").

Expected values are hand-calculated and cross-checked with cantools 45.3.1.
"""

import os
import re
from pathlib import Path

import polars as pl
import pytest

import polars_can as pc

HEADER = 'VERSION ""\n\nNS_ :\n\nBS_:\n\nBU_: X\n\n'

# ABS: 416 = 0x1A0, standard. Engine: 2566844672 = 0x80000000 | 0x18FEF100, extended.
VEHICLE = (
    "BO_ 416 ABS: 8 X\n"
    ' SG_ Speed : 0|16@1+ (0.01,0) [0|0] "" X\n'
    ' SG_ Temp : 23|8@0- (0.5,-40) [0|0] "" X\n'
    ' SG_ Counter : 56|8@1+ (1,0) [0|0] "" X\n\n'
    "BO_ 2566844672 Engine: 8 X\n"
    ' SG_ Rpm : 24|16@1+ (0.125,0) [0|0] "" X\n\n'
    "BO_ 16 Tiny: 1 X\n"
    ' SG_ Level : 0|8@1+ (1,0) [0|0] "" X\n'
)

# Speed: bytes 0..1 Intel = 0x2710 = 10000 -> 10000 * 0.01 = 100.0
# Temp: byte 2 = 0xF6 = 246 -> signed -10 -> -10 * 0.5 - 40 = -45.0
# Counter: byte 7 = 5 -> 5.0
ABS_PAYLOAD = bytes([0x10, 0x27, 0xF6, 0, 0, 0, 0, 0x05])
ABS_VALUES = {"Speed": 100.0, "Temp": -45.0, "Counter": 5.0}

# Rpm: bytes 3..4 Intel = 0x1F40 = 8000 -> 8000 * 0.125 = 1000.0
ENGINE_PAYLOAD = bytes([0, 0, 0, 0x40, 0x1F, 0, 0, 0])

# 79 = 0x4F standard; 2147483727 = 0x8000004F = extended 0x4F.
# A: 7 -> 7.0; B: 7 * 2 + 1 = 15.0
COLLIDING = (
    'BO_ 79 Std: 8 X\n SG_ A : 0|8@1+ (1,0) [0|0] "" X\n\n'
    'BO_ 2147483727 Ext: 8 X\n SG_ B : 0|8@1+ (2,1) [0|0] "" X\n'
)
SEVENS = bytes([7] * 8)


@pytest.fixture
def vehicle(tmp_path: Path) -> Path:
    path = tmp_path / "vehicle.dbc"
    path.write_text(HEADER + VEHICLE)
    return path


@pytest.fixture
def colliding(tmp_path: Path) -> Path:
    path = tmp_path / "colliding.dbc"
    path.write_text(HEADER + COLLIDING)
    return path


def frames(ids: list[int | None], data: list[bytes | None]) -> pl.DataFrame:
    return pl.DataFrame(
        {"id": ids, "data": data}, schema={"id": pl.UInt32, "data": pl.Binary}
    )


def decode_abs(df: pl.DataFrame, dbc: Path) -> list[dict[str, float | None] | None]:
    out = df.select(pc.decode("data", id="id", dbc=dbc, message="ABS"))
    return out["data"].to_list()


def test_matching_row_decodes_every_signal(vehicle: Path) -> None:
    df = frames([0x1A0], [ABS_PAYLOAD])

    assert decode_abs(df, vehicle) == [ABS_VALUES]


def test_output_is_a_struct_of_float64_fields_in_dbc_order(vehicle: Path) -> None:
    df = frames([0x1A0], [ABS_PAYLOAD])

    out = df.select(pc.decode("data", id="id", dbc=vehicle, message="ABS"))

    assert out.schema == pl.Schema(
        {
            "data": pl.Struct(
                {"Speed": pl.Float64, "Temp": pl.Float64, "Counter": pl.Float64}
            )
        }
    )


def test_payload_too_short_for_a_signal_makes_only_that_signal_null(
    vehicle: Path,
) -> None:
    # 4 bytes: Speed (bytes 0..1) and Temp (byte 2) fit, Counter (byte 7) does not.
    df = frames([0x1A0], [ABS_PAYLOAD[:4]])

    assert decode_abs(df, vehicle) == [{"Speed": 100.0, "Temp": -45.0, "Counter": None}]


def test_bytes_past_the_last_signal_are_ignored(vehicle: Path) -> None:
    df = frames([0x1A0], [ABS_PAYLOAD + b"\xff\xff"])

    assert decode_abs(df, vehicle) == [ABS_VALUES]


def test_row_with_other_id_is_a_null_struct(vehicle: Path) -> None:
    df = frames([0x1A1, 0x1A0], [ABS_PAYLOAD, ABS_PAYLOAD])

    assert decode_abs(df, vehicle) == [None, ABS_VALUES]


def test_null_id_or_null_data_is_a_null_struct(vehicle: Path) -> None:
    df = frames([None, 0x1A0], [ABS_PAYLOAD, None])

    assert decode_abs(df, vehicle) == [None, None]


@pytest.mark.parametrize(
    "can_id",
    [
        0x4000_0000 | 0x1A0,  # RTR frame
        0x2000_0000 | 0x1A0,  # error frame
        0xC000_0000 | 0x1A0,  # extended RTR frame
    ],
    ids=["rtr", "error", "extended-rtr"],
)
def test_rtr_and_error_frames_are_null_structs(vehicle: Path, can_id: int) -> None:
    df = frames([can_id], [ABS_PAYLOAD])

    assert decode_abs(df, vehicle) == [None]


@pytest.mark.parametrize(
    "can_id", [0x18FE_F100, 0x8000_0000 | 0x18FE_F100], ids=["bare", "flagged"]
)
def test_extended_message_matches_bare_and_flagged_id(
    vehicle: Path, can_id: int
) -> None:
    df = frames([can_id], [ENGINE_PAYLOAD])

    out = df.select(pc.decode("data", id="id", dbc=vehicle, message="Engine"))

    assert out["data"].to_list() == [{"Rpm": 1000.0}]


def test_is_extended_tells_colliding_messages_apart(colliding: Path) -> None:
    df = pl.DataFrame(
        {
            "id": [0x4F, 0x4F, 0x8000_004F],
            "data": [SEVENS] * 3,
            "ext": [False, True, True],
        }
    )

    out = df.select(
        std=pc.decode("data", id="id", dbc=colliding, message="Std", is_extended="ext"),
        ext=pc.decode("data", id="id", dbc=colliding, message="Ext", is_extended="ext"),
    )

    assert out["std"].to_list() == [{"A": 7.0}, None, None]
    assert out["ext"].to_list() == [None, {"B": 15.0}, {"B": 15.0}]


def test_null_is_extended_is_a_null_struct(colliding: Path) -> None:
    df = pl.DataFrame(
        {"id": [0x4F], "data": [SEVENS], "ext": [None]},
        schema={"id": pl.UInt32, "data": pl.Binary, "ext": pl.Boolean},
    )

    out = df.select(
        pc.decode("data", id="id", dbc=colliding, message="Std", is_extended="ext")
    )

    assert out["data"].to_list() == [None]


def test_extended_flag_disagreeing_with_is_extended_raises(colliding: Path) -> None:
    df = pl.DataFrame({"id": [0x8000_004F], "data": [SEVENS], "ext": [False]})

    expr = pc.decode("data", id="id", dbc=colliding, message="Std", is_extended="ext")
    with pytest.raises(
        pl.exceptions.ComputeError,
        match=re.escape(
            "message 'Std' (0x4F): id 0x8000004F has the extended flag (bit 31) set "
            "but is_extended is false"
        ),
    ):
        df.select(expr)


def test_negative_id_raises(vehicle: Path) -> None:
    df = pl.DataFrame({"id": [0x1A0, -1], "data": [ABS_PAYLOAD] * 2})

    with pytest.raises(
        pl.exceptions.ComputeError,
        match=re.escape(
            "message 'ABS' (0x1A0): column 'id' has negative value -1; CAN IDs are unsigned"
        ),
    ):
        df.select(pc.decode("data", id="id", dbc=vehicle, message="ABS"))


INTEGER_DTYPES = [pl.Int8, pl.Int16, pl.Int32, pl.Int64, pl.Int128]
INTEGER_DTYPES += [pl.UInt8, pl.UInt16, pl.UInt32, pl.UInt64, pl.UInt128]


@pytest.mark.parametrize("dtype", INTEGER_DTYPES, ids=str)
def test_any_integer_id_dtype_is_accepted(vehicle: Path, dtype: pl.DataType) -> None:
    # Tiny: ID 16 = 0x10 fits every integer dtype; Level = byte 0 = 9 -> 9.0
    df = pl.DataFrame(
        {"id": [16], "data": [b"\x09"]}, schema={"id": dtype, "data": pl.Binary}
    )

    out = df.select(pc.decode("data", id="id", dbc=vehicle, message="Tiny"))

    assert out["data"].to_list() == [{"Level": 9.0}]


def test_non_integer_id_raises_naming_the_dtype(vehicle: Path) -> None:
    df = pl.DataFrame({"id": ["0x1A0"], "data": [ABS_PAYLOAD]})

    with pytest.raises(
        pl.exceptions.ComputeError,
        match=re.escape("message 'ABS' (0x1A0): column 'id' is str, not an integer"),
    ):
        df.select(pc.decode("data", id="id", dbc=vehicle, message="ABS"))


def test_non_binary_data_raises_with_the_conversion(vehicle: Path) -> None:
    df = pl.DataFrame({"id": [0x1A0], "data": [list(ABS_PAYLOAD)]})

    expected = (
        "message 'ABS' (0x1A0): column 'data' is list[i64], not Binary. "
        'Convert List[UInt8] with pl.col("data").cast(pl.Binary), '
        'Array[UInt8, n] with pl.col("data").cast(pl.List(pl.UInt8)).cast(pl.Binary)'
    )
    with pytest.raises(pl.exceptions.ComputeError, match=re.escape(expected)):
        df.select(pc.decode("data", id="id", dbc=vehicle, message="ABS"))


def test_list_of_uint8_data_decodes_after_the_suggested_cast(vehicle: Path) -> None:
    df = pl.DataFrame(
        {"id": [0x1A0], "data": [list(ABS_PAYLOAD)]},
        schema={"id": pl.UInt32, "data": pl.List(pl.UInt8)},
    )

    out = df.select(
        pc.decode(pl.col("data").cast(pl.Binary), id="id", dbc=vehicle, message="ABS")
    )

    assert out["data"].to_list() == [ABS_VALUES]


def test_lazyframe_collect_keeps_other_columns(vehicle: Path) -> None:
    lf = pl.LazyFrame(
        {
            "t": [0.5, 1.5],
            "id": [0x1A0, 0x1A1],
            "data": [ABS_PAYLOAD, ABS_PAYLOAD],
            "channel": ["can0", "can1"],
        }
    )

    out = lf.with_columns(
        abs=pc.decode("data", id="id", dbc=vehicle, message="ABS")
    ).collect()

    assert out.columns == ["t", "id", "data", "channel", "abs"]
    assert out["t"].to_list() == [0.5, 1.5]
    assert out["channel"].to_list() == ["can0", "can1"]
    assert out["abs"].to_list() == [ABS_VALUES, None]


def test_chunked_input_decodes_every_chunk(vehicle: Path) -> None:
    parts = [
        frames([0x1A0], [ABS_PAYLOAD]),
        frames([0x1A1], [ABS_PAYLOAD]),
        frames([0x1A0], [ABS_PAYLOAD[:4]]),
    ]
    df = pl.concat(parts, rechunk=False)
    assert df.n_chunks() == 3

    assert decode_abs(df, vehicle) == [
        ABS_VALUES,
        None,
        {"Speed": 100.0, "Temp": -45.0, "Counter": None},
    ]


def test_columns_given_as_expressions(vehicle: Path) -> None:
    df = pl.DataFrame({"can_id": [0x1A0], "payload": [ABS_PAYLOAD]})

    out = df.select(
        pc.decode(pl.col("payload"), id=pl.col("can_id"), dbc=vehicle, message="ABS")
    )

    assert out["payload"].to_list() == [ABS_VALUES]


def test_dbc_signals_changed_after_build_raise_on_collect(vehicle: Path) -> None:
    expr = pc.decode("data", id="id", dbc=vehicle, message="ABS")
    before = vehicle.stat()
    vehicle.write_text(HEADER + VEHICLE.replace("Counter", "Count"))
    os.utime(vehicle, ns=(before.st_atime_ns, before.st_mtime_ns + 1_000_000_000))

    with pytest.raises(
        pl.exceptions.ComputeError,
        match=re.escape(f"DBC file changed during the query: {vehicle}"),
    ):
        frames([0x1A0], [ABS_PAYLOAD]).select(expr)


def test_id_above_32_bits_raises(vehicle: Path) -> None:
    df = pl.DataFrame(
        {"id": [2**32], "data": [ABS_PAYLOAD]},
        schema={"id": pl.UInt64, "data": pl.Binary},
    )

    with pytest.raises(
        pl.exceptions.ComputeError,
        match=re.escape(
            "message 'ABS' (0x1A0): column 'id' has a value above 0xFFFFFFFF; "
            "CAN IDs fit in 32 bits"
        ),
    ):
        df.select(pc.decode("data", id="id", dbc=vehicle, message="ABS"))


def test_literal_id_raises(vehicle: Path) -> None:
    df = frames([0x1A0, 0x1A0], [ABS_PAYLOAD, ABS_PAYLOAD])

    with pytest.raises(
        pl.exceptions.ComputeError,
        match=re.escape(
            "message 'ABS' (0x1A0): data has 2 rows but id has 1; "
            "pass columns of the same length, not literals"
        ),
    ):
        df.select(pc.decode("data", id=pl.lit(0x1A0), dbc=vehicle, message="ABS"))


def test_chunked_input_with_is_extended_keeps_rows_aligned(colliding: Path) -> None:
    schema = {"id": pl.UInt32, "data": pl.Binary, "ext": pl.Boolean}
    parts = [
        pl.DataFrame(
            {"id": [0x4F, None], "data": [SEVENS] * 2, "ext": [False, False]},
            schema=schema,
        ),
        pl.DataFrame(
            {
                "id": [0x4F, 0x4F, 0x4F],
                "data": [SEVENS] * 3,
                "ext": [None, True, False],
            },
            schema=schema,
        ),
    ]
    df = pl.concat(parts, rechunk=False)

    out = df.select(
        pc.decode("data", id="id", dbc=colliding, message="Std", is_extended="ext")
    )

    assert out["data"].to_list() == [{"A": 7.0}, None, None, None, {"A": 7.0}]
