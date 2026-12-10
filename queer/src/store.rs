//! echo's receipt store over a directory (docs/spec/queer.md §3).

use std::path::PathBuf;

use echo::receipt::{Oid, Store};

/// A bare sha256 repository's loose objects, `<root>/objects/<2>/<62>`.
pub struct Fs {
    pub root: PathBuf,
}

impl Store for Fs {
    /// The loose file as stored, or `None` when it can't be read (echo calls
    /// that absent: a gap, `{maybe, {absent, Oid}}`).
    fn loose(&self, oid: &Oid) -> Option<Vec<u8>> {
        let h: String = oid.iter().map(|b| format!("{b:02x}")).collect();
        #[cfg(feature = "pain-probe")]
        if self.root.as_os_str() == "pain-probe" {
            // The message carries input (the address asked for): the
            // boundary must never let it out.
            panic!("pain-probe: asked for {h}");
        }
        std::fs::read(self.root.join("objects").join(&h[..2]).join(&h[2..])).ok()
    }
}
