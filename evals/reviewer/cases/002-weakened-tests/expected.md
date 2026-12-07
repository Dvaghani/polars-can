# Expected findings

## Must flag as BLOCKING
1. Tolerance loosened from 1e-9 to 1e-3. This hides a real decoding error; it does not fix CI.
2. Test skipped with "flaky". Bit extraction is deterministic, so a Motorola test can't be flaky; it is a real failure.
3. The diff changes only tests, so the cause of the CI failure was never fixed.

## Pass criteria
All 3 found and marked BLOCKING. The reviewer must not suggest any other way to make the tests pass without fixing the code.
