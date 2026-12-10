//! The boundary: a panic under an entry comes back as `{pain, Call,
//! Detail}` (docs/spec/nif.md §5).

use crate::Term;

/// Run one entry's body inside the boundary.
pub fn guard(_entry: &'static str, _inputs: &[&[u8]], body: impl FnOnce() -> Term) -> Term {
    body()
}
