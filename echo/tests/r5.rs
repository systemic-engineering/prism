//! Certificate replay, slice R5: W, the alternating fixpoint
//! (docs/spec/echo.md §10.10).
//!
//! echo runs W itself, from certificate §1, §2.3, §3.1 and §3.1.1 H: γ(S)
//! is the least model of the eval program's rules whose negated atoms are
//! all outside S, from its facts; `under₀ = F`, `over_k = γ(under_k)`,
//! `under_{k+1} = γ(over_k)`, ending at the first `under` equal to the one
//! before. True atoms take their layers and first-tick derivations from the
//! final under-run (context `over_K`), undefined atoms from the final
//! over-run (context `under_K`), whose layers carry the whole run. Check 6
//! judges every transition from the start; checks 3, 4, 5 and 8 judge each
//! run's layers and derivations. What R5 agrees with answers `unknown
//! unreplayed verdict`.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use echo::address::{self, Address, Tau};
use echo::dark2;
use echo::model::{self, Meter, Positive, WellFounded};
use echo::replay::{self, Answer, Inputs, Verdict, BUDGET};
use echo::source;
use echo::value::{Atom, Value};

fn data(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/spec/echo-vectors/mirror")
        .join(rel)
}

fn read(rel: &str) -> Vec<u8> {
    fs::read(data(rel)).expect(rel)
}

fn text(rel: &str) -> String {
    String::from_utf8(read(rel)).expect("utf-8")
}

fn hex(a: &Address) -> String {
    a.iter().map(|b| format!("{b:02x}")).collect()
}

/// A vector file's field: the rest of the first line with that key.
fn field(rel: &str, key: &str) -> String {
    text(rel)
        .lines()
        .find_map(|l| {
            l.strip_prefix(key)
                .filter(|r| r.starts_with(' '))
                .map(|r| r.trim().to_string())
        })
        .expect(key)
}

struct Triple {
    source: Vec<u8>,
    certificate: Vec<u8>,
    record: Vec<u8>,
}

fn fixture(name: &str) -> Triple {
    let expect = text(&format!("fixtures/{name}/expect"));
    let path = |key: &str, default: &str| -> String {
        let given = expect
            .lines()
            .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(' ')))
            .map(str::trim);
        match given {
            Some(p) if p.starts_with("../../vectors/") => p["../../vectors/".len()..].to_string(),
            Some(p) => format!("fixtures/{name}/{p}"),
            None => format!("fixtures/{name}/{default}"),
        }
    };
    Triple {
        source: read(&path("source", "source.pact")),
        certificate: read(&path("certificate", "certificate")),
        record: read(&path("record", "record")),
    }
}

fn run_with(t: &Triple, budget: u64) -> Answer {
    replay::replay(
        &Inputs {
            source: Some(&t.source),
            certificate: Some(&t.certificate),
            record: Some(&t.record),
            score: None,
        },
        budget,
    )
}

fn run(t: &Triple) -> Answer {
    run_with(t, BUDGET)
}

fn lines(a: &Answer) -> Vec<String> {
    a.print().lines().map(str::to_string).collect()
}

const NEXT: &str = "unknown unreplayed budget";

fn atom(text: &str) -> Atom {
    let src = source::read(format!("fact {text}\n").as_bytes());
    match &src.lines[0].record {
        source::Record::Fact(a) => a.clone(),
        other => panic!("not a fact: {other:?}"),
    }
}

fn fact_addr(text: &str) -> String {
    hex(&address::atom(&Tau::pact_fact(), &atom(text)))
}

/// A fact set's address, `M`'s formula (certificate §3.1 contexts).
fn set(atoms: &[&str]) -> String {
    let tau = Tau::pact_fact();
    let mut m: Vec<Address> = atoms
        .iter()
        .map(|a| address::atom(&tau, &atom(a)))
        .collect();
    m.sort();
    hex(&address::fragment(&tau, "model", &m))
}

fn noted_source(nn: &str) -> Vec<u8> {
    let note = field(&format!("{nn}a-program.vector"), "note");
    let records = note.strip_prefix("source: ").expect("a source note");
    records
        .split(" | ")
        .map(|r| format!("{r}\n"))
        .collect::<String>()
        .into_bytes()
}

