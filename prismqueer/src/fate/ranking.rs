//! Fate orders the holes: `order(candidates) -> Result<Ranking, Refused>`
//! (prism-030; mirror-031 item 7; standing-002 rules 1 and 3).
//!
//! The candidates are open half-edges: signals with no traced response yet,
//! each `maybe` at its horizon, all inside one question's cone. Fate ranks
//! which hole to look at next, **never whether a hole is "really" empty**. The
//! result is a permutation of exactly the input: every candidate is ranked,
//! nothing is dropped, nothing is added, nothing is filtered. A wrong order
//! costs time, never a verdict.
//!
//! # The floor Fate holds when it ranks holes (prism-030)
//!
//! - **Rank structure, never people.** A [`Candidate`] is `{ signal, cone,
//!   head }`: the open half-edge's address, the question's cone, and the
//!   head Fate scores. There is no field that can hold a person. prism can't
//!   stop an [`Oid`] from *being* someone's id, so the floor is stated here:
//!   a person never enters a uuid (Mara, 11-22), and `signal` is the
//!   signal's address, never the addressee's. A per-person silence count has
//!   no valid ruler (missing not at random, mirror LOG rev 174).
//! - **The ranking is the sender's view of their own open signals.** It
//!   never pings, nudges or escalates to the addressee: a priority on
//!   someone's silence is pressure (LICENSE v1.1 §3.2.1), and §3.3.1 puts a
//!   human decision point between an observation and any action. So
//!   [`Ranking`] is data: no method on it returns an `Imperfect`, a verdict,
//!   a message or an effect.
//! - **Closing a hole is a signature, never a rank:** the addressee responds
//!   (a decline is a response), or the sender withdraws the signal. Horizon
//!   expiry leaves it `maybe`, never `false`. Both are mirror's; a
//!   [`Ranking`] carries no horizon verdict.
//! - **One cone per ranking.** Prefixes compare only inside one cone (mirror
//!   rev 68): candidates from two cones are [`Refused::MixedCones`], never
//!   ranked together.
//! - **One signal, one place.** A signal twice in one cone is
//!   [`Refused::DuplicateSignal`]: ranking both counts it twice, dropping
//!   one is a silent drop (prism-030 item 4). When an input holds both
//!   faults, the one at the smaller index refuses.
//!
//! # The ruler
//!
//! Every ranking carries [`ORDER_RULER`] beside it (standing-002 rule 1):
//! the model it scores with ([`casimir`](super::feature::casimir), C₂ over
//! the six active dimensions with
//! [`CASIMIR_EIGENVALUES`](super::feature::CASIMIR_EIGENVALUES)), the feature
//! map (the head *is* Fate's 16-dimensional [`Features`]; the caller maps
//! its spectral head into it), the direction (larger C₂ first), and the
//! tie-break (least `signal`, then input position). The per-candidate scores
//! sit beside the permutation as readings under that ruler, never as the
//! result. Floats may reorder non-tied candidates across platforms; that
//! costs time, never a verdict, and prism's tests don't pin an exact float
//! order across platforms (prism-030, "One honest caveat").
//!
//! # By type
//!
//! `order` reads its candidates through a shared slice, so it can't change
//! any candidate's status:
//!
//! ```
//! use prismqueer::fate::{order, Candidate, Ranking, Refused};
//! let _: fn(&[Candidate]) -> Result<Ranking, Refused> = order;
//! ```
//!
//! and it is no function of a mutable slice:
//!
//! ```compile_fail,E0308
//! use prismqueer::fate::{order, Candidate, Ranking, Refused};
//! let _: fn(&mut [Candidate]) -> Result<Ranking, Refused> = order;
//! ```
//!
//! nor can anything that holds the candidates by that reference write them:
//!
//! ```compile_fail,E0594
//! use prismqueer::fate::Candidate;
//! fn poke(c: &[Candidate]) {
//!     c[0].signal = prismqueer::Oid::new("moved");
//! }
//! ```
//!
//! A candidate is exactly its three fields (a struct literal names every
//! field, so this one is the whole of it):
//!
//! ```
//! use prismqueer::{fate::Candidate, Oid};
//! let _ = Candidate {
//!     signal: Oid::new("signal"),
//!     cone: Oid::new("cone"),
//!     head: [0.0; 16],
//! };
//! ```
//!
//! and there's no room for anyone in it:
//!
//! ```compile_fail,E0560
//! use prismqueer::{fate::Candidate, Oid};
//! let _ = Candidate {
//!     signal: Oid::new("signal"),
//!     cone: Oid::new("cone"),
//!     head: [0.0; 16],
//!     addressee: Oid::new("someone"),
//! };
//! ```
//!
//! A [`Ranking`] is built by [`order`] and nothing else:
//!
//! ```compile_fail,E0451
//! use prismqueer::fate::{Ranking, ORDER_RULER};
//! let _ = Ranking {
//!     permutation: vec![0],
//!     scores: vec![0.0],
//!     cone: None,
//!     ruler: ORDER_RULER,
//! };
//! ```

