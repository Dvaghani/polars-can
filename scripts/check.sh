#!/usr/bin/env bash
# Every check that must pass before a task counts as done. CI runs this same script.
set -euo pipefail
cd "$(dirname "$0")/.."
if [ -f "$HOME/.cargo/env" ]; then . "$HOME/.cargo/env"; fi  # cargo not on PATH in hook shells

echo "== rust: fmt";    cargo fmt --all -- --check
echo "== rust: clippy"; cargo clippy --all-targets -- -D warnings
echo "== rust: test";   cargo test --quiet
echo "== py: ruff";     uv run ruff format --check python tests bench && uv run ruff check python tests bench
echo "== py: build";    uv run maturin develop --quiet
echo "== py: pytest";   uv run pytest -q
echo "== all checks passed"
