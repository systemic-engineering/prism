//! R-receipt (prism-036): echo replays a mirror `query` receipt
//! (docs/spec/echo.md §12).
//!
//! The spec is mirror's S-f (gate audit `2026-12-08-seam-vertical-read-gate`
//! l. 54, with S-b, S-d) and the attack audit's C2, C3 and §21–§32, at
//! `reed/ship`. The data is Seam's 42 vectors in
//! docs/spec/echo-vectors/receipt (receipt, fixture store, `expect`), read as
//! files: the 42, and Seam's 11 for Mara's five chosen cases (`3f21da7`,
//! g01–g08x; the binary equals S-f on all of them). The two commas the
//! README measured are spec now: Mara's S-f addendum (identity
//! `07572dac759`, mirror-050's Response) states G (the read order) and R
//! (`record` = BLAKE3 of pact's record P of B, label `query`). echo derives
//! G, and R's B; P is pact's record text, which certificate replay R6
//! prints (`echo::verdict::record_text`). Every vector is compared with its
//! `expect`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use echo::receipt::{
    composed, reads, replay, Call, Fault, Finding, Hole, Kind, Line, Oid, Read, Reason, Receipt,
    Store, Unfit, Verdict,
};
use echo::sha256::sha256;
use echo::verdict::record_text;
use echo::zlib::inflate;
use echo::Position;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../docs/spec/echo-vectors/receipt")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn oid(s: &str) -> Oid {
    core::array::from_fn(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex"))
}

/// A vector file's `key  value` lines (key, then the value after its padding).
fn fields(text: &str) -> Vec<(&str, &str)> {
    text.lines()
        .map(|l| match l.split_once(' ') {
            Some((k, v)) => (k, v.trim_start()),
            None => (l, ""),
        })
        .collect()
}

fn field<'a>(f: &[(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    f.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// The vectors' quoting: `"` … `"`, with `\"` and `\\` (S-f, "escaped").
fn unquote(s: &str) -> String {
    let inner = s
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .expect("quoted");
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' {
            chars.next().expect("escape")
        } else {
            c
        });
    }
    out
}

/// A bare sha256 repository of loose objects, as the fixtures are.
struct Repo(PathBuf);

impl Store for Repo {
    fn loose(&self, oid: &Oid) -> Option<Vec<u8>> {
        let h = hex(oid);
        fs::read(self.0.join("objects").join(&h[..2]).join(&h[2..])).ok()
    }
}

/// `<id>/call`: `repo`, `q`, `cut`, one `path` per selected path.
fn call(v: &Path) -> (Call, Repo) {
    let text = fs::read_to_string(v.join("call")).expect("call");
    let f = fields(&text);
    let repo = field(&f, "repo").expect("repo");
    let call = Call {
        q: unquote(field(&f, "q").expect("q")),
        cut: oid(field(&f, "cut").expect("cut")),
        paths: f
            .iter()
            .filter(|(k, _)| *k == "path")
            .map(|(_, v)| unquote(v))
            .collect(),
    };
    (
        call,
        Repo(dir().join("fixtures").join(format!("{repo}.git"))),
    )
}

fn vectors() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir())
        .expect("vectors")
        .map(|e| e.expect("entry").path())
        .filter(|p| p.join("expect").is_file())
        .collect();
    v.sort();
    v
}

fn name(p: &Path) -> &str {
    p.file_name().and_then(|n| n.to_str()).expect("name")
}

/// What `expect` says, in echo's terms.
fn expected(v: &Path) -> Verdict {
    let text = fs::read_to_string(v.join("expect")).expect("expect");
    let f = fields(&text);
    match field(&f, "verdict").expect("verdict") {
        "True(Match)" => Verdict::True(Finding::Match),
        "True(Mismatch)" => Verdict::True(Finding::Mismatch {
            at: field(&f, "where")
                .and_then(|w| w.strip_prefix("line "))
                .expect("where")
                .parse()
                .expect("line"),
            expected: unquote(field(&f, "expected").expect("expected")),
            found: unquote(field(&f, "found").expect("found")),
        }),
        "Maybe" => {
            let (word, addr) = field(&f, "reason")
                .and_then(|r| r.split_once(' '))
                .expect("reason");
            Verdict::Maybe(match word {
                "absent" => Reason::Absent(oid(addr)),
                "store-local" => Reason::StoreLocal(oid(addr)),
                other => panic!("{}: reason {other}", v.display()),
            })
        }
        "False" => Verdict::False(Hole {
            at: Position { line: 0, column: 0 },
            what: Unfit::Empty,
        }),
        other => panic!("{}: verdict {other}", v.display()),
    }
}

fn arm(v: &Verdict) -> &'static str {
    match v {
        Verdict::True(Finding::Match) => "True(Match)",
        Verdict::True(Finding::Mismatch { .. }) => "True(Mismatch)",
        Verdict::Maybe(_) => "Maybe",
        Verdict::False(_) => "False",
    }
}

fn answer(v: &Path) -> Verdict {
    let (call, repo) = call(v);
    replay(&fs::read(v.join("receipt")).expect("receipt"), &call, &repo)
}

/// Every vector: echo's verdict is its `expect` (a `False`'s hole is pinned
/// in `every_non_canonical_receipt_is_false_at_its_hole`). Since R6 prints
/// P, none is pending: the 22 that waited on `record` (m01–m12, x07,
/// g02–g09) are compared like the rest. MEASURED counts per verdict. 58
/// since Seam's `7ff4964` (m09-spec-1, -2: §6.5 R2's records; m09-1, -2
/// now the binary's refuted record, `True(Mismatch)` at line 8) and Taut's
/// `e80d332` (g09-fixed, the fixed wall's receipt).
#[test]
fn every_vector_answers_its_expect() {
    let all = vectors();
    assert_eq!(all.len(), 58);
    let index = fs::read_to_string(dir().join("INDEX")).expect("INDEX");
    let listed: Vec<&str> = index.lines().map(|l| fields(l)[0].0).collect();
    let mut names: Vec<&str> = all.iter().map(|p| name(p)).collect();
    let mut sorted = listed.clone();
    sorted.sort();
    names.sort();
    assert_eq!(names, sorted, "INDEX lists every vector directory");

    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for v in &all {
        let n = name(v);
        let got = answer(v);
        *counts.entry(arm(&got)).or_default() += 1;
        let want = expected(v);
        match (&got, &want) {
            (Verdict::False(_), Verdict::False(_)) => {}
            _ => assert_eq!(got, want, "{n}"),
        }
    }
    eprintln!("R-receipt, MEASURED: {counts:?}; 58 against expect");
    assert_eq!(
        counts.into_iter().collect::<Vec<_>>(),
        vec![
            ("False", 16),
            ("Maybe", 3),
            ("True(Match)", 22),
            ("True(Mismatch)", 17)
        ]
    );
    // g09-binary is mirror's binary, which fetches the odd tree and blob:
    // refuted at line 5 (the engine bug is Taut's), whatever P says.
    let Verdict::True(Finding::Mismatch { at, .. }) =
        answer(&dir().join("g09-unknown-entry-mode-binary"))
    else {
        panic!("g09-binary is a mismatch")
    };
    assert_eq!(at, 5);
}

