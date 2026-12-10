//! queer's tests, one binary: the boundary without the BEAM
//! (docs/spec/queer.md). checks.queer-smoke calls the same entries from `erl`.
//!
//! The receipt vectors are Seam's (docs/spec/echo-vectors/receipt), the
//! certificate fixtures mirror's (docs/spec/echo-vectors/mirror/fixtures);
//! each answer is compared with echo's own verdict, mapped.

use std::fs;
use std::path::PathBuf;

#[cfg(feature = "pain-probe")]
use echo::address::{self, Tau};
use echo::receipt::{self, Finding, Hole, Oid, Reason, Store, Unfit};
use echo::replay::{self, Input, Inputs, Verdict, BUDGET};
use echo::Position;
use queer::{
    certificate_term, check_receipt, receipt_term, replay_certificate, replay_certificate_within,
    Term,
};

fn data(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/spec/echo-vectors")
        .join(rel)
}

fn a(s: &'static str) -> Term {
    Term::Atom(s)
}

fn t<const N: usize>(v: [Term; N]) -> Term {
    Term::Tuple(v.into())
}

fn b(bytes: &[u8]) -> Term {
    Term::Bin(bytes.to_vec())
}

fn n(i: u64) -> Term {
    Term::Int(i)
}

/// A receipt vector, as the BEAM hands it over: the receipt, the call
/// (its file without the `repo` line) and the fixture store's path.
struct Vector {
    receipt: Vec<u8>,
    call: Vec<u8>,
    store: Vec<u8>,
}

fn vector(name: &str) -> Vector {
    let dir = data("receipt").join(name);
    let text = fs::read_to_string(dir.join("call")).expect("call");
    let mut repo = "";
    let mut call = String::new();
    for l in text.lines() {
        match l.strip_prefix("repo ") {
            Some(r) => repo = r.trim(),
            None => call += &format!("{l}\n"),
        }
    }
    let store = data("receipt/fixtures").join(format!("{repo}.git"));
    Vector {
        receipt: fs::read(dir.join("receipt")).expect("receipt"),
        call: call.into_bytes(),
        store: store.into_os_string().into_encoded_bytes(),
    }
}

fn check(v: &Vector) -> Term {
    check_receipt(&v.receipt, &v.call, &v.store)
}

/// The test's own reading of a fixture store, as echo's tests read it.
struct Repo(PathBuf);

impl Store for Repo {
    fn loose(&self, oid: &Oid) -> Option<Vec<u8>> {
        let h: String = oid.iter().map(|x| format!("{x:02x}")).collect();
        fs::read(self.0.join("objects").join(&h[..2]).join(&h[2..])).ok()
    }
}

fn oid(s: &str) -> Oid {
    core::array::from_fn(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex"))
}

const CUT: &str = "7d9fcbb8486560d1991e6b9d10cbb932ba49ee4e98a8d044d34bd1aebdb01ce0";

// ---------------------------------------------------------------- receipts

/// A Match and a Mismatch, as terms: `{true, match}` and `{true, {mismatch,
/// {line, N}, Expected, Found}}`, the lines as binaries (x07's `expect`).
#[test]
fn a_match_and_a_mismatch_come_back_as_terms() {
    assert_eq!(check(&vector("m01-one-file")), t([a("true"), a("match")]));
    let rec = "record      833ece6f3d6bafd0e375c42e8e4c2778d3407660fcc8155ee56241b871a0bf1";
    assert_eq!(
        check(&vector("x07-bad-record-hash")),
        t([
            a("true"),
            t([
                a("mismatch"),
                t([a("line"), n(8)]),
                b(format!("{rec}6").as_bytes()),
                b(format!("{rec}0").as_bytes()),
            ]),
        ])
    );
}

/// Every receipt vector: the NIF's answer is echo's verdict over the same
/// bytes and store, mapped; the arms count as echo's own test counts them.
#[test]
fn every_receipt_vector_is_echos_verdict_mapped() {
    let mut names: Vec<String> = fs::read_dir(data("receipt"))
        .expect("vectors")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.join("expect").is_file())
        .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names.len(), 58);
    let mut arms = [0usize; 4];
    for name in &names {
        let v = vector(name);
        let call = receipt::Call::read(&v.call).expect("call");
        let store = Repo(PathBuf::from(String::from_utf8(v.store.clone()).unwrap()));
        let echo = receipt::replay(&v.receipt, &call, &store);
        let got = check(&v);
        assert_eq!(got, receipt_term(&echo), "{name}");
        arms[match echo {
            receipt::Verdict::False(_) => 0,
            receipt::Verdict::Maybe(_) => 1,
            receipt::Verdict::True(Finding::Match) => 2,
            receipt::Verdict::True(Finding::Mismatch { .. }) => 3,
        }] += 1;
    }
    assert_eq!(arms, [16, 3, 22, 17]);
}

