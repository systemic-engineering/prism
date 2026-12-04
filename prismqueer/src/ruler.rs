//! Named rulers: what a number was taken in, and who chose it.
//!
//! Standing order 002, rule 1: no number without its ruler. A ruler here is
//! a constant with a name, the method or unit its values were read in, and
//! who chose it. Where nobody declared a method, the ruler says so
//! ([`NamedRuler::undeclared`]); where nobody signed it, it says that
//! ([`NamedRuler::unsigned`]). Neither is ever filled in with a meaning that
//! isn't there: an undeclared ruler is better than a made-up one.
//!
//! A value under a ruler is a [`Reading`]: terni's `Readings`, whose
//! `combine` is the union of readings and never adds.

use terni::Readings;

/// A declared ruler: its name, the method or unit its values were read in,
/// and who chose it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct NamedRuler {
    /// The ruler's name: where it lives and what it reads.
    pub name: &'static str,
    /// How a value was read: the method, unit or comparison. `None`:
    /// undeclared; nobody said what the number is.
    pub method: Option<&'static str>,
    /// Who chose the method. `None`: unsigned (standing-002).
    pub chooser: Option<&'static str>,
}

impl NamedRuler {
    /// A ruler whose method is declared and that nobody signed.
    pub const fn unsigned(name: &'static str, method: &'static str) -> Self {
        NamedRuler {
            name,
            method: Some(method),
            chooser: None,
        }
    }

    /// A ruler nobody declared: a number is read under it, and what the
    /// number is was never said. Listed, so it can be declared or struck.
    pub const fn undeclared(name: &'static str) -> Self {
        NamedRuler {
            name,
            method: None,
            chooser: None,
        }
    }

    /// Whether the method is declared.
    pub const fn is_declared(&self) -> bool {
        self.method.is_some()
    }

    /// Whether someone signed it.
    pub const fn is_signed(&self) -> bool {
        self.chooser.is_some()
    }
}

/// Values under named rulers: a loss that is numbers, each with its ruler.
/// `combine` is the union of readings; a sum under one ruler is asked for by
/// name (`sum_under`), and it is `None` across rulers.
pub type Reading = Readings<f64, NamedRuler>;

#[cfg(test)]
mod tests {
    use super::*;
    use terni::Loss;

    const A: NamedRuler = NamedRuler::unsigned("test.a", "a count of fixtures");
    const U: NamedRuler = NamedRuler::undeclared("test.u");

    #[test]
    fn an_unsigned_ruler_is_declared_and_unsigned() {
        assert!(A.is_declared() && !A.is_signed());
        let signed = NamedRuler {
            chooser: Some("Alex"),
            ..A
        };
        assert!(signed.is_signed());
    }

    /// The constructors at run time, not only in a const: the same ruler.
    #[test]
    fn the_constructors_build_the_same_ruler_at_run_time() {
        let name = std::hint::black_box("test.a");
        assert_eq!(NamedRuler::unsigned(name, "a count of fixtures"), A);
        assert_eq!(NamedRuler::undeclared(std::hint::black_box("test.u")), U);
    }

    #[test]
    fn an_undeclared_ruler_says_so() {
        assert!(!U.is_declared() && !U.is_signed());
        assert_eq!(U.method, None);
    }

    #[test]
    fn readings_under_named_rulers_join_and_never_add() {
        let r = Reading::one(2.0, A).combine(Reading::one(3.0, A));
        assert_eq!(r.len(), 2);
        assert_eq!(r.sum_under(&A), Some(5.0));
        assert_eq!(r.combine(Reading::one(1.0, U)).sum_under(&A), None);
    }
}
