//! ManifoldState: 16×16 connection matrix + ManifoldLoss: curvature tensor.
//!
//! A ManifoldState is a 16×16 connection matrix — each entry (i,j) encodes
//! the coupling strength between feature dimensions i and j.
//!
//! ManifoldLoss is the element-wise difference between two states,
//! measuring how much the manifold's geometry changed. It implements
//! the `Loss` trait so it can be carried in Prism beams.
//!
//! # The traces are readings, never a gate
//!
//! `active_trace` and `dark_trace` are readings of a step's net diagonal
//! flux. Nothing in Fate turns one into a truth value (prism-030 item 2;
//! standing-002 rule 3): `active_trace_conserved(tolerance) -> bool` read a
//! scalar against an undeclared line, and only its own test called it. It is
//! gone:
//!
//! ```compile_fail,E0599
//! use prismqueer::fate::ManifoldLoss;
//! let _gone = ManifoldLoss::default().active_trace_conserved(1e-10);
//! ```
//!
//! while the reading it hid stays:
//!
//! ```
//! use prismqueer::fate::ManifoldLoss;
//! assert_eq!(ManifoldLoss::default().active_trace(), 0.0);
//! ```

use super::feature::{ACTIVE, DARK};
use super::FEATURE_DIM;
use crate::Loss;

// ---------------------------------------------------------------------------
// ManifoldState
// ---------------------------------------------------------------------------

/// 16×16 connection matrix — the full geometry of the feature fiber bundle.
/// Entry [i][j] is the coupling between dimension i and dimension j.
pub type ManifoldState = [[f64; FEATURE_DIM]; FEATURE_DIM];

/// All-zeros connection matrix — no coupling between any dimensions.
pub fn manifold_zero() -> ManifoldState {
    [[0.0; FEATURE_DIM]; FEATURE_DIM]
}

/// Unit diagonal connection matrix — each dimension coupled only to itself.
pub fn manifold_identity() -> ManifoldState {
    let mut m = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
    for i in 0..FEATURE_DIM {
        m[i][i] = 1.0;
    }
    m
}

/// Extract the diagonal of a ManifoldState.
pub fn manifold_diagonal(state: &ManifoldState) -> [f64; FEATURE_DIM] {
    let mut diag = [0.0f64; FEATURE_DIM];
    for i in 0..FEATURE_DIM {
        diag[i] = state[i][i];
    }
    diag
}

// ---------------------------------------------------------------------------
// ManifoldLoss
// ---------------------------------------------------------------------------

/// The band below which a coupling's change reads as zero: a ruler
/// (standing-002, rule 1: "the threshold below which a value counts as
/// zero"), named, with who chose it, never hidden inside `is_zero`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZeroBand {
    /// The band's name.
    pub name: &'static str,
    /// An entry with `|v| < width` reads as zero.
    pub width: f64,
    /// Who chose `width`. `None`: not recorded.
    pub chooser: Option<&'static str>,
    /// The band's standing.
    pub note: &'static str,
}

/// The band [`ManifoldLoss::is_zero`] reads under. Nobody signed it.
pub const MANIFOLD_ZERO_BAND: ZeroBand = ZeroBand {
    name: "fate.manifold.zero-band",
    width: 1e-12,
    chooser: None,
    note: "unsigned (standing-002), chooser: not recorded; it was the literal 1e-12 in is_zero",
};

/// Element-wise difference between two ManifoldStates — curvature tensor.
///
/// Measures how much the connection geometry shifted between two spectral
/// states. Implements `Loss` so it can be accumulated in Prism beams. It
/// reads as zero under [`MANIFOLD_ZERO_BAND`] ([`ManifoldLoss::zero_band`]).
///
/// **Open (P6, a design question for Alex):** `combine` adds the two deltas.
/// For displacements that is composition (`between(a, b) + between(b, c) =
/// between(a, c)`), not a netting of readings under two rulers, but it is
/// the adding the loss law forbids. A list of deltas would keep each step
/// and lose the telescoping. Not forced either way here.
#[derive(Clone, Debug)]
pub struct ManifoldLoss {
    pub delta: [[f64; FEATURE_DIM]; FEATURE_DIM],
}

