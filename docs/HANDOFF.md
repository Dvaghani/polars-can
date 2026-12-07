# HANDOFF — save point

A new session reads this first and continues from "Next step".
Rewritten (not appended) at the end of every session with `/handoff`.

Updated: 2026-12-07

## State
- Phase 1 (spec interview) done. `docs/SPEC.md` is final for v0.1; decisions D-001 to D-012 accepted.
- No code yet. `scripts/check.sh` fails at its first step (no `Cargo.toml`) until the Phase 2 skeleton exists.

## Done last session
- `docs/SPEC.md`: rewritten from the interview (input contract, `is_extended`, row-level nulls,
  lenient DBC load / strict per-message errors, Float64 limitation, non-goals, performance, license).
- `docs/decisions.md`: D-001..D-004 accepted; D-005..D-012 added.
- `docs/inbox.md`: integer output (v0.2), direct List/Array `data` input, `decode_all`.
- Verified in a throwaway env (not in repo) how List/Array UInt8 columns convert to Binary (see Gotchas).

## Next step (one concrete task)
Phase 2: research + skeleton. Use the Phase 2 prompt in `PROMPTS.md`.
In the parser comparison also check, from source: (1) the crate loads DBCs with multiplexing, CAN FD
messages and `SIG_VALTYPE_` without failing (SPEC "DBC loading and errors"); (2) it exposes each message's
extended-ID flag. Also research how `pc.decode(...)` can call into Rust at expression-build time to raise
DBC/message errors before `collect` (SPEC "Open questions").

## Open questions for the human
- `id` range: SPEC errors only on < 0 or > 0x9FFFFFFF. Values 0x20000000–0x7FFFFFFF are not valid CAN IDs
  either; today they just never match. Error on them too?
- Null `is_extended` on a row → null struct (agent's choice, not asked in the interview). OK?
- "A signal that does not fit the message length" is listed as an unsupported-message error (from
  `docs/taste.md`), not asked in the interview. OK?

## Gotchas learned
- polars 2.2.0: `Array[UInt8, n].cast(pl.Binary)` fails ("cannot cast Array type");
  go through `pl.List(pl.UInt8)` first. `List[UInt8].cast(pl.Binary)` works directly.
- `cargo` lives in `~/.cargo/bin`, which is not on the agent shell's PATH. Run checks with
  `PATH="$HOME/.cargo/bin:$PATH" scripts/check.sh`. `rustup` is not installed; `maturin` is in `~/.local/bin`.
