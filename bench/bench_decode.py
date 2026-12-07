"""Benchmark: pc.decode vs a cantools per-frame loop (SPEC "Performance target", D-012).

Run with a release build: `uv run maturin develop --release && uv run --no-sync python bench/bench_decode.py`
(`--no-sync` keeps uv from reinstalling the package over the release build).

A generated DBC (20 messages x 10 signals, mixed byte orders and signedness) and random 8-byte
frames spread over those IDs. Both sides produce one Struct column per message (null where the frame
is another message). polars-can decodes one message per `select` and drops the result, so 10M
frames never hold all 20 columns (16 GB) at once. cantools is measured on 1M frames and scaled
linearly for 10M: its loop would take minutes and hold ~6 GB of Python dicts.
"""

import math
import os
import platform
import random
import tempfile
import time
from pathlib import Path

import cantools
import polars as pl
from cantools.database.conversion import BaseConversion

import polars_can as pc

SEED = 2026
MESSAGES = 20
SIGNALS = 10
SIZES = [1_000_000, 10_000_000]
CANTOOLS_FRAMES = 1_000_000


def generate_dbc(rng: random.Random) -> cantools.database.can.Database:
    """20 messages; signals are added at random positions until cantools (strict) accepts 10."""
    messages = []
    for m in range(MESSAGES):
        signals: list[cantools.database.can.Signal] = []
        while len(signals) < SIGNALS:
            length = rng.randint(1, 12)
            byte_order = rng.choice(["little_endian", "big_endian"])
            first = rng.randint(0, 64 - length)
            start = (
                first
                if byte_order == "little_endian"
                else first // 8 * 8 + 7 - first % 8
            )
            candidate = cantools.database.can.Signal(
                name=f"M{m}_S{len(signals)}",
                start=start,
                length=length,
                byte_order=byte_order,
                is_signed=rng.random() < 0.5,
                conversion=BaseConversion.factory(
                    scale=rng.choice([1, 0.1, 0.25, 0.01]),
                    offset=rng.choice([0, -40, 10.5]),
                ),
            )
            try:
                cantools.database.can.Message(
                    frame_id=0x100 + m,
                    name=f"M{m}",
                    length=8,
                    signals=[*signals, candidate],
                )
            except cantools.database.errors.Error:
                continue
            signals.append(candidate)
        messages.append(
            cantools.database.can.Message(
                frame_id=0x100 + m, name=f"M{m}", length=8, signals=signals
            )
        )
    return cantools.database.can.Database(messages=messages)


def generate_frames(rng: random.Random, n: int) -> pl.DataFrame:
    ids = [0x100 + rng.randrange(MESSAGES) for _ in range(n)]
    buf = rng.randbytes(8 * n)
    data = [buf[i : i + 8] for i in range(0, 8 * n, 8)]
    return pl.DataFrame(
        {"id": ids, "data": data}, schema={"id": pl.UInt32, "data": pl.Binary}
    )


def check_same_output(
    df: pl.DataFrame, db: cantools.database.can.Database, dbc: Path
) -> None:
    """Both sides must agree before anything is timed (the oracle tests cover this in depth)."""
    by_id = {m.frame_id: m for m in db.messages}
    for msg in db.messages:
        got = df.select(pc.decode("data", id="id", dbc=dbc, message=msg.name))["data"]
        for row, (can_id, payload) in enumerate(zip(df["id"], df["data"], strict=True)):
            if by_id[can_id] is not msg:
                assert got[row] is None
                continue
            want = msg.decode(payload, decode_choices=False)
            for name, value in got[row].items():
                assert math.isclose(value, want[name], rel_tol=1e-9, abs_tol=0), (
                    msg.name,
                    row,
                    name,
                )


def time_polars_can(df: pl.DataFrame, dbc: Path, names: list[str]) -> float:
    df.head(1).select(
        pc.decode("data", id="id", dbc=dbc, message=names[0])
    )  # warm the DBC cache
    start = time.perf_counter()
    for name in names:
        df.select(pc.decode("data", id="id", dbc=dbc, message=name))
    return time.perf_counter() - start


def time_cantools(df: pl.DataFrame, db: cantools.database.can.Database) -> float:
    by_id = {m.frame_id: m for m in db.messages}
    start = time.perf_counter()
    columns: dict[int, list[dict[str, float] | None]] = {
        i: [None] * df.height for i in by_id
    }
    for row, (can_id, payload) in enumerate(zip(df["id"], df["data"], strict=True)):
        columns[can_id][row] = by_id[can_id].decode(payload, decode_choices=False)
    pl.DataFrame(
        [
            pl.Series(
                m.name,
                columns[i],
                dtype=pl.Struct({s.name: pl.Float64 for s in m.signals}),
            )
            for i, m in by_id.items()
        ]
    )
    return time.perf_counter() - start


def machine() -> str:
    cpu = platform.processor() or platform.machine()
    cpuinfo = Path("/proc/cpuinfo")
    if cpuinfo.exists():
        for line in cpuinfo.read_text().splitlines():
            if line.startswith("model name"):
                cpu = line.split(":", 1)[1].strip()
                break
    ram = ""
    meminfo = Path("/proc/meminfo")
    if meminfo.exists():
        kib = int(meminfo.read_text().split()[1])
        ram = f", {kib / 2**20:.0f} GiB RAM"
    return f"{cpu}, {os.cpu_count()} logical cores{ram}, {platform.system()} {platform.release()}"


def main() -> None:
    rng = random.Random(SEED)
    db = generate_dbc(rng)
    dbc = Path(tempfile.mkdtemp()) / "bench.dbc"
    dbc.write_text(db.as_dbc_string())
    names = [m.name for m in db.messages]
    print(f"machine: {machine()}")
    print(
        f"polars {pl.__version__}, cantools {cantools.__version__}, Python {platform.python_version()}"
    )
    print(
        f"DBC: {MESSAGES} messages x {SIGNALS} signals; decoding all {MESSAGES} messages\n"
    )

    check_same_output(generate_frames(rng, 10_000), db, dbc)
    df = generate_frames(rng, CANTOOLS_FRAMES)
    cantools_rate = CANTOOLS_FRAMES / time_cantools(df, db)
    print(
        f"cantools, {CANTOOLS_FRAMES:,} frames measured: {cantools_rate:,.0f} frames/s"
    )

    print("\n| frames | polars-can (frames/s) | cantools (frames/s) | speedup |")
    print("|---|---|---|---|")
    for n in SIZES:
        if n != df.height:
            df = generate_frames(rng, n)
        rate = n / time_polars_can(df, dbc, names)
        note = "" if n == CANTOOLS_FRAMES else " (scaled from 1M)"
        print(
            f"| {n:,} | {rate:,.0f} | {cantools_rate:,.0f}{note} | {rate / cantools_rate:.0f}x |"
        )


if __name__ == "__main__":
    main()