/// echo's W run of a source's eval program, and what it charged.
fn w_run(src: &[u8]) -> (WellFounded, u64) {
    let s = source::read(src);
    assert!(!model::positive(&s));
    let report = dark2::report(&s);
    let mut meter = Meter::new(u64::MAX);
    let (facts, rules) = model::program(&s, &report, false);
    let wf = model::alternate(&facts, &rules, &mut meter).expect("no budget");
    (wf, meter.spent())
}

// --------------------------------------------- the runs, from Taut's data

fn ticks(run: &Positive, label: &str) -> Vec<Address> {
    let tau = Tau::mirror_certificate();
    let fact = Tau::pact_fact();
    match run.top() {
        None => Vec::new(),
        Some(top) => (0..=top)
            .map(|t| {
                let mut atoms: Vec<Address> = run
                    .depth
                    .iter()
                    .filter(|(_, d)| **d == t)
                    .map(|(a, _)| address::atom(&fact, a))
                    .collect();
                atoms.sort();
                address::fragment(&tau, label, &atoms)
            })
            .collect(),
    }
}

/// `layers` under W: the under-ticks, then the over-ticks (§3.1).
fn layers(wf: &WellFounded) -> Address {
    let mut all = ticks(&wf.under, "under");
    all.extend(ticks(&wf.over, "over"));
    address::fragment(&Tau::mirror_certificate(), "layers", &all)
}

/// `derivations` under W: the true heads' from the under-run, the
/// undefined heads' from the over-run (§3.1).
fn derivations(src: &[u8], wf: &WellFounded) -> Address {
    let s = source::read(src);
    let report = dark2::report(&s);
    let (_, rules) = model::program(&s, &report, false);
    let tau = Tau::mirror_certificate();
    let fact = Tau::pact_fact();
    let undefined = wf
        .over
        .derivations
        .iter()
        .filter(|i| !wf.under.depth.contains_key(&i.head));
    let mut atoms: Vec<Address> = wf
        .under
        .derivations
        .iter()
        .chain(undefined)
        .map(|i| {
            let mut args = vec![
                Value::Addr(address::atom(&fact, &i.head)),
                Value::Sym(rules[i.rule].id.to_string()),
            ];
            args.extend(
                i.premises
                    .iter()
                    .map(|p| Value::Addr(address::atom(&fact, p))),
            );
            address::atom(
                &tau,
                &Atom {
                    pred: "derive".into(),
                    args,
                },
            )
        })
        .collect();
    atoms.sort();
    address::fragment(&tau, "derivations", &atoms)
}

/// `contexts`: the whole sequence, in sequence order (§3.1, §3.1.1 H).
fn contexts(wf: &WellFounded) -> Address {
    let tau = Tau::pact_fact();
    let children: Vec<Address> = wf
        .contexts
        .iter()
        .map(|c| {
            let mut m: Vec<Address> = c.iter().map(|a| address::atom(&tau, a)).collect();
            m.sort();
            address::fragment(&tau, "model", &m)
        })
        .collect();
    address::fragment(&Tau::mirror_certificate(), "contexts", &children)
}

/// Taut's W certificates (23, 30, 88, 94, 95, 97): echo's own alternating
/// fixpoint over each source's eval program gives his `NNc` (the true
/// set's address), `NNd` (under- then over-layers), `NNe` (derivations)
/// and `NNf` (the whole context sequence) digests.
#[test]
fn the_w_runs_are_taut_s() {
    let mut checked = 0;
    for nn in ["23", "30", "88", "94", "95", "97"] {
        let src = noted_source(nn);
        let (wf, _) = w_run(&src);
        let digest = |v: &str| field(&format!("{nn}{v}.vector"), "blake3");
        assert_eq!(hex(&wf.under.model()), digest("c-result-model"), "{nn}c");
        assert_eq!(hex(&layers(&wf)), digest("d-layers"), "{nn}d");
        assert_eq!(
            hex(&derivations(&src, &wf)),
            digest("e-derivations"),
            "{nn}e"
        );
        assert_eq!(hex(&contexts(&wf)), digest("f-contexts"), "{nn}f");
        checked += 1;
    }
    assert_eq!(checked, 6);
}

