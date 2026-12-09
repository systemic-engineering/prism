//! The witness (docs/spec/echo.md §11; prism-025 Addendum item 3): Mara's
//! address + key + pin + re-derivation + coverage (052e5a13 §1.1, on Seam
//! SF §5), the answers {accept, refuse, not now} apart from the roll's
//! {true, maybe, false} (§1.2), beside the roll (mirror-029 §6).
//!
//! Without `--witness` the parity surface is byte for byte what it was
//! before §11 (prism-022 S2): [`PARITY`] pins every fixture's stdout and
//! exit, as BLAKE3 of the stdout followed by `exit <code>\n`, taken from
//! the binary at `982d945` (the §11 spec commit, R4's code), and re-pinned
//! from R5's binary at R5's green (every fixture's `implements` pins moved,
//! and the next stratum is `verdict`; docs/spec/echo.md §10.10). A
//! regression guard from here on, never evidence: echo's own output.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::{Command, Output};

use echo::address::{self, Address};
use echo::replay::{self, Input, Inputs, Verdict, BUDGET, REPLAYED, STRATA};
use echo::witness::{self, Reason, Response};
use echo::Position;

fn data(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../docs/spec/echo-vectors/mirror")
        .join(rel)
}

fn hex(a: &Address) -> String {
    a.iter().map(|b| format!("{b:02x}")).collect()
}

/// A fixture's paths, its `expect` redirections followed (as `replay.rs`).
struct Paths {
    source: PathBuf,
    certificate: PathBuf,
    record: PathBuf,
    score: Option<PathBuf>,
}

impl Paths {
    fn list(&self) -> Vec<&PathBuf> {
        let mut v = vec![&self.source, &self.certificate, &self.record];
        v.extend(self.score.as_ref());
        v
    }
}

fn paths(name: &str) -> Paths {
    let expect = std::fs::read_to_string(data(&format!("fixtures/{name}/expect"))).expect("expect");
    let path = |key: &str, default: &str| -> Option<PathBuf> {
        let given = expect
            .lines()
            .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix(' ')))
            .map(str::trim);
        match given {
            Some(p) if p.starts_with("../../vectors/") => Some(data(&p["../../vectors/".len()..])),
            Some(p) => Some(data(&format!("fixtures/{name}/{p}"))),
            None if default.is_empty() => None,
            None => Some(data(&format!("fixtures/{name}/{default}"))),
        }
    };
    Paths {
        source: path("source", "source.pact").expect("source"),
        certificate: path("certificate", "certificate").expect("certificate"),
        record: path("record", "record").expect("record"),
        score: path("score", ""),
    }
}

fn prism(flag: bool, files: &[&PathBuf]) -> Output {
    let mut args: Vec<OsString> = vec!["echo".into()];
    if flag {
        args.push("--witness".into());
    }
    args.extend(files.iter().map(|p| p.as_os_str().to_os_string()));
    Command::new(env!("CARGO_BIN_EXE_prism"))
        .args(&args)
        .output()
        .expect("runs")
}

fn stdout(o: &Output) -> String {
    String::from_utf8(o.stdout.clone()).expect("utf-8")
}

/// The witness record of a `--witness` run: the lines after the seam.
fn record(o: &Output) -> Vec<String> {
    let text = stdout(o);
    let (_, r) = text.split_once("\n---\n").expect("a seam");
    assert!(r.ends_with('\n'), "every line ends in LF: {r:?}");
    r.lines().map(str::to_string).collect()
}

fn line<'a>(r: &'a [String], key: &str) -> &'a str {
    let found: Vec<&String> = r.iter().filter(|l| l.starts_with(key)).collect();
    assert_eq!(found.len(), 1, "one {key:?} line in {r:#?}");
    &found[0][key.len()..]
}

fn starting<'a>(r: &'a [String], key: &str) -> Vec<&'a str> {
    r.iter().filter_map(|l| l.strip_prefix(key)).collect()
}

fn b3(p: &PathBuf) -> String {
    hex(&address::hash(&std::fs::read(p).expect("fixture")))
}

