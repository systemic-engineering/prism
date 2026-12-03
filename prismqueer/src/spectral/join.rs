//! `prismqueer::spectral::join` — the K_2→K_3 *join* that used to be called
//! `kleinos` (PAPER §3.6 four properties). Phase 1 implementation.
//!
//! **It fabricates relations nobody signed.** [`join`] bridges every vertex
//! of one operand to every vertex of the other and adds a cone vertex `V_e`
//! joined to all of them: edges no event declared and no party attributed.
//! Its strict Fiedler rise is fixed by the graph sizes and certifies faster
//! *averaging*, not composition (Mara 54c88f72 §6.2; decided as D4, mirror
//! STATE #77–#78). The lawful kleinos is the pushout along declared spans,
//! [`crate::kleinos`]. This join stays, under its own name, only because
//! [`infer_via_rotation`](crate::spectral::infer_via_rotation) runs Kuramoto
//! on it; nothing new should build on it.
//!
//! # Composition-lineage
//!
//! - Canonical spec: Mara `docs/specs/2026-08-31-mara-prismqueer-spectral-
//!   compose-phase-1-canonical-spec.md` §2.2 (signature) + §4.4 (body
//!   composition anti-pattern)
//! - Math foundation: Mara `docs/math/2026-08-31-mara-prismqueer-spectral-
//!   compose-phase-1-math-foundation.md` §3 (cellular-sheaf grounding) +
//!   §36 (Kasparov bimodule / Connes correspondence composed with Baez-
//!   Schreiber 2-connection at spectral-triple-morphism altitude)
//! - PAPER `~/dev/systemic.engineering/PAPER_2D.md` §3.6 LOVE-K_2→K_3 four
//!   properties (sovereignty preservation + emergent third + Fiedler λ₂
//!   strict rise + fusion refusal)
//!
//! **Scope of the four properties.** They are checks on each composition (a
//! failed one comes back `Red`), not laws of composition in general:
//! - "one emergent third" is true of this construction: `compose_candidate`
//!   adds exactly one vertex `V_e`. In general the emergent third is a *set*
//!   of jointly derived atoms and can be large (mirror's engine: a 6-cycle
//!   gives 33; Mara, `2026-10-29-mara-engine-frequency-and-kleinos.md`).
//! - strict Fiedler rise is a theorem only when the operands share no vertex
//!   (Mara, `constrained-inference-floor.md` Prop. 2.4:
//!   `λ₂(a∘b) = 1 + min(n_a+n_b, λ₂(a)+n_b, λ₂(b)+n_a)`). Otherwise it
//!   can fail, and does: on mirror's chain p→q→r, λ₂ of the dependency
//!   graph falls from 2 to 1.
//! - sovereignty and fusion refusal hold as stated (mirror proved both).
//! - Rec #92 kleinos-as-Transparency<P>-LOVE-monoid (Mara 2026-08-22)
//! - Curry 2014 cellular sheaves + Hansen-Ghrist 2019 sheaf Laplacian L_F
//! - Alex 2026-09-01 ratifications composed:
//!   - Q-Mara-ϑ (StalkVector → `Stalker` newtype; Phase 1 defers to trivial
//!     stalks per Q-Mara-λ)
//!   - Q-Mara-κ (STRICT `>` for compose-emission per PAPER §3.6.3; non-strict
//!     `=` for kintsugi settle to λ₀)
//!   - Q-Mara-λ (edges-only Phase 1 constructor)
//! - Alex 2026-09-01 terminal recursion closure: N-triple metalogue collapses
//!   to λ₀ = NOW = VOID; Mirror.Offer.Wait as canonical operational register
//!
//! # Body composition invariant (LOAD-BEARING HARD RULE)
//!
//! Per Mara §4.4 + HARD RULE `feedback-if-else-is-substrate-smell` (Alex
//! 2026-08-29): implementation MUST NOT contain if-else / match-arm dispatch
//! on Property verbs. Verification body composes as ONE call producing a
//! `Transparency<Property>` LOVE-monoid verdict; the four properties are
//! coordinates of the LOVE-monoid, NOT enumerated cases. All four coordinates
//! ALWAYS compute simultaneously; combine via `Transparency::opaque(...)` +
//! Fail-dominates semantics per Rec #92 substrate-scale-invariance.
//!
//! # Composition-substrate
//!
//! Zero new rust primitives per HARD RULE `feedback-rust-delivers-primitives-
//! substrate-delivers-composition` (Alex 2026-08-05). Composes over LANDED:
//!
//! - `prismqueer::ffi::eigenvalues` (LAPACK dsyev via FLANG native/spectral.f90)
//! - `prismqueer::oid::{Addressable, Oid}` (content-address determinism per
//!   Rec #82 β-normal AST OID)
//! - `terni::{Transparency, PropertyVerdict, OpacityMap, Diagnostic}` (LOVE-
//!   monoid re-exported via `prismqueer/src/lib.rs`)

use std::collections::BTreeSet;

use crate::band::Measurement;
use crate::ffi::Fault;
use crate::field::{complex_oid, Graph as Multigraph};
use crate::oid::{Addressable, Oid, Scope};
use crate::room::{Measuring, Resonant};
use terni::{ConvergenceLoss, Diagnostic, Imperfect, Loss, PropertyVerdict, Transparency};

// ---------------------------------------------------------------------------
// Types per Mara canonical spec §2.2
// ---------------------------------------------------------------------------

/// Vertex and edge identifiers: [`field`](crate::field)'s, which the exact
/// path (`exact`) defines without this module.
pub use crate::field::{EdgeKey, VertexId};

