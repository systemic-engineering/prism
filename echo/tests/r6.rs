//! Certificate replay, slice R6: declarations, the verdict, the record
//! (docs/spec/echo.md §10).
//!
//! echo derives, from the source alone, what Note v3.3.2 §6.7 H1–H5 say the
//! record and the performance's `dark 255` atoms are: the holes and their
//! reach (H1: `A`, `D`, the general removal rule and its three terms), the
//! light (H2: light truths from the run with every removable atom forced
//! undefined, light falsehoods, the shadow), the verdict (H3, a certain
//! paradox first), the record (H4, with fixpoint §4.1's findings and the
//! pact-eval record of certificate §3 N2), and the performance's `dark 255`
//! and `violating` lines (certificate §2.4, §3.1 dark, §3.1.1 D, E, §3.2
//! N1; H5). Check 7 (certificate §4.1) compares them with the record and
//! the performance (Note §6.2's verdict stratum; §6.5 R2, R3; H7's
//! `shadowed`). What R6 agrees with answers `unknown unreplayed budget`.
//!
//! `echo::verdict::record_text(source, label)` is pact's record text P, the
//! one R-receipt needs (§12.5): what `mirror pact eval` prints for a source
//! under a `file` label, as the spec defines it.

use std::fs;
use std::path::PathBuf;

use echo::address::{self, Address, Tau};
use echo::replay::{self, Answer, Inputs, Verdict, BUDGET};
use echo::source;
use echo::value::{Atom, Value};
use echo::verdict;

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

fn unhex(h: &str) -> Vec<u8> {
    (0..h.len() / 2)
        .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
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

fn fixture(name: &str) -> (Triple, String) {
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
    let verdict = expect
        .lines()
        .find_map(|l| l.strip_prefix("expect "))
        .expect("an expect line")
        .to_string();
    (
        Triple {
            source: read(&path("source", "source.pact")),
            certificate: read(&path("certificate", "certificate")),
            record: read(&path("record", "record")),
        },
        verdict,
    )
}

fn fixtures() -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(data("fixtures"))
        .expect("fixtures")
        .map(|e| e.expect("entry").file_name().into_string().expect("name"))
        .collect();
    names.sort();
    names
}

fn run(t: &Triple) -> Answer {
    replay::replay(
        &Inputs {
            source: Some(&t.source),
            certificate: Some(&t.certificate),
            record: Some(&t.record),
            score: None,
        },
        BUDGET,
    )
}

fn lines(a: &Answer) -> Vec<String> {
    a.print().lines().map(str::to_string).collect()
}

fn intervals(a: &Answer) -> Vec<String> {
    lines(a)
        .into_iter()
        .filter(|l| l.starts_with("interval "))
        .collect()
}

fn verdict_lines(a: &Answer) -> Vec<String> {
    intervals(a)
        .into_iter()
        .filter(|l| l.starts_with("interval verdict "))
        .collect()
}

/// What R6 agrees with answers the next stratum.
const NEXT: &str = "unknown unreplayed budget";

fn atom(text: &str) -> Atom {
    let src = source::read(format!("fact {text}\n").as_bytes());
    match &src.lines[0].record {
        source::Record::Fact(a) => a.clone(),
        other => panic!("not a fact: {other:?}"),
    }
}

/// A record line's BLAKE3 by Note §6.5 R2: the canonical text `key value`.
fn line_hash(canonical: &str) -> String {
    hex(&address::hash(canonical.as_bytes()))
}

/// A record's text with every `hole` line's said text dropped (the bytes
/// after its first ` #`, Note §6.4 (a), H4): never compared.
fn unsaid(record: &str) -> String {
    record
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            match (
                l.starts_with("hole "),
                l.get(12..).and_then(|v| v.find(" #")),
            ) {
                (true, Some(at)) => format!("{}\n", &l[..12 + at + 2]),
                _ => format!("{l}\n"),
            }
        })
        .collect()
}

