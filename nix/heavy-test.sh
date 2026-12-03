#!/usr/bin/env bash
# nix/heavy.sh's own test (prism-031): the heavy recipes take the machine-wide
# heavy-job lock themselves, per heavy command, and a holder that wraps them
# doesn't deadlock.
#
# A fake `nix` on PATH records each heavy call it gets (develop, build that
# isn't --dry-run, flake check, and gate.sh's `eval --apply`) and does nothing,
# so no recipe builds anything here. The lock is a scratch file (HEAVY_LOCK),
# never the machine's.
#
#   held elsewhere: another process holds the lock, HEAVY_LOCK_TIMEOUT=0. Each
#                   recipe fails fast with lockf's 75 and no heavy call ran.
#   wrapped:        `lockf -k <lock> just <recipe>`, as a builder runs it. The
#                   recipe runs its heavy calls (an inner lockf would wait on
#                   its own ancestor: HEAVY_LOCK_TIMEOUT=2 turns that into 75).
#   declared:       HEAVY_LOCK_HELD=1, the lock held elsewhere: the recipe
#                   trusts the outer holder and runs.
#   free:           nobody holds it: the recipe runs.
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
lockf=/usr/bin/lockf
[ -x "$lockf" ] || { echo "heavy-test: no $lockf here, nothing to test"; exit 0; }
work=$(cd "$(mktemp -d)" && pwd -P)
holder=
trap 'release; rm -rf "$work"' EXIT
mkdir "$work/bin"
cat >"$work/bin/nix" <<'EOF'
#!/bin/sh
case "$1 $*" in
  "eval "*--apply*) echo "$*" >>"$RAN"; echo '!missing' ;;
  "eval "*) echo fake-system ;;
  "build "*--dry-run*) ;;
  "develop "* | "build "* | "flake "*) echo "$*" >>"$RAN" ;;
esac
exit 0
EOF
chmod +x "$work/bin/nix"
export HEAVY_LOCK=$work/heavy.lock RAN=$work/ran PATH="$work/bin:$PATH"
unset HEAVY_LOCK_HELD HEAVY_LOCK_TIMEOUT
bad=0
fail() { echo "heavy-test: $*" >&2; bad=1; }
recipes=(check "test plain" "test coverage" pre-push "gate coverage-prismqueer" lint build flake-check)
just_() { just --justfile "$root/justfile" --working-directory "$root" "$@" >"$work/out" 2>&1; }
ran() { [ -s "$RAN" ]; }

# The holder's sleep keeps no pipe open (a caller's `| head` would wait on it),
# and release kills it with its lockf.
hold() { "$lockf" -k "$HEAVY_LOCK" sleep 600 >/dev/null 2>&1 </dev/null & holder=$!; for _ in $(seq 50); do "$lockf" -t 0 "$HEAVY_LOCK" true 2>/dev/null || return 0; sleep 0.1; done; fail "the holder never took the lock"; }
release() { [ -n "$holder" ] || return 0; pkill -P "$holder" 2>/dev/null; kill "$holder" 2>/dev/null; wait "$holder" 2>/dev/null; holder=; }

hold
for r in "${recipes[@]}"; do
  : >"$RAN"
  # shellcheck disable=SC2086
  HEAVY_LOCK_TIMEOUT=0 just_ $r; rc=$?
  ((rc == 75)) || fail "held elsewhere: just $r exited $rc, not 75 (it didn't wait on the lock)"
  ! ran || fail "held elsewhere: just $r ran a heavy call without the lock: $(cat "$RAN")"

  : >"$RAN"
  # shellcheck disable=SC2086
  HEAVY_LOCK_TIMEOUT=2 HEAVY_LOCK_HELD=1 just_ $r; rc=$?
  ((rc != 75)) || fail "declared: just $r waited on the lock despite HEAVY_LOCK_HELD"
  ran || fail "declared: just $r ran no heavy call"
done
release

for r in "${recipes[@]}"; do
  : >"$RAN"
  # shellcheck disable=SC2086
  HEAVY_LOCK_TIMEOUT=2 "$lockf" -k "$HEAVY_LOCK" just --justfile "$root/justfile" --working-directory "$root" $r >"$work/out" 2>&1; rc=$?
  ((rc != 75)) || fail "wrapped: just $r deadlocked on its own holder's lock"
  ran || fail "wrapped: just $r ran no heavy call"

  : >"$RAN"
  # shellcheck disable=SC2086
  HEAVY_LOCK_TIMEOUT=2 just_ $r; rc=$?
  ((rc != 75)) || fail "free: just $r couldn't take a free lock"
  ran || fail "free: just $r ran no heavy call"
done

((bad == 0)) && echo "heavy-test: ok"
exit "$bad"
