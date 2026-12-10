#!/usr/bin/env bash
# Fail if the `prism-nif` package depends on anything forbidden
# (docs/spec/nif.md §2): the guard of nix/echo-independent.sh, over the NIF's
# closure.
#
# prism-nif runs echo inside the BEAM. It may not carry prismqueer's
# LAPACK/BLAS/Fortran backend into the VM, nor share code with mirror, which
# echo checks. Forbidden, by package name:
#   - prismqueer;
#   - any mirror crate (`mirror`, `mirror-*`, `mirror_*`);
#   - anything LAPACK, BLAS or Fortran (by name: *lapack*, *blas*,
#     *fortran*, netlib-src, intel-mkl*, accelerate-src), and any package
#     whose `links` key names one (*lapack*, *blas*, *fortran*): a native
#     library is linked under the `links` name, whatever the crate is called.
#
# Input: `cargo metadata --format-version 1` JSON. The graph is resolve.nodes:
# every dependency kind (normal, build, dev) and every target counts, at every
# depth (the shared walk, nix/independent.sh, with <dev> = all).
#
# Usage: nif-independent.sh <metadata.json>
set -euo pipefail

meta=${1:?usage: nif-independent.sh <metadata.json>}
forbidden='^(prismqueer|mirror|mirror[-_].*|.*lapack.*|.*blas.*|.*fortran.*|netlib-src|intel-mkl.*|accelerate-src)$'

found=$(bash "$(dirname "$0")/independent.sh" "$meta" prism-nif "$forbidden" all)

if [ "$found" = "!no-root" ]; then
  echo "✖ nif-independent: no single package named prism-nif in $meta" >&2
  exit 1
fi
if [ -n "$found" ]; then
  echo "✖ nif-independent: prism-nif depends on forbidden packages:" >&2
  echo "$found" | sed 's/^/    /' >&2
  exit 1
fi
echo "✔ nif-independent: no prismqueer, mirror, LAPACK, BLAS or Fortran under prism-nif"