// ------------------------------------------------------------ the record

/// Taut's record vectors (Note H4), byte for byte: P for 77's, 80's and
/// 81's sources under the vector's own `file` label, the hole lines with no
/// said text (the vectors' bytes carry none). Hex and BLAKE3 both.
#[test]
fn taut_record_vectors_byte_for_byte() {
    for (nn, name) in [
        ("77", "77-record-hash-hole.record"),
        ("80", "80-record-declarations-light.record"),
        ("81", "81-record-unary-light.record"),
    ] {
        let label = format!("tests/checker/vectors/{nn}-source.pact-text");
        let p = verdict::record_text(&read(&format!("{nn}-source.pact-text")), &label)
            .unwrap_or_else(|| panic!("{nn}: echo derives its record"));
        assert_eq!(p.as_bytes(), unhex(&field(name, "hex")), "{nn}");
        assert_eq!(
            hex(&address::hash(p.as_bytes())),
            field(name, "blake3"),
            "{nn}"
        );
    }
}

/// The rings fixtures' records, derived: echo's P under each record's own
/// `file` label equals the record (said text dropped), for every one whose
/// certificate claims no budget (R7's). Clear (pos-v01, pos-diamond,
/// pos-v03 with its `false` line, pos-v05-control, taut-20), uncertain
/// under W (pos-v04, taut-23), paradox (pos-v05, taut-21: `true >= 0`, the
/// finding, `shadow owner`), and unknown (the Dark-2 fixtures and Taut's
/// 22, 24, 48: no counts, the hole lines, `basis`).
#[test]
fn rings_records_are_derived() {
    let derived = [
        "a1-record-dark-engine",
        "a1-record-dark-reader",
        "p8-swapped",
        "pos-dark2-engine",
        "pos-dark2-reader",
        "pos-diamond",
        "pos-v01",
        "pos-v03",
        "pos-v04",
        "pos-v05",
        "pos-v05-control",
        "taut-20",
        "taut-21",
        "taut-22",
        "taut-23",
        "taut-24",
        "taut-48",
    ];
    for name in derived {
        let (t, expect) = fixture(name);
        assert_eq!(expect, "rings", "{name}");
        let record = String::from_utf8(t.record.clone()).expect("utf-8");
        let label = record
            .lines()
            .find_map(|l| l.strip_prefix("file"))
            .map(|v| v.trim().trim_matches('"').to_string())
            .expect("a file line");
        let p = verdict::record_text(&t.source, &label)
            .unwrap_or_else(|| panic!("{name}: echo derives its record"));
        // The fixtures' Dark-2 records predate H4 v3.3.1's W1 (the blank
        // line before an `unknown` record's hole lines); the tune reads sets,
        // so blank lines are compared only in Taut's byte vectors above.
        let unblank = |s: &str| unsaid(s).replace("\n\n", "\n");
        assert_eq!(unblank(&p), unblank(&record), "{name}");
    }
}

/// The record's `file` line quotes the label with `\"` and `\\` the only
/// escapes (certificate §3 N2), and a clear record with no detail line has
/// no blank line (N2: "iff at least one detail line exists").
#[test]
fn the_file_label_and_the_blank_line() {
    let p = verdict::record_text(b"fact e(a)\n", "a \"b\" \\c").expect("derives");
    assert_eq!(
        p,
        "verdict     clear\nfile        \"a \\\"b\\\" \\\\c\"\nshaped_by   none\ntrue        0\nundefined   0\nfindings    0\n"
    );
    let p = verdict::record_text(b"fact e(a)\nrule r f(?x) requires e(?x)\nquery f(b)\n", "q")
        .expect("derives");
    assert_eq!(
        p,
        "verdict     clear\nfile        \"q\"\nshaped_by   none\ntrue        1\nundefined   0\nfindings    0\n\ntrue        f(a)\nfalse       f(b)\n"
    );
}

