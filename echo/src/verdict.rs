//! Certificate replay, slice R6: declarations, the verdict, the record
//! (docs/spec/echo.md §10.12).
//!
//! From the source alone, what Note v3.3.2 §6.7 says the record and the
//! performance's `dark 255` atoms are:
//! - **H1, the reach** of each hole: `A`, what a filler can add to (`*` for
//!   a line that doesn't read), and `D`, what it can remove from; `R⁺` the
//!   forward closure of `A` over the eval program's rules, `R⁻` that of the
//!   removal seed and a paradox's downstream predicates. **The general
//!   removal rule** puts every declared predicate in `R⁺` (all of them when
//!   `R⁺ = *`) or in `U` (the closure of W's undefined atoms' predicates)
//!   in the seed, and its third term every declared predicate a dependency
//!   path with a `not` edge reaches from the seed or a clash group's
//!   predicate, to a fixpoint; a recursive paradox's declared predicate
//!   joins it too.
//! - **H2, the light:** light truths are the run's true atoms with every
//!   removable atom (a seed predicate's, or a clash group's) forced out;
//!   light falsehoods the eval program's queries false in the run whose
//!   predicate is in neither `R⁺` nor `R⁻` (none when `R⁺ = *`); the
//!   shadow `*`, or `R⁺ ∪ R⁻` and every predicate a paradox declares.
//! - **H3, the verdict:** `paradox` when a declaration is violated in the
//!   stable set (every violation is certain outside W beside a hole that
//!   adds, which is R5's `unknown shadow under W`); `unknown` with a table
//!   hole and no light at all; `uncertain` with any hole open (a table
//!   row, an undefined atom); else `clear`.
//! - **H4, the record**, in certificate §3 N2's bytes, with fixpoint §4.1's
//!   findings (one per member whose value differs from the hub's, the hub
//!   the least value; Note §6.5 G2); **H5's `dark 255`** atoms, one per
//!   violated declaration, each with its whole key groups (certificate
//!   §3.1.1 D, E).
//!
//! **Check 7** (certificate §4.1) compares them with the record and the
//! performance: `verdict` (the words bare), `record` (Note §6.5 R2, R3: the
//! canonical text's BLAKE3, multiset difference, never paired), H7's
//! `shadowed` (a claimed light line the shadow covers) and `dark` about
//! `performance` (paired where one slot differs).
//!
//! [`record_text`] is pact's record text P: what R-receipt hashes (§12.5).

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write;

use crate::address::{self, Address, Tau};
use crate::certificate::{Dark, Functional, Performance};
use crate::dark2::{self, Hole, Light, Report};
use crate::interval::{Interval, Side};
use crate::model::{self, Exhausted, Meter, Replay, Rule};
use crate::record::Record as RecordLines;
use crate::source::{self, Record, Source};
use crate::value::{Atom, Value};

/// H3's four words, in the record and the `verdict` interval.
pub const WORDS: [&str; 4] = ["clear", "uncertain", "unknown", "paradox"];

/// A well-formed, non-trivial declaration of the eval program.
struct Decl {
    pred: String,
    keys: Vec<usize>,
    value: usize,
    line: String,
}

/// What R6 derives from a source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derived {
    /// One of [`WORDS`].
    pub word: &'static str,
    /// One canonical declaration line per violated declaration, sorted.
    pub shaped_by: Vec<String>,
    /// `true <k>`'s `k`: the light truths that are intensional.
    pub light_count: usize,
    /// Whether any hole is open: `true >= <k>` (H4).
    pub open: bool,
    /// The detail lines' values, each sorted by printed text bytes (hole
    /// texts in A6's order).
    pub trues: Vec<String>,
    pub undefined: Vec<String>,
    pub falses: Vec<String>,
    pub findings: Vec<String>,
    pub holes: Vec<String>,
    pub shadow: Vec<String>,
    pub basis: Vec<usize>,
    /// The performance's `dark 255` atoms (H5), one per violated
    /// declaration.
    pub dark: Vec<Atom>,
    // What H7's `shadowed` reads.
    star: bool,
    reach: BTreeSet<String>,
    light: BTreeSet<Atom>,
    undefined_atoms: BTreeSet<Atom>,
}

