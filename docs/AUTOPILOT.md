# AUTOPILOT — finish polars-can v0.1 without the human in the loop
 
You drive the project from its current state to a release-ready v0.1: green CI on every platform,
wheels built for every platform, README and benchmark done. The human only does the steps in
"Human-only steps" at the end.
 
Every session starts the same way: read `AGENTS.md`, `docs/HANDOFF.md`, `docs/SPEC.md`, and this file.
Find the first phase below whose "Done when" is not yet true, and work from there. One phase can
span several sessions; HANDOFF is the bridge.
 
## What changes compared with the earlier phases
- You do NOT wait for the human's OK on plans or tests. The checks that replace that approval:
  1. Tests first, and shown failing for the right reason before implementing (keep doing this).
  2. Every hand-calculated expected value in a new test is cross-checked with cantools by a throwaway
     script before you implement (the HANDOFF gotcha shows how). Record the result in HANDOFF.
  3. The `reviewer` subagent runs on every phase's diff before you commit. Fix all BLOCKING findings.
- You commit locally after each green step, and push to `origin main` at the end of each phase.
- All AGENTS.md rules still apply: read before write, smallest diff, no junk, never weaken tests.
 
## Hard stops: stop, write the question into HANDOFF, and end the session
1. polars-can and cantools disagree and the DBC definition doesn't clearly settle who is right.
2. A change to the public API or behavior in `docs/SPEC.md` beyond what this file lists.
3. A new runtime dependency (Rust or Python). Dev-only dependencies are allowed if needed: record them
   in `docs/decisions.md`; prefer none.
4. The same check still fails after 3 genuine fix attempts.
5. Free disk space stays under 3 GB after `cargo clean`.
6. A platform fails in CI in a way that would require dropping that platform or changing the SPEC.
7. Anything irreversible: creating a tag, a GitHub release, publishing to PyPI/crates.io, force-pushing,
   rewriting pushed history, or changing GitHub repo settings.
 
Never use `git push --force`, `git reset --hard`, `git tag`, `gh release`, or `twine`/`maturin publish`.
 
## Disk budget (the machine has about 12 GB free)
- Phase 0 below shrinks debug builds. After that, `target/` should stay well under 6 GB.
- Run `df -h . && du -sh target` at the end of every phase and write both numbers into HANDOFF.
- If `target/` is over 8 GB, or free space is under 4 GB: `cargo clean`, then continue.
- Release builds only for the benchmark (Phase 6). Afterwards run `cargo clean --release`.
- To delete build output, use `cargo clean`. `rm -rf` is blocked on purpose.
 
## Commit rules
- Commits are the human's own: they use the git identity already configured (`git config user.name` /
  `user.email`). Never pass `--author`, never change git config, never use `--no-verify`.
- No AI attribution of any kind: no `Co-Authored-By` trailer, no "Generated with" line, no session URL,
  no mention of Claude, AI or agents anywhere in commit messages.
- Message: one line, imperative, at most 50 characters, no trailing period, no emoji, no phase numbers.
  Good: `Add DBC loading and validation`, `Fix Motorola sign extension`, `Add release workflow`.
  Bad: `feat: implemented Phase 4a DBC side with validation and caching (reviewed)`.
  Add a body only if the subject can't carry something important; then at most 2 short lines.
- A local `commit-msg` hook rejects subjects over 50 characters and strips attribution lines.
  If it rejects a commit, shorten the subject and commit again.
 
## Commit and push rhythm
- After each green step: `scripts/check.sh` passes → `git add -A` → `git commit -m "<subject>"`.
- End of each phase: reviewer → fixes → `scripts/check.sh` → commit → `git push origin main` →
  `gh run watch --exit-status` on the run for that commit. A red CI run is part of the phase: fix it.
- Run `/handoff` (or follow `.claude/skills/handoff/SKILL.md`) at the end of each phase and commit it.
 
