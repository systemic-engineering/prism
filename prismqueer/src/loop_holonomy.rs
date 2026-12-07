//! A holonomy kept as its element (prism-035; Mara's OPEN 11 and her bound).
//!
//! Glue maps around a loop and the loop's holonomy is their product: an
//! element of the fiber's endomorphism monoid. It is associative, has an
//! identity, may not commute, and has neither an absorbing element nor a
//! union. So it is not a `terni::Loss` (PROVED, Mara: a `Loss` has an
//! absorbing `total()`, which no nontrivial group has, and its `combine` is
//! a union: two laps of a shear `S` give `S²`, the union gives `S`). And it
//! is not a `Metric` either: a number can't compose (`‖gh‖` isn't fixed by
//! `‖g‖` and `‖h‖`), and by trace a shear reads as the identity.
//!
//! What this module keeps:
//!
//! - [`Holonomy`]: the element, and the optic kind of every leg it was
//!   composed from (prism-032's [`OpticKind`]).
//! - [`Holonomy::inverse`] only on a loop whose legs are all Iso
//!   ([`ByIso`]): Iso is reached only from Iso, so that loop's composite is
//!   Iso and undoes. Any other loop ([`NotIso`]) has no `inverse()`.
//! - [`Holonomy::invertibility`]: `True` on an Iso loop; `Maybe` on any
//!   other, naming the legs the kind lattice couldn't vouch for. Never
//!   `False` and never "has no inverse": a section followed by its
//!   retraction is the identity, from legs that aren't Iso. The bound
//!   doesn't claim more than the lattice proves.
//! - [`Holonomy::read`]: the only way to a number, a reading of `‖h − I‖`
//!   under a declared [`NamedRuler`] (standing-002, rule 1). Never a trace.
//!
//! The leg kinds are a declaration: [`Holonomy::iso`] states that a leg is
//! Iso, as a `Transport` impl states its types. A leg whose kind is only
//! known at run time goes through [`Holonomy::leg`], which never claims Iso.
//!
//! `bundle::Transport` still asks for `Holonomy: Metric`; moving it onto
//! this element is prism-035's next step (see its docs).

use std::marker::PhantomData;

use terni::{Imperfect, Located};

use crate::optic_kind::{Incomposable, OpticKind};
use crate::ruler::{NamedRuler, Reading};

/// An element of a fiber's endomorphism monoid: what a loop does to the
/// fiber, kept whole.
///
/// Laws (the implementor's, as `GroupStructure`'s are):
/// - identity: `identity().then(x) == x == x.then(&identity())`;
/// - associativity: `a.then(b).then(c) == a.then(&b.then(c))`.
///
/// Not asked: commutativity, an absorbing element, a union.
pub trait Endomorphism: Clone + PartialEq {
    /// Doing nothing.
    fn identity() -> Self;

    /// `self` first, then `next`.
    fn then(&self, next: &Self) -> Self;
}

/// An endomorphism with a two-sided inverse:
/// `x.then(&x.inverse()) == identity() == x.inverse().then(x)`.
///
/// Having one is not enough for a [`Holonomy`] to offer it: the loop must
/// also be Iso ([`ByIso`]).
pub trait Invertible: Endomorphism {
    /// The element that undoes `self`.
    fn inverse(&self) -> Self;
}

/// A norm of `h − I`: how far an element is from doing nothing, zero only
/// on the identity. Never a trace: a shear has the identity's trace.
///
/// What the number is gets said by the ruler it is read under
/// ([`Holonomy::read`]), not here.
pub trait NormFromIdentity: Endomorphism {
    /// `‖self − I‖`, in the implementor's norm.
    fn norm_from_identity(&self) -> f64;
}

mod sealed {
    pub trait Sealed {}
    impl Sealed for super::ByIso {}
    impl Sealed for super::NotIso {}
}

/// The type-level part of a loop's optic kind that decides `inverse()`:
/// Iso or not. Sealed; the two kinds are [`ByIso`] and [`NotIso`].
pub trait LoopKind: sealed::Sealed {
    /// Whether this is [`ByIso`].
    const IS_ISO: bool;
}

/// Every leg Iso, so the loop is Iso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByIso;

/// At least one leg not shown Iso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotIso;

impl LoopKind for ByIso {
    const IS_ISO: bool = true;
}

impl LoopKind for NotIso {
    const IS_ISO: bool = false;
}

/// The kind of `Self` then `K`: Iso only from Iso and Iso.
pub trait Then<K: LoopKind>: LoopKind {
    /// The composite's kind.
    type Out: LoopKind;
}

impl Then<ByIso> for ByIso {
    type Out = ByIso;
}
impl Then<NotIso> for ByIso {
    type Out = NotIso;
}
impl Then<ByIso> for NotIso {
    type Out = NotIso;
}
impl Then<NotIso> for NotIso {
    type Out = NotIso;
}