/// §3.1.1 H: the sequence is `under₀, over₀, …, over_K, under_{K+1}` with
/// `under_{K+1} = under_K`, so `2K + 3` contexts: five for vector 04 (23),
/// three where `under₁ = under₀` (pos-v03).
#[test]
fn the_sequence_ends_at_the_first_repeated_under() {
    let (wf, _) = w_run(&read("23-source.pact-text"));
    assert_eq!(wf.contexts.len(), 5);
    assert_eq!(wf.contexts[4], wf.contexts[2]);
    let (wf, _) = w_run(&fixture("pos-v03").source);
    assert_eq!(wf.contexts.len(), 3);
    assert_eq!(wf.contexts[2], wf.contexts[0]);
}

/// The W Notes (Note §2.1): `negs` is the set of the instance's ground
/// negated atoms. pos-v04's score lists the four Notes of vector 04 as
/// `note <head> <rule> <negs> <premise …>`: `r` in the under-run, `p`, `q`
/// and `t` in the over-run. echo's derivations give each field.
#[test]
fn the_w_notes_are_pos_v04_s_score() {
    let f = fixture("pos-v04");
    let (wf, _) = w_run(&f.source);
    let s = source::read(&f.source);
    let report = dark2::report(&s);
    let (_, rules) = model::program(&s, &report, false);
    let fact = Tau::pact_fact();
    let undefined = wf
        .over
        .derivations
        .iter()
        .filter(|i| !wf.under.depth.contains_key(&i.head));
    let mut mine: Vec<String> = wf
        .under
        .derivations
        .iter()
        .chain(undefined)
        .map(|i| {
            let rule = address::atom(
                &Tau::pact_program(),
                &Atom {
                    pred: "rule".into(),
                    args: vec![Value::Sym(rules[i.rule].line.clone())],
                },
            );
            let mut negs: Vec<Address> = i.negs.iter().map(|a| address::atom(&fact, a)).collect();
            negs.sort();
            let mut l = format!(
                "note         {} {} {}",
                hex(&address::atom(&fact, &i.head)),
                hex(&rule),
                hex(&address::fragment(&fact, "negs", &negs))
            );
            for p in &i.premises {
                l.push(' ');
                l.push_str(&hex(&address::atom(&fact, p)));
            }
            l
        })
        .collect();
    mine.sort();
    let mut score: Vec<String> = text("fixtures/pos-v04/score")
        .lines()
        .filter(|l| l.starts_with("note "))
        .map(str::to_string)
        .collect();
    score.sort();
    assert_eq!(mine, score);
}

// ------------------------------------------------------------- fixtures

fn structure(kind: &str, left: &str, right: &str, run: &str, tick: u64) -> String {
    format!("interval structure {kind} {left} {right} about none at {run} {tick} by 1")
}

fn context(left: &str, right: &str, index: u64) -> String {
    format!("interval structure context {left} {right} about none at none {index} by 1")
}

/// The `derive` atom a `derive` line prints (certificate §3.1:
/// `derive(addr head, sym rule-id, addr p₁, …)`, the positive premises in
/// body order, at `@mirror/certificate`; head and premises at the store's
/// τ): what `missing` and `extra` name (Note §6.2 at mirror `928de53c`;
/// Q50, Q41).
fn derive_atom(head: &str, rule: &str, premises: &[&str]) -> String {
    let fact = Tau::pact_fact();
    let mut args = vec![
        Value::Addr(address::atom(&fact, &atom(head))),
        Value::Sym(rule.into()),
    ];
    args.extend(
        premises
            .iter()
            .map(|p| Value::Addr(address::atom(&fact, &atom(p)))),
    );
    hex(&address::atom(
        &Tau::mirror_certificate(),
        &Atom {
            pred: "derive".into(),
            args,
        },
    ))
}

