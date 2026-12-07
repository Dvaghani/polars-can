"""DBC and message problems raise when `pc.decode(...)` is called, before any collect."""

import os
import re
from pathlib import Path

import polars as pl
import pytest

import polars_can as pc

HEADER = 'VERSION ""\n\nNS_ :\n\nBS_:\n\nBU_: X\n\n'


def write_dbc(path: Path, body: str) -> Path:
    path.write_text(HEADER + body)
    return path


def build(dbc: str | Path, message: str, is_extended: str | None = None) -> pl.Expr:
    return pc.decode("data", id="id", dbc=dbc, message=message, is_extended=is_extended)


def test_valid_message_builds_an_expression(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc",
        'BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (0.01,0) [0|0] "" X\n',
    )

    assert isinstance(build(dbc, "ABS"), pl.Expr)


def test_unknown_message_raises_naming_message_and_file(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc", 'BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n'
    )

    with pytest.raises(
        ValueError, match=re.escape(f"message 'Nope' not found in {dbc}")
    ):
        build(dbc, "Nope")


def test_missing_file_raises_file_not_found(tmp_path: Path) -> None:
    with pytest.raises(FileNotFoundError):
        build(tmp_path / "missing.dbc", "ABS")


def test_multiplexed_signal_raises(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc",
        'BO_ 416 ABS: 8 X\n SG_ Mux M : 0|4@1+ (1,0) [0|0] "" X\n SG_ Speed m0 : 8|8@1+ (1,0) [0|0] "" X\n',
    )

    with pytest.raises(
        ValueError,
        match=re.escape("signal 'Mux' in message 'ABS' (0x1A0) is multiplexed"),
    ):
        build(dbc, "ABS")


def test_float_signal_raises(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc",
        'BO_ 416 ABS: 8 X\n SG_ Speed : 0|32@1- (1,0) [0|0] "" X\n\nSIG_VALTYPE_ 416 Speed : 1;\n',
    )

    with pytest.raises(
        ValueError,
        match=re.escape("signal 'Speed' in message 'ABS' (0x1A0) is an IEEE float"),
    ):
        build(dbc, "ABS")


def test_can_fd_message_raises(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc", 'BO_ 416 ABS: 64 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n'
    )

    with pytest.raises(
        ValueError, match=re.escape("message 'ABS' (0x1A0) is 64 bytes long")
    ):
        build(dbc, "ABS")


def test_signal_not_fitting_the_message_raises(tmp_path: Path) -> None:
    # 60|16@1+ needs bits 60..75; an 8-byte message has bits 0..63.
    dbc = write_dbc(
        tmp_path / "a.dbc", 'BO_ 416 ABS: 8 X\n SG_ Speed : 60|16@1+ (1,0) [0|0] "" X\n'
    )

    expected = "signal 'Speed' in message 'ABS' (0x1A0) does not fit an 8-byte payload: start bit 60, length 16"
    with pytest.raises(ValueError, match=re.escape(expected)):
        build(dbc, "ABS")


def test_signal_with_length_0_raises_length_error(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc", 'BO_ 416 ABS: 8 X\n SG_ Speed : 0|0@1+ (1,0) [0|0] "" X\n'
    )

    expected = "signal 'Speed' in message 'ABS' (0x1A0) has length 0; supported lengths are 1–64"
    with pytest.raises(ValueError, match=re.escape(expected)):
        build(dbc, "ABS")


