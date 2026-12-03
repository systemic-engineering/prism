# coverage: every crate at 100%, every gap a reasoned skip

*prism, 2026-11-25 (laws, the first crate); 2026-12-03, every crate (Alex: "But I wanna hit 100% with explicit skips."; standing-002 rules 3 and 5). Checks: `checks.coverage-<crate>` (the gates), `checks.coverage-skips` (the filter on its fixtures). Filter: `nix/coverage-skips.sh`; its test: `nix/coverage-skips-test.sh`. Fixtures: `nix/coverage-fixtures/`.*

## The rule

Every crate prism owns is covered at **100% of its lines**. A line no test reaches is reached by a new test, made unrepresentable, or skipped by a marker in the source that says **why** and **in which category**. Leaving it uncovered is never the answer.

No number gates this. The gate is the list: every instrumented line either ran or is named in the crate's ledger. A percentage or a count of skips would be a scalar gate (standing-002, rule 3) and a bound to tune (rule 5), so neither exists here. The counts the checks print are labels ("by lcov DA records"), never thresholds.

Every crate's ledger is in `checks` and in `just gate` and `just test coverage` (the push gate). The workspace floor that stood in until prismqueer closed (`coverageFloor` 94, `checks.coverage`, `checks.ratchet`) is gone (2026-12-03). The 94 left in `.github/workflows/ci.yml` is the shared CI workflow's (below, "CI").

## The mechanism

### Markers, in the source

```rust
// coverage: skip(<category>: <reason>)
the_one_line_skipped();

// coverage: skip-start(<category>: <reason>)
fn every_line_up_to_the_end_marker() {}
// coverage: skip-end
```

- `<category>` is one of:
  - `unreachable`: the types or the construction exclude it (an impossible arm, a defensive branch). Prefer making the state unrepresentable when that is a small, honest change.
  - `environment`: only an environment the tests can't have reaches it (an FFI fault, a platform, a network).
  - `feature`: only a feature set coverage doesn't build reaches it.
- `<reason>` says **why** no test reaches the code, not what the code is. It is required and non-empty.
- A marker is a comment on a line of its own. Nothing else in the source changes: no attribute, no `cfg`, no build flag.
- A marker never sits inside a block no test enters. llvm-cov gives every line of a zero-count region a `DA` record, comments included, so the marker line itself would be "uncovered, not skipped". Put the marker before a whole match arm (the match ran), or move the unreached code into its own `fn` with the markers around the item, and reach it from a line that runs (`.map_err(|e| refused(e))?`, `.then(|| …)`, `.ok_or_else(|| …)?`).

A line a test can reach gets the test. There is no category for "not tested yet".

### The runs: `coverageRun`, one per crate

Each crate's own tests run once, instrumented: `cargo llvm-cov --workspace` with every other member `--exclude-from-test`, so the run tests that crate only and the report keeps every workspace crate it compiles. prismqueer's run takes `--features lapack,fate`; the others take none (no other crate has those features). Its source is the crate, its local dependencies, its tests and the spec vectors, over crane's stubs of the rest, so an edit reruns only the runs that compile the edited crate. Its output is the run's lcov (repo-relative `SF:` paths, `nix/lcov-paths.sh`).

### The ledgers: `coverageLedger`, `checks.coverage-<crate>`

A crate's ledger reads the runs of every crate whose tests can reach it: its own and its dependents'. laws's own tests reach 2405 of its 5988 lines (by lcov DA records, `cargo llvm-cov -p prism-laws`); the rest is reached from prismqueer's tests, and that counts.

