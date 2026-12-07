//! prism-035, Mara's OPEN 11 and her bound: a holonomy is kept as its
//! element (an endomorphism of the fiber: associative, with identity,
//! possibly non-commutative, no absorbing element, no union). It offers
//! `inverse()` only when the loop's composed optic kind is Iso, and its
//! norm only as a declared reading of `‖h − I‖` under a named ruler.

use std::collections::BTreeSet;

use prismqueer::loop_holonomy::{ByIso, Endomorphism, Holonomy, Invertible, NormFromIdentity};
use prismqueer::ruler::NamedRuler;
use prismqueer::OpticKind;
use terni::{Imperfect, Located, Loss};

/// An integer 2×2 matrix, acting on the fiber ℤ².
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct M([[i64; 2]; 2]);

impl Endomorphism for M {
    fn identity() -> Self {
        M([[1, 0], [0, 1]])
    }
    /// `self` first, then `next`: the matrix `next · self`.
    fn then(&self, next: &Self) -> Self {
        let (a, b) = (next.0, self.0);
        M([
            [
                a[0][0] * b[0][0] + a[0][1] * b[1][0],
                a[0][0] * b[0][1] + a[0][1] * b[1][1],
            ],
            [
                a[1][0] * b[0][0] + a[1][1] * b[1][0],
                a[1][0] * b[0][1] + a[1][1] * b[1][1],
            ],
        ])
    }
}

/// Determinant 1 (SL(2, ℤ)): the adjugate is the inverse.
impl Invertible for M {
    fn inverse(&self) -> Self {
        let [[a, b], [c, d]] = self.0;
        M([[d, -b], [-c, a]])
    }
}

/// The Frobenius norm of `h − I`, squared (exact): zero only on the identity.
impl NormFromIdentity for M {
    fn norm_from_identity(&self) -> f64 {
        let [[a, b], [c, d]] = self.0;
        ((a - 1).pow(2) + b.pow(2) + c.pow(2) + (d - 1).pow(2)) as f64
    }
}

const SHEAR: M = M([[1, 1], [0, 1]]);
const LOWER: M = M([[1, 0], [1, 1]]);
const FROB: NamedRuler = NamedRuler::unsigned(
    "test.loop_holonomy.frobenius",
    "squared Frobenius norm of h - I",
);

/// A map of a finite set, as a table, or the identity of any finite set.
#[derive(Clone, Debug, PartialEq)]
enum Table {
    Id,
    Of(Vec<usize>),
}

impl Endomorphism for Table {
    fn identity() -> Self {
        Table::Id
    }
    fn then(&self, next: &Self) -> Self {
        match (self, next) {
            (Table::Id, x) | (x, Table::Id) => x.clone(),
            (Table::Of(f), Table::Of(g)) => Table::Of(f.iter().map(|&i| g[i]).collect()),
        }
    }
}

impl Table {
    /// Whether this is the identity on `n` points.
    fn is_identity_on(&self, n: usize) -> bool {
        match self {
            Table::Id => true,
            Table::Of(f) => *f == (0..n).collect::<Vec<_>>(),
        }
    }
}

// (i) two laps of a shear compose to its square; a union can't see that.
#[test]
fn two_laps_of_a_shear_are_its_square_and_a_union_says_one_lap() {
    let lap = Holonomy::iso(SHEAR);
    let twice = lap.clone().then(lap);
    assert_eq!(*twice.element(), M([[1, 2], [0, 1]]));

    // The same two laps as a terni Loss: `combine` is a union, so two laps
    // read as one. That is why the holonomy isn't a Loss (Mara, PROVED).
    let as_loss = |m: M| Located::new(BTreeSet::from([m]));
    assert_eq!(
        as_loss(SHEAR).combine(as_loss(SHEAR)),
        as_loss(SHEAR),
        "the union keeps S once"
    );
    assert_ne!(as_loss(SHEAR), as_loss(twice.element().clone()));
}

#[test]
fn the_element_composes_in_order_and_does_not_commute() {
    let sl = Holonomy::iso(SHEAR).then(Holonomy::iso(LOWER));
    let ls = Holonomy::iso(LOWER).then(Holonomy::iso(SHEAR));
    // `then` is "first, then": S then L is the matrix L·S. Mara's §2.1
    // product S·L = [[2,1],[1,1]] is L first, then S.
    assert_eq!(*sl.element(), M([[1, 1], [1, 2]]));
    assert_eq!(*ls.element(), M([[2, 1], [1, 1]]));
    assert_ne!(sl.element(), ls.element());
}

// The bound's group side: an all-Iso loop offers its inverse.
#[test]
fn an_iso_loop_offers_its_inverse() {
    let h = Holonomy::iso(SHEAR).then(Holonomy::iso(LOWER));
    let back = h.clone().then(h.inverse());
    assert_eq!(*back.element(), M::identity());
    assert_eq!(h.kind(), Ok(OpticKind::Iso));
    assert_eq!(h.invertibility(), Imperfect::True(()));
}