/// Whether `s` reads back as a bare pact name: lowercase first, then
/// lowercase, digits and `_`, and not a keyword (`not`, `requires`; the
/// reader's `plain`, docs/spec/echo.md §10.4).
fn bare(s: &str) -> bool {
    let mut b = s.bytes();
    b.next().is_some_and(|c| c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
        && s != "not"
        && s != "requires"
}

/// An argument in the spelling pact reads back (Note §6.5 R2 at mirror
/// 7f720973; fixpoint §5.0.1 item 6, narrowed; Q61): a `sym` that reads as
/// a bare name prints bare, any other `sym "…"` (`\"`, `\\` escaped); `nat
/// N`, `addr <hex>` and `bytes "<hex>"` always print typed.
pub fn spell(v: &Value) -> String {
    match v {
        Value::Sym(s) if bare(s) => s.clone(),
        other => format!("{other}"),
    }
}

/// An atom in the record's canonical form (Note §6.5 R2): `p`, or `p(a,
/// b)`, each argument [`spell`]ed, so every line reads back to the one
/// atom it names (W4).
pub fn surface(a: &Atom) -> String {
    let mut out = a.pred.clone();
    if a.args.is_empty() {
        return out;
    }
    out.push('(');
    for (i, v) in a.args.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(&spell(v));
    }
    out.push(')');
    out
}

fn texts<'a>(atoms: impl Iterator<Item = &'a Atom>) -> Vec<String> {
    let set: BTreeSet<String> = atoms.map(surface).collect();
    set.into_iter().collect()
}

