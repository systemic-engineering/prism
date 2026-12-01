//! `gl::spectrum`: rule 4's second reader of a spectrum, exact
//! (standing-002 Ask 2; the eigenform shape note's "Step 4 corrected", Mara).
//!
//! dsyev reads one triangle of a symmetric matrix, so for a period-p orbit's
//! permutation with p ≥ 3 it answered a confident, wrong spectrum. The exact
//! route is of a different failure family: the characteristic polynomial
//! over ℚ, factored into irreducibles, under a declared budget. It fails
//! loudly (over budget is a typed `Partial`), never silently.
//!
//! For the cyclic shift on p cells the charpoly is xᵖ − 1, the product of the
//! cyclotomic polynomials Φ_d for d | p. Its real roots (1, and −1 for even
//! p) come back as `Algebraic`; the rest are non-real and stay as the
//! factors that carry them, never dropped.

use num_bigint::BigInt;
use num_rational::BigRational;
use prism_laws::gl::{spectrum, Spectrum};
use prism_laws::poly::{Algebraic, Budget, NotSquare, ZPoly};
use prism_laws::room::{Q, Z};
use terni::{Imperfect, Located};

const BUDGET: Budget = Budget(64);

/// A polynomial from its integer coefficients, leading first.
fn zp(descending: &[i64]) -> ZPoly {
    ZPoly::from_descending(descending.iter().map(|&c| BigInt::from(c)))
}

/// The cyclic shift on p cells over ℤ: row i has its 1 at column i + 1 mod p.
fn shift(p: usize) -> Vec<Vec<Z>> {
    (0..p)
        .map(|i| {
            (0..p)
                .map(|j| Z::from(BigInt::from(u8::from(j == (i + 1) % p))))
                .collect()
        })
        .collect()
}

fn certified<R: prism_laws::gl::Scalar>(rows: &[Vec<R>]) -> Spectrum {
    match spectrum(rows, BUDGET) {
        Imperfect::Success(s) => s,
        other => panic!("not certified within {BUDGET:?}: {other:?}"),
    }
}

/// xᵖ − 1, leading first.
fn x_to_the_p_minus_one(p: usize) -> ZPoly {
    let mut c = vec![0_i64; p + 1];
    c[0] = 1;
    c[p] = -1;
    zp(&c)
}

/// ∏ fᵐ over the factors, times what is unresolved.
fn product(factors: &[(ZPoly, usize)], rest: &[ZPoly]) -> ZPoly {
    let one = zp(&[1]);
    let found = factors
        .iter()
        .fold(one, |acc, (f, m)| (0..*m).fold(acc, |a, _| &a * f));
    rest.iter().fold(found, |acc, r| &acc * r)
}

#[test]
fn the_shift_on_p_cells_has_charpoly_x_to_the_p_minus_one() {
    for p in 1..=5 {
        let s = certified(&shift(p));
        let mut want = vec![Q::from(0); p + 1];
        want[0] = Q::from(1);
        want[p] = Q::from(-1);
        assert_eq!(s.charpoly().coefficients(), &want[..], "p = {p}");
    }
}

/// The exact factorizations, in canonical order (degree, then coefficients
/// leading first), each with its multiplicity.
#[test]
fn x_to_the_p_minus_one_splits_into_cyclotomic_factors() {
    let (x_minus_1, x_plus_1) = (zp(&[1, -1]), zp(&[1, 1]));
    let cases: [(usize, Vec<ZPoly>); 5] = [
        (1, vec![x_minus_1.clone()]),
        (2, vec![x_minus_1.clone(), x_plus_1.clone()]),
        (3, vec![x_minus_1.clone(), zp(&[1, 1, 1])]),
        (4, vec![x_minus_1.clone(), x_plus_1.clone(), zp(&[1, 0, 1])]),
        (5, vec![x_minus_1.clone(), zp(&[1, 1, 1, 1, 1])]),
    ];
    for (p, factors) in cases {
        let s = certified(&shift(p));
        let want: Vec<(ZPoly, usize)> = factors.into_iter().map(|f| (f, 1)).collect();
        assert_eq!(s.factors(), &want[..], "p = {p}");
        assert_eq!(
            product(s.factors(), &[]),
            x_to_the_p_minus_one(p),
            "p = {p}"
        );
    }
}