/// The empty loop: the identity, of kind Iso, proved invertible.
#[test]
fn the_empty_loop_is_the_identity() {
    let none = Holonomy::<M, ByIso>::identity();
    assert_eq!(*none.element(), M::identity());
    assert_eq!(none.kind(), Ok(OpticKind::Iso));
    assert!(none.legs().is_empty());
    assert_eq!(none.invertibility(), Imperfect::True(()));
}

// (ii), at the level of values: a forgetful lens leg e = (a, b) ↦ (a, b₀)
// is idempotent and not the identity, so nothing undoes it. Its loop is not
// Iso. (That `inverse()` doesn't exist on it is the compile_fail doctest on
// `Holonomy::inverse`.)
#[test]
fn a_forgetful_leg_is_idempotent_and_its_loop_is_not_iso() {
    // A × B with A = B = {0, 1}, encoded (a, b) = 2a + b; b₀ = 0.
    let forget = Table::Of(vec![0, 0, 2, 2]);
    let e = Holonomy::leg(OpticKind::Lens, forget.clone());
    let ee = e.clone().then(e);
    assert_eq!(*ee.element(), forget);
    assert!(!ee.element().is_identity_on(4));
    assert_eq!(ee.kind(), Ok(OpticKind::Lens));
    assert!(ee.invertibility().is_maybe());
}

// (iii) a section followed by its retraction composes to id_A from non-Iso
// legs. The kind lattice doesn't prove it invertible, and doesn't refute it
// either: its invertibility reads Maybe, never "has no inverse".
#[test]
fn a_section_then_its_retraction_is_the_identity_and_reads_maybe() {
    // s: A → A × B, a ↦ (a, b₀); r: A × B → A, fst.
    let s = Holonomy::leg(OpticKind::Prism, Table::Of(vec![0, 2]));
    let r = Holonomy::leg(OpticKind::Lens, Table::Of(vec![0, 0, 1, 1]));
    let rs = s.then(r);
    assert!(rs.element().is_identity_on(2), "r ∘ s = id_A");
    assert_eq!(rs.kind(), Ok(OpticKind::AffineTraversal));
    let read = rs.invertibility();
    assert!(!matches!(read, Imperfect::False(..)), "{read:?}");
    assert_eq!(
        read,
        Imperfect::Maybe((), Located::new(vec![OpticKind::Prism, OpticKind::Lens]))
    );
}

// Seam's law (spectral.engineer seam/composed-models): a loop whose legs are
// all exact composes to an exact element; one lossy leg and it doesn't.
#[test]
fn exact_legs_compose_exact_and_one_lossy_leg_does_not() {
    let exact = Holonomy::iso(SHEAR)
        .then(Holonomy::iso(LOWER))
        .then(Holonomy::iso(SHEAR));
    assert_eq!(exact.invertibility(), Imperfect::True(()));

    let one_lossy = Holonomy::iso(SHEAR)
        .then(Holonomy::leg(OpticKind::Lens, LOWER))
        .then(Holonomy::iso(SHEAR));
    assert_eq!(one_lossy.element(), exact.element(), "the same element");
    assert_eq!(one_lossy.kind(), Ok(OpticKind::Lens));
    assert_eq!(
        one_lossy.invertibility(),
        Imperfect::Maybe((), Located::new(vec![OpticKind::Lens]))
    );
}

/// A fold and a setter on one loop: the kinds refuse to compose, by name.
#[test]
fn a_loop_through_a_fold_and_a_setter_names_its_incomposable_pair() {
    let l = Holonomy::leg(OpticKind::Fold, SHEAR).then(Holonomy::leg(OpticKind::Setter, LOWER));
    let refused = l.kind().expect_err("fold then setter has no kind");
    assert_eq!(
        (refused.first, refused.then),
        (OpticKind::Fold, OpticKind::Setter)
    );
}

// The norm comes only through the declared projection, and names its ruler.
#[test]
fn the_norm_is_a_reading_under_its_declared_ruler() {
    let h = Holonomy::iso(SHEAR).then(Holonomy::iso(SHEAR));
    let reading = h.read(FROB);
    assert_eq!(reading.sum_under(&FROB), Some(4.0));
    let other = NamedRuler::undeclared("test.loop_holonomy.other");
    assert_eq!(reading.sum_under(&other), None);
    // A shear has the identity's trace; the norm of h − I sees it.
    assert!(Holonomy::iso(SHEAR).read(FROB).sum_under(&FROB) > Some(0.0));
    assert_eq!(
        Holonomy::<M, ByIso>::identity().read(FROB).sum_under(&FROB),
        Some(0.0)
    );
}