| Check | Reads the runs of |
|---|---|
| `coverage-laws` | prism-laws, prism-mcp, prismqueer |
| `coverage-chorus` | chorus, prism-mcp |
| `coverage-echo` | echo, prism-mcp |
| `coverage-mcp` | prism-mcp |
| `coverage-projections` | prismqueer-projections, prismqueer (prismqueer's compile runs its derives) |
| `coverage-prismqueer` | prismqueer |

The runs are joined with a newline between them: cargo-llvm-cov's lcov ends without one, and joined bare the next run's first `SF:` line lands on `end_of_record` and its lines on the file before it.

terni (`imperfect/`) is a submodule with its own repository; its gaps are that repository's (59 lines, by the same count), and it has no ledger here.

### What the split buys

MEASURED, 2026-12-03, on `reed/coverage-ledger`, one uncommitted comment line appended to a crate's `src/lib.rs`, then `nix build --no-link --max-jobs 3 --cores 4` of the five passing ledgers (new) and of `checks.coverage` (old, the whole workspace in one run), each under the heavy-job lock, wall seconds (`date +%s`; the script is the builder's, not in the repo):

| Edit in | New: what rebuilt | New | Old |
|---|---|---|---|
| prismqueer | prismqueer's run; the laws and projections ledgers | 40 s | 76 s |
| echo | echo's and prism-mcp's runs; the echo, mcp, chorus and laws ledgers | 31 s | 77 s |
| laws | laws's, prism-mcp's and prismqueer's runs; all five ledgers | 53 s | 79 s |
| nothing (warm) | nothing | 5–7 s | 2–18 s |

An edit to chorus or echo no longer reruns prismqueer's suite, and a prismqueer edit no longer reruns chorus's (its SLH-DSA anchor) or echo's. `checks.coverage` left the gate with the 94 (2026-12-03), so the gate builds the per-crate runs only. One warm run of the new set exited 1 in 7 s and didn't reproduce in three reruns; its log wasn't kept.

### The filter: `nix/coverage-skips.sh <lcov> <root> <prefix>`

It keeps the `DA:` records under `<prefix>` (`laws/src`, `echo/src`, …), reads every source under `<prefix>`, measured or not, and drops the lines inside skips. It fails unless:

1. **Every marker parses, with a category and a reason.** A missing category ("a skip without a category"), an unknown one ("unknown category 'untested'"), an empty reason, a bare `skip`, a marker it can't read and a marker after code on the same line all fail, at file:line.
2. **Every region is well formed.** No `skip-start` or `skip` inside a region, no `skip-end` without a region, no region open at the end of a file, no `skip` followed by another marker, no `skip` on a file's last line.
3. **No skip is stale.** A skip over a line that ran ("stale skip, covers executed code") or over no instrumented line ("stale skip, no lines under it": a comment, a blank line, a file the lcov doesn't name) fails: a skip says no test reaches this code, and either makes the reason a lie. A region that crosses into covered code is refused for the covered lines.
4. **Every other line under `<prefix>` ran.** Each one that didn't is named, all of them: "uncovered, not skipped: `<file>:<line>`".

A line counts as instrumented when the lcov has a `DA:` record for it; a skipped line counts once however many regions llvm-cov puts on it; the largest count across the joined runs wins.

### Its outputs

`checks.coverage-<crate>`'s `$out` is a directory:

- `skips.txt`: **the ledger**, one line per skip, sorted: `file:first-last`, the number of lines skipped, the category, the reason, tab-separated. Empty when there are no skips.
- `summary.txt`: the verdict, `<prefix>: every line executed or skipped (by lcov DA records: H executed, S skipped in K skips)`.

### The filter's own tests: `checks.coverage-skips`

`nix/coverage-fixtures/<case>/` is a tiny lcov (`cov.lcov`), its sources, `expect` (`ok`, or one `refuse: <text>` line per reason the filter must give), and optionally `prefix` (default `laws/src`) and the exact `ledger`. `nix/coverage-skips-test.sh` runs the filter on each: accepted cases pass with their ledger; each refused case fails, and its stderr holds every reason.

- Accepted: no skips (`ok-none`), one line (`ok-skip`), a region with a blank line inside (`ok-region`), one skip of each category under `echo/src` (`ok-categories`); each beside an uncovered line outside the prefix.
- Refused, a reason or category missing or unreadable: `empty-reason`, `blank-reason`, `bare`, `empty-region-reason`, `unparsed`, `trailing`, `no-category`, `bad-category`, `empty-category-reason`.
- Refused, a stale skip: `covered` (one executed line), `region-covered` (a region over two `fn`s, one of them run), `nothing-under` (a blank line), `unmeasured-file` (a file the lcov doesn't name).
- Refused, shape: `unclosed`, `stray-end`, `nested`, `doubled`, `at-eof`.
- Refused, the gate: `uncovered` and `ok-skip-partial` (each uncovered line named), `no-data` (no records under the prefix), `missing-source` (the lcov names a file that isn't there).

## The policy: a test, then a refactor, then a skip

1. **Ordinary code and accessors: a test.** Code that can simply be exercised is exercised. No skips here.
2. **Unreached branches and error paths:** construct the input and test it; or, when the branch can't happen by construction, **make the state unrepresentable** (Alex's rule) so the branch is gone. A skip only when neither is possible, and its reason names *why*.
3. **`Debug` and `Display`: a test that pins the text.** A stable printing is part of the interface; never skipped.
4. **A binary's `main`: run the binary.** Its exit codes and its failures (a write to a closed pipe, a read from a directory) are tested by spawning it.

## Where each crate stands (2026-12-03, `reed/prismqueer-ledger`)

Counts by lcov DA records, from the check named (MEASURED, `nix build .#checks.aarch64-darwin.coverage-<crate>`).

| Crate | Executed | Skipped | Skips, by category |
|---|---|---|---|
| laws | 5988 | 0 | none |
| chorus | 677 | 1 | unreachable 1 |
| echo | 2546 | 5 | unreachable 2 (5 lines) |
| prism-mcp | 1312 | 9 | unreachable 5 (9 lines) |
| prismqueer-projections | 771 | 9 | unreachable 5 (5 lines), feature 1 (4 lines) |
| prismqueer | 11708 | 44 | unreachable 3 (24 lines), environment 5 (20 lines) |

The ledgers themselves (`skips.txt`) are each check's output; every skip's reason is in the source beside its lines.

### prismqueer: how its 475 closed

At `f170442` prismqueer had 475 lines neither executed nor skipped (MEASURED, the pending ledger), in 39 files. Read line by line, they closed this way (commits on `reed/prismqueer-ledger`):

- **Tests (a), most of them.** Accessors, `Default`s and `Display`/`Debug` (pinned by text), group laws (`fate::Strategy`'s Z/5), whole functions nothing called (`ffi::svd` with a nonempty matrix, `Weights::trained`, `Fate::transport_rust` called directly since coverage builds `lapack`), refusal branches built from their input (Rotation across rooms, parse errors by position, a projection in another space, a second erasure of a purged scope), and the `kernel` and `certify` guards called directly.
- **Test code no passing run reaches, rewritten (a).** About 60 lines: `other => panic!(…)` and `_ => panic!(…)` arms (now `assert!(matches!(…), "{r:?}")`, `is_partial`/`loss`/`ok`, or `assert_eq!` on the value), format arguments on their own line (captured as `{x}`), `if cfg!(target_os = …)` branches (now `#[cfg]`, so each platform compiles only its own), a falsification harness that returned `Failure` from branches a passing run never takes (now asserts in place), and loops over an empty vector (now asserting it is empty).
- **Made unrepresentable or merged (b).** `Fate::tick`'s and a test's `Failure(..) => unreachable!()` over an `Infallible` error (`into_focus` and an irrefutable pattern); `Optic::next`, the default's twin, and `Optic::smap`'s `unreachable!()` (matched by value); `if evals.len() >= 2` guards on a Laplacian of at least two vertices (join, spectrum); rotation's separate `Partial` arm of a join that never returns one; `Brain::restore`'s second early return (facts are evicted only with a Recompute after a commit: one let-else); coincidence's two identical `Agreed` arms behind a fragility threshold that only fed them.
- **Skipped, unreachable (b), 3 skips, 24 lines:** the Coherence tension (Fiedler 1973: no connected graph has λ₂ below the path's), the FiedlerRise gate's refusal in Phase 1 (one constant compared with itself; the gate stays until Alex decides), coincidence's apply refusal (one space by construction).
- **Skipped, environment (c), 5 skips, 20 lines:** the Laplacian spectrum's LAPACK refusal (tension, join, spectrum, settle's `Eigen::of`) and `phase_lock`'s (rotation): the inputs are symmetric, finite and shaped by construction, so only LAPACK failing to converge or prism's Fortran failing to allocate refuses.

Not in any lcov, so not in any ledger: code behind features coverage doesn't build. In prismqueer, the modules `fate::metal_runtime` (fate-metal), `fate::train` (fate-training), `lambda` and `pq`, 11 files, 2522 source lines (`wc -l`). A ledger can't name a line no build instruments; closing that needs a run with those features.

## History: laws, 2026-11-25

At `f98de6d` laws stood at 98.95% (5725/5786; 61 lines uncovered). The 61, and what answered each:

- **Accessors, tested:** `algedonic::Enclosure::hi`, `Evidence::site`, `Evidence::oids`; `hypothesis::LoopId::oid`, `Curvature::frames`; `measured::Measured::frame`, `Measured::method`; `metrix::Form::dim`, `RelativeSpectrum::unresolved`; `room::Q`'s `Coefficient::ring` and `Coefficient::times`.
- **`Debug` and `Display`, pinned:** `crystal::Crystal`'s `Debug`, `kleinos::Label`'s `Display`.
- **Branches and error paths, tested by constructing the input:** `ZPoly::square_free` and `QPoly::monic` of 0; the real roots of 0 (an empty Sturm sequence); `ZPoly::div_exact` of 0, and with a leading coefficient that doesn't divide; 𝔽ₚ's `gcd(0, 0) = 0` (the monic of nothing); Berlekamp on a linear polynomial; `Factorization::identify` on a constant's factorization (no factors: `Absent`), with a negative radius (`Unmeasured`), and with two roots of one factor in the window (`Ambiguous`); `room::quietest` of the empty graph (its minimal polynomial is 1: no kernel to divide out, `Silent`); `Form::congruent` by a P larger than the form (`WrongSize`); `relative_spectrum` with no budget (`Uncertified`, the rest `unresolved`); `Ruler::read` of an empty neighbourhood under `Max` (the unit, 0).
- **States made unrepresentable:**
  - `gl`'s echelon form asked a nonzero pivot for its inverse and carried an `if let` for a nonzero rational with none. The pivot search now finds the row whose entry *has* an inverse (`find_map` over `Q::recip`), which is exactly the nonzero test, so there is no second branch.
  - `metrix::relative_spectrum` factored the square-free part of its charpoly and kept an `Err` arm for `NotSquareFree`. The charpoly is monic, so nonzero, and the square-free part of a nonzero polynomial is square-free: the arm is the invariant `room::quietest` already states for the same call, `expect`ed with that reason.

The skip-count ratchet that laws carried then (`nix/laws-skips-max`, exactly the number of skipped lines) is struck: a count is a scalar gate, and the ledger already names every skip.

## Why not `#[coverage(off)]`

The attribute would say the same thing on the item itself, and llvm-cov would honour it. But it is unstable: rustc 1.94 (the pinned toolchain) rejects it with E0658, and `#![feature(coverage_attribute)]` would put the floor on nightly. A `cfg_attr` behind a coverage-only cfg still needs the feature gate on the build that sets it, so the instrumented build would be nightly and the measured code would not be the code the gate builds. Markers in comments change nothing the compiler sees, so the code measured is the code shipped, and the filter can hold them to rules the attribute has no way to: a category, a reason, and honesty against the lcov.

## CI

Pending (prism-Reed): the shared workflow's `coverage` input. Until it lands, CI still runs the 94.

prism's CI calls `systemic-engineering/ci`'s `rust-nix-check.yml` with `coverage_threshold: '94'`; that workflow runs `cargo llvm-cov --workspace --fail-under-lines <threshold>` (default `'99'`), then `nix flake check`, which builds every `coverage-<crate>` check. The threshold is a scalar gate the ledgers replace. Striking it needs an input in the ci repo that skips the Coverage step (for instance `coverage: false`, default `true`, with `if: ${{ inputs.coverage }}` on the step); then prism passes `coverage: false` and drops `coverage_threshold`. Dropping it without that input would fall back to the default 99.
