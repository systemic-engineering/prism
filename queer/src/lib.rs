//! queer: echo inside the BEAM, with prism's boundary around it
//! (docs/spec/queer.md).
//!
//! The BEAM's norm is "let it crash": a crash disappears into a restart
//! count. queer makes that norm strange. A crash comes back as a value,
//! `{pain, Call, Detail}`, held, never silently retried. It is the one
//! crate that holds the `unsafe` the floor forbids (rustler's glue), and it
//! never links prismqueer, the lab (LAPACK): checks.queer-independent.
//!
//! Bytes in, a verdict term out, in terni's arms: `{true, …}`, `{maybe, …}`,
//! `{false, …}`. A panic anywhere under an entry (in echo, or in the store
//! echo reads through) is caught at the boundary and comes back as a value,
//! the algedonic signal `{pain, Call, Detail}` ([`pain`]): never an
//! exception, never rustler's `nif_panicked`, and the calling process lives.
//! Pain is no verdict at all; running out of echo's own budget is a verdict
//! (`{maybe, {uncertain, budget, N}}`).
//!
//! The entries and the mapping are plain Rust over [`Term`], an owned term
//! tree, so the boundary is tested without the BEAM (tests/main.rs); the
//! glue (`nif`) only encodes a [`Term`] and runs inside the BEAM
//! (checks.queer-smoke).
#![deny(unsafe_code)]

#[cfg(panic = "abort")]
compile_error!("queer needs panic = \"unwind\": a crash comes back as a value only if it unwinds to the boundary");

pub mod pain;
pub mod store;

#[cfg(feature = "beam")]
#[allow(unsafe_code)] // rustler's macros expand to the NIF ABI's unsafe extern fns
mod nif;

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;

use echo::receipt::{self, Finding, Hole, Reason, Unfit};
use echo::replay::{self, Inputs, Verdict};

/// An Erlang term, owned: what an entry answers, before the glue encodes
/// it. Atoms are `'static`: no atom is ever made from input.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Atom(&'static str),
    Int(u64),
    Bin(Vec<u8>),
    Tuple(Vec<Term>),
    List(Vec<Term>),
}

/// `replay_certificate(Cert, Record, Source)` within echo's pinned budget.
pub fn replay_certificate(certificate: &[u8], record: &[u8], source: &[u8]) -> Term {
    replay_certificate_within(certificate, record, source, replay::BUDGET)
}

/// [`replay_certificate`] within `budget` ground rule instances (the NIF
/// always passes echo's pinned [`replay::BUDGET`]). No score: echo replays
/// none before R9.
pub fn replay_certificate_within(
    certificate: &[u8],
    record: &[u8],
    source: &[u8],
    budget: u64,
) -> Term {
    let inputs = [certificate, record, source];
    pain::guard("replay_certificate", &inputs, || {
        let answer = replay::replay(
            &Inputs {
                source: Some(source),
                certificate: Some(certificate),
                record: Some(record),
                score: None,
            },
            budget,
        );
        certificate_term(&answer.verdict)
    })
}

/// `check_receipt(Receipt, Call, StorePath)`: the call is
/// [`receipt::Call::read`]'s text, the store a bare sha256 repository's
/// directory ([`store::Fs`]), its path as bytes.
pub fn check_receipt(receipt: &[u8], call: &[u8], store: &[u8]) -> Term {
    let inputs = [receipt, call, store];
    pain::guard("check_receipt", &inputs, || {
        let call = match receipt::Call::read(call) {
            Ok(c) => c,
            Err(h) => return arm("false", hole("call", &h)),
        };
        let store = store::Fs {
            root: OsStr::from_bytes(store).into(),
        };
        receipt_term(&receipt::replay(receipt, &call, &store))
    })
}

fn arm(word: &'static str, t: Term) -> Term {
    Term::Tuple(vec![Term::Atom(word), t])
}

fn tuple<const N: usize>(v: [Term; N]) -> Term {
    Term::Tuple(v.into())
}

fn bin(b: &[u8]) -> Term {
    Term::Bin(b.to_vec())
}

