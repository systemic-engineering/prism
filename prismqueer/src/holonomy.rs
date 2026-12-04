//! Holonomy carriers: losses that are also metrics, and name their ruler.
//!
//! A [`Transport`](crate::Transport)'s holonomy must be a
//! [`Metric`](terni::Metric): the commutator `‖[A, B]‖` is the distance
//! between two holonomies. Standing order 002 asks that no number go
//! without its ruler (rule 1), and P6 that no loss's `combine` add. Two
//! carriers do both:
//!
//! - [`Dropped`]: the located items a transport dropped (Fate's dimensions,
//!   a fixture's coordinates). No number at all. Its distance is the
//!   symmetric difference, the items lost on one side only
//!   ([`SymmetricDifference`]), and the triangle is "contained in the
//!   union".
//! - [`Magnitude`]: magnitudes, each under its [`NamedRuler`]. `combine` is
//!   the union of readings. Its distance is `|a − b|` under the one ruler
//!   both sides were read in ([`AbsoluteDifference`]); across rulers, or
//!   once several readings are joined, there is no distance to take, and it
//!   reads total, never a guess.
//!
//! Either way a distance of nothing is `zero()`, so `‖[A, A]‖` is zero.

use crate::ruler::{NamedRuler, Reading};
use std::collections::BTreeSet;
use terni::{Located, Loss, Measured, Metric};

// ---------------------------------------------------------------------------
// Dropped
// ---------------------------------------------------------------------------

/// The comparison a [`Dropped`] distance is taken in: the items lost on one
/// side only. A set, never a count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct SymmetricDifference;

/// A located loss: the items a transport dropped, and whether everything
/// was. A [`Metric`] by symmetric difference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dropped<T: Ord + Clone>(Located<BTreeSet<T>>);

impl<T: Ord + Clone> Default for Dropped<T> {
    /// Nothing dropped.
    fn default() -> Self {
        Dropped(Located::new(BTreeSet::new()))
    }
}

impl<T: Ord + Clone> Dropped<T> {
    /// A loss of exactly these items.
    pub fn new(items: impl IntoIterator<Item = T>) -> Self {
        Dropped(Located::new(items.into_iter().collect()))
    }

    /// The dropped items.
    pub fn items(&self) -> &BTreeSet<T> {
        self.0.items()
    }

    /// Whether everything was dropped, located or not.
    pub fn is_all(&self) -> bool {
        self.0.is_all()
    }
}

impl<T: Ord + Clone> Loss for Dropped<T> {
    fn zero() -> Self {
        Self::default()
    }
    fn total() -> Self {
        Dropped(Located::total())
    }
    fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    fn combine(self, other: Self) -> Self {
        Dropped(self.0.combine(other.0))
    }
}

impl<T: Ord + Clone> Metric for Dropped<T> {
    type Value = Dropped<T>;
    type Ruler = SymmetricDifference;

    /// A set has no sign.
    fn is_non_negative(&self) -> bool {
        true
    }

    /// The items dropped on one side only. Everything against everything
    /// is nothing; everything against a located set can't be located, so
    /// it is everything.
    fn distance_to(&self, other: &Self) -> Measured<Dropped<T>, SymmetricDifference> {
        let value = match (self.is_all(), other.is_all()) {
            (true, true) => Dropped::zero(),
            (true, false) | (false, true) => Dropped::total(),
            (false, false) => {
                Dropped::new(self.items().symmetric_difference(other.items()).cloned())
            }
        };
        Measured::new(value, SymmetricDifference)
    }

    /// `d(a, c) ⊆ d(a, b) ∪ d(b, c)`.
    fn triangle(&self, b: &Self, c: &Self) -> bool {
        let ac = self.distance_to(c).value;
        let ab = self.distance_to(b).value;
        let bc = b.distance_to(c).value;
        if ab.is_all() || bc.is_all() {
            return true;
        }
        !ac.is_all()
            && ac
                .items()
                .iter()
                .all(|x| ab.items().contains(x) || bc.items().contains(x))
    }
}

// ---------------------------------------------------------------------------
// Magnitude
// ---------------------------------------------------------------------------

/// The comparison a [`Magnitude`] distance is taken in: `|a − b|`, under
/// the one ruler both sides were read in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AbsoluteDifference;

/// Magnitudes, each under its named ruler. A [`Loss`] whose `combine` is the
/// union of readings, and a [`Metric`] by [`AbsoluteDifference`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Magnitude(Reading);