---
 
## Phase 0 — Unblock and shrink builds
1. In `Cargo.toml`, add:
```toml
[profile.dev]
debug = "line-tables-only"
 
[profile.dev.package."*"]
debug = false
```
   Record it as a decision (reason: polars debug info filled the disk).
2. `cargo clean`, then `scripts/check.sh`. Note `du -sh target` afterwards.
 
Done when: check.sh passes and `target/` is under 6 GB.
 
## Phase 4a — finish verifying the DBC side
The code is written but the last fixes never compiled (disk was full).
1. `scripts/check.sh` until green. The two unrun Rust tests (float entry rejected for any matching
   message; `BO_` lines inside comments) must pass.
2. Reviewer on the full 4a diff, fix BLOCKING, check.sh again.
3. Shared cache question from last session: don't add a test. Record in `docs/decisions.md` that the Python
   import and the polars plugin load the same `.so` path and therefore share one copy of the cache, and that
   correctness doesn't depend on it (both paths run the same code).
4. Commit (`Add DBC loading and validation`), push, CI green.
 
Done when: 4a committed, CI green.
 
## Phase 4b — the expression
As already planned in HANDOFF. Summary:
- Body: match rows per SPEC (bit 31 stripped, bits 30/29 → null struct, `is_extended` rules, null inputs →
  null struct, negative `id` → error, non-Binary `data` → error with the conversion one-liners from SPEC),
  then `physical(extract_raw(...))` per signal into Float64 fields, built as a Struct.
- The body checks that the message's signal names and order still match the output schema; otherwise it
  errors with `DBC file changed during the query: <path>`. Test it.
- Delete the placeholder `_payload_len` and its test.
- Pytest: every row of the SPEC "Row-level behavior" table, happy path with hand-calculated values,
  LazyFrame + collect, other columns pass through, chunked input (`pl.concat` of 3 frames, `rechunk=False`),
  and a column given as `pl.Expr` instead of a name.
- Performance is out of scope here: one plain loop over rows is fine.
 
Done when: every SPEC row-behavior case has a test, check.sh green, committed, pushed, CI green.
 
## Phase 5 — Oracle tests
Follow `.claude/skills/oracle-test/SKILL.md`.
- Hypothesis property tests against cantools for single signals (both byte orders, signed/unsigned,
  lengths 1–64, the listed scales and offsets) and for multi-signal messages (2–6 signals that cantools
  accepts with `strict=True`).
- Short payloads: compare with cantools' truncated decoding (check which option the pinned cantools
  offers before relying on it).
- Golden-file test: pick one or two DBCs from comma.ai's opendbc (MIT). Copy them into `tests/fixtures/`
  with a `tests/fixtures/README.md` that names the source URL, commit hash and license. Generate a small
  random log (≤ 2,000 frames, fixed seed), decode it with cantools, store the expected output as Parquet,
  and test that polars-can matches it.
- Use `max_examples=300` locally. CI uses the same value.
- A disagreement is hard stop 1 unless the DBC definition clearly settles it; if it does, add a named
  regression test and record the reasoning in decisions.md.
 
Done when: oracle and golden tests pass, committed, pushed, CI green.
 
## Phase 6 — Performance, benchmark, README
1. `bench/bench_decode.py`: a generated DBC (20 messages × 10 signals, mixed byte orders and signedness)
   and 1M and 10M random frames across those IDs. Compare `pc.decode` for all 20 messages against a
   cantools loop that builds the same DataFrame. Use `uv run maturin develop --release` for this.
   Measure cantools on 1M frames and scale linearly for 10M if it would take more than 5 minutes;
   say so in the output. Print frames/s for both, the speedup, and machine specs (CPU, cores, RAM, OS).
2. If the SPEC target (≥ 20×) is not met, profile and optimise the hot loop (e.g. precompute per-signal
   byte/shift plans instead of walking bits per row). Every optimisation must keep all oracle tests
   green. Stop optimising once the target is met; record the result in decisions.md (D-012).