/// `q` joins when a rule with head `q` has a body literal, positive or
/// under `not`, on a predicate already in (H1's closures).
fn closure(rules: &[Rule<'_>], start: BTreeSet<String>) -> BTreeSet<String> {
    let mut set = start;
    loop {
        let before = set.len();
        for r in rules {
            if r.body.iter().any(|l| set.contains(&l.atom.pred)) {
                set.insert(r.head.pred.clone());
            }
        }
        if set.len() == before {
            return set;
        }
    }
}

/// The predicates reachable from `from` by a dependency path (body to
/// head) with at least one `not` edge (H1 v3.2.6, the third term).
fn through_not(rules: &[Rule<'_>], from: &BTreeSet<String>) -> BTreeSet<String> {
    let mut seen: BTreeSet<(String, bool)> = from.iter().map(|p| (p.clone(), false)).collect();
    loop {
        let before = seen.len();
        for r in rules {
            for l in r.body {
                for flag in [false, true] {
                    if seen.contains(&(l.atom.pred.clone(), flag)) {
                        seen.insert((r.head.pred.clone(), flag || l.negative));
                    }
                }
            }
        }
        if seen.len() == before {
            return seen
                .into_iter()
                .filter(|(_, n)| *n)
                .map(|(p, _)| p)
                .collect();
        }
    }
}

/// Whether `p` depends on itself through the rules (a recursive predicate).
fn recursive(rules: &[Rule<'_>], p: &str) -> bool {
    let next: BTreeSet<String> = rules
        .iter()
        .filter(|r| r.body.iter().any(|l| l.atom.pred == p))
        .map(|r| r.head.pred.clone())
        .collect();
    closure(rules, next).contains(p)
}

/// The eval program's declarations that govern something: well-formed
/// (dark2's holes take the others) and not trivial (H7 v3.2.7).
fn declarations(source: &Source, report: &Report) -> Vec<Decl> {
    let pos = |s: &String| s.parse::<usize>().ok().and_then(|p| p.checked_sub(1));
    let mut out = Vec::new();
    for &i in &report.eval {
        if let Record::Functional { pred, key, value } = &source.lines[i].record {
            let (Some(keys), Some(v)) =
                (key.iter().map(pos).collect::<Option<Vec<_>>>(), pos(value))
            else {
                // coverage: skip(unreachable: dark2::report keeps a declaration in the eval program only when every position reads as a number from 1 to the arity)
                continue;
            };
            if keys.contains(&v) {
                continue;
            }
            out.push(Decl {
                pred: pred.clone(),
                keys,
                value: v,
                line: format!("functional {pred}({}) -> {value}", key.join(", ")),
            });
        }
    }
    out
}

/// A declaration's violated key groups in `stable`: key → every atom with
/// that key, where the atoms carry at least two values.
fn violated<'a>(d: &Decl, stable: &'a BTreeSet<Atom>) -> BTreeMap<Vec<&'a Value>, Vec<&'a Atom>> {
    let mut groups: BTreeMap<Vec<&Value>, Vec<&Atom>> = BTreeMap::new();
    for a in stable.iter().filter(|a| a.pred == d.pred) {
        let k: Option<Vec<&Value>> = d.keys.iter().map(|&p| a.args.get(p)).collect();
        if let (Some(k), Some(_)) = (k, a.args.get(d.value)) {
            groups.entry(k).or_default().push(a);
        }
    }
    groups.retain(|_, atoms| {
        let values: BTreeSet<&Value> = atoms.iter().map(|a| &a.args[d.value]).collect();
        values.len() > 1
    });
    groups
}

/// The total-dark record (H3 `unknown`, H4): no counts, no atom lines.
fn unknown(report: &Report) -> Derived {
    Derived {
        word: "unknown",
        shaped_by: Vec::new(),
        light_count: 0,
        open: true,
        trues: Vec::new(),
        undefined: Vec::new(),
        falses: Vec::new(),
        findings: Vec::new(),
        holes: report.holes.iter().map(Hole::text).collect(),
        shadow: Vec::new(),
        basis: report.basis.clone(),
        dark: Vec::new(),
        star: true,
        reach: BTreeSet::new(),
        light: BTreeSet::new(),
        undefined_atoms: BTreeSet::new(),
    }
}

/// Derive the verdict, the record and the `dark 255` atoms of `source`.
/// `Ok(None)` where echo has no method yet (docs/spec/echo.md §10.12): W
/// beside a hole that adds (R5's `unknown shadow under W`, or H3 v3.3's
/// reduced paradox form). The forced run, positive or W's (Q66), is
/// charged to `meter`.
pub fn derive<'a>(
    source: &'a Source,
    report: &Report,
    r4: &Replay<'_>,
    meter: &mut Meter,
) -> Result<Option<Derived>, Exhausted> {
    if report.light == Light::Dark {
        return Ok(Some(unknown(report)));
    }
    // The run: the true set and W's undefined atoms.
    let (truth, undef): (BTreeSet<Atom>, BTreeSet<Atom>) = match (&r4.run, &r4.w) {
        (Some(run), _) if r4.positive => (run.depth.keys().cloned().collect(), BTreeSet::new()),
        (_, Some(w)) => {
            let under: BTreeSet<Atom> = w.under.depth.keys().cloned().collect();
            let over = w.over.depth.keys().filter(|a| !under.contains(*a)).cloned();
            (under.clone(), over.collect())
        }
        _ => return Ok(None),
    };
    let (facts, rules) = model::program(source, report, false);
    let intensional: BTreeSet<&str> = rules.iter().map(|r| r.head.pred.as_str()).collect();

    // H1: every hole's A and D. D(#) and D(declaration p) are the
    // predicates used with arity >= 2 in a line that read: "the same set H1
    // counts arities over", the facts and the rules (G7; a query's arity is
    // checked against theirs, `arity L:1`), so p8's `query p(a, b)` leaves
    // `p(a)` light.
    let mut arity: BTreeMap<&str, BTreeSet<usize>> = BTreeMap::new();
    for l in &source.lines {
        let mut note = |p: &'a str, n: usize| {
            arity.entry(p).or_default().insert(n);
        };
        match &l.record {
            Record::Rule { head, body, .. } => {
                note(&head.pred, head.args.len());
                for b in body {
                    note(&b.atom.pred, b.atom.args.len());
                }
            }
            Record::Fact(a) => note(&a.pred, a.args.len()),
            Record::Query(_) | Record::Functional { .. } => {}
        }
    }
    let wide = |p: &str| arity.get(p).is_some_and(|a| a.iter().any(|&n| n >= 2));
    let rules_with = |want: &dyn Fn(&source::Pattern, &[source::Literal], &str) -> bool| {
        source
            .lines
            .iter()
            .filter_map(|l| match &l.record {
                Record::Rule { id, head, body } if want(head, body, id) => Some(head.pred.clone()),
                _ => None,
            })
            .collect::<Vec<String>>()
    };
    let mut star = false;
    let mut a: BTreeSet<String> = BTreeSet::new();
    let mut d: BTreeSet<String> = BTreeSet::new();
    for h in &report.holes {
        match h {
            Hole::Unread(_) => {
                star = true;
                d.extend(arity.keys().filter(|p| wide(p)).map(|p| String::from(*p)));
            }
            Hole::Repeat(line) => {
                let id = source.lines.iter().find_map(|l| match &l.record {
                    Record::Rule { id, .. } if l.line == *line => Some(id.clone()),
                    _ => None,
                });
                a.extend(rules_with(&|_, _, i| Some(i) == id.as_deref()));
            }
            Hole::QueryArity(_) => {}
            Hole::Arity(p) => {
                a.insert(p.clone());
                a.extend(rules_with(&|h, b, _| {
                    h.pred == *p || b.iter().any(|l| l.atom.pred == *p)
                }));
            }
            Hole::Safety { rule, .. } => a.extend(rules_with(&|_, _, i| i == rule)),
            Hole::Declaration { pred, .. } => {
                if wide(pred) {
                    d.insert(pred.clone());
                }
            }
        }
    }
    let plus = if star {
        BTreeSet::new()
    } else {
        closure(&rules, a)
    };

    // Paradoxes: violated in the stable set (H3 v3.3), every one certain
    // here (W beside a hole that adds never reaches this point).
    let decls = declarations(source, report);
    let declared: BTreeSet<String> = decls.iter().map(|d| d.pred.clone()).collect();
    let mut group_atoms: BTreeSet<Atom> = BTreeSet::new();
    let mut paradox: BTreeSet<String> = BTreeSet::new();
    let mut shaped_by: BTreeSet<String> = BTreeSet::new();
    let mut findings: BTreeSet<String> = BTreeSet::new();
    let mut dark: Vec<Atom> = Vec::new();
    for decl in &decls {
        let groups = violated(decl, &truth);
        if groups.is_empty() {
            continue;
        }
        paradox.insert(decl.pred.clone());
        shaped_by.insert(decl.line.clone());
        let mut members: BTreeSet<Address> = BTreeSet::new();
        for (key, atoms) in &groups {
            // Keys and values in R2's spelling (Q61); the hub the least
            // value by that text's bytes.
            let key: Vec<String> = key.iter().map(|v| spell(v)).collect();
            let values: BTreeSet<String> = atoms
                .iter()
                .map(|a| spell(&a.args[decl.value]))
                .collect();
            let mut values = values.into_iter();
            let hub = values.next().unwrap_or_default();
            for other in values {
                findings.insert(format!(
                    "functional {} key({}) {hub} {other}",
                    decl.pred,
                    key.join(", ")
                ));
            }
            for a in atoms {
                group_atoms.insert((*a).clone());
                members.insert(address::atom(&Tau::pact_fact(), a));
            }
        }
        let mut args = Vec::from([Value::Nat(255), Value::Sym(decl.line.clone())]);
        args.extend(members.into_iter().map(Value::Addr));
        dark.push(Atom {
            pred: "dark".into(),
            args,
        });
    }

    // The removal seed: H1's D rows, the general rule (declared predicates
    // in R⁺ or U), its third term, and a recursive paradox's predicate.
    let undefined_preds: BTreeSet<String> = undef.iter().map(|a| a.pred.clone()).collect();
    let u = closure(&rules, undefined_preds);
    let mut seed = d;
    seed.extend(
        declared
            .iter()
            .filter(|p| star || plus.contains(*p) || u.contains(*p))
            .cloned(),
    );
    seed.extend(paradox.iter().filter(|p| recursive(&rules, p)).cloned());
    loop {
        let from: BTreeSet<String> = seed.union(&paradox).cloned().collect();
        let joined: Vec<String> = through_not(&rules, &from)
            .into_iter()
            .filter(|p| declared.contains(p) && !seed.contains(p))
            .collect();
        if joined.is_empty() {
            break;
        }
        seed.extend(joined);
    }
    let downstream: BTreeSet<String> = rules
        .iter()
        .filter(|r| r.body.iter().any(|l| paradox.contains(&l.atom.pred)))
        .map(|r| r.head.pred.clone())
        .collect();
    let minus = closure(&rules, seed.union(&downstream).cloned().collect());

    // H2: the light truths.
    let removable = |x: &Atom| seed.contains(&x.pred) || group_atoms.contains(x);
    let light: BTreeSet<Atom> = if seed.is_empty() && group_atoms.is_empty() {
        truth.clone()
    } else {
        let forced = if r4.positive {
            model::forced(&facts, &rules, &removable, meter)?
        } else {
            // W (Q66): the removable atoms the run had, given to each
            // over-run; intersected with the true set as a positive run's
            // light is (Q70).
            let seeds: BTreeSet<Atom> = truth
                .iter()
                .chain(undef.iter())
                .filter(|x| removable(x))
                .cloned()
                .collect();
            model::forced_w(&facts, &rules, &removable, &seeds, meter)?
        };
        forced
            .depth
            .into_keys()
            .filter(|x| truth.contains(x))
            .collect()
    };
    let queries: BTreeSet<&Atom> = report
        .eval
        .iter()
        .filter_map(|&i| match &source.lines[i].record {
            Record::Query(q) => Some(q),
            _ => None,
        })
        .collect();
    let falses: Vec<&Atom> = if star {
        Vec::new()
    } else {
        queries
            .into_iter()
            .filter(|q| !truth.contains(*q) && !undef.contains(*q))
            .filter(|q| !plus.contains(&q.pred) && !minus.contains(&q.pred))
            .collect()
    };
    let shadow: Vec<String> = if star {
        Vec::from([String::from("*")])
    } else {
        let all: BTreeSet<String> = plus.union(&minus).chain(paradox.iter()).cloned().collect();
        all.into_iter().collect()
    };

    let holes = !report.holes.is_empty();
    let word = if !paradox.is_empty() {
        "paradox"
    } else if holes && light.is_empty() && falses.is_empty() {
        return Ok(Some(unknown(report)));
    } else if holes || !undef.is_empty() {
        "uncertain"
    } else {
        "clear"
    };
    let trues: Vec<&Atom> = light
        .iter()
        .filter(|x| intensional.contains(x.pred.as_str()))
        .collect();
    let (true_texts, undefined, falses) = (
        texts(trues.iter().copied()),
        texts(undef.iter()),
        texts(falses.into_iter()),
    );
    // H7's shadow (Q60, mirror 2650790f): R⁺, R⁻, and every predicate a
    // paradox declares (H2's shadow, v3.1.1).
    let mut reach = plus;
    reach.extend(minus);
    reach.extend(paradox.iter().cloned());
    Ok(Some(Derived {
        word,
        shaped_by: shaped_by.into_iter().collect(),
        light_count: trues.len(),
        open: holes || !undef.is_empty() || !paradox.is_empty(),
        trues: true_texts,
        undefined,
        falses,
        findings: findings.into_iter().collect(),
        holes: report.holes.iter().map(Hole::text).collect(),
        shadow,
        basis: report.basis.clone(),
        dark,
        star,
        reach,
        light,
        undefined_atoms: undef,
    }))
}