/// What a [`Magnitude`] reads as one side of a distance.
enum Side {
    /// No reading: no loss, zero on every ruler.
    Nothing,
    /// Exactly one reading.
    One(f64, NamedRuler),
    /// Several readings, or everything lost: no one value to compare.
    Many,
}

impl Magnitude {
    /// One magnitude under `ruler`.
    pub fn one(value: f64, ruler: NamedRuler) -> Self {
        Magnitude(Reading::one(value, ruler))
    }

    /// The readings.
    pub fn readings(&self) -> &Reading {
        &self.0
    }

    /// The value, if this is exactly one reading and it was taken under
    /// `ruler`.
    pub fn value_under(&self, ruler: &NamedRuler) -> Option<f64> {
        match self.side() {
            Side::One(v, r) if r == *ruler => Some(v),
            _ => None,
        }
    }

    fn side(&self) -> Side {
        if self.0.is_all() || self.0.len() > 1 {
            return Side::Many;
        }
        match self.0.iter().next() {
            Some(&(v, r)) => Side::One(v, r),
            None => Side::Nothing,
        }
    }

    /// `|a − b|` under `ruler`; exactly zero is no reading at all.
    fn gap(a: f64, b: f64, ruler: NamedRuler) -> Self {
        let d = (a - b).abs();
        if d == 0.0 {
            Magnitude::zero()
        } else {
            Magnitude::one(d, ruler)
        }
    }
}

impl Loss for Magnitude {
    fn zero() -> Self {
        Magnitude(Reading::zero())
    }
    fn total() -> Self {
        Magnitude(Reading::total())
    }
    fn is_zero(&self) -> bool {
        self.0.is_zero()
    }
    fn combine(self, other: Self) -> Self {
        Magnitude(self.0.combine(other.0))
    }
}

impl Metric for Magnitude {
    type Value = Magnitude;
    type Ruler = AbsoluteDifference;

    /// Every reading is `>= 0` (a NaN is not).
    fn is_non_negative(&self) -> bool {
        self.0.iter().all(|(v, _)| *v >= 0.0)
    }

    /// `|a − b|` under the ruler both were read in; no reading counts as zero
    /// on any ruler. Across rulers, or against several joined readings or
    /// everything, there is no distance to take: total.
    fn distance_to(&self, other: &Self) -> Measured<Magnitude, AbsoluteDifference> {
        let value = match (self.side(), other.side()) {
            (Side::Nothing, Side::Nothing) => Magnitude::zero(),
            (Side::Nothing, Side::One(v, r)) | (Side::One(v, r), Side::Nothing) => {
                Magnitude::gap(v, 0.0, r)
            }
            (Side::One(a, ra), Side::One(b, rb)) if ra == rb => Magnitude::gap(a, b, ra),
            _ => Magnitude::total(),
        };
        Measured::new(value, AbsoluteDifference)
    }

