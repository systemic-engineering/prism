#!/usr/bin/env bash
# nix/gate.sh <flake> <system> <check>...: every named check in one nix build.
set -uo pipefail
flake=$1 sys=$2
shift 2
targets=()
for c in "$@"; do targets+=("$flake#checks.$sys.$c"); done
if nix build --no-link --keep-going ${GATE_NIX_FLAGS:-} "${targets[@]}"; then
  echo "gate: pass"
else
  echo "gate: FAIL"
  exit 1
fi
