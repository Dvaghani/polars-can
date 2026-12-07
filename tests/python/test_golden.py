"""Golden files: opendbc DBCs and random logs decoded by cantools (`tests/fixtures/make_golden.py`)."""

from pathlib import Path

import polars as pl
import pytest
from polars.testing import assert_series_equal

import polars_can as pc

FIXTURES = Path(__file__).parents[1] / "fixtures"
GOLDEN = sorted((FIXTURES / "golden").glob("*.parquet"))


@pytest.mark.parametrize("golden", GOLDEN, ids=lambda path: path.stem)
def test_every_decodable_message_matches_cantools(golden: Path) -> None:
    expected = pl.read_parquet(golden)
    dbc = FIXTURES / "opendbc" / f"{golden.stem}.dbc"
    messages = [name for name in expected.columns if name not in ("id", "data")]

    actual = expected.select(
        pc.decode("data", id="id", dbc=dbc, message=name).alias(name)
        for name in messages
    )

    for name in messages:
        assert_series_equal(
            actual[name], expected[name], check_exact=False, rel_tol=1e-9, abs_tol=0
        )


def test_golden_files_exist() -> None:
    assert [path.stem for path in GOLDEN] == ["toyota_prius_2010_pt", "vw_mqb"]
