//! The glue: the BEAM's side of each entry (docs/spec/queer.md §6). It runs
//! only inside the BEAM, so no test here reaches it; checks.queer-smoke loads
//! the built library in `erl` and calls every entry.
//!
//! Each entry comes in two arities: the bare one answers the [`Term`]; the
//! one with a trailing `Open` token answers `{settled, Open, Term}`, the
//! token echoed back unchanged, so the Erlang side can mark "open" before
//! the call and "settled" after it (§7). The body runs inside the boundary
//! ([`crate::pain::guard`], in the entry functions it calls); a pain is a
//! settled answer too.

// coverage: skip-start(environment: the NIF glue runs only inside the BEAM, which loads the cdylib; checks.queer-smoke calls every entry there, the second route)
use rustler::types::tuple::make_tuple;
use rustler::{Atom, Binary, Encoder, Env, NewBinary};

use crate::Term;

rustler::atoms! { settled }

fn encode<'a>(env: Env<'a>, t: &Term) -> rustler::Term<'a> {
    match t {
        Term::Atom(a) => Atom::from_str(env, a)
            .expect("a static atom under 255 bytes")
            .encode(env),
        Term::Int(n) => n.encode(env),
        Term::Bin(b) => {
            let mut out = NewBinary::new(env, b.len());
            out.as_mut_slice().copy_from_slice(b);
            rustler::Term::from(out)
        }
        Term::Tuple(v) => {
            let terms: Vec<rustler::Term<'a>> = v.iter().map(|x| encode(env, x)).collect();
            make_tuple(env, &terms)
        }
        Term::List(v) => v
            .iter()
            .map(|x| encode(env, x))
            .collect::<Vec<rustler::Term<'a>>>()
            .encode(env),
    }
}

fn settle<'a>(env: Env<'a>, open: rustler::Term<'a>, t: &Term) -> rustler::Term<'a> {
    make_tuple(env, &[settled().encode(env), open, encode(env, t)])
}

#[rustler::nif(schedule = "DirtyCpu")]
fn replay_certificate<'a>(
    env: Env<'a>,
    certificate: Binary<'a>,
    record: Binary<'a>,
    source: Binary<'a>,
) -> rustler::Term<'a> {
    encode(
        env,
        &crate::replay_certificate(&certificate, &record, &source),
    )
}

#[rustler::nif(name = "replay_certificate", schedule = "DirtyCpu")]
fn replay_certificate_open<'a>(
    env: Env<'a>,
    certificate: Binary<'a>,
    record: Binary<'a>,
    source: Binary<'a>,
    open: rustler::Term<'a>,
) -> rustler::Term<'a> {
    settle(
        env,
        open,
        &crate::replay_certificate(&certificate, &record, &source),
    )
}

#[rustler::nif(schedule = "DirtyCpu")]
fn check_receipt<'a>(
    env: Env<'a>,
    receipt: Binary<'a>,
    call: Binary<'a>,
    store: Binary<'a>,
) -> rustler::Term<'a> {
    encode(env, &crate::check_receipt(&receipt, &call, &store))
}

#[rustler::nif(name = "check_receipt", schedule = "DirtyCpu")]
fn check_receipt_open<'a>(
    env: Env<'a>,
    receipt: Binary<'a>,
    call: Binary<'a>,
    store: Binary<'a>,
    open: rustler::Term<'a>,
) -> rustler::Term<'a> {
    settle(env, open, &crate::check_receipt(&receipt, &call, &store))
}

rustler::init!("queer");
// coverage: skip-end
