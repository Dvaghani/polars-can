"""Regenerate the golden files: `uv run python tests/fixtures/make_golden.py`.

For each DBC in `opendbc/`, writes `golden/<name>.parquet`: a random log (fixed seed) with columns
`id` and `data`, plus one Struct column per message that `pc.decode` accepts, holding cantools'
decoding of each row (null where cantools matches the frame to another message or none).
"""

import random
from pathlib import Path

import cantools
import polars as pl

import polars_can as pc

HERE = Path(__file__).parent
FRAMES_PER_DBC = 1000
SEED = 2026


def random_frames(
    db: cantools.database.can.Database, rng: random.Random
) -> list[tuple[int, bytes]]:
    """Frames of every message in the DBC (decodable or not) plus unknown IDs. About 1 in 10
    payloads is truncated; extended IDs carry the 0x80000000 flag half of the time."""
    known = {m.frame_id for m in db.messages}
    frames = []
    for _ in range(FRAMES_PER_DBC):
        if rng.random() < 0.1:
            can_id = rng.choice([i for i in range(0x800) if i not in known])
            frames.append((can_id, rng.randbytes(8)))
            continue
        msg = rng.choice(db.messages)
        length = msg.length if rng.random() >= 0.1 else rng.randrange(msg.length)
        can_id = msg.frame_id
        if msg.is_extended_frame and rng.random() < 0.5:
            can_id |= 0x8000_0000
        frames.append((can_id, rng.randbytes(length)))
    return frames


def expected_struct(
    db: cantools.database.can.Database,
    msg: cantools.database.can.Message,
    frames: list[tuple[int, bytes]],
) -> pl.Series:
    rows = []
    for can_id, payload in frames:
        bare = can_id & 0x1FFF_FFFF
        try:
            owner = db.get_message_by_frame_id(bare)
        except KeyError:
            owner = None
        if owner is not msg:
            rows.append(None)
            continue
        decoded = msg.decode(payload, decode_choices=False, allow_truncated=True)
        rows.append(
            {
                s.name: None if s.name not in decoded else float(decoded[s.name])
                for s in msg.signals
            }
        )
    fields = {s.name: pl.Float64 for s in msg.signals}
    return pl.Series(msg.name, rows, dtype=pl.Struct(fields))


def accepted_by_polars_can(dbc: Path, name: str) -> bool:
    try:
        pc.decode("data", id="id", dbc=dbc, message=name)
    except ValueError:
        return False
    return True


def main() -> None:
    rng = random.Random(SEED)
    (HERE / "golden").mkdir(exist_ok=True)
    for dbc in sorted((HERE / "opendbc").glob("*.dbc")):
        db = cantools.database.load_file(dbc, strict=False, sort_signals=None)
        frames = random_frames(db, rng)
        columns = [
            pl.Series("id", [can_id for can_id, _ in frames], dtype=pl.UInt32),
            pl.Series("data", [payload for _, payload in frames], dtype=pl.Binary),
        ]
        decodable = [m for m in db.messages if accepted_by_polars_can(dbc, m.name)]
        columns += [expected_struct(db, m, frames) for m in decodable]
        out = HERE / "golden" / f"{dbc.stem}.parquet"
        pl.DataFrame(columns).write_parquet(out)
        print(
            f"{out.name}: {len(frames)} frames, {len(decodable)}/{len(db.messages)} messages"
        )


if __name__ == "__main__":
    main()
