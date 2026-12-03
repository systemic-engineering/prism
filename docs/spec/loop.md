# The loop and the silicon

*prism, 2026-12-03. Taut, for prism-Reed, at Alex's question: "How can the computation match the shape of the silicon?" Measured on `main` `a17f2ff` in the worktree `.worktrees/gate`.*

Standing-002 rule 2 applies to every figure here. **MEASURED** means Taut ran it, with the command named in the row or in [How it was measured](#how-it-was-measured). **ESTIMATE** means not run; its basis is given. Every wall time was taken on a shared machine, with the 1-minute load average between 4 and 46 (other sessions, and at one point Seam's model checks in the nix store). So the times are labels, never bounds.

## The machine (MEASURED: `sysctl`, `vm_stat`, `top -l 1`, `nix config show`, `df`, Taut)

| | |
|---|---|
| CPU | Apple M1: **4 performance + 4 efficiency cores** (`hw.perflevel0/1.physicalcpu`); L2 12 MB (P), 4 MB (E) |
| Memory | **16 GB**. At the start: 15 GB used, 3.9 GB wired, 6.0 GB in the compressor, 214 MB unused. **Swap 28.0 of 28.7 GB used** |
| Memory bandwidth | ~68 GB/s (ESTIMATE: Apple's M1 LPDDR4X figure, not measured here) |
| Disk | internal SSD (Apple Fabric), 927 GB, 81% used, 180 GB free; `/nix` on the same volume |
| Background | `fseventsd` at 100–112% of a core and 0.85–1.0 GB RSS for the whole session; load average 7.7–46 while measuring |
| nix | `max-jobs = auto` (8), `cores = 0` (each build gets all 8), **`sandbox = true`**. `docs/spec/checks.md` still says the darwin sandbox is off; it no longer is |
| cargo | `CARGO_TARGET_DIR=/Users/reed/.cargo-target` in the shell: 9.5 GB, 52,491 files in `debug/deps`. `just` overrides it with `<checkout>/target`. A bare `nix develop -c cargo …` doesn't |

## The loop (MEASURED: `measure.py`, one serial builder-gate cycle, Taut)

"Cold" is the builder's real cycle. It's a fresh `just worktree` (target seeded from main's) with an uncommitted one-line comment edit to `laws/src/lib.rs`. That edit misses every nix check, because laws is upstream of all of them. The dependency derivations (`gateDeps`, `coverageDeps`, `releaseDeps`) hit. "Warm" is the same thing, rerun with nothing changed. The nix steps ran with `--max-jobs 1 --cores 4`, as builders run them, one `nix eval` (the eval split) and then one `nix build <drv>^*` each.

| step | cold wall | cold eval / build | cache (cold) | peak RSS (cold) | cores busy, avg / p90 (cold) | warm wall | warm eval / build |
|---|---|---|---|---|---|---|---|
| `nix develop -c true` | 11.0 s | all eval | – | 234 MB | 0.45 / 0.59 | 19.0 s | all eval |
| `just check` | 105.0 s | devshell ~11 s / clippy | target seeded | 784 MB (clippy-driver 332) | **1.07 / 1.83** (max 1.99) | 17.1 s | ~all devshell |
| `just test` (lapack,fate) | 450.5 s | compile 175 s (cargo) / run | target seeded | 1.14 GB (rustc 660) | **1.11 / 2.30** (max 3.27) | 301.7 s | compile 1.4 s |
| no-features `cargo check --workspace` | 31.3 s | | shared target | 819 MB | 1.49 / 2.71 | 25.8 s | |
| `checks.coverage` | 216 s | 3.8 / 212.1 s | miss (1 drv) | 1.28 GB (rustc 996) | 1.56 / 2.84 | 10.6 s | 8.8 / 1.8 s |
| `checks.laws-coverage` | 5.5 s | 3.6 / 1.9 s | miss | 22 MB | – | 11.4 s | 6.9 / 4.5 s |
| `checks.packages-built` | 74.6 s | 3.1 / 71.5 s | miss (3 drv) | 779 MB | 1.66 / 3.24 | 10.9 s | 9.4 / 1.5 s |
| `checks.laws-independent` | 54.6 s | 3.2 / 51.4 s | miss | 881 MB | 1.21 / 2.44 | 8.3 s | 5.8 / 2.5 s |
| `checks.echo-independent` | 9.8 s | 5.8 / 4.0 s | miss | 73 MB | – | 6.4 s | 3.7 / 2.7 s |
| `checks.prism-mcp-independent` | 6.9 s | 2.5 / 4.4 s | miss | 68 MB | – | 11.0 s | 7.6 / 3.4 s |
| `checks.prismqueer-exact` | 182.8 s | 2.4 / 180.4 s | miss (145 crates from scratch: `cargoArtifacts = null`) | 1.21 GB | **2.04** / 3.04 | 4.4 s | 3.7 / 0.7 s |
| `checks.doctest` | 122.5 s | 5.5 / 117.0 s | miss | 847 MB | 0.98 / 2.19 | 7.7 s | 6.3 / 1.4 s |
| **cycle** | **≈ 1271 s** | nix evals 29.9 s | | **max 1.28 GB** | **never above 4.9 over 2 s** | **≈ 434 s** | nix evals 52.2 s |

"Cores busy" sums the CPU time of the step's own processes and the nix build users' processes, sampled every 0.5 s, over 2 s windows. It's a lower bound, because a process that lives less than 0.5 s is missed. `rusage` of the waited children reads higher: `just check` 152.9 CPU-s over 105 s is 1.46 cores, and `just test` 689.5 over 450.5 s is 1.53. Where `peak RSS` names a process, that's the largest single process.

**Where the time goes in the warm `just test` (MEASURED):** 1.4 s compiling, about 269 s in libtest. The doctests (prismqueer 55, laws 52) take about 93 s of that and run one crate after another. The chorus `main` binary takes 65 s (79.5 s cold): its SLH-DSA anchor is signed once per process.

**Where the cold compile goes (MEASURED: `cargo test --no-run --timings` after a laws edit, Taut):** 57 s wall, 2.12 cores average. The critical path is laws lib (9.4 s), then prismqueer lib (12.2 s), then **prismqueer's `suite` test binary (32.1 s, alone at the end)**, plus prismqueer's lib test (16.4 s). The `suite` binary holds 26k lines of tests in one crate. It's a single rustc invocation, codegen-units 256 notwithstanding: the frontend is one thread.

## The answer: where the two don't fit

1. **The loop is a chain; the silicon is four wide.** No heavy step averaged more than 2.3 busy cores, and none reached 5 even for 2 seconds.
   - `just check` never used more than 2 cores. It's a serial crate chain (terni → laws → prismqueer), with clippy's single-threaded frontend on each.
   - The test compile ends in one 32 s rustc on the `suite` binary.
   - Four cores (the P cores) are what this loop can use. Eight never come into it.
2. **The serial invocations leave the cores idle between them.** Each `nix build` of one check builds one derivation at a time (`--max-jobs 1`) and evaluates the flake again (2.4–9.4 s each, 30–52 s a cycle). So the independent checks (coverage, prismqueer-exact, doctest, packages-built, laws-independent) wait in a line, each using 1–2 cores.
3. **Memory is the binding constraint, not cores.** Swap was full (28.0 of 28.7 GB) before the first step, so every extra GB of RSS is paid in compressor and swap I/O.
   - One step peaks at about 1.3 GB, which fits.
   - Eight concurrent builds with 8 cores each (nix's own default here) peaked at **3.5 GB** and added 628 MB of swap.
   - So the old `--max-jobs 1` was right about memory and wrong about cores.
4. **Work done twice or in the wrong place:**
   - **`prismqueer-exact` compiles 145 crates from scratch every time** (`cargoArtifacts = null`): 180 s cold, 2.0 cores.
   - **`nix develop -c cargo …` outside `just` uses the shared 9.5 GB target dir.** Builders' no-features step runs that way. The justfile's own comment measured that layout at 17–27 s per test binary launch (2026-10-30).
   - **`fseventsd` burns a core** the whole time, plausibly from the target/ and store churn (ESTIMATE: the busy time correlates; not traced).
5. **P vs E cores: not measured.** That needs `powermetrics` (root). ESTIMATE: with 1–2.3 busy cores of ours plus about 3 cores of background (fseventsd, browser, other agents), the heavy rustc runs mostly fit on the 4 P cores. A 5th concurrent job is the first that lands on an E core, at roughly a third of the speed (Apple's figures, not measured).

**So: match the width, not the count.** Run the independent derivations side by side, about three at once, each capped at 4 cores (the P-core count). Evaluate once. Widen the chain where it narrows: the `suite` binary and prismqueer-exact's from-scratch build. Keep peak RSS near 2 GB while swap is full.

## `just gate` (speedup #1, built)

`nix/gate.sh` evaluates every named check once, builds them in one `nix build --keep-going`, and prints one status per check (`pass`, `FAIL`, `BLOCKED (by …)`, `EVAL-ERROR`, `MISSING`) and the failing logs' tails. `just gate-test` tests it against `nix/gate-fixture`.

MEASURED (`measure.py`, Taut), the 8 builder checks plus the 4 small ones (coverage-skips, lcov-paths, ratchet, invariance):

| run | wall | eval / build | peak RSS | cores avg / p90 | swap | load |
|---|---|---|---|---|---|---|
| serial cycle, 8 nix steps, cold, `-j1 --cores 4` | 672.6 s (+ 8 dry-run probes) | 29.9 / 642.7 s | 1.28 GB | ≤ 2.04 per step | +241 MB | 6.5–13.8 |
| `just gate` cold, `-j1 --cores 4` | **402.5 s** | 5.1 / 394.9 s | 1.48 GB | 1.41 / 2.63 | +0 | 22.9 |
| `just gate` cold, `-j3 --cores 4` | **248.2 s** | 4.9 / 241.1 s | **2.10 GB** | **2.31 / 3.83** | +171 MB | 17.6 |
| `just gate` cold, nix defaults (`-j8`, cores 0) | 332.7 s | 85.7 / 244.7 s | **3.49 GB** | 1.65 / 3.80 | +628 MB | 4.2 |
| serial cycle, 8 nix steps, warm | 70.7 s | 52.2 / 18.5 s | | | | 14–29 |
| `just gate` warm (all 12 cached) | **20.4 s** | 9.6 / 5.0 s | 198 MB | | | 26.5 |

- **Struck: a first cold `-j1` run read 2259.6 s.** Seam's model checks (`nix flake check` with alloy and java) were running in the store at the time. It's kept here so the record shows it, and isn't used.
- **The default run's 85.7 s of eval is one observation.** The same evaluation took 4.9–5.1 s in the runs before and after it, so it's unexplained and left as a label.
- **The -j1 one-call gain over the serial cycle (673 s to 403 s)** is more than the 25 s of evals it saves. It sits within this week's load noise, so it isn't claimed as a law.

## The rest of the list (not shipped)

| # | item | number | recommendation | signature? |
|---|---|---|---|---|
| 2 | per-crate coverage | `checks.coverage` cold: 212 s; its compile 89 s ("Finished test in 1m 29s"); test runs in it: chorus 40 s, prismqueer suite and lib together about 60 s, echo 12 s (MEASURED, the cycle's build log). ESTIMATE: a prismqueer-only edit would skip chorus, echo, mcp and terni, about 60–90 s of the 212 s. A laws edit still reruns everything downstream | do it as standing-002's per-crate ledger; the remedy and the speedup are one change | **Alex**: it replaces the 94 floor (a gate) |
| 3 | `--max-jobs 1 --cores 4` | above: `-j3 --cores 4` 248 s and 2.1 GB, against `-j1` 403 s and 1.5 GB, and defaults 333 s and 3.5 GB | builders: `GATE_NIX_FLAGS="--max-jobs 3 --cores 4" just gate`. Proposal only, for `~/.os`: `nix.settings.max-jobs = 3; cores = 4;` | **Alex** for the machine config. Not a ruler |
| 4 | cargo-nextest | MEASURED (`cargo nextest run --workspace --features lapack,fate`, nextest 0.9.146 from the store, Taut): run phase **111.6 s** against libtest binaries about 165–176 s (×1.5); 1.81 cores avg, 4.89 max. But: no doctests (about 54–93 s, still needing `cargo test --doc`), and **one process per test re-runs chorus's `OnceLock` fixtures**: each anchor test took 40–49 s, 767 test-seconds in all | not yet. First make chorus's SLH-DSA anchor a pinned vector (as the openssl ones are), then nextest pays. Its slow-test list is useful today as a reading | no |
| 5 | slowest tests | MEASURED (nextest, one process each, under load): chorus `commitment::mutated_python_vectors_reject` 74.4 s; chorus `anchor::*` ×7, 40–49 s each; `flip::bisection_equals_scan…` 30.0 s; `flip::bisection_stays_within_the_log_bound…` 28.4 s; `spectral_dimension` torus ×2, 26 s; `steer::…does_not_read_the_last_bit` 26.2 s; `steer::…beats_blind_sampling` 16.4 s | shared fixtures, not counts: the anchor's signature computed once and pinned. Any lower iteration count (flip, steer, spectral_dimension) is a ruler change: a declared fast count locally and the deep count in CI | **Alex**, for any count (rule 5) |
| 6 | build config | ESTIMATE: `debug = "line-tables-only"` saves rustc codegen and .o I/O, maybe 5–15% of a compile. The basis: macOS's default `split-debuginfo = unpacked` already keeps DWARF out of the link, so the linker gains little. Not run, because it needs a full cold rebuild. `sha2` is already opt-level 3 (both 0.10 and 0.11 match the profile key); `blake3`'s NEON path is C built by `cc` at its own optimisation (ESTIMATE: little to gain). The darwin linker: not split out; the `suite` unit is 32.1 s of codegen and link together | try line-tables-only as one measured experiment when the machine is quiet | no |
| new | prismqueer-exact from scratch | 180 s cold, 145 crates, every time (`cargoArtifacts = null`) | give it a deps derivation of its own (`buildDepsOnly` under `--no-default-features --features exact`, without the native env) | no |
| new | the shared target dir | the no-features step runs outside `just`, in `~/.cargo-target` (9.5 GB, 52k files) | a `just nofeat` recipe, so it runs in `<checkout>/target` | no |
| new | the `suite` binary | 32.1 s alone at the end of every test compile | split it in two or three binaries along prismqueer's modules (ESTIMATE: the tail becomes about 12–16 s on 2–3 cores) | no |
| new | memory | swap full before any build | proposal: close the browser during gates, or fewer concurrent agents. That's Alex's machine, not prism's | Alex |

## How it was measured

- `measure.py LABEL -- CMD` (Taut's scratchpad, `loop/`) runs CMD and samples `ps` every 0.5 s. It takes CMD's descendants plus every `_nixbld*` process, records summed RSS and per-pid CPU-time deltas, and samples `vm.swapusage` and `vm.loadavg`. It writes one JSON line and a timeline.
- `cycle.sh TAG --max-jobs 1 --cores 4` runs the serial cycle above step by step under `measure.py`. For each nix check it runs `nix eval .drvPath`, then `nix build --dry-run` (hit or miss), then `nix build <drv>^*`.
- **What wasn't run:**
  - a truly cold store (`gateDeps`/`coverageDeps` misses, i.e. a `Cargo.lock` change);
  - an empty `target/` for `just check`;
  - P/E-core residency (`powermetrics`);
  - the line-tables-only rebuild;
  - a quiet machine. Every number above had other sessions beside it.