/// echo's certificate verdict as a term (docs/spec/queer.md §4): the verdict
/// line's words, in terni's arm. A refutation is a value (`true`); a check
/// that can't decide is `maybe`; an input that doesn't read is `false`.
pub fn certificate_term(verdict: &Verdict) -> Term {
    use Term::{Atom, Int, List};
    match verdict {
        Verdict::Rings => arm("true", Atom("rings")),
        Verdict::Dissonant(intervals) => arm(
            "true",
            tuple([
                Atom("dissonant"),
                List(intervals.iter().map(|i| bin(i.text().as_bytes())).collect()),
            ]),
        ),
        Verdict::Uncertain { budget } => arm(
            "maybe",
            tuple([Atom("uncertain"), Atom("budget"), Int(*budget)]),
        ),
        Verdict::Unreplayed(stratum) => arm(
            "maybe",
            tuple([Atom("unknown"), Atom("unreplayed"), Atom(stratum)]),
        ),
        Verdict::Shadow => arm("maybe", tuple([Atom("unknown"), Atom("shadow")])),
        Verdict::Budget { run, unit } => arm(
            "maybe",
            tuple([Atom("unknown"), Atom("budget"), Atom(run), Atom(unit)]),
        ),
        Verdict::Unreadable { input, at } => arm(
            "false",
            tuple([
                Atom("unknown"),
                Atom("unreadable"),
                Atom(input.name()),
                tuple([Int(at.line as u64), Int(at.column as u64)]),
            ]),
        ),
        Verdict::Io(inputs) => arm(
            "false",
            tuple([
                Atom("unknown"),
                Atom("io"),
                List(inputs.iter().map(|i| Atom(i.name())).collect()),
            ]),
        ),
    }
}

/// echo's receipt verdict as a term (docs/spec/queer.md §4), in the receipt
/// vectors' words (`expect`: `where`, `expected`, `found`, `reason`).
pub fn receipt_term(verdict: &receipt::Verdict) -> Term {
    use Term::{Atom, Int};
    match verdict {
        receipt::Verdict::True(Finding::Match) => arm("true", Atom("match")),
        receipt::Verdict::True(Finding::Mismatch {
            at,
            expected,
            found,
        }) => arm(
            "true",
            tuple([
                Atom("mismatch"),
                tuple([Atom("line"), Int(*at as u64)]),
                bin(expected.as_bytes()),
                bin(found.as_bytes()),
            ]),
        ),
        receipt::Verdict::Maybe(reason) => arm(
            "maybe",
            match reason {
                Reason::Absent(oid) => tuple([Atom("absent"), bin(oid)]),
                Reason::StoreLocal(oid) => tuple([Atom("store-local"), bin(oid)]),
                Reason::Unreplayed => tuple([Atom("unreplayed"), Atom("record")]),
            },
        ),
        receipt::Verdict::False(h) => arm("false", hole("receipt", h)),
    }
}

/// `{Which, {Line, Column}, What}`: where `which` stops reading, and why.
fn hole(which: &'static str, h: &Hole) -> Term {
    use Term::{Atom, Int};
    let what = match h.what {
        Unfit::Empty => Atom("empty"),
        Unfit::Utf8 => Atom("utf8"),
        Unfit::Control => Atom("control"),
        Unfit::Unended => Atom("unended"),
        Unfit::Key => Atom("key"),
        Unfit::Padding => Atom("padding"),
        Unfit::Order => Atom("order"),
        Unfit::Short => Atom("short"),
        Unfit::Hex => Atom("hex"),
        Unfit::Uppercase => Atom("uppercase"),
        Unfit::Kind => Atom("kind"),
        Unfit::Fault => Atom("fault"),
        Unfit::Count => Atom("count"),
        Unfit::Escape => Atom("escape"),
        Unfit::Selection => Atom("selection"),
        Unfit::Expected(s) => tuple([Atom("expected"), bin(s.as_bytes())]),
    };
    tuple([
        Atom(which),
        tuple([Int(h.at.line as u64), Int(h.at.column as u64)]),
        what,
    ])
}