    /// `d(a, c) <= d(a, b) + d(b, c)`, all three under one ruler. Distances
    /// that can't be read under one ruler are not comparable: false.
    fn triangle(&self, b: &Self, c: &Self) -> bool {
        let read = |m: Magnitude| match m.side() {
            Side::Nothing => Some((0.0, None)),
            Side::One(v, r) => Some((v, Some(r))),
            Side::Many => None,
        };
        let (Some(ac), Some(ab), Some(bc)) = (
            read(self.distance_to(c).value),
            read(self.distance_to(b).value),
            read(b.distance_to(c).value),
        ) else {
            return false;
        };
        let mut rulers = [ac.1, ab.1, bc.1].into_iter().flatten();
        let one_ruler = match rulers.next() {
            Some(first) => rulers.all(|r| r == first),
            None => true,
        };
        one_ruler && ac.0 <= ab.0 + bc.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: NamedRuler = NamedRuler::unsigned("test.r", "a fixture's units");
    const S: NamedRuler = NamedRuler::unsigned("test.s", "another fixture's units");

    fn m(v: f64) -> Magnitude {
        Magnitude::one(v, R)
    }

    /// The loss laws (terni 0.8, P6): zero is the identity, total absorbs,
    /// total is never zero.
    fn laws<L: Loss + PartialEq + std::fmt::Debug>(sample: L) {
        assert!(!L::total().is_zero(), "total reads zero");
        assert_ne!(L::total(), L::zero());
        assert!(L::zero().is_zero());
        assert!(!sample.is_zero());
        assert_eq!(L::zero().combine(sample.clone()), sample);
        assert_eq!(sample.clone().combine(L::zero()), sample);
        assert_eq!(sample.clone().combine(L::total()), L::total());
        assert_eq!(L::total().combine(sample), L::total());
    }

    #[test]
    fn dropped_keeps_the_loss_laws() {
        laws(Dropped::new([2usize, 3]));
    }

    #[test]
    fn magnitude_keeps_the_loss_laws() {
        laws(m(2.0));
    }

    #[test]
    fn dropped_combine_unites_and_never_adds() {
        let u = Dropped::new([1usize]).combine(Dropped::new([1, 2]));
        assert_eq!(u.items(), &BTreeSet::from([1, 2]));
    }

    #[test]
    fn magnitude_combine_joins_and_never_adds() {
        let j = m(2.0).combine(m(3.0));
        assert_eq!(j.readings().len(), 2, "joined, never netted");
        assert_eq!(
            j.readings().sum_under(&R),
            Some(5.0),
            "a sum only when asked"
        );
        assert_eq!(j.value_under(&R), None, "no one value");
    }

    #[test]
    fn dropped_distance_is_the_symmetric_difference() {
        let a = Dropped::new([1usize, 2]);
        let b = Dropped::new([2usize, 3]);
        let d = a.distance_to(&b);
        assert_eq!(d.value, Dropped::new([1, 3]));
        assert_eq!(d.ruler, SymmetricDifference);
        assert_eq!(d.value, b.distance_to(&a).value);
        assert!(a.distance_to(&a).value.is_zero());
        assert!(a.is_non_negative());
    }

    #[test]
    fn dropped_distance_against_everything() {
        let all = Dropped::<usize>::total();
        let a = Dropped::new([1usize]);
        assert!(all.distance_to(&all).value.is_zero());
        assert!(all.distance_to(&a).value.is_all());
        assert!(a.distance_to(&all).value.is_all());
    }

    #[test]
    fn dropped_triangle_is_containment_in_the_union() {
        let sets = [
            Dropped::new([]),
            Dropped::new([1usize]),
            Dropped::new([1usize, 2]),
            Dropped::new([3usize]),
            Dropped::total(),
        ];
        for a in &sets {
            for b in &sets {
                for c in &sets {
                    assert!(a.triangle(b, c), "{a:?} {b:?} {c:?}");
                }
            }
        }
    }

    #[test]
    fn magnitude_distance_is_the_absolute_difference_under_one_ruler() {
        let d = m(2.0).distance_to(&m(5.0));
        assert_eq!(d.value, m(3.0));
        assert_eq!(d.ruler, AbsoluteDifference);
        assert_eq!(m(5.0).distance_to(&m(2.0)).value, m(3.0));
        assert!(m(2.0).distance_to(&m(2.0)).value.is_zero());
        // no reading is zero on every ruler
        assert_eq!(Magnitude::zero().distance_to(&m(2.0)).value, m(2.0));
        assert_eq!(m(2.0).distance_to(&Magnitude::zero()).value, m(2.0));
        assert!(Magnitude::zero()
            .distance_to(&Magnitude::zero())
            .value
            .is_zero());
    }

    #[test]
    fn magnitude_across_rulers_has_no_distance() {
        let other = Magnitude::one(2.0, S);
        assert!(m(2.0).distance_to(&other).value.readings().is_all());
        assert!(m(2.0)
            .combine(m(1.0))
            .distance_to(&m(2.0))
            .value
            .readings()
            .is_all());
        assert!(Magnitude::total()
            .distance_to(&m(2.0))
            .value
            .readings()
            .is_all());
    }

    #[test]
    fn magnitude_triangle_holds_under_one_ruler_only() {
        let xs = [Magnitude::zero(), m(0.5), m(1.0), m(2.5), m(4.0)];
        for a in &xs {
            for b in &xs {
                for c in &xs {
                    assert!(a.triangle(b, c), "{a:?} {b:?} {c:?}");
                }
            }
        }
        assert!(!m(1.0).triangle(&Magnitude::one(2.0, S), &m(3.0)));
        assert!(!m(1.0).triangle(&Magnitude::total(), &m(3.0)));
        // a distance read under another ruler than the others' fails too
        assert!(!Magnitude::zero().triangle(&m(1.0), &Magnitude::one(2.0, S)));
    }

    #[test]
    fn magnitude_non_negativity_is_read_per_reading() {
        assert!(m(0.0).is_non_negative());
        assert!(!m(-1.0).is_non_negative());
        assert!(!m(f64::NAN).is_non_negative());
        assert_eq!(m(2.0).value_under(&S), None);
        assert_eq!(m(2.0).value_under(&R), Some(2.0));
    }
}