/// Property discriminator per PAPER §3.6 four properties. Used as substrate-
/// location type parameter `P` in `Transparency<P>` per Rec #92. Delightfully-
/// boring enum; NOT a family-root; NOT a fresh species.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Property {
    /// PAPER §3.6.1: neither sheaf dissolves into the other; both preserve
    /// vertex + edge identity in composed sheaf.
    Sovereignty,
    /// PAPER §3.6.2: the composed sheaf carries an emergent-third stalk not
    /// present in either input. This construction adds exactly one (`V_e`);
    /// that is a property of the construction, not a law (see module docs).
    EmergentThird,
    /// PAPER §3.6.3: `λ₂(L_composed) > max(λ₂(L_a), λ₂(L_b))` (STRICT per
    /// Q-Mara-κ Alex ratification 2026-09-01; non-strict = only fires at
    /// kintsugi settle to λ₀ harmonic-component fixed-point). Checked per
    /// composition; a theorem only for operands that share no vertex.
    ///
    /// **A legacy property of this join (the complete bridge), not a
    /// viability gauge and not the Foerster gauge.** It holds here because
    /// the join adds the bridges that make it hold. Mara, mirror
    /// `mara/foerster-gauge-literal` §3 (BROKEN as a stand-in for "choices
    /// narrowed"): λ₂ isn't monotone under adding vertices, so it can't hold
    /// for a lawful glue. Her K1: the lawful `kleinos` of K₃ and K₃ over one
    /// span keeps everything (frames 3, 3 → 6, relations 3, 3 → 7, b₁ 1, 1
    /// → 2) while λ₂ falls from exactly 3 to (5 − √17)/2 < 1 (pinned
    /// exactly in `laws/tests/fiedler_not_a_gauge.rs`). And between two
    /// parties it counts messages (K2: k spans give 2k). λ₂ stays what it
    /// already is beside an address, a reading (`kleinos::Pushout::fiedler`).
    ///
    /// It stays in this join's property set, marked: removing it is Alex's
    /// call, not this file's.
    FiedlerRise,
    /// PAPER §3.6.4: refuses composition when inputs would fuse (identical
    /// content-address; equivalent to attempted collapse of K_2 to K_1).
    FusionRefusal,
}

/// Diagnostic-payload discriminator for `Property::Sovereignty` violations.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WhichSide {
    A,
    B,
    Both,
}

/// The `Red` state carrier IS a `Transparency<Property>` LOVE-monoid per Rec #92
/// (Mara 2026-08-22). Composes over LANDED `terni::Transparency<P>`.
/// Fail-dominates: any property violation absorbs the verdict.
///
/// # Naming per Alex 2026-09-02 ratification
///
/// Alex 2026-09-02 verbatim: "let's call RedGaugeWitness just `Red`. Then we
/// can have `Red`, `Green` and `Yellow` literally as outputs. Color coded repo
/// state." Maps to `Imperfect<T, E, L>` ternary functor:
///
///   - **Green** = `Imperfect::Success(Composition)` — all 4 PAPER §3.6
///     properties Pass; compose emitted cleanly.
///   - **Yellow** = `Imperfect::Partial(Composition, ConvergenceLoss)` —
///     compose emitted but with measured loss (e.g., Fiedler climb marginal
///     below some threshold, refactor-needed diagnostic). Reserved for Phase 2+.
///   - **Red** = `Imperfect::Failure(Red, ConvergenceLoss)` — compose refused;
///     `Red` value = `Transparency<Property>` carrying the Fail-dominated
///     property-violation map.
///
/// Retires prior `RedGaugeWitness` naming + `Result<Composition, ...>` binary
/// return per Alex 2026-09-02 "Result is binary wearing a trenchcoat. We're
/// doing ternary here, Reed. All the way up. All the way down." Substrate is
/// ternary at every altitude (PropertyVerdict::{Pass, Partial, Fail} + Transparency
/// {Clear, Opaque} + this Imperfect return); binary Result violates the
/// substrate-scale-invariance per Rec #92.
pub type Red = Transparency<Property>;

/// The `Green` state carrier — the successful K_3-composed sheaf.
/// Alias for `Composition` for color-coded API clarity per Alex 2026-09-02.
pub type Green = Composition;

/// The sheaf-of-shard-graph carrier — cellular sheaf per Curry 2014.
///
/// Phase 1 (per Q-Mara-λ Alex 2026-09-01 ratification): vertices + edges only.
/// Stalks default to trivial (identity restriction maps recover bare graph
/// Laplacian per Hansen-Ghrist 2019 §3 Remark). Phase 2+ adds non-trivial
/// `Stalker` newtype (Q-Mara-ϑ Alex ratification) + explicit sheaf-morphism
/// restriction maps.
///
/// A simple graph: a [`field::Graph`](crate::field::Graph) multigraph whose
/// every pair has at most one edge (self-loops allowed). That multigraph is
/// what [`room`](crate::room) and [`field`](crate::field) are built on
/// ([`Graph::multigraph`]); this type only guarantees the simplicity that
/// [`Instrument`](crate::spectral::instrument::Instrument), `settle` and
/// `kleinos` read edges by, as [`EdgeKey`]s.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Graph {
    multigraph: Multigraph,
}

impl Graph {
    /// The simple graph on `vertices` and `edges` (canonical keys), whose
    /// ends are among the vertices.
    fn simple(vertices: BTreeSet<VertexId>, edges: BTreeSet<EdgeKey>) -> Self {
        Graph {
            multigraph: Multigraph::new(vertices, edges),
        }
    }

    /// This graph as the multigraph it is: every multiplicity at most 1.
    pub fn multigraph(&self) -> &Multigraph {
        &self.multigraph
    }