/// Findings (fixpoint §4.1; Note §6.5 G2, H4): one line per member whose
/// value differs from the hub's, the hub the least value; `findings <k>`
/// counts the lines; one `shaped_by` per violated declaration, sorted.
#[test]
fn findings_are_the_star() {
    let src = b"fact p(k, two)\nfact p(k, one)\nfact p(k, three)\nfact p(j, one)\nfact q(k, a)\nfact q(k, b)\nfunctional q(1) -> 2\nfunctional p(1) -> 2\n";
    let p = verdict::record_text(src, "s").expect("derives");
    assert_eq!(
        p,
        "verdict     paradox\nfile        \"s\"\nshaped_by   functional p(1) -> 2\nshaped_by   functional q(1) -> 2\ntrue        >= 0\nundefined   0\nfindings    3\n\nfinding     functional p key(k) one three\nfinding     functional p key(k) one two\nfinding     functional q key(k) a b\nshadow      p\nshadow      q\n"
    );
}

// ------------------------------------------------------- the intervals

/// Vector 54 (B7, H3): CT-A3 on 21's source, claimed `clear`, derived
/// `paradox`; the verdict words print bare. ct-a3 prints it among the
/// record's own lines (R2's canonical text, R3's keys), a `shadowed` for
/// its exact `true 2` while the paradox is open and its two group atoms
/// (Q60), and the `dark 255` atom its performance lacks (check 7).
#[test]
fn ct_a3_and_vector_54() {
    let (t, _) = fixture("ct-a3-clear-hides-functional");
    let a = run(&t);
    let l = verdict_lines(&a);
    let v54 = field("54-interval-verdict-words.vector", "text");
    assert!(l.contains(&v54), "{l:?}");
    let kind = |k: &str| l.iter().filter(|x| x.split(' ').nth(2) == Some(k)).count();
    assert_eq!(kind("verdict"), 1);
    assert_eq!(kind("record"), 7, "{l:?}");
    assert_eq!(kind("shadowed"), 3, "{l:?}");
    assert_eq!(kind("dark"), 1, "{l:?}");
    // Q60 (mirror 2650790f, H7): the shadow is R+, R- or a predicate a
    // paradox declares, so the group atoms `owner(doc, _)`, not light, are
    // `shadowed`, no longer plain `record` lines.
    for shaded in ["true 2", "true owner(doc, alex)", "true owner(doc, reed)"] {
        let shadowed = format!(
            "interval verdict shadowed {} none about record at none 0 by 1",
            line_hash(shaded)
        );
        assert!(l.contains(&shadowed), "{shaded}: {l:?}");
    }
    for claimed in ["shaped_by none", "findings 0"] {
        let want = format!(
            "interval verdict record {} none about none at none 0 by 1",
            line_hash(claimed)
        );
        assert!(l.contains(&want), "{claimed}: {l:?}");
    }
    for derived in [
        "shaped_by functional owner(1) -> 2",
        "true >= 0",
        "findings 1",
        "finding functional owner key(doc) alex reed",
        "shadow owner",
    ] {
        let want = format!(
            "interval verdict record none {} about none at none 0 by 1",
            line_hash(derived)
        );
        assert!(l.contains(&want), "{derived}: {l:?}");
    }
    let dark = format!(
        "interval verdict dark none {} about performance at none 0 by 1",
        hex(&dark_255(
            "functional owner(1) -> 2",
            &["owner(doc, alex)", "owner(doc, reed)"]
        ))
    );
    assert!(l.contains(&dark), "{l:?}");
    assert_eq!(lines(&a)[0], format!("dissonant {}", intervals(&a).len()));
}

