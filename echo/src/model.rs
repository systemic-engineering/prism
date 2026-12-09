//! Certificate replay, slice R4: the positive run (docs/spec/echo.md §10.8).
//!
//! echo evaluates the positive program itself, from the definitions, never
//! from the certificate:
//! - **the least model** by naive evaluation (certificate §1: "a tick is
//!   also the naive stage `min{n : a ∈ T_Pⁿ(F)}`"): stage 0 is the eval
//!   program's facts; round `n` forms every ground instance of every rule
//!   whose positive premises are all in stage `n − 1`, and stage `n` adds
//!   their heads; the run ends at the first round that adds nothing, which
//!   is check 5's closure round;
//! - **the depth** of an atom is the round that first adds it, facts at 0
//!   (§1's pinned conventions: `1 + max` over its first-tick derivations);
//! - **the first-tick derivations** (§2.1) are the instances formed in the
//!   round that first adds their head: exactly those whose positive
//!   premises are all at depths below the head's. A head that is a fact has
//!   none (Note §6.5 G5).
//!
//! **The budget** (certificate §3.2 UNKNOWN; §4.3): every ground rule
//! instance echo forms, in every round, the closure round included, is one
//! unit. Counted, never timed.
//!
//! **What R4 judges** (checks 3, 4, 5 and 8, certificate §4.1; Note §6.2's
//! `structure` rows): the certificate's `layer` lines against the model and
//! its depths (`stray`, `depth`, `unlayered`), and its `derive` lines
//! against the first-tick derivations as Notes (`missing`, `extra`).
//!
//! Every map and set here is ordered (`BTreeMap`, `BTreeSet`): no hash
//! order reaches the output.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::address::{self, Address, Tau};
use crate::certificate::{Dark, Derive, Layer, Performance, Run as Beat};
use crate::dark2::{Hole, Light, Report};
use crate::interval::{Interval, Side};
use crate::program::{self, Expected};
use crate::source::{Literal, Pattern, Record, Source, Term};
use crate::value::{Atom, Value};

/// The work meter: ground rule instances, counted, never timed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Meter {
    left: u64,
    spent: u64,
}

/// The budget ran out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exhausted;

impl Meter {
    pub fn new(budget: u64) -> Meter {
        Meter {
            left: budget,
            spent: 0,
        }
    }

    /// Charge one ground rule instance.
    pub fn spend(&mut self) -> Result<(), Exhausted> {
        self.left = self.left.checked_sub(1).ok_or(Exhausted)?;
        self.spent += 1;
        Ok(())
    }

    /// The instances charged so far.
    pub fn spent(&self) -> u64 {
        self.spent
    }
}

/// One rule of the program echo runs: its id, its canonical line
/// (certificate §3.1.1 B) and its parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule<'a> {
    pub id: &'a str,
    pub line: String,
    pub head: &'a Pattern,
    pub body: &'a [Literal],
}

/// A ground rule instance: the head, the rule (an index into the rules the
/// run was given), the positive premises in body order, and its ground
/// negated atoms as a set (Note §2.1's `negs`; empty for a positive rule).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Instance {
    pub head: Atom,
    pub rule: usize,
    pub premises: Vec<Atom>,
    pub negs: Vec<Atom>,
}

/// The positive run: the least model with each atom's depth, and the
/// first-tick derivations.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Positive {
    pub depth: BTreeMap<Atom, u64>,
    pub derivations: BTreeSet<Instance>,
}

impl Positive {
    /// `M`'s address: `fragment(@pact/fact root, "model", sorted)` over
    /// every atom of the model, facts included (certificate §3.1).
    pub fn model(&self) -> Address {
        let tau = Tau::pact_fact();
        let members: BTreeSet<Address> =
            self.depth.keys().map(|a| address::atom(&tau, a)).collect();
        let sorted: Vec<Address> = members.into_iter().collect();
        address::fragment(&tau, "model", &sorted)
    }

