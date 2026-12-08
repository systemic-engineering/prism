# An artifact's states: the vocabulary file

*Decided by Alex, 2026-12-08 (the quorum file `quorum-artifact-states.md`, section "Decided"). Format: prism-Reed's sketch, with bullet-up-Reed's decision on the wire keys.*

**The file:** `vocabulary/artifact-states.pact`. One data file, for readers outside prism (convergence_ci in Gleam, bullet-up's admin page) that never link prism. It sits at the repo root, not under `docs/spec/echo-vectors/`: those are conformance data for echo itself, this is a published artifact that echo happens to check.

## What it says

- **Six agreement states**, each with its terni arm (`state_arm`), label (`state_label`), meaning (`state_means`) and, for the four `maybe` states, what the `Maybe` carries (`state_loss`): converged → true; stale, signed, gap, tension → maybe; unreadable → false.
- **Reach:** `reach(key, label, meaning)` for ours / shared / theirs.
- **terni's arms:** `arm(key, label)`; the keys are terni 0.9's serde `status` strings, `true` / `maybe` / `false` (`imperfect/src/lib.rs`).
- **Lowercase identifiers are the wire keys**; the capitalised words are labels only. A reader keys on `converged` and prints `Converged`.
- `functional state_arm(1) -> 2` (and the same for `state_label`, `state_means`, `state_loss`, `arm`, `reach(1) -> 2`, `reach(1) -> 3`): a key decides its value, so each state has exactly one arm.
- `affected = Stale × Theirs` is computed, never stored, so it isn't in the file.

The grammar is echo's frozen pact grammar (`echo/src/source.rs`, the EBNF at its head): ASCII 0x20–0x7E and LF only, a `#` comment in column 1, one record per line, `fact pred(arg, …)` with an argument either a lowercase name or `sym "<printable ASCII, \" and \\ escaped>"`. A bare name and `sym "<name>"` are one constant.

## Two addresses

| | Value | Covers |
|---|---|---|
| git blob | `f245469cc6d9b458c6f1061bc95b055f13a76dbc` | the bytes: fetch the file by it |
| **F** | `c4ededb21e11f068e14f6ea232bb37fd4566235a51591c2c6ed308c600107e89` | the distinct facts: what the file says |
| P | `faf7cc077e54193c2738d8606333dca923355f15209335c51415143bf5d74878` | the `functional` declarations |

**F** is echo's facts address (`echo/src/program.rs`): `fragment(τ @pact/fact root, ℓ "facts", sorted)` over the distinct fact atoms. It doesn't move with line order, spacing or comments (W4); the blob does. P is the program address over the non-fact records, here the declarations. A change to a meaning moves F and the blob; a reordered file moves only the blob.

**Verifying, outside prism:**

1. The blob: `git hash-object vocabulary/artifact-states.pact`, or by hand: SHA-1 of `"blob " ‖ <decimal length> ‖ 0x00 ‖ bytes`.
2. F: read the lines in the grammar above; a line that doesn't read is a hole, never repaired, and a file with a hole is not this vocabulary. For each distinct fact, its atom address `H("splinter\0" ‖ τ ‖ enc(content))`, with `τ = "@pact/fact" ‖ 0x00 ‖ 0x00`, `content = enc(pred) ‖ u64(k) ‖ (0x00 ‖ enc(utf8(arg)))…`, `enc(b) = u64(len b) ‖ b`, `u64` big-endian, `H` BLAKE3 (default mode, 32 bytes). Sort those addresses ascending by raw bytes; F = `H("fragment\0" ‖ τ ‖ enc("facts") ‖ u64(n) ‖ addr₀ ‖ …)`.
3. Before trusting its own printing, a reader checks it against the known-answer vectors for the address law: `docs/spec/echo-vectors/address.vectors` (prism's, written from the spec text, not from echo) and `docs/spec/echo-vectors/mirror/` (mirror's §5.0 vectors), as `echo/tests/address.rs` does (certificate §4.3).

The pins live in `echo/tests/vocabulary.rs`, computed by echo: the file must read whole, say exactly the decided table, hold every declaration, and print F and P above. Its broken variants: `signed` mapped to `true` (not decided), a second arm for `stale` (functional violated), a non-ASCII byte in a label (a hole at its line and column, the fact missing, not mended).

## Standing

The vocabulary is **decided by Alex** and **unsigned in prism's ruler sense**: no signer, no ruler, no `Signed` state of its own. F says the content is the content; it doesn't say who stands behind it. That is the quorum file's log entry and this commit, nothing more.
