//! prism-nif: echo inside the BEAM, with prism's boundary around it
//! (docs/spec/nif.md).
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
//! (checks.nif-smoke).
#![deny(unsafe_code)]

#[cfg(panic = "abort")]
compile_error!("prism-nif needs panic = \"unwind\": a crash comes back as a value only if it unwinds to the boundary");

pub mod pain;
pub mod store;

#[allow(unsafe_code)] // rustler's macros expand to the NIF ABI's unsafe extern fns
mod nif;

use echo::receipt;
use echo::replay;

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

/// [`replay_certificate`] within `budget` ground rule instances.
pub fn replay_certificate_within(
    _certificate: &[u8],
    _record: &[u8],
    _source: &[u8],
    _budget: u64,
) -> Term {
    Term::Atom("unbuilt")
}

/// `check_receipt(Receipt, Call, StorePath)`.
pub fn check_receipt(_receipt: &[u8], _call: &[u8], _store: &[u8]) -> Term {
    Term::Atom("unbuilt")
}

/// echo's certificate verdict as a term (docs/spec/nif.md §4).
pub fn certificate_term(_verdict: &replay::Verdict) -> Term {
    Term::Atom("unbuilt")
}

/// echo's receipt verdict as a term (docs/spec/nif.md §4).
pub fn receipt_term(_verdict: &receipt::Verdict) -> Term {
    Term::Atom("unbuilt")
}
