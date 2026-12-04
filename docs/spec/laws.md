# laws: prism's floor, as its own crate

*prism, 2026-11-25 (mirror-034, converged: "`prism/laws`"; Alex chose R2 for room's float half). Package `prism-laws`, lib `prism_laws`, directory `laws/`, a sibling of `echo` and `chorus`. Check: `checks.laws-independent` (`nix/laws-independent.sh`). Scan: `laws/tests/floor.rs`.*

## Why: the lab/floor comma

prismqueer was two things at once, and features drew the line between them:

- **The floor** is what a verdict rests on: exact, small, auditable, no native numerics, no proc-macros. `echo` and `chorus` were born that way.
- **The lab** is where ideas are tried: `fate`, `bundle`, `spectral`, `spectral_dimension`, the Kuramoto rotation, the float readings, the derives.

Three symptoms of one seam (mirror-034):

1. The `exact` feature drew the floor *inside* the lab by `cfg`. prism-mcp's `check` and `measure` then carried the lab's dependencies (syn, quote, proc-macro2, terni-macros), though no law uses them.
2. `measured::measure_under(window: Oid, …)` was the lab bending its API for the floor.
3. Coverage measured floor and lab as one number, and the lab's uncovered lines hid the floor's.

A crate is the boundary: what `laws` doesn't depend on, no law can call.

## Contents

| module | what it holds |
|---|---|
| `oid` | the identity law: `Oid`, `Scope`, BLAKE3 keyed by scope (docs/spec/identity.md); `ScopeKey` (the holder's capability, zeroed on drop by `zeroize`, the floor's one dependency for it, since the floor forbids `unsafe`) and `ScopeId` (brain.md, "Keyed scopes and erasure") |
| `crystal` | `Crystal`: settled bytes and their address (it was `brain::Crystal`; `crossing` replays over it) |
| `room` | rooms and maps over ℤ, ℤ/n, ℚ/ℤ, ℚ; Smith, charpoly, minimal polynomial, `quietest`, `solve`, `classify`, `bounds`, `holes` |
| `field` | groups, lattices, graphs, faces, `check_flat`, `check_flat_by` |
| `gl`, `poly` | GL(n) over ℤ and ℚ; exact polynomials, Sturm isolation, factoring, and the two judges `Roots::locate`, `Factorization::identify`; `gl::spectrum`, the exact spectrum of any square matrix (charpoly factored over ℚ under a budget, non-real roots kept as factors): rule 4's second reader beside the lab's dsyev, failing loudly (a typed `Partial`) where dsyev failed silently (`docs/spec/lapack-failures.md`, "Asymmetric input, now refused") |
| `agreement` | the kernel check: a selection against exact relations |
| `metrix`, `measured` | a frame's ruler, certified by exact LDLᵀ; the precision matrix estimated over ℚ, with `measure_under(window: Oid, …)` as the primitive and `measure(&Ruler, …)` wrapping it |
| `hypothesis`, `kleinos` | frames and hypotheses; the pushout along spans |
| `hold`, `flip`, `navigation` | the HOLD law; the flip point; K3 over `Membership` |
| `crossing` | replayed edges and claims |
| `algedonic` | the seals: `Ruler`, `Signer`, the drafts, `Calibration`, `Independence`, `persist`, `cross`, `Enclosure` (with the judge `Enclosure::of_floats`) |

Everything else stays lab, in prismqueer: `discoball`, `audit`, `brain` (but `Crystal`), `dependency`, `spectral`, `band`, `ffi`, `fate`, `bundle`, `flux`, and the measured halves below.

**Fate chooses order, never truth** (mirror-031 item 7; Seam's `S_FateOrderOnly`; standing-002 rules 1 and 3). Fate is lab and legacy to be transformed, not removed. It picks which candidate runs next among the ones it is given, and a wrong pick costs time, never a verdict. So no Fate surface returns a pass or a fail:

- **Fate's output is an order.** `Decision::order()` ranks the five candidates by probability, ties in declaration order, led by the choice; `FateOutput.order` carries it.
- **The holonomy is a reading beside the step.** `FateOutput.holonomy_reading` is `read_holonomy(delta, HOLONOMY_RULER)`: the located per-dimension delta, its Frobenius magnitude, and the band (`TooShallow`/`Healthy`/`OverCutting`) under the declared ruler `"fate.holonomy.berry-phase"` (Berry phase 0.847, cuts 0.1 and 10; unsigned, chooser not recorded). It was `FateOutput.health`, which `flux::pillar::of_health` turned into Pass/Partial 0.5/Fail; both are retired, pinned by compile_fail doctests in `fate::feature` and a source scan in `prismqueer/tests/fate_composition.rs`.
- **`flux::pillar::viability`** (and `viability_of_magnitudes`) reads the last `omega` magnitudes under a declared `ViabilityRuler { name, theta, omega, chooser }`: one reading per tick, located by `from`, never summed, or `NotRun { have, omega }` when the history is short (it was a `confidence` fraction). `theta` rides with each reading; nothing in flux compares against it. A caller that wants a judgement makes it under the ruler it declared.
- **Fate orders the holes** (prism-030). `fate::order(&[Candidate]) -> Result<Ranking, Refused>` ranks open half-edges, mirror's signals with no traced response yet, by which one to look at next. It never says whether a hole is "really" empty. The floor, by type:
  - **A `Candidate` is `{ signal: Oid, cone: Oid, head: Features }` and nothing else.** No field can hold a person. `signal` is the signal's address, never the addressee's: a person never enters a uuid (Mara, 11-22). The type's docs state the floor because prism can't stop an `Oid` from being someone's id; Seam's invariant is the second reader.
  - **One cone per ranking.** Candidates from two cones are `Refused::MixedCones { first, other, at }`, never ranked together (mirror rev 68). An empty input gives an empty ranking.
  - **One signal, one place.** A signal twice in one cone is `Refused::DuplicateSignal { signal, first, at }`, at the earliest repeat: ranking both counts it twice, and dropping one is a silent drop (prism-030 item 4). When an input holds both faults, the one at the smaller index refuses; at one index, the cone is checked first.
  - **The result is a permutation.** `Ranking` has private fields, and only `order` builds it. It holds every input index exactly once, with nothing dropped, added or filtered. A seeded property test checks the permutation law, and three mutations are caught (dropping the last candidate, breaking ties by input order, accepting mixed cones).
  - **No status change.** `order` reads its candidates through `&[Candidate]`. compile_fail doctests pin that it isn't a `fn(&mut [Candidate])`, and that no write can go through the shared slice.
  - **No path to an action.** `Ranking`'s methods return the permutation, the scores, the cone, the ruler and counts: never an `Imperfect`, a verdict, a `Result` or a message. A source scan pins this. The ranking is the sender's view of their own open signals, and never pings, nudges or escalates (LICENSE v1.1 §3.2.1 and §3.3.1).
  - **Closing a hole is a signature, never a rank.** It is closed by the addressee's response or the sender's withdrawal. Horizon expiry stays `maybe`. Both are mirror's, and a `Ranking` carries no horizon verdict.
  - **The ruler is declared.** `ORDER_RULER` (`"fate.order.casimir-active"`, unsigned, chooser not recorded):
    - it scores with `feature::casimir`, C₂ over the six active dimensions under `CASIMIR_EIGENVALUES`, and the dark ones are read by nobody;
    - the head *is* Fate's 16-dimensional `Features`, and mapping a spectral head into it is the caller's job;
    - the larger score comes first;
    - ties go to the least `signal`, then to input position.

    The per-candidate scores sit beside the permutation as readings. Floats may reorder non-tied candidates across platforms, which costs time, never a verdict, so the tests pin the laws and the tie-break, never a float order.
- **`ManifoldLoss::active_trace_conserved(tolerance) -> bool` is gone** (prism-030 item 2). It read a scalar against an undeclared line, and only its own test called it. `active_trace` and `dark_trace` stay as readings. A compile_fail doctest in `fate::manifold` pins the removal.
- **`fate::derive::crystallize`** returns `Imperfect<Fate, Infallible, Located<Vec<Converged>>>`: `Success` when an iteration's max eigenvalue delta fell strictly below the declared tolerance, `Partial` with `Converged { max_delta, tolerance, iterations, max_iterations }` when the iterations ran out. Its old `ConvergenceLoss` netted two runs (max of deltas, sum of iterations); `Located` keeps both.

- **`Fate::resolve` stops at a fixed point** (standing-002 rule 3; mirror-Reed: "a stop is a fixed point, never a number crossing a line"). `resolve_ending` returns `Resolved { decision, ending }`, `Ending = Dispatched { depth } | FixedPoint { depth } | Exhausted { max_depth }`: a non-Fate leader is dispatched; Fate leading with the same `order()` as the depth before is the fixed point, and the best non-Fate model is dispatched; out of depth is exhausted. `FateOutput.ending` carries it. The `entropy_threshold = 1.0` stop is gone; `entropy5` is a test-only reading.
- **`Decision` has no confidence.** What Fate says is the order. `distribution` stays (the weights `settle` needs) and names its ruler, `read_under`: `SELECTOR_SOFTMAX` (`"fate.selector.softmax"`), or `BEST_NON_FATE` once Fate's entry is zeroed and the rest renormalised. Both unsigned.
- **`update_connection(cut: WeightCut)`**: the cut a dimension's strongest Introject weight must be above is a declared `WeightCut { name, above, chooser }`, kept beside the kernel it shaped (`Fate::connection_cut`).
- **Fate's transport loses dimensions, located.** `Transport for Fate` has `Holonomy = Dropped<usize>`: the dimensions the kernel did not keep that held something (the Fortran path: the dimensions the projection moved). It was their summed mass, a `ScalarLoss`.

## Losses carry their ruler (standing-002, P4–P6)

*prism-Reed, 2026-12-04, branch `reed/scalar-loss-retired`.* Standing order 002, rule 1: no number without its ruler; rule 3: no number as a gate. terni 0.8 took the bare numeric `Loss` impls out (`Readings`, `Located`, `Measured`); prism's own `ScalarLoss` went with this change. What each number became:

| was | is | ruler |
|---|---|---|
| `Optic`'s default `L = ScalarLoss` | `OpticLoss = Located<Vec<Unmatched>>` | none needed: located |
| `OpticPrism`'s non-match, `ScalarLoss(∞)` | one `Unmatched { prism: Oid }`, at the prism's address | none needed: located |
| `Transport` holonomies (`ScalarLoss`) | `Dropped<T>` (located set; `Metric` by symmetric difference) or `Magnitude` (readings under a `NamedRuler`; `Metric` by `|a − b|` under one ruler, total across rulers) | `SymmetricDifference` / `AbsoluteDifference` name the comparison; a `Magnitude`'s readings each carry their `NamedRuler` |
| `scalar_loss::Unnamed`, the flux blanket impl that dropped it | gone: the blanket impl reads the value, which names its own ruler | |
| `chaos::ScalarChaos`, `Observation.chaos`, `Question.chaos` | `Reading = Readings<f64, NamedRuler>` | the caller's |
| `ScalarConnection` (compose adds), `Carrier::norm -> ScalarLoss` | `ReadConnection { loss: Reading }` (compose joins); `Carrier::Norm: Loss` | the readings' |
| `trace::Step.loss: ScalarLoss` | `Step<L = OpticLoss>`, `Trace<L = OpticLoss>` | the beam's |
| `ReductionLoss { steps, budget_remaining }` (adds steps, mins budgets) | `Readings<usize, Budget>`, `Budget { steps, chooser }` | the budget |
| `ManifoldLoss::is_zero`'s hidden `1e-12` | `MANIFOLD_ZERO_BAND` (`ZeroBand { name, width, chooser, note }`), `ManifoldLoss::zero_band()` | `"fate.manifold.zero-band"` |

`NamedRuler { name, method: Option, chooser: Option }`: `NamedRuler::unsigned(name, method)` where nobody signed it, `NamedRuler::undeclared(name)` where nobody said what the number is. An undeclared ruler is never filled in with a meaning that isn't there.

**The rulers nobody signed** (the signature worklist): `SELECTOR_SOFTMAX`, `BEST_NON_FATE`, `MANIFOLD_ZERO_BAND`, `bundle::examples::PERM_FRONT`, and from before, `HOLONOMY_RULER` and `ORDER_RULER`; every `Budget::unsigned` and `WeightCut::unsigned` in the tests. **Undeclared** (no method said): `bundle::examples::FLUX_STRATEGY` (the strategy's shift read as a magnitude, a fixture) and the test fixtures' callers' chaos (`observation`, `observer`, `recursion`, `chaos`, `connection`, `autopoietic_loop_integration`, `flux_ouroboros`'s `FIXTURE`).

**P6, the loss scan** (`prismqueer/tests/loss_scan.rs`, in the suite). Every crate's `src/` but terni's, outside comments: each `impl … Loss for X` (or `Chaos for X`) is listed with a law test; no listed type is a struct of one numeric field or a numeric alias; no `combine` body holds `+`, `add` or `sum`. The law per impl: `zero()` is the identity and reads zero, `total()` absorbs, `total()` is neither `zero()` nor reads zero. Seven impls: `Dropped`, `Magnitude`, `Sampled`, `Tail`, `Progression`, `ManifoldLoss`, `Unmeasured`. Two are open design questions, named in the scan's `OPEN` with their reasons, and pinned so a stale entry fails:

- **`ManifoldLoss`'s `combine` adds** its two deltas. For displacements that is composition (`between(a, b) + between(b, c) = between(a, c)`), not readings netted under two rulers. A list of deltas would keep each step and lose the telescoping. Alex's call.
- **`Unmeasured` is the trivial monoid** (prism-019 #1): its `zero()` is its `total()`, and neither reads zero, on purpose, so a step that measured nothing never reads lossless. It breaks "total ≠ zero" by design. Alex's call whether that law admits it.

**prismqueer re-exports every moved module at its old path** (`prismqueer::room`, `prismqueer::brain::Crystal`, …), under the same features as before, so its users and its tests reach the laws unchanged. Its `exact` feature keeps its meaning: the certified path, now `laws` re-exported, plus `discoball`.

## The float half under R2: the lab owns the float carrier

Rust's orphan rule welds a generic type's admissible entries to the crate that defines the entry trait: `impl Entry for f64` could only live in `laws`. So the floor admits no float entry at all, and the lab brings its own:

- **`prismqueer::room::F64(pub f64)`** (name provisional, Alex's) implements `prism_laws::room::{Coefficient, Entry}`. A measured map is `Map<A, B, F64>`, a measured mirror `Symmetric<A, F64>`. `F64` is not `Exactly`: no `solve` over it.
- **The float methods are extension traits in prismqueer**, behind `lapack`:
  - `room::Measure` (an exact entry's reading), `room::Measuring` (`measure` on `Map` and `Symmetric`), `room::Resonant` (`decompose`, `spectrum` by dsyev);
  - `kleinos::Fiedler` (`fiedler`);
  - `field::Transports` (`Field::transports`, on spectral's simple graph).
- **`RoomError` carries no lab type.** `Unmeasured(ffi::Fault)` left the floor. A LAPACK reading (`decompose`, `spectrum`, `fiedler`) fails only to measure, so it returns the lab's `ffi::Fault` itself: every caller had matched `Unmeasured` and called the other variants unreachable.
- **What the floor gives the lab to read with, all generic, none float:** `Map::column_major` (the stored entries) and `Map::entrywise` / `Symmetric::entrywise` (the one explicit change of entry type), `Symmetric::map`, `Field::simple` (a connection on a simple `field::Graph`; the lab's `Field::transports` is it on spectral's graph), `check_flat_by` (flatness under a caller's named predicate; `check_flat` and the lab's banded `check_flat_within` are both it), `Crystal::shared_bytes`, and `field::complex_oid` made public. A measured map's entries are copied into LAPACK's `f64` layout at the call (O(n²) beside dsyev's O(n³)); the floor has no `unsafe` to avoid it.
- **What stays lab beside a law:** `field::FieldPrism` / `ScalarPrism` (over the lab's `Prism`), poly's `From<flux::pillar::Budget>`, and `Oid`'s serde on the pq wire (`pq::oid_wire`, the string as it is, what `#[serde(transparent)]` on `Oid` said).
- **The newtype is where provenance goes next** (contract rule 7: a measurement names its machine and method). Not built here; `F64` is a bare carrier for now.

## Judges: a law may read a measurement, beside itself

"No float entry" is not "no float anywhere". Some laws exist to *judge* a measurement against the exact: they take the measured value as an argument, read it as the dyadic rational it is, and answer exactly. They live in `laws`:

| judge | judges |
|---|---|
| `poly::Roots::locate(measured, radius)` | which exact root a measured value is |
| `poly::Factorization::identify(measured, radius)` | which exact algebraic number it is |
| `algedonic::Enclosure::of_floats(lo, hi)` | the enclosure a measured interval is |

**The rule, enforced by `laws/tests/floor.rs`:** `f64` appears in `laws/src` only as the type of a parameter of a named judge, and each such parameter appears in the judge's body exactly once, as the argument of `BigRational::from_float`. So `f64` is never an `Entry`, never stored in a law type, never returned, and never computed in. `f32` and a `Float` bound appear nowhere. The judges are a fixed list in the scan: a new one is a visible change, not a file exemption.

`band` (certifying a measured spectrum against the exact characteristic polynomial through ε-bands) computes in floats and stays lab: it reads, it isn't a law over exact values.

## Independence: `checks.laws-independent`

In echo's shape, on `laws`'s own resolve: `cargo tree -p prism-laws -e normal,build,dev --target all`, with the package facts (`links`, proc-macro targets) from `cargo metadata`. Refused:

- any proc-macro package (a target of kind `proc-macro`): so no syn, quote, prismqueer-projections, terni-macros;
- anything serde or JSON (`*serde*`, `*json*`), any mirror crate, prismqueer;
- anything LAPACK, BLAS or Fortran, by name or by `links`;
- `cc`, except as blake3's own build-dependency (its SIMD, as in `checks.prismqueer-exact`).

The tree is read strictly and fails closed, as prism-mcp's is. The check also builds `prism-laws` alone without the native environment, and refuses a fixture for each reason.

The dependencies are blake3 (`=1.8.7`), num-bigint, num-rational, num-integer, num-traits and terni with `default-features = false, features = ["fractal"]` (`Imperfect` and `Membership`, without `terni-macros`). No dev-dependencies.

**prism-mcp depends on `laws`, not prismqueer.** Its guard refuses prismqueer again, by name.

## Coverage

`laws/src` is measured on its own, as a number beside the workspace's. The lab's uncovered lines no longer hide the floor's. The floor is held at 100% of its lines, every gap an explicit, reasoned skip (docs/spec/coverage.md): `checks.coverage-laws` reads the instrumented runs of prism-laws, prism-mcp and prismqueer through `nix/coverage-skips.sh`. No count of skips gates it; the ledger names each one.

## Relation to `prism.spec` and mirror

- **`prism.spec` declares a system; it requires laws** (mirror-034 §2: Mara's grade of the release `.spec`). The floor crate is what it requires: `requires law <address>` for each law here.
- **The target surface for a later step** (mirror-034 §3, after mirror-033's wire): one module per law family, each with its `docs/spec/<module>.md` and its vectors as data, in a mirror-readable text form (typed fact lines, sorted, one printing per value); an index of laws by content address (the statement's and the vectors'), so a `.spec`'s `requires` can point at one, and a change to either is a HOLD on every `.spec` that requires it. Vectors generated independently of the code they test, as echo's are.
- **The line:** `laws` never depends on mirror. If mirror later reads, checks or generates it, that's the test path: transport, never the judge. The laws stay prism's.
