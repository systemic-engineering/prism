//! OpticKind — the taxonomy of optic field annotations.
//!
//! Seven kinds, ordered by generality (higher is more specific; composition
//! only moves down):
//!
//! ```text
//!          Iso
//!         /   \
//!      Lens   Prism
//!         \   /
//!     AffineTraversal
//!           |
//!       Traversal
//!         /   \
//!      Fold   Setter
//! ```
//!
//! `compose` is the join in that order. A lens and a prism compose to an
//! affine traversal: it reads at most one focus and can't build the whole
//! from the focus alone, so it has no lawful `review` (prism-032, Mara's O2).
//! Fold and Setter have no join: one only reads, the other only writes, and
//! their composite can do neither, so `compose` refuses it by name.

/// The kind of optic a field is annotated with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticKind {
    /// Round-trip lossless. `T: Into<U> + From<U>`.
    Iso,
    /// Total, bidirectional access. Always present.
    Lens,
    /// Partial access. May be absent (`Option<T>`, `Result<T, E>`).
    Prism,
    /// At most one target, and no `review`: a lens and a prism composed.
    AffineTraversal,
    /// Multiple targets. `Vec<T>`, slices.
    Traversal,
    /// Read-only collapse. Cannot set back.
    Fold,
    /// Write-only. Cannot read.
    Setter,
}

/// Two kinds with no composite: `first` then `then` can neither read nor
/// write (a fold and a setter, either way round).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Incomposable {
    /// The kind applied first.
    pub first: OpticKind,
    /// The kind applied after it.
    pub then: OpticKind,
}

/// Metadata for a single optic-annotated field.
#[derive(Debug, Clone)]
pub struct FieldOptic {
    /// The field name as written in the struct.
    pub name: &'static str,
    /// Which optic kind the field was annotated with.
    pub kind: OpticKind,
}