/// G decides the read order (Mara's addendum G1–G5), so the order vectors
/// are refutations; R's `record` is BLAKE3 of P, which R6 prints, so an
/// honest receipt is a Match. `Maybe(unreplayed record)` stays for a
/// source R6 has no method for yet (`receipt::record`).
#[test]
fn g_decides_the_order_and_r_waits_on_p() {
    let v = dir();
    for x in [
        "x01-read-order",
        "x01b-read-order-breadth-first",
        "x01c-read-order-per-path-chain",
        "x02-extra-read",
        "x03-missing-read",
    ] {
        assert_eq!(arm(&answer(&v.join(x))), "True(Mismatch)", "{x}");
    }
    assert_eq!(
        answer(&v.join("m01-one-file")),
        Verdict::True(Finding::Match)
    );
    assert_eq!(format!("{}", Reason::Unreplayed), "unreplayed record");
}

/// G, as echo derives it: the commit; trees first-need, walking the paths in
/// selection order, each address once; then one blob line per path. It isn't
/// a sort of the prefixes: `a-b/x` before `a/y` reads root, `a-b`, `a`.
#[test]
fn g_is_first_need_in_selection_order_not_a_prefix_sort() {
    let mut m = Mem::default();
    let x = m.put("blob", b"fact ok(x)\n");
    let y = m.put("blob", b"fact ok(y)\n");
    let ab = m.tree(&[("100644", "x", x)]);
    let a = m.tree(&[("100644", "y", y)]);
    let root = m.tree(&[("40000", "a", a), ("40000", "a-b", ab)]);
    let c = m.commit(root);
    let call = call_of(c, &["a-b/x", "a/y"]);
    let tree = |o| Read {
        oid: o,
        kind: Kind::Tree,
        path: None,
        fault: None,
    };
    let blob = |o, p: &str| Read {
        oid: o,
        kind: Kind::Blob,
        path: Some(p.into()),
        fault: None,
    };
    let commit = Read {
        oid: c,
        kind: Kind::Commit,
        path: None,
        fault: None,
    };
    assert_eq!(
        reads(&call, &m),
        (
            vec![
                commit,
                tree(root),
                tree(ab),
                tree(a),
                blob(x, "a-b/x"),
                blob(y, "a/y")
            ],
            vec![]
        )
    );
    let lines: Vec<String> = [
        r(c, "commit"),
        r(root, "tree"),
        r(ab, "tree"),
        r(a, "tree"),
        r(x, "blob \"a-b/x\""),
        r(y, "blob \"a/y\""),
    ]
    .into();
    assert_eq!(
        replay(&receipt(&m, &call, &lines), &call, &m),
        Verdict::True(Finding::Match)
    );
    // the prefixes sorted: `a` before `a-b` is refuted at line 5
    let sorted: Vec<String> = [
        r(c, "commit"),
        r(root, "tree"),
        r(a, "tree"),
        r(ab, "tree"),
        r(x, "blob \"a-b/x\""),
        r(y, "blob \"a/y\""),
    ]
    .into();
    assert_eq!(
        replay(&receipt(&m, &call, &sorted), &call, &m),
        line(
            5,
            format!("read        {}", r(ab, "tree")),
            format!("read        {}", r(a, "tree"))
        )
    );
}

/// R's B (Mara's addendum R): the bytes of every unfaulted blob line in read
/// order, then `q`, one LF between consecutive items, all verbatim; with no
/// blob, `q`.
#[test]
fn r_composes_b() {
    assert_eq!(composed(&[], "q"), b"q".to_vec());
    assert_eq!(
        composed(&[b"fact ok(a)\n"], "q"),
        b"fact ok(a)\n\nq".to_vec()
    );
    assert_eq!(composed(&[b"x", b"y\n"], "q"), b"x\ny\n\nq".to_vec());
}

