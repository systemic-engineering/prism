//! Flux — property verdicts over the spectral commutator.
//!
//! "Flux" here is the middle arm of `Fractured | Flux | Settled`: a state
//! still in motion, not yet settled. It is unrelated to *Flux: Liquid Types
//! for Rust* (Lehmann, Geller, Vazou, Jhala, PLDI 2023), which is refinement
//! types; this module does not implement those.
//!
//! Composes over prismqueer's Bundle tower (`Transport` supertrait chain
//! `Fiber → Connection → Gauge → Transport`) and terni's verdict machinery
//! (`PropertyVerdict`, `Loss`, `Metric`, `Diagnostic`). Zero new deps.
//!
//! # The commutator, substrate-honestly
//!
//! For a Bundle with `Gauge<Group: GroupStructure>` acting on
//! `Fiber::State`, the commutator `[A, B]` of two Bundle instances
//! measures the non-commutativity of their combined gauge action on the
//! state, projected through the Transport's Holonomy metric:
//!
//! ```text
//! [A, B] · state := A.act_on(B.act_on(state)) - B.act_on(A.act_on(state))
//! ‖[A, B]‖      := transport(A·B·state).loss()
//!                    .distance_to(&transport(B·A·state).loss())
//! ```
//!
//! For abelian `Gauge` groups (e.g., `Cyclic<N>`), `[A, B]` vanishes:
//! `A·B·state == B·A·state`, so the two holonomies match, so the Metric
//! distance is `Loss::zero()`. For non-abelian groups, the commutator
//! carries the anisotropy.
//!
//! This is the substrate-honest realization of Connes' bounded-commutator
//! condition `‖[D, a]‖ < ∞` at the Rust-altitude prism-bundle altitude.
//! Full derivation: `mirror/docs/math/spectral-commutator-four-pillars.md`
//! (Mara `5d3040d`) §2; operational spec:
//! `mirror/docs/specs/spectral-commutator-as-cybernetic-ground.md`
//! (Mara `3cd9a42`).
//!
//! # Property guarantees
//!
//! By construction (inherited from `Metric` axioms):
//!
//! - **Antisymmetric**: `commutator_magnitude(a, b, s) ==
//!   commutator_magnitude(b, a, s)` because `Metric::distance_to` is
//!   symmetric per axiom.
//! - **Self-annihilating**: `commutator_magnitude(a, a, s)` is
//!   `Loss::zero()` because `A·A·s == A·A·s`, so the two holonomies are
//!   identical, so their distance is zero.
//! - **Non-negative**: `Metric::is_non_negative` guarantees this.
//! - **Triangle inequality**: `Metric::triangle` guarantees this.
//! - **Vanishes for abelian gauges**: `Cyclic<N>` action commutes.
//!
//! Every one of these is empirically witnessed by `prismqueer/tests/
//! liquid_ouroboros.rs` — the first ouroboros layer where prismqueer
//! tests its own trait laws through its own liquid module.

// `Transport` is a supertrait of `Gauge`, so importing `Transport` alone
// is sufficient for the trait-solver to reach `act_on` via the supertrait chain.
use crate::bundle::Transport;
use sha2::{Digest, Sha256};
use terni::{Diagnostic, Loss, Metric, PropertyVerdict, Readings};

// ──────────────────────────────────────────────────────────────────
// FluxThread
// ──────────────────────────────────────────────────────────────────

/// A Bundle whose commutator can be computed at Rust altitude via the
/// composition of Gauge action + Transport holonomy.
///
/// Blanket-implemented for any type that satisfies `Transport` (whose
/// supertraits `Fiber`, `Connection`, `Gauge` are automatically
/// satisfied). Users do NOT implement this trait directly — implementing
/// `Transport` grants FluxThread for free.
pub trait FluxThread: Transport
where
    Self::Optic: crate::Prism,
    <<Self::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
{
    /// Compute the commutator magnitude `‖[A, B]‖` at a given state.
    ///
    /// See module-level docs for the mathematical grounding. Returns
    /// the `Transport::Holonomy` (a `Metric`), NOT `f64`, so callers
    /// keep type information about their loss carrier.
    fn commutator_magnitude(a: &Self, b: &Self, state: &Self::State) -> Self::Holonomy;
}

