//! echo's tests, one binary.
//!
//! Vectors: mirror's 215 `.vector` files and `mirror.facts`, copied as data into
//! docs/spec/echo-vectors/mirror (see its README for the commit and the
//! paths); everything else is written here from mirror's spec text, each case
//! citing its section. No test reads mirror's engine source, or derives from
//! it. The receipt vectors (docs/spec/echo-vectors/receipt) are Seam's,
//! written from mirror's S-f by a second author (prism-036).

mod address;
mod bin;
mod cut;
mod dark2;
mod facts;
mod integrity;
mod r2;
mod r3;
mod r4;
mod r5;
mod r6;
mod readers;
mod receipt;
mod refusals;
mod replay;
mod source;
mod typed;
mod vectors;
mod witness;
