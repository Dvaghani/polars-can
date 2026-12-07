from pathlib import Path

import polars as pl
from polars.plugins import register_plugin_function

from polars_can._polars_can import check_message

_LIB = Path(__file__).parent


def decode(
    data: str | pl.Expr,
    *,
    id: str | pl.Expr,
    dbc: str | Path,
    message: str,
    is_extended: str | pl.Expr | None = None,
) -> pl.Expr:
    """Decode CAN frames of `message` into a Struct with one Float64 field per signal.

    DBC and message problems raise here, before any collect: FileNotFoundError for a missing
    DBC file, ValueError for anything the DBC or message makes impossible to decode.
    """
    path = str(Path(dbc).resolve(strict=True))
    check_message(path, message, is_extended is not None)
    args = [data, id] if is_extended is None else [data, id, is_extended]
    return register_plugin_function(
        plugin_path=_LIB,
        function_name="decode",
        args=args,
        kwargs={"dbc": path, "message": message},
        is_elementwise=True,
    )


def _payload_len(data: str | pl.Expr) -> pl.Expr:
    """Byte length of each payload. Placeholder proving the plugin pipeline; deleted in Phase 4."""
    return register_plugin_function(
        plugin_path=_LIB,
        function_name="_payload_len",
        args=data,
        is_elementwise=True,
    )