    /// The deepest tick, `None` for an empty model.
    pub fn top(&self) -> Option<u64> {
        self.depth.values().copied().max()
    }
}

/// Whether the source is a positive program: no `not` in any rule that
/// read (certificate §3.2: "a `not` anywhere means W"; Q31).
pub fn positive(source: &Source) -> bool {
    !source.lines.iter().any(|l| match &l.record {
        Record::Rule { body, .. } => body.iter().any(|b| b.negative),
        _ => false,
    })
}

/// The eval program's facts and rules (H1), in source order. With `core`,
/// only its rules with no `not` literal: the positive core (H3 v3.3).
pub fn program<'a>(source: &'a Source, report: &Report, core: bool) -> (Vec<Atom>, Vec<Rule<'a>>) {
    let mut facts = Vec::new();
    let mut rules = Vec::new();
    for &i in &report.eval {
        let l = &source.lines[i];
        match &l.record {
            Record::Fact(a) => facts.push(a.clone()),
            Record::Rule { id, head, body } => {
                if core && body.iter().any(|b| b.negative) {
                    continue;
                }
                rules.push(Rule {
                    id,
                    line: program::canonical(&l.record).unwrap_or_default(),
                    head,
                    body,
                });
            }
            _ => {}
        }
    }
    (facts, rules)
}

type Binding = BTreeMap<String, Value>;

/// Match `pattern` against `atom` under `binding`; the extended binding, or
/// `None`.
fn unify(pattern: &Pattern, atom: &Atom, binding: &Binding) -> Option<Binding> {
    if pattern.pred != atom.pred || pattern.args.len() != atom.args.len() {
        return None;
    }
    let mut out = binding.clone();
    for (t, v) in pattern.args.iter().zip(&atom.args) {
        match t {
            Term::Const(c) => {
                if c != v {
                    return None;
                }
            }
            Term::Var(x) => match out.get(x) {
                Some(bound) if bound != v => return None,
                Some(_) => {}
                None => {
                    out.insert(x.clone(), v.clone());
                }
            },
        }
    }
    Some(out)
}

/// `pattern` under `binding`; `None` if a variable is unbound (an unsafe
/// rule, which the eval program never holds).
fn ground(pattern: &Pattern, binding: &Binding) -> Option<Atom> {
    let args = pattern
        .args
        .iter()
        .map(|t| match t {
            Term::Const(c) => Some(c.clone()),
            Term::Var(x) => binding.get(x).cloned(),
        })
        .collect::<Option<Vec<Value>>>()?;
    Some(Atom {
        pred: pattern.pred.clone(),
        args,
    })
}

/// The ground negated atoms of `rule` under `binding`, as a sorted set;
/// `None` if one has an unbound variable.
fn negs(rule: &Rule<'_>, binding: &Binding) -> Option<Vec<Atom>> {
    let set: BTreeSet<Atom> = rule
        .body
        .iter()
        .filter(|l| l.negative)
        .map(|l| ground(&l.atom, binding))
        .collect::<Option<_>>()?;
    Some(set.into_iter().collect())
}

/// A formed instance: the head, the positive premises, the ground negs.
type Formed = (Atom, Vec<Atom>, Vec<Atom>);

/// Every ground instance of `rule` whose positive premises are all in the
/// stage, in a fixed order (body order, then the stage's atom order).
fn instances(rule: &Rule<'_>, index: &BTreeMap<&str, Vec<&Atom>>, out: &mut Vec<Formed>) {
    let positive: Vec<&Pattern> = rule
        .body
        .iter()
        .filter(|l| !l.negative)
        .map(|l| &l.atom)
        .collect();
    let mut partial: Vec<(Binding, Vec<Atom>)> = Vec::from([(Binding::new(), Vec::new())]);
    for p in &positive {
        let candidates = index.get(p.pred.as_str()).map_or(&[][..], |v| v.as_slice());
        let mut next = Vec::new();
        for (binding, premises) in &partial {
            for a in candidates {
                if let Some(b) = unify(p, a, binding) {
                    let mut ps = premises.clone();
                    ps.push((*a).clone());
                    next.push((b, ps));
                }
            }
        }
        partial = next;
    }
    for (binding, premises) in partial {
        if let (Some(head), Some(negs)) = (ground(rule.head, &binding), negs(rule, &binding)) {
            out.push((head, premises, negs));
        }
    }
}