/// Every fixture's parity output, as R6 prints it: BLAKE3 of stdout ‖ `exit N\n`.
const PARITY: [(&str, &str); 38] = [
    (
        "a1-record-dark-disagrees",
        "fe5a8a705642937d8345ea5fa5e1d6834074c3c5ec66bd34035a9fbbfb21cf03",
    ),
    (
        "a1-record-dark-engine",
        "e55b4cad241a013b9a2ad6c8777da404008c9bad055c781ed07a7e6141ee7178",
    ),
    (
        "a1-record-dark-in-clear",
        "4f6302587d350510118186177e36dc411d5b74e764e2f356bbeaa72f4993f036",
    ),
    (
        "a1-record-dark-reader",
        "9f39d82b5c34332dd199edd7b6c294ff1d171ab1e094b8658c479a0fd3d1a1a7",
    ),
    (
        "a8-budget-query-unknown",
        "f07abd2bfbc3d6e9b9e08825ae5b4870128ae3524f41a956471780816e52e47b",
    ),
    (
        "ct-a1-stable-model-witness",
        "354d3bcd88a694be9381f8a52cc8529673cad8883aa125185531e1f5e0accd3a",
    ),
    (
        "ct-a10-truncated-claims-fixed",
        "995d5d3a140ce8590dbd477f4e175d92c0dd7134eac7004cd964ceddfc695530",
    ),
    (
        "ct-a11-model-text-sorted",
        "c140a8264758bb4501ee77c2387d8650fc89e4d91c4fa2f48112bc466d7b690a",
    ),
    (
        "ct-a12-budget-stop",
        "9ba131b0765c0379cbc2e82f4a79d37498c5cbed35d5c157d1dea23ed0a4aa65",
    ),
    (
        "ct-a2-missing-derivation",
        "9326875d0a6d13c7229140ff0b92e6ecf840a3037d23a7f082f9b57a3db1811d",
    ),
    (
        "ct-a3-clear-hides-functional",
        "5e3fe47e38661dcedcfa11e1cfbac99bbcb18fea218c2df11f62fa56a679626b",
    ),
    (
        "ct-a4-spurious-fact",
        "1fcf574f946d4e6e97d839f464d86e06705a26a5ff6630c96fad4b9eebd4b888",
    ),
    (
        "ct-a5-readable-dark",
        "a73806a5150fce932f941f5e10c16fe33ffc23f6db28f0a11779fcdcb7ee9d7e",
    ),
    (
        "ct-a6-unsafe-with-model",
        "4ad55b0870f6d22b52ded464632c66306fd816e1ed6bc95a0d1394b7e6eaf1e9",
    ),
    (
        "ct-a8-layer-off-by-one",
        "22509de1e586207faa861aa7d74651455519e06b1cea096bdb25c57c4e0086be",
    ),
    (
        "ct-a9-circular-pair",
        "b3fc7aff69de33d5e113cc8f3042f94f212998b2f7398af82f4e45b152851ee6",
    ),
    (
        "dark2-not-canonical",
        "0ee2d707d2f821d4af218b8cc07a4b4d0b9b5b0a8b99c855f8a3364b4ffbfbbe",
    ),
    (
        "e1-false-budget-clear",
        "77759de5117128c1aeb37b5d704c2eb87788301337830de3959d3858412994d2",
    ),
    (
        "e1-false-budget-opaque",
        "46b5f204cf4f060fb921e3f19b817605f9faf78d200ff500dfd09c9a6e240424",
    ),
    (
        "e4-dark-order",
        "d7cb7fe0a0951c34f488decf535f07a836a5ad50db04f7e86566f9e0f71ce91c",
    ),
    (
        "p8-one-line",
        "5f90cd600c28e797f30a8ec5b1c7974abc4089b8dd4b064cba01bc88186939ed",
    ),
    (
        "p8-swapped",
        "04767731ff7bd2a9fabe81465b96edebe5b5ee0bf9dd68805003a254ea1d7b1a",
    ),
    (
        "pos-dark2-engine",
        "f7ade28ebbbf1dae069084f3609ac33a437015f243fbc7c3f3d7722b5f5d82d7",
    ),
    (
        "pos-dark2-reader",
        "ee2e8e6e7607f8be64a461ea354ad4036fde64bc0dd290d4d6e0f444edf977df",
    ),
    (
        "pos-diamond",
        "d6dbff0449b3988f4b2f160b52183d01131f749f6311c86ca95ce83398b3da11",
    ),
    (
        "pos-v01",
        "432664c7da054de11b19c642ed24eaba25645fcdf2a39492ad76b9267c52880a",
    ),
    (
        "pos-v03",
        "fe8c2aeae2670e1996b4f036ec5928cdadac33d1f61023faade8c725a5c57b71",
    ),
    (
        "pos-v04",
        "3d2972e36d47458e90b44a9307ea0294773144e66b755c8bb68205af4eb986fc",
    ),
    (
        "pos-v05",
        "a97c81aa8deb07edf42c1fa71fd9a4d0ae06e3cfbba344babcc406d9aa308a30",
    ),
    (
        "pos-v05-control",
        "9b81975fe90b63bb796c4b39b8fc3d37ee67508f386915e561479a64e986ba9b",
    ),
    (
        "score-missing-note",
        "b7b89ef471759a949b6e5c271327349b653288a8096577ad98adf4140c75511c",
    ),
    (
        "taut-20",
        "740dd6f615c9385316babd1c117bb9bd0f37595be2f47b26b6a5bf445be53aa6",
    ),
    (
        "taut-21",
        "85c0f3c6d9e7064962045afb9559cf53069901bdd0d0edbfe451e016220900f4",
    ),
    (
        "taut-22",
        "439d72f820b9c41babda7a8002eed409d59c32b0b12be606b3bb77f4fe783de4",
    ),
    (
        "taut-23",
        "1d4d03a76b074e6e51e860568058f6c8c4b278b336e0cd4bb60934cf7fbbe9e9",
    ),
    (
        "taut-24",
        "ab5450bf3946f56dbe9895abdfbb9ca93c19a82078e9dbe5c85120b272159b2f",
    ),
    (
        "taut-48",
        "352999fb670a8df5b6051cec6632afed4948f447604c0e6d215b9733b015d18a",
    ),
    (
        "typed-corpus-unheard",
        "7f29c2f727798a6ddc774aad260962f6d3fc12a617f3ff859dd1740b22505a4b",
    ),
];