/// A loop's holonomy: its element, and the kinds of the legs it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Holonomy<H, K> {
    element: H,
    legs: Vec<OpticKind>,
    unvouched: Vec<OpticKind>,
    kind: PhantomData<K>,
}

impl<H: Endomorphism> Holonomy<H, ByIso> {
    /// The empty loop: the identity, of kind Iso.
    pub fn identity() -> Self {
        Holonomy {
            element: H::identity(),
            legs: Vec::new(),
            unvouched: Vec::new(),
            kind: PhantomData,
        }
    }

    /// One leg, declared Iso.
    pub fn iso(element: H) -> Self {
        Holonomy {
            element,
            legs: vec![OpticKind::Iso],
            unvouched: Vec::new(),
            kind: PhantomData,
        }
    }
}

impl<H: Invertible> Holonomy<H, ByIso> {
    /// The loop run backwards. Only an Iso loop has one; on any other loop
    /// this method doesn't exist (Mara's bound, test (ii)):
    ///
    /// ```compile_fail
    /// use prismqueer::loop_holonomy::{Endomorphism, Holonomy, Invertible};
    /// use prismqueer::OpticKind;
    ///
    /// // e = (a, b) ↦ (a, b₀) on A × B = {0,1}², as a table: e·e = e ≠ id.
    /// #[derive(Clone, PartialEq)]
    /// struct Forget(Vec<usize>);
    /// impl Endomorphism for Forget {
    ///     fn identity() -> Self { Forget(vec![0, 1, 2, 3]) }
    ///     fn then(&self, n: &Self) -> Self { Forget(self.0.iter().map(|&i| n.0[i]).collect()) }
    /// }
    /// impl Invertible for Forget {
    ///     fn inverse(&self) -> Self { self.clone() }
    /// }
    ///
    /// let e = Holonomy::leg(OpticKind::Lens, Forget(vec![0, 0, 2, 2]));
    /// let _ = e.clone().then(e).inverse();
    /// ```
    pub fn inverse(&self) -> Self {
        Holonomy {
            element: self.element.inverse(),
            legs: self.legs.iter().rev().copied().collect(),
            unvouched: Vec::new(),
            kind: PhantomData,
        }
    }
}

impl<H: Endomorphism> Holonomy<H, NotIso> {
    /// One leg of the given kind, not shown Iso by its type (even if `kind`
    /// is `Iso`: a run-time kind is not a proof; use [`Holonomy::iso`]).
    pub fn leg(kind: OpticKind, element: H) -> Self {
        Holonomy {
            element,
            legs: vec![kind],
            unvouched: vec![kind],
            kind: PhantomData,
        }
    }
}

impl<H: Endomorphism, K: LoopKind> Holonomy<H, K> {
    /// `self`'s loop, then `next`'s. The elements compose in order and the
    /// kind is Iso only if both were.
    pub fn then<K2: LoopKind>(self, next: Holonomy<H, K2>) -> Holonomy<H, <K as Then<K2>>::Out>
    where
        K: Then<K2>,
    {
        let mut legs = self.legs;
        legs.extend(next.legs);
        let mut unvouched = self.unvouched;
        unvouched.extend(next.unvouched);
        Holonomy {
            element: self.element.then(&next.element),
            legs,
            unvouched,
            kind: PhantomData,
        }
    }

    /// The element, whole.
    pub fn element(&self) -> &H {
        &self.element
    }

    /// The legs' kinds, in order.
    pub fn legs(&self) -> &[OpticKind] {
        &self.legs
    }

    /// The loop's composed optic kind (prism-032's order); the empty loop
    /// is Iso. A fold and a setter on one loop refuse by name.
    pub fn kind(&self) -> Result<OpticKind, Incomposable> {
        self.legs
            .iter()
            .try_fold(OpticKind::Iso, |acc, &k| acc.compose(k))
    }

    /// Whether the loop undoes, as far as the kind lattice reaches. `True`
    /// on an Iso loop. `Maybe` on any other, its loss the legs whose kind
    /// didn't vouch: such a loop may still be invertible (a section then
    /// its retraction is), so it is never read as "has no inverse".
    pub fn invertibility(
        &self,
    ) -> Imperfect<(), std::convert::Infallible, Located<Vec<OpticKind>>> {
        if K::IS_ISO {
            Imperfect::True(())
        } else {
            Imperfect::Maybe((), Located::new(self.unvouched.clone()))
        }
    }
}

impl<H: NormFromIdentity, K: LoopKind> Holonomy<H, K> {
    /// The declared projection: `‖h − I‖` read under `ruler`. The only way
    /// from the element to a number; the number names its ruler.
    pub fn read(&self, ruler: NamedRuler) -> Reading {
        Reading::one(self.element.norm_from_identity(), ruler)
    }
}