// terni 0.8: `distance_to` returns a `Measured { value, ruler }`. The
// commutator magnitude is a Holonomy (the pillars combine it as a loss), so
// the blanket impl asks for a Holonomy whose distances are valued in itself
// and reads the value. What it leaves is the comparison's name, and that is
// fixed by the Holonomy's type (`holonomy::AbsoluteDifference` for a
// `Magnitude`, `holonomy::SymmetricDifference` for `Dropped`); the value
// names its own ruler: a `Magnitude`'s readings each carry their
// `NamedRuler`, and a located difference is no number. Nothing is dropped
// (standing-002, rule 1).
impl<T> FluxThread for T
where
    T: Transport,
    T::Holonomy: Metric<Value = T::Holonomy>,
    T::Optic: crate::Prism,
    <<T::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
{
    fn commutator_magnitude(a: &Self, b: &Self, state: &Self::State) -> Self::Holonomy {
        // 1. Apply gauge B, then gauge A: state → B·state → A·(B·state)
        let b_state = b.act_on(state);
        let ab_state = a.act_on(&b_state);

        // 2. Apply gauge A, then gauge B: state → A·state → B·(A·state)
        let a_state = a.act_on(state);
        let ba_state = b.act_on(&a_state);

        // 3. Transport each to extract Holonomy loss.
        let ab_holonomy = a.transport(&ab_state).loss();
        let ba_holonomy = b.transport(&ba_state).loss();

        // 4. Metric distance is the commutator magnitude.
        //    Guaranteed symmetric (antisymmetry of underlying [A,B]),
        //    non-negative, self-annihilating, triangle-inequal by the
        //    Metric trait's axioms.
        ab_holonomy.distance_to(&ba_holonomy).value
    }
}

// ──────────────────────────────────────────────────────────────────
// Commutator — held-reference pair, deferred magnitude computation.
// ──────────────────────────────────────────────────────────────────

/// The commutator `[A, B]` at a state as a deferred value.
///
/// Holds references to the two connections and the state. Computes the
/// magnitude via `FluxThread::commutator_magnitude` on demand.
pub struct Commutator<'a, C: FluxThread>
where
    C::Optic: crate::Prism,
    <<C::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
{
    a: &'a C,
    b: &'a C,
    state: &'a C::State,
}

impl<'a, C: FluxThread> Commutator<'a, C>
where
    C::Optic: crate::Prism,
    <<C::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
{
    /// Compute the commutator magnitude.
    pub fn magnitude(&self) -> C::Holonomy {
        C::commutator_magnitude(self.a, self.b, self.state)
    }
}

/// Construct a commutator of two connections at a specified state.
pub fn commutator<'a, C: FluxThread>(a: &'a C, b: &'a C, state: &'a C::State) -> Commutator<'a, C>
where
    C::Optic: crate::Prism,
    <<C::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
{
    Commutator { a, b, state }
}

/// Compute the commutator norm at the `Default` state.
///
/// Convenience for tests where the caller doesn't need to control the
/// state. Requires `C::State: Default` because we synthesize a canonical
/// state. For non-Default states, use `commutator(...)` with an explicit
/// state, or call `FluxThread::commutator_magnitude` directly.
pub fn commutator_norm<C>(a: &C, b: &C) -> C::Holonomy
where
    C: FluxThread,
    C::State: Default,
    C::Optic: crate::Prism,
    <<C::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
{
    let state = C::State::default();
    C::commutator_magnitude(a, b, &state)
}

// ──────────────────────────────────────────────────────────────────
// Pillar verdicts (Mara `5d3040d` §2 four-pillar structure).
// ──────────────────────────────────────────────────────────────────

/// The four pillars from the grounding spec, exposed as verdict
/// functions. Each returns a `terni::PropertyVerdict`.
///
/// Pillar IV (`@peer.audhd` fanout) lives at `mirror/rust/src/liquid.rs`
/// because it needs `fate::Fate::tick`, which prismqueer doesn't and
/// shouldn't depend on. See Mara `3cd9a42` §6.
pub mod pillar {
    use super::*;

