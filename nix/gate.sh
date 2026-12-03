#!/usr/bin/env bash
# nix/gate.sh <flake> <system> <check>...: the named flake checks in one
# evaluation and one `nix build --keep-going`, then a table, one row per check:
#
#   pass               its output is in the store (built now, or already there)
#   FAIL               its own builder failed (the log's tail follows the table)
#   BLOCKED (by x, …)  not built, because a derivation it depends on failed;
#                      x is that check's name, or the derivation's
#   EVAL-ERROR         it does not evaluate (the error follows the table)
#   MISSING            the flake has no check of that name
#
# The second column says whether it was already in the store before this run
# (cached) or not (to build), and the last line is the verdict, `gate: pass`
# or `gate: FAIL (n of m)`; the exit status is 0 only for pass. It's a status
# per check with its evidence, never a count crossing a line.
#
# GATE_NIX_FLAGS is passed to `nix build` (e.g. "--max-jobs 1 --cores 4").
set -uo pipefail
flake=$1 sys=$2
shift 2
checks=("$@")
((${#checks[@]})) || { echo "usage: nix/gate.sh <flake> <system> <check>..." >&2; exit 2; }
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
now() { echo "${EPOCHREALTIME:-$(date +%s)}"; }
t0=$(now)

# One evaluation. tryEval catches a throw or an assert in one check; an error
# it can't catch fails the whole evaluation, and then each check is evaluated
# alone, so the one that breaks is named and the rest still build.
names=$(printf '"%s" ' "${checks[@]}")
expr="cs: builtins.concatStringsSep \"\\n\" (map (n: if !(cs ? \${n}) then \"!missing\" else let r = builtins.tryEval cs.\${n}.drvPath; in if r.success then r.value else \"!eval\") [ $names ])"
drv=() status=() cached=() # indexed like checks (bash 3 has no associative arrays)
if out=$(nix eval --raw "$flake#checks.$sys" --apply "$expr" 2>"$tmp/eval.err"); then
  i=0
  while IFS= read -r d; do drv[i]=$d; i=$((i + 1)); done <<<"$out"
else
  for i in "${!checks[@]}"; do
    c=${checks[i]}
    if d=$(nix eval --raw "$flake#checks.$sys.$c.drvPath" 2>>"$tmp/eval.err"); then
      drv[i]=$d
    elif nix eval "$flake#checks.$sys" --apply "cs: cs ? \"$c\"" 2>/dev/null | grep -qx false; then
      drv[i]='!missing'
    else
      drv[i]='!eval'
    fi
  done
fi
t1=$(now)

valid() { nix-store --check-validity "$(nix-store -q --outputs "$1" | head -1)" 2>/dev/null; }
targets=()
for i in "${!checks[@]}"; do
  case ${drv[i]} in
    '!missing') status[i]=MISSING ;;
    '!eval') status[i]=EVAL-ERROR ;;
    *)
      if valid "${drv[i]}"; then cached[i]=cached; else cached[i]="to build"; fi
      targets+=("${drv[i]}^*") ;;
  esac
done

# One build. --keep-going: a failure doesn't stop the independent checks.
if ((${#targets[@]})); then
  # shellcheck disable=SC2086
  nix build --no-link --keep-going ${GATE_NIX_FLAGS:-} "${targets[@]}" 2>"$tmp/build.err"
fi
t2=$(now)

# Which derivations failed on their own (nix: "Cannot build '<drv>'." then
# "Reason: builder failed ..."); a "Reason: N dependency failed" is a block.
awk '/Cannot build \x27/ {match($0, /\/nix\/store\/[^\x27]*\.drv/); d=substr($0, RSTART, RLENGTH); next}
     d != "" && /Reason: builder failed/ {print d}
     /Reason:/ {d=""}' "$tmp/build.err" | sort -u >"$tmp/failed"
name_of() { # a failed derivation: the check's name if it is one, else the drv's
  local f=$1 j
  for j in "${!checks[@]}"; do [[ ${drv[j]} == "$f" ]] && { echo "${checks[j]}"; return; }; done
  basename "$f" .drv | cut -d- -f2-
}
for i in "${!checks[@]}"; do
  [[ -n ${status[i]:-} ]] && continue
  if valid "${drv[i]}"; then
    status[i]=pass
  elif grep -qx "${drv[i]}" "$tmp/failed"; then
    status[i]=FAIL
  else
    by=$(nix-store -qR "${drv[i]}" | grep -xFf "$tmp/failed" | while read -r f; do name_of "$f"; done | paste -sd, - | sed 's/,/, /g')
    status[i]="BLOCKED (by ${by:-unknown: see the build log})"
  fi
done

{
  printf 'check\tstatus\tbefore\n'
  for i in "${!checks[@]}"; do
    printf '%s\t%s\t%s\n' "${checks[i]}" "${status[i]}" "${cached[i]:--}"
  done
} | column -t -s $'\t'
bad=0
for i in "${!checks[@]}"; do [[ ${status[i]} == pass ]] || bad=$((bad + 1)); done

for i in "${!checks[@]}"; do
  c=${checks[i]}
  case ${status[i]} in
    FAIL)
      echo
      echo "── $c: the log's last 25 lines (nix log ${drv[i]})"
      nix log "${drv[i]}" 2>/dev/null | tail -25 ;;
    EVAL-ERROR)
      echo
      echo "── $c: evaluation"
      nix eval --raw "$flake#checks.$sys.$c.drvPath" 2>&1 >/dev/null | grep -v '^evaluation warning' | tail -8 ;;
  esac
done

printf '\ntimes (MEASURED, this run, %s): eval %.1fs, build %.1fs\n' "$(date +%T)" \
  "$(echo "$t1 - $t0" | bc)" "$(echo "$t2 - $t1" | bc)"
if ((bad == 0)); then
  echo "gate: pass (${#checks[@]} checks)"
else
  echo "gate: FAIL ($bad of ${#checks[@]})"
  exit 1
fi