/// `dark(nat 255, sym "<decl>", addr v₁, …)` at `@mirror/certificate`, the
/// violating atoms' addresses (model atoms, at `@pact/fact`) sorted
/// (certificate §3.1 dark; §3.1.1 D: the whole key group).
fn dark_255(decl: &str, group: &[&str]) -> Address {
    let mut v: Vec<Address> = group
        .iter()
        .map(|a| address::atom(&Tau::pact_fact(), &atom(a)))
        .collect();
    v.sort();
    let mut args = vec![Value::Nat(255), Value::Sym(decl.into())];
    args.extend(v.into_iter().map(Value::Addr));
    address::atom(
        &Tau::mirror_certificate(),
        &Atom {
            pred: "dark".into(),
            args,
        },
    )
}

/// Check 7 at 255 (certificate §2.4: "every `functional` declaration on
/// every result"; §3.1.1 D): pos-v05 agrees; without one `violating` line
/// its `dark 255` atom names a group the source doesn't, one interval with
/// both sides (Note §6.2 `dark`, about `performance`: one slot); the short
/// form `violating <atom>` reads as the one declaration's (N1).
#[test]
fn check_7_at_255() {
    let (t, _) = fixture("pos-v05");
    assert_eq!(lines(&run(&t))[0], NEXT);
    let cert = String::from_utf8(t.certificate.clone()).expect("utf-8");
    let short = cert.replace(" by functional owner(1) -> 2\n", "\n");
    let a = run(&Triple {
        certificate: short.into_bytes(),
        ..fixture("pos-v05").0
    });
    assert_eq!(lines(&a)[0], NEXT);
    let cut: String = cert
        .lines()
        .filter(|l| !l.starts_with("violating    owner(doc, reed)"))
        .map(|l| format!("{l}\n"))
        .collect();
    let a = run(&Triple {
        certificate: cut.into_bytes(),
        ..fixture("pos-v05").0
    });
    let decl = "functional owner(1) -> 2";
    assert_eq!(
        verdict_lines(&a),
        [format!(
            "interval verdict dark {} {} about performance at none 0 by 1",
            hex(&dark_255(decl, &["owner(doc, alex)"])),
            hex(&dark_255(decl, &["owner(doc, alex)", "owner(doc, reed)"]))
        )]
    );
}

/// Vectors 66a and 66b (Note §6.5 R2): corpus 01's record with its `true`
/// count off by one prints two `record` lines, the claimed one and the
/// derived one, byte for byte.
#[test]
fn vector_66_record_count() {
    let (t, _) = fixture("pos-v01");
    let record = String::from_utf8(t.record.clone())
        .expect("utf-8")
        .replace("true        9\n", "true        8\n");
    let a = run(&Triple {
        record: record.into_bytes(),
        ..t
    });
    let mut want = vec![
        field("66a-interval-record-claimed.vector", "text"),
        field("66b-interval-record-derived.vector", "text"),
    ];
    want.sort();
    assert_eq!(verdict_lines(&a), want);
}

/// Vector 84 (H7, v3.1 H1): 81's record plus `true p(a, b)`; `p` is in R⁻
/// under the `#` hole, so the claim is `shadowed`, never a plain `record`.
/// Without it, 81's record agrees with echo's.
#[test]
fn vector_84_shadowed() {
    let source = read("81-source.pact-text");
    let certificate = read("81-certificate.cert");
    let label = "tests/checker/vectors/81-source.pact-text";
    let record = verdict::record_text(&source, label).expect("derives");
    let a = run(&Triple {
        source: source.clone(),
        certificate: certificate.clone(),
        record: record.clone().into_bytes(),
    });
    assert!(verdict_lines(&a).is_empty(), "{:?}", verdict_lines(&a));
    let with = record.replace(
        "true        m(a)\n",
        "true        m(a)\ntrue        p(a, b)\n",
    );
    let a = run(&Triple {
        source,
        certificate,
        record: with.into_bytes(),
    });
    assert_eq!(
        verdict_lines(&a),
        [field("84-interval-shadowed-arity2.vector", "text")]
    );
}