impl Derived {
    /// The record's lines as canonical text (Note §6.5 R2: the key, one
    /// space, the value), the ones the `record` kind compares (R3, and H4's
    /// `shadow`), in print order but for `hole` lines (R2's `hole` kind).
    fn compared(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.shaped_by.is_empty() {
            out.push(String::from("shaped_by none"));
        }
        for s in &self.shaped_by {
            out.push(format!("shaped_by {s}"));
        }
        if self.word != "unknown" {
            let at_least = if self.open { ">= " } else { "" };
            out.push(format!("true {at_least}{}", self.light_count));
            out.push(format!("undefined {}", self.undefined.len()));
            out.push(format!("findings {}", self.findings.len()));
            for (key, values) in [
                ("true", &self.trues),
                ("undefined", &self.undefined),
                ("false", &self.falses),
                ("finding", &self.findings),
            ] {
                for v in values {
                    out.push(format!("{key} {v}"));
                }
            }
        }
        for s in &self.shadow {
            out.push(format!("shadow {s}"));
        }
        if let Some(b) = dark2::basis_text(&self.basis) {
            out.push(format!("basis {b}"));
        }
        out
    }

    /// The record's bytes (certificate §3 N2; H4): 12-column keys, the
    /// header, one blank line iff a detail line follows, then the details;
    /// every `hole` line with no said text (`#` alone).
    pub fn print(&self, file: &str) -> String {
        let mut out = String::new();
        let line = |out: &mut String, key: &str, value: &str| {
            let _ = writeln!(out, "{key:<12}{value}");
        };
        line(&mut out, "verdict", self.word);
        let mut quoted = String::from("\"");
        for c in file.chars() {
            match c {
                '"' => quoted.push_str("\\\""),
                '\\' => quoted.push_str("\\\\"),
                c => quoted.push(c),
            }
        }
        quoted.push('"');
        line(&mut out, "file", &quoted);
        let mut details = String::new();
        let mut header = String::new();
        for l in self.compared() {
            let (key, value) = l.split_once(' ').unwrap_or((&l, ""));
            let detail = !matches!(key, "shaped_by")
                && !(matches!(key, "true" | "undefined" | "findings")
                    && (value.starts_with(">=") || value.bytes().all(|b| b.is_ascii_digit())));
            if key == "basis" || key == "shadow" {
                continue;
            }
            line(if detail { &mut details } else { &mut header }, key, value);
        }
        for h in &self.holes {
            line(&mut details, "hole", &format!("{h} #"));
        }
        for s in &self.shadow {
            line(&mut details, "shadow", s);
        }
        if let Some(b) = dark2::basis_text(&self.basis) {
            line(&mut details, "basis", &b);
        }
        out.push_str(&header);
        if !details.is_empty() {
            out.push('\n');
            out.push_str(&details);
        }
        out
    }
}