impl OpticKind {
    /// The `then_*` composition table: `self`, then `other`.
    ///
    /// Composition moves DOWN the order and never up. Iso is the identity.
    /// Fold and Setter each absorb everything above them; together they
    /// refuse.
    pub fn compose(self, other: OpticKind) -> Result<OpticKind, Incomposable> {
        use OpticKind::*;
        match (self, other) {
            // Iso is the identity element
            (Iso, x) | (x, Iso) => Ok(x),

            // total . total = total; partial . partial = partial
            (Lens, Lens) => Ok(Lens),
            (Prism, Prism) => Ok(Prism),

            // A lens with a prism (either way), or anything affine with
            // either: at most one focus, no review.
            (Lens | Prism | AffineTraversal, Lens | Prism | AffineTraversal) => Ok(AffineTraversal),

            // Anything up to Traversal with a Traversal: many foci
            (
                Lens | Prism | AffineTraversal | Traversal,
                Lens | Prism | AffineTraversal | Traversal,
            ) => Ok(Traversal),

            // Read-only then write-only, or the reverse: neither
            (Fold, Setter) | (Setter, Fold) => Err(Incomposable {
                first: self,
                then: other,
            }),

            // Fold absorbs everything else
            (Fold, _) | (_, Fold) => Ok(Fold),

            // Setter absorbs everything else
            (Setter, _) | (_, Setter) => Ok(Setter),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_is_identity() {
        use OpticKind::*;
        for kind in ALL {
            assert_eq!(Iso.compose(kind), Ok(kind));
            assert_eq!(kind.compose(Iso), Ok(kind));
        }
    }

    #[test]
    fn lens_lens_is_lens() {
        assert_eq!(
            OpticKind::Lens.compose(OpticKind::Lens),
            Ok(OpticKind::Lens)
        );
    }

    #[test]
    fn lens_prism_is_affine_traversal() {
        use OpticKind::*;
        assert_eq!(Lens.compose(Prism), Ok(AffineTraversal));
        assert_eq!(Prism.compose(Lens), Ok(AffineTraversal));
    }

    #[test]
    fn prism_traversal_is_traversal() {
        assert_eq!(
            OpticKind::Prism.compose(OpticKind::Traversal),
            Ok(OpticKind::Traversal)
        );
        assert_eq!(
            OpticKind::Traversal.compose(OpticKind::Prism),
            Ok(OpticKind::Traversal)
        );
    }

    #[test]
    fn fold_absorbs_all_but_setter() {
        use OpticKind::*;
        for kind in ALL.into_iter().filter(|&k| k != Setter) {
            assert_eq!(Fold.compose(kind), Ok(Fold));
            assert_eq!(kind.compose(Fold), Ok(Fold));
        }
    }

    #[test]
    fn setter_absorbs_all_but_fold() {
        use OpticKind::*;
        for kind in ALL.into_iter().filter(|&k| k != Fold) {
            assert_eq!(Setter.compose(kind), Ok(Setter));
            assert_eq!(kind.compose(Setter), Ok(Setter));
        }
    }

    #[test]
    fn composition_table_full() {
        use OpticKind::*;
        assert_eq!(Lens.compose(Lens), Ok(Lens));
        assert_eq!(Lens.compose(Prism), Ok(AffineTraversal));
        assert_eq!(Prism.compose(Traversal), Ok(Traversal));
        assert_eq!(Iso.compose(Lens), Ok(Lens));
        assert_eq!(Fold.compose(Lens), Ok(Fold));
    }

    /// Mara's finite model (corpus `spectral-stack-sheaf.md`, section 4 3/4, O2):
    /// a text is a claim and a register; the register is plain or carries
    /// a qualifier. A second route beside the table: it never reads `compose`.
    mod finite_model {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Register {
            Plain,
            Qualified(bool),
        }

        pub const REGISTERS: [Register; 3] = [
            Register::Plain,
            Register::Qualified(false),
            Register::Qualified(true),
        ];

        /// The prism "has a qualifier".
        pub fn qualifier(register: Register) -> Option<bool> {
            match register {
                Register::Qualified(q) => Some(q),
                Register::Plain => None,
            }
        }

        /// Every function `bool -> T` over a finite space, as (image of
        /// false, image of true).
        pub fn candidates<T: Copy>(space: &[T]) -> Vec<(T, T)> {
            space
                .iter()
                .flat_map(|&f| space.iter().map(move |&t| (f, t)))
                .collect()
        }

        /// The prism laws for a candidate `review` against a `preview`:
        /// preview(review a) = Some a, and preview s = Some a implies
        /// review a = s.
        pub fn lawful<T: Copy + PartialEq>(
            space: &[T],
            preview: impl Fn(T) -> Option<bool>,
            review: (T, T),
        ) -> bool {
            let review = |a: bool| if a { review.1 } else { review.0 };
            [false, true].iter().all(|&a| preview(review(a)) == Some(a))
                && space.iter().all(|&s| match preview(s) {
                    Some(a) => review(a) == s,
                    None => true,
                })
        }

        pub fn count_lawful<T: Copy + PartialEq>(
            space: &[T],
            preview: impl Fn(T) -> Option<bool> + Copy,
        ) -> usize {
            candidates(space)
                .into_iter()
                .filter(|&c| lawful(space, preview, c))
                .count()
        }
    }

    /// Only `Iso` and `Prism` promise a `review` (build the whole from the
    /// focus alone).
    fn promises_review(kind: OpticKind) -> bool {
        matches!(kind, OpticKind::Iso | OpticKind::Prism)
    }

    /// Only `Iso` and `Lens` promise a total view (a `get` on every source).
    fn promises_total_view(kind: OpticKind) -> bool {
        matches!(kind, OpticKind::Iso | OpticKind::Lens)
    }

    /// prism-032 (Mara's O2): a lens then a prism reads at most one focus
    /// but can't build. The finite model finds no lawful `review` in either
    /// order, so the table must not answer with a kind that promises one.
    #[test]
    fn lens_then_prism_admits_no_lawful_review() {
        use finite_model::*;

        // The prism alone has exactly one lawful review: the checker isn't
        // vacuous.
        assert_eq!(count_lawful(&REGISTERS, qualifier), 1);

        // Lens (claim, register) -> register, then the prism.
        let texts: Vec<(u8, Register)> = [0u8, 1]
            .iter()
            .flat_map(|&c| REGISTERS.iter().map(move |&r| (c, r)))
            .collect();
        assert_eq!(count_lawful(&texts, |(_, r)| qualifier(r)), 0);

        // Prism Option<(claim, qualifier)> -> (claim, qualifier), then the
        // lens onto the qualifier.
        let marked: Vec<Option<(u8, bool)>> = std::iter::once(None)
            .chain(
                [0u8, 1]
                    .iter()
                    .flat_map(|&c| [false, true].iter().map(move |&q| Some((c, q)))),
            )
            .collect();
        assert_eq!(count_lawful(&marked, |s| s.map(|(_, q)| q)), 0);

        // And neither composite sees every source: a plain text (or no
        // match) previews to nothing, so the answer can't be a total view
        // either (Seam's audit: `Lens` slipped past `promises_review`).
        assert!(texts.iter().any(|&(_, r)| qualifier(r).is_none()));
        assert!(marked.iter().any(|s| s.is_none()));

        for (first, then) in [
            (OpticKind::Lens, OpticKind::Prism),
            (OpticKind::Prism, OpticKind::Lens),
        ] {
            let kind = first.compose(then).expect("a lens and a prism compose");
            assert!(
                !promises_review(kind),
                "{first:?} then {then:?} = {kind:?} promises a review that can't exist"
            );
            assert!(
                !promises_total_view(kind),
                "{first:?} then {then:?} = {kind:?} promises a view on every source"
            );
        }
    }

    /// prism-032, the smaller finding: a fold reads and can't write, a
    /// setter writes and can't read. Their composite can do neither, so the
    /// table must not call it either.
    #[test]
    fn fold_and_setter_do_not_compose() {
        use OpticKind::*;
        for (first, then) in [(Fold, Setter), (Setter, Fold)] {
            assert_eq!(first.compose(then), Err(Incomposable { first, then }));
        }
    }

    #[test]
    fn field_optic_metadata() {
        let field = FieldOptic {
            name: "status",
            kind: OpticKind::Lens,
        };
        assert_eq!(field.name, "status");
        assert_eq!(field.kind, OpticKind::Lens);
    }

    /// The pairs prism-032 names, and the rest of the table's corners.
    #[test]
    fn compose_closes_the_table() {
        use OpticKind::*;
        assert_eq!(Lens.compose(Traversal), Ok(Traversal));
        assert_eq!(Traversal.compose(Lens), Ok(Traversal));
        assert_eq!(Prism.compose(Prism), Ok(Prism));
        assert_eq!(Traversal.compose(Traversal), Ok(Traversal));
        for kind in [Lens, Prism, AffineTraversal] {
            assert_eq!(AffineTraversal.compose(kind), Ok(AffineTraversal));
            assert_eq!(kind.compose(AffineTraversal), Ok(AffineTraversal));
        }
        assert_eq!(AffineTraversal.compose(Traversal), Ok(Traversal));
        assert_eq!(Traversal.compose(AffineTraversal), Ok(Traversal));
        assert_eq!(AffineTraversal.compose(Fold), Ok(Fold));
        assert_eq!(Setter.compose(AffineTraversal), Ok(Setter));
    }

    const ALL: [OpticKind; 7] = {
        use OpticKind::*;
        [Iso, Lens, Prism, AffineTraversal, Traversal, Fold, Setter]
    };

    /// The generality order, written apart from the table: every `specific`
    /// is also a `general`. Seam audits this relation and the table against
    /// each other.
    fn generalizes(general: OpticKind, specific: OpticKind) -> bool {
        use OpticKind::*;
        general == specific
            || specific == Iso
            || matches!(
                (general, specific),
                (AffineTraversal, Lens | Prism)
                    | (Traversal, Lens | Prism | AffineTraversal)
                    | (Fold | Setter, Lens | Prism | AffineTraversal | Traversal)
            )
    }

    /// `generalizes` is a partial order (Seam's audit: the join test pins
    /// the table to the order, so the order itself mustn't be taken on
    /// trust): reflexive, antisymmetric, transitive.
    #[test]
    fn generalizes_is_a_partial_order() {
        for a in ALL {
            assert!(generalizes(a, a), "{a:?} not reflexive");
            for b in ALL {
                if a != b {
                    assert!(
                        !(generalizes(a, b) && generalizes(b, a)),
                        "{a:?} and {b:?} generalize each other"
                    );
                }
                for c in ALL {
                    if generalizes(a, b) && generalizes(b, c) {
                        assert!(
                            generalizes(a, c),
                            "{a:?} > {b:?} > {c:?} but not {a:?} > {c:?}"
                        );
                    }
                }
            }
        }
    }

    /// Composition only moves down, and is the least such kind: the join
    /// in `generalizes`. Where no kind generalizes both, it refuses.
    #[test]
    fn compose_is_the_join_of_the_order() {
        for a in ALL {
            for b in ALL {
                let bounds: Vec<OpticKind> = ALL
                    .into_iter()
                    .filter(|&d| generalizes(d, a) && generalizes(d, b))
                    .collect();
                match a.compose(b) {
                    Ok(c) => {
                        assert!(bounds.contains(&c), "{a:?} then {b:?} = {c:?} moved up");
                        for d in &bounds {
                            assert!(
                                generalizes(*d, c),
                                "{a:?} then {b:?} = {c:?}, but {d:?} is lower and tighter"
                            );
                        }
                    }
                    Err(refused) => {
                        assert_eq!(refused, Incomposable { first: a, then: b });
                        assert!(
                            bounds.is_empty(),
                            "{a:?} then {b:?} refused, but {bounds:?} bound it"
                        );
                    }
                }
            }
        }
    }

    /// (a then b) then c = a then (b then c), refusals included.
    #[test]
    fn compose_is_associative() {
        for a in ALL {
            for b in ALL {
                for c in ALL {
                    let left = a.compose(b).and_then(|ab| ab.compose(c)).ok();
                    let right = b.compose(c).and_then(|bc| a.compose(bc)).ok();
                    assert_eq!(left, right, "({a:?} {b:?}) {c:?}");
                }
            }
        }
    }
}
