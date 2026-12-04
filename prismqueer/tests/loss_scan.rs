//! P6 (standing-002): every `Loss` prism implements keeps terni 0.8's laws
//! and is no bare number. A source scan, like `laws/tests/floor.rs`, plus a
//! law test per impl.
//!
//! The scan reads every crate's `src/` in the workspace but terni's (the
//! `imperfect` submodule, which carries its own law, `tests/loss_laws.rs`
//! there), outside comments, and finds each `impl … Loss for X` (and
//! `Chaos for X`: `chaos::Chaos` is `Loss`). For each:
//!
//! - **listed:** X is in [`LISTED`], so a law test below covers it;
//! - **no bare number:** X is not a struct of one numeric field, nor an
//!   alias of a number (rule 1: no number without its ruler);
//! - **combine never adds:** `fn combine`'s body has no `+`, `add`, or
//!   `sum` (T2: joined, never netted).
//!
//! The law per impl: `zero()` is the identity and reads zero, `total()`
//! absorbs, and `total()` is neither `zero()` nor reads zero (T1).
//!
//! A breach that is a design question, not a bug, is named in [`OPEN`] with
//! its reason: a visible list, never a file exemption.

#![cfg(all(feature = "lapack", feature = "fate"))]

use std::fs;
use std::path::{Path, PathBuf};

use prismqueer::audit::{Bound, Sampled};
use prismqueer::chaos::Unmeasured;
use prismqueer::fate::ManifoldLoss;
use prismqueer::spectral::settle::{Mode, Tail};
use prismqueer::time::{Monophony, Progression};
use prismqueer::{Dropped, Magnitude, NamedRuler};
use terni::Loss;

/// Every `Loss` impl prism has, by the type name the scan finds.
const LISTED: [&str; 7] = [
    "Dropped",
    "Magnitude",
    "Sampled",
    "Tail",
    "Progression",
    "ManifoldLoss",
    "Unmeasured",
];

/// Breaches that are open design questions, with the law they break and
/// why. Each is a question for Alex, not a bug papered over; removing one
/// here makes its law bite again.
const OPEN: [(&str, &str, &str); 3] = [
    (
        "ManifoldLoss",
        "combine never adds",
        "a displacement matrix: combine is composition (between(a, b) + between(b, c) = \
         between(a, c)), not readings netted under two rulers; a list of deltas would keep \
         each step and lose the telescoping (standing-002 P6, prism-Reed 2026-12-04)",
    ),
    (
        "Unmeasured",
        "total is never zero",
        "the trivial monoid of a step that measured nothing (prism-019 #1): one element, its \
         own identity and absorber, by design; is_zero is false so it never reads lossless",
    ),
    (
        "Unmeasured",
        "zero is the identity",
        "same: Unmeasured::zero() is Unmeasured and does not read zero, on purpose",
    ),
];

const NUMERIC: [&str; 14] = [
    "f64", "f32", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128",
    "isize",
];

fn is_open(ty: &str, law: &str) -> bool {
    OPEN.iter().any(|(t, l, _)| *t == ty && *l == law)
}

/// The code of a source, comments dropped: whole comment lines, and the
/// rest of a line from `//` on.
fn code(source: &str) -> String {
    source
        .lines()
        .map(|line| match line.find("//") {
            Some(i) => &line[..i],
            None => line,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a readable directory") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// Every crate's `src/` in the workspace, terni's excepted.
fn sources() -> Vec<(PathBuf, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in fs::read_dir(&root).expect("the workspace root") {
        let krate = krate.expect("an entry").path();
        let name = krate.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name == "imperfect" || name.starts_with('.') || name == "target" {
            continue;
        }
        if krate.join("Cargo.toml").is_file() && krate.join("src").is_dir() {
            rust_files(&krate.join("src"), &mut files);
        }
    }
    files
        .into_iter()
        .map(|p| {
            let text = code(&fs::read_to_string(&p).expect("a readable source"));
            (p, text)
        })
        .collect()
}

/// The text between the brace that opens at or after `from` and its match.
fn block(text: &str, from: usize) -> &str {
    let open = from + text[from..].find('{').expect("a block");
    let mut depth = 0usize;
    for (i, c) in text[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return &text[open + 1..open + i];
                }
            }
            _ => {}
        }
    }
    panic!("an unclosed block")
}

/// One `Loss` impl: its type's name, its file and its impl block.
struct Impl {
    ty: String,
    file: PathBuf,
    body: String,
}

fn impls() -> Vec<Impl> {
    let mut found = Vec::new();
    for (file, text) in sources() {
        for (at, _) in text.match_indices("impl") {
            let head_end = at + text[at..].find('{').unwrap_or(0);
            let head = &text[at..head_end];
            let is_loss = ["Loss for ", "Chaos for "].iter().any(|k| head.contains(k));
            if !is_loss || head.contains("Metric for") {
                continue;
            }
            let after = head.rsplit(" for ").next().expect("a type").trim();
            let ty: String = after
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            found.push(Impl {
                ty,
                file: file.clone(),
                body: block(&text, at).to_string(),
            });
        }
    }
    found
}

#[test]
fn the_scan_finds_every_impl_and_each_is_listed() {
    let found = impls();
    let names: Vec<&str> = found.iter().map(|i| i.ty.as_str()).collect();
    assert!(
        names.contains(&"Dropped"),
        "the scan finds nothing: {names:?}"
    );
    for i in &found {
        assert!(
            LISTED.contains(&i.ty.as_str()),
            "{} in {} is a Loss no law test covers",
            i.ty,
            i.file.display()
        );
    }
    for l in LISTED {
        assert!(names.contains(&l), "{l} is listed and no longer found");
    }
}

