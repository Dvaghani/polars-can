import polars as pl

import polars_can as pc


def test_payload_len_runs_through_the_plugin_on_a_lazyframe() -> None:
    lf = pl.LazyFrame({"data": [b"\x01\x02", b"", None]}, schema={"data": pl.Binary})

    out = lf.select(pc._payload_len("data")).collect()

    assert out.schema == pl.Schema({"data": pl.UInt32})
    assert out["data"].to_list() == [2, 0, None]
