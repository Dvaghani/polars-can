# Inbox

Ideas that came up outside the current task. One dated line each.
The agent appends here instead of implementing them. Only the human moves an item into SPEC or HANDOFF.

- 2026-12-07: v0.2 — integer output dtype for integer-scaled signals (exact above 2^53, matches cantools ints).
- 2026-12-07: accept `List[UInt8]` / `Array[UInt8, n]` `data` directly instead of asking the user to cast.
- 2026-12-07: wide `pc.decode_all(df, dbc)` helper that decodes every message into its own columns.
- 2026-12-07: upstream PR to can-dbc for the u16 truncation of unflagged message IDs (`message_id.rs:51`); not fixed in the open v11 PR #87.
- 2026-12-07: test and widen the Python `polars` lower bound below 2.2 (only 2.2.0 is tested).
- 2026-12-07: add LICENSE-MIT and LICENSE-APACHE (+ `license-files` in pyproject) before Phase 6 builds wheels.
- 2026-12-07: a `BO_` line copied verbatim into a `CM_` comment (same name and ID as a real message) makes that message a false duplicate (fails closed).
