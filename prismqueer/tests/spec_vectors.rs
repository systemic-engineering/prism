//! prism-001: language-neutral test vectors for `terni::Imperfect`.
//!
//! The vectors in `docs/spec/imperfect-vectors.json` are generated here, from
//! the crate itself, through terni's own serde wire format. So they are true
//! by construction. This test fails if the committed file and the crate's
//! behaviour ever drift apart.
//!
//! Regenerate after an intended change:
//! `PRISM_SPEC_UPDATE=1 cargo test --features lapack,fate --test suite spec_vectors::`.
//! Update mode writes the file and then fails: review the diff, and re-run
//! without the variable for the verdict.

use serde_json::{json, Value};
use terni::{Eh, Imperfect, Located, Loss, Readings};

/// A loss type the vectors exercise, with two small named losses.
trait Fixture: Loss + serde::Serialize + 'static {
    const NAME: &'static str;
    fn small() -> Self;
    fn other() -> Self;
}

/// The ruler the `readings` fixture counts under (terni 0.8: a count names
/// its ruler; standing-002, rule 1).
const LINES_SKIPPED: &str = "lines skipped";

impl Fixture for Readings<u64, String> {
    const NAME: &'static str = "readings";
    fn small() -> Self {
        Readings::one(1, LINES_SKIPPED.into())
    }
    fn other() -> Self {
        Readings::one(3, LINES_SKIPPED.into())
    }
}

impl Fixture for Located<Vec<String>> {
    const NAME: &'static str = "located";
    fn small() -> Self {
        Located::new(vec!["line 4 not parsed".into()])
    }
    fn other() -> Self {
        Located::new(vec!["field 'date' dropped".into()])
    }
}

type I<L> = Imperfect<i64, String, L>;

fn wire<T: serde::Serialize>(x: &T) -> Value {
    serde_json::to_value(x).expect("serializable")
}

fn inputs<L: Fixture>() -> Vec<I<L>> {
    vec![
        Imperfect::Success(2),
        Imperfect::Partial(2, L::small()),
        Imperfect::Partial(2, L::zero()),
        Imperfect::Failure("boom".into(), L::small()),
    ]
}

fn nexts<L: Fixture>() -> Vec<I<L>> {
    vec![
        Imperfect::Success(10),
        Imperfect::Partial(10, L::other()),
        Imperfect::Partial(10, L::zero()),
        Imperfect::Failure("bad".into(), L::other()),
    ]
}

fn case(loss: &str, op: &str, input: Value, args: Value, expected: Value) -> Value {
    json!({ "loss": loss, "op": op, "input": input, "args": args, "expected": expected })
}