    /// **Pillar I — dispatch ambiguity.** Rice-safe byte-visible checks.
    ///
    /// Per `mirror/docs/specs/spectral-commutator-as-cybernetic-ground.md`
    /// §3 + `mirror/shards/kintsugi/surface.mirror` `dispatch_ambiguity`
    /// variant:
    ///
    /// - Pass iff `arm_count >= 2`
    ///   **AND** `witness_count == arm_count`
    ///   **AND** `tie_breaking_exhausted`
    ///   **AND** `pivot_song_present`.
    /// - Fail otherwise, with a Diagnostic naming which byte-visible
    ///   check failed.
    ///
    /// Rice-safe binary: Pass or Fail only. No Partial. No threshold.
    /// Composes over four simple `bool`/`usize` checks so callers can
    /// use this without importing the whole Bundle tower.
    pub fn dispatch_ambiguity(
        arm_count: usize,
        witness_count: usize,
        tie_breaking_exhausted: bool,
        pivot_song_present: bool,
    ) -> PropertyVerdict {
        if arm_count < 2 {
            return PropertyVerdict::Fail(Diagnostic::new(
                "dispatch_ambiguity requires >= 2 admissible arms",
            ));
        }
        if witness_count != arm_count {
            return PropertyVerdict::Fail(Diagnostic::new("witness count must match arm count"));
        }
        if !tie_breaking_exhausted {
            return PropertyVerdict::Fail(Diagnostic::new(
                "tie-breaking not exhausted; not Path-B admissible",
            ));
        }
        if !pivot_song_present {
            return PropertyVerdict::Fail(Diagnostic::new("pivot_song handle missing"));
        }
        PropertyVerdict::Pass
    }

    // Pillar V (fate composition) is retired: it turned Fate's holonomy
    // band into a pass or a fail. Fate chooses order, never truth
    // (mirror-031 item 7; standing-002 rule 3); the band is now a reading
    // under its declared ruler, `fate::feature::HolonomyReading`.

    /// **Fold a sequence of verdicts into a single unified verdict.**
    ///
    /// Uses `PropertyVerdict::merge_with` starting from `Pass`.
    /// Semantics: `Fail` dominates (any `Fail` in the sequence →
    /// unified `Fail`); `Pass` is the neutral element; two
    /// `Partial`s take min confidence + union diagnostics.
    ///
    /// Empty input → `Pass` (the neutral element).
    ///
    /// Substrate-honest formalization of the fold pattern that
    /// mirror-side property tests (e.g. `rust/src/collapse.rs::
    /// prop_tests::merged_algedonic_verdicts_pass_when_all_ticks_
    /// positive`) previously did manually.
    pub fn fold(verdicts: &[PropertyVerdict]) -> PropertyVerdict {
        let mut unified = PropertyVerdict::Pass;
        for v in verdicts {
            unified.merge_with(v);
        }
        unified
    }

    /// **Pillar II — the algedonic threshold, split** (Mara 2739e94c §9
    /// A3). The old pillar put "certified below" and "can't tell" into one
    /// `Partial` with an unsigned `confidence: 0.5`, and read zero as "no
    /// signal". It is two functions now, in [`crate::algedonic`]:
    ///
    /// - [`cross`]`(enclosure, region)`: T1, In | Out | Undecided. A
    ///   magnitude arrives as an enclosure, from an instrument that ships
    ///   one; a bare float or a generic `Loss` can't be crossed.
    /// - [`persist`]`(evidence, ruler, calibration)`: T2, Accept | Reject | Continue
    ///   over distinct contexts, under a signed ruler.
    pub use crate::algedonic::{cross, persist};

    /// The declared ruler a viability window is read under (standing-002,
    /// rule 1): the window `omega`, the threshold `theta`, a name, and who
    /// chose them. `theta` is carried with every reading so the caller can
    /// judge under it; [`viability`] never compares against it (rule 3).
    #[derive(Clone, Debug, PartialEq)]
    pub struct ViabilityRuler<L> {
        /// The ruler's name.
        pub name: &'static str,
        /// The threshold a caller may judge the window's readings against.
        pub theta: L,
        /// The window: how many of the latest magnitudes are read.
        pub omega: usize,
        /// Who chose `theta` and `omega`. `None`: not recorded.
        pub chooser: Option<&'static str>,
    }