/// Mara's five choices, now measured (g01–g08x), on a synthetic store: a
/// repeated path is refused and nothing is read; an intermediate blob stops
/// at the root; two paths with one blob read it twice; one tree under two
/// directories is read once. And the sixth, decided in her second S-f
/// addendum (identity `e9b7b7e4f20`, (c)): a tree entry whose mode isn't one
/// of S-d's five, at any segment of a selected path, makes that path `maybe`
/// (mode); nothing is fetched for it and no read line is written, as for a
/// link; the tree that holds it parsed, so it isn't `malformed`, and its
/// other entries resolve. The path's `maybe` is about the answer, not the
/// receipt: one that agrees is a Match by S-f (Seam's g09), so in echo it
/// waits only on `record`; one that differs is refuted like any other.
#[test]
fn the_five_choices_and_the_entry_mode() {
    let mut m = Mem::default();
    let x = m.put("blob", b"fact ok(x)\n");
    let t = m.tree(&[("100644", "x", x)]);
    let root = m.tree(&[("100644", "f", x), ("40000", "s", t), ("40000", "u", t)]);
    let c = m.commit(root);
    let matched = Verdict::True(Finding::Match);
    // G0: refused, nothing read; any receipt's first read is one too many
    for paths in [
        &["f", "f"][..],
        &["s/x", "f"],
        &["/f"],
        &["s//x"],
        &["./f"],
        &["s/../f"],
        &[""],
        &["f/"],
    ] {
        assert_eq!(reads(&call_of(c, paths), &m), (vec![], vec![]), "{paths:?}");
    }
    let call = call_of(c, &["s/x", "u/x"]);
    let refused = call_of(c, &["u/x", "s/x"]);
    assert_eq!(
        replay(&receipt(&m, &call, &[r(c, "commit")]), &refused, &m),
        line(
            3,
            "selection   \"u/x\"".into(),
            format!("read        {}", r(c, "commit"))
        )
    );
    // G3: an intermediate blob (`f` is a file)
    let call = call_of(c, &["f/x"]);
    assert!(reads(&call, &m).1.is_empty());
    assert_eq!(
        replay(
            &receipt(&m, &call, &[r(c, "commit"), r(root, "tree")]),
            &call,
            &m
        ),
        matched
    );
    // G5: two paths, one blob address, two lines
    let call = call_of(c, &["f", "s/x"]);
    let lines = [
        r(c, "commit"),
        r(root, "tree"),
        r(t, "tree"),
        r(x, "blob \"f\""),
        r(x, "blob \"s/x\""),
    ];
    assert_eq!(replay(&receipt(&m, &call, &lines), &call, &m), matched);
    // G2: one tree under two directories, one line
    let call = call_of(c, &["s/x", "u/x"]);
    let (got, maybe) = reads(&call, &m);
    assert_eq!(
        (got.iter().filter(|g| g.oid == t).count(), maybe.len()),
        (1, 0)
    );
    let lines = [
        r(c, "commit"),
        r(root, "tree"),
        r(t, "tree"),
        r(x, "blob \"s/x\""),
        r(x, "blob \"u/x\""),
    ];
    assert_eq!(replay(&receipt(&m, &call, &lines), &call, &m), matched);
    // a mode outside S-d's (Mara (c)): the path is maybe (mode), no read
    // line for it, the tree not malformed, its other entries resolved; at
    // the last segment (`o/x`) and at an inner one (`p/x`)
    let y = m.put("blob", b"fact ok(y)\n");
    let odd = m.tree(&[("100664", "x", x), ("100644", "y", y)]);
    let r2 = m.tree(&[("100644", "f", x), ("40000", "o", odd), ("100664", "p", t)]);
    let c2 = m.commit(r2);
    let call = call_of(c2, &["f", "o/x", "o/y", "p/x"]);
    let (got, maybe) = reads(&call, &m);
    assert_eq!(maybe, vec!["o/x".to_string(), "p/x".to_string()]);
    let honest = [
        r(c2, "commit"),
        r(r2, "tree"),
        r(odd, "tree"),
        r(x, "blob \"f\""),
        r(y, "blob \"o/y\""),
    ];
    assert_eq!(
        got.iter()
            .map(|g| Line::Read(g.clone()).to_string())
            .collect::<Vec<_>>(),
        honest
            .iter()
            .map(|l| format!("read        {l}"))
            .collect::<Vec<_>>()
    );
    assert_eq!(replay(&receipt(&m, &call, &honest), &call, &m), matched);
    // the odd tree's line dropped: refuted, never a Maybe
    let wrong = [
        r(c2, "commit"),
        r(r2, "tree"),
        r(x, "blob \"f\""),
        r(y, "blob \"o/y\""),
    ];
    assert_eq!(
        replay(&receipt(&m, &call, &wrong), &call, &m),
        line(
            5,
            format!("read        {}", r(odd, "tree")),
            format!("read        {}", r(x, "blob \"f\""))
        )
    );
    // the odd tree claimed malformed: refuted at its line
    let claimed = [
        r(c2, "commit"),
        r(r2, "tree"),
        r(odd, "tree unreadable: malformed"),
        r(x, "blob \"f\""),
        r(y, "blob \"o/y\""),
    ];
    assert_eq!(
        replay(&receipt(&m, &call, &claimed), &call, &m),
        line(
            5,
            format!("read        {}", r(odd, "tree")),
            format!("read        {}", r(odd, "tree unreadable: malformed"))
        )
    );
    // a blob line for the odd entry: refuted where the wall wrote `o/y`
    let fetched = [
        r(c2, "commit"),
        r(r2, "tree"),
        r(odd, "tree"),
        r(x, "blob \"f\""),
        r(x, "blob \"o/x\""),
        r(y, "blob \"o/y\""),
    ];
    assert_eq!(
        arm(&replay(&receipt(&m, &call, &fetched), &call, &m)),
        "True(Mismatch)"
    );
    let mut bytes = receipt(&m, &call, &honest);
    let at = bytes
        .windows(9)
        .position(|w| w == b"scope    ")
        .expect("scope");
    bytes[at + 12] = b'7';
    assert_eq!(arm(&replay(&bytes, &call, &m)), "True(Mismatch)");
}

/// The arms in terni 0.9's words, as wire strings: `true`, `maybe`, `false`.
/// Never "passed".
#[test]
fn the_arms_are_true_maybe_false() {
    let v = dir();
    let status = |id: &str| answer(&v.join(id)).status();
    assert_eq!(status("x06-bad-question-hash"), "true");
    assert_eq!(status("y01-unrecorded-read"), "maybe");
    assert_eq!(status("f09-empty"), "false");
    let a = oid("8c2bb1aa67b6adc8103483e60f8f10f493089f9da0dcfb769bd999cdff36210c");
    assert_eq!(
        format!("{}", Reason::Absent(a)),
        "absent 8c2bb1aa67b6adc8103483e60f8f10f493089f9da0dcfb769bd999cdff36210c"
    );
    assert_eq!(
        format!("{}", Reason::StoreLocal(a)),
        "store-local 8c2bb1aa67b6adc8103483e60f8f10f493089f9da0dcfb769bd999cdff36210c"
    );
}

/// W4, one printing: every receipt that reads prints back byte for byte.
#[test]
fn every_receipt_that_reads_prints_back_byte_for_byte() {
    let mut n = 0;
    for v in vectors() {
        let bytes = fs::read(v.join("receipt")).expect("receipt");
        if let Ok(r) = Receipt::read(&bytes) {
            assert_eq!(r.print().as_bytes(), &bytes[..], "{}", name(&v));
            n += 1;
        }
    }
    assert_eq!(n, 42);
}

fn hole(line: usize, column: usize, what: Unfit) -> Hole {
    Hole {
        at: Position { line, column },
        what,
    }
}

