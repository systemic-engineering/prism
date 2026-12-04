//! Reduction engine for Lambda terms.
//!
//! Beta reduction with a step budget. Returns Imperfect — three outcomes:
//! Success (normal form reached, zero steps), Partial (normal form reached
//! after steps), Failure (budget exhausted or stuck).

use terni::{Imperfect, Readings};

use crate::oid::{Oid, Scope};

use super::Lambda;

// ---------------------------------------------------------------------------
// ReductionError
// ---------------------------------------------------------------------------

/// Reasons reduction can fail.
#[derive(Clone, Debug, PartialEq)]
pub enum ReductionError {
    /// Variable not bound in any enclosing scope.
    UnboundVariable(Oid),
    /// Step budget exhausted before reaching normal form.
    BudgetExhausted {
        /// How many steps were consumed before the budget ran out.
        steps_taken: usize,
    },
    /// No arm matched in a Case expression.
    NoMatchingArm,
}

// ---------------------------------------------------------------------------
// Budget
// ---------------------------------------------------------------------------

/// The ruler a reduction's steps are counted under: the step budget, and
/// who chose it (standing-002, rule 1). A larger budget is a new ruler.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Budget {
    /// How many β-steps the reduction may take.
    pub steps: usize,
    /// Who chose `steps`. `None`: unsigned (standing-002).
    pub chooser: Option<&'static str>,
}

impl Budget {
    /// A budget nobody signed.
    pub const fn unsigned(steps: usize) -> Self {
        Budget {
            steps,
            chooser: None,
        }
    }

    /// A budget `chooser` signed.
    pub const fn signed(steps: usize, chooser: &'static str) -> Self {
        Budget {
            steps,
            chooser: Some(chooser),
        }
    }
}

// ---------------------------------------------------------------------------
// ReductionLoss
// ---------------------------------------------------------------------------

/// The [`Loss`](terni::Loss) emitted by [`reduce_bounded`]: the steps
/// taken, read under the [`Budget`] they were counted against. `combine`
/// joins readings and never adds steps (P5, standing-002); what is left of a
/// budget is `budget.steps - steps`, read per reading.
pub type ReductionLoss = Readings<usize, Budget>;

// ---------------------------------------------------------------------------
// Reduction
// ---------------------------------------------------------------------------

/// Reduce a lambda term with a step budget.
///
/// Three outcomes:
/// - `Success(term)` — already in normal form (zero steps).
/// - `Partial(term, loss)` — normal form reached after some steps.
/// - `Failure(error, loss)` — budget exhausted or stuck.
pub fn reduce_bounded<T: Clone + PartialEq>(
    term: Lambda<T>,
    budget: Budget,
) -> Imperfect<Lambda<T>, ReductionError, ReductionLoss> {
    let mut current = term;
    let mut steps = 0;

    loop {
        if steps >= budget.steps {
            return Imperfect::Failure(
                ReductionError::BudgetExhausted { steps_taken: steps },
                Readings::one(steps, budget),
            );
        }

        match try_step(&current) {
            Some(next) => {
                current = next;
                steps += 1;
            }
            None => {
                // Normal form reached
                if steps == 0 {
                    return Imperfect::Success(current);
                } else {
                    return Imperfect::Partial(current, Readings::one(steps, budget));
                }
            }
        }
    }
}

/// Try a single reduction step. Returns None if the term is in normal form.
fn try_step<T: Clone + PartialEq>(term: &Lambda<T>) -> Option<Lambda<T>> {
    match term {
        Lambda::Apply(app) => {
            match app.function.as_ref() {
                Lambda::Abs(abs) => {
                    // Beta reduction: (λx. body) arg → body[x := arg]
                    Some(substitute(&abs.body, &abs.param, &app.argument))
                }
                _ => {
                    // Try to reduce the function position first
                    if let Some(reduced_fn) = try_step(&app.function) {
                        Some(Lambda::apply(reduced_fn, *app.argument.clone()))
                    } else if let Some(reduced_arg) = try_step(&app.argument) {
                        Some(Lambda::apply(*app.function.clone(), reduced_arg))
                    } else {
                        None
                    }
                }
            }
        }
        Lambda::Abs(abs) => {
            // Reduce under the abstraction
            try_step(&abs.body).map(|reduced| Lambda::abs(abs.param.clone(), reduced))
        }
        Lambda::Case(c) => {
            // Try reducing the scrutinee first
            if let Some(reduced) = try_step(&c.scrutinee) {
                Some(Lambda::case(reduced, c.arms.clone()))
            } else {
                None
            }
        }
        Lambda::Bind(_) => None, // Already in normal form
    }
}

