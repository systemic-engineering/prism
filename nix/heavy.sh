#!/usr/bin/env bash
# nix/heavy.sh <cmd>...: run one heavy command (a cargo build or test, a
# `nix build`, a gate) under the machine-wide heavy-job lock, so two builders
# on this Mac never run heavy jobs at once (prism-031). The recipes call it per
# heavy command, never for a whole recipe.
#
# Nesting. lockf(1) takes the lock on its own open of the file, so a second
# lockf on the same file waits even when its own ancestor holds it: a builder
# that wraps `just gate` in lockf would deadlock with the recipe's. So the lock
# is skipped when it is already ours:
#   - HEAVY_LOCK_HELD is set (non-empty): the outer holder says so; or
#   - an ancestor process is a lockf on this same file (a builder's
#     `lockf -k <lock> just gate`): a waiting lockf has no child yet, so an
#     ancestor lockf holds the lock.
# Taking it, this exports HEAVY_LOCK_HELD=1, so a heavy command inside a heavy
# command doesn't wait on itself either.
#
# HEAVY_LOCK: the lock file (default /Users/reed/.cache/heavy-job.lock).
# HEAVY_LOCK_TIMEOUT: seconds to wait before giving up with lockf's 75
# (default: wait). Where there's no /usr/bin/lockf (Linux CI), the command
# runs without a lock. nix/heavy-test.sh is its test.
set -euo pipefail
lock=${HEAVY_LOCK:-/Users/reed/.cache/heavy-job.lock}
lockf=/usr/bin/lockf
held_by_ancestor() {
  local pid=$PPID cmd
  while [ "${pid:-1}" -gt 1 ]; do
    cmd=$(ps -o command= -p "$pid" 2>/dev/null) || return 1
    case "$cmd" in
      *lockf*" $lock "* | *lockf*" $lock") return 0 ;;
    esac
    pid=$(ps -o ppid= -p "$pid" 2>/dev/null | tr -d ' ')
  done
  return 1
}
if [ -n "${HEAVY_LOCK_HELD:-}" ] || [ ! -x "$lockf" ] || held_by_ancestor; then
  exec "$@"
fi
mkdir -p "$(dirname "$lock")"
export HEAVY_LOCK_HELD=1
exec "$lockf" -k ${HEAVY_LOCK_TIMEOUT:+-t "$HEAVY_LOCK_TIMEOUT"} "$lock" "$@"