/// W4's other half: a receipt that isn't canonical doesn't read, and the
/// hole is located (never repaired).
#[test]
fn every_non_canonical_receipt_is_false_at_its_hole() {
    let table = [
        ("f01-key-padding", hole(2, 12, Unfit::Padding)),
        ("f02-uppercase-hex", hole(2, 13, Unfit::Uppercase)),
        ("f03-unknown-key", hole(3, 1, Unfit::Key)),
        (
            "f04-trailing-space",
            hole(8, 77, Unfit::Expected("end of line")),
        ),
        ("f05-crlf", hole(1, 77, Unfit::Control)),
        ("f06-no-final-lf", hole(8, 77, Unfit::Unended)),
        ("f07-path-unquoted", hole(5, 83, Unfit::Expected("\""))),
        ("f08-kinds-out-of-order", hole(4, 1, Unfit::Order)),
        ("f09-empty", hole(1, 1, Unfit::Empty)),
        ("f10-two-cuts", hole(2, 1, Unfit::Order)),
        ("f11-short-hash", hole(8, 76, Unfit::Hex)),
        ("f12-scope-leading-zero", hole(7, 13, Unfit::Count)),
        ("f13-unknown-fault-word", hole(5, 109, Unfit::Fault)),
        ("f14-raw-control-in-path", hole(5, 85, Unfit::Control)),
        ("f15-not-utf8", hole(8, 77, Unfit::Utf8)),
        ("g01-repeated-path", hole(7, 13, Unfit::Selection)),
    ];
    for (id, h) in table {
        assert_eq!(answer(&dir().join(id)), Verdict::False(h), "{id}");
    }
}

const CUT: &str = "7d9fcbb8486560d1991e6b9d10cbb932ba49ee4e98a8d044d34bd1aebdb01ce0";
const QUESTION: &str = "f28db25ee0c7487a4c4583e7b6e80eb56ecf82446d7d0b4407654f843b53a4c3";
const RECORD: &str = "833ece6f3d6bafd0e375c42e8e4c2778d3407660fcc8155ee56241b871a0bf16";

fn read_text(s: &str) -> Result<Receipt, Hole> {
    Receipt::read(s.as_bytes())
}

/// The grammar's other holes, each located.
#[test]
fn the_grammar_refuses_each_hole_where_it_stands() {
    let head = format!("cut         {CUT}\nquestion    {QUESTION}\n");
    let tail = format!("scope       0\nrecord      {RECORD}\n");
    let with = |mid: &str| read_text(&format!("{head}{mid}{tail}"));
    assert_eq!(read_text(&head), Err(hole(3, 1, Unfit::Short)));
    // the selection: S-b's paths, strictly increasing (G0)
    for (sel, at) in [
        ("\"b\"\nselection   \"a\"", (4, 13)),
        // bytewise (Mara's second addendum (a)): `B` is 0x42, before `a`
        ("\"a\"\nselection   \"B\"", (4, 13)),
        ("\"a\"\nselection   \"a\"", (4, 13)),
        ("\"/a\"", (3, 13)),
        ("\"a//b\"", (3, 13)),
        ("\"./a\"", (3, 13)),
        ("\"a/..\"", (3, 13)),
        ("\"\"", (3, 13)),
        ("\"a/\"", (3, 13)),
    ] {
        assert_eq!(
            with(&format!("selection   {sel}\n")),
            Err(hole(at.0, at.1, Unfit::Selection)),
            "{sel}"
        );
    }
    assert_eq!(read_text("\n"), Err(hole(1, 1, Unfit::Key)));
    assert_eq!(
        with(&format!("read        {CUT} blobby\n")),
        Err(hole(3, 78, Unfit::Kind))
    );
    assert_eq!(
        with(&format!("read        {CUT} tree \"x\"\n")),
        Err(hole(3, 82, Unfit::Expected(" unreadable: ")))
    );
    assert_eq!(
        with("selection   \"a\\x\"\n"),
        Err(hole(3, 15, Unfit::Escape))
    );
    assert_eq!(
        with("selection   \"abc\n"),
        Err(hole(3, 17, Unfit::Expected("\"")))
    );
    assert_eq!(
        with("selection   \"a\u{2028}\"\n"),
        Err(hole(3, 15, Unfit::Control))
    );
    assert_eq!(
        with("selection   \"a\u{85}\"\n"),
        Err(hole(3, 15, Unfit::Control))
    );
    assert_eq!(
        read_text(&format!(
            "{head}scope       18446744073709551616\nrecord      {RECORD}\n"
        )),
        Err(hole(3, 13, Unfit::Count))
    );
    assert_eq!(
        read_text(&format!("{head}scope      1\nrecord      {RECORD}\n")),
        Err(hole(3, 12, Unfit::Padding))
    );
    assert_eq!(
        read_text(&format!("{head}scope       \nrecord      {RECORD}\n")),
        Err(hole(3, 13, Unfit::Count))
    );
    assert_eq!(
        read_text(&format!("{head}scope       x\nrecord      {RECORD}\n")),
        Err(hole(3, 13, Unfit::Count))
    );
    assert_eq!(
        read_text(&format!("cut          {CUT}\n")),
        Err(hole(1, 13, Unfit::Padding))
    );
    assert_eq!(
        read_text(&format!("cut         {}\n", &CUT[..10])),
        Err(hole(1, 23, Unfit::Hex))
    );
    // the quoting round-trips: `"` and `\` escaped, other text verbatim
    let r = with("selection   \"a\\\"\\\\b é\"\n").expect("reads");
    assert_eq!(r.lines[2], Line::Selection("a\"\\b é".into()));
    assert_eq!(
        r.print(),
        format!("{head}selection   \"a\\\"\\\\b é\"\n{tail}")
    );
    let r = with(&format!("read        {CUT} commit unreadable: re-hash\n")).expect("reads");
    assert_eq!(
        r.lines[2],
        Line::Read(Read {
            oid: oid(CUT),
            kind: Kind::Commit,
            path: None,
            fault: Some(echo::receipt::Fault::ReHash),
        })
    );
}

// ── echo's own store reader: SHA-256 and zlib ───────────────────────────────