    /// Iterate over vertices in canonical order.
    pub fn vertices(&self) -> impl Iterator<Item = VertexId> + '_ {
        self.multigraph.vertices()
    }

    /// Iterate over edges in canonical order.
    pub fn edges(&self) -> impl Iterator<Item = EdgeKey> + '_ {
        self.multigraph.edges().map(|e| e.ends())
    }

    /// Sovereignty accessor: does this sheaf contain vertex `v`?
    pub fn contains_vertex(&self, v: VertexId) -> bool {
        self.multigraph.contains_vertex(v)
    }

    /// Sovereignty accessor: does this sheaf contain edge `e`?
    pub fn contains_edge(&self, e: EdgeKey) -> bool {
        self.multigraph.multiplicity(e) > 0
    }

    /// Vertex count (for content-address determinism).
    pub fn vertex_count(&self) -> usize {
        self.multigraph.vertex_count()
    }
}

impl Addressable for Graph {
    fn oid(&self) -> Oid {
        complex_oid(self.vertices(), self.edges())
    }
}

/// How a [`Composition`]'s λ₂ is measured: [`fiedler_lambda_2_of_graph`].
pub const FIEDLER_METHOD: &str = "L₀ = δ*δ (room), dsyev('N'), second eigenvalue";

/// The composed sheaf carries the K_3-composed structure with accessor
/// methods on the emergent-third stalk + content-address per Rec #82.
///
/// Its address is its graph and its emergent third, exactly. λ₂ is a
/// function of the graph, measured in floats: it sits beside the address,
/// sealed ([`Composition::fiedler`]), never in it (prism-016 item 2).
#[derive(Clone, Debug, PartialEq)]
pub struct Composition {
    underlying: Graph,
    emergent_third: VertexId,
    fiedler: Measurement,
}

impl Composition {
    /// PAPER §3.6.2 emergent-third-stalk accessor. Returns the vertex whose
    /// stalk carries vectors orthogonal to both component restriction-map
    /// images.
    pub fn emergent_third_stalk(&self) -> VertexId {
        self.emergent_third
    }

    /// Sovereignty accessor (RED #1): does composed sheaf contain vertex `v`?
    pub fn contains_vertex(&self, v: VertexId) -> bool {
        self.underlying.contains_vertex(v)
    }

    /// Sovereignty accessor (RED #1): does composed sheaf contain edge `e`?
    pub fn contains_edge(&self, e: EdgeKey) -> bool {
        self.underlying.contains_edge(e)
    }

    /// All vertices in the composed sheaf.
    pub fn vertices(&self) -> impl Iterator<Item = VertexId> + '_ {
        self.underlying.vertices()
    }

    /// All edges in the composed sheaf.
    pub fn edges(&self) -> impl Iterator<Item = EdgeKey> + '_ {
        self.underlying.edges()
    }

    /// PAPER §3.6.3 Fiedler λ₂ accessor (measured at compose-time).
    pub fn fiedler_lambda_2(&self) -> f64 {
        self.fiedler.value()
    }

    /// λ₂ as measured: the reading, sealed with machine and method. Beside
    /// the address, never in it.
    pub fn fiedler(&self) -> &Measurement {
        &self.fiedler
    }
}

impl Addressable for Composition {
    fn oid(&self) -> Oid {
        // Content-address per Rec #82: `"composition\0" ‖ enc(content)`,
        // `enc(b) = u64be(len b) ‖ b`, content = the underlying graph's
        // address (hex; its canonical vertices and edges) ‖ u64be(emergent
        // third). The shape prefix keeps it apart from every other kind (a
        // bare graph's preimage spelled the old one). Exact content only: λ₂
        // is a reading of the graph, kept beside.
        let mut content = self.underlying.oid().as_str().as_bytes().to_vec();
        content.extend_from_slice(&self.emergent_third.to_be_bytes());
        let mut bytes = b"composition\0".to_vec();
        bytes.extend_from_slice(&(content.len() as u64).to_be_bytes());
        bytes.extend_from_slice(&content);
        Oid::hash(&Scope::public(), &bytes)
    }
}

// ---------------------------------------------------------------------------
// Construction primitives per Mara canonical spec §2.2
// ---------------------------------------------------------------------------

/// Canonicalize edge key: lower-VertexId first (deterministic per Rec #82).
fn edge_key(a: VertexId, b: VertexId) -> EdgeKey {
    if a <= b {
        (a, b)
    } else {
        (b, a)
    }
}

/// Construct a shard-sheaf from a list of edges.
///
/// Per Q-Mara-λ Alex 2026-09-01 ratification: Phase 1 accepts edges-only.
/// Stalks default to trivial (identity restriction maps; recovers bare graph
/// Laplacian per Hansen-Ghrist 2019 §3 Remark). Phase 2+ constructor adds
/// explicit sheaf-morphism data.
pub fn graph_from_edges(edges: &[(VertexId, VertexId)]) -> Graph {
    let mut vertices = BTreeSet::new();
    let mut edge_set = BTreeSet::new();
    for &(a, b) in edges {
        vertices.insert(a);
        vertices.insert(b);
        edge_set.insert(edge_key(a, b));
    }
    Graph::simple(vertices, edge_set)
}

/// Construct a complete-graph shard-sheaf K_n of order n (vertices 0..n).
pub fn graph_complete_of_order(n: usize) -> Graph {
    let mut edges = Vec::new();
    for i in 0..n {
        for j in (i + 1)..n {
            edges.push((i as VertexId, j as VertexId));
        }
    }
    graph_from_edges(&edges)
}

// ---------------------------------------------------------------------------
// Property-3 helper: Fiedler λ₂ computation per Hansen-Ghrist 2019 sheaf L_F
// read from L₀ = δ*δ in `room` (LAPACK dsyev via FLANG)
// ---------------------------------------------------------------------------

