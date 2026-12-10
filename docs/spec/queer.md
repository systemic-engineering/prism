# queer: echo inside the BEAM, a crash held as a value

*prism, 2026-12-10. Alex: "I want to go for the NIF immediately. And I'd like to explore if we could instead NIF with prism wrapping echo. And then a crash becomes an algedonic pain signal." Named by Alex: "Yes. Queer." Crate: `queer/`. Checks: `checks.queer-independent`, `checks.queer-smoke`, `checks.coverage-queer`.*

The BEAM's norm is "let it crash": a crash disappears into a restart count. queer makes that norm strange. A crash under one of its entries comes back as a value, `{pain, Call, Detail}`, held by the caller, never silently retried. queer is the one crate that holds the `unsafe` the floor forbids, and it never links prismqueer, the lab (LAPACK).

## 1. What it is

An Erlang NIF library (rustler) in which prism wraps echo. Bytes go in; a verdict term comes out, in terni's arms (`true`, `maybe`, `false`). Pain is not a fourth arm: it is the absence of a verdict, said as a value.

## 2. The crate and its graph

- `queer/` is a workspace member, `crate-type = ["cdylib", "rlib"]`: the cdylib is the NIF, the rlib is the boundary for `queer/tests/main.rs`. std, host-only (Unix: a store path is bytes, `OsStrExt`).
- Dependencies: **echo** and **rustler `=0.39.0`** (the newest on crates.io on 2026-12-10; default NIF version 2.15, OTP 22 and later). Not chorus: no entry needs it. Never prismqueer, never a mirror crate. `checks.queer-independent` runs echo-independent's guard (`nix/independent.sh`, every dependency kind at every depth) over queer's closure: no prismqueer, no `mirror`/`mirror-*`/`mirror_*`, nothing named LAPACK, BLAS or Fortran, no package whose `links` names one. It accepts `nix/fixtures/queer-clean.json` and refuses `queer-direct`, `-transitive`, `-links` and `-mirror`.
- echo is unchanged in kind: `no_std`, `#![forbid(unsafe_code)]`, no floats; `checks.echo-portable` and `checks.echo-independent` are untouched. queer is `#![deny(unsafe_code)]` except the glue module (`queer/src/nif.rs`), where rustler's macros expand to the NIF ABI's `unsafe extern "C"` functions.
- `panic = "unwind"` is the workspace's default and the only one queer builds under: `#[cfg(panic = "abort")] compile_error!` (a per-package `panic` profile key doesn't exist in cargo).
- **The `beam` feature.** rustler (optional) and the glue (`queer/src/nif.rs`) compile only under `beam`, off by default; nothing in the workspace turns it on, so `cargo test --workspace --features lapack,fate` (CI's command) builds the boundary alone. Only the BEAM defines the NIF API: on Linux rustler names `enif_*` directly, and nix's bind-now hardening fails any executable holding such a reference at load (CI run 48603298053: `undefined symbol: enif_make_list_from_array`). `the_test_binary_links_no_nif_api` reads its own executable and finds no `enif_`. checks.queer-smoke builds the cdylib with `beam`.

## 3. The entries

| Entry | Arguments (binaries) | Schedule |
|---|---|---|
| `replay_certificate(Cert, Record, Source)` | the three inputs of `prism echo`, no score | DirtyCpu |
| `check_receipt(Receipt, Call, StorePath)` | the receipt; the `query` call's text; a bare sha256 repository's directory | DirtyCpu |

Each has a second arity with a trailing `Open` token (§7). The budget is echo's pinned `replay::BUDGET`, never a caller's.

**The call.** `check_receipt` needs the call (`q`, the cut, the selected paths): the receipt holds only `question = H(q)`, and R needs `q` itself. echo gained `receipt::Call::read(&[u8]) -> Result<Call, Hole>` (no_std, in S-f's grammar): `q`, then `cut`, then one `path` per selected path, keys padded to 12, paths quoted and escaped, lowercase hex, every line LF-ended. That is a receipt vector's `call` file without its `repo` line. A selection the wall refuses (G0) still reads; the wall refuses it.

**The store.** `queer::store::Fs { root }` implements echo's `receipt::Store`: `<root>/objects/<2 hex>/<62 hex>`, read whole; a file it can't read is `None`, which echo calls absent (a gap).

## 4. The terms

The mapping is total over echo's types (`the_receipt_mapping_is_total`, `the_certificate_mapping_is_total`). Atoms are static: none is made from input. Addresses are 32-byte raw binaries.

### Receipts (`echo::receipt::Verdict`), in the vectors' `expect` words

| echo | term |
|---|---|
| `True(Match)` | `{true, match}` |
| `True(Mismatch { at, expected, found })` | `{true, {mismatch, {line, At}, Expected, Found}}` (the canonical lines, binaries) |
| `Maybe(Absent(oid))` | `{maybe, {absent, Oid}}` |
| `Maybe(StoreLocal(oid))` | `{maybe, {'store-local', Oid}}` |
| `Maybe(Unreplayed)` | `{maybe, {unreplayed, record}}` |
| `False(Hole { at, what })` | `{false, {receipt, {Line, Column}, What}}` |
| the call doesn't read | `{false, {call, {Line, Column}, What}}` |

`What` is the `Unfit` in lower case (`empty`, `utf8`, `control`, `unended`, `key`, `padding`, `order`, `short`, `hex`, `uppercase`, `kind`, `fault`, `count`, `escape`, `selection`), or `{expected, Text}`.

### Certificates (`echo::replay::Verdict`), in the verdict line's words

| echo prints | term |
|---|---|
| `rings` | `{true, rings}` |
| `dissonant <n>` + interval lines | `{true, {dissonant, [IntervalLine]}}` |
| `uncertain budget <n> ground rule instances` | `{maybe, {uncertain, budget, N}}` |
| `unknown unreplayed <stratum>` | `{maybe, {unknown, unreplayed, Stratum}}` |
| `unknown shadow under W` | `{maybe, {unknown, shadow}}` |
| `unknown budget <run> <unit>` | `{maybe, {unknown, budget, Run, Unit}}` |
| `unknown unreadable <input>:<L>:<C>` | `{false, {unknown, unreadable, Input, {L, C}}}` |
| `unknown io <input> …` | `{false, {unknown, io, [Input]}}` (unreachable from the NIF: every input is given) |

A dissonance is a refutation, so it is `true`, as a receipt's `Mismatch` is. The `heard` and `implements` lines are not in the term: `heard` is the caller's own inputs hashed, `implements` echo's constants. In Erlang source, `maybe` is a keyword (OTP 27): write `'maybe'`.

**Running out of echo's budget is a verdict** (`{maybe, {uncertain, budget, N}}`), never pain (`a_spent_budget_is_maybe_never_pain`: vector 01 at 37 of its 38).

## 5. Pain

Every entry's body runs in `queer::pain::guard`: `std::panic::catch_unwind`, inside rustler's own, so rustler's `nif_panicked` never fires for a panic under the body. The answer is `{pain, Call, Detail}`:

- `Call` = `fragment(τ = @prism/queer, label = the entry's name, children = BLAKE3 of each input's raw bytes)`: echo's address law over echo's `heard`. Which call hurt, without its bytes.
- `Detail` = `{{File, Line, Column}, Heard}`: the panic's `std::panic::Location` and each input's address; `{unlocated, Heard}` if the hook saw nothing (another library replaced it). **Never input bytes, never the panic's message**: a message can carry input (the probe's does).

The hook is process-wide, set once (`Once`), and chains to the hook that was there. It captures only for a thread inside a boundary (a slot keyed by `ThreadId`, in one `Mutex`; not `thread_local!`, whose expansion puts std's own source into the crate's coverage), and prints nothing there; everywhere else the previous hook runs as before. The payload is dropped unread. The dirty schedulers are threads, so concurrent entries don't share a capture (`pain_on_one_thread_leaves_the_others_alone`).

What stays outside the boundary: argument decoding (a non-binary argument is rustler's `badarg`, a type refusal, not a crash) and encoding the answer (static atoms, integers, binaries; a panic there would be rustler's `nif_panicked`). An abort (stack overflow, OOM, `panic = "abort"`) is no panic: the VM dies, which §7 sees.

## 6. The glue

`queer/src/nif.rs` encodes a `queer::Term` (atom, integer, binary, tuple, list) and nothing else. It compiles only under `beam` and runs only inside the BEAM: `checks.coverage-queer` doesn't build it (a skip over it would be stale, no lines under it), and `checks.queer-smoke` is its route.

## 7. Open and settled

`check_receipt/4` and `replay_certificate/4` take a caller's `Open` token (any term) and answer `{settled, Open, Answer}`, the token unchanged, pain included. The Erlang side records "open" (with the token) before the call and "settled" after it. The marks' storage is mirror's (Taut maps it); queer builds only its side.

An open mark with no settlement means the VM died under the call (an abort, a NIF fault no unwinding reaches): that call's answer is `Maybe`, with the pain observed from outside, by whoever restarts and finds the mark. Nothing is retried on its own.

## 8. Tests and checks

- `queer/tests/main.rs` (one binary): the 58 receipt vectors through the entry, each equal to echo's own verdict mapped (16 False, 3 Maybe, 22 Match, 17 Mismatch); a Match and a Mismatch pinned; the holes; an empty store; both mappings total; a certificate on its bytes (v01, ct-a8); the spent budget. Under the test-only feature `pain-probe` (the store panics when its root is the word `pain-probe`, from inside echo's receipt replay, with the asked address in its message): exactly one pain term, located in `queer/src/store.rs`, every binary in it an address or the file name, no input and no address hex; the next call on the same thread settles; eight threads, alternating.
- `checks.coverage-queer`: queer's own run with `--features queer/pain-probe`; 100% or named skips.
- `checks.queer-smoke`: the release library under `pain-probe`, loaded by `erl` from nixpkgs (`queer/erl/queer.erl`, `queer/erl/smoke.erl`): (a) m01 `{true, match}`, x07 `{true, {mismatch, {line, 8}, …}}`, an `Open` ref settled, v01 `{'maybe', {unknown, unreplayed, budget}}`; (b) a worker process gets one `{pain, …}`, is alive after it (checked from outside), and its next call is `{true, match}`; then it exits `normal`. The log is `$out/smoke.log`.

## 9. Open

1. **The call's form.** `check_receipt` takes the call as S-f-grammar text (`Call::read`). Alex or Mara may prefer the call derived from the receipt plus `q` alone, or a structured term; the text keeps one canonical form, as the receipt does.
2. **`heard` in the certificate term.** Left out (§4). If the BEAM side wants the term to carry echo's whole printing, it can be added as a third element.
3. **Clippy over the glue** (decided: gate it). The gate's clippy runs the workspace's features, which never include `beam`, so checks.queer-smoke runs `cargo clippy -p queer --features beam` and `--features beam,pain-probe` (`--deny warnings`, the library) before it builds.
4. **The marks' storage** (§7) is mirror's to build.