/// FIPS 180-4's examples, and padding's edges; digests from Python's
/// hashlib and `shasum -a 256` (stock tools, MEASURED 2026-12-09).
#[test]
fn sha256_known_answers() {
    let kat: [(&[u8], &str); 4] = [
        (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
        (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
        (
            b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
        ),
        (
            b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu",
            "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
        ),
    ];
    for (m, d) in kat {
        assert_eq!(hex(&sha256(m)), d);
    }
    let a = [
        (
            55,
            "9f4390f8d30c2dd92ec9f095b65e2b9ae9b0a925a5258e241c9f1e910f734318",
        ),
        (
            56,
            "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a",
        ),
        (
            63,
            "7d3e74a05d7db15bce4ad9ec0658ea98e3f06eeecf16b4c6fff2da457ddc2f34",
        ),
        (
            64,
            "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb",
        ),
        (
            65,
            "635361c48bb9eab14198e76ea8ab7f1a41685d6ad62aa9146d301d4f17eb0ae0",
        ),
        (
            119,
            "31eba51c313a5c08226adf18d4a359cfdfd8d2e816b13f4af952f7ea6584dcfb",
        ),
        (
            120,
            "2f3d335432c70b580af0e8e1b3674a7c020d683aa5f73aaaedfdc55af904c21c",
        ),
        (
            128,
            "6836cf13bac400e9105071cd6af47084dfacad4e5e302c94bfed24e013afb73e",
        ),
        (
            1_000_000,
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0",
        ),
    ];
    for (n, d) in a {
        assert_eq!(hex(&sha256(&vec![b'a'; n])), d, "a × {n}");
    }
}

/// Every loose object in the fixtures inflates, and every one but
/// `one-forged`'s blob re-hashes to its name (W1, in echo's own reader).
#[test]
fn every_fixture_object_inflates_and_all_but_the_forged_one_rehash() {
    let (mut whole, mut forged) = (0, Vec::new());
    for repo in fs::read_dir(dir().join("fixtures")).expect("fixtures") {
        let objects = repo.expect("repo").path().join("objects");
        for fan in fs::read_dir(&objects).expect("objects") {
            let fan = fan.expect("fan").path();
            if !fan.is_dir() || fan.file_name().is_some_and(|n| n.len() != 2) {
                continue;
            }
            for obj in fs::read_dir(&fan).expect("fan") {
                let obj = obj.expect("object").path();
                let addr = format!("{}{}", name(&fan), name(&obj));
                let raw = inflate(&fs::read(&obj).expect("object")).expect("inflates");
                if hex(&sha256(&raw)) == addr {
                    whole += 1;
                } else {
                    forged.push(obj);
                }
            }
        }
    }
    assert_eq!(whole, 73);
    let mut forged: Vec<String> = forged
        .iter()
        .map(|p| {
            let s = p.to_string_lossy();
            s[s.find("fixtures/").expect("fixtures") + 9..].to_string()
        })
        .collect();
    forged.sort();
    assert_eq!(
        forged,
        [
            "nested-tree-forged.git/objects/4b/36ea693cabeb64231c43b7c5b0b0355b6febdc5563471c01d5e04986b2c437",
            "one-forged.git/objects/8c/2bb1aa67b6adc8103483e60f8f10f493089f9da0dcfb769bd999cdff36210c",
        ]
    );
}

fn unhex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).expect("hex"))
        .collect()
}

/// RFC 1950/1951, each block type, from Python's zlib (MEASURED
/// 2026-12-09): stored (level 0), fixed Huffman with a back-reference
/// (level 1), and dynamic Huffman whose code lengths use 16, 17 and 18
/// (level 9 over 3000 bytes of a formula).
#[test]
fn inflate_each_block_type() {
    assert_eq!(
        inflate(&unhex(
            "7801010f00f0ff6563686f206769766573206261636b2c98058f"
        )),
        Some(b"echo gives back".to_vec())
    );
    assert_eq!(
        inflate(&unhex("78014b4dcec85748cf2c4b2d56484a4cce5628cf482c5128ce4855284f2c068be7e928a4a2aa0100dc7d1241")),
        Some(b"echo gives back what she was given, echo gives back".to_vec())
    );
    let formula: Vec<u8> = (0..3000u32)
        .map(|i| ((i * i / 7 + i / 13) % 23) as u8 + 97)
        .collect();
    assert_eq!(inflate(&unhex(DYNAMIC)), Some(formula));
}

/// A stream that isn't exactly one zlib stream is no object.
#[test]
fn inflate_refuses_what_isnt_one_zlib_stream() {
    let good = unhex("7801010f00f0ff6563686f206769766573206261636b2c98058f");
    let with = |i: usize, b: u8| {
        let mut s = good.clone();
        s[i] = b;
        s
    };
    assert_eq!(inflate(&[]), None);
    assert_eq!(inflate(&[0x78]), None);
    assert_eq!(inflate(&with(0, 0x79)), None, "CM isn't 8");
    assert_eq!(inflate(&with(1, 0x21)), None, "FDICT, and the check");
    assert_eq!(inflate(&with(1, 0x02)), None, "the check");
    assert_eq!(inflate(&with(5, 0xf1)), None, "NLEN isn't LEN's complement");
    assert_eq!(inflate(&with(25, 0x8e)), None, "Adler-32");
    let mut long = good.clone();
    long.push(0);
    assert_eq!(inflate(&long), None, "a byte after the stream");
    assert_eq!(inflate(&good[..good.len() - 1]), None, "cut short");
    assert_eq!(inflate(&[0x78, 0x01, 0x07]), None, "BTYPE 3");
    // a fixed block: length code 257 (0000001), then distance code 30
    // (11110), which §3.2.6 says never occurs: no code of any length
    assert_eq!(
        inflate(&[0x78, 0x01, 0x03, 0x3e, 0x00, 0x00]),
        None,
        "distance 30"
    );
    // two stored blocks, the first not final: "a" then "b"
    let two = [
        0x78, 0x01, 0x00, 0x01, 0x00, 0xfe, 0xff, b'a', 0x01, 0x01, 0x00, 0xfe, 0xff, b'b', 0x01,
        0x26, 0x00, 0xc4,
    ];
    assert_eq!(inflate(&two), Some(b"ab".to_vec()), "two blocks");
}

// ── synthetic stores: what the vectors don't reach ───────────────────────────

fn adler32(b: &[u8]) -> u32 {
    let (mut a, mut s) = (1u32, 0u32);
    for x in b {
        a = (a + u32::from(*x)) % 65521;
        s = (s + a) % 65521;
    }
    (s << 16) | a
}