/// The real roots are the linear factors' roots, as `Algebraic`: 1, and −1
/// for even p. The non-real roots are carried by the other factors, kept.
#[test]
fn the_real_roots_are_algebraic_and_the_non_real_are_kept_as_factors() {
    let one = (Algebraic::new(zp(&[1, -1]), 0), 1);
    let minus_one = (Algebraic::new(zp(&[1, 1]), 0), 1);
    let cases = [
        (1, vec![one.clone()], vec![]),
        (2, vec![one.clone(), minus_one.clone()], vec![]),
        (3, vec![one.clone()], vec![(zp(&[1, 1, 1]), 1)]),
        (4, vec![one.clone(), minus_one], vec![(zp(&[1, 0, 1]), 1)]),
        (5, vec![one], vec![(zp(&[1, 1, 1, 1, 1]), 1)]),
    ];
    for (p, real, non_real) in cases {
        let s = certified(&shift(p));
        assert_eq!(s.real(), real, "p = {p}");
        assert_eq!(s.non_real(), non_real, "p = {p}");
        // Every root is counted once: real ones, plus the non-real ones,
        // degree minus real roots per factor.
        let non_real_roots: usize = s
            .non_real()
            .iter()
            .map(|(f, m)| m * (f.degree().unwrap_or(0) - f.real_roots().len()))
            .sum();
        let real_roots: usize = s.real().iter().map(|(_, m)| m).sum();
        assert_eq!(real_roots + non_real_roots, p, "p = {p}");
    }
}

/// Over budget is a typed `Partial`: the factors found (none, at budget 0),
/// and the cofactor still to split, never a guess. A linear charpoly needs
/// no trial, so p = 1 is certified even at budget 0.
#[test]
fn over_budget_is_a_partial_never_a_silent_number() {
    for p in 2..=5 {
        match spectrum(&shift(p), Budget(0)) {
            Imperfect::Partial(s, rest) => {
                assert!(s.factors().is_empty(), "p = {p}: {:?}", s.factors());
                assert_eq!(rest, Located::new(vec![x_to_the_p_minus_one(p)]), "p = {p}");
                assert!(s.real().is_empty() && s.non_real().is_empty());
            }
            other => panic!("p = {p}: {other:?}"),
        }
    }
    assert!(matches!(
        spectrum(&shift(1), Budget(0)),
        Imperfect::Success(_)
    ));
}

/// Multiplicity is the charpoly's: (x − 1)² for the identity, x(x − 1)(x − 3)
/// for the path's Laplacian (the symmetric control), and over ℚ the minimal
/// polynomial is primitive over ℤ: ½·I₂ has (2x − 1)².
#[test]
fn repeated_roots_and_rational_entries() {
    let z = |n: i64| Z::from(BigInt::from(n));
    let identity = vec![vec![z(1), z(0)], vec![z(0), z(1)]];
    let s = certified(&identity);
    assert_eq!(s.factors(), &[(zp(&[1, -1]), 2)]);
    assert_eq!(s.real(), vec![(Algebraic::new(zp(&[1, -1]), 0), 2)]);

    let lap = vec![
        vec![z(1), z(-1), z(0)],
        vec![z(-1), z(2), z(-1)],
        vec![z(0), z(-1), z(1)],
    ];
    let s = certified(&lap);
    assert_eq!(
        s.factors(),
        &[(zp(&[1, -3]), 1), (zp(&[1, -1]), 1), (zp(&[1, 0]), 1)]
    );
    assert!(s.non_real().is_empty());

    let half = Q::from(BigRational::new(BigInt::from(1), BigInt::from(2)));
    let halves = vec![vec![half.clone(), Q::from(0)], vec![Q::from(0), half]];
    let s = certified(&halves);
    assert_eq!(s.factors(), &[(zp(&[2, -1]), 2)]);
    assert_eq!(s.real(), vec![(Algebraic::new(zp(&[2, -1]), 0), 2)]);
}

#[test]
fn a_ragged_matrix_is_refused() {
    let z = |n: i64| Z::from(BigInt::from(n));
    assert_eq!(
        spectrum(&[vec![z(1), z(0)]], BUDGET),
        Imperfect::Failure(NotSquare, Located::new(Vec::new()))
    );
    // The empty matrix: charpoly 1, nothing to split.
    let s = certified::<Z>(&[]);
    assert_eq!(s.charpoly().coefficients(), &[Q::from(1)]);
    assert!(s.factors().is_empty());
}
