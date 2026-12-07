# Test fixtures

## `opendbc/`
Unmodified copies from [commaai/opendbc](https://github.com/commaai/opendbc), commit
`7ee5b97b6e8b6d456c2c257bf55ec481d99de42c`, directory `opendbc/dbc/`:

| File | Source URL |
|---|---|
| `toyota_prius_2010_pt.dbc` | https://github.com/commaai/opendbc/blob/7ee5b97b6e8b6d456c2c257bf55ec481d99de42c/opendbc/dbc/toyota_prius_2010_pt.dbc |
| `vw_mqb.dbc` | https://github.com/commaai/opendbc/blob/7ee5b97b6e8b6d456c2c257bf55ec481d99de42c/opendbc/dbc/vw_mqb.dbc |

License: MIT, Copyright (c) 2020, Comma.ai, Inc. The full text is in `opendbc/LICENSE`.

## `golden/`
`<dbc name>.parquet`: 1,000 random frames (seed 2026) and cantools 45.3.1's decoding of every message that
`pc.decode` accepts: 25 of 26 Prius messages and 101 of 113 `vw_mqb` messages. The others have no signals (12)
or are multiplexed (2: `PLA_01`, `VIN_01`). Regenerate with `uv run python tests/fixtures/make_golden.py`; the output is deterministic.
