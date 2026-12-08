//! The artifact-state vocabulary, `vocabulary/artifact-states.pact`, read
//! through echo's own pact reader (docs/spec/vocabulary.md).
//!
//! The file is data for readers outside prism (convergence_ci in Gleam,
//! bullet-up's admin page) that never link prism. What it must say is Alex's
//! decided table (2026-12-08, the quorum file `quorum-artifact-states.md`,
//! section "Decided"), the meanings word for word. The arms' wire keys are
//! terni 0.9's serde `status` strings (imperfect/src/lib.rs: "true",
//! "maybe", "false"); echo can't link terni (docs/spec/echo.md §2), so they
//! are written here as the strings.
//!
//! Two addresses: the file's git blob (to fetch it by) and F, echo's facts
//! address over its distinct fact atoms (program.rs), pinned below. P, the
//! program address, covers the `functional` declarations, which F doesn't.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use echo::program;
use echo::source::{self, Record, Source};
use echo::{Atom, Position, Value};

/// F, as echo computes it over the file (never by hand).
const F: &str = "c4ededb21e11f068e14f6ea232bb37fd4566235a51591c2c6ed308c600107e89";
/// P, as echo computes it over the file: the `functional` declarations.
const P: &str = "faf7cc077e54193c2738d8606333dca923355f15209335c51415143bf5d74878";

fn path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../vocabulary/artifact-states.pact")
}