fn cases<L: Fixture>() -> Vec<Value> {
    let n = L::NAME;
    let mut out = Vec::new();
    for x in inputs::<L>() {
        out.push(case(
            n,
            "map",
            wire(&x),
            json!({}),
            wire(&x.clone().map(|v| v + 1)),
        ));
        out.push(case(
            n,
            "map_err",
            wire(&x),
            json!({}),
            wire(&x.clone().map_err(|e| format!("{e}!"))),
        ));
        out.push(case(n, "loss", wire(&x), json!({}), wire(&x.loss())));
        out.push(case(n, "ok", wire(&x), json!({}), wire(&x.clone().ok())));
        out.push(case(n, "err", wire(&x), json!({}), wire(&x.clone().err())));
        let result: Result<i64, String> = x.clone().into();
        let result = match result {
            Ok(v) => json!({ "ok": v }),
            Err(e) => json!({ "err": e }),
        };
        out.push(case(n, "into_result", wire(&x), json!({}), result));
        out.push(case(
            n,
            "unwrap_or",
            wire(&x),
            json!({ "default": 7 }),
            wire(&x.clone().unwrap_or(7)),
        ));
        for next in nexts::<L>() {
            let args = json!({ "next": wire(&next) });
            let bound = x.clone().eh(|v| next.clone().map(|w| v + w));
            out.push(case(n, "eh", wire(&x), args.clone(), wire(&bound)));
            let recovered = x.clone().recover(|_| next.clone());
            out.push(case(n, "recover", wire(&x), args.clone(), wire(&recovered)));
            let composed: I<L> = x.clone().compose(next.clone());
            out.push(case(n, "compose", wire(&x), args, wire(&composed)));
        }
    }
    let ok: I<L> = Ok(5).into();
    let err: I<L> = Err("nope".to_string()).into();
    out.push(case(
        n,
        "from_result",
        json!({ "ok": 5 }),
        json!({}),
        wire(&ok),
    ));
    out.push(case(
        n,
        "from_result",
        json!({ "err": "nope" }),
        json!({}),
        wire(&err),
    ));
    let some: Imperfect<i64, (), L> = Some(5).into();
    let none: Imperfect<i64, (), L> = None.into();
    out.push(case(n, "from_option", json!(5), json!({}), wire(&some)));
    out.push(case(n, "from_option", Value::Null, json!({}), wire(&none)));

    let sequences: Vec<Vec<I<L>>> = vec![
        vec![],
        vec![Imperfect::Success(1)],
        vec![Imperfect::Partial(1, L::small())],
        vec![Imperfect::Partial(1, L::zero())],
        vec![
            Imperfect::Partial(1, L::small()),
            Imperfect::Success(1),
            Imperfect::Partial(1, L::other()),
        ],
    ];
    for steps in sequences {
        let mut ctx = Eh::<L>::new();
        for s in steps.clone() {
            let _ = ctx.eh(s);
        }
        let finished: I<L> = ctx.finish(1);
        let steps: Vec<Value> = steps.iter().map(wire).collect();
        out.push(case(
            n,
            "eh_context",
            Value::Null,
            json!({ "steps": steps, "finish": 1 }),
            wire(&finished),
        ));
    }
    let mut ctx = Eh::<L>::new();
    let _ = ctx.eh(Imperfect::<i64, String, L>::Partial(1, L::small()));
    let stopped = ctx.eh(Imperfect::<i64, String, L>::Failure(
        "stop".into(),
        L::other(),
    ));
    let steps = vec![
        wire(&I::<L>::Partial(1, L::small())),
        wire(&I::<L>::Failure("stop".into(), L::other())),
    ];
    out.push(case(
        n,
        "eh_context_failure",
        Value::Null,
        json!({ "steps": steps }),
        json!({ "error": stopped.err(), "accumulated": wire(&ctx.into_loss()) }),
    ));

    let pairs = [
        (L::zero(), L::small()),
        (L::small(), L::zero()),
        (L::small(), L::other()),
        (L::other(), L::small()),
        (L::total(), L::small()),
        (L::small(), L::total()),
    ];
    for (a, b) in pairs {
        let args = json!({ "a": wire(&a), "b": wire(&b) });
        out.push(case(n, "combine", Value::Null, args, wire(&a.combine(b))));
    }
    out.push(case(n, "zero", Value::Null, json!({}), wire(&L::zero())));
    out.push(case(n, "total", Value::Null, json!({}), wire(&L::total())));
    for l in [L::zero(), L::small()] {
        out.push(case(
            n,
            "is_zero",
            Value::Null,
            json!({ "loss": wire(&l) }),
            json!(l.is_zero()),
        ));
    }
    out
}

