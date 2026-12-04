//! T0 (Mara nonlinear-inference.md): audit every public `Loss` against the
//! laws its trait promises.
//!
//! `terni::Loss` docstring: "Loss forms a monoid: `zero()` is the identity
//! element, `combine` is associative, and `total()` is the absorbing element
//! (annihilator)." So, for all a, b, c:
//!   identity:   zero·a = a = a·zero
//!   associative: (a·b)·c = a·(b·c)
//!   absorbing:  total·a = total = a·total

#![cfg(feature = "lapack")]

use std::collections::{BTreeSet, HashSet};
use std::fmt::Debug;

use prismqueer::spectral::settle::{Mode, Tail};
use prismqueer::time::{Monophony, Progression};
use prismqueer::{Dropped, Magnitude, NamedRuler, OpticLoss, Reading, Unmatched};
use terni::{
    ApertureLoss, ConvergenceLoss, Diagnostic, Located, Loss, PropertyVerdict, Readings,
    RoutingLoss, Transparency,
};

fn audit<L: Loss + PartialEq + Debug>(name: &str, xs: &[L]) -> Vec<String> {
    let (z, t) = (L::zero(), L::total());
    let mut v = Vec::new();
    for a in xs {
        if z.clone().combine(a.clone()) != *a {
            v.push(format!("{name}: left identity fails on {a:?}"));
        }
        if a.clone().combine(z.clone()) != *a {
            v.push(format!("{name}: right identity fails on {a:?}"));
        }
        if t.clone().combine(a.clone()) != t {
            v.push(format!(
                "{name}: total does not absorb from the left on {a:?}"
            ));
        }
        if a.clone().combine(t.clone()) != t {
            v.push(format!(
                "{name}: total does not absorb from the right on {a:?}"
            ));
        }
        for b in xs {
            for c in xs {
                let l = a.clone().combine(b.clone()).combine(c.clone());
                let r = a.clone().combine(b.clone().combine(c.clone()));
                if l != r {
                    v.push(format!("{name}: not associative on ({a:?}, {b:?}, {c:?})"));
                }
            }
        }
    }
    v
}

