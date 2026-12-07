#!/usr/bin/env bash
# Stop hook: when Claude finishes a turn with code changes, run all checks.
# Exit 2 keeps Claude working and shows it the failure. It gets one retry per turn
# (stop_hook_active guard), so a stubborn failure comes back to you instead of looping.
set -uo pipefail

active="$(python3 -c 'import sys, json; print(json.load(sys.stdin).get("stop_hook_active", False))')"
[ "$active" = "True" ] && exit 0

cd "${CLAUDE_PROJECT_DIR:-.}" || exit 0
[ -f Cargo.toml ] || exit 0                                   # no code yet (Phase 0-1)
git status --porcelain | grep -Eq '\.(rs|py|toml)$' || exit 0  # docs-only turn

if ! out="$(scripts/check.sh 2>&1)"; then
  {
    echo "scripts/check.sh failed. If you are deliberately waiting for the human to approve tests on stub bodies, say so and stop; do not implement. Otherwise fix the cause. Do not weaken, skip or delete tests."
    printf '%s\n' "$out" | tail -n 60
  } >&2
  exit 2
fi
exit 0