def test_message_without_signals_raises(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", "BO_ 416 ABS: 8 X\n")

    with pytest.raises(
        ValueError, match=re.escape("message 'ABS' (0x1A0) has no signals")
    ):
        build(dbc, "ABS")


COLLIDING = (
    'BO_ 79 Std: 8 X\n SG_ A : 0|8@1+ (1,0) [0|0] "" X\n\n'
    'BO_ 2147483727 Ext: 8 X\n SG_ B : 0|8@1+ (1,0) [0|0] "" X\n'
)


def test_standard_extended_collision_without_is_extended_raises(tmp_path: Path) -> None:
    # 2147483727 = 0x8000004F: extended frame 0x4F, same bare ID as standard 79 = 0x4F.
    dbc = write_dbc(tmp_path / "a.dbc", COLLIDING)

    expected = (
        "message 'Std' (0x4F, standard) and message 'Ext' (0x4F, extended) share ID 0x4F; "
        "pass is_extended to tell them apart"
    )
    with pytest.raises(ValueError, match=re.escape(expected)):
        build(dbc, "Std")


def test_standard_extended_collision_with_is_extended_builds(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", COLLIDING)

    assert isinstance(build(dbc, "Std", is_extended="ext"), pl.Expr)


def test_can_dbc_parse_failure_says_can_dbc_failed(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", "BO_ not_a_number ABS: 8 X\n")

    with pytest.raises(
        ValueError, match=re.escape(f"could not parse {dbc}: can-dbc failed: ")
    ):
        build(dbc, "ABS")


def test_unflagged_id_above_0x7ff_keeps_all_29_bits(tmp_path: Path) -> None:
    # From opendbc vw_mqbevo.dbc: 401604687 = 0x17F0004F; can-dbc alone truncates it to 0x4F.
    # The signal does not fit, so the error shows the ID we use.
    dbc = write_dbc(
        tmp_path / "a.dbc",
        'BO_ 401604687 CAMERA_NEW_9: 8 X\n SG_ S : 60|16@1+ (1,0) [0|0] "" X\n',
    )

    with pytest.raises(
        ValueError, match=re.escape("message 'CAMERA_NEW_9' (0x17F0004F)")
    ):
        build(dbc, "CAMERA_NEW_9")


VECTOR = (
    'BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n\n'
    'BO_ 3221225472 VECTOR__INDEPENDENT_SIG_MSG: 0 Vector__XXX\n SG_ Lost : 0|8@1+ (1,0) [0|0] "" X\n'
)


def test_vector_independent_sig_msg_is_not_a_can_frame(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", VECTOR)

    expected = "message 'VECTOR__INDEPENDENT_SIG_MSG' has DBC ID 0xC0000000 with bit 30 or 29 set; it is not a CAN frame"
    with pytest.raises(ValueError, match=re.escape(expected)):
        build(dbc, "VECTOR__INDEPENDENT_SIG_MSG")


def test_other_messages_load_next_to_vector_independent_sig_msg(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", VECTOR)

    assert isinstance(build(dbc, "ABS"), pl.Expr)


DUPLICATE = (
    'BO_ 16 Twice: 8 X\n SG_ A : 0|8@1+ (1,0) [0|0] "" X\n\n'
    'BO_ 32 Twice: 8 X\n SG_ B : 0|8@1+ (1,0) [0|0] "" X\n\n'
    'BO_ 48 Once: 8 X\n SG_ C : 0|8@1+ (1,0) [0|0] "" X\n'
)


def test_duplicate_message_name_raises_naming_both_ids(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", DUPLICATE)

    expected = f"message 'Twice' appears 2 times in {dbc} (IDs 0x10, 0x20); message names must be unique"
    with pytest.raises(ValueError, match=re.escape(expected)):
        build(dbc, "Twice")


def test_other_messages_load_next_to_a_duplicate_name(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", DUPLICATE)

    assert isinstance(build(dbc, "Once"), pl.Expr)


def test_dbc_with_utf8_bom_loads(tmp_path: Path) -> None:
    dbc = tmp_path / "a.dbc"
    dbc.write_bytes(
        b"\xef\xbb\xbf"
        + (
            HEADER + 'BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n'
        ).encode()
    )

    assert isinstance(build(dbc, "ABS"), pl.Expr)


def test_rewritten_dbc_is_picked_up(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc", 'BO_ 416 ABS: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n'
    )
    build(dbc, "ABS")
    before = dbc.stat()

    write_dbc(dbc, 'BO_ 416 ESP: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n')
    os.utime(dbc, ns=(before.st_atime_ns, before.st_mtime_ns + 1_000_000_000))

    with pytest.raises(
        ValueError, match=re.escape(f"message 'ABS' not found in {dbc}")
    ):
        build(dbc, "ABS")


ZETA_ALPHA = 'BO_ 416 ABS: 8 X\n SG_ Zeta : 0|8@1+ (1,0) [0|0] "" X\n SG_ Alpha : 8|8@1+ (1,0) [0|0] "" X\n'
FRAMES = pl.LazyFrame(schema={"id": pl.UInt32, "data": pl.Binary, "ext": pl.Boolean})


def test_schema_has_one_float64_field_per_signal_in_dbc_order(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", ZETA_ALPHA)

    schema = FRAMES.select(build(dbc, "ABS")).collect_schema()

    assert schema == pl.Schema(
        {"data": pl.Struct({"Zeta": pl.Float64, "Alpha": pl.Float64})}
    )


def test_relative_dbc_path_still_resolves_after_chdir(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    write_dbc(tmp_path / "a.dbc", ZETA_ALPHA)
    monkeypatch.chdir(tmp_path)
    expr = build("a.dbc", "ABS")
    elsewhere = tmp_path / "elsewhere"
    elsewhere.mkdir()
    monkeypatch.chdir(elsewhere)

    schema = FRAMES.select(expr).collect_schema()

    assert schema == pl.Schema(
        {"data": pl.Struct({"Zeta": pl.Float64, "Alpha": pl.Float64})}
    )


def test_schema_of_colliding_message_with_is_extended(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", COLLIDING)

    schema = FRAMES.select(build(dbc, "Std", is_extended="ext")).collect_schema()

    assert schema == pl.Schema({"data": pl.Struct({"A": pl.Float64})})


def test_dbc_problem_found_at_schema_time_is_a_compute_error(tmp_path: Path) -> None:
    dbc = write_dbc(tmp_path / "a.dbc", ZETA_ALPHA)
    expr = build(dbc, "ABS")
    before = dbc.stat()
    write_dbc(dbc, 'BO_ 416 ESP: 8 X\n SG_ Speed : 0|16@1+ (1,0) [0|0] "" X\n')
    os.utime(dbc, ns=(before.st_atime_ns, before.st_mtime_ns + 1_000_000_000))

    with pytest.raises(
        pl.exceptions.ComputeError, match=re.escape(f"message 'ABS' not found in {dbc}")
    ):
        FRAMES.select(expr).collect_schema()


def test_duplicate_signal_name_raises(tmp_path: Path) -> None:
    dbc = write_dbc(
        tmp_path / "a.dbc",
        'BO_ 416 ABS: 8 X\n SG_ Speed : 0|8@1+ (1,0) [0|0] "" X\n SG_ Speed : 8|8@1+ (1,0) [0|0] "" X\n',
    )

    expected = "signal 'Speed' in message 'ABS' (0x1A0) appears twice; signal names must be unique"
    with pytest.raises(ValueError, match=re.escape(expected)):
        build(dbc, "ABS")