3. `cargo clean --release` afterwards.
4. `README.md`: one-sentence pitch; install (`pip install polars-can`); a 10-line example; the
   input contract in short; the benchmark table with machine specs; limitations and non-goals from SPEC;
   "How it is tested" (oracle tests against cantools, golden files); license. No badges for services
   that aren't set up.
 
Done when: benchmark recorded, README complete, committed, pushed, CI green.
 
## Phase 7 — Packaging and CI for all platforms
1. License files: `LICENSE-MIT` and `LICENSE-APACHE` (standard texts, copyright holder "Dhruvit Vaghani",
   year 2026). Reference both from `pyproject.toml`.
2. `pyproject.toml` metadata: `readme`, `authors`, `keywords`, `classifiers` (Python 3.11–3.14, OS
   independent, MIT/Apache, Topic :: Scientific/Engineering), `[project.urls]` (Homepage, Repository,
   Issues → github.com/Dvaghani/polars-can). Check `uv build --sdist` contains the license files.
3. Platforms: build wheels for every platform where `polars` 2.2.0 itself publishes wheels on PyPI.
   Check the PyPI file list first and write the list into decisions.md. Expected: Linux x86_64 and
   aarch64 (manylinux), macOS x86_64 and arm64, Windows x86_64. Add musllinux only if polars ships it.
   One abi3 wheel per platform (`abi3-py311`), plus an sdist.
4. `.github/workflows/release.yml`: start from `maturin generate-ci github`, then adapt:
   - triggers: `workflow_dispatch` (build only, upload artifacts) and push of tags `v*` (build + publish);
   - a job per platform from step 3; aarch64 Linux via maturin-action cross/manylinux;
   - after building, a test job per OS (ubuntu, macos-14 arm64, macos-13 or macos-15-intel x86_64 if still
     offered by GitHub, windows-latest) that installs the built wheel into a fresh venv with polars and
     pytest and runs `pytest tests/python` against the installed wheel, not a dev build;
   - publish job only on tags, with `pypa/gh-action-pypi-publish` and PyPI trusted publishing
     (`permissions: id-token: write`, `environment: pypi`). No API tokens anywhere.
   - Verify every action tag you use exists (`git ls-remote --tags https://github.com/<owner>/<action>`),
     as in D-018.
5. Extend `.github/workflows/ci.yml` with a test matrix on ubuntu, macos and windows (Python 3.11 and the
   newest supported Python) that builds with `maturin develop` and runs pytest. Keep the full
   `scripts/check.sh` job on ubuntu only. Windows steps that call bash scripts use `shell: bash`.
6. Run the release workflow with `gh workflow run release.yml` (workflow_dispatch, build only) and watch it.
   Fix until every platform builds and every wheel test passes.
7. Add `CHANGELOG.md` with a `## 0.1.0` section summarising SPEC scope and limitations.
8. Final reviewer pass over the whole repo against AGENTS.md hard rules (not only the last diff):
   leftover placeholders, unused code, stale docs, TODOs without issue numbers, decisions marked proposed.
9. Rewrite HANDOFF to: "v0.1.0 ready; waiting for the human-only steps", listing them.
 
Done when: CI green on all OSes, release workflow green on workflow_dispatch for all platforms, committed,
pushed. Then stop. Do not tag.
 
---
 
## Human-only steps (write these into HANDOFF at the end; don't do them)
1. On pypi.org: add a pending trusted publisher for project `polars-can`, owner `Dvaghani`, repo
   `polars-can`, workflow `release.yml`, environment `pypi`.
2. In the GitHub repo settings: create the environment `pypi` (optionally require approval).
3. `git tag v0.1.0 && git push origin v0.1.0`, then watch the release workflow publish.
4. `pip install polars-can` in a fresh venv and run the README example.
 