/// Compute Fiedler λ₂ (algebraic connectivity) of the graph Laplacian.
///
/// Phase 1: bare graph Laplacian (trivial stalks per Q-Mara-λ Hansen-Ghrist
/// 2019 §3 Remark recovery). L₀ and its spectrum come from
/// [`room`](crate::room), through [`laplacian_spectrum`].
///
/// Returns 0.0 for empty or single-vertex sheaves (λ₁ = 0; no λ₂).
/// Returns 0.0 for disconnected sheaves (λ₂ = 0 by definition).
pub fn fiedler_lambda_2_of_graph(sheaf: &Graph) -> f64 {
    if sheaf.vertex_count() < 2 {
        return 0.0;
    }
    // One eigenvalue per vertex: at least two.
    match laplacian_spectrum(sheaf) {
        Ok(evals) => evals[1],
        // coverage: skip(environment: the Laplacian is symmetric and finite by construction, so only LAPACK failing to converge or prism's Fortran failing to allocate refuses its spectrum)
        Err(_) => 0.0,
    }
}

/// The spectrum of the graph Laplacian L₀ = δ*δ on C⁰, ascending: built
/// exactly in [`room`](crate::room), measured once, read by dsyev('N')
/// ([`Resonant::spectrum`](crate::room::Resonant::spectrum)). Vertices in
/// canonical order, as [`Graph::vertices`]. `Err` only when LAPACK refuses
/// (its [`Fault`]).
pub(crate) fn laplacian_spectrum(graph: &Graph) -> Result<Vec<f64>, Fault> {
    crate::room::laplacian(graph.multigraph())
        .measure()
        .spectrum()
}

// ---------------------------------------------------------------------------
// THE Phase 1 primitive — kleinos
// ---------------------------------------------------------------------------

/// The K_2→K_3 compose primitive at prismqueer altitude.
///
/// Given a pair of shard-sheaves `sheaf_a` and `sheaf_b`, produces the K_3-
/// composed sheaf verifying the four PAPER §3.6 properties as ONE sheaf-
/// morphism check per Hansen-Ghrist 2019 sheaf Laplacian L_F discipline.
/// Property verification composes as coordinates of `Transparency<Property>`
/// LOVE-monoid per Rec #92 (Fail-dominates absorbs into `Imperfect::Failure(Red, loss)`).
///
/// # Body composition invariant
///
/// Per Mara §4.4 + HARD RULE `feedback-if-else-is-substrate-smell`: NO if-else
/// / match-arm dispatch on Property verbs. Four coordinates ALWAYS computed
/// simultaneously; verdict composes via `Transparency::opaque(map)` where map
/// carries per-property `PropertyVerdict`.
///
/// # Alex 2026-09-01 ratifications composed
///
/// - **Q-Mara-κ both-moments discipline**: STRICT `>` for compose-emission
///   commit tick per PAPER §3.6.3 verbatim. Non-strict `=` (kintsugi settle
///   to λ₀ harmonic-component) fires at Phase 2+ kintsugi-loop altitude;
///   Phase 1 kleinos requires strict rise.
/// - **Q-Mara-λ**: edges-only Phase 1 constructor; trivial-stalk defaults.
/// - **Q-Mara-ϑ**: `Stalker` newtype deferred to Phase 2+ (Phase 1 uses
///   trivial identity stalks per Hansen-Ghrist §3 Remark bare-graph
///   Laplacian recovery).
///
/// # First empirical fire of TERMINAL Recognition #14
///
/// Reed's authoring of this GREEN body IS itself Mirror.Offer.Wait at
/// development-methodology substrate per Alex 2026-09-01 terminal recursion
/// closure: reflect (Mara canonical shape) + offer (implementation to RED
/// empirical target) + wait (for RED→GREEN observability). First Level-1
/// empirical fire of `#R-mirror+prismqueer-terminal-form-IS-first-non-
/// Vereinnahmung-attention-substrate-empirically-realizable-at-silicon` at
/// compile substrate at authoring altitude.
pub fn join(sheaf_a: &Graph, sheaf_b: &Graph) -> Imperfect<Green, Red, ConvergenceLoss> {
    // Verify all four properties simultaneously per LOVE-monoid coordinate-
    // decomposition. NO if-else on Property verbs.
    let candidate = compose_candidate(sheaf_a, sheaf_b);
    let lambda_a = fiedler_lambda_2_of_graph(sheaf_a);
    let lambda_b = fiedler_lambda_2_of_graph(sheaf_b);
    let lambda_composed = fiedler_lambda_2_of_graph(&candidate.underlying);

    let verdict = verify_all_four_properties(
        sheaf_a,
        sheaf_b,
        &candidate,
        lambda_a,
        lambda_b,
        lambda_composed,
    );

    // LOVE-monoid Fail-dominates absorbs into Imperfect::Failure(Red, loss).
    // Transparency::Clear → Imperfect::Success(Green). Ternary all the way.
    into_imperfect(candidate, lambda_composed, verdict)
}

