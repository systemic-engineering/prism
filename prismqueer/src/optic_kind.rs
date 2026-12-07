//! OpticKind — the taxonomy of optic field annotations.
//!
//! Six kinds form a lattice under composition (`then_*`):
//!
//! ```text
//!     Iso
//!    /   \
//!  Lens  Prism
//!    \   /
//!   Traversal
//!      |
//!    Fold  Setter
//! ```
//!
//! The `compose` method implements the cross-tier composition table.

/// The kind of optic a field is annotated with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpticKind {
    /// Round-trip lossless. `T: Into<U> + From<U>`.
    Iso,
    /// Total, bidirectional access. Always present.
    Lens,
    /// Partial access. May be absent (`Option<T>`, `Result<T, E>`).
    Prism,
    /// Multiple targets. `Vec<T>`, slices.
    Traversal,
    /// Read-only collapse. Cannot set back.
    Fold,
    /// Write-only. Cannot read.
    Setter,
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
    /// The `then_*` composition table. Returns the result of composing
    /// `self` with `other` in sequence.
    ///
    /// The rule: composition moves DOWN the lattice. Iso is identity.
    /// Fold and Setter absorb everything.
    pub fn compose(self, other: OpticKind) -> OpticKind {
        use OpticKind::*;
        match (self, other) {
            // Iso is the identity element
            (Iso, x) | (x, Iso) => x,

            // Lens . Lens = Lens (total . total = total)
            (Lens, Lens) => Lens,

            // Lens . Prism or Prism . Lens = Prism (partial wins)
            (Lens, Prism) | (Prism, Lens) => Prism,

            // Lens . Traversal or Traversal . Lens = Traversal
            (Lens, Traversal) | (Traversal, Lens) => Traversal,

            // Prism . Prism = Prism
            (Prism, Prism) => Prism,

            // Prism . Traversal or Traversal . Prism = Traversal
            (Prism, Traversal) | (Traversal, Prism) => Traversal,

            // Traversal . Traversal = Traversal
            (Traversal, Traversal) => Traversal,

            // Fold absorbs everything
            (Fold, _) | (_, Fold) => Fold,

            // Setter absorbs everything
            (Setter, _) | (_, Setter) => Setter,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_is_identity() {
        use OpticKind::*;
        for kind in [Iso, Lens, Prism, Traversal, Fold, Setter] {
            assert_eq!(Iso.compose(kind), kind);
            assert_eq!(kind.compose(Iso), kind);
        }
    }

    #[test]
    fn lens_lens_is_lens() {
        assert_eq!(OpticKind::Lens.compose(OpticKind::Lens), OpticKind::Lens);
    }

    #[test]
    fn lens_prism_is_prism() {
        assert_eq!(OpticKind::Lens.compose(OpticKind::Prism), OpticKind::Prism);
        assert_eq!(OpticKind::Prism.compose(OpticKind::Lens), OpticKind::Prism);
    }

    #[test]
    fn prism_traversal_is_traversal() {
        assert_eq!(
            OpticKind::Prism.compose(OpticKind::Traversal),
            OpticKind::Traversal
        );
        assert_eq!(
            OpticKind::Traversal.compose(OpticKind::Prism),
            OpticKind::Traversal
        );
    }

    #[test]
    fn fold_absorbs_all() {
        use OpticKind::*;
        for kind in [Iso, Lens, Prism, Traversal, Fold, Setter] {
            assert_eq!(Fold.compose(kind), Fold);
            assert_eq!(kind.compose(Fold), Fold);
        }
    }

    #[test]
    fn setter_absorbs_all() {
        use OpticKind::*;
        for kind in [Iso, Lens, Prism, Traversal, Setter] {
            assert_eq!(Setter.compose(kind), Setter);
            assert_eq!(kind.compose(Setter), Setter);
        }
    }

    #[test]
    fn composition_table_full() {
        use OpticKind::*;
        assert_eq!(Lens.compose(Lens), Lens);
        assert_eq!(Lens.compose(Prism), Prism);
        assert_eq!(Prism.compose(Traversal), Traversal);
        assert_eq!(Iso.compose(Lens), Lens);
        assert_eq!(Fold.compose(Lens), Fold);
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
            [false, true]
                .iter()
                .all(|&a| preview(review(a)) == Some(a))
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

        for (first, then) in [
            (OpticKind::Lens, OpticKind::Prism),
            (OpticKind::Prism, OpticKind::Lens),
        ] {
            let kind = first.compose(then);
            assert!(
                !promises_review(kind),
                "{first:?} then {then:?} = {kind:?} promises a review that can't exist"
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
            let kind = first.compose(then);
            assert!(
                !matches!(kind, Fold | Setter),
                "{first:?} then {then:?} = {kind:?}: it can neither read nor write"
            );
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

    /// The remaining pairs of the composition table: a lens and a traversal
    /// either way is a traversal; a prism with a prism, a traversal with a
    /// traversal, stays itself.
    #[test]
    fn compose_closes_the_table() {
        use OpticKind::*;
        assert_eq!(Lens.compose(Traversal), Traversal);
        assert_eq!(Traversal.compose(Lens), Traversal);
        assert_eq!(Prism.compose(Prism), Prism);
        assert_eq!(Traversal.compose(Traversal), Traversal);
    }
}