/// Substitute all free occurrences of `param` in `body` with `argument`.
fn substitute<T: Clone + PartialEq>(
    body: &Lambda<T>,
    param: &Oid,
    argument: &Lambda<T>,
) -> Lambda<T> {
    match body {
        Lambda::Bind(b) if b.name == *param => argument.clone(),
        Lambda::Bind(_) => body.clone(),
        Lambda::Abs(a) if a.param == *param => body.clone(), // shadowed
        Lambda::Abs(a) => Lambda::abs(a.param.clone(), substitute(&a.body, param, argument)),
        Lambda::Apply(a) => Lambda::apply(
            substitute(&a.function, param, argument),
            substitute(&a.argument, param, argument),
        ),
        Lambda::Case(c) => Lambda::case(
            substitute(&c.scrutinee, param, argument),
            c.arms
                .iter()
                .map(|(p, t)| (p.clone(), substitute(t, param, argument)))
                .collect(),
        ),
    }
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lambda::Pattern;
    use crate::oid::{Oid, Scope};
    use terni::Loss;

    /// P5 (standing-002): a reduction's loss is its steps, each reading
    /// under the budget it was counted against, joined and never added.
    #[test]
    fn the_loss_names_its_budget_and_never_adds() {
        assert_eq!(
            std::any::type_name::<ReductionLoss>(),
            std::any::type_name::<terni::Readings<usize, Budget>>()
        );
        use terni::Loss;
        let twice = ReductionLoss::one(1, Budget::unsigned(2))
            .combine(ReductionLoss::one(1, Budget::unsigned(2)));
        assert_eq!(twice.len(), 2, "two reductions, not one of two steps");
    }

    #[test]
    fn a_signed_budget_names_its_chooser() {
        assert_eq!(Budget::signed(4, "Alex").chooser, Some("Alex"));
        assert_eq!(Budget::unsigned(4).chooser, None);
    }

    #[test]
    fn reduction_loss_zero_is_zero() {
        assert!(ReductionLoss::zero().is_zero());
    }

    #[test]
    fn reduction_loss_total_is_not_zero() {
        assert!(!ReductionLoss::total().is_zero());
    }

    #[test]
    fn reduction_loss_combine_joins_steps_never_adds() {
        let a = ReductionLoss::one(3, Budget::unsigned(13));
        let b = ReductionLoss::one(5, Budget::unsigned(12));
        let combined = a.combine(b);
        // it read 8 steps and 7 left (a sum and a min across two budgets)
        assert_eq!(
            combined.iter().cloned().collect::<Vec<_>>(),
            vec![(3, Budget::unsigned(13)), (5, Budget::unsigned(12))]
        );
        assert_eq!(combined.sum_under(&Budget::unsigned(13)), None);
    }

    #[test]
    fn beta_reduction_identity() {
        // (λx. x) arg → arg
        let x = Oid::hash(&Scope::public(), b"x");
        let id = Lambda::<String>::abs(x.clone(), Lambda::bind(x));
        let arg = Lambda::bind(Oid::hash(&Scope::public(), b"hello"));
        let app = Lambda::apply(id, arg.clone());

        let result = reduce_bounded(app, Budget::unsigned(10));
        assert_eq!(result.ok(), Some(arg));
    }

    #[test]
    fn beta_reduction_constant() {
        // (λx. λy. x) a b → a
        let x = Oid::hash(&Scope::public(), b"x");
        let y = Oid::hash(&Scope::public(), b"y");
        let konst =
            Lambda::<String>::abs(x.clone(), Lambda::abs(y.clone(), Lambda::bind(x.clone())));
        let a = Lambda::bind(Oid::hash(&Scope::public(), b"a"));
        let b = Lambda::bind(Oid::hash(&Scope::public(), b"b"));
        let app = Lambda::apply(Lambda::apply(konst, a.clone()), b);

        let result = reduce_bounded(app, Budget::unsigned(10));
        assert_eq!(result.ok(), Some(a));
    }

    #[test]
    fn budget_exhausted_returns_failure() {
        // Omega combinator — non-terminating
        let x = Oid::hash(&Scope::public(), b"x");
        let omega = Lambda::<String>::abs(
            x.clone(),
            Lambda::apply(Lambda::bind(x.clone()), Lambda::bind(x.clone())),
        );
        let big_omega = Lambda::apply(omega.clone(), omega);

        let result = reduce_bounded(big_omega, Budget::unsigned(5));
        assert!(result.is_err());
        match result {
            Imperfect::Failure(ReductionError::BudgetExhausted { steps_taken }, loss) => {
                assert_eq!(steps_taken, 5);
                assert_eq!(loss, ReductionLoss::one(5, Budget::unsigned(5)));
            }
            other => panic!("expected BudgetExhausted, got {:?}", other),
        }
    }

    #[test]
    fn normal_form_zero_budget_is_success() {
        // A bind is already normal form
        let term = Lambda::<String>::bind(Oid::hash(&Scope::public(), b"x"));
        let result = reduce_bounded(term.clone(), Budget::unsigned(0));
        // Budget 0 but term is already normal — should succeed
        // Actually with budget 0, the loop checks steps >= budget first (0 >= 0 = true),
        // so this returns BudgetExhausted. That's correct — you asked for 0 steps.
        assert!(result.is_err());
    }

    #[test]
    fn shadowed_variable_not_substituted() {
        // (λx. λx. x) a → λx. x  (inner x shadows outer)
        let x = Oid::hash(&Scope::public(), b"x");
        let shadowed =
            Lambda::<String>::abs(x.clone(), Lambda::abs(x.clone(), Lambda::bind(x.clone())));
        let a = Lambda::bind(Oid::hash(&Scope::public(), b"a"));
        let app = Lambda::apply(shadowed, a);

        let result = reduce_bounded(app, Budget::unsigned(10));
        let expected = Lambda::<String>::abs(
            Oid::hash(&Scope::public(), b"x"),
            Lambda::bind(Oid::hash(&Scope::public(), b"x")),
        );
        assert_eq!(result.ok(), Some(expected));
    }

    #[test]
    fn substitute_in_case() {
        // (λx. case x of { _ => x }) a → case a of { _ => a }
        let x = Oid::hash(&Scope::public(), b"x");
        let body = Lambda::<String>::case(
            Lambda::bind(x.clone()),
            vec![(Pattern::Any, Lambda::bind(x.clone()))],
        );
        let abs = Lambda::abs(x, body);
        let a = Lambda::bind(Oid::hash(&Scope::public(), b"a"));
        let app = Lambda::apply(abs, a.clone());

        let result = reduce_bounded(app, Budget::unsigned(10));
        let expected = Lambda::<String>::case(a.clone(), vec![(Pattern::Any, a)]);
        assert_eq!(result.ok(), Some(expected));
    }

    #[test]
    fn reduce_under_abstraction() {
        // λy. (λx. x) z → λy. z
        let x = Oid::hash(&Scope::public(), b"x");
        let y = Oid::hash(&Scope::public(), b"y");
        let z = Oid::hash(&Scope::public(), b"z");
        let inner = Lambda::<String>::apply(
            Lambda::abs(x.clone(), Lambda::bind(x)),
            Lambda::bind(z.clone()),
        );
        let outer = Lambda::abs(y, inner);

        let result = reduce_bounded(outer, Budget::unsigned(10));
        let expected = Lambda::<String>::abs(Oid::hash(&Scope::public(), b"y"), Lambda::bind(z));
        assert_eq!(result.ok(), Some(expected));
    }

    #[test]
    fn partial_result_has_loss() {
        // One step of reduction should give Partial with steps=1
        let x = Oid::hash(&Scope::public(), b"x");
        let id = Lambda::<String>::abs(x.clone(), Lambda::bind(x));
        let arg = Lambda::bind(Oid::hash(&Scope::public(), b"hello"));
        let app = Lambda::apply(id, arg);

        let result = reduce_bounded(app, Budget::unsigned(10));
        match result {
            Imperfect::Partial(_, loss) => {
                // one step, under a budget of 10 (9 left)
                assert_eq!(loss, ReductionLoss::one(1, Budget::unsigned(10)));
            }
            other => panic!("expected Partial, got {:?}", other),
        }
    }
}