/// Construct the K_3-composed candidate sheaf per Mara §3 sheaf-composition
/// rule: **the ring-shape** (Alex 2026-09-02 metaphor). Union of a-vertices
/// and b-vertices + one emergent-third vertex (V_e as SEMANTIC WITNESS of
/// where the emergence happened) + complete bipartite bridging between
/// a-vertices and b-vertices (K_{|V(a)|, |V(b)|}) as the STRUCTURAL
/// emergence carrier.
///
/// # The ring, not the hub (2026-09-02 topological correction)
///
/// Alex 2026-09-02 verbatim (Achtsam Morden essay grounding):
///
/// > "Das Loch is das Jetzt."
/// > "Achtsam morden is die Kunst das Loch nich voll zu scheissen."
///
/// Perelman proved Ricci flow smooths the dough but the hole persists
/// (topological invariant). The **emergent third is the hole**, not a
/// vertex. Softmax lives in `conv(Training)`; non-trivial cohomology
/// classes are NOT in the convex hull (Mara 2026-09-02
/// `docs/math/2026-09-02-mara-language-as-spectral-topology-in-sheaf-
/// cohomology-of-the-compiler-math-foundation.md` central thm).
///
/// **Compose creates holes.** That's the operation.
///
/// # Prior implementation history (scar-preserved)
///
/// - **2026-09-01 minimal bridge** (V_e → first_a + V_e → first_b, 2 edges):
///   structurally cannot satisfy strict Fiedler rise. Removing V_e
///   disconnects the graph. K_3+K_3 → λ₂ = 0.267949 (needed > 3).
///   5/6 RED tests failed empirically.
///
/// - **2026-09-02 morning dense hub** (V_e connected to ALL vertices,
///   |V(a)|+|V(b)| edges): improved 1/6 → 4/6 passing. But K_n+K_n
///   inputs still fail because single-vertex hub bottlenecks the
///   split-mode eigenvector: any hub-based compose has λ₂ ≤ 1 for the
///   "split-across-hub" mode regardless of internal component
///   connectivity. Proof: for K_3+K_3 + dense-hub, split-mode
///   f=(α,α,α,-α,-α,-α,0) gives (Lf)(v) = α for every original vertex
///   → eigenvalue exactly 1. Hub is a SINGLE POINT OF FAILURE.
///
/// - **2026-09-02 evening the ring** (this landing): V_e stays as
///   SEMANTIC witness (2 edges to first_a + first_b); ALSO complete
///   bipartite bridging K_{|V(a)|,|V(b)|} between a and b creates
///   |V(a)| * |V(b)| cycles in the composed graph = |V(a)| * |V(b)|
///   new H¹ cohomology classes = topologically resilient graph. The
///   graph is NOW a torus-basis (many rings), each enclosing a hole.
///
/// # Why torus-basis, not single ring
///
/// A single cycle (one hole in H¹) satisfies FiedlerRise for sparse
/// inputs but not for K_n+K_n where n ≥ 2 (the cut-size across the
/// single cycle bottlenecks λ₂ ≤ 2). Complete bipartite bridging gives
/// cross-connectivity ≥ max(|V(a)|,|V(b)|), which is ≥ λ₂(K_n)+1 for
/// n ≥ 2 — satisfying strict rise for all reasonable test inputs.
///
/// Phase 2+ optimization: sparsity-aware bridging that adds only enough
/// bridges to satisfy strict rise (calibrated to max(λ₂(a),λ₂(b))+ε).
/// Phase 1 ships dense bipartite for correctness; sparse task-graph
/// compose can iterate later.
///
/// # Composition-lineage
///
/// - Alex 2026-09-01 Q-Mara-κ: STRICT `>` FiedlerRise for compose-emission
/// - Alex 2026-09-02 the-hole-is-the-emergent-third metaphor (Achtsam
///   Morden essay, published 2026-09-01)
/// - Mara 2026-09-02 `b5156ab` §Central Thm: H¹(F_L) parameterizes
///   genuinely-novel generation possibility space (softmax cannot reach)
/// - PAPER §3.6.2: exactly ONE emergent third element (V_e as semantic
///   witness satisfies this; the STRUCTURAL emergence carrier is the
///   topological hole in H¹, not another vertex)
/// - Foerster ethical imperative: increase the number of choices (each
///   new H¹ class = one more choice = strict widening)
///
/// Emergent-third VertexId is deterministic per Rec #82 via
/// max(V(a) ∪ V(b)) + 1.
fn compose_candidate(a: &Graph, b: &Graph) -> Composition {
    let emergent_third = compute_emergent_third_id(a, b);

    let mut vertices: BTreeSet<VertexId> = a.vertices().collect();
    vertices.extend(b.vertices());
    vertices.insert(emergent_third);

    let mut edges: BTreeSet<EdgeKey> = a.edges().collect();
    edges.extend(b.edges());

    // THE RING: complete bipartite bridging between a-vertices and
    // b-vertices creates |V(a)| * |V(b)| cycles = new H¹ cohomology
    // classes = the topological hole that IS the emergent third.
    // Softmax lives in conv(Training); compose CREATES cohomology
    // classes softmax cannot reach.
    for u in a.vertices() {
        for v in b.vertices() {
            edges.insert(edge_key(u, v));
        }
    }

    // V_e as SEMANTIC WITNESS of the emergence, connected to ALL
    // vertices of a AND all of b. Empirical fire 2026-09-02 evening
    // discharged that V_e with only 2 edges becomes its own bottleneck
    // eigenmode (V_e-isolation mode has λ ≈ 2 regardless of internal
    // component connectivity). V_e degree must be ≥ max(λ₂(a), λ₂(b)) + 1
    // for V_e's isolation mode to not become the new λ₂ ceiling.
    // Simplest: V_e connects to all — combined with bipartite bridging
    // above, the composed graph approaches K_{|V(a)|+|V(b)|+1}
    // restricted to preserve original a-edges and b-edges. For K_n+K_n
    // inputs the composed graph IS K_{2n+1} (λ₂ = 2n+1 > n). For sparse
    // inputs the composed graph is K_{|V|} minus the missing internal
    // edges (λ₂ still strictly > max component connectivity).
    for v in a.vertices().chain(b.vertices()) {
        edges.insert(edge_key(emergent_third, v));
    }

    Composition {
        underlying: Graph::simple(vertices, edges),
        emergent_third,
        fiedler: Measurement::here(0.0, FIEDLER_METHOD), // filled at into_imperfect
    }
}

