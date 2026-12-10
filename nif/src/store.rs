//! echo's receipt store over a directory (docs/spec/nif.md §3).

use std::path::PathBuf;

use echo::receipt::{Oid, Store};

/// A bare sha256 repository's loose objects, `<root>/objects/<2>/<62>`.
pub struct Fs {
    pub root: PathBuf,
}

impl Store for Fs {
    fn loose(&self, _oid: &Oid) -> Option<Vec<u8>> {
        None
    }
}