/// The fixtures under R6. ct-a6 prints the tune's `hole`, `verdict` and
/// `shadowed` (its exact `true 0` under the safety hole); ct-a3 its
/// `verdict`. Every fixture the tune rings whose certificate claims no
/// budget answers `unknown unreplayed budget`; none rings, and no fixture
/// the tune rings is dissonant.
#[test]
fn the_fixture_table() {
    let (t, _) = fixture("ct-a6-unsafe-with-model");
    let a = run(&t);
    let kinds: Vec<String> = verdict_lines(&a)
        .iter()
        .map(|l| l.split(' ').nth(2).expect("kind").to_string())
        .collect();
    for k in ["hole", "verdict", "shadowed"] {
        assert!(kinds.iter().any(|x| x == k), "{k}: {kinds:?}");
    }
    let shadowed = format!(
        "interval verdict shadowed {} none about record at none 0 by 1",
        line_hash("true 0")
    );
    assert!(verdict_lines(&a).contains(&shadowed));
    for name in fixtures() {
        let (t, expect) = fixture(&name);
        let a = run(&t);
        assert_ne!(a.verdict, Verdict::Rings, "{name}");
        let budgeted = String::from_utf8_lossy(&t.certificate).contains("\nerasure ");
        if expect == "rings" {
            assert!(
                !matches!(a.verdict, Verdict::Dissonant(_)),
                "{name}: {:?}",
                intervals(&a)
            );
            if !budgeted {
                assert_eq!(lines(&a)[0], NEXT, "{name}");
            }
        }
    }
}

/// The reach's edges (H1, H2, the general rule; the gate's coverage found
/// them unexercised): a repeated rule id adds its heads, an arity conflict
/// its predicate, both closed forward through the rules; a trivial
/// declaration governs nothing; a run of unread lines prints `a-b` and
/// reads back; and where R6 has no method (W with nothing lit, R5's
/// shadow) P is `None`.
#[test]
fn the_reach_and_its_edges() {
    let p = |src: &str| verdict::record_text(src.as_bytes(), "s");
    // repeat 2:1: A = the heads of both `r` rules (p, q), closed to t.
    let r = p("rule r p(?x) requires e(?x)\nrule r q(?x) requires e(?x)\nrule u t(?x) requires q(?x)\nfact e(a)\n")
        .expect("derives");
    assert!(r.starts_with("verdict     uncertain\n"), "{r}");
    assert!(
        r.ends_with("hole        repeat 2:1 #\nshadow      p\nshadow      q\nshadow      t\n"),
        "{r}"
    );
    // arity e: A = e and the heads of rules on e (g), closed to h; f(c)
    // stays light.
    let r = p("fact e(a)\nfact e(a, b)\nfact f(c)\nrule g g(?x) requires f(?x), e(?x)\nrule h h(?x) requires g(?x)\nrule k k(?x) requires f(?x)\n")
        .expect("derives");
    assert!(r.contains("true        k(c)\n"), "{r}");
    assert!(
        r.ends_with("shadow      e\nshadow      g\nshadow      h\n"),
        "{r}"
    );
    // a trivial declaration (its value among its keys) is no paradox.
    let r = p("fact q(k, one)\nfact q(k, two)\nfunctional q(1) -> 1\n").expect("derives");
    assert!(r.starts_with("verdict     clear\n"), "{r}");
    // two unread lines in a row: `basis unread 1-2`, which echo reads back.
    let src = "fact X\nfact Y\nfact e(a)\nrule r f(?x) requires e(?x)\n";
    let r = p(src).expect("derives");
    assert!(r.ends_with("basis       unread 1-2\n"), "{r}");
    let (v01, _) = fixture("pos-v01");
    let a = run(&Triple {
        source: src.as_bytes().to_vec(),
        certificate: v01.certificate,
        record: r.into_bytes(),
    });
    // R6 agrees (v01's performance lacks the holes: R2's `hole` lines only).
    assert!(
        verdict_lines(&a)
            .iter()
            .all(|l| l.starts_with("interval verdict hole ")),
        "{:?}",
        verdict_lines(&a)
    );
    // where R6 waits
    for src in [
        // W, a declaration hole, every fact removable: nothing lit
        "fact p(a, b)\nrule r q(?x) requires p(?x, ?y), not s(?x)\nfunctional p(1) -> 2\nfunctional p(5) -> 1\n",
        // R5's shadow: W beside a hole that adds
        "rule p p requires not q\nfact a\nfact B\n",
    ] {
        assert_eq!(p(src), None, "{src}");
    }
}