impl ManifoldLoss {
    /// Element-wise difference: delta[i][j] = after[i][j] - before[i][j].
    pub fn between(before: &ManifoldState, after: &ManifoldState) -> Self {
        let mut delta = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
        for i in 0..FEATURE_DIM {
            for j in 0..FEATURE_DIM {
                delta[i][j] = after[i][j] - before[i][j];
            }
        }
        ManifoldLoss { delta }
    }

    /// Frobenius norm of the delta matrix: sqrt(Σ delta[i][j]²).
    pub fn total(&self) -> f64 {
        let sum_sq: f64 = self
            .delta
            .iter()
            .flat_map(|row| row.iter())
            .map(|&v| v * v)
            .sum();
        sum_sq.sqrt()
    }

    /// The band this loss reads as zero under.
    pub fn zero_band(&self) -> ZeroBand {
        MANIFOLD_ZERO_BAND
    }

    /// Sum of delta[i][i] for active dimensions (0–5).
    /// Measures net flux through the observable subspace.
    pub fn active_trace(&self) -> f64 {
        ACTIVE.iter().map(|&i| self.delta[i][i]).sum()
    }

    /// Sum of delta[i][i] for dark dimensions (6–15).
    /// Measures net flux through the latent subspace.
    pub fn dark_trace(&self) -> f64 {
        DARK.iter().map(|&i| self.delta[i][i]).sum()
    }
}

impl Default for ManifoldLoss {
    fn default() -> Self {
        Self::zero()
    }
}

impl Loss for ManifoldLoss {
    fn zero() -> Self {
        ManifoldLoss {
            delta: [[0.0; FEATURE_DIM]; FEATURE_DIM],
        }
    }

    fn total() -> Self {
        ManifoldLoss {
            delta: [[f64::INFINITY; FEATURE_DIM]; FEATURE_DIM],
        }
    }

    fn is_zero(&self) -> bool {
        self.delta
            .iter()
            .flat_map(|row| row.iter())
            .all(|&v| v.abs() < MANIFOLD_ZERO_BAND.width)
    }

