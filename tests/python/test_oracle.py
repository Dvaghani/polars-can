"""Property tests: polars-can decodes exactly like cantools (SPEC "Correctness", D-003).

Layouts are built as cantools objects and checked by cantools with `strict=True`; the DBC text
comes from `db.as_dbc_string()`. Every DBC gets its own file name, so the path + mtime cache never
returns a stale parse.
"""

import tempfile
import uuid
from pathlib import Path

import cantools
import polars as pl
import pytest
from cantools.database.conversion import BaseConversion
from hypothesis import assume, given, settings
from hypothesis import strategies as st

import polars_can as pc

TMP = Path(tempfile.mkdtemp())
SCALES = [1, 0.1, 0.25, 2, -1, 1e-3]
OFFSETS = [0, -40, 100.5]
EDGE_LENGTHS = [1, 7, 8, 9, 31, 32, 33, 53, 54, 56, 63, 64]


@st.composite
def signals(
    draw: st.DrawFn, name: str, max_length: int
) -> cantools.database.can.Signal:
    """A signal whose start bit is drawn so the signal fits 8 bytes; cantools still checks it."""
    length = draw(
        st.one_of(
            st.integers(1, max_length),
            st.sampled_from([n for n in EDGE_LENGTHS if n <= max_length]),
        )
    )
    byte_order = draw(st.sampled_from(["little_endian", "big_endian"]))
    # Position of the signal's first bit in its own byte order's bit sequence: Intel reads
    # bits 0, 1, ..., 63; Motorola reads bit 7 of byte 0 down to bit 0 of byte 7.
    first = draw(st.integers(0, 64 - length))
    if byte_order == "little_endian":
        start = first
    else:
        start = first // 8 * 8 + 7 - first % 8
    return cantools.database.can.Signal(
        name=name,
        start=start,
        length=length,
        byte_order=byte_order,
        is_signed=draw(st.booleans()),
        conversion=BaseConversion.factory(
            scale=draw(st.sampled_from(SCALES)), offset=draw(st.sampled_from(OFFSETS))
        ),
    )


@st.composite
def frame_ids(draw: st.DrawFn) -> tuple[int, bool]:
    extended = draw(st.booleans())
    return draw(st.integers(0, 0x1FFF_FFFF if extended else 0x7FF)), extended


def message(
    frame_id: tuple[int, bool], sigs: list[cantools.database.can.Signal]
) -> cantools.database.can.Message | None:
    """The message, or None if cantools (strict=True) rejects the layout."""
    try:
        return cantools.database.can.Message(
            frame_id=frame_id[0],
            name="M",
            length=8,
            signals=sigs,
            is_extended_frame=frame_id[1],
            strict=True,
        )
    except cantools.database.errors.Error:
        return None


@st.composite
def messages(
    draw: st.DrawFn, min_signals: int, max_signals: int, max_length: int = 64
) -> cantools.database.can.Message:
    """A message with min_signals..max_signals signals. A drawn signal is kept only if cantools
    still accepts the message with it (e.g. it may overlap another); each signal gets 3 tries."""
    frame_id = draw(frame_ids())
    target = draw(st.integers(min_signals, max_signals))
    accepted: list[cantools.database.can.Signal] = []
    for i in range(3 * target):
        if len(accepted) == target:
            break
        candidate = draw(signals(f"S{i}", max_length))
        if message(frame_id, [*accepted, candidate]) is not None:
            accepted.append(candidate)
    assume(len(accepted) >= min_signals)
    msg = message(frame_id, accepted)
    assert msg is not None
    return msg


def assert_matches_cantools(
    msg: cantools.database.can.Message, payloads: list[bytes], flagged: bool
) -> None:
    """Decodes `payloads` (plus one row with another ID, which must be null) with polars-can
    and compares every signal with cantools' `allow_truncated=True` decoding."""
    dbc = TMP / f"{uuid.uuid4().hex}.dbc"
    dbc.write_text(cantools.database.can.Database(messages=[msg]).as_dbc_string())
    can_id = msg.frame_id
    if msg.is_extended_frame and flagged:
        can_id |= 0x8000_0000
    df = pl.DataFrame(
        {
            "id": [can_id] * len(payloads) + [msg.frame_id ^ 1],
            "data": [*payloads, payloads[0]],
        },
        schema={"id": pl.UInt32, "data": pl.Binary},
    )
    *actual, other_id = df.select(pc.decode("data", id="id", dbc=dbc, message="M"))[
        "data"
    ].to_list()

    assert other_id is None
    for got, payload in zip(actual, payloads, strict=True):
        want = msg.decode(payload, decode_choices=False, allow_truncated=True)
        assert got is not None
        assert set(got) == {s.name for s in msg.signals}
        for name, value in got.items():
            if name not in want:
                assert value is None, name
            else:
                expected = float(want[name])
                assert value == pytest.approx(expected, rel=1e-9, abs=0), name


FULL_PAYLOADS = st.lists(st.binary(min_size=8, max_size=8), min_size=1, max_size=50)
SHORT_PAYLOADS = st.lists(st.binary(min_size=0, max_size=8), min_size=1, max_size=50)


@settings(max_examples=300, deadline=None)
@given(
    msg=messages(min_signals=1, max_signals=1),
    payloads=FULL_PAYLOADS,
    flagged=st.booleans(),
)
def test_single_signal_matches_cantools(
    msg: cantools.database.can.Message, payloads: list[bytes], flagged: bool
) -> None:
    assert_matches_cantools(msg, payloads, flagged)


@settings(max_examples=300, deadline=None)
@given(
    msg=messages(min_signals=2, max_signals=6, max_length=32),
    payloads=FULL_PAYLOADS,
    flagged=st.booleans(),
)
def test_multi_signal_message_matches_cantools(
    msg: cantools.database.can.Message, payloads: list[bytes], flagged: bool
) -> None:
    assert_matches_cantools(msg, payloads, flagged)


@settings(max_examples=300, deadline=None)
@given(
    msg=messages(min_signals=1, max_signals=6, max_length=32),
    payloads=SHORT_PAYLOADS,
    flagged=st.booleans(),
)
def test_short_payload_matches_cantools_truncated_decoding(
    msg: cantools.database.can.Message, payloads: list[bytes], flagged: bool
) -> None:
    assert_matches_cantools(msg, payloads, flagged)


PAYLOADS_64 = [
    bytes(8),
    bytes([0xFF] * 8),
    bytes([0x80] + [0] * 7),
    bytes([0] * 7 + [0x80]),
    bytes([0x01, 0x23, 0x45, 0x67, 0x89, 0xAB, 0xCD, 0xEF]),
]


@pytest.mark.parametrize("is_signed", [False, True], ids=["unsigned", "signed"])
@pytest.mark.parametrize(
    ("byte_order", "start"),
    [("little_endian", 0), ("big_endian", 7)],
    ids=["intel", "motorola"],
)
def test_64_bit_signal_matches_cantools(
    byte_order: str, start: int, is_signed: bool
) -> None:
    signal = cantools.database.can.Signal(
        name="S", start=start, length=64, byte_order=byte_order, is_signed=is_signed
    )
    msg = message((0x100, False), [signal])
    assert msg is not None

    assert_matches_cantools(msg, PAYLOADS_64, flagged=False)