/// CT-A1 (Seam's checker audit case 1): a stable model `{q, r}` with a
/// period-2 witness. Check 6 holds the claimed sequence against echo's
/// own, recomputed from the start, index by index (Q49): `over₀`, `under₁`,
/// `over₁` and `under₂` (each claimed `[q & r]`) differ from `[p & q & r &
/// t]`, `[r]`, `[p & q & r & t]`, `[r]`, at sequence indices 1 to 4. The
/// runs are judged against echo's own: `q` is no
/// true atom (`stray` at under 1); the over-run's `p` and `t` are
/// unlayered; the undefined atoms' over-derivations are missing.
#[test]
fn ct_a1_is_refused_for_its_context() {
    let a = run(&fixture("ct-a1-stable-model-witness"));
    let mut want = vec![
        context(&set(&["q", "r"]), &set(&["p", "q", "r", "t"]), 1),
        context(&set(&["q", "r"]), &set(&["r"]), 2),
        context(&set(&["q", "r"]), &set(&["p", "q", "r", "t"]), 3),
        context(&set(&["q", "r"]), &set(&["r"]), 4),
        structure("stray", &fact_addr("q"), "none", "under", 1),
        structure("unlayered", "none", &fact_addr("p"), "over", 1),
        structure("unlayered", "none", &fact_addr("t"), "over", 2),
        structure("missing", "none", &derive_atom("p", "p", &[]), "over", 1),
        structure("missing", "none", &derive_atom("q", "q", &[]), "over", 1),
        structure("missing", "none", &derive_atom("t", "t", &["p"]), "over", 2),
    ];
    want.sort();
    // R5's ten lines; R6 adds its record's (a stable model claimed as the
    // well-founded one: `clear`, `q` and `r` true), r6.rs's.
    assert_eq!(lines(&a)[0], "dissonant 19");
    let structure: Vec<String> = lines(&a)[3..]
        .iter()
        .filter(|l| l.starts_with("interval structure "))
        .cloned()
        .collect();
    assert_eq!(structure, want);
    assert_eq!(a.exit(), 1);
}

/// The W fixtures that ring in the tune agree with R5 (pos-v03, pos-v04,
/// taut-23, typed-corpus-unheard), and so does vector 28 (`mirror pact
/// eval --explain` on corpus 04, its stdout split at byte 194, M1).
#[test]
fn the_correct_w_performances_agree() {
    for name in ["pos-v03", "pos-v04", "taut-23"] {
        assert_eq!(lines(&run(&fixture(name)))[0], NEXT, "{name}");
    }
    // R6 prints typed-corpus-unheard's `bytes` arguments in pact's
    // spelling (Q61, Note §6.5 R2 at mirror 7f720973), and agrees.
    assert_eq!(lines(&run(&fixture("typed-corpus-unheard")))[0], NEXT);
    let all = read("28-stdout-w.stdout");
    let at: usize = field("28-stdout-w.split", "split_at").parse().expect("at");
    let t = Triple {
        source: read("23-source.pact-text"),
        certificate: all[at..].to_vec(),
        record: all[..at].to_vec(),
    };
    let a = run(&t);
    assert_eq!(lines(&a)[0], NEXT);
    let b3 = |k: &str| field("28-stdout-w.split", k);
    assert!(lines(&a)[1].contains(&format!("certificate {}", b3("cert_b3"))));
    assert!(lines(&a)[1].contains(&format!("record {}", b3("record_b3"))));
}

fn edited(name: &str, drop: &[&str], add: &[&str]) -> Triple {
    let f = fixture(name);
    let mut c: String = String::from_utf8(f.certificate)
        .expect("utf-8")
        .lines()
        .filter(|l| !drop.iter().any(|d| l.starts_with(d)))
        .map(|l| format!("{l}\n"))
        .collect();
    for l in add {
        c.push_str(l);
        c.push('\n');
    }
    Triple {
        source: f.source,
        certificate: c.into_bytes(),
        record: f.record,
    }
}

/// Check 6 at the sequence's edges: a sequence cut short names each
/// context it lacks (`none` / recomputed); one that runs past its end
/// names each extra context (claimed / `none`); a positive source's
/// performance has no context sequence (`k = 0`), so each claimed one is
/// extra. The beat is the sequence index (Note §6.2; Q49).
#[test]
fn check_6_at_the_sequence_s_edges() {
    let one = |t: &Triple| {
        let a = run(t);
        assert_eq!(lines(&a)[0], "dissonant 1");
        lines(&a)[3].clone()
    };
    let a = run(&edited("pos-v04", &["context"], &[]));
    let all = [
        set(&[]),
        set(&["p", "q", "r", "t"]),
        set(&["r"]),
        set(&["p", "q", "r", "t"]),
        set(&["r"]),
    ];
    let mut want: Vec<String> = (0..5).map(|i| context("none", &all[i], i as u64)).collect();
    want.sort();
    assert_eq!(lines(&a)[3..], want);
    assert_eq!(
        one(&edited("pos-v04", &["context      under 2"], &[])),
        context("none", &set(&["r"]), 4)
    );
    assert_eq!(
        one(&edited(
            "pos-v04",
            &[],
            &["context      over 2 = [p & q & r & t]"]
        )),
        context(&set(&["p", "q", "r", "t"]), "none", 5)
    );
    assert_eq!(
        one(&edited("pos-v01", &[], &["context      under 0 = []"])),
        context(&set(&[]), "none", 0)
    );
}