fn all_violations() -> Vec<String> {
    let fail = |m: &str| PropertyVerdict::Fail(Diagnostic::new(m));
    let mode = |e: f64| Mode {
        eigenvalue: e,
        was: 1.0,
        now: 0.5,
    };
    let mut v = Vec::new();
    // terni 0.8: collections are losses only as `Located` (an absorbing
    // `total()`, never the empty collection), and bare numbers only as
    // `Readings` under a ruler. The rulers here are the audit's own labels.
    let loc = Located::new;
    v.extend(audit(
        "Located<Vec<u8>>",
        &[loc(vec![]), loc(vec![1u8]), loc(vec![2, 3])],
    ));
    v.extend(audit(
        "Located<HashSet<u8>>",
        &[
            Located::new(HashSet::new()),
            Located::new(HashSet::from([1u8])),
            Located::new(HashSet::from([1u8, 2])),
        ],
    ));
    v.extend(audit(
        "Located<BTreeSet<u8>>",
        &[
            Located::new(BTreeSet::new()),
            Located::new(BTreeSet::from([1u8])),
            Located::new(BTreeSet::from([1u8, 2])),
        ],
    ));
    v.extend(audit(
        "Located<String>",
        &[
            Located::new(String::new()),
            Located::new("a".into()),
            Located::new("b".into()),
        ],
    ));
    v.extend(audit(
        "Readings<usize, &str>",
        &[
            Readings::one(0usize, "a"),
            Readings::one(1, "a"),
            Readings::one(usize::MAX - 1, "a"),
            Readings::one(usize::MAX, "b"),
        ],
    ));
    v.extend(audit(
        "Readings<u64, &str>",
        &[
            Readings::one(0u64, "a"),
            Readings::one(1, "a"),
            Readings::one(u64::MAX - 1, "a"),
            Readings::one(u64::MAX, "b"),
        ],
    ));
    v.extend(audit(
        "Readings<f64, &str>",
        &[
            Readings::one(0.0f64, "a"),
            Readings::one(0.1, "a"),
            Readings::one(0.2, "a"),
            Readings::one(0.3, "a"),
            Readings::one(1e16, "b"),
        ],
    ));
    v.extend(audit(
        "(Readings<usize, &str>, Located<String>)",
        &[
            (Readings::one(0usize, "a"), Located::new(String::new())),
            (Readings::one(1, "a"), Located::new("a".into())),
        ],
    ));
    v.extend(audit(
        "ConvergenceLoss",
        &[
            ConvergenceLoss::new(0, "a"),
            ConvergenceLoss::new(3, "a"),
            ConvergenceLoss::new(7, "b"),
        ],
    ));
    v.extend(audit(
        "ApertureLoss",
        &[
            ApertureLoss::new(vec![], 4),
            ApertureLoss::new(vec![1], 4),
            ApertureLoss::new(vec![1, 2], 4),
        ],
    ));
    v.extend(audit(
        "RoutingLoss",
        &[
            RoutingLoss::new(0.0, 1.0, "a"),
            RoutingLoss::new(0.5, 0.4, "a"),
            RoutingLoss::new(1.2, 0.1, "b"),
        ],
    ));
    v.extend(audit(
        "Transparency<u8>",
        &[
            Transparency::Clear,
            Transparency::single(1u8, fail("one")),
            Transparency::single(2u8, fail("two")),
        ],
    ));
    // prism's own carriers (standing-002, P4): located, or read under a
    // named ruler; none adds.
    const R: NamedRuler = NamedRuler::unsigned("loss_laws.r", "the audit's label");
    const S: NamedRuler = NamedRuler::unsigned("loss_laws.s", "another label");
    v.extend(audit(
        "Reading",
        &[
            Reading::one(0.0, R),
            Reading::one(0.1, R),
            Reading::one(0.2, R),
            Reading::one(1e16, S),
        ],
    ));
    v.extend(audit(
        "Magnitude",
        &[
            Magnitude::one(0.1, R),
            Magnitude::one(0.2, R),
            Magnitude::one(0.3, S),
        ],
    ));
    v.extend(audit(
        "Dropped<usize>",
        &[
            Dropped::new([]),
            Dropped::new([1usize]),
            Dropped::new([1usize, 2]),
        ],
    ));
    let at = |n: u8| Unmatched {
        prism: prismqueer::Oid::hash(&prismqueer::Scope::public(), &[n]),
    };
    v.extend(audit(
        "OpticLoss",
        &[
            OpticLoss::new(vec![]),
            OpticLoss::new(vec![at(1)]),
            OpticLoss::new(vec![at(1), at(2)]),
        ],
    ));
    // The free monoid (a Vec) with one adjoined absorbing element. The
    // collection carriers above fail absorption; this one must not.
    type Line = Progression<u8, Monophony>;
    v.extend(audit(
        "Progression<u8, Monophony>",
        &[
            Line::zero(),
            Line::from_word([1u8]),
            Line::from_word([2u8, 1]),
            Line::total(),
        ],
    ));
    v.extend(audit(
        "Tail",
        &[
            Tail::zero(),
            Tail {
                moving: vec![mode(1.0)],
                ..Tail::zero()
            },
            Tail {
                faded: vec![mode(3.0)],
                ..Tail::zero()
            },
        ],
    ));
    v
}

/// `"Impl: law"`, with the witnessing sample stripped.
fn kinds(violations: &[String]) -> BTreeSet<String> {
    violations
        .iter()
        .map(|v| v.split(" on ").next().unwrap_or(v).to_string())
        .collect()
}

/// Tripwire. The laws hold everywhere: the last measured violation,
/// `ScalarLoss` not associative at floating-point round-off (Mara
/// Q-Mara-NT7), is retired with the type (standing-002, P4).
///
/// Closed by terni 0.8 (standing-002): the collections' absorption (they are
/// losses only as `Located`, whose `total()` is a flag, not the empty
/// collection), `ApertureLoss`'s absorption, and `f64`'s associativity (a
/// bare number is no loss; `Readings` combine is a union and never adds).
///
/// This test fails if any violation disappears or a new one appears.
#[test]
fn loss_laws_hold_except_known_violations() {
    let v = all_violations();
    for line in &v {
        eprintln!("{line}");
    }
    // ScalarLoss is retired (standing-002, P4): no known violation is left.
    let expected: BTreeSet<String> = BTreeSet::new();
    assert_eq!(kinds(&v), expected);
}