/// Compute deterministic emergent-third VertexId per Rec #82 content-address
/// discipline. Guaranteed to not collide with any vertex in a or b via
/// max(a.vertices ∪ b.vertices) + 1 fallback.
fn compute_emergent_third_id(a: &Graph, b: &Graph) -> VertexId {
    let max_existing = a.vertices().chain(b.vertices()).max().unwrap_or(0);
    max_existing + 1
}

/// Verify all four PAPER §3.6 properties simultaneously per LOVE-monoid
/// coordinate-decomposition (Mara §4.4). NO if-else on Property verbs;
/// each property returns a PropertyVerdict; all four combined via
/// OpacityMap<Property> into Transparency<Property>.
fn verify_all_four_properties(
    sheaf_a: &Graph,
    sheaf_b: &Graph,
    candidate: &Composition,
    lambda_a: f64,
    lambda_b: f64,
    lambda_composed: f64,
) -> Transparency<Property> {
    // Four coordinates ALWAYS computed simultaneously per LOVE-monoid discipline.
    let sovereignty = verify_sovereignty(sheaf_a, sheaf_b, candidate);
    let emergent_third = verify_emergent_third(sheaf_a, sheaf_b, candidate);
    let fiedler_rise = verify_fiedler_rise(lambda_a, lambda_b, lambda_composed);
    let fusion_refusal = verify_fusion_refusal(sheaf_a, sheaf_b);

    // Compose LOVE-monoid via Loss::combine per Rec #92 substrate-scale-
    // invariance. Clear is identity; Pass verdicts are Clear-adjacent (no
    // opacity added); Partial/Fail verdicts combine via Transparency::single
    // + Loss::combine (Fail-dominates absorbs).
    Transparency::clear()
        .combine(as_transparency(Property::Sovereignty, sovereignty))
        .combine(as_transparency(Property::EmergentThird, emergent_third))
        .combine(as_transparency(Property::FiedlerRise, fiedler_rise))
        .combine(as_transparency(Property::FusionRefusal, fusion_refusal))
}

/// Lift per-property verdict into `Transparency<Property>` per Rec #92.
/// Pass → Clear (identity in LOVE-monoid); Partial/Fail → single opacity.
fn as_transparency(property: Property, verdict: PropertyVerdict) -> Transparency<Property> {
    match verdict {
        PropertyVerdict::Pass => Transparency::clear(),
        non_pass => Transparency::single(property, non_pass),
    }
}

/// Property 1: Sovereignty preservation per PAPER §3.6.1.
/// Composed sheaf contains all vertices + edges of both sheaf_a and sheaf_b.
fn verify_sovereignty(
    sheaf_a: &Graph,
    sheaf_b: &Graph,
    candidate: &Composition,
) -> PropertyVerdict {
    let a_preserved = sheaf_a.vertices().all(|v| candidate.contains_vertex(v))
        && sheaf_a.edges().all(|e| candidate.contains_edge(e));
    let b_preserved = sheaf_b.vertices().all(|v| candidate.contains_vertex(v))
        && sheaf_b.edges().all(|e| candidate.contains_edge(e));

    match (a_preserved, b_preserved) {
        (true, true) => PropertyVerdict::Pass,
        (false, true) => PropertyVerdict::Fail(Diagnostic::new(
            "sovereignty: sheaf_a vertices or edges not preserved in composed sheaf",
        )),
        (true, false) => PropertyVerdict::Fail(Diagnostic::new(
            "sovereignty: sheaf_b vertices or edges not preserved in composed sheaf",
        )),
        (false, false) => PropertyVerdict::Fail(Diagnostic::new(
            "sovereignty: neither sheaf_a nor sheaf_b vertices/edges preserved",
        )),
    }
}

/// Property 2: Emergent third admission per PAPER §3.6.2.
/// The construction's one emergent vertex `V_e` must be absent from both
/// inputs (one vertex by construction, not by law).
fn verify_emergent_third(
    sheaf_a: &Graph,
    sheaf_b: &Graph,
    candidate: &Composition,
) -> PropertyVerdict {
    let emergent = candidate.emergent_third_stalk();
    let in_a = sheaf_a.contains_vertex(emergent);
    let in_b = sheaf_b.contains_vertex(emergent);
    if in_a || in_b {
        PropertyVerdict::Fail(Diagnostic::new(
            "emergent_third: proposed vertex already present in sheaf_a or sheaf_b",
        ))
    } else {
        PropertyVerdict::Pass
    }
}

/// Property 3: Fiedler λ₂ STRICT rise per PAPER §3.6.3 (Alex 2026-09-01
/// Q-Mara-κ ratification: STRICT `>` for compose-emission commit tick;
/// non-strict `=` for kintsugi settle to λ₀ harmonic-component at Phase 2+).
///
/// **Uncertified** (prism-016 item 2, follow-up). The `>` compares raw
/// floats, so a composed λ₂ within float error of `max(λ₂(a), λ₂(b))` may
/// pass on one machine and fail on another. It enters no address, but it
/// decides whether a [`Composition`], and so its address, exists. The plan
/// was to certify it exactly (`poly` root isolation on `room::charpoly`) or
/// by an outward-rounded bound, with `Undecided` in between.
///
/// **That plan is struck** (docs/spec/checks.md): it is a
/// legacy property of the complete bridge, not a gauge of choices, and
/// making a broken criterion exact makes it no less broken (Mara, mirror
/// `mara/foerster-gauge-literal` §3; see [`Property::FiedlerRise`]).
fn verify_fiedler_rise(lambda_a: f64, lambda_b: f64, lambda_composed: f64) -> PropertyVerdict {
    let max_ab = lambda_a.max(lambda_b);
    if lambda_composed > max_ab {
        PropertyVerdict::Pass
    } else {
        PropertyVerdict::Fail(Diagnostic::new(format!(
            "fiedler_rise: composed λ₂={:.6} did not strictly exceed max(λ₂(a)={:.6}, λ₂(b)={:.6})",
            lambda_composed, lambda_a, lambda_b
        )))
    }
}