/// W beside a hole that adds, with no certain paradox (Note §6.7 H1, C3):
/// the tune's own hole, `unknown shadow under W` (exit 2). It is decided
/// from the source before anything is judged and prints no interval, so it
/// comes before any dissonance (Note §6.3 at mirror `reed/ship` `928de53c`;
/// Q53): a claimed P that check 1 would refute changes nothing.
#[test]
fn w_beside_a_hole_that_adds_is_unknown_shadow_under_w() {
    let header = |program: &str| {
        format!(
            "certificate  1\nresult       none\nprogram      {program}\nfacts        none\nengine       none\ndark-order   none\n\n"
        )
    };
    let t = |program: &str| Triple {
        source: b"rule p p requires not q\nfact a\nfact B\n".to_vec(),
        certificate: header(program).into_bytes(),
        record: b"verdict     unknown\n".to_vec(),
    };
    let a = run(&t("none"));
    assert_eq!(a.verdict, Verdict::Shadow);
    assert_eq!(lines(&a)[0], "unknown shadow under W");
    assert_eq!(a.exit(), 2);
    let a = run(&t(&"ab".repeat(32)));
    assert_eq!(a.verdict, Verdict::Shadow);
    assert_eq!(lines(&a).len(), 3);
    assert_eq!(a.exit(), 2);
}

/// Exactly one `unknown` line prints, the first of `io`, `unreadable`,
/// `shadow under W`, `budget` (Note §6.3 at `928de53c`, Seam's C2 in
/// `da7a19e4`); `budget` is decided from the certificate's `erasure` line
/// (Note §6.5 R5): only `tick … ticks` on a **positive** source is judged,
/// so a W source's `tick` budget, an `under`/`over` budget and any `rounds`
/// budget are `unknown budget <run> <unit>`, exit 2, no interval.
///
/// The two cases Mara's text names (Seam's C2, C3) aren't in mirror's
/// fixtures at `928de53c`; they are **written here by echo's builder from
/// her text**: `w-hole-with-w-budget` (a W source, a hole that adds, no
/// certain paradox, `erasure under budget count 2 ticks`: `unknown shadow
/// under W`) and `w-source-tick-budget` (vector 04's W source, no hole,
/// `erasure tick budget count 1 ticks`: `unknown budget tick ticks`).
#[test]
fn exactly_one_unknown_line() {
    let only = |a: &Answer, first: &str| {
        assert_eq!(lines(a)[0], first);
        assert_eq!(lines(a).len(), 3, "no interval");
        assert_eq!(a.exit(), 2);
    };
    // w-hole-with-w-budget
    let a = run(&Triple {
        source: b"rule p p requires not q\nfact a\nfact B\n".to_vec(),
        certificate: b"certificate  1\nresult       none\nprogram      none\nfacts        none\nengine       none\ndark-order   none\n\nerasure      under budget count 2 ticks\n".to_vec(),
        record: b"verdict     unknown\n".to_vec(),
    });
    only(&a, "unknown shadow under W");
    // w-source-tick-budget
    let a = run(&edited(
        "pos-v04",
        &[],
        &["erasure      tick budget count 1 ticks"],
    ));
    only(&a, "unknown budget tick ticks");
    // the other budgets R5 doesn't judge, on a positive source
    for (line, first) in [
        (
            "erasure      under budget count 1 ticks",
            "unknown budget under ticks",
        ),
        (
            "erasure      over budget count 3 ticks",
            "unknown budget over ticks",
        ),
        (
            "erasure      tick budget count 2 rounds",
            "unknown budget tick rounds",
        ),
    ] {
        only(&run(&edited("pos-v01", &[], &[line])), first);
    }
    // and before any dissonance: ct-a4's spurious fact changes nothing
    only(
        &run(&edited(
            "ct-a4-spurious-fact",
            &[],
            &["erasure      under budget count 1 ticks"],
        )),
        "unknown budget under ticks",
    );
    // a `tick … ticks` budget on a positive source is judged (R7's)
    let a = run(&edited(
        "pos-v01",
        &[],
        &["erasure      tick budget count 1 ticks"],
    ));
    assert_ne!(lines(&a)[0], "unknown budget tick ticks");
}