/// pact's record text P for `source` under the `file` label (certificate
/// §3 N2; Note §6.7 H4): what R-receipt hashes (Mara's R). `None` where R6
/// has no method yet, or the budget ran out.
pub fn record_text(source: &[u8], file: &str) -> Option<String> {
    let source = source::read(source);
    let report = dark2::report(&source);
    let mut meter = Meter::new(crate::replay::BUDGET);
    let r4 = model::replay(&source, &report, &mut meter).ok()?;
    if r4.shadow {
        return None;
    }
    derive(&source, &report, &r4, &mut meter)
        .ok()?
        .map(|d| d.print(file))
}

/// A claimed record line's canonical text (Note §6.5 R2): the key, one
/// space, the value without padding or trailing spaces; a count in decimal
/// without leading zeros, an atom in the canonical atom form.
fn canonical(key: &str, value: &[u8]) -> String {
    let v = String::from_utf8_lossy(value);
    let v = v.trim_end_matches(' ');
    let count = |s: &str| {
        s.parse::<u64>()
            .ok()
            .filter(|_| s.bytes().all(|b| b.is_ascii_digit()))
    };
    let value = match key {
        "true" | "undefined" | "findings" if count(v).is_some() => {
            format!("{}", count(v).unwrap_or(0))
        }
        "true" if v.strip_prefix(">= ").and_then(count).is_some() => {
            format!(">= {}", v.strip_prefix(">= ").and_then(count).unwrap_or(0))
        }
        "true" | "undefined" | "false" => atom(v).map_or_else(|| v.into(), |a| surface(&a)),
        _ => v.into(),
    };
    format!("{key} {value}")
}

