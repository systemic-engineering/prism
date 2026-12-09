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

/// Every fixture's parity output, as R5 prints it: BLAKE3 of stdout ‖ `exit N\n`.
const PARITY: [(&str, &str); 38] = [
    (
        "a1-record-dark-disagrees",
        "ca1ed8f02c893f5cd86a5a7373a8f280b377dc64b3cc4a534f3df0ad725cdde6",
    ),
    (
        "a1-record-dark-engine",
        "697f3e8ed5710f3d237bb222312b34ab16ad3f01b03de6ca4da09612d8df6d66",
    ),
    (
        "a1-record-dark-in-clear",
        "dc82b31c2f9b9681bd0fe5d5c744127895956c1307d4df1381ac623e9945751f",
    ),
    (
        "a1-record-dark-reader",
        "f59050fe6b408cf692a72004c4bedd50cbd6c8cb3c4c10716f45fa24c0137f21",
    ),
    (
        "a8-budget-query-unknown",
        "d7e4e7420e6567bb0ed6ce9316c605ada3fb7c1682264ffd46cfc068d4de52d3",
    ),
    (
        "ct-a1-stable-model-witness",
        "71f5aa10afc32cbd09f44114c178cf17d60953e119d0b9225b61db9415f8e748",
    ),
    (
        "ct-a10-truncated-claims-fixed",
        "c7335227ae83b0c3b1a99918d6f6a32fb0c093dc46a52063a58eb848b0e2ccb8",
    ),
    (
        "ct-a11-model-text-sorted",
        "1fd1e525b96b7038891e43d1619a5e3aaebe5219033636724fc4f33acf17f287",
    ),
    (
        "ct-a12-budget-stop",
        "5092428bcbc333c7b125c04f5229b598b01ff433b5e39b112941766b205389fb",
    ),
    (
        "ct-a2-missing-derivation",
        "7332358bde26d95e5933b238ee186d578965db68388e2f90d56da21460501629",
    ),
    (
        "ct-a3-clear-hides-functional",
        "f590c377cef49e6be8840cfd77e8084fb6dd11b5c1b031ce54d8fbb950f4b1e3",
    ),
    (
        "ct-a4-spurious-fact",
        "65c88b577f4a8f7e305aeaaeefd3887addb9bf80868b30439e503294037c0691",
    ),
    (
        "ct-a5-readable-dark",
        "f646f22adf7a33c97fecc4cfdcb5ae6a641d8ed14c1b1e3394fce7109b90ecbe",
    ),
    (
        "ct-a6-unsafe-with-model",
        "78dd78f670f1dd46bd8edec7dbe14479a21aa396d72c200654f167b8e486573b",
    ),
    (
        "ct-a8-layer-off-by-one",
        "8b1a0a0c9defd67e5d57ecb107a864fddb07542a77876d84b58725147c7e6470",
    ),
    (
        "ct-a9-circular-pair",
        "c2cd4affe0ace3bd122b6c6ff924fc21e810b328f64f36c633082765a166b5b8",
    ),
    (
        "dark2-not-canonical",
        "26c9304dda5489be419d9fc75afaef6f42a5a1d6965a69242bc28800293779f5",
    ),
    (
        "e1-false-budget-clear",
        "62b74c818d6700d479a45bf3cff95be57e681c9137188b7a6b4454bee9c91593",
    ),
    (
        "e1-false-budget-opaque",
        "9a7ead4d748ff4e5ec3f66d3d808b7578537c647896679526dea4a21c52defc1",
    ),
    (
        "e4-dark-order",
        "e1f126394ea867c712a8541ab2113e6563b1afe51694b30f313ae27b333895cc",
    ),
    (
        "p8-one-line",
        "997665584b35203cd2eb43e7abf0985b8226de7b7994b4004ae7b0608fe12b5d",
    ),
    (
        "p8-swapped",
        "7bc8c63eae3710012b4b94ee2e001a1a0e52da129df73d17c9f04ff89c68db45",
    ),
    (
        "pos-dark2-engine",
        "c1ca4a4c79ee8b74e918679732975b420f9ea4d52679eda782adb4ad17b1ac1e",
    ),
    (
        "pos-dark2-reader",
        "82fb3329f71a943c805dae48a0fa39cbdc8efd896d63cc9500dece6f60c0be23",
    ),
    (
        "pos-diamond",
        "45e4266f2a34c435033e4b352066d61556c60e6549b22ad8e2ce602eafce93c3",
    ),
    (
        "pos-v01",
        "ee9c2e5cea3e2cbb6bc1003e1ae11d3fd5727fb6cfc0ba0b22caec8c5e02d638",
    ),
    (
        "pos-v03",
        "fc9426cd6b4e8e97daf6022c6b5b751be186cb0dd513101eec16dd28f1cce009",
    ),
    (
        "pos-v04",
        "e57523c0b95a4e7572f2dcca28c57371a932fac4ca8a48b9eea09a43521889fe",
    ),
    (
        "pos-v05",
        "3f4ec0eeb2ad60a86c1e99228c5012ea5f3bca6e6029ff17086637241f0fe6ac",
    ),
    (
        "pos-v05-control",
        "4b319227df5f9fe1f5023f1c26ada413ac20df1b5c457ec8ce979e670c1dee26",
    ),
    (
        "score-missing-note",
        "8ebc9351aa60f4678ffbad906f64a479fd4aea77580dc8ec277869dac6f87686",
    ),
    (
        "taut-20",
        "a189260b294b3bb5d06f119cf90405a27ab8391faad1f42298bb8886ff45dffc",
    ),
    (
        "taut-21",
        "afa49b18794dc1f8c4b31368f172f8afd3ee7773162f55b95621c1734ad0bf18",
    ),
    (
        "taut-22",
        "0b21a37c9eb2fd50560a06e503555f0ce5b2d2009ac8b3c99c9d0a8faf90ca7e",
    ),
    (
        "taut-23",
        "97a43057bd3d1c67e4278be5fa31f213c8dceedbaa1e4068d7cee3b51161889c",
    ),
    (
        "taut-24",
        "8ace68610228924101821a67368762b28e6d8c1f4d85cc21f2b6eb6fc40e420b",
    ),
    (
        "taut-48",
        "d7abfe04848f8474e32cfbb496ae3cb22892a4ec9bbf8e25d77b699f814d82b0",
    ),
    (
        "typed-corpus-unheard",
        "6f03ad20c2c8e452e7ac9b3558481d868414d586b2c521d39db190c5297af436",
    ),
];

