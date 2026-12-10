//! The test binary's link (docs/spec/queer.md §2).
//!
//! On Linux rustler names the NIF API (`enif_*`) directly, and only the BEAM
//! defines it: the cdylib may leave those references undefined (the BEAM
//! resolves them when it loads the library), an executable may not. The
//! test binary links the glue too but never calls into it (the glue runs
//! only inside the BEAM; checks.queer-smoke is its route), so it links with
//! them unresolved. On macOS rustler looks the API up when the library
//! loads (dlsym), and nothing is needed.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux") {
        println!("cargo:rustc-link-arg-tests=-Wl,--unresolved-symbols=ignore-in-object-files");
    }
}