fn file() -> String {
    let p = path();
    fs::read_to_string(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// (key, arm, label, meaning, loss), from the decided table.
const STATES: [(&str, &str, &str, &str, Option<&str>); 6] = [
    (
        "converged",
        "true",
        "Converged",
        "every premise it read agrees",
        None,
    ),
    (
        "stale",
        "maybe",
        "Stale",
        "a premise it read moved since <cut>",
        Some("the moved premise"),
    ),
    (
        "signed",
        "maybe",
        "Signed",
        "a signed exception, with who and \"because\"",
        Some("the signer's ruler: who, and \"because\""),
    ),
    (
        "gap",
        "maybe",
        "Gap",
        "no premises linked: we can't say; never green",
        Some("unobservable"),
    ),
    (
        "tension",
        "maybe",
        "Tension",
        "two linked readings disagree for one question",
        Some("the two readings that disagree, for the one question"),
    ),
    (
        "unreadable",
        "false",
        "Unreadable",
        "refused / nonsense / couldn't compute",
        None,
    ),
];

/// (key, label, meaning), from the decided table.
const REACH: [(&str, &str, &str); 3] = [
    ("ours", "Ours", "nobody outside holds anything"),
    (
        "shared",
        "Shared",
        "they hold a name we can still repoint (ref, URL, the running service)",
    ),
    (
        "theirs",
        "Theirs",
        "they hold the bytes; a correction is only an offer (Mirror. Offer. Wait.)",
    ),
];

/// (wire key, label): terni 0.9's serde `status` strings.
const ARMS: [(&str, &str); 3] = [("true", "True"), ("maybe", "Maybe"), ("false", "False")];

/// Every `functional` declaration the file must carry.
const FUNCTIONAL: [(&str, usize, usize); 7] = [
    ("state_arm", 1, 2),
    ("state_label", 1, 2),
    ("state_means", 1, 2),
    ("state_loss", 1, 2),
    ("reach", 1, 2),
    ("reach", 1, 3),
    ("arm", 1, 2),
];

fn atom(pred: &str, args: &[&str]) -> (String, Vec<Value>) {
    (
        pred.to_string(),
        args.iter().map(|a| Value::Sym(a.to_string())).collect(),
    )
}

/// The facts the decided table calls for, exactly.
fn decided() -> BTreeSet<(String, Vec<Value>)> {
    let mut out = BTreeSet::new();
    for (key, arm, label, means, loss) in STATES {
        out.insert(atom("state_arm", &[key, arm]));
        out.insert(atom("state_label", &[key, label]));
        out.insert(atom("state_means", &[key, means]));
        if let Some(loss) = loss {
            out.insert(atom("state_loss", &[key, loss]));
        }
    }
    for (key, label, means) in REACH {
        out.insert(atom("reach", &[key, label, means]));
    }
    for (key, label) in ARMS {
        out.insert(atom("arm", &[key, label]));
    }
    out
}

/// What's wrong with a vocabulary text, read through echo: every reader
/// hole (located, never repaired), every fact the table doesn't call for or
/// that's missing, every missing declaration, every declaration a pair of
/// facts violates.
fn problems(text: &[u8]) -> (Source, Vec<String>) {
    let src = source::read(text);
    let mut out: Vec<String> = src
        .unread
        .iter()
        .map(|u| format!("hole at {} (byte {})", u.at, u.offset))
        .collect();
    let mut facts = BTreeSet::new();
    let mut declared = BTreeSet::new();
    for l in &src.lines {
        match &l.record {
            Record::Fact(Atom { pred, args }) => {
                facts.insert((pred.clone(), args.clone()));
            }
            Record::Functional { pred, key, value } => {
                declared.insert((pred.clone(), key.clone(), value.clone()));
            }
            other => out.push(format!("line {}: not a fact: {other:?}", l.line)),
        }
    }
    let want = decided();
    for f in want.difference(&facts) {
        out.push(format!("missing {f:?}"));
    }
    for f in facts.difference(&want) {
        out.push(format!("not decided {f:?}"));
    }
    for (pred, k, v) in FUNCTIONAL {
        let d = (pred.to_string(), vec![k.to_string()], v.to_string());
        if !declared.contains(&d) {
            out.push(format!("undeclared functional {pred}({k}) -> {v}"));
        }
    }
    for (pred, key, value) in &declared {
        let pos = |p: &String| p.parse::<usize>().expect("a position") - 1;
        let key: Vec<usize> = key.iter().map(pos).collect();
        let value = pos(value);
        let mut seen: BTreeMap<Vec<&Value>, BTreeSet<&Value>> = BTreeMap::new();
        for (p, args) in &facts {
            if p != pred || key.iter().chain([&value]).any(|&i| i >= args.len()) {
                continue;
            }
            let k = key.iter().map(|&i| &args[i]).collect();
            seen.entry(k).or_default().insert(&args[value]);
        }
        for (k, vs) in seen {
            if vs.len() > 1 {
                out.push(format!("functional {pred} violated at {k:?}: {vs:?}"));
            }
        }
    }
    (src, out)
}

#[test]
fn vocabulary_reads_whole_and_says_what_alex_decided() {
    let text = file();
    let (src, problems) = problems(text.as_bytes());
    assert_eq!(problems, Vec::<String>::new());
    assert!(text.is_ascii(), "ASCII only");
    assert!(!text.contains('\r'), "LF only");
    // The wire keys: lowercase, terni's three, every state on one of them.
    let arms: BTreeSet<&str> = ARMS.iter().map(|a| a.0).collect();
    assert_eq!(arms, BTreeSet::from(["true", "maybe", "false"]));
    assert!(STATES.iter().all(|s| arms.contains(s.1)));
    assert_eq!(
        (hex(&program::facts(&src)), hex(&program::program(&src))),
        (F.to_string(), P.to_string()),
        "F and P, as echo computes them"
    );
}

#[test]
fn vocabulary_empty_says_nothing_decided() {
    let (_, problems) = problems(b"");
    assert!(problems.iter().any(|p| p.starts_with("missing")));
    assert!(problems.iter().any(|p| p.starts_with("undeclared")));
}

#[test]
fn vocabulary_f_ignores_line_order_and_spacing() {
    let text = file();
    // Reversed, trailing spaces, more spaces between arguments: the
    // grammar's `{ " " }` and `sp0`, never inside a `sym`'s quotes.
    let mut lines: Vec<String> = text.lines().map(|l| format!("{l}   ")).collect();
    lines.reverse();
    let shuffled = lines.join("\n").replace(", sym \"", ",    sym \"");
    assert_ne!(shuffled, text);
    let (src, problems) = problems(shuffled.as_bytes());
    assert_eq!(problems, Vec::<String>::new());
    assert_eq!(hex(&program::facts(&src)), F);
}

/// The file with one replacement, checked that the replacement took.
fn broken(from: &str, to: &str) -> String {
    let text = file();
    assert!(text.contains(from), "{from} not in the file");
    text.replacen(from, to, 1)
}

#[test]
fn vocabulary_catches_signed_mapped_to_true() {
    let text = broken("state_arm(signed, maybe)", "state_arm(signed, true)");
    let (_, problems) = problems(text.as_bytes());
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with("not decided") && p.contains("\"signed\"")),
        "{problems:?}"
    );
    assert!(
        problems.iter().any(|p| p.starts_with("missing")),
        "{problems:?}"
    );
}

#[test]
fn vocabulary_catches_a_state_with_two_arms() {
    let text = format!("{}fact state_arm(stale, true)\n", file());
    let (_, problems) = problems(text.as_bytes());
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with("functional state_arm violated") && p.contains("\"stale\"")),
        "{problems:?}"
    );
}

#[test]
fn vocabulary_catches_a_non_ascii_byte_located_not_repaired() {
    let text = broken("sym \"Converged\"", "sym \"Converg\u{e9}d\"");
    let at = text.find('\u{e9}').expect("the byte");
    let line = text[..at].matches('\n').count() + 1;
    let column = at - text[..at].rfind('\n').map_or(0, |n| n + 1) + 1;
    let (src, problems) = problems(text.as_bytes());
    assert_eq!(src.unread.len(), 1);
    assert_eq!(src.unread[0].offset, at);
    assert_eq!(src.unread[0].at, Position { line, column });
    // Not repaired: the line is a hole, so its fact is missing, not mended.
    assert!(problems.iter().any(|p| p.starts_with("hole at")));
    assert!(
        problems
            .iter()
            .any(|p| p.starts_with("missing") && p.contains("\"Converged\"")),
        "{problems:?}"
    );
}