/// The 16 fixtures R2–R6 refuse (§10.4, §10.6, §10.8, §10.10, §10.12); of
/// the other 22, [`WAITING`] answer `unknown unreplayed verdict` and the
/// rest `unknown unreplayed budget`.
const REFUSED: [&str; 16] = [
    "a1-record-dark-disagrees",
    "a1-record-dark-in-clear",
    "ct-a1-stable-model-witness",
    "ct-a10-truncated-claims-fixed",
    "ct-a12-budget-stop",
    "ct-a2-missing-derivation",
    "ct-a3-clear-hides-functional",
    "ct-a4-spurious-fact",
    "ct-a5-readable-dark",
    "ct-a6-unsafe-with-model",
    "ct-a8-layer-off-by-one",
    "ct-a9-circular-pair",
    "dark2-not-canonical",
    "e1-false-budget-clear",
    "e1-false-budget-opaque",
    "p8-one-line",
];

/// Where R6 waits: a8's budget claim (R7's). typed-corpus-unheard's typed
/// constants print in pact's spelling since Q61 (Note §6.5 R2).
const WAITING: [&str; 1] = ["a8-budget-query-unknown"];

fn parity_digest(o: &Output) -> String {
    let mut bytes = o.stdout.clone();
    bytes.extend_from_slice(format!("exit {}\n", o.status.code().expect("exit")).as_bytes());
    hex(&address::hash(&bytes))
}

// ------------------------------------------------------------- parity

/// Without the flag, every fixture's stdout and exit are byte for byte
/// what they were before §11 (the regression guard), and the library
/// prints the same.
#[test]
fn without_the_flag_every_fixture_is_byte_identical() {
    for (name, want) in PARITY {
        let p = paths(name);
        let o = prism(false, &p.list());
        assert_eq!(parity_digest(&o), want, "{name}: {}", stdout(&o));
        assert!(o.stderr.is_empty(), "{name}");
    }
}

/// With the flag, the parity lines come first, unchanged, then the seam,
/// then the record; the exit is the verdict's.
#[test]
fn with_the_flag_the_parity_lines_come_first_then_the_seam() {
    for (name, _) in PARITY {
        let p = paths(name);
        let plain = prism(false, &p.list());
        let o = prism(true, &p.list());
        let text = stdout(&o);
        let (a, r) = text.split_at(plain.stdout.len());
        assert_eq!(a.as_bytes(), &plain.stdout[..], "{name}");
        assert!(r.starts_with("---\nwitness 1\n"), "{name}: {r}");
        assert_eq!(o.status.code(), plain.status.code(), "{name}");
        assert!(!stdout(&plain).lines().any(|l| l == "---"), "{name}");
    }
}