    /// What a viability window read. Never a pass or a fail.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Viability<L> {
        /// Not run: the history holds fewer magnitudes than the window.
        /// Nothing was read, so nothing is claimed, not even a fraction.
        NotRun {
            /// How many magnitudes the history holds.
            have: usize,
            /// The window the ruler asks for.
            omega: usize,
        },
        /// The window's magnitudes, one reading per tick, in order, each
        /// under the declared ruler. `from` is the first tick's index in
        /// the history.
        Read {
            /// The history index of the first reading.
            from: usize,
            /// One reading per tick in the window.
            readings: Readings<L, ViabilityRuler<L>>,
        },
    }

    /// **Pillar III — viability persistence, generalized:** read the last
    /// `ruler.omega` magnitudes of `history` under `ruler`.
    ///
    /// For magnitudes from *substrate-specific* measurements (byte
    /// shrinkage per compilation tick, `rust_loc_non_increasing` deltas)
    /// rather than commutators; [`viability`] is the commutator variant.
    pub fn viability_of_magnitudes<L: Loss>(
        history: &[L],
        ruler: &ViabilityRuler<L>,
    ) -> Viability<L> {
        read_window(history.iter().cloned(), history.len(), ruler)
    }

    /// **Pillar III — viability persistence** (Mara `3cd9a42` §5): read the
    /// commutator magnitudes in the last `ruler.omega` ticks of `history`
    /// under `ruler`.
    pub fn viability<'a, C>(
        history: &[Commutator<'a, C>],
        ruler: &ViabilityRuler<C::Holonomy>,
    ) -> Viability<C::Holonomy>
    where
        C: FluxThread,
        C::Optic: crate::Prism,
        <<C::Optic as crate::Prism>::Input as crate::Beam>::In: Sized,
    {
        read_window(history.iter().map(|c| c.magnitude()), history.len(), ruler)
    }

    fn read_window<L: Loss>(
        magnitudes: impl Iterator<Item = L>,
        have: usize,
        ruler: &ViabilityRuler<L>,
    ) -> Viability<L> {
        if have < ruler.omega {
            return Viability::NotRun {
                have,
                omega: ruler.omega,
            };
        }
        let from = have - ruler.omega;
        let readings = magnitudes
            .skip(from)
            .fold(Readings::new(), |r, m| r.read(m, ruler.clone()));
        Viability::Read { from, readings }
    }

    // ─────────────────────────────────────────────────────────────────
    // Arc 2A — Sample + Arbitrary + forall (property-based-testing surface).
    //
    // Per Mara witnessed-property-inference spec (mirror repo)
    // §7.1 + §7.3 + §9.2, Hypothesis-style choice-sequence buffer
    // with deterministic replay + on-demand SplitMix64 extension.
    //
    // The buffer IS the trace of decisions; two samples with the
    // same buffer produce byte-identical draws — this is what makes
    // shrinking + content-addressed verdict cache work.
    //
    // Alex 2026-07-18 direction: "the full statespace covered liquid
    // floor boards." This is the first board — the surface Void's
    // default @peer stands on when running rust/ altitude property
    // tests. All state paths are admitted by pillar::forall verdicts.
    // ─────────────────────────────────────────────────────────────────

    /// SplitMix64 — deterministic 64-bit PRNG for on-demand buffer
    /// extension. Zero-deps; standard splitmix64 constants from
    /// Steele-Lea-Flood 2014 "Fast Splittable Pseudorandom Number
    /// Generators" (OOPSLA).
    fn splitmix64(mut z: u64) -> u64 {
        z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let z1 = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let z2 = (z1 ^ (z1 >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z2 ^ (z2 >> 31)
    }

    /// Hypothesis-style choice-sequence buffer with deterministic
    /// replay + on-demand extension.
    ///
    /// The buffer IS the trace of decisions the property test made.
    /// `Sample::from_bytes(bytes)` replays those decisions byte-for-
    /// byte; `Sample::new(seed)` starts empty and draws a stream fixed
    /// by the caller's seed; both extend the buffer via SplitMix64 when a draw
    /// exceeds the current buffer.
    ///
    /// Two Samples with byte-equal buffers produce byte-equal draws
    /// — this is what makes shrinking work (mutate buffer bytes,
    /// replay to observe verdict-delta) AND what makes content-
    /// addressed verdict caches work (`sha256(spec_oid || target_oid
    /// || buffer_oid)` uniquely keys a verdict).
    pub struct Sample {
        buffer: Vec<u8>,
        position: usize,
        /// Seed for SplitMix64 extension when position exceeds buffer.
        /// Derived from the initial buffer's hash (`from_bytes`) or the
        /// caller's seed (`new`). Persists across draws so extension
        /// is deterministic-per-Sample.
        seed: u64,
        /// Optional Fate bias distribution (composition seam for
        /// mirror-side @kintsugi/butterfly + roomba walkers).
        /// Reserved for Arc 5; not read yet at Arc 2A.
        #[allow(dead_code)]
        bias: Option<[f64; 5]>,
    }

    impl Sample {
        /// A fresh, empty Sample whose draws are a stream fixed by
        /// `seed`: the same seed gives the same draws in every process.
        /// The library reads no clock, so fresh entropy for exploration
        /// is the caller's to supply (a test passes its own name). Use
        /// [`Sample::from_bytes`] to replay a recorded choice sequence.
        pub fn new(seed: &[u8]) -> Self {
            let mut hasher = Sha256::new();
            hasher.update(b"prismqueer::flux::pillar::Sample::new");
            hasher.update(seed);
            let hash = hasher.finalize();
            let seed = u64::from_le_bytes(hash[0..8].try_into().unwrap());
            Self {
                buffer: Vec::new(),
                position: 0,
                seed,
                bias: None,
            }
        }

        /// Sample seeded from an explicit byte-buffer. Two Samples
        /// with the same buffer produce byte-identical draws
        /// (deterministic replay). Extension when the buffer is
        /// exhausted uses SplitMix64 seeded from the buffer's SHA-256.
        pub fn from_bytes(buffer: Vec<u8>) -> Self {
            let seed = if buffer.is_empty() {
                0
            } else {
                let mut hasher = Sha256::new();
                hasher.update(&buffer);
                let hash = hasher.finalize();
                u64::from_le_bytes(hash[0..8].try_into().unwrap())
            };
            Self {
                buffer,
                position: 0,
                seed,
                bias: None,
            }
        }

        /// Current read position in the buffer. Advances by one per
        /// [`draw_bool`]; by 8 per [`draw_integer`] or 8-byte draws;
        /// by 4 per `i32`/`u32` draws.
        pub fn depth(&self) -> usize {
            self.position
        }

        /// Content-address the buffer via SHA-256. Two Samples with
        /// the same buffer bytes have the same `buffer_oid`; this is
        /// the key material for the `@mirror/store/liquid` verdict
        /// cache per witnessed-property-inference spec §5.2.
        pub fn buffer_oid(&self) -> [u8; 32] {
            let mut hasher = Sha256::new();
            hasher.update(&self.buffer);
            hasher.finalize().into()
        }

        /// Set Fate bias distribution. Reserved seam for Arc 5
        /// (Roomba stigmergy) + @kintsugi/butterfly walker composition
        /// per mirror spec §7.5.
        #[allow(dead_code)]
        pub fn set_bias(&mut self, bias: &[f64; 5]) {
            self.bias = Some(*bias);
        }

        /// The bytes the draws so far have consumed. Replaying them through
        /// [`Sample::from_bytes`] reproduces those draws exactly.
        pub fn consumed(&self) -> &[u8] {
            &self.buffer[..self.position]
        }

        /// Read next byte; extend buffer via SplitMix64 if exhausted.
        fn read_u8(&mut self) -> u8 {
            if self.position >= self.buffer.len() {
                self.seed = splitmix64(self.seed);
                self.buffer.extend_from_slice(&self.seed.to_le_bytes());
            }
            let byte = self.buffer[self.position];
            self.position += 1;
            byte
        }

        /// Read next N bytes; extends buffer as needed.
        fn read_bytes(&mut self, n: usize) -> Vec<u8> {
            (0..n).map(|_| self.read_u8()).collect()
        }

        /// Draw an integer uniformly in `[min, max]` (inclusive both
        /// sides). Consumes 8 bytes from the buffer.
        ///
        /// If `max < min`, returns `min` (defensive; caller should
        /// pass a valid range).
        pub fn draw_integer(&mut self, min: i64, max: i64) -> i64 {
            if max <= min {
                return min;
            }
            let bytes: [u8; 8] = self.read_bytes(8).try_into().unwrap();
            let raw = u64::from_le_bytes(bytes);
            let range = (max - min + 1) as u64;
            min + (raw % range) as i64
        }

        /// Draw a bool with p=0.5. Consumes 1 byte from the buffer.
        pub fn draw_bool(&mut self) -> bool {
            (self.read_u8() & 1) == 1
        }

        /// Draw an element uniformly from a slice of choices.
        /// Consumes 8 bytes (via [`draw_integer`]).
        ///
        /// Panics if `choices` is empty.
        pub fn draw_from<T: Copy>(&mut self, choices: &[T]) -> T {
            assert!(!choices.is_empty(), "draw_from requires non-empty choices");
            let idx = self.draw_integer(0, (choices.len() - 1) as i64) as usize;
            choices[idx]
        }
    }

    /// Trait for types that can be sampled from a [`Sample`].
    ///
    /// Implement this for domain types to enable [`forall`] over them.
    /// Impls provided for `i32`, `i64`, `u32`, `u64`, and `bool`.
    pub trait Arbitrary {
        fn arbitrary(sample: &mut Sample) -> Self;
    }

    impl Arbitrary for bool {
        fn arbitrary(sample: &mut Sample) -> Self {
            sample.draw_bool()
        }
    }

    impl Arbitrary for i32 {
        fn arbitrary(sample: &mut Sample) -> Self {
            let bytes: [u8; 4] = sample.read_bytes(4).try_into().unwrap();
            i32::from_le_bytes(bytes)
        }
    }

    impl Arbitrary for i64 {
        fn arbitrary(sample: &mut Sample) -> Self {
            let bytes: [u8; 8] = sample.read_bytes(8).try_into().unwrap();
            i64::from_le_bytes(bytes)
        }
    }

    impl Arbitrary for u32 {
        fn arbitrary(sample: &mut Sample) -> Self {
            let bytes: [u8; 4] = sample.read_bytes(4).try_into().unwrap();
            u32::from_le_bytes(bytes)
        }
    }

    impl Arbitrary for u64 {
        fn arbitrary(sample: &mut Sample) -> Self {
            let bytes: [u8; 8] = sample.read_bytes(8).try_into().unwrap();
            u64::from_le_bytes(bytes)
        }
    }

    /// One run of a search: the content address of the bytes it consumed.
    ///
    /// Takes touch nothing, so distinct takes commute and a repeated take
    /// depends on its earlier copy. Coverage built from them has no time.
    #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Take {
        address: crate::oid::Oid,
        untouched: std::collections::BTreeSet<crate::oid::Oid>,
    }

    impl Take {
        fn of(consumed: &[u8]) -> Self {
            Self::at(crate::oid::Oid::hash(
                &crate::oid::Scope::public(),
                consumed,
            ))
        }

        fn at(address: crate::oid::Oid) -> Self {
            Self {
                address,
                untouched: std::collections::BTreeSet::new(),
            }
        }
    }

    impl crate::oid::Addressable for Take {
        fn oid(&self) -> crate::oid::Oid {
            self.address.clone()
        }
    }

    impl crate::time::Touches for Take {
        fn reads(&self) -> &std::collections::BTreeSet<crate::oid::Oid> {
            &self.untouched
        }
        fn writes(&self) -> &std::collections::BTreeSet<crate::oid::Oid> {
            &self.untouched
        }
    }

    /// What a search saw: every take, distinct ones in one chord.
    pub type Coverage = crate::time::Progression<Take, crate::time::Polyphony>;

    /// A failing run, kept: its consumed bytes replay to the failing value.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct Counterexample {
        /// Replay with [`Sample::from_bytes`].
        pub buffer: Vec<u8>,
    }

    /// Search a property over explicit seeds.
    ///
    /// Never `Success`: sampling cannot settle a universal claim. A clean
    /// search is `Partial` with its coverage; the first failure is
    /// `Failure` with its replayable buffer and the coverage up to it.
    pub fn search<T: Arbitrary>(
        seeds: impl IntoIterator<Item = Vec<u8>>,
        mut holds: impl FnMut(&T) -> bool,
    ) -> terni::Imperfect<(), Counterexample, Coverage> {
        use terni::Loss;
        let mut coverage = Coverage::zero();
        for seed in seeds {
            let mut sample = Sample::from_bytes(seed);
            let value = T::arbitrary(&mut sample);
            let consumed = sample.consumed().to_vec();
            coverage.push(Take::of(&consumed));
            if !holds(&value) {
                return terni::Imperfect::Failure(Counterexample { buffer: consumed }, coverage);
            }
        }
        terni::Imperfect::Partial((), coverage)
    }

    /// How many runs a search may make.
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct Budget(pub usize);

    /// How many runs in a row may bring nothing new before the search has
    /// stopped moving.
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub struct Patience(pub usize);

    /// Why a clean search stopped.
    #[derive(Copy, Clone, Debug, PartialEq, Eq)]
    pub enum Stop {
        /// Nothing new appeared for `Patience` runs: the recursion stopped moving.
        Saturated,
        /// The budget ran out while new values were still appearing.
        Budget,
    }

    /// What a clean steered search found.
    #[derive(Clone, Debug, PartialEq)]
    pub struct Steered<S> {
        /// The replayable buffer of the lowest-scoring value seen.
        pub best: Option<Vec<u8>>,
        /// Its score under the steering measure.
        pub best_score: Option<S>,
        /// Why the search stopped.
        pub stop: Stop,
    }

    /// Distinct values seen so far: the size of the coverage's first chord.
    fn distinct(coverage: &Coverage) -> usize {
        coverage
            .foata()
            .and_then(|chords| chords.first())
            .map_or(0, std::collections::BTreeSet::len)
    }

    /// Flip one bit of one byte; half the time the low bit, which
    /// [`Sample::draw_bool`] reads.
    fn mutate(buffer: &[u8], rng: &mut Sample) -> Vec<u8> {
        let mut b = buffer.to_vec();
        if b.is_empty() {
            return vec![rng.draw_integer(0, 255) as u8];
        }
        let i = rng.draw_integer(0, b.len() as i64 - 1) as usize;
        let bit = if rng.draw_bool() {
            0
        } else {
            rng.draw_integer(0, 7)
        };
        b[i] ^= 1 << bit;
        b
    }

    /// A search steered by a measure: run the seeds, then keep mutating the
    /// lowest-scoring buffer seen, aiming at where the measure says the
    /// property is hardest.
    ///
    /// Never `Success`. Stops with `Failure` at the first value that breaks
    /// `holds` (buffer kept, replayable), or with `Partial` when `Patience`
    /// runs in a row brought no new address (the recursion stopped moving)
    /// or the `Budget` ran out. Deterministic: mutations come from a fixed
    /// sample.
    ///
    /// The score is `Ord`, so it is compared exactly, and a float can't
    /// steer: one platform's last bit would choose the path. Among tied
    /// scores the least address is kept (the first seen, if the address
    /// ties too), so the best is the least (score, address) seen and the
    /// path is a function of the seeds, the scores, the addresses and the
    /// fixed mutation sample alone. On a plateau of equal scores the search
    /// still moves, toward lower addresses.
    pub fn steer<T: Arbitrary, S: Ord>(
        seeds: impl IntoIterator<Item = Vec<u8>>,
        budget: Budget,
        patience: Patience,
        mut measure: impl FnMut(&T) -> S,
        mut holds: impl FnMut(&T) -> bool,
        mut address: impl FnMut(&T) -> crate::oid::Oid,
    ) -> terni::Imperfect<Steered<S>, Counterexample, Coverage> {
        use terni::Loss;
        let mut seeds = seeds.into_iter();
        let mut mutations = Sample::from_bytes(b"prismqueer::flux::steer".to_vec());
        let mut coverage = Coverage::zero();
        let mut best: Option<(Vec<u8>, S, crate::oid::Oid)> = None;
        let mut quiet = 0;
        let clean = |best: Option<(Vec<u8>, S, crate::oid::Oid)>, stop| {
            let (best, best_score) = best.map_or((None, None), |(b, s, _)| (Some(b), Some(s)));
            Steered {
                best,
                best_score,
                stop,
            }
        };
        for _ in 0..budget.0 {
            let buffer = match (seeds.next(), &best) {
                (Some(seed), _) => seed,
                (None, Some((b, _, _))) => mutate(b, &mut mutations),
                (None, None) => break,
            };
            let mut sample = Sample::from_bytes(buffer);
            let value = T::arbitrary(&mut sample);
            let consumed = sample.consumed().to_vec();
            let before = distinct(&coverage);
            let here = address(&value);
            coverage.push(Take::at(here.clone()));
            if !holds(&value) {
                return terni::Imperfect::Failure(Counterexample { buffer: consumed }, coverage);
            }
            let score = measure(&value);
            if best
                .as_ref()
                .is_none_or(|(_, s, at)| (&score, &here) < (s, at))
            {
                best = Some((consumed, score, here));
            }
            quiet = if distinct(&coverage) > before {
                0
            } else {
                quiet + 1
            };
            if quiet >= patience.0 {
                return terni::Imperfect::Partial(clean(best, Stop::Saturated), coverage);
            }
        }
        terni::Imperfect::Partial(clean(best, Stop::Budget), coverage)
    }

    /// The property-based-testing runner.
    ///
    /// Draws `n` samples of `T`, applies `f` to each, and folds the
    /// resulting verdicts via [`PropertyVerdict::merge_with`] starting
    /// from `Pass`.
    ///
    /// Deterministic: iteration `i` draws from
    /// [`Sample::from_bytes`]`(sha256(seed || i))`. The same seed gives
    /// the same draws, so the same verdict and the same counterexample;
    /// a failure replays from the seed that produced it.
    ///
    /// Semantics (inherited from `merge_with`):
    /// - `Fail` dominates: any counterexample → unified `Fail`
    /// - `Pass` is the neutral element
    /// - Two `Partial`s take min confidence + union diagnostics
    ///
    /// Composes cleanly with all other pillar primitives: the
    /// per-iteration verdict `f(value)` can invoke
    /// [`dispatch_ambiguity`](super::pillar::dispatch_ambiguity), or
    /// return a `PropertyVerdict` directly — the fold contract holds. A
    /// [`cross`](super::pillar::cross) is a `Membership` and a
    /// [`viability`](super::pillar::viability) a set of readings, not
    /// verdicts: the property says what each arm means, under the ruler it
    /// names.
    ///
    /// Per Mara witnessed-property-inference spec (mirror repo)
    /// §7.3 + §9.2 Arc 2. First liquid floor board for Void's default
    /// @peer to stand on at rust/ altitude.
    pub fn forall<T, F>(seed: &[u8], n: usize, mut f: F) -> PropertyVerdict
    where
        T: Arbitrary,
        F: FnMut(T) -> PropertyVerdict,
    {
        let mut unified = PropertyVerdict::Pass;
        for i in 0..n as u64 {
            let mut hasher = Sha256::new();
            hasher.update(seed);
            hasher.update(i.to_le_bytes());
            let mut sample = Sample::from_bytes(hasher.finalize().to_vec());
            let value = T::arbitrary(&mut sample);
            let verdict = f(value);
            unified.merge_with(&verdict);
        }
        unified
    }

    #[cfg(test)]
    mod engine_tests {
        use super::{mutate, steer, Budget, Patience, Sample, Stop, Take};
        use crate::oid::{Addressable, Oid, Scope};
        use crate::time::Touches;

        /// The bias seam holds the distribution it is given.
        #[test]
        fn set_bias_holds_the_distribution() {
            let mut s = Sample::from_bytes(vec![1, 2, 3]);
            assert_eq!(s.bias, None);
            s.set_bias(&[0.1, 0.2, 0.3, 0.2, 0.2]);
            assert_eq!(s.bias, Some([0.1, 0.2, 0.3, 0.2, 0.2]));
        }

        /// A range with nothing above its minimum draws the minimum and
        /// consumes nothing.
        #[test]
        fn an_empty_or_reversed_range_draws_its_minimum_and_consumes_nothing() {
            let mut s = Sample::from_bytes(vec![9; 8]);
            assert_eq!(s.draw_integer(5, 5), 5);
            assert_eq!(s.draw_integer(7, 3), 7);
            assert_eq!(s.depth(), 0);
        }

        /// A take is the address of the bytes consumed, and touches nothing.
        #[test]
        fn a_take_is_its_address_and_touches_nothing() {
            let t = Take::of(b"consumed");
            assert_eq!(t.oid(), Oid::hash(&Scope::public(), b"consumed"));
            assert!(t.reads().is_empty() && t.writes().is_empty());
        }

        /// Mutating an empty buffer draws a fresh byte.
        #[test]
        fn mutating_nothing_draws_one_byte() {
            let mut rng = Sample::from_bytes(b"engine_tests::empty".to_vec());
            assert_eq!(mutate(&[], &mut rng).len(), 1);
        }

        /// With no seed there is nothing to mutate: the search stops at once,
        /// having seen nothing, a budget stop.
        #[test]
        fn steer_with_no_seed_stops_at_once() {
            let at = |v: &u64| Oid::hash(&Scope::public(), &v.to_le_bytes());
            let r = steer::<u64, u64>(Vec::new(), Budget(10), Patience(3), |v| *v, |_| true, at);
            assert!(r.is_partial(), "{r:?}");
            let steered = r.ok().expect("a Partial carries its value");
            assert_eq!(
                (steered.best, steered.best_score, steered.stop),
                (None, None, Stop::Budget)
            );
        }

        #[test]
        fn a_mutation_flips_exactly_one_bit_and_not_only_the_low_one() {
            let buffer = [0u8; 8];
            let mut rng = Sample::from_bytes(b"engine_tests::mutate".to_vec());
            let mut bits = std::collections::BTreeSet::new();
            for _ in 0..64 {
                let m = mutate(&buffer, &mut rng);
                assert_eq!(m.len(), buffer.len());
                let flipped: u32 = m.iter().map(|b| b.count_ones()).sum();
                assert_eq!(flipped, 1, "one bit flipped in {m:?}");
                bits.extend(m.iter().filter(|b| **b != 0).map(|b| b.trailing_zeros()));
            }
            assert!(bits.len() > 1, "only bits {bits:?} were ever flipped");
        }
    }
}

// ──────────────────────────────────────────────────────────────────
// Prelude — the delightful use-line.
// ──────────────────────────────────────────────────────────────────

/// `use prismqueer::flux::prelude::*;` — imports the surface consumers
/// need most often: commutator constructors, the `pillar` module, and
/// terni's verdict types.
pub mod prelude {
    pub use super::pillar;
    pub use super::{commutator, commutator_norm, Commutator, FluxThread};
    pub use terni::{Diagnostic, PropertyVerdict};
}