/// A receipt or a call that doesn't read is `{false, {Which, {Line, Column},
/// What}}`, located; a store with nothing in it is `{maybe, {absent, Cut}}`.
#[test]
fn what_doesnt_read_is_false_and_an_empty_store_is_maybe() {
    assert_eq!(
        check(&vector("f09-empty")),
        t([a("false"), t([a("receipt"), t([n(1), n(1)]), a("empty")])])
    );
    let v = vector("m01-one-file");
    assert_eq!(
        check_receipt(&v.receipt, b"", &v.store),
        t([a("false"), t([a("call"), t([n(1), n(1)]), a("empty")])])
    );
    let with_repo = fs::read(data("receipt/m01-one-file/call")).unwrap();
    assert_eq!(
        check_receipt(&v.receipt, &with_repo, &v.store),
        t([a("false"), t([a("call"), t([n(1), n(1)]), a("key")])])
    );
    let nowhere = data("receipt/no-such-store.git").into_os_string();
    assert_eq!(
        check_receipt(&v.receipt, &v.call, nowhere.as_encoded_bytes()),
        t([a("maybe"), t([a("absent"), b(&oid(CUT))])])
    );
}

/// The receipt mapping is total: every arm, every reason, every hole.
#[test]
fn the_receipt_mapping_is_total() {
    use receipt::Verdict as V;
    let mismatch = V::True(Finding::Mismatch {
        at: 3,
        expected: "e".into(),
        found: "f".into(),
    });
    for (v, want) in [
        (V::True(Finding::Match), t([a("true"), a("match")])),
        (
            mismatch,
            t([
                a("true"),
                t([a("mismatch"), t([a("line"), n(3)]), b(b"e"), b(b"f")]),
            ]),
        ),
        (
            V::Maybe(Reason::Absent([1; 32])),
            t([a("maybe"), t([a("absent"), b(&[1; 32])])]),
        ),
        (
            V::Maybe(Reason::StoreLocal([2; 32])),
            t([a("maybe"), t([a("store-local"), b(&[2; 32])])]),
        ),
        (
            V::Maybe(Reason::Unreplayed),
            t([a("maybe"), t([a("unreplayed"), a("record")])]),
        ),
    ] {
        assert_eq!(receipt_term(&v), want);
    }
    for (what, want) in [
        (Unfit::Empty, a("empty")),
        (Unfit::Utf8, a("utf8")),
        (Unfit::Control, a("control")),
        (Unfit::Unended, a("unended")),
        (Unfit::Key, a("key")),
        (Unfit::Padding, a("padding")),
        (Unfit::Order, a("order")),
        (Unfit::Short, a("short")),
        (Unfit::Hex, a("hex")),
        (Unfit::Uppercase, a("uppercase")),
        (Unfit::Kind, a("kind")),
        (Unfit::Fault, a("fault")),
        (Unfit::Count, a("count")),
        (Unfit::Escape, a("escape")),
        (Unfit::Selection, a("selection")),
        (
            Unfit::Expected("end of line"),
            t([a("expected"), b(b"end of line")]),
        ),
    ] {
        let hole = Hole {
            at: Position { line: 2, column: 5 },
            what,
        };
        assert_eq!(
            receipt_term(&V::False(hole)),
            t([a("false"), t([a("receipt"), t([n(2), n(5)]), want])])
        );
    }
}

// ------------------------------------------------------------ certificates

struct Triple {
    certificate: Vec<u8>,
    record: Vec<u8>,
    source: Vec<u8>,
}

fn fixture(name: &str) -> Triple {
    let dir = data("mirror/fixtures").join(name);
    let read = |f: &str| fs::read(dir.join(f)).expect(f);
    Triple {
        certificate: read("certificate"),
        record: read("record"),
        source: read("source.pact"),
    }
}

fn echo_replay(f: &Triple, budget: u64) -> replay::Answer {
    replay::replay(
        &Inputs {
            source: Some(&f.source),
            certificate: Some(&f.certificate),
            record: Some(&f.record),
            score: None,
        },
        budget,
    )
}