fn atom(text: &str) -> Option<Atom> {
    let src = source::read(format!("fact {text}\n").as_bytes());
    match (src.lines.as_slice(), src.unread.is_empty()) {
        ([l], true) => match &l.record {
            Record::Fact(a) => Some(a.clone()),
            // coverage: skip(unreachable: one line that reads and begins `fact ` is a fact)
            _ => None,
        },
        _ => None,
    }
}

/// `unread <runs>` back to its line numbers; `None` if it doesn't read.
fn basis_lines(text: &str) -> Option<Vec<usize>> {
    let runs = text.strip_prefix("basis unread ")?;
    let mut out = Vec::new();
    for run in runs.split(", ") {
        match run.split_once('-') {
            Some((a, b)) => out.extend(a.parse::<usize>().ok()?..=b.parse::<usize>().ok()?),
            None => out.push(run.parse().ok()?),
        }
    }
    Some(out)
}

/// A compared line's address: BLAKE3 of its canonical text; the `basis`
/// line's, the score's `basis(nat …)` atom at `@song/interval` (R2).
fn line_address(text: &str) -> Address {
    match basis_lines(text) {
        Some(lines) => address::atom(&Tau::song_interval(), &dark2::basis_atom(&lines)),
        None => address::hash(text.as_bytes()),
    }
}