/// The budget under W: every instance each γ run forms, blocked or not,
/// every round, the closure round included. Vector 04: γ(∅) forms 3 + 4 +
/// 4 = 11, γ({p, q, r, t}) 3 + 3 = 6; four runs, 34. The boundary is
/// exact. typed-corpus-unheard: 15 instances a round, two rounds a run,
/// four runs: 120. pos-v03: no premise ever holds, 0.
#[test]
fn the_budget_under_w() {
    assert_eq!(w_run(&read("23-source.pact-text")).1, 34);
    for name in ["pos-v04", "taut-23", "ct-a1-stable-model-witness"] {
        let f = fixture(name);
        assert_eq!(w_run(&f.source).1, 34, "{name}");
        assert_ne!(run_with(&f, 34).verdict, Verdict::Uncertain { budget: 34 });
        assert_eq!(
            run_with(&f, 33).verdict,
            Verdict::Uncertain { budget: 33 },
            "{name}"
        );
    }
    assert_eq!(w_run(&fixture("typed-corpus-unheard").source).1, 120);
    assert_eq!(w_run(&fixture("pos-v03").source).1, 0);
}

/// Every fixture, by the first line, under R5: ct-a1 is refused for its
/// `context`; nothing R2–R4 decided moves; nothing rings.
#[test]
fn the_fixture_table() {
    let changed: BTreeMap<&str, &str> = BTreeMap::from([
        ("ct-a1-stable-model-witness", "dissonant 19"),
        // R6 waits: a budget claim (R7's).
        ("a8-budget-query-unknown", "unknown unreplayed verdict"),
    ]);
    let names: Vec<String> = {
        let mut n: Vec<String> = fs::read_dir(data("fixtures"))
            .expect("fixtures")
            .map(|e| e.expect("entry").file_name().into_string().expect("name"))
            .collect();
        n.sort();
        n
    };
    assert_eq!(names.len(), 38);
    let mut next = 0;
    for name in &names {
        let a = run(&fixture(name));
        let first = lines(&a)[0].clone();
        match changed.get(name.as_str()) {
            Some(want) => assert_eq!(&first, want, "{name}"),
            None if first.starts_with("dissonant ") => {}
            None => {
                assert_eq!(first, NEXT, "{name}");
                next += 1;
            }
        }
        assert_ne!(a.verdict, Verdict::Rings, "{name}");
    }
    assert_eq!(next, 21);
}

/// What R5 can't print bytes for, and says so (`unknown unreplayed
/// verdict`, never accepted): a context index claimed twice, or an atom
/// twice in one context (a repeat in a set, §3.2; Q42). The other mode's
/// lines are `the_other_mode_is_judged_run_by_run`'s (Q51).
#[test]
fn what_r5_cannot_print_stays_unreplayed() {
    for (drop, add) in [
        (&[][..], &["context      under 0 = []"][..]),
        (
            &["context      under 2"],
            &["context      under 2 = [r & r]"],
        ),
    ] {
        let a = run(&edited("pos-v04", drop, add));
        assert_eq!(lines(&a)[0], NEXT, "{add:?}");
    }
    // A W `derive` line that is no instance of its rule names its `derive`
    // atom (Note §6.2 at `928de53c`; Q50): `extra`, at the head's over-tick.
    for (add, rule, premises) in [
        ("derive       over p by q", "q", &[][..]),
        ("derive       over p by p from q", "p", &["q"][..]),
    ] {
        let a = run(&edited("pos-v04", &[], &[add]));
        assert_eq!(
            lines(&a)[3..],
            [structure(
                "extra",
                &derive_atom("p", rule, premises),
                "none",
                "over",
                1
            )],
            "{add}"
        );
    }
}