fn document() -> Value {
    let mut all = cases::<Readings<u64, String>>();
    all.extend(cases::<Located<Vec<String>>>());
    json!({
        "spec": "docs/spec/imperfect.md",
        "source": "terni 0.8.0 (prism/imperfect), generated by prismqueer/tests/spec_vectors.rs",
        "wire": "terni serde: {status: success, value} | {status: partial, value, loss} | {status: failure, error, loss}",
        "types": { "value": "integer", "error": "string" },
        "losses": {
            "readings": "{readings: [[integer, ruler]], all: bool}; zero = {readings: [], all: false}; combine = append the readings, never add (union); total = {readings: [], all: true} (absorbing)",
            "located": "{items: [string], all: bool}; zero = {items: [], all: false}; combine = append the items; total = {items: [], all: true} (absorbing)"
        },
        "functions": {
            "map": "v -> v + 1",
            "map_err": "e -> e + \"!\"",
            "eh": "v -> args.next with its value increased by v",
            "recover": "e -> args.next",
            "unwrap_or": "args.default",
            "compose": "args.next",
            "eh_context": "feed each step to one context, then finish(args.finish)",
            "eh_context_failure": "feed each step; the Failure step returns its error; report the accumulated loss"
        },
        "cases": all
    })
}

/// What one run of the vectors test concludes.
#[derive(Debug, PartialEq)]
enum Vectors {
    /// The committed file is what the crate generates.
    Agree,
    /// It isn't, and nothing was written.
    Drifted,
    /// Update mode wrote the file. Never a pass: a run must not check its
    /// own output (docs/spec/checks.md, to-fix 6).
    Rewritten,
}

/// The verdict, given whether update mode is on and the file as read back.
fn judge(update: bool, committed: &str, generated: &str) -> Vectors {
    if update {
        Vectors::Rewritten
    } else if committed == generated {
        Vectors::Agree
    } else {
        Vectors::Drifted
    }
}

#[test]
fn update_mode_never_reports_success() {
    assert_eq!(judge(true, "old", "new"), Vectors::Rewritten);
    assert_eq!(judge(true, "same", "same"), Vectors::Rewritten);
}

#[test]
fn compare_mode_agrees_only_on_equal_vectors() {
    assert_eq!(judge(false, "same", "same"), Vectors::Agree);
    assert_eq!(judge(false, "old", "new"), Vectors::Drifted);
}

#[test]
fn imperfect_vectors_match_the_crate() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/spec/imperfect-vectors.json");
    let generated = serde_json::to_string_pretty(&document()).expect("json") + "\n";
    let update = std::env::var("PRISM_SPEC_UPDATE").is_ok();
    if update {
        std::fs::write(&path, &generated).expect("write vectors");
    }
    let committed =
        std::fs::read_to_string(&path).expect("docs/spec/imperfect-vectors.json must exist");
    match judge(update, &committed, &generated) {
        Vectors::Agree => {}
        Vectors::Drifted => panic!(
            "vectors drifted from terni; regenerate with PRISM_SPEC_UPDATE=1, review the diff, \
             and re-run without it"
        ),
        Vectors::Rewritten => panic!(
            "vectors rewritten at {}; review the diff and re-run without PRISM_SPEC_UPDATE",
            path.display()
        ),
    }
}

/// prism-034: the wire speaks terni's arms by their names. Every `status`
/// in the committed vectors (terni's own and the gate's) is `"true"`,
/// `"maybe"` or `"false"`.
#[test]
fn the_wire_speaks_true_maybe_false() {
    fn statuses(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(m) => {
                for (k, x) in m {
                    if let (true, Value::String(s)) = (k == "status", x) {
                        out.push(s.clone());
                    }
                    statuses(x, out);
                }
            }
            Value::Array(a) => a.iter().for_each(|x| statuses(x, out)),
            _ => {}
        }
    }
    for file in ["imperfect-vectors.json", "gate-vectors.json"] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../docs/spec")
            .join(file);
        let doc: Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("vectors")).expect("json");
        let mut found = Vec::new();
        statuses(&doc, &mut found);
        assert!(!found.is_empty(), "{file}: no status read");
        for s in found {
            assert!(
                matches!(s.as_str(), "true" | "maybe" | "false"),
                "{file}: status {s:?}"
            );
        }
    }
}
