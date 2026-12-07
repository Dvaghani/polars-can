from pathlib import Path

import polars as pl
from polars.plugins import register_plugin_function

_LIB = Path(__file__).parent


def _payload_len(data: str | pl.Expr) -> pl.Expr:
    """Byte length of each payload. Placeholder proving the plugin pipeline; deleted in Phase 4."""
    return register_plugin_function(
        plugin_path=_LIB,
        function_name="_payload_len",
        args=data,
        is_elementwise=True,
    )