/// One stored block: the loose file of `raw` (raw < 64 KiB).
fn zlib_stored(raw: &[u8]) -> Vec<u8> {
    let len = raw.len() as u16;
    let mut out = vec![0x78, 0x01, 0x01];
    out.extend_from_slice(&len.to_le_bytes());
    out.extend_from_slice(&(!len).to_le_bytes());
    out.extend_from_slice(raw);
    out.extend_from_slice(&adler32(raw).to_be_bytes());
    out
}

#[derive(Default)]
struct Mem(BTreeMap<Oid, Vec<u8>>);

impl Store for Mem {
    fn loose(&self, oid: &Oid) -> Option<Vec<u8>> {
        self.0.get(oid).cloned()
    }
}

impl Mem {
    /// Store `<kind> <size>\0<body>` under its SHA-256; give its address.
    fn put(&mut self, kind: &str, body: &[u8]) -> Oid {
        let mut raw = format!("{kind} {}\0", body.len()).into_bytes();
        raw.extend_from_slice(body);
        let a = sha256(&raw);
        self.0.insert(a, zlib_stored(&raw));
        a
    }

    fn tree(&mut self, entries: &[(&str, &str, Oid)]) -> Oid {
        let mut body = Vec::new();
        for (mode, name, a) in entries {
            body.extend_from_slice(format!("{mode} {name}\0").as_bytes());
            body.extend_from_slice(a);
        }
        self.put("tree", &body)
    }

    fn commit(&mut self, tree: Oid) -> Oid {
        self.put(
            "commit",
            format!("tree {}\nauthor e\n\nm\n", hex(&tree)).as_bytes(),
        )
    }
}

/// A receipt over `call`, as a wall writes it: cut, question, the given
/// read lines, then the selection and scope of the call, and the `record`
/// R gives for the blobs those lines read whole (Mara's R: BLAKE3 of pact's
/// record P of B under the label `query`; P is R6's,
/// `echo::verdict::record_text`).
fn receipt(m: &Mem, call: &Call, reads: &[String]) -> Vec<u8> {
    let blobs: Vec<Vec<u8>> = reads
        .iter()
        .filter(|r| r.split(' ').nth(1) == Some("blob") && !r.contains(" unreadable: "))
        .filter_map(|r| m.loose(&oid(r.split(' ').next().expect("oid"))))
        .map(|z| {
            let raw = inflate(&z).expect("inflates");
            let at = raw.iter().position(|&b| b == 0).expect("header");
            raw[at + 1..].to_vec()
        })
        .collect();
    let b = composed(
        &blobs.iter().map(Vec::as_slice).collect::<Vec<_>>(),
        &call.q,
    );
    let p = record_text(&b, "query").expect("R6 prints P");
    let record = hex(echo::address::hash(p.as_bytes()).as_slice());
    let mut s = format!(
        "cut         {}\nquestion    {}\n",
        hex(&call.cut),
        hex(echo::address::hash(call.q.as_bytes()).as_slice())
    );
    for r in reads {
        s += &format!("read        {r}\n");
    }
    for p in &call.paths {
        s += &format!("selection   \"{p}\"\n");
    }
    s += &format!("scope       {}\nrecord      {record}\n", call.paths.len());
    s.into_bytes()
}

fn line(at: usize, expected: String, found: String) -> Verdict {
    Verdict::True(Finding::Mismatch {
        at,
        expected,
        found,
    })
}

fn r(a: Oid, kind: &str) -> String {
    format!("{} {kind}", hex(&a))
}

/// A store of one file `a`: (store, commit, root, blob).
fn one() -> (Mem, Oid, Oid, Oid) {
    let mut m = Mem::default();
    let blob = m.put("blob", b"fact ok(a)\n");
    let root = m.tree(&[("100644", "a", blob)]);
    let c = m.commit(root);
    (m, c, root, blob)
}

fn call_of(cut: Oid, paths: &[&str]) -> Call {
    Call {
        q: "rule hop hop(?x) requires ok(?x)".into(),
        cut,
        paths: paths.iter().map(|p| p.to_string()).collect(),
    }
}

/// Lines the spec fixes: the cut, an order inside one path, a read past the
/// selection's, no reads at all; an honest receipt waits on P.
#[test]
fn single_path_refutations_are_located() {
    let (m, c, root, blob) = one();
    let call = call_of(c, &["a"]);
    let honest = [r(c, "commit"), r(root, "tree"), r(blob, "blob \"a\"")];
    assert_eq!(
        replay(&receipt(&m, &call, &honest), &call, &m),
        Verdict::True(Finding::Match)
    );
    // the cut line isn't the call's
    let other = call_of(root, &["a"]);
    assert_eq!(
        replay(&receipt(&m, &other, &honest), &call, &m),
        line(
            1,
            format!("cut         {}", hex(&c)),
            format!("cut         {}", hex(&root))
        )
    );
    // the blob before its tree
    let swapped = [r(c, "commit"), r(blob, "blob \"a\""), r(root, "tree")];
    assert_eq!(
        replay(&receipt(&m, &call, &swapped), &call, &m),
        line(
            4,
            format!("read        {}", r(root, "tree")),
            format!("read        {}", r(blob, "blob \"a\""))
        )
    );
    // no paths: the commit only (G1, G2), and a tree after it is a read too many
    let none = call_of(c, &[]);
    assert_eq!(
        replay(
            &receipt(&m, &none, &[r(c, "commit"), r(root, "tree")]),
            &none,
            &m
        ),
        line(
            4,
            "scope       0".into(),
            format!("read        {}", r(root, "tree"))
        )
    );
    // no reads at all: the commit is missing
    assert_eq!(
        replay(&receipt(&m, &none, &[]), &none, &m),
        line(
            3,
            format!("read        {}", r(c, "commit")),
            "scope       0".into()
        )
    );
    // an absent directory prefix: `not-there`, nothing past the root (G3)
    let gap = call_of(c, &["q/a"]);
    assert!(reads(&gap, &m).1.is_empty());
    assert_eq!(
        replay(
            &receipt(&m, &gap, &[r(c, "commit"), r(root, "tree")]),
            &gap,
            &m
        ),
        Verdict::True(Finding::Match)
    );
}

