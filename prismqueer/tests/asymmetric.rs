//! The public eigen functions refuse an asymmetric matrix
//! (docs/spec/lapack-failures.md, "Asymmetric input"; standing-002 Ask 2;
//! the eigenform shape note's "Step 4 corrected", Mara).
//!
//! `ffi::eigenvalues` and `ffi::eigensystem` call LAPACK's `dsyev`, which
//! reads one triangle of a symmetric matrix and never looks at the other. An
//! asymmetric matrix comes back as the spectrum of a different matrix,
//! confidently. The fixtures that agree (the block, p = 1; the blinker, p = 2,
//! whose permutation matrix *is* symmetric) are exactly the ones that can't
//! tell; the period-p orbit's permutation for p ≥ 3 can. So the check is
//! exact: entry (i, j) equals entry (j, i) bit for bit, and a NaN is refused
//! (it equals nothing). No tolerance.

#![cfg(feature = "lapack")]

use prismqueer::ffi::{self, Fault, Routine};

/// The cyclic shift on p cells, row-major: cell i moves to cell i + 1 mod p,
/// so row i has its 1 at column i + 1 mod p. A period-p orbit's permutation.
fn shift(p: usize) -> Vec<f64> {
    (0..p * p)
        .map(|at| f64::from(u8::from(at % p == (at / p + 1) % p)))
        .collect()
}

fn refused(row: usize, col: usize) -> Fault {
    Fault::NotSymmetric {
        routine: Routine::Dsyev,
        row,
        col,
    }
}

#[test]
fn the_block_and_the_blinker_are_symmetric_and_pass() {
    // p = 1: [1], eigenvalue 1.
    assert_eq!(ffi::eigenvalues(1, &shift(1)), Ok(vec![1.0]));
    // p = 2: the swap, symmetric; eigenvalues −1, 1.
    let swap = ffi::eigenvalues(2, &shift(2)).expect("symmetric");
    assert_eq!(swap.len(), 2);
    assert!((swap[0] + 1.0).abs() < 1e-12 && (swap[1] - 1.0).abs() < 1e-12);
    assert!(ffi::eigensystem(2, &shift(2)).is_ok());
}

/// p ≥ 3: refused at (0, 1), where the shift has its 1 and (1, 0) has 0.
/// Before the check, dsyev answered the path graph's spectrum,
/// 2cos(kπ/(p + 1)), a reading with |λ| > 1 for a permutation, whose every
/// eigenvalue has modulus 1.
#[test]
fn an_orbit_of_period_three_or_more_is_refused_as_not_symmetric() {
    for p in 3..=5 {
        let m = shift(p);
        let read = ffi::eigenvalues(p, &m);
        let largest = read
            .as_ref()
            .map(|v| v.iter().fold(0.0_f64, |a, x| a.max(x.abs())))
            .ok();
        assert_eq!(
            read,
            Err(refused(0, 1)),
            "p = {p}: dsyev answered a spectrum, largest |λ| = {largest:?}; \
             a permutation's eigenvalues all have modulus 1"
        );
        assert_eq!(ffi::eigensystem(p, &m).map(|_| ()), Err(refused(0, 1)));
    }
}

/// Bit for bit, never within a tolerance: one ulp apart is refused.
#[test]
fn one_ulp_of_asymmetry_is_refused() {
    let next = f64::from_bits(1.0_f64.to_bits() + 1);
    assert_eq!(
        ffi::eigenvalues(2, &[2.0, 1.0, next, 2.0]),
        Err(refused(0, 1))
    );
    // The pair is found wherever it is: the last row and column.
    let m = [
        1.0, 0.0, 0.0, //
        0.0, 1.0, 5.0, //
        0.0, 5.5, 1.0,
    ];
    assert_eq!(ffi::eigenvalues(3, &m), Err(refused(1, 2)));
    // Read from the lower triangle as well as the upper: only the lower
    // entry differs from what a symmetric matrix would hold.
    let lower = [1.0, 2.0, 7.0, 1.0];
    assert_eq!(ffi::eigensystem(2, &lower).map(|_| ()), Err(refused(0, 1)));
}

/// NaN equals nothing: on the diagonal, or mirrored with the same bits.
/// And bit for bit means 0.0 and −0.0 are two entries.
#[test]
fn a_nan_is_refused_and_signed_zeros_differ() {
    assert_eq!(
        ffi::eigenvalues(2, &[1.0, 0.0, 0.0, f64::NAN]),
        Err(refused(1, 1))
    );
    assert_eq!(
        ffi::eigenvalues(2, &[1.0, f64::NAN, f64::NAN, 1.0]),
        Err(refused(0, 1))
    );
    assert_eq!(
        ffi::eigenvalues(2, &[1.0, 0.0, -0.0, 1.0]),
        Err(refused(0, 1))
    );
}

/// The symmetric control: a Laplacian (the path on three vertices, spectrum
/// 0, 1, 3) reads as before. (Bit for bit against the unchecked path:
/// `ffi::tests::a_symmetric_matrix_reads_bit_for_bit_as_before`.)
#[test]
fn a_laplacian_is_unchanged() {
    let lap = [
        1.0, -1.0, 0.0, //
        -1.0, 2.0, -1.0, //
        0.0, -1.0, 1.0,
    ];
    let values = ffi::eigenvalues(3, &lap).expect("symmetric");
    for (v, want) in values.iter().zip([0.0, 1.0, 3.0]) {
        assert!((v - want).abs() < 1e-12, "{values:?}");
    }
    let (system, _) = ffi::eigensystem(3, &lap).expect("symmetric");
    for (v, want) in system.iter().zip([0.0, 1.0, 3.0]) {
        assert!((v - want).abs() < 1e-12, "{system:?}");
    }
    assert_eq!(ffi::eigenvalues(0, &[]), Ok(vec![]));
}
