#!/usr/bin/env bash
# The gate's own test: nix/gate.sh against nix/gate-fixture (a flake with one
# check of each outcome). The gate must pass when every named check passes,
# fail when any one fails, and name each check's status in its table:
# a failing build, a check blocked behind it, one that does not evaluate,
# and a name the flake doesn't have.
set -uo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
gate=$root/nix/gate.sh
# A copy with a fresh nonce, so `independent` is never in the store yet.
work=$(cd "$(mktemp -d)" && pwd -P) # nix refuses a path under a symlink (/tmp)
trap 'rm -rf "$work"' EXIT
cp "$root/nix/gate-fixture/flake.nix" "$work/"
echo "$$-$(date +%s)-$RANDOM" >"$work/nonce"
fixture="path:$work"
sys=$(nix eval --impure --raw --expr builtins.currentSystem)
bad=0
fail() { echo "gate-test: $*" >&2; bad=1; }
row() { # row <output> <check> <status regex>
  grep -qE "^$2[[:space:]]+$3([[:space:]]|$)" <<<"$1" || fail "no row '$2 $3' in:"$'\n'"$1"
}

# All named checks pass: exit 0, every row pass.
out=$(bash "$gate" "$fixture" "$sys" pass 2>/dev/null); rc=$?
((rc == 0)) || fail "all-pass run exited $rc"
row "$out" pass pass

# One fails: exit non-zero, and the table names every check's status.
out=$(bash "$gate" "$fixture" "$sys" pass fail after-fail throws nonesuch independent 2>/dev/null); rc=$?
((rc != 0)) || fail "a failing check exited 0"
row "$out" pass pass
row "$out" independent pass
row "$out" fail FAIL
row "$out" after-fail 'BLOCKED \(by fail\)'
row "$out" throws 'EVAL-ERROR'
row "$out" nonesuch 'MISSING'
grep -q 'this check fails on purpose' <<<"$out" || fail "the failing check's log tail is not shown"
grep -qE '^gate: FAIL' <<<"$out" || fail "no verdict line 'gate: FAIL' in:"$'\n'"$out"

# Each failure alone fails the gate.
for c in fail after-fail throws nonesuch; do
  bash "$gate" "$fixture" "$sys" pass "$c" >/dev/null 2>&1 && fail "the gate passed with $c"
done

((bad == 0)) && echo "gate-test: ok"
exit $bad