/// The witness sits beside the roll (mirror-029 §6): the library's answer
/// with a witness is the answer without one, the `heard` certificate
/// address is the file's BLAKE3 either way, and the record's address is
/// that same address.
#[test]
fn the_witness_never_enters_the_certificate_address() {
    for (name, _) in PARITY {
        let p = paths(name);
        let bytes: Vec<Vec<u8>> = p
            .list()
            .iter()
            .map(|f| std::fs::read(f).expect("f"))
            .collect();
        let inputs = Inputs {
            source: Some(&bytes[0]),
            certificate: Some(&bytes[1]),
            record: Some(&bytes[2]),
            score: bytes.get(3).map(|b| Some(&b[..])),
        };
        let plain = replay::replay(&inputs, BUDGET);
        let (answer, w) = witness::witness(&inputs, BUDGET);
        assert_eq!(answer, plain, "{name}");
        assert_eq!(answer.heard[1], Some(address::hash(&bytes[1])), "{name}");
        let cert = b3(&p.certificate);
        let o = prism(true, &p.list());
        let r = record(&o);
        assert_eq!(line(&r, "address certificate "), cert, "{name}");
        let heard = stdout(&o).lines().nth(1).expect("heard").to_string();
        assert!(heard.contains(&format!(" certificate {cert} ")), "{name}");
        assert_eq!(w.print(), format!("---\n{}\n", r.join("\n")), "{name}");
    }
}

// ------------------------------------------------------------- the answer

/// rings → accept, dissonant → refuse, uncertain and unknown → not now,
/// keeping the verdict's words as the reason (§11.3).
#[test]
fn respond_maps_every_verdict() {
    let at = Position { line: 3, column: 4 };
    let cases: [(Verdict, bool, Response, &str); 10] = [
        (Verdict::Rings, true, Response::Accept, "accept"),
        (
            Verdict::Rings,
            false,
            Response::NotNow(Reason::Uncovered),
            "not now uncovered",
        ),
        (
            Verdict::Dissonant(Vec::new()),
            true,
            Response::Refuse,
            "refuse",
        ),
        (
            Verdict::Uncertain { budget: 7 },
            true,
            Response::NotNow(Reason::Budget(7)),
            "not now budget 7 ground rule instances",
        ),
        (
            Verdict::Io(vec![Input::Source, Input::Score]),
            true,
            Response::NotNow(Reason::Io(vec![Input::Source, Input::Score])),
            "not now io source score",
        ),
        (
            Verdict::Unreadable {
                input: Input::Record,
                at,
            },
            true,
            Response::NotNow(Reason::Unreadable {
                input: Input::Record,
                at,
            }),
            "not now unreadable record:3:4",
        ),
        (
            Verdict::Unreplayed("verdict"),
            true,
            Response::NotNow(Reason::Unreplayed("verdict")),
            "not now unreplayed verdict",
        ),
        (
            Verdict::Unreplayed("verdict"),
            false,
            Response::NotNow(Reason::Unreplayed("verdict")),
            "not now unreplayed verdict",
        ),
        (
            Verdict::Shadow,
            true,
            Response::NotNow(Reason::Shadow),
            "not now shadow under W",
        ),
        (
            Verdict::Budget {
                run: "under",
                unit: "ticks",
            },
            true,
            Response::NotNow(Reason::UnjudgedBudget {
                run: "under",
                unit: "ticks",
            }),
            "not now budget under ticks",
        ),
    ];
    for (verdict, covered, want, text) in cases {
        let got = witness::respond(&verdict, covered);
        assert_eq!(got, want, "{verdict:?}");
        assert_eq!(got.text(), text);
    }
}

/// Per fixture: the 16 R2–R6 refuse are `refuse`, the 22 others `not now
/// unreplayed verdict` or `budget`; none is `accept` (the floor of echo).
#[test]
fn every_fixture_answers_by_the_mapping() {
    for (name, _) in PARITY {
        let p = paths(name);
        let o = prism(true, &p.list());
        let r = record(&o);
        let verdict = stdout(&o).lines().next().expect("verdict").to_string();
        let answer = line(&r, "answer ");
        if REFUSED.contains(&name) {
            assert!(verdict.starts_with("dissonant "), "{name}");
            assert_eq!(answer, "refuse", "{name}");
        } else if WAITING.contains(&name) {
            assert_eq!(verdict, "unknown unreplayed verdict", "{name}");
            assert_eq!(answer, "not now unreplayed verdict", "{name}");
        } else {
            assert_eq!(verdict, "unknown unreplayed budget", "{name}");
            assert_eq!(answer, "not now unreplayed budget", "{name}");
        }
        assert_ne!(answer, "accept", "{name}");
    }
}