/// Vector 54's atom, from echo's interval: the verdict words are `sym`s.
#[test]
fn vector_54_atom() {
    let i = echo::interval::Interval::verdict(
        "verdict",
        echo::interval::Side::Word("clear"),
        echo::interval::Side::Word("paradox"),
        "none",
    );
    assert_eq!(i.text(), field("54-interval-verdict-words.vector", "text"));
    assert_eq!(
        hex(&address::atom(&Tau::song_interval(), &i.atom())),
        field("54-interval-verdict-words.vector", "blake3")
    );
}

/// A W performance with a `dark 2` claim for a lit source: R5 leaves its
/// runs to check 10 (R2's `dark` line prints).
#[test]
fn a_dark_claim_on_a_lit_w_source() {
    let (t, _) = fixture("pos-v04");
    let mut certificate = t.certificate.clone();
    certificate.extend_from_slice(b"dark         2 at 1:1\n");
    let a = run(&Triple { certificate, ..t });
    assert!(lines(&a)[0].starts_with("dissonant "));
    assert!(intervals(&a)
        .iter()
        .any(|l| l.starts_with("interval verdict dark ")));
}

// ------------------------------------------------------------ Q61, W4

/// Note §6.5 R2 at mirror 7f720973 (Q61; fixpoint §5.0.1 item 6, narrowed):
/// every argument prints in the spelling pact reads back. A `sym` that
/// reads as a bare pact name (lowercase first, name characters, not `not`
/// or `requires`) stays bare; any other `sym` prints `sym "…"` (`\"`, `\\`
/// the only escapes); `nat N`, `addr <hex>`, `bytes "<hex>"` always print
/// typed. So the record is injective (W4): `f(sym "a, b")` is one line, never
/// `f(a, b)`.
#[test]
fn the_record_spells_every_argument() {
    let addr = format!("{}01", "0".repeat(62));
    let src = format!(
        "fact e(a)\nfact e(a_1)\nfact e(sym \"a, b\")\nfact e(sym \"Ab\")\nfact e(sym \"not\")\nfact e(sym \"requires\")\nfact e(sym \"q\\\"\\\\\")\nfact e(nat 7)\nfact e(addr {addr})\nfact e(bytes \"beef\")\nrule r f(?x) requires e(?x)\n"
    );
    let p = verdict::record_text(src.as_bytes(), "s").expect("derives");
    let mut want: Vec<String> = [
        "f(a)".to_string(),
        "f(a_1)".into(),
        "f(sym \"a, b\")".into(),
        "f(sym \"Ab\")".into(),
        "f(sym \"not\")".into(),
        "f(sym \"requires\")".into(),
        "f(sym \"q\\\"\\\\\")".into(),
        "f(nat 7)".into(),
        format!("f(addr {addr})"),
        "f(bytes \"beef\")".into(),
    ]
    .into_iter()
    .collect();
    want.sort();
    let mut text = String::from(
        "verdict     clear\nfile        \"s\"\nshaped_by   none\ntrue        10\nundefined   0\nfindings    0\n\n",
    );
    for t in &want {
        text.push_str(&format!("true        {t}\n"));
    }
    assert_eq!(p, text);
    // Injective (W4): the bare spelling of `sym "a, b"` would read back as
    // another atom, two arguments; typed-corpus-unheard's `bytes` record
    // agrees in a whole replay (r4's and r5's fixture tables).
    assert!(!p.contains("f(a, b)"), "{p}");
    assert_ne!(line_hash("true f(a, b)"), line_hash("true f(sym \"a, b\")"));
}