/// A typed constant in an atom the record prints (Note §6.5 R2 at mirror
/// 7f720973, Q61): P spells it as pact reads it back (`hop(nat 3)`), so
/// `record` is decided, never `Maybe`: an honest receipt is a Match, and a
/// `record` line from another printer (the binary prints `nat` bare) is
/// `True(Mismatch)` at the `record` line, echo's R2 line expected.
#[test]
fn a_typed_record_is_decided() {
    let mut m = Mem::default();
    let body = b"fact ok(nat 3)\n";
    let blob = m.put("blob", body);
    let root = m.tree(&[("100644", "a", blob)]);
    let c = m.commit(root);
    let call = call_of(c, &["a"]);
    let p = record_text(&composed(&[body], &call.q), "query").expect("R6 prints P");
    assert!(p.contains("\ntrue        hop(nat 3)\n"), "{p}");
    let mine = hex(echo::address::hash(p.as_bytes()).as_slice());
    let with = |record: &str| {
        format!(
            "cut         {}\nquestion    {}\nread        {}\nread        {}\nread        {}\nselection   \"a\"\nscope       1\nrecord      {record}\n",
            hex(&c),
            hex(echo::address::hash(call.q.as_bytes()).as_slice()),
            r(c, "commit"),
            r(root, "tree"),
            r(blob, "blob \"a\"")
        )
    };
    assert_eq!(
        replay(with(&mine).as_bytes(), &call, &m),
        Verdict::True(Finding::Match)
    );
    assert_eq!(
        replay(with(RECORD).as_bytes(), &call, &m),
        Verdict::True(Finding::Mismatch {
            at: 8,
            expected: format!("record      {mine}"),
            found: format!("record      {RECORD}"),
        })
    );
}

/// A B that R6 has no method for (W beside a hole that adds: R5's
/// `unknown shadow under W`, a `not` and a line that doesn't read):
/// `record` is `Maybe(unreplayed record)`, never a Match and never a
/// refutation. The only gap left in P since Q61 and Q66.
#[test]
fn a_record_r6_cannot_print_is_a_gap() {
    let mut m = Mem::default();
    let body = b"fact ok(a)\nrule n n requires not m\nfact X\n";
    let blob = m.put("blob", body);
    let root = m.tree(&[("100644", "a", blob)]);
    let c = m.commit(root);
    let call = call_of(c, &["a"]);
    assert_eq!(record_text(&composed(&[body], &call.q), "query"), None);
    let s = format!(
        "cut         {}\nquestion    {}\nread        {}\nread        {}\nread        {}\nselection   \"a\"\nscope       1\nrecord      {RECORD}\n",
        hex(&c),
        hex(echo::address::hash(call.q.as_bytes()).as_slice()),
        r(c, "commit"),
        r(root, "tree"),
        r(blob, "blob \"a\"")
    );
    assert_eq!(
        replay(s.as_bytes(), &call, &m),
        Verdict::Maybe(Reason::Unreplayed)
    );
}

/// A fault on a tree (Mara's fifth choice, measured by g03–g05): absent and
/// `missing` agree, and nothing under it is read; read whole or `re-hash`
/// over an absent tree is a gap. A commit's fault (m10–m12): one without its
/// tree line, or whose header lies, is `malformed`.
#[test]
fn faults_on_a_tree_and_a_commit() {
    let mut m = Mem::default();
    let gone = sha256(b"no such tree");
    let c = m.commit(gone);
    let call = call_of(c, &["a"]);
    assert_eq!(
        reads(&call, &m).0[1],
        Read {
            oid: gone,
            kind: Kind::Tree,
            path: None,
            fault: Some(Fault::Missing)
        }
    );
    for (claim, want) in [
        ("tree unreadable: missing", Verdict::True(Finding::Match)),
        ("tree", Verdict::Maybe(Reason::Absent(gone))),
        (
            "tree unreadable: re-hash",
            Verdict::Maybe(Reason::Absent(gone)),
        ),
    ] {
        assert_eq!(
            replay(
                &receipt(&m, &call, &[r(c, "commit"), r(gone, claim)]),
                &call,
                &m
            ),
            want,
            "{claim}"
        );
    }
    // a blob where the entry says tree: malformed, refuted when read whole
    let bad = m.put("blob", b"x");
    let mistaken = m.tree(&[("40000", "d", bad)]);
    let c2 = m.commit(mistaken);
    let call2 = call_of(c2, &["d/a"]);
    assert_eq!(reads(&call2, &m).0[2].fault, Some(Fault::Malformed));
    assert_eq!(
        replay(
            &receipt(
                &m,
                &call2,
                &[r(c2, "commit"), r(mistaken, "tree"), r(bad, "tree")]
            ),
            &call2,
            &m
        ),
        line(
            5,
            format!("read        {}", r(bad, "tree unreadable: malformed")),
            format!("read        {}", r(bad, "tree"))
        )
    );
    let headless = m.put("commit", b"author e\n");
    let call3 = call_of(headless, &["a"]);
    assert_eq!(
        replay(
            &receipt(&m, &call3, &[r(headless, "commit unreadable: malformed")]),
            &call3,
            &m
        ),
        Verdict::True(Finding::Match)
    );
    let raw = b"commit 9\0x";
    let liar = sha256(raw);
    m.0.insert(liar, zlib_stored(raw));
    let call4 = call_of(liar, &[]);
    assert_eq!(
        replay(
            &receipt(&m, &call4, &[r(liar, "commit unreadable: malformed")]),
            &call4,
            &m
        ),
        Verdict::True(Finding::Match)
    );
}