/// The 15 fixtures R2–R5 refuse (§10.4, §10.6, §10.8, §10.10); the other 23
/// answer `unknown unreplayed verdict`.
const REFUSED: [&str; 15] = [
    "a1-record-dark-disagrees",
    "a1-record-dark-in-clear",
    "ct-a1-stable-model-witness",
    "ct-a10-truncated-claims-fixed",
    "ct-a12-budget-stop",
    "ct-a2-missing-derivation",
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
    let cases: [(Verdict, bool, Response, &str); 9] = [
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
    ];
    for (verdict, covered, want, text) in cases {
        let got = witness::respond(&verdict, covered);
        assert_eq!(got, want, "{verdict:?}");
        assert_eq!(got.text(), text);
    }
}

/// Per fixture: the 15 R2–R5 refuse are `refuse`, the 23 others `not now
/// unreplayed verdict`; none is `accept` (the floor of echo).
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
        } else {
            assert_eq!(verdict, "unknown unreplayed verdict", "{name}");
            assert_eq!(answer, "not now unreplayed verdict", "{name}");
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
    want.extend(["derived"; 4]);
    want.extend(["ci"; 3]);
    want.push("ui");
    want.extend(["cs"; 4]);
    want.extend(["us"; 4]);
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

/// A fixture that needs R6 or later is `not now`, and its coverage leaves
/// the verdict stratum out: pos-v01 (positive: R2–R5 agree) and pos-v04
/// (W, with a score: R5 judges its runs and its contexts, and the score is
/// heard, not read).
#[test]
fn a_fixture_needing_r6_is_not_now_and_verdict_is_not_covered() {
    let r = record(&prism(true, &paths("pos-v01").list()));
    assert_eq!(line(&r, "answer "), "not now unreplayed verdict");
    assert_eq!(
        starting(&r, "derived "),
        vec![
            "source agreed",
            "program agreed",
            "model agreed",
            "contexts agreed"
        ]
    );
    assert_eq!(
        starting(&r, "covered stratum "),
        vec!["source", "program", "model", "contexts"]
    );
    assert!(r.contains(&"uncovered stratum verdict unreplayed".to_string()));
    assert!(!r.iter().any(|l| l.starts_with("covered stratum verdict")));

    let p = paths("pos-v04");
    let r = record(&prism(true, &p.list()));
    assert_eq!(line(&r, "answer "), "not now unreplayed verdict");
    assert_eq!(starting(&r, "derived ")[2], "model agreed");
    assert_eq!(starting(&r, "derived ")[3], "contexts agreed");
    assert!(r.contains(&"uncovered stratum verdict unreplayed".to_string()));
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