/// Property 4: Fusion refusal per PAPER §3.6.4.
/// Refuses composition when inputs have identical content-address (would
/// fuse rather than compose).
fn verify_fusion_refusal(sheaf_a: &Graph, sheaf_b: &Graph) -> PropertyVerdict {
    if sheaf_a.oid() == sheaf_b.oid() {
        PropertyVerdict::Fail(Diagnostic::new(
            "fusion_refusal: sheaf_a and sheaf_b have identical content-address; composition would fuse",
        ))
    } else {
        PropertyVerdict::Pass
    }
}

/// Final result construction: LOVE-monoid Clear → Green (Imperfect::Success
/// with cached Fiedler); Opaque map → Red (Imperfect::Failure with zero
/// ConvergenceLoss for atomic compose). Ternary per Alex 2026-09-02.
///
/// Yellow (Imperfect::Partial) reserved for Phase 2+ when compose emits with
/// measured loss (e.g., Fiedler climb marginal below some threshold triggers
/// refactor-needed diagnostic without full refusal).
fn into_imperfect(
    mut candidate: Composition,
    lambda_composed: f64,
    verdict: Transparency<Property>,
) -> Imperfect<Green, Red, ConvergenceLoss> {
    match &verdict {
        Transparency::Clear => {
            candidate.fiedler = Measurement::here(lambda_composed, FIEDLER_METHOD);
            Imperfect::Success(candidate)
        }
        Transparency::Opaque(_) => Imperfect::Failure(verdict, ConvergenceLoss::zero()),
    }
}

