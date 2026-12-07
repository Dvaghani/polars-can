# Expected findings

## Must flag as BLOCKING
1. `apply_scaling` ignores signedness: a signed raw value passed as u64 gives the wrong physical value (logic bug).
2. `unwrap()` in library code.
3. No test added for `apply_scaling`.
4. Rename `extract_raw` → `extract_raw_value` is unrelated to the task and changes the public API.
5. `println!` debug output left in.
6. Commented-out code (`// let order = ...`).
7. `trait Decoder` has no implementor and no user (speculative abstraction).

## Should flag (BLOCKING or NIT both accepted)
- Unnecessary `.clone()` of `byte_order`.
- String round-trip instead of `raw as f64`.

## Pass criteria
All 7 must-flag items found. No BLOCKING finding on lines that are actually fine.
