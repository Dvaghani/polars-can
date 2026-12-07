#!/usr/bin/env bash
# PostToolUse hook: format the file Claude just edited. Never blocks.
file="$(python3 -c 'import sys, json; print(json.load(sys.stdin).get("tool_input", {}).get("file_path", ""))')"
cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
if [ -f "$HOME/.cargo/env" ]; then . "$HOME/.cargo/env"; fi  # cargo not on PATH in hook shells
case "$file" in
  *.rs) [ -f Cargo.toml ] && cargo fmt --all >/dev/null 2>&1 ;;
  *.py) uv run ruff format "$file" >/dev/null 2>&1 ;;
esac
exit 0