/// The keys the `record` kind compares: Note §6.5 R3's, and `shadow`, which
/// H4 names among them ("every other line as §6.5 R2's canonical text
/// (`true >= 3`, `shadow *`)"; docs/spec/echo.md Q62).
const COMPARED: [&str; 8] = [
    "shadow",
    "shaped_by",
    "true",
    "undefined",
    "findings",
    "false",
    "finding",
    "basis",
];

/// Lines or atoms keyed by address.
type Keyed<T> = Vec<(Address, T)>;

/// Multiset difference by address: the claimed-only and the derived-only.
fn difference<T: Clone>(
    claimed: &[(Address, T)],
    derived: &[(Address, T)],
) -> (Keyed<T>, Keyed<T>) {
    let mut left: Vec<Option<&(Address, T)>> = derived.iter().map(Some).collect();
    let mut only_c = Vec::new();
    for c in claimed {
        match left.iter_mut().find(|d| d.is_some_and(|d| d.0 == c.0)) {
            Some(slot) => *slot = None,
            None => only_c.push(c.clone()),
        }
    }
    let only_d = left.into_iter().flatten().cloned().collect();
    (only_c, only_d)
}

/// The canonical text of a `functional` line (certificate §3.1.1 B, G).
fn decl_line(f: &Functional) -> String {
    let keys: Vec<String> = f.key.iter().map(|k| format!("{k}")).collect();
    format!("functional {}({}) -> {}", f.pred, keys.join(", "), f.value)
}

/// The performance's claimed `dark 255` atoms: one per `dark 255` line,
/// with the `violating` atoms that name it (the short form names the one
/// declaration when exactly one `dark 255` line exists, N1).
fn claimed_dark(performance: &Performance) -> Vec<Atom> {
    let declined: Vec<&Functional> = performance
        .dark
        .iter()
        .filter_map(|(d, _)| match d {
            Dark::Declined(f) => Some(f),
            _ => None,
        })
        .collect();
    declined
        .iter()
        .map(|f| {
            let members: BTreeSet<Address> = performance
                .violating
                .iter()
                .filter(|v| match &v.by {
                    Some(by) => by == *f,
                    None => declined.len() == 1,
                })
                .map(|v| address::atom(&Tau::pact_fact(), &v.atom))
                .collect();
            let mut args = Vec::from([Value::Nat(255), Value::Sym(decl_line(f))]);
            args.extend(members.into_iter().map(Value::Addr));
            Atom {
                pred: "dark".into(),
                args,
            }
        })
        .collect()
}