use super::{feature, Features};
use crate::Oid;
use std::collections::BTreeMap;

/// Which end of the score a ranking starts from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// The larger score first.
    Descending,
    /// The smaller score first.
    Ascending,
}

/// How candidates with equal scores are ordered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TieBreak {
    /// The least `signal` (by [`Oid`]'s order) first, then input position.
    /// [`order`] refuses a repeated signal, so only distinct signals reach
    /// it.
    LeastSignal,
}

/// The ruler a [`Ranking`] was taken under (standing-002 rule 1): what
/// scored, through which feature map, in which direction, with which
/// tie-break, and who chose it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrderRuler {
    /// The ruler's name.
    pub name: &'static str,
    /// The model's address: the function that scores a head.
    pub model: &'static str,
    /// The model's weights: λᵢ of C₂ = Σ(λᵢ·xᵢ)² over the active dimensions.
    pub weights: [f64; feature::ACTIVE_COUNT],
    /// How a candidate's head reaches the model.
    pub feature_map: &'static str,
    /// Which end of the score comes first.
    pub direction: Direction,
    /// How equal scores are ordered.
    pub tie_break: TieBreak,
    /// Who chose it. `None`: not recorded.
    pub chooser: Option<&'static str>,
    /// The ruler's standing.
    pub note: &'static str,
}

/// The ruler [`order`] ranks under: C₂ over the active dimensions, larger
/// first, ties to the least signal. Unsigned.
pub const ORDER_RULER: OrderRuler = OrderRuler {
    name: "fate.order.casimir-active",
    model: "prismqueer::fate::feature::casimir",
    weights: feature::CASIMIR_EIGENVALUES,
    feature_map: "identity: the head is Fate's 16-dimensional Features; \
                  casimir reads the 6 active dimensions, the 10 dark ones are read by nobody",
    direction: Direction::Descending,
    tie_break: TieBreak::LeastSignal,
    chooser: None,
    note: "unsigned (standing-002), chooser: not recorded; the simplest deterministic \
           ranking from Fate's own features, pending a model that scores holes (prism-030)",
};

/// An open half-edge offered to Fate: its signal's address, the question's
/// cone, and the head Fate scores. Nothing else; no field can hold a person.
///
/// `signal` is the signal's address, never the addressee's: a person never
/// enters a uuid (Mara, 11-22). `head` is the spectral head as Fate's
/// feature vector; the map from a spectral uuid into it is the caller's.
#[derive(Clone, Debug, PartialEq)]
pub struct Candidate {
    /// The open half-edge's address.
    pub signal: Oid,
    /// The question's cone. One ranking, one cone.
    pub cone: Oid,
    /// The head Fate scores, in Fate's feature space.
    pub head: Features,
}