/// A finding's key and values print in the same spelling (Note §6.5 R2):
/// a `nat` value and a non-name `sym` key, the hub the least value by its
/// spelled text.
#[test]
fn findings_are_spelled_too() {
    let p = verdict::record_text(
        b"fact p(sym \"K\", nat 2)\nfact p(sym \"K\", nat 10)\nfunctional p(1) -> 2\n",
        "s",
    )
    .expect("derives");
    assert_eq!(
        p,
        "verdict     paradox\nfile        \"s\"\nshaped_by   functional p(1) -> 2\ntrue        >= 0\nundefined   0\nfindings    1\n\nfinding     functional p key(sym \"K\") nat 10 nat 2\nshadow      p\n"
    );
}

// ------------------------------------------------------- Q66, W forced

/// Note §6.7 H2 at mirror 7f720973 (Q66): W's light truths come from the
/// alternating fixpoint in which under-runs neither use a removable atom
/// nor let `not` hold on one, and each over-run takes as given, with the
/// facts, "the removable atoms the run had": those among the well-founded
/// model's true and undefined atoms.
///
/// The first source is the one R6 waited on: a paradox on `p` reaches the
/// declared `q` through `not` (the third term), so `q(k, a)` is removable
/// and not light.
///
/// The second guards both of Seam's mutants (his OPEN 2 at a412b4f8): `r`
/// is declared and in `U` (`r(b, u)` is undefined), so every `r` atom is
/// removable. `y` is true by `r(a, t)` and by `not x`, where `x` needs the
/// undefined `r(b, u)`: with the true removable atoms only, the over-run
/// lacks `x` and `y` would be light. `y3` needs `not x3`, `x3` the false
/// `r(c, v)`, which `not z` derives once `z`'s only derivation (by `r(a,
/// t)`) is forced out: with every removable atom allowed, the over-run has
/// `x3` and `y3` would not be light. `w` is true by `not r(d, e)`, an
/// atom no run has, but removable, so no under-run lets that `not` hold:
/// `w` isn't light (a mutant that lets it hold survived without it). Only
/// `y3` is.
#[test]
fn w_forced_run() {
    let p = verdict::record_text(
        b"fact p(k, one)\nfact p(k, two)\nfact c(k, a)\nrule s q(?k, ?v) requires c(?k, ?v), not p(?k, three)\nfunctional p(1) -> 2\nfunctional q(1) -> 2\n",
        "s",
    )
    .expect("derives");
    assert_eq!(
        p,
        "verdict     paradox\nfile        \"s\"\nshaped_by   functional p(1) -> 2\ntrue        >= 0\nundefined   0\nfindings    1\n\nfinding     functional p key(k) one two\nshadow      p\nshadow      q\n"
    );
    let src = "\
fact r(a, t)
rule a1 m requires not n
rule a2 n requires not m
rule ru r(b, u) requires m
rule rx x requires r(b, u)
rule y1 y requires r(a, t)
rule y2 y requires not x
rule z1 z requires r(a, t)
rule r3 r(c, v) requires not z
rule x3 x3 requires r(c, v)
rule y3 y3 requires not x3
rule w1 w requires not r(d, e)
functional r(1) -> 2
";
    let p = verdict::record_text(src.as_bytes(), "s").expect("derives");
    assert_eq!(
        p,
        "verdict     uncertain\nfile        \"s\"\nshaped_by   none\ntrue        >= 1\nundefined   4\nfindings    0\n\ntrue        y3\nundefined   m\nundefined   n\nundefined   r(b, u)\nundefined   x\nshadow      r\nshadow      w\nshadow      x\nshadow      x3\nshadow      y\nshadow      y3\nshadow      z\n"
    );
}