/// A certificate replays on its three byte strings: echo's verdict, mapped.
/// Vector 01 is `unknown unreplayed budget` today (R6 replays five strata of
/// eight), ct-a8 one interval, its line as echo prints it.
#[test]
fn a_certificate_replays_on_its_bytes() {
    let f = fixture("pos-v01");
    let got = replay_certificate(&f.certificate, &f.record, &f.source);
    assert_eq!(got, certificate_term(&echo_replay(&f, BUDGET).verdict));
    assert_eq!(
        got,
        t([a("maybe"), t([a("unknown"), a("unreplayed"), a("budget")])])
    );
    let f = fixture("ct-a8-layer-off-by-one");
    let answer = echo_replay(&f, BUDGET);
    let interval = answer.print().lines().nth(3).expect("interval").to_string();
    assert_eq!(
        replay_certificate(&f.certificate, &f.record, &f.source),
        t([
            a("true"),
            t([a("dissonant"), Term::List(vec![b(interval.as_bytes())])])
        ])
    );
}

/// Running out of echo's own budget is a verdict, Maybe, never pain: vector
/// 01 charges 38 ground rule instances, so 37 runs out (echo's r4 tests).
#[test]
fn a_spent_budget_is_maybe_never_pain() {
    let f = fixture("pos-v01");
    assert_eq!(
        replay_certificate_within(&f.certificate, &f.record, &f.source, 37),
        t([a("maybe"), t([a("uncertain"), a("budget"), n(37)])])
    );
}

/// The certificate mapping is total: every verdict line echo prints.
#[test]
fn the_certificate_mapping_is_total() {
    let at = Position { line: 3, column: 4 };
    for (v, want) in [
        (Verdict::Rings, t([a("true"), a("rings")])),
        (
            Verdict::Dissonant(Vec::new()),
            t([a("true"), t([a("dissonant"), Term::List(Vec::new())])]),
        ),
        (
            Verdict::Uncertain { budget: 7 },
            t([a("maybe"), t([a("uncertain"), a("budget"), n(7)])]),
        ),
        (
            Verdict::Unreplayed("address"),
            t([a("maybe"), t([a("unknown"), a("unreplayed"), a("address")])]),
        ),
        (
            Verdict::Shadow,
            t([a("maybe"), t([a("unknown"), a("shadow")])]),
        ),
        (
            Verdict::Budget {
                run: "over",
                unit: "rounds",
            },
            t([
                a("maybe"),
                t([a("unknown"), a("budget"), a("over"), a("rounds")]),
            ]),
        ),
        (
            Verdict::Unreadable {
                input: Input::Record,
                at,
            },
            t([
                a("false"),
                t([a("unknown"), a("unreadable"), a("record"), t([n(3), n(4)])]),
            ]),
        ),
        (
            Verdict::Io(vec![
                Input::Source,
                Input::Certificate,
                Input::Record,
                Input::Score,
            ]),
            t([
                a("false"),
                t([
                    a("unknown"),
                    a("io"),
                    Term::List(vec![a("source"), a("certificate"), a("record"), a("score")]),
                ]),
            ]),
        ),
    ] {
        assert_eq!(certificate_term(&v), want);
    }
}

// -------------------------------------------------------------------- pain

/// A panic outside every boundary still goes to the hook that was there
/// before (the default one prints it), and unwinds as it always did: the
/// boundary's hook is process-wide, its capture only under an entry.
#[test]
fn a_panic_outside_the_boundary_is_not_pain() {
    let f = fixture("pos-v01");
    replay_certificate_within(&f.certificate, &f.record, &f.source, 0);
    assert!(std::panic::catch_unwind(|| panic!("outside the boundary")).is_err());
}

/// The call's address (docs/spec/queer.md §5): the fragment under
/// `@prism/queer`, labelled with the entry's name, over each input's BLAKE3
/// (echo's `heard`).
#[cfg(feature = "pain-probe")]
fn call_address(entry: &str, inputs: &[&[u8]]) -> Vec<u8> {
    let heard: Vec<[u8; 32]> = inputs.iter().map(|i| address::hash(i)).collect();
    let tau = Tau::root("@prism/queer").unwrap();
    address::fragment(&tau, entry, &heard).to_vec()
}