/// Why [`order`] refused to rank. A refusal ranks nothing; it is never a
/// verdict on any candidate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refused {
    /// Candidates from more than one cone: prefixes compare only inside one
    /// (mirror rev 68). `first` is candidate 0's cone; `other` is the cone
    /// of candidate `at`, the first one outside it.
    MixedCones { first: Oid, other: Oid, at: usize },
    /// One signal twice in one cone (prism-030 item 4): ranking both counts
    /// it twice, and dropping one is a silent drop, so neither happens.
    /// `at` is the earliest repeat, the first index whose signal already
    /// appeared; `first` is where that signal appeared before it.
    DuplicateSignal {
        signal: Oid,
        first: usize,
        at: usize,
    },
}

/// A permutation of [`order`]'s input, with the ruler it was taken under.
/// Data: the order, its ruler, and the scores as readings beside it. Built
/// only by [`order`].
#[derive(Clone, Debug, PartialEq)]
pub struct Ranking {
    permutation: Vec<usize>,
    scores: Vec<f64>,
    cone: Option<Oid>,
    ruler: OrderRuler,
}

impl Ranking {
    /// The input's indices, first to look at first. Every index in
    /// `0..len` exactly once.
    pub fn permutation(&self) -> &[usize] {
        &self.permutation
    }

    /// The per-candidate scores, in *input* order: readings under
    /// [`Self::ruler`], never the result.
    pub fn scores(&self) -> &[f64] {
        &self.scores
    }

    /// The cone every ranked candidate shares; `None` for an empty input.
    pub fn cone(&self) -> Option<&Oid> {
        self.cone.as_ref()
    }

    /// The ruler the ranking was taken under.
    pub fn ruler(&self) -> &OrderRuler {
        &self.ruler
    }

    /// How many candidates were ranked: all of them.
    pub fn len(&self) -> usize {
        self.permutation.len()
    }

    /// True for the ranking of an empty input.
    pub fn is_empty(&self) -> bool {
        self.permutation.is_empty()
    }
}

/// Rank `candidates` under [`ORDER_RULER`]: a permutation of exactly the
/// input, or a refusal. An empty input is an empty ranking.
///
/// The input is read once, in order, and the first fault refuses:
/// [`Refused::MixedCones`] at the first candidate outside candidate 0's
/// cone, or [`Refused::DuplicateSignal`] at the first candidate whose signal
/// already appeared, whichever index is smaller. At one index the cone is
/// checked first: a signal repeats only inside one cone.
pub fn order(candidates: &[Candidate]) -> Result<Ranking, Refused> {
    let ruler = ORDER_RULER;
    let Some(first) = candidates.first() else {
        return Ok(Ranking {
            permutation: Vec::new(),
            scores: Vec::new(),
            cone: None,
            ruler,
        });
    };
    // One pass in input order, so the refusal is the earliest fault; at
    // one index the cone is checked before the signal.
    let mut seen: BTreeMap<&Oid, usize> = BTreeMap::new();
    for (at, c) in candidates.iter().enumerate() {
        if c.cone != first.cone {
            return Err(Refused::MixedCones {
                first: first.cone.clone(),
                other: c.cone.clone(),
                at,
            });
        }
        if let Some(&earlier) = seen.get(&c.signal) {
            return Err(Refused::DuplicateSignal {
                signal: c.signal.clone(),
                first: earlier,
                at,
            });
        }
        seen.insert(&c.signal, at);
    }
    let scores: Vec<f64> = candidates
        .iter()
        .map(|c| feature::casimir(&c.head))
        .collect();
    let mut permutation: Vec<usize> = (0..candidates.len()).collect();
    permutation.sort_by(|&a, &b| {
        by_score(scores[a], scores[b], ruler.direction)
            .then_with(|| match ruler.tie_break {
                TieBreak::LeastSignal => candidates[a].signal.cmp(&candidates[b].signal),
            })
            .then(a.cmp(&b))
    });
    Ok(Ranking {
        permutation,
        scores,
        cone: Some(first.cone.clone()),
        ruler,
    })
}

