//! Carrier — the relational substrate flowing through a Beam.
//!
//! A loss says what was lost; a carrier says how pipeline stages are
//! connected. For most pipelines [`ReadConnection`] is sufficient: no
//! relational structure, its norm the readings it carries. Non-abelian
//! carriers are for geometric contexts where order matters and parallel
//! transport is non-trivial.
//!
//! The norm is a [`Loss`] of the carrier's choosing, never a bare number
//! (standing-002, rule 1: it was a `ScalarLoss` before).

use crate::ruler::{NamedRuler, Reading};
use terni::Loss;

/// The relational structure carried by a Beam through a pipeline.
///
/// Laws:
/// - Identity: `C::identity().compose(c) == c` and `c.compose(C::identity()) == c`
/// - Associativity: `(a.compose(b)).compose(c) == a.compose(b.compose(c))`
/// - Norm: `identity().norm()` is zero loss
pub trait Carrier: Clone + Default {
    /// What the norm reads in: a loss, named by the carrier.
    type Norm: Loss;

    /// Compose: `self` followed by `other`. Non-abelian in general.
    fn compose(self, other: Self) -> Self;

    /// The projection to a loss: what this connection consumed.
    fn norm(&self) -> Self::Norm;
}

/// The plain connection: no relational structure, readings under named
/// rulers. `compose` joins the readings and never adds them.
#[derive(Clone, Default, Debug, PartialEq)]
pub struct ReadConnection {
    /// The readings carried by this connection.
    pub loss: Reading,
}

impl ReadConnection {
    /// The zero connection: no reading.
    pub fn zero() -> Self {
        ReadConnection {
            loss: Reading::zero(),
        }
    }

    /// One reading, `value` under `ruler`.
    pub fn new(value: f64, ruler: NamedRuler) -> Self {
        ReadConnection {
            loss: Reading::one(value, ruler),
        }
    }
}

impl Carrier for ReadConnection {
    type Norm = Reading;
    fn compose(self, other: Self) -> Self {
        ReadConnection {
            loss: self.loss.combine(other.loss),
        }
    }
    fn norm(&self) -> Reading {
        self.loss.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: NamedRuler = NamedRuler::undeclared("connection::tests: a fixture's reading");

    #[test]
    fn read_connection_zero() {
        let c = ReadConnection::zero();
        assert!(c.norm().is_zero());
    }

    #[test]
    fn read_connection_new() {
        let c = ReadConnection::new(2.5, R);
        assert_eq!(c.norm(), Reading::one(2.5, R));
    }

    #[test]
    fn read_connection_compose_joins_never_adds() {
        let a = ReadConnection::new(1.0, R);
        let b = ReadConnection::new(2.0, R);
        let c = a.compose(b);
        assert_eq!(c.norm().len(), 2, "it read 3.0 when compose added");
        assert_eq!(c.norm().sum_under(&R), Some(3.0));
    }

    #[test]
    fn read_connection_identity_left() {
        let id = ReadConnection::default();
        let c = ReadConnection::new(1.5, R);
        assert_eq!(id.compose(c.clone()), c);
    }

    #[test]
    fn read_connection_identity_right() {
        let id = ReadConnection::default();
        let c = ReadConnection::new(1.5, R);
        assert_eq!(c.clone().compose(id), c);
    }
}
