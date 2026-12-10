//! The boundary: a panic under an entry comes back as the value `{pain,
//! Call, Detail}`, the algedonic signal (docs/spec/queer.md §5). Pain means no
//! verdict at all; a verdict, even `maybe`, is never pain.
//!
//! - `Call`: the call's address, the fragment under `@prism/queer` labelled
//!   with the entry's name over each input's BLAKE3 (echo's address law and
//!   echo's `heard`): which call hurt, without its bytes.
//! - `Detail`: `{{File, Line, Column}, Heard}`, where the panic was raised
//!   (`std::panic::Location`, from the hook) and each input's address; or
//!   `{unlocated, Heard}` when the hook saw nothing (another hook replaced
//!   ours). Never an input's bytes, never the panic's message: a message
//!   can carry input.
//!
//! The hook is process-wide and set once ([`Once`]); it chains to the hook
//! that was there. It captures only on a thread that is inside a boundary
//! (a thread-local flag), into a thread-local, and prints nothing there;
//! everywhere else the previous hook runs as before. The BEAM's dirty
//! schedulers are threads, so concurrent entries don't see each other's
//! capture.

use std::cell::{Cell, RefCell};
use std::panic::{self, AssertUnwindSafe};
use std::sync::Once;

use echo::address::{self, Tau};

use crate::Term;

/// A panic's location: file, line, column.
type Location = (String, u32, u32);

thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
    static CAUGHT: RefCell<Option<Location>> = const { RefCell::new(None) };
}

static HOOK: Once = Once::new();

fn install() {
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if INSIDE.with(Cell::get) {
                let at = info
                    .location()
                    .map(|l| (l.file().to_string(), l.line(), l.column()));
                CAUGHT.with(|c| *c.borrow_mut() = at);
            } else {
                previous(info);
            }
        }));
    });
}

/// Run one entry's `body` inside the boundary: its term, or, if it panics,
/// the pain term for this call. The payload is dropped unread.
pub fn guard(entry: &'static str, inputs: &[&[u8]], body: impl FnOnce() -> Term) -> Term {
    install();
    let outer = INSIDE.with(|i| i.replace(true));
    CAUGHT.with(|c| c.borrow_mut().take());
    let result = panic::catch_unwind(AssertUnwindSafe(body));
    INSIDE.with(|i| i.set(outer));
    match result {
        Ok(t) => t,
        Err(payload) => {
            drop(payload);
            let at = CAUGHT.with(|c| c.borrow_mut().take());
            pain(entry, inputs, at)
        }
    }
}

/// `{pain, Call, Detail}` for `entry` over `inputs`.
fn pain(entry: &'static str, inputs: &[&[u8]], at: Option<Location>) -> Term {
    let heard: Vec<address::Address> = inputs.iter().map(|i| address::hash(i)).collect();
    let tau = Tau::root("@prism/queer").expect("no NUL in the name");
    let call = address::fragment(&tau, entry, &heard);
    let location = match at {
        Some((file, line, column)) => Term::Tuple(vec![
            Term::Bin(file.into_bytes()),
            Term::Int(line.into()),
            Term::Int(column.into()),
        ]),
        None => Term::Atom("unlocated"),
    };
    let heard = Term::List(heard.iter().map(|a| Term::Bin(a.to_vec())).collect());
    Term::Tuple(vec![
        Term::Atom("pain"),
        Term::Bin(call.to_vec()),
        Term::Tuple(vec![location, heard]),
    ])
}