    fn combine(self, other: Self) -> Self {
        let mut delta = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
        for i in 0..FEATURE_DIM {
            for j in 0..FEATURE_DIM {
                delta[i][j] = self.delta[i][j] + other.delta[i][j];
            }
        }
        ManifoldLoss { delta }
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// P5 (standing-002): is_zero reads under the named band, and every loss
    /// says which: half the width is zero, the width itself is not.
    #[test]
    fn is_zero_reads_under_the_named_band() {
        let at = |v: f64| {
            let mut l = ManifoldLoss::zero();
            l.delta[3][5] = v;
            l
        };
        let band = ManifoldLoss::zero().zero_band();
        assert_eq!(band, MANIFOLD_ZERO_BAND);
        assert_eq!(band.chooser, None, "nobody signed it");
        assert!(at(band.width / 2.0).is_zero());
        assert!(!at(band.width).is_zero());
        assert!(!at(-band.width).is_zero());
    }

    #[test]
    fn manifold_zero_is_all_zeros() {
        let m = manifold_zero();
        for row in m.iter() {
            for &v in row.iter() {
                assert_eq!(v, 0.0);
            }
        }
    }

    #[test]
    fn manifold_identity_has_unit_diagonal() {
        let m = manifold_identity();
        for i in 0..FEATURE_DIM {
            assert_eq!(m[i][i], 1.0, "diagonal[{}] should be 1.0", i);
            for j in 0..FEATURE_DIM {
                if i != j {
                    assert_eq!(m[i][j], 0.0, "off-diagonal[{}][{}] should be 0.0", i, j);
                }
            }
        }
    }

    #[test]
    fn manifold_diagonal_extracts_diagonal() {
        let m = manifold_identity();
        let diag = manifold_diagonal(&m);
        for i in 0..FEATURE_DIM {
            assert_eq!(diag[i], 1.0, "diagonal[{}] should be 1.0", i);
        }
    }

    #[test]
    fn manifold_loss_zero_is_zero() {
        let loss = ManifoldLoss::zero();
        assert!(loss.is_zero());
    }

    #[test]
    fn manifold_loss_between_identical_is_zero() {
        let m = manifold_identity();
        let loss = ManifoldLoss::between(&m, &m);
        assert!(loss.is_zero());
    }

    #[test]
    fn manifold_loss_between_different_is_nonzero() {
        let before = manifold_zero();
        let after = manifold_identity();
        let loss = ManifoldLoss::between(&before, &after);
        assert!(!loss.is_zero());
    }

    #[test]
    fn manifold_loss_combine_adds() {
        let before = manifold_zero();
        let after = manifold_identity();
        let loss = ManifoldLoss::between(&before, &after);
        let combined = loss.clone().combine(loss.clone());
        // Combined Frobenius should be larger than individual
        assert!(combined.total() > loss.total());
    }

    #[test]
    fn manifold_loss_total_is_frobenius() {
        // delta matrix with one 3 at [0][0] and one 4 at [0][1]
        // Frobenius = sqrt(3² + 4²) = sqrt(25) = 5.0
        let mut delta = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
        delta[0][0] = 3.0;
        delta[0][1] = 4.0;
        let frobenius = ManifoldLoss { delta }.total();
        assert!(
            (frobenius - 5.0).abs() < 1e-12,
            "Frobenius should be 5.0, got {frobenius}"
        );
    }

    #[test]
    fn active_trace_only_counts_active_dims() {
        // Dark diagonals should not appear in active_trace
        let mut delta = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
        for &d in DARK.iter() {
            delta[d][d] = 10.0;
        }
        let loss = ManifoldLoss { delta };
        assert_eq!(
            loss.active_trace(),
            0.0,
            "dark diagonals should not affect active_trace"
        );

        // Active diagonals: 6 dims × 2.0 = 12.0
        let mut delta2 = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
        for &d in ACTIVE.iter() {
            delta2[d][d] = 2.0;
        }
        let trace = ManifoldLoss { delta: delta2 }.active_trace();
        assert!(
            (trace - 12.0).abs() < 1e-12,
            "active_trace should be 12.0 (6 × 2.0), got {trace}"
        );
    }

    /// The dark trace counts only the dark diagonal: the mirror of the
    /// active one.
    #[test]
    fn dark_trace_only_counts_dark_dims() {
        let mut delta = [[0.0f64; FEATURE_DIM]; FEATURE_DIM];
        for &d in ACTIVE.iter() {
            delta[d][d] = 10.0;
        }
        for &d in DARK.iter() {
            delta[d][d] = 0.5;
        }
        delta[ACTIVE[0]][DARK[0]] = 7.0; // off the diagonal: not a trace
        let loss = ManifoldLoss { delta };
        assert_eq!(loss.dark_trace(), 5.0);
        assert_eq!(loss.active_trace(), 60.0);
    }

    /// The default loss is the zero loss; the total loss is infinite in
    /// every entry.
    #[test]
    fn default_is_zero_and_total_is_infinite_everywhere() {
        assert!(ManifoldLoss::default().is_zero());
        assert_eq!(
            ManifoldLoss::default().delta,
            <ManifoldLoss as Loss>::zero().delta
        );
        let total = <ManifoldLoss as Loss>::total();
        assert!(total.delta.iter().flatten().all(|&x| x == f64::INFINITY));
        assert!(!total.is_zero());
    }
}