/// Every binary in a term: the pain term may hold addresses (32 bytes) and
/// the panic's file, nothing else.
#[cfg(feature = "pain-probe")]
fn binaries(term: &Term, out: &mut Vec<Vec<u8>>) {
    match term {
        Term::Bin(x) => out.push(x.clone()),
        Term::Tuple(v) | Term::List(v) => v.iter().for_each(|x| binaries(x, out)),
        Term::Atom(_) | Term::Int(_) => {}
    }
}

/// `pain-probe`: the store panics inside echo's receipt replay, with the
/// cut's hex in its message. The boundary answers exactly one term, `{pain,
/// Call, {{File, Line, Column}, Heard}}`: located, no input bytes and no
/// message text; and the next call on the same thread settles.
#[cfg(feature = "pain-probe")]
#[test]
fn a_panic_inside_echos_path_is_one_pain_term_and_the_next_call_settles() {
    let v = vector("m01-one-file");
    let probe: &[u8] = b"pain-probe";
    let got = check_receipt(&v.receipt, &v.call, probe);
    let inputs: [&[u8]; 3] = [&v.receipt, &v.call, probe];
    let Term::Tuple(parts) = &got else {
        panic!("not a tuple: {got:?}")
    };
    let [pain, call, detail] = &parts[..] else {
        panic!("not three: {got:?}")
    };
    assert_eq!(*pain, a("pain"));
    assert_eq!(*call, Term::Bin(call_address("check_receipt", &inputs)));
    let heard: Vec<Term> = inputs.iter().map(|i| b(&address::hash(i))).collect();
    let Term::Tuple(d) = detail else {
        panic!("detail: {detail:?}")
    };
    assert_eq!(d.len(), 2);
    assert_eq!(d[1], Term::List(heard));
    let Term::Tuple(location) = &d[0] else {
        panic!("location: {:?}", d[0])
    };
    let [Term::Bin(file), Term::Int(line), Term::Int(column)] = &location[..] else {
        panic!("location: {location:?}")
    };
    assert!(file.ends_with(b"queer/src/store.rs"), "{file:?}");
    assert!(*line > 0 && *column > 0);

    let mut bins = Vec::new();
    binaries(&got, &mut bins);
    for x in &bins {
        assert!(x.len() == 32 || x == file, "{x:?}");
        for input in inputs {
            assert!(x != input, "an input came back");
        }
        assert!(!x
            .windows(8)
            .any(|w| CUT.as_bytes().windows(8).any(|c| c == w)));
    }

    assert_eq!(check(&v), t([a("true"), a("match")]));
}

/// Pain on some threads leaves the others' answers alone: the capture is
/// per thread, as the BEAM's dirty schedulers are threads.
#[cfg(feature = "pain-probe")]
#[test]
fn pain_on_one_thread_leaves_the_others_alone() {
    let answers: Vec<Term> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..8)
            .map(|i| {
                s.spawn(move || {
                    let v = vector("m01-one-file");
                    match i % 2 {
                        0 => check_receipt(&v.receipt, &v.call, b"pain-probe"),
                        _ => check(&v),
                    }
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    for (i, got) in answers.iter().enumerate() {
        let Term::Tuple(parts) = got else {
            panic!("{got:?}")
        };
        let want = if i % 2 == 0 { "pain" } else { "true" };
        assert_eq!(parts[0], a(want), "{i}");
    }
}

/// The test binary links no NIF API (docs/spec/queer.md §2): rustler and
/// the glue are behind the `beam` feature, which only the BEAM's build turns
/// on. On Linux an `enif_*` reference fails this binary at load (CI run
/// 48603298053: `undefined symbol: enif_make_list_from_array`). The name is
/// built from its bytes, so this test's own code doesn't carry it.
#[test]
fn the_test_binary_links_no_nif_api() {
    let exe = fs::read(std::env::current_exe().expect("exe")).expect("read");
    let name: [u8; 5] = [101, 110, 105, 102, 95];
    assert!(!exe.windows(5).any(|w| w == name));
}

/// The store reads `<root>/objects/<2>/<62>`, and a store path is bytes.
#[test]
fn the_store_reads_loose_objects() {
    let root = data("receipt/fixtures/one.git");
    let s = queer::store::Fs { root: root.clone() };
    let cut = oid(CUT);
    let want = fs::read(root.join("objects").join(&CUT[..2]).join(&CUT[2..])).unwrap();
    assert_eq!(s.loose(&cut), Some(want));
    assert_eq!(s.loose(&[0; 32]), None);
}