// ------------------------------------------------------------- the record

/// The record's lines, in §11.4's order, with the pin the `implements`
/// line's content word for word.
#[test]
fn the_record_is_in_order() {
    let p = paths("pos-v01");
    let o = prism(true, &p.list());
    let r = record(&o);
    let keys: Vec<&str> = r
        .iter()
        .map(|l| {
            let mut w = l.split(' ');
            match w.next().expect("key") {
                k @ ("covered" | "uncovered") if l != "uncovered rest" => {
                    if w.next() == Some("input") {
                        if k == "covered" {
                            "ci"
                        } else {
                            "ui"
                        }
                    } else if k == "covered" {
                        "cs"
                    } else {
                        "us"
                    }
                }
                k => k,
            }
        })
        .collect();
    let mut want = vec!["witness", "answer", "address", "key", "pin"];
    want.extend(["derived"; 5]);
    want.extend(["ci"; 3]);
    want.push("ui");
    want.extend(["cs"; 5]);
    want.extend(["us"; 3]);
    want.push("uncovered");
    assert_eq!(keys, want, "{r:#?}");
    let implements = stdout(&o).lines().nth(2).expect("implements").to_string();
    assert_eq!(
        format!("pin {}", line(&r, "pin ")),
        implements.replacen("implements", "pin", 1)
    );
    assert_eq!(r.last().map(String::as_str), Some("uncovered rest"));
}

/// The key is echo's own P and F (§10.6), which pos-v01's certificate
/// claims, and `scope none`.
#[test]
fn the_key_is_echo_s_program_and_facts() {
    let p = paths("pos-v01");
    let cert = std::fs::read_to_string(&p.certificate).expect("cert");
    let claim = |k: &str| {
        cert.lines()
            .find_map(|l| l.strip_prefix(k))
            .map(str::trim)
            .expect(k)
            .to_string()
    };
    let r = record(&prism(true, &p.list()));
    assert_eq!(
        line(&r, "key "),
        format!(
            "program {} facts {} scope none",
            claim("program "),
            claim("facts ")
        )
    );
}

// ------------------------------------------------------------- coverage

/// Coverage names exactly the inputs read, by their `heard` address, and
/// the strata replayed and decided; every later stratum is `unreplayed`;
/// a score is heard and never read; a stratum not decided is uncovered
/// with its outcome; the dissonant counts add up to the verdict's.
#[test]
fn coverage_names_the_inputs_read_and_the_strata_replayed() {
    for (name, _) in PARITY {
        let p = paths(name);
        let o = prism(true, &p.list());
        let r = record(&o);
        assert_eq!(
            starting(&r, "covered input "),
            vec![
                format!("source {}", b3(&p.source)),
                format!("certificate {}", b3(&p.certificate)),
                format!("record {}", b3(&p.record)),
            ],
            "{name}"
        );
        let score = match &p.score {
            Some(s) => format!("score {} unread", b3(s)),
            None => "score none absent".to_string(),
        };
        assert_eq!(starting(&r, "uncovered input "), vec![score], "{name}");
        let derived = starting(&r, "derived ");
        assert_eq!(derived.len(), REPLAYED, "{name}");
        let mut covered = Vec::new();
        let mut uncovered = Vec::new();
        let mut lines = 0;
        for (d, stratum) in derived.iter().zip(&STRATA[..REPLAYED]) {
            let outcome = d.strip_prefix(&format!("{stratum} ")).expect("in order");
            if outcome == "agreed" {
                covered.push(stratum.to_string());
            } else if let Some(n) = outcome.strip_prefix("dissonant ") {
                match n.split_once(' ') {
                    Some((n, why)) => {
                        lines += n.parse::<usize>().expect("n");
                        uncovered.push(format!("{stratum} {why}"));
                    }
                    None => {
                        lines += n.parse::<usize>().expect("n");
                        covered.push(stratum.to_string());
                    }
                }
            } else {
                assert!(["waits", "open"].contains(&outcome), "{name}: {outcome}");
                uncovered.push(format!("{stratum} {outcome}"));
            }
        }
        for s in &STRATA[REPLAYED..] {
            uncovered.push(format!("{s} unreplayed"));
        }
        assert_eq!(starting(&r, "covered stratum "), covered, "{name}");
        assert_eq!(starting(&r, "uncovered stratum "), uncovered, "{name}");
        let verdict = stdout(&o).lines().next().expect("v").to_string();
        let printed = verdict
            .strip_prefix("dissonant ")
            .map_or(0, |n| n.parse().expect("n"));
        assert_eq!(lines, printed, "{name}");
    }
}