/// Two scores in `direction`, a NaN after every number either way (it is
/// ranked, never dropped). A total order: `f64::total_cmp` on numbers.
fn by_score(a: f64, b: f64, direction: Direction) -> std::cmp::Ordering {
    use std::cmp::Ordering::{Equal, Greater, Less};
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Equal,
        (true, false) => Greater,
        (false, true) => Less,
        (false, false) => match direction {
            Direction::Descending => b.total_cmp(&a),
            Direction::Ascending => a.total_cmp(&b),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use feature::{CASIMIR_EIGENVALUES, CREATIVITY, NOVELTY, TEMPORAL};

    fn oid(s: &str) -> Oid {
        Oid::new(s)
    }

    fn head(at: usize, v: f64) -> Features {
        let mut h = [0.0; 16];
        h[at] = v;
        h
    }

    fn cand(signal: &str, cone: &str, head: Features) -> Candidate {
        Candidate {
            signal: oid(signal),
            cone: oid(cone),
            head,
        }
    }

    /// The permutation law: `p` holds every index in `0..n` exactly once.
    fn is_permutation_of(p: &[usize], n: usize) -> bool {
        let mut sorted = p.to_vec();
        sorted.sort_unstable();
        sorted == (0..n).collect::<Vec<_>>()
    }

    /// The checker itself: a dropped candidate and a duplicated one are not
    /// permutations; the identity and a reversal are.
    #[test]
    fn the_permutation_law_refuses_a_drop_and_a_duplicate() {
        assert!(is_permutation_of(&[0, 1, 2], 3));
        assert!(is_permutation_of(&[2, 1, 0], 3));
        assert!(!is_permutation_of(&[2, 0], 3), "a drop");
        assert!(!is_permutation_of(&[2, 0, 0], 3), "a duplicate");
        assert!(!is_permutation_of(&[0, 1, 2, 3], 3), "an addition");
        assert!(is_permutation_of(&[], 0));
    }

    /// prism-030's first red: a ranking that drops a candidate fails.
    #[test]
    fn every_candidate_is_ranked() {
        let cs = vec![
            cand("s0", "q", head(TEMPORAL, 1.0)),
            cand("s1", "q", head(TEMPORAL, 3.0)),
            cand("s2", "q", head(TEMPORAL, 2.0)),
        ];
        let r = order(&cs).expect("one cone");
        assert_eq!(r.len(), 3);
        assert!(is_permutation_of(r.permutation(), 3), "{r:?}");
        assert_eq!(r.scores().len(), 3);
        assert_eq!(r.cone(), Some(&oid("q")));
    }

    /// Larger C₂ first; the scores are C₂ itself, exactly, in input order.
    #[test]
    fn the_larger_casimir_comes_first() {
        let cs = vec![
            cand("s0", "q", head(TEMPORAL, 1.0)),
            cand("s1", "q", head(TEMPORAL, 3.0)),
            cand("s2", "q", head(TEMPORAL, 2.0)),
        ];
        let r = order(&cs).expect("one cone");
        assert_eq!(r.permutation(), &[1, 2, 0]);
        let l = CASIMIR_EIGENVALUES[0];
        assert_eq!(r.scores()[0], (l * 1.0) * (l * 1.0));
        for (k, c) in cs.iter().enumerate() {
            assert_eq!(r.scores()[k], feature::casimir(&c.head));
        }
        assert_eq!(r.ruler(), &ORDER_RULER);
    }

    /// Ties go to the least signal, whatever the input order: here the
    /// input runs from the greatest signal down.
    #[test]
    fn ties_go_to_the_least_signal() {
        let cs = vec![
            cand("c", "q", head(NOVELTY, 1.0)),
            cand("b", "q", head(NOVELTY, 1.0)),
            cand("a", "q", head(NOVELTY, 1.0)),
            cand("z", "q", head(TEMPORAL, 9.0)),
        ];
        let r = order(&cs).expect("one cone");
        assert_eq!(r.permutation(), &[3, 2, 1, 0]);
        // Deterministic: the same input, the same ranking, every time.
        assert_eq!(order(&cs), Ok(r));
    }

    /// The dark dimensions are read by nobody under this ruler: two heads
    /// that differ only there tie, and the tie goes to the least signal.
    #[test]
    fn dark_dimensions_tie_under_this_ruler() {
        let cs = vec![
            cand("y", "q", head(CREATIVITY, 100.0)),
            cand("x", "q", head(CREATIVITY, 1.0)),
        ];
        let r = order(&cs).expect("one cone");
        assert_eq!(r.scores(), &[0.0, 0.0]);
        assert_eq!(r.permutation(), &[1, 0]);
    }

    /// A signal twice in one cone is refused, naming the signal and both
    /// positions: ranking both would count it twice, dropping one would be
    /// a silent drop (prism-030 item 4).
    #[test]
    fn a_repeated_signal_is_refused() {
        let cs = vec![
            cand("a", "q", head(TEMPORAL, 1.0)),
            cand("b", "q", head(TEMPORAL, 2.0)),
            cand("a", "q", head(TEMPORAL, 3.0)),
        ];
        assert_eq!(
            order(&cs),
            Err(Refused::DuplicateSignal {
                signal: oid("a"),
                first: 0,
                at: 2
            })
        );
    }

    /// The repeat is the single last candidate, after distinct ones.
    #[test]
    fn a_repeat_in_the_last_position_is_refused() {
        let cs = vec![
            cand("a", "q", head(TEMPORAL, 1.0)),
            cand("b", "q", head(TEMPORAL, 2.0)),
            cand("c", "q", head(TEMPORAL, 3.0)),
            cand("d", "q", head(TEMPORAL, 4.0)),
            cand("c", "q", head(NOVELTY, 5.0)),
        ];
        assert_eq!(
            order(&cs),
            Err(Refused::DuplicateSignal {
                signal: oid("c"),
                first: 2,
                at: 4
            })
        );
    }

    /// The earliest repeat is reported: in `[a, b, b, a]` it is `b` at 2,
    /// not `a` at 3, though `a` appeared first.
    #[test]
    fn the_earliest_repeat_is_reported() {
        let cs = vec![
            cand("a", "q", head(TEMPORAL, 1.0)),
            cand("b", "q", head(TEMPORAL, 2.0)),
            cand("b", "q", head(TEMPORAL, 3.0)),
            cand("a", "q", head(TEMPORAL, 4.0)),
        ];
        assert_eq!(
            order(&cs),
            Err(Refused::DuplicateSignal {
                signal: oid("b"),
                first: 1,
                at: 2
            })
        );
    }

    /// Both faults in one input: the refusal is the one at the smaller
    /// index. At the same index the cone is checked first, since a signal
    /// repeats only inside one cone.
    #[test]
    fn mixed_cones_and_a_repeat_refuse_at_whichever_comes_first() {
        let dup_first = vec![
            cand("a", "q", head(TEMPORAL, 1.0)),
            cand("a", "q", head(TEMPORAL, 2.0)),
            cand("b", "r", head(TEMPORAL, 3.0)),
        ];
        assert_eq!(
            order(&dup_first),
            Err(Refused::DuplicateSignal {
                signal: oid("a"),
                first: 0,
                at: 1
            })
        );
        let cone_first = vec![
            cand("a", "q", head(TEMPORAL, 1.0)),
            cand("b", "r", head(TEMPORAL, 2.0)),
            cand("a", "q", head(TEMPORAL, 3.0)),
        ];
        assert_eq!(
            order(&cone_first),
            Err(Refused::MixedCones {
                first: oid("q"),
                other: oid("r"),
                at: 1
            })
        );
        let same_index = vec![
            cand("a", "q", head(TEMPORAL, 1.0)),
            cand("a", "r", head(TEMPORAL, 2.0)),
        ];
        assert_eq!(
            order(&same_index),
            Err(Refused::MixedCones {
                first: oid("q"),
                other: oid("r"),
                at: 1
            })
        );
    }

    /// Two cones are refused, located at the first candidate outside the
    /// first cone.
    #[test]
    fn mixed_cones_are_refused() {
        let cs = vec![
            cand("s0", "q", head(TEMPORAL, 1.0)),
            cand("s1", "q", head(TEMPORAL, 2.0)),
            cand("s2", "r", head(TEMPORAL, 3.0)),
        ];
        assert_eq!(
            order(&cs),
            Err(Refused::MixedCones {
                first: oid("q"),
                other: oid("r"),
                at: 2
            })
        );
    }

    #[test]
    fn an_empty_input_is_an_empty_ranking() {
        let r = order(&[]).expect("no cones to mix");
        assert!(r.is_empty());
        assert_eq!(r.permutation(), &[] as &[usize]);
        assert_eq!(r.cone(), None);
        assert_eq!(r.ruler(), &ORDER_RULER);
    }

    /// prism-030's second red: a ranking that changes any candidate's status
    /// fails. `order` takes a shared slice (the compile_fail doctests pin
    /// it); here the candidates are compared whole before and after.
    #[test]
    fn the_candidates_are_untouched() {
        let cs = vec![
            cand("s1", "q", head(TEMPORAL, 2.0)),
            cand("s0", "q", head(NOVELTY, 2.0)),
        ];
        let before = cs.clone();
        let _ = order(&cs);
        assert_eq!(cs, before);
    }

    /// A NaN head is ranked too, after every number, never dropped.
    #[test]
    fn a_nan_head_is_ranked_last() {
        let cs = vec![
            cand("a", "q", head(TEMPORAL, f64::NAN)),
            cand("b", "q", head(TEMPORAL, 1.0)),
            cand("c", "q", head(TEMPORAL, 0.0)),
        ];
        let r = order(&cs).expect("one cone");
        assert_eq!(r.permutation(), &[1, 2, 0]);
    }

    /// A seeded xorshift, so the property cases replay.
    fn xorshift(mut state: u64) -> impl FnMut() -> u64 {
        move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        }
    }

    /// `n` candidates in one cone with distinct signals (a random prefix,
    /// so the input isn't sorted by signal, then the index) and heads from
    /// a few values only, so heads repeat and tie.
    fn distinct_candidates(next: &mut impl FnMut() -> u64, n: usize) -> Vec<Candidate> {
        (0..n)
            .map(|i| {
                let mut h = [0.0; 16];
                for x in h.iter_mut() {
                    *x = (next() % 4) as f64;
                }
                cand(&format!("s{:02}-{i:02}", next() % 30), "q", h)
            })
            .collect()
    }

    /// Seeded property: for random inputs with distinct signals (and
    /// repeated heads, so ties happen), the ranking is a permutation of
    /// exactly the input, and adjacent entries are in the ruler's order.
    /// Pins the laws, never a float order across platforms: each comparison
    /// reads the scores this platform computed.
    #[test]
    fn a_ranking_is_a_permutation_in_the_rulers_order() {
        let mut next = xorshift(0x2545_f491_4f6c_dd1d);
        for _ in 0..300 {
            let n = (next() % 24) as usize;
            let cs = distinct_candidates(&mut next, n);
            let r = order(&cs).expect("one cone");
            let p = r.permutation();
            assert!(is_permutation_of(p, n), "{p:?} of {n}");
            assert_eq!(r.scores().len(), n);
            for w in p.windows(2) {
                let (a, b) = (w[0], w[1]);
                let (sa, sb) = (r.scores()[a], r.scores()[b]);
                assert!(sa >= sb, "score order at {a}, {b}: {sa} < {sb}");
                if sa == sb {
                    assert!(cs[a].signal < cs[b].signal, "tie-break at {a}, {b}");
                }
            }
        }
    }

    /// Seeded property: copy one candidate's signal onto a later one (the
    /// head is left as it was), and the input is always refused, at the
    /// earliest repeat, which a naive scan finds. Never ranked, never
    /// deduplicated.
    #[test]
    fn a_repeated_signal_is_always_refused() {
        let mut next = xorshift(0x9e37_79b9_7f4a_7c15);
        for _ in 0..300 {
            let n = 2 + (next() % 22) as usize;
            let mut cs = distinct_candidates(&mut next, n);
            let k = 1 + (next() % (n as u64 - 1)) as usize;
            let j = (next() % k as u64) as usize;
            cs[k].signal = cs[j].signal.clone();
            // The earliest repeat: the first index whose signal appeared
            // before it, and where.
            let (at, first) = (1..n)
                .find_map(|i| {
                    (0..i)
                        .find(|&p| cs[p].signal == cs[i].signal)
                        .map(|p| (i, p))
                })
                .expect("a copied signal repeats");
            assert_eq!(
                order(&cs),
                Err(Refused::DuplicateSignal {
                    signal: cs[at].signal.clone(),
                    first,
                    at
                }),
                "copied {j} onto {k} of {n}"
            );
        }
    }

    /// No path from a ranking to an action: no method on `Ranking` returns
    /// an `Imperfect`, a verdict, a `Result`, a beam or a message, and
    /// nothing but derives implements a trait for it.
    #[test]
    fn a_ranking_has_no_action_path() {
        let src = include_str!("ranking.rs");
        let start = src.find("\nimpl Ranking {").expect("impl Ranking");
        let block = &src[start..];
        let end = block.find("\n}\n").expect("end of impl Ranking");
        let block = &block[..end];
        let fns: Vec<&str> = block
            .lines()
            .filter(|l| l.trim_start().starts_with("pub fn"))
            .collect();
        assert_eq!(fns.len(), 6, "{fns:?}");
        let banned = [
            "Imperfect",
            "Verdict",
            "Result",
            "Optic",
            "Beam",
            "Response",
            "Message",
            "Roll",
            "&mut",
            "Pass",
            "Fail",
        ];
        for f in &fns {
            for b in banned {
                assert!(!f.contains(b), "{f} names {b}");
            }
        }
        let code: Vec<&str> = src
            .lines()
            .filter(|l| !l.trim_start().starts_with("//"))
            .collect();
        let impls: Vec<&&str> = code
            .iter()
            .filter(|l| l.contains("for Ranking") && l.trim_start().starts_with("impl"))
            .collect();
        assert!(impls.is_empty(), "{impls:?}");
        assert_eq!(
            code.iter()
                .filter(|l| l.starts_with("impl Ranking"))
                .count(),
            1
        );
    }

    #[test]
    fn the_order_ruler_is_declared_and_unsigned() {
        assert_eq!(ORDER_RULER.name, "fate.order.casimir-active");
        assert_eq!(ORDER_RULER.model, "prismqueer::fate::feature::casimir");
        assert_eq!(ORDER_RULER.weights, CASIMIR_EIGENVALUES);
        assert_eq!(ORDER_RULER.direction, Direction::Descending);
        assert_eq!(ORDER_RULER.tie_break, TieBreak::LeastSignal);
        assert_eq!(ORDER_RULER.chooser, None);
    }

    /// NaN after every number, either way; two NaNs tie; numbers by the
    /// direction.
    #[test]
    fn by_score_puts_nan_last_both_ways() {
        use std::cmp::Ordering::{Equal, Greater, Less};
        for d in [Direction::Ascending, Direction::Descending] {
            assert_eq!(by_score(f64::NAN, f64::NAN, d), Equal);
            assert_eq!(by_score(f64::NAN, 1.0, d), Greater);
            assert_eq!(by_score(1.0, f64::NAN, d), Less);
        }
        assert_eq!(by_score(1.0, 2.0, Direction::Ascending), Less);
        assert_eq!(by_score(1.0, 2.0, Direction::Descending), Greater);
    }
}