/// A performance in the other mode (certificate §3.2 at mirror `reed/ship`
/// `928de53c`; Q51): its `layer` and `derive` lines name runs the source
/// doesn't have, and each is judged in its named run, whose recomputed
/// model is empty: a layer line is `stray` at its claimed tick, a
/// derivation whose head no layer line of that run names is `stray` at
/// tick 0 (prism-022 Q40), and one whose head is already `stray` by its
/// layer isn't named again (Q45). The source's own runs are judged as
/// unclaimed (`unlayered`, `missing`).
#[test]
fn the_other_mode_is_judged_run_by_run() {
    let structure_of = |a: &Answer| -> Vec<String> {
        lines(a)
            .into_iter()
            .filter(|l| l.starts_with("interval structure "))
            .collect()
    };
    // A W source (vector 04) with positive-mode lines beside its own.
    let a = run(&edited(
        "pos-v04",
        &[],
        &[
            "layer        1 r",
            "derive       r by r",
            "derive       q by q",
        ],
    ));
    let mut want = vec![
        structure("stray", &fact_addr("r"), "none", "tick", 1),
        structure("stray", &fact_addr("q"), "none", "tick", 0),
    ];
    want.sort();
    assert_eq!(structure_of(&a), want);
    // A positive source (vector 01) with W lines beside its own.
    let a = run(&edited(
        "pos-v01",
        &[],
        &[
            "layer        under 0 edge(a, b)",
            "derive       over path(a, b) by path-base from edge(a, b)",
        ],
    ));
    let mut want = vec![
        structure("stray", &fact_addr("edge(a, b)"), "none", "under", 0),
        structure("stray", &fact_addr("path(a, b)"), "none", "over", 0),
    ];
    want.sort();
    assert_eq!(structure_of(&a), want);
    // Vector 01's whole performance printed as `under`: 13 strays, its
    // positive run unclaimed (13 unlayered, 9 missing), no derivation named
    // again (each head is layered in `under`).
    let f = fixture("pos-v01");
    let moved: String = String::from_utf8(f.certificate)
        .expect("utf-8")
        .lines()
        .map(|l| {
            let l = match (
                l.strip_prefix("layer        "),
                l.strip_prefix("derive       "),
            ) {
                (Some(rest), _) => format!("layer        under {rest}"),
                (_, Some(rest)) => format!("derive       under {rest}"),
                _ => l.to_string(),
            };
            format!("{l}\n")
        })
        .collect();
    let a = run(&Triple {
        source: f.source,
        certificate: moved.into_bytes(),
        record: f.record,
    });
    let count = |kind: &str| {
        structure_of(&a)
            .iter()
            .filter(|l| l.split(' ').nth(2) == Some(kind))
            .count()
    };
    assert_eq!(
        (
            count("stray"),
            count("unlayered"),
            count("missing"),
            count("extra")
        ),
        (13, 13, 9, 0)
    );
    assert!(structure_of(&a)
        .iter()
        .filter(|l| l.contains(" stray "))
        .all(|l| l.contains(" at under ")));
}

/// Q69 (Note §6.2's `stray` row at mirror 2650790f, prism-022 Q40): in the
/// source's own mode too, a `derive` line whose head is neither in its
/// run's recomputed model nor layered in that run is `stray` at `<run> 0`;
/// a head stray by its layer isn't named again.
#[test]
fn an_unlayered_derive_head_is_stray_in_its_own_mode() {
    let structure_of = |a: &Answer| -> Vec<String> {
        lines(a)
            .into_iter()
            .filter(|l| l.starts_with("interval structure "))
            .collect()
    };
    // Vector 04: q is undefined (not in the under-run), s in neither run.
    let a = run(&edited(
        "pos-v04",
        &[],
        &["derive       under q by q", "derive       over s by s"],
    ));
    let mut want = vec![
        structure("stray", &fact_addr("q"), "none", "under", 0),
        structure("stray", &fact_addr("s"), "none", "over", 0),
    ];
    want.sort();
    assert_eq!(structure_of(&a), want);
    let a = run(&edited(
        "pos-v04",
        &[],
        &["layer        under 1 q", "derive       under q by q"],
    ));
    assert_eq!(
        structure_of(&a),
        [structure("stray", &fact_addr("q"), "none", "under", 1)]
    );
}