/// Python's zlib at level 9 over the formula in `inflate_each_block_type`.
const DYNAMIC: &str = "\
    78daed5647722439107b2bbdf7eefb832c7262b43fd883289d1140c25433c6b890dafa58fa122694c94d1adc966dcab1\
    9587699acc1c7fa2c86666e0d59c624e757c24c3670946ec5193b75a0ace19fbf0947121f7c5944bfd285fb74a538621\
    e33295c7ed979b76ba155896ddb36a4fb1ac05b56b347cb5e4b4386bb45a72a2974bedf37065431947ba3cb82b4b45c0\
    4d958f23864510bfaa876745cf2847542b5b318b5767946015dfff003fbccda4f1a92d6e623f3a76ee2af4323f75790c\
    ddf2e0d7ec4e0a883319d6a366237bcd57af2938a348329e5474c0dce69136b62d414ffac608aecbb4ddd0150c8b6a7a\
    b89d647790cc7b90ab38b95bb492ad5e224ef8010adc4fe380a98ecdaf23b13393974a4b436f979985edf1174e1255c3\
    93e6f12f06514c563cc5f784dfab8d040bfd09d6a1825edd40d479c390b06cd74d55f0eb76c161bbb35e19267bb99e25\
    de48b667ef171178631da15d7c8e801e0ceedc77411e83613c01fc222f8a3c3140dcc5f201530069e5992d479c1092e9\
    41300e4882b5cf884c68f06408c085a10a7b0cc1cf20347038880ebd519f169e257b00d0db07a88cc501116906472a1c\
    c953c06073f54e5d45228627815f87c37200119929eecb0c9b9514d309a1b8d606bd74404410eca44d5f64185a028f61\
    483a7e9a0e76c34e7fc861249a3a82c49c674944aa714200d203de3a1c11cccf114199464b6ea6bb2ae85c6289e7dbba\
    469961cd7f9939fd2aaea41892e9fd47f08d8c45640097bed281a11dc4cfedc85fa8d1919b98cf120a618ade5d40e0f9\
    541069711da112076a09734dc46dc150802176a19a49ad5b404c7a538d5bc428f41cb009382124d31b8b0e88ced5895d\
    40aa2d3c414b5c2343a8741805ba1ff8157d25b72067b6fc59024085135e40dc6fe38014c1be3f472834d492e7f1cf55\
    f85ae7f9cfcc94ab984e08c516cf791cb0bd08bec86006332de12dddc22c2cd48e660b0e23d4348462e6678940aa4b0a\
    1e88170f91ee1bc3751d41a66906bf4cc3e361d039097e8a5a279a25440ce15d19f742a8043f904c8f0463594930961a\
    91214fd0923bacedcec2fa66e19b2d0a350d216afc2c410801c81e200cc10111e9468ee4bbfcd4122cffdb2d6278f9bd\
    5dc568c1904199c14e2b28a61306eff0a0970e8808d26a31a41a91c10ce27ced950ea3e04f646fb6eaed080dffb34451\
    8f9142007a4f7899a65ffc75041f269ac197e96f15b00be8dd6bdd97192f6e66c24fc567d33b9f607f05ff88cc1b5644\
    9a6601fc6816dc0d350d2142fd2c695faa0567e7e161133c2df575c462f9a9258d7b784cbb35ee2e2081709876151d41\
    85d7fb326156179d1092e9dd03d2b27e9fa684dd4f98c146c39abed261141e3f7b434d7adff07f9f4e00e2840ff07deb\
    eeb793bde527c9facb74baabd0ef2afcdb5518e2df978914d309a1f8b0df1f0bbf3f167e7f2cfc1f7e2cfc010f4bf10b\
";

// ---------------------------------------------------------------- the call

/// A vector's `call` without its `repo` line: the call's own text, which
/// `Call::read` reads (docs/spec/nif.md §3: the NIF's `check_receipt` takes
/// the call as bytes).
fn call_text(v: &Path) -> String {
    let text = fs::read_to_string(v.join("call")).expect("call");
    text.lines()
        .filter(|l| !l.starts_with("repo "))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// Every vector's call reads, through `Call::read`, to the call the harness
/// reads from its fields (g01's repeated path too: the wall refuses that
/// selection, the reader doesn't).
#[test]
fn every_vectors_call_reads() {
    let all = vectors();
    assert_eq!(all.len(), 58);
    for v in &all {
        assert_eq!(
            Call::read(call_text(v).as_bytes()),
            Ok(call(v).0),
            "{}",
            name(v)
        );
    }
}

/// A call that doesn't read is a located hole, as a receipt's is: the
/// grammar is S-f's (keys padded to 12 columns, quoted and escaped paths,
/// lowercase hex, every line ended by LF), with `q`, `cut`, then `path`s.
#[test]
fn a_call_that_doesnt_read_is_located() {
    let q = "q           \"rule hop hop(?x) requires ok(?x)\"\n";
    let cut = format!("cut         {CUT}\n");
    let read = |s: &str| Call::read(s.as_bytes());
    assert_eq!(
        read(&format!("{q}{cut}")),
        Ok(Call {
            q: "rule hop hop(?x) requires ok(?x)".into(),
            cut: oid(CUT),
            paths: Vec::new(),
        })
    );
    assert_eq!(
        read(&format!(
            "{q}{cut}path        \"a\\\"b\"\npath        \"c\"\n"
        ))
        .map(|c| c.paths),
        Ok(vec!["a\"b".into(), "c".into()])
    );
    for (text, h) in [
        (String::new(), hole(1, 1, Unfit::Empty)),
        (q.into(), hole(2, 1, Unfit::Short)),
        (format!("{cut}{q}"), hole(1, 1, Unfit::Order)),
        (format!("{q}{q}{cut}"), hole(2, 1, Unfit::Order)),
        (format!("{q}{cut}{cut}"), hole(3, 1, Unfit::Order)),
        (
            format!("{q}{cut}path        \"a\"\n{q}"),
            hole(4, 1, Unfit::Order),
        ),
        (format!("repo        one\n{q}{cut}"), hole(1, 1, Unfit::Key)),
        (
            format!("q          \"x\"\n{cut}"),
            hole(1, 12, Unfit::Padding),
        ),
        (
            format!("{q}cut         {}\n", CUT.to_uppercase()),
            hole(2, 14, Unfit::Uppercase),
        ),
        (
            format!("{q}cut         {}\n", &CUT[..60]),
            hole(2, 73, Unfit::Hex),
        ),
        (
            format!("{q}{}", cut.trim_end()),
            hole(2, 77, Unfit::Unended),
        ),
        (
            format!("{q}{cut}path        \"a\\x\"\n"),
            hole(3, 15, Unfit::Escape),
        ),
        (
            format!("{q}{cut}path        a\n"),
            hole(3, 13, Unfit::Expected("\"")),
        ),
        (format!("{q}{cut} \n"), hole(3, 1, Unfit::Key)),
        (
            format!("{q}cut         {CUT} \n"),
            hole(2, 77, Unfit::Expected("end of line")),
        ),
        (
            format!("{}\r\n{cut}", q.trim_end()),
            hole(1, 47, Unfit::Control),
        ),
    ] {
        assert_eq!(read(&text), Err(h), "{text:?}");
    }
    assert_eq!(
        Call::read(b"q           \"\xff\"\n"),
        Err(hole(1, 14, Unfit::Utf8))
    );
}