/// Check 7 (certificate §4.1): the derived verdict, record and `dark 255`
/// atoms against the record and the performance. Every interval R6 owns.
pub fn judge(derived: &Derived, record: &RecordLines, performance: &Performance) -> Vec<Interval> {
    let mut out = Vec::new();
    // `verdict`: the words bare (Note §6.2, Taut O9).
    for l in record.lines.iter().filter(|l| l.key == "verdict") {
        let claimed = WORDS.iter().find(|w| w.as_bytes() == l.value.as_slice());
        if let Some(c) = claimed.filter(|c| **c != derived.word) {
            out.push(Interval::verdict(
                "verdict",
                Side::Word(c),
                Side::Word(derived.word),
                "none",
            ));
        }
    }
    // `record` and `shadowed` (R2, R3, H7).
    let claimed: Vec<(Address, String)> = record
        .lines
        .iter()
        .filter(|l| COMPARED.contains(&l.key))
        .map(|l| {
            let t = canonical(l.key, &l.value);
            (line_address(&t), t)
        })
        .collect();
    let mine: Vec<(Address, String)> = derived
        .compared()
        .into_iter()
        .map(|t| (line_address(&t), t))
        .collect();
    let (only_c, only_d) = difference(&claimed, &mine);
    for (addr, text) in only_c {
        let kind = if derived.shades(&text) {
            ("shadowed", "record")
        } else {
            ("record", "none")
        };
        out.push(Interval::verdict(
            kind.0,
            Side::Addr(addr),
            Side::None,
            kind.1,
        ));
    }
    for (addr, _) in only_d {
        out.push(Interval::verdict(
            "record",
            Side::None,
            Side::Addr(addr),
            "none",
        ));
    }
    // `dark` at 255, about the performance: paired where one slot differs.
    let tau = Tau::mirror_certificate();
    let at = |a: &Atom| (address::atom(&tau, a), ());
    let claimed: Vec<(Address, ())> = claimed_dark(performance).iter().map(at).collect();
    let mine: Vec<(Address, ())> = derived.dark.iter().map(at).collect();
    let (only_c, only_d) = difference(&claimed, &mine);
    if let ([(c, _)], [(d, _)]) = (only_c.as_slice(), only_d.as_slice()) {
        out.push(Interval::verdict(
            "dark",
            Side::Addr(*c),
            Side::Addr(*d),
            "performance",
        ));
    } else {
        for (c, _) in only_c {
            out.push(Interval::verdict(
                "dark",
                Side::Addr(c),
                Side::None,
                "performance",
            ));
        }
        for (d, _) in only_d {
            out.push(Interval::verdict(
                "dark",
                Side::None,
                Side::Addr(d),
                "performance",
            ));
        }
    }
    out
}

impl Derived {
    /// H7: a claimed light line the shadow covers. A `true <atom>` that
    /// isn't a light truth, on a predicate in `R⁺` (or `R⁺ = *`), `R⁻` or
    /// declared by a paradox (Q60), or one of W's undefined atoms; a `false <atom>` on such a predicate;
    /// an exact `true <k>` while a hole is open.
    fn shades(&self, text: &str) -> bool {
        let Some((key, value)) = text.split_once(' ') else {
            // coverage: skip(unreachable: every canonical text is a key, one space, a value)
            return false;
        };
        let reached = |a: &Atom| self.star || self.reach.contains(&a.pred);
        match key {
            "true" if value.bytes().all(|b| b.is_ascii_digit()) => self.open,
            "true" => atom(value).is_some_and(|a| {
                (!self.light.contains(&a) && reached(&a)) || self.undefined_atoms.contains(&a)
            }),
            "false" => atom(value).is_some_and(|a| reached(&a)),
            _ => false,
        }
    }
}
