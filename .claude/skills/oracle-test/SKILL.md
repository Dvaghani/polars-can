---
name: oracle-test
description: How to add property-based tests that cross-check polars-can decoding against cantools with hypothesis. Use when adding or changing any decoding behavior, or when asked for oracle, property or cross-check tests.
---

# Oracle tests against cantools

cantools is the reference decoder (D-003 in `docs/decisions.md`). Property tests generate random valid
signal layouts and payloads, decode with both libraries, and compare.

## Rules
- Generate layouts through cantools objects and export DBC text with `db.as_dbc_string()`.
  Do not hand-write DBC strings in generators.
- Let cantools reject invalid layouts (`strict=True`) and discard those examples with `assume`.
  Do not reimplement the validity rules in the test.
- Write each generated DBC to a unique file name (uuid). polars-can caches DBCs by path, mtime and size,
  so reusing one path within the same second can hit a stale cache.
- Decode many payloads per layout in one DataFrame. This also exercises the batch path.
- Tolerance: `pytest.approx(expected, rel=1e-9)`. Never loosen it. A disagreement is a finding:
  report it with the minimal failing layout and payload that hypothesis printed.
- Turn every disagreement you find into a separate, named regression test with fixed values.

## Template
Check the installed cantools version's `Signal`, `Message` and conversion signatures before using this.
They have changed between versions.

```python
import tempfile
import uuid
from pathlib import Path

import cantools
import polars as pl
import pytest
from hypothesis import assume, given, settings
from hypothesis import strategies as st

import polars_can as pc

FRAME_ID = 0x100
TMP = Path(tempfile.mkdtemp())


@st.composite
def layouts(draw):
    return {
        "start": draw(st.integers(0, 63)),
        "length": draw(st.integers(1, 64)),
        "byte_order": draw(st.sampled_from(["little_endian", "big_endian"])),
        "is_signed": draw(st.booleans()),
        "scale": draw(st.sampled_from([1, 0.1, 0.25, 2, -1, 1e-3])),
        "offset": draw(st.sampled_from([0, -40, 100.5])),
    }


def build_db(layout):
    from cantools.database.conversion import BaseConversion

    signal = cantools.database.can.Signal(
        name="S",
        start=layout["start"],
        length=layout["length"],
        byte_order=layout["byte_order"],
        is_signed=layout["is_signed"],
        conversion=BaseConversion.factory(scale=layout["scale"], offset=layout["offset"]),
    )
    try:
        message = cantools.database.can.Message(
            frame_id=FRAME_ID, name="M", length=8, signals=[signal], strict=True
        )
    except Exception:
        return None
    return cantools.database.can.Database(messages=[message])


@settings(max_examples=300, deadline=None)
@given(layout=layouts(), payloads=st.lists(st.binary(min_size=8, max_size=8), min_size=1, max_size=50))
def test_single_signal_matches_cantools(layout, payloads):
    db = build_db(layout)
    assume(db is not None)
    dbc_path = TMP / f"{uuid.uuid4().hex}.dbc"
    dbc_path.write_text(db.as_dbc_string())

    message = db.get_message_by_name("M")
    expected = [message.decode(p, decode_choices=False)["S"] for p in payloads]

    df = pl.DataFrame({"id": [FRAME_ID] * len(payloads), "data": payloads},
                      schema={"id": pl.UInt32, "data": pl.Binary})
    actual = df.select(pc.decode("data", id="id", dbc=dbc_path, message="M")
                       .struct.field("S"))["S"].to_list()

    assert actual == pytest.approx(expected, rel=1e-9)
```

## Also add
- A test that rows with a different ID decode to null.
- A golden-file test: a public DBC plus a small log in `tests/fixtures/`, with the expected output checked in.