#[test]
fn no_loss_is_a_bare_number() {
    for (file, text) in sources() {
        for i in impls().iter().filter(|i| i.file == file) {
            for shape in ["(", " {"] {
                let def = format!("struct {}{shape}", i.ty);
                let generic = format!("struct {}<", i.ty);
                let Some(at) = text.find(&def).or_else(|| text.find(&generic)) else {
                    continue;
                };
                let rest = &text[at..];
                let (open, close) = match rest.find(['(', '{']) {
                    Some(o) if rest.as_bytes()[o] == b'(' => (o, rest.find(')').unwrap()),
                    Some(o) => (o, rest.find('}').unwrap()),
                    None => continue,
                };
                let fields: Vec<&str> = rest[open + 1..close]
                    .split(',')
                    .map(str::trim)
                    .filter(|f| !f.is_empty())
                    .collect();
                let bare = fields.len() == 1 && {
                    let t = fields[0].rsplit([':', ' ']).next().unwrap_or("").trim();
                    NUMERIC.contains(&t)
                };
                assert!(!bare, "{} in {} is a bare number", i.ty, file.display());
            }
            for n in NUMERIC {
                let alias = format!("type {} = {n};", i.ty);
                assert!(!text.contains(&alias), "{} is an alias of {n}", i.ty);
            }
        }
    }
}

#[test]
fn every_open_question_is_still_open() {
    // An entry whose law now holds is stale: strike it.
    for (ty, l, why) in OPEN {
        assert!(!why.is_empty() && LISTED.contains(&ty), "{ty}: {l}");
    }
    let mut moved = ManifoldLoss::zero();
    moved.delta[0][1] = 0.5;
    assert!(law(Unmeasured, |a, b| a == b).contains(&"total is never zero"));
    assert!(law(Unmeasured, |a, b| a == b).contains(&"zero is the identity"));
    let doubled = moved.clone().combine(moved);
    assert_eq!(
        doubled.delta[0][1], 1.0,
        "ManifoldLoss's combine still adds"
    );
}

#[test]
fn no_combine_adds() {
    for i in impls() {
        let Some(at) = i.body.find("fn combine") else {
            panic!("{} has no combine", i.ty)
        };
        let body = block(&i.body, at);
        let adds = ["+", "add(", "_add", ".sum(", ".sum::<"]
            .iter()
            .any(|t| body.contains(t));
        assert!(
            !adds || is_open(&i.ty, "combine never adds"),
            "{}'s combine adds (in {}): {body}",
            i.ty,
            i.file.display()
        );
    }
}

/// The law per impl. `eq` compares two losses; `sample` is one that is a
/// loss. Returns the laws broken.
fn law<L: Loss + std::fmt::Debug>(sample: L, eq: impl Fn(&L, &L) -> bool) -> Vec<&'static str> {
    let mut broken = Vec::new();
    if L::total().is_zero() {
        broken.push("total is never zero");
    }
    if eq(&L::total(), &L::zero()) {
        broken.push("total is never zero");
    }
    if !L::zero().is_zero() {
        broken.push("zero is the identity");
    }
    if !eq(&L::zero().combine(sample.clone()), &sample)
        || !eq(&sample.clone().combine(L::zero()), &sample)
    {
        broken.push("zero is the identity");
    }
    if !eq(&sample.clone().combine(L::total()), &L::total())
        || !eq(&L::total().combine(sample.clone()), &L::total())
    {
        broken.push("total absorbs");
    }
    broken.dedup();
    broken
}

fn holds<L: Loss + std::fmt::Debug>(ty: &str, sample: L, eq: impl Fn(&L, &L) -> bool) {
    let broken: Vec<_> = law(sample, eq)
        .into_iter()
        .filter(|l| !is_open(ty, l))
        .collect();
    assert!(broken.is_empty(), "{ty}: {broken:?}");
}

const R: NamedRuler = NamedRuler::unsigned("loss_scan", "the scan's sample");

#[test]
fn dropped_keeps_the_law() {
    holds("Dropped", Dropped::new([1usize, 4]), |a, b| a == b);
}

#[test]
fn magnitude_keeps_the_law() {
    holds("Magnitude", Magnitude::one(2.0, R), |a, b| a == b);
}

#[test]
fn sampled_keeps_the_law() {
    let bound = Bound {
        population: 100,
        sampled: 10,
        rate: num_rational::BigRational::from_integer(1.into()),
        confidence: num_rational::BigRational::from_integer(1.into()),
        established: false,
    };
    holds("Sampled", Sampled::of(bound), |a, b| a == b);
}

#[test]
fn tail_keeps_the_law() {
    let tail = Tail {
        moving: vec![Mode {
            eigenvalue: 1.0,
            was: 1.0,
            now: 0.5,
        }],
        ..Tail::zero()
    };
    holds("Tail", tail, |a, b| a == b);
}

#[test]
fn progression_keeps_the_law() {
    let line = Progression::<u8, Monophony>::from_word([1u8, 2]);
    holds("Progression", line, |a, b| a == b);
}

#[test]
fn manifold_loss_keeps_the_law() {
    let mut moved = ManifoldLoss::zero();
    moved.delta[0][1] = 0.5;
    holds("ManifoldLoss", moved, |a, b| {
        a.delta
            .iter()
            .flatten()
            .zip(b.delta.iter().flatten())
            .all(|(x, y)| x == y || (x.is_nan() && y.is_nan()))
    });
}

#[test]
fn unmeasured_keeps_the_law() {
    holds("Unmeasured", Unmeasured, |a, b| a == b);
}