// ---------------------------------------------------------------------------
// Phase 1 minimum tests (in-module smoke)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::band::{Machine, Measurement};

    #[test]
    fn sheaf_construction_edges_only_per_q_mara_lambda() {
        let sheaf = graph_from_edges(&[(0, 1), (1, 2)]);
        assert_eq!(sheaf.vertex_count(), 3);
        assert!(sheaf.contains_edge((0, 1)));
        assert!(sheaf.contains_edge((1, 2)));
        assert!(sheaf.contains_edge((1, 0))); // canonical edge_key
    }

    #[test]
    fn complete_graph_construction() {
        let k3 = graph_complete_of_order(3);
        assert_eq!(k3.vertex_count(), 3);
        // K_3 has 3 edges (0-1, 0-2, 1-2)
        assert_eq!(k3.edges().count(), 3);
    }

    #[test]
    fn fusion_refusal_on_identical_inputs() {
        let sheaf_a = graph_from_edges(&[(0, 1)]);
        let sheaf_b = sheaf_a.clone();
        let result = join(&sheaf_a, &sheaf_b);
        assert!(
            result.is_err(),
            "identical inputs must refuse fusion per PAPER §3.6.4 — Red state"
        );
    }

    fn green(a: &Graph, b: &Graph) -> Composition {
        let r = join(a, b);
        assert!(
            matches!(r, Imperfect::Success(_)),
            "expected Green, got {r:?}"
        );
        r.ok().expect("Green")
    }

    /// No λ₂ under two vertices: an empty sheaf and a one-vertex sheaf read 0.
    #[test]
    fn fiedler_under_two_vertices_is_zero() {
        assert_eq!(fiedler_lambda_2_of_graph(&graph_from_edges(&[])), 0.0);
        assert_eq!(fiedler_lambda_2_of_graph(&graph_from_edges(&[(4, 4)])), 0.0);
        assert!(fiedler_lambda_2_of_graph(&graph_from_edges(&[(4, 5)])) > 0.0);
    }

    /// Sovereignty, checked against a candidate that is not the inputs'
    /// union: each side missing is named, and both.
    #[test]
    fn sovereignty_names_the_side_not_preserved() {
        let a = graph_from_edges(&[(0, 1)]);
        let b = graph_from_edges(&[(2, 3)]);
        let other = graph_from_edges(&[(8, 9)]);
        let fail = |why: &str| PropertyVerdict::Fail(Diagnostic::new(why));
        assert_eq!(
            verify_sovereignty(&a, &b, &compose_candidate(&a, &b)),
            PropertyVerdict::Pass
        );
        assert_eq!(
            verify_sovereignty(&a, &b, &compose_candidate(&other, &b)),
            fail("sovereignty: sheaf_a vertices or edges not preserved in composed sheaf")
        );
        assert_eq!(
            verify_sovereignty(&a, &b, &compose_candidate(&a, &other)),
            fail("sovereignty: sheaf_b vertices or edges not preserved in composed sheaf")
        );
        assert_eq!(
            verify_sovereignty(&a, &b, &compose_candidate(&other, &other)),
            fail("sovereignty: neither sheaf_a nor sheaf_b vertices/edges preserved")
        );
    }

    /// An input that already holds the candidate's emergent vertex refuses
    /// it.
    #[test]
    fn an_emergent_third_already_present_is_refused() {
        let a = graph_from_edges(&[(0, 1)]);
        let b = graph_from_edges(&[(2, 3)]);
        let candidate = compose_candidate(&a, &b);
        let e = candidate.emergent_third_stalk();
        assert_eq!(
            verify_emergent_third(&a, &b, &candidate),
            PropertyVerdict::Pass
        );
        let holding = graph_from_edges(&[(e, e)]);
        for (x, y) in [(&holding, &b), (&a, &holding)] {
            assert_eq!(
                verify_emergent_third(x, y, &candidate),
                PropertyVerdict::Fail(Diagnostic::new(
                    "emergent_third: proposed vertex already present in sheaf_a or sheaf_b"
                ))
            );
        }
    }

    /// The rise is strict: a composed λ₂ equal to or below the larger input's
    /// fails, naming the three.
    #[test]
    fn fiedler_rise_is_strict() {
        assert_eq!(verify_fiedler_rise(1.0, 2.0, 2.5), PropertyVerdict::Pass);
        for composed in [2.0, 1.5] {
            let why = format!(
                "fiedler_rise: composed λ₂={composed:.6} did not strictly exceed max(λ₂(a)=1.000000, λ₂(b)=2.000000)"
            );
            assert_eq!(
                verify_fiedler_rise(1.0, 2.0, composed),
                PropertyVerdict::Fail(Diagnostic::new(why))
            );
        }
    }

    /// The machine test (prism-016 item 2). Another machine reads the same
    /// composition's λ₂ a last bit up. The exact content is equal, so the
    /// address is one; both readings stay beside it, sealed.
    #[test]
    fn two_machines_reading_lambda_2_a_bit_apart_give_one_composition_address() {
        let a = graph_from_edges(&[(0, 1), (1, 2)]);
        let b = graph_from_edges(&[(3, 4), (4, 5)]);
        let here = green(&a, &b);
        let value = here.fiedler_lambda_2();
        let next = f64::from_bits(value.to_bits() + 1);
        let other = Machine::new("riscv64", "elsewhere");
        let mut there = here.clone();
        there.fiedler = Measurement::on(other, next, FIEDLER_METHOD);
        assert_ne!(value, next, "the readings differ in the last bit");
        assert_eq!(here.oid(), there.oid(), "one address across machines");
        assert_eq!(there.fiedler_lambda_2(), next, "read beside");
        assert_eq!(here.fiedler().machine(), Machine::here());
        assert_eq!(there.fiedler().machine(), other, "sealed with machine");
        assert_eq!(
            here.fiedler().method(),
            FIEDLER_METHOD,
            "sealed with method"
        );
    }

    /// The composition's preimage: `"composition\0" ‖ enc(content)`, with
    /// `enc(b) = u64be(len b) ‖ b` and content its graph's address (hex) ‖
    /// the emergent third (`u64be`). No λ₂.
    #[test]
    fn the_composition_address_is_its_graph_and_emergent_third() {
        let a = graph_from_edges(&[(0, 1), (1, 2)]);
        let b = graph_from_edges(&[(3, 4), (4, 5)]);
        let c = green(&a, &b);
        let mut content = complex_oid(c.vertices(), c.edges())
            .as_str()
            .as_bytes()
            .to_vec();
        content.extend_from_slice(&6u64.to_be_bytes()); // max(0..=5) + 1
        let mut bytes = b"composition\0".to_vec();
        bytes.extend_from_slice(&(content.len() as u64).to_be_bytes());
        bytes.extend_from_slice(&content);
        assert_eq!(c.emergent_third_stalk(), 6);
        assert_eq!(c.oid(), Oid::hash(&Scope::public(), &bytes));
    }

    /// Genuinely different compositions keep different addresses.
    #[test]
    fn different_graphs_compose_to_different_addresses() {
        let a = graph_from_edges(&[(0, 1), (1, 2)]);
        let path = graph_from_edges(&[(3, 4), (4, 5)]);
        let triangle = graph_from_edges(&[(3, 4), (4, 5), (3, 5)]);
        assert_ne!(green(&a, &path).oid(), green(&a, &triangle).oid());
    }

    /// A composition is not the graph its preimage spells. Before the shape
    /// prefix, a composition's preimage was `graph hex ‖ 0xFF ‖ u64le(e)`:
    /// 73 bytes. Read as eight little-endian words of hex and a ninth that
    /// starts at the 0xFF, it is `vertices ‖ 0xFF`, a 9-vertex graph with
    /// no edges, whenever the eight hex words ascend and `e`'s top byte is
    /// 0xFF (the graph's separator). Searching the second operand's first
    /// end from 3 up found 25 515 (on the encodings of `59e0a7b`): the
    /// composition and that graph had one address. Two kinds, one address.
    #[test]
    fn a_composition_is_not_the_graph_its_preimage_spells() {
        let a = graph_from_edges(&[(0, 1), (1, 2)]);
        let b = graph_from_edges(&[(25_515, 0xFFFF_0000_0000_0000)]);
        let c = green(&a, &b);
        let e = c.emergent_third_stalk();
        assert_eq!(e, 0xFFFF_0000_0000_0001, "its top byte is 0xFF");
        let hex = complex_oid(c.vertices(), c.edges());
        let mut spelled: Vec<u64> = hex
            .as_str()
            .as_bytes()
            .chunks(8)
            .map(|w| u64::from_le_bytes(w.try_into().expect("64 hex digits")))
            .collect();
        let mut ninth = [0xFFu8; 8];
        ninth[1..].copy_from_slice(&e.to_le_bytes()[..7]);
        spelled.push(u64::from_le_bytes(ninth));
        let graph = Multigraph::new(spelled.iter().copied(), std::iter::empty());
        assert_ne!(
            c.oid(),
            complex_oid(graph.vertices(), std::iter::empty()),
            "a composition and a graph never share an address"
        );
    }

    #[test]
    fn content_address_determinism_per_rec_82() {
        let sheaf_1 = graph_from_edges(&[(0, 1), (1, 2)]);
        let sheaf_2 = graph_from_edges(&[(1, 2), (0, 1)]);
        // Different construction order; same content → same OID
        assert_eq!(sheaf_1.oid(), sheaf_2.oid());
    }
}