/// A fixture that needs R7 or later is `not now`, and its coverage leaves
/// the budget stratum out: pos-v01 (positive: R2–R6 agree) and pos-v04
/// (W, with a score: R5 judges its runs and its contexts, R6 its record,
/// and the score is heard, not read).
#[test]
fn a_fixture_needing_r7_is_not_now_and_budget_is_not_covered() {
    let r = record(&prism(true, &paths("pos-v01").list()));
    assert_eq!(line(&r, "answer "), "not now unreplayed budget");
    assert_eq!(
        starting(&r, "derived "),
        vec![
            "source agreed",
            "program agreed",
            "model agreed",
            "contexts agreed",
            "verdict agreed"
        ]
    );
    assert_eq!(
        starting(&r, "covered stratum "),
        vec!["source", "program", "model", "contexts", "verdict"]
    );
    assert!(r.contains(&"uncovered stratum budget unreplayed".to_string()));
    assert!(!r.iter().any(|l| l.starts_with("covered stratum budget")));

    let p = paths("pos-v04");
    let r = record(&prism(true, &p.list()));
    assert_eq!(line(&r, "answer "), "not now unreplayed budget");
    assert_eq!(starting(&r, "derived ")[2], "model agreed");
    assert_eq!(starting(&r, "derived ")[3], "contexts agreed");
    assert_eq!(starting(&r, "derived ")[4], "verdict agreed");
    assert!(r.contains(&"uncovered stratum budget unreplayed".to_string()));
    let score = p.score.as_ref().expect("pos-v04 has a score");
    assert!(r.contains(&format!("uncovered input score {} unread", b3(score))));
}

/// An input echo didn't read is not covered: no score given is `absent`;
/// an input that can't be read is `io`, and nothing is read or replayed;
/// an unreadable certificate is refused at its byte and the rest stops; a
/// budget that runs out reads every input and decides no stratum.
#[test]
fn an_input_not_read_is_not_covered() {
    let p = paths("pos-v01");
    let r = record(&prism(true, &p.list()));
    assert!(r.contains(&"uncovered input score none absent".to_string()));

    let missing = data("fixtures/pos-v01/no-such-certificate");
    let o = prism(true, &[&p.source, &missing, &p.record]);
    let r = record(&o);
    assert_eq!(line(&r, "answer "), "not now io certificate");
    assert_eq!(line(&r, "address certificate "), "none");
    assert_eq!(line(&r, "key "), "program none facts none scope none");
    assert!(starting(&r, "covered ").is_empty(), "{r:#?}");
    assert!(starting(&r, "derived ").is_empty(), "{r:#?}");
    assert_eq!(
        starting(&r, "uncovered input "),
        vec![
            format!("source {} stopped", b3(&p.source)),
            "certificate none io".to_string(),
            format!("record {} stopped", b3(&p.record)),
            "score none absent".to_string(),
        ]
    );
    let mut stopped: Vec<String> = STRATA[..REPLAYED]
        .iter()
        .map(|s| format!("{s} stopped"))
        .collect();
    stopped.extend(STRATA[REPLAYED..].iter().map(|s| format!("{s} unreplayed")));
    assert_eq!(starting(&r, "uncovered stratum "), stopped);

    let bad = b"certificate 2\n".to_vec();
    let src = std::fs::read(&p.source).expect("s");
    let rec = std::fs::read(&p.record).expect("r");
    let inputs = Inputs {
        source: Some(&src),
        certificate: Some(&bad),
        record: Some(&rec),
        score: None,
    };
    let (answer, w) = witness::witness(&inputs, BUDGET);
    let at = match &answer.verdict {
        Verdict::Unreadable {
            input: Input::Certificate,
            at,
        } => at.to_string(),
        other => format!("not unreadable: {other:?}"),
    };
    assert_eq!(answer.exit(), 2, "{at}");
    let r: Vec<String> = w.print().lines().skip(1).map(str::to_string).collect();
    assert_eq!(
        line(&r, "answer "),
        format!("not now unreadable certificate:{at}")
    );
    assert_eq!(
        starting(&r, "uncovered input "),
        vec![
            format!("source {} stopped", hex(&address::hash(&src))),
            format!("certificate {} unreadable {at}", hex(&address::hash(&bad))),
            format!("record {} stopped", hex(&address::hash(&rec))),
            "score none absent".to_string(),
        ]
    );
    assert_eq!(starting(&r, "uncovered stratum "), stopped);

    let cert = std::fs::read(&p.certificate).expect("c");
    let inputs = Inputs {
        source: Some(&src),
        certificate: Some(&cert),
        record: Some(&rec),
        score: None,
    };
    let (answer, w) = witness::witness(&inputs, 1);
    assert_eq!(answer.verdict, Verdict::Uncertain { budget: 1 });
    let r: Vec<String> = w.print().lines().skip(1).map(str::to_string).collect();
    assert_eq!(
        line(&r, "answer "),
        "not now budget 1 ground rule instances"
    );
    assert_eq!(starting(&r, "covered input ").len(), 3);
    assert!(starting(&r, "covered stratum ").is_empty());
    assert!(starting(&r, "derived ").is_empty());
    assert_eq!(starting(&r, "uncovered stratum "), stopped);
}