/// The least model of `facts` and `rules`' positive literals, by naive
/// evaluation, with depths and first-tick derivations. Every instance
/// formed is charged to `meter`.
pub fn evaluate(
    facts: &[Atom],
    rules: &[Rule<'_>],
    meter: &mut Meter,
) -> Result<Positive, Exhausted> {
    gamma(facts, rules, &BTreeSet::new(), meter)
}

/// γ(`context`) (certificate §2.3): the least model, by naive evaluation,
/// of `facts` and the instances of `rules` none of whose ground negated
/// atoms is in `context` (§1: "negative premises … judged against that
/// run's fixed context"). Every instance formed from the stage is charged,
/// whether the context blocks it or not: it was considered.
pub fn gamma(
    facts: &[Atom],
    rules: &[Rule<'_>],
    context: &BTreeSet<Atom>,
    meter: &mut Meter,
) -> Result<Positive, Exhausted> {
    stages(facts, rules, context, &|_| false, &|_| false, meter)
}

/// The least model of `facts` and `rules` in which no atom `removable`
/// holds may be used or derived (Note §6.7 H2, light truths of a positive
/// program: "the least model of the eval program in which no removable
/// atom may be used or derived"). Charged as γ is.
pub fn forced(
    facts: &[Atom],
    rules: &[Rule<'_>],
    removable: &dyn Fn(&Atom) -> bool,
    meter: &mut Meter,
) -> Result<Positive, Exhausted> {
    stages(facts, rules, &BTreeSet::new(), removable, &|_| false, meter)
}

/// W's forced run (Note §6.7 H2 at mirror 7f720973; docs/spec/echo.md
/// Q66): the alternating fixpoint "in which under-runs neither use a
/// removable atom nor let `not` hold on one, and over-runs may use the
/// removable atoms the run had", those being `seeds` (the removable atoms
/// among the well-founded model's true and undefined atoms), which each
/// over-run takes as given, with the facts; no over-run derives another
/// removable atom. From `under₀` the facts that aren't removable, to the
/// first `under` equal to the one before; that final under-run. Every γ
/// run is charged to `meter`.
pub fn forced_w(
    facts: &[Atom],
    rules: &[Rule<'_>],
    removable: &dyn Fn(&Atom) -> bool,
    seeds: &BTreeSet<Atom>,
    meter: &mut Meter,
) -> Result<Positive, Exhausted> {
    let kept: Vec<Atom> = facts.iter().filter(|f| !removable(f)).cloned().collect();
    let mut given = kept.clone();
    given.extend(seeds.iter().cloned());
    let unseeded = |a: &Atom| removable(a) && !seeds.contains(a);
    let mut under_k: BTreeSet<Atom> = kept.iter().cloned().collect();
    loop {
        let over = stages(&given, rules, &under_k, &unseeded, &|_| false, meter)?;
        let over_k: BTreeSet<Atom> = over.depth.into_keys().collect();
        let under = stages(&kept, rules, &over_k, removable, removable, meter)?;
        let next: BTreeSet<Atom> = under.depth.keys().cloned().collect();
        if next == under_k {
            return Ok(under);
        }
        under_k = next;
    }
}

/// Naive evaluation: `facts` that `removable` keeps at depth 0, then the
/// instances none of whose ground negated atoms is in `context` or held
/// back by `no_not` (a `not` that may not hold), and whose head isn't
/// `removable`.
fn stages(
    facts: &[Atom],
    rules: &[Rule<'_>],
    context: &BTreeSet<Atom>,
    removable: &dyn Fn(&Atom) -> bool,
    no_not: &dyn Fn(&Atom) -> bool,
    meter: &mut Meter,
) -> Result<Positive, Exhausted> {
    let mut run = Positive::default();
    for f in facts.iter().filter(|f| !removable(f)) {
        run.depth.insert(f.clone(), 0);
    }
    let mut round = 0;
    loop {
        round += 1;
        let mut index: BTreeMap<&str, Vec<&Atom>> = BTreeMap::new();
        for a in run.depth.keys() {
            index.entry(a.pred.as_str()).or_default().push(a);
        }
        let mut added: BTreeSet<Atom> = BTreeSet::new();
        let mut found: Vec<Instance> = Vec::new();
        for (r, rule) in rules.iter().enumerate() {
            let mut formed = Vec::new();
            instances(rule, &index, &mut formed);
            for (head, premises, negs) in formed {
                meter.spend()?;
                if negs.iter().any(|n| context.contains(n) || no_not(n)) || removable(&head) {
                    continue;
                }
                if !run.depth.contains_key(&head) {
                    added.insert(head.clone());
                    found.push(Instance {
                        head,
                        rule: r,
                        premises,
                        negs,
                    });
                }
            }
        }
        if added.is_empty() {
            return Ok(run);
        }
        for a in added {
            run.depth.insert(a, round);
        }
        run.derivations.extend(found);
    }
}

/// W's run (certificate §2.3, §3.1.1 H): the whole context sequence
/// `under₀ = F, over₀, under₁, …, over_K, under_{K+1}`, ending at the first
/// `under` equal to the one before; the final under-run `γ(over_K)` (the
/// true atoms, their layers and derivations) and the final over-run
/// `γ(under_K)` (the whole run: true and undefined atoms).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WellFounded {
    pub contexts: Vec<BTreeSet<Atom>>,
    pub under: Positive,
    pub over: Positive,
}

/// The alternating fixpoint, from the start: every transition is a γ run
/// echo makes itself, charged to `meter`.
pub fn alternate(
    facts: &[Atom],
    rules: &[Rule<'_>],
    meter: &mut Meter,
) -> Result<WellFounded, Exhausted> {
    let first: BTreeSet<Atom> = facts.iter().cloned().collect();
    let mut contexts = Vec::from([first.clone()]);
    let mut under_k = first;
    loop {
        let over = gamma(facts, rules, &under_k, meter)?;
        let over_k: BTreeSet<Atom> = over.depth.keys().cloned().collect();
        let under = gamma(facts, rules, &over_k, meter)?;
        let next: BTreeSet<Atom> = under.depth.keys().cloned().collect();
        contexts.push(over_k);
        contexts.push(next.clone());
        if next == under_k {
            return Ok(WellFounded {
                contexts,
                under,
                over,
            });
        }
        under_k = next;
    }
}

/// A context's address: `M`'s formula, `fragment(@pact/fact root, "model",
/// sorted)` (certificate §3.1 contexts).
pub fn context(set: &BTreeSet<Atom>) -> Address {
    let tau = Tau::pact_fact();
    let members: BTreeSet<Address> = set.iter().map(|a| address::atom(&tau, a)).collect();
    let sorted: Vec<Address> = members.into_iter().collect();
    address::fragment(&tau, "model", &sorted)
}

/// Whether a declaration of the eval program is violated in `stable`: some
/// key group with two different values (H3 v3.3: "some key group has two
/// different values, both in the stable set"). A trivial declaration (its
/// value among its keys) governs nothing.
pub fn certain_paradox(source: &Source, report: &Report, stable: &BTreeMap<Atom, u64>) -> bool {
    report.eval.iter().any(|&i| match &source.lines[i].record {
        Record::Functional { pred, key, value } => {
            let pos = |s: &String| s.parse::<usize>().ok().and_then(|p| p.checked_sub(1));
            let (Some(keys), Some(v)) = (
                key.iter().map(pos).collect::<Option<Vec<usize>>>(),
                pos(value),
            ) else {
                // coverage: skip(unreachable: dark2::report puts a declaration in the eval program only when every position reads, from 1 to the arity; the others are declaration holes, and a Report comes from dark2::report only)
                return false;
            };
            if keys.contains(&v) {
                return false;
            }
            let mut groups: BTreeMap<Vec<&Value>, BTreeSet<&Value>> = BTreeMap::new();
            for a in stable.keys().filter(|a| &a.pred == pred) {
                let k: Option<Vec<&Value>> = keys.iter().map(|&p| a.args.get(p)).collect();
                if let (Some(k), Some(val)) = (k, a.args.get(v)) {
                    groups.entry(k).or_default().insert(val);
                }
            }
            groups.values().any(|vals| vals.len() > 1)
        }
        _ => false,
    })
}

/// The `derive` atom a `derive` line prints (certificate §3.1): `derive(addr
/// head, sym rule-id, addr p₁, …)` at `@mirror/certificate` root, the
/// positive premises in body order, head and premises at `@pact/fact`.
pub fn derive_atom(head: &Atom, rule: &str, premises: &[Atom]) -> Address {
    let fact = Tau::pact_fact();
    let mut args = Vec::from([
        Value::Addr(address::atom(&fact, head)),
        Value::Sym(rule.into()),
    ]);
    args.extend(
        premises
            .iter()
            .map(|p| Value::Addr(address::atom(&fact, p))),
    );
    address::atom(
        &Tau::mirror_certificate(),
        &Atom {
            pred: "derive".into(),
            args,
        },
    )
}

/// A Note's address for a positive rule: `negs` the empty set (Note §2.1;
/// Taut's 41).
pub fn note(head: &Atom, rule_line: &str, premises: &[Atom]) -> Address {
    note_with(head, rule_line, &[], premises)
}

/// A Note's address (Note §2.1, §2.2): `note(addr head, addr rule, addr
/// negs, addr p₁, …)` at `@song/note` root, the rule its record atom's
/// address at `@pact/program` (§3.1.1 B), `negs` the set of the instance's
/// ground negated atoms (`M`'s formula, `ℓ = "negs"`, sorted).
pub fn note_with(head: &Atom, rule_line: &str, negs: &[Atom], premises: &[Atom]) -> Address {
    let fact = Tau::pact_fact();
    let members: BTreeSet<Address> = negs.iter().map(|a| address::atom(&fact, a)).collect();
    let negs = address::fragment(&fact, "negs", &members.into_iter().collect::<Vec<_>>());
    let keyword = rule_line.split(' ').next().unwrap_or_default();
    let rule = address::atom(
        &Tau::pact_program(),
        &Atom {
            pred: keyword.into(),
            args: Vec::from([Value::Sym(rule_line.into())]),
        },
    );
    let mut args = Vec::from([
        Value::Addr(address::atom(&fact, head)),
        Value::Addr(rule),
        Value::Addr(negs),
    ]);
    args.extend(
        premises
            .iter()
            .map(|p| Value::Addr(address::atom(&fact, p))),
    );
    address::atom(
        &Tau::song_note(),
        &Atom {
            pred: "note".into(),
            args,
        },
    )
}

/// What R4 found: the `structure` intervals, and whether some claim had no
/// pinned bytes to print (docs/spec/echo.md §10.9), so the stratum stays
/// unreplayed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Judged {
    pub intervals: Vec<Interval>,
    pub undecided: bool,
}

/// Checks 3, 4, 5 and 8 (certificate §4.1) over a positive performance:
/// its layers against the model and its depths, its derivations against
/// the first-tick derivations, as Notes.
pub fn judge(rules: &[Rule<'_>], run: &Positive, performance: &Performance) -> Judged {
    let layers: Vec<&Layer> = performance
        .layers
        .iter()
        .filter(|l| l.run == Beat::Tick)
        .collect();
    let derives: Vec<&Derive> = performance
        .derives
        .iter()
        .filter(|d| d.run == Beat::Tick)
        .collect();
    let mut out = judge_run(rules, run, &|_| true, &layers, &derives, "tick");
    out.intervals.extend(other_mode(performance, true));
    out
}

/// Checks 3, 4, 5 and 8 under W (certificate §1's conventions, §3.1): the
/// `under` lines against the final under-run (the true atoms), the `over`
/// lines against the whole final over-run, whose derivations are carried
/// for the undefined heads only. Each interval's beat names its run.
pub fn judge_w(rules: &[Rule<'_>], wf: &WellFounded, performance: &Performance) -> Judged {
    let of = |run: Beat| -> (Vec<&Layer>, Vec<&Derive>) {
        (
            performance.layers.iter().filter(|l| l.run == run).collect(),
            performance
                .derives
                .iter()
                .filter(|d| d.run == run)
                .collect(),
        )
    };
    let (ul, ud) = of(Beat::Under);
    let mut out = judge_run(rules, &wf.under, &|_| true, &ul, &ud, "under");
    let (ol, od) = of(Beat::Over);
    let undefined = |i: &Instance| !wf.under.depth.contains_key(&i.head);
    let over = judge_run(rules, &wf.over, &undefined, &ol, &od, "over");
    out.intervals.extend(over.intervals);
    out.undecided |= over.undecided;
    out.intervals.extend(other_mode(performance, false));
    out
}

/// The other mode's lines (certificate §3.2 at mirror `928de53c`; Q51):
/// `tick` lines for a W source, `under`/`over` lines for a positive one,
/// each judged in its named run, whose recomputed model is empty. A
/// `layer` line is `stray` at its claimed tick; a `derive` line whose head
/// no `layer` line of that run names is `stray` at tick 0 (prism-022 Q40);
/// one whose head is already stray by its layer isn't named again (Q45).
pub fn other_mode(performance: &Performance, positive: bool) -> Vec<Interval> {
    let tau = Tau::pact_fact();
    let mut out = Vec::new();
    let runs: &[(Beat, &'static str)] = if positive {
        &[(Beat::Under, "under"), (Beat::Over, "over")]
    } else {
        &[(Beat::Tick, "tick")]
    };
    for &(run, label) in runs {
        let mut layered: BTreeSet<&Atom> = BTreeSet::new();
        for l in performance.layers.iter().filter(|l| l.run == run) {
            layered.insert(&l.atom);
            let left = Side::Addr(address::atom(&tau, &l.atom));
            out.push(Interval::structure_in(
                label,
                "stray",
                left,
                Side::None,
                l.tick,
                1,
            ));
        }
        for d in performance.derives.iter().filter(|d| d.run == run) {
            if !layered.contains(&d.head) {
                let left = Side::Addr(address::atom(&tau, &d.head));
                out.push(Interval::structure_in(
                    label,
                    "stray",
                    left,
                    Side::None,
                    0,
                    1,
                ));
            }
        }
    }
    out
}

/// One run's checks: its layer lines against the run's atoms and depths,
/// its derive lines against the run's first-tick derivations that `keep`
/// keeps, by `derive` atom; the intervals at beat `label`.
fn judge_run(
    rules: &[Rule<'_>],
    run: &Positive,
    keep: &dyn Fn(&Instance) -> bool,
    layers: &[&Layer],
    derives: &[&Derive],
    label: &'static str,
) -> Judged {
    let tau = Tau::pact_fact();
    let addr = |a: &Atom| Side::Addr(address::atom(&tau, a));
    let mut out = Judged::default();
    let line = |kind, left, right, tick, distance| {
        Interval::structure_in(label, kind, left, right, tick, distance)
    };

    // Checks 3 and 4: every layer line against the model.
    let mut agreed: BTreeSet<&Atom> = BTreeSet::new();
    let mut layered: BTreeSet<&Atom> = BTreeSet::new();
    for l in layers {
        layered.insert(&l.atom);
        match run.depth.get(&l.atom) {
            None => out
                .intervals
                .push(line("stray", addr(&l.atom), Side::None, l.tick, 1)),
            Some(&d) if d != l.tick => out.intervals.push(line(
                "depth",
                addr(&l.atom),
                Side::None,
                l.tick,
                l.tick.abs_diff(d),
            )),
            Some(_) => {
                // The same line twice: a repeat in a set (§3.2), whose
                // interval has no pinned kind (Q42).
                if !agreed.insert(&l.atom) {
                    out.undecided = true;
                }
            }
        }
    }
    // Checks 4 and 5: every model atom is layered.
    for (a, &d) in &run.depth {
        if !layered.contains(a) {
            out.intervals
                .push(line("unlayered", Side::None, addr(a), d, 1));
        }
    }

    // Check 8: the derivations, by their `derive` atoms (Note §6.2's
    // `missing`/`extra` row at mirror `928de53c`; Q50, Q41), heads in the
    // model only.
    let derived: BTreeMap<Address, &Atom> = run
        .derivations
        .iter()
        .filter(|i| keep(i))
        .map(|i| (derive_atom(&i.head, rules[i.rule].id, &i.premises), &i.head))
        .collect();
    let mut matched: BTreeSet<Address> = BTreeSet::new();
    for d in derives {
        let Some(&depth) = run.depth.get(&d.head) else {
            // Not in the model: `stray` names it by its layer; a head that
            // isn't layered either is `stray` at `<run> 0` (Note §6.2 at
            // mirror 2650790f, Q69, prism-022 Q40), as `other_mode` does.
            if !layered.contains(&d.head) {
                out.intervals
                    .push(line("stray", addr(&d.head), Side::None, 0, 1));
            }
            continue;
        };
        let n = derive_atom(&d.head, &d.rule, &d.premises);
        if derived.contains_key(&n) && matched.insert(n) {
            continue;
        }
        out.intervals
            .push(line("extra", Side::Addr(n), Side::None, depth, 1));
    }
    for (n, head) in &derived {
        if !matched.contains(n) {
            let depth = run.depth.get(*head).copied().unwrap_or_default();
            out.intervals
                .push(line("missing", Side::None, Side::Addr(*n), depth, 1));
        }
    }
    out
}

/// Check 6 (certificate §4.1, §2.3; Note §6.2's `context` row): the claimed
/// context sequence against echo's own, index by index (`under k` at `2k`,
/// `over k` at `2k + 1`): a claimed context that differs, one echo has and
/// the performance lacks, and one the performance claims past the
/// sequence's end (every one, for a positive source: `k = 0`). Beat `none`
/// and the sequence index (Q49). A repeated index, or an atom twice in one
/// context, has no pinned interval (Q42).
pub fn judge_contexts(wf: Option<&WellFounded>, performance: &Performance) -> Judged {
    let mut out = Judged::default();
    let mut claimed: BTreeMap<u64, Address> = BTreeMap::new();
    let mut repeated: BTreeSet<u64> = BTreeSet::new();
    for c in &performance.contexts {
        let i = 2 * c.index + u64::from(c.run == Beat::Over);
        let set: BTreeSet<Atom> = c.atoms.iter().cloned().collect();
        if set.len() != c.atoms.len() || claimed.insert(i, context(&set)).is_some() {
            repeated.insert(i);
            out.undecided = true;
        }
    }
    let ours: Vec<Address> = wf.map_or(Vec::new(), |w| w.contexts.iter().map(context).collect());
    let end = (ours.len() as u64).max(claimed.keys().next_back().map_or(0, |k| k + 1));
    for i in 0..end {
        let mine = ours.get(i as usize).copied();
        let theirs = claimed.get(&i).copied();
        if mine != theirs && !repeated.contains(&i) {
            let side = |a: Option<Address>| a.map_or(Side::None, Side::Addr);
            out.intervals.push(Interval::structure_in(
                "none",
                "context",
                side(theirs),
                side(mine),
                i,
                1,
            ));
        }
    }
    out
}

/// Whether the performance is one R4 and R5 judge: no budget `erasure`
/// (R7's) and no `dark 2` claim, which certificate §3.2 judges by checks 10
/// and 1 (R2, R3; Q43). Its lines in either mode are judged (Q51); its
/// `context` lines are check 6's (R5).
pub fn plain(performance: &Performance) -> bool {
    performance.erasures.is_empty()
        && !performance
            .dark
            .iter()
            .any(|(d, _)| matches!(d, Dark::At { .. } | Dark::Engine(_)))
}

/// What R4 makes of a source before anything is judged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replay<'a> {
    /// A positive program (no `not` in a rule that read).
    pub positive: bool,
    /// The rules echo ran: the eval program's, or its positive core's.
    pub rules: Vec<Rule<'a>>,
    /// The run: a positive source's eval program; a W source's positive
    /// core where the header turns on it; else none (R5's).
    pub run: Option<Positive>,
    /// A declaration is certainly violated in the run (H3 v3.3).
    pub paradox: bool,
    /// The header the source calls for (R3's, decided further by the run
    /// where R3 couldn't tell); `None` where it still turns on light.
    pub header: Option<Expected>,
    /// Whether the performance should print this run: the light is not
    /// `unknown` (no hole; lit; or open with a certain paradox).
    pub lit: bool,
    /// W's run over the eval program (R5), where the performance should
    /// print it, and the rules it ran.
    pub w: Option<WellFounded>,
    pub w_rules: Vec<Rule<'a>>,
    /// W beside a hole that adds, with no certain paradox: the forced
    /// contexts have no pinned form (Note §6.7 H1, C3), `unknown shadow
    /// under W`.
    pub shadow: bool,
}

/// R4 before the performance: run what the source calls for, within the
/// meter, and decide what the run can decide of the header (H3 v3.3, H5):
/// a certain paradox is `paradox`, so P and F; W beside a hole that adds,
/// with none, is `unknown`, so the pre-hole header, `none` after the
/// reader's fault (Q37).
pub fn replay<'a>(
    source: &'a Source,
    report: &Report,
    meter: &mut Meter,
) -> Result<Replay<'a>, Exhausted> {
    let positive = positive(source);
    let header = program::expected(source, report);
    let core = !positive && report.light == Light::Open && report.holes.iter().any(Hole::adds);
    let (facts, rules) = program(source, report, core);
    let run = if positive || core {
        Some(evaluate(&facts, &rules, meter)?)
    } else {
        None
    };
    let paradox = run
        .as_ref()
        .is_some_and(|r| certain_paradox(source, report, &r.depth));
    let header = header.or(match (paradox, core) {
        (true, _) => Some(Expected {
            program: Some(program::program(source)),
            facts: Some(program::facts(source)),
        }),
        (false, true) => Some(Expected {
            program: None,
            facts: None,
        }),
        (false, false) => None,
    });
    let lit = match report.light {
        Light::NoHole | Light::Lit => true,
        Light::Open => paradox,
        Light::Dark => false,
    };
    // R5: W's alternating fixpoint over the eval program, where the
    // performance should print it.
    let (w, w_rules) = if !positive && lit {
        let (facts, rules) = program(source, report, false);
        (Some(alternate(&facts, &rules, meter)?), rules)
    } else {
        (None, Vec::new())
    };
    Ok(Replay {
        positive,
        rules,
        run,
        paradox,
        header,
        lit,
        w,
        w_rules,
        shadow: core && !paradox,
    })
}