/// The witness is Mara's five clauses and nothing about the roll: no
/// line reads `true`, `maybe` or `false`, and the answer is never one of
/// them.
#[test]
fn the_answer_is_never_a_roll_value() {
    for (name, _) in PARITY {
        let r = record(&prism(true, &paths(name).list()));
        let answer = line(&r, "answer ");
        for roll in ["true", "maybe", "false"] {
            assert!(!answer.starts_with(roll), "{name}");
        }
    }
}

/// The flag is the second word only; anywhere else it is a path, and a
/// flag with too few paths is usage.
#[test]
fn the_flag_is_the_second_word_only() {
    let p = paths("pos-v01");
    let o = Command::new(env!("CARGO_BIN_EXE_prism"))
        .args([OsStr::new("--witness"), OsStr::new("echo")])
        .args(p.list())
        .output()
        .expect("runs");
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty());
    let o = prism(true, &[&p.source, &p.certificate]);
    assert_eq!(o.status.code(), Some(2));
    assert!(o.stdout.is_empty());
    assert_eq!(
        String::from_utf8(o.stderr).expect("utf-8"),
        "usage: prism echo <source> <certificate> <record> [<score>]\n"
    );
}

/// The trace's two undecided shapes (the gate's coverage found them
/// unexercised after Q61, Q66 and Q69 took their old cases): a stratum
/// with intervals and an open claim (vector 01 with a layer line repeated,
/// Q42, and a derivation by a rule id it doesn't have, `extra`), and the
/// verdict stratum `open` where R6 has no method (W, an open light, no
/// certain paradox: nothing lit to run).
#[test]
fn the_trace_prints_open_strata() {
    let p = paths("pos-v01");
    let src = std::fs::read(&p.source).expect("s");
    let rec = std::fs::read(&p.record).expect("r");
    let mut cert = std::fs::read(&p.certificate).expect("c");
    cert.extend_from_slice(
        b"layer        0 edge(a, b)\nderive       path(a, b) by nowhere from edge(a, b)\n",
    );
    let inputs = Inputs {
        source: Some(&src),
        certificate: Some(&cert),
        record: Some(&rec),
        score: None,
    };
    let (_, w) = witness::witness(&inputs, BUDGET);
    let printed = w.print();
    assert!(printed.contains(" dissonant 1 open\n"), "{printed}");

    let src = b"fact p(a, b)\nrule r q(?x) requires p(?x, ?y), not s(?x)\nfunctional p(1) -> 2\nfunctional p(5) -> 1\n";
    let w4 = paths("pos-v04");
    let cert = std::fs::read(&w4.certificate).expect("c");
    let rec = std::fs::read(&w4.record).expect("r");
    let inputs = Inputs {
        source: Some(src),
        certificate: Some(&cert),
        record: Some(&rec),
        score: None,
    };
    let (_, w) = witness::witness(&inputs, BUDGET);
    let printed = w.print();
    assert!(printed.contains("stratum verdict open\n"), "{printed}");
}
