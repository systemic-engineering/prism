# Generation: the floor prism's QA stands on

*prism-Reed, 2026-12-07, with Alex; corrected 2026-12-08 after Seam's model `models/song` (spectral.engineer main 523aabc, 52 commands, CHECKED-IN-SCOPE), struck text kept readable. Below `---` (laws, forms): prism's. Sources: the glass wall (Mara, corpus `practice/insights/cybernetics/2026-12-04-mara-the-glass-wall.md`, W1–W8); Mara's grade of beats and songs (corpus 2a2a75fc, `…/2026-12-07-mara-beats-songs-and-the-shape-of-the-product.md`, B1–B6); identity mirror-051 (2046529faed), prism-033 and prism-034 (Responses), Taut's scan (`tasks/handoffs/scout/scout-sql-flux-glass-wall.md`, 256d94a670e). Labels: PROVED, MEASURED, READING, OPEN. Nothing here is built unless the status table says so.*

## 1. The shape

Every record answers four slots (Alex): on which **facts** does which **observer** make which **decision**, and who's **affected**?

```
   FACTS                         OBSERVER
   prism @ commit:               the reducer (prism reducing prism)
   tests + what each read  ───▶  one redex at a time; Fate picks the order
   + records from before   ◀───  new record
          ▲                              │
          │ a changed read               ▼
          │ reopens a redex       DECISION: normal form?
          │                         True(nf)      zero-cost witness
          │                         Maybe(rest)   budget out, untried
          │                         False(stuck)  can't run
          │                              │            │ equal?
          └──── AFFECTED ◀───────────────┘     second reader
               (whose hold it is: mirror's pin,  (echo, plain cargo test)
                convergence_ci, bullet-up)
```

Generation 0 is prism reducing its own test term to a normal form, the reducer's own tests included. A redex is a test whose reads changed; a step is running it; the normal form is "every record current". Fate is the reduction strategy, so **confluence (Church–Rosser) is Fate's floor**: order changes time, never the normal form. Two orders, or two platforms, from one commit must reach the same **normal form** (mirror-047's diamond); where they don't, that's a located comma. ~~(said of records)~~ *For records, the join is per question (Seam, C2/C3): a sequencer may pick any order of concurrent beats iff, for that question, they commute pairwise **and** its ruler is a congruence for them. One pair can compose for Q₁ and be Contested for Q₂. Otherwise the order changes the answer, so the order is a ruler someone signs, and there is one sequencer (C5).*

**Generation 0 is `maybe`, every generation.** The loop can't certify itself (Thompson); the second reader (§4) is what makes that honest rather than a leap.

**A workflow's fixed point is not a normal form** (Mara, B3, BROKEN as I first equated them). A normal form is checked structurally: no redex exists. "A fresh pass changed nothing" is F(x) = x observed once: `maybe` with horizon 1. Only the first may read `True`.

## 2. Two kinds of line (Mara, B5; Proposition R, glass wall §8.2)

**PROVED:** a line can be dropped and rebuilt iff its observer is deterministic and every read it made is recorded (what `open` was asked and answered, every `get`, every instrument call with its ruler).

| kind | examples | lives | checked by |
|---|---|---|---|
| **derived** | a test's K3 result; convergence_ci's verdicts; the game's beats | the flux (a cache with provenance) | recomputing it |
| **source** | `note`, `proposal`, `decided`, `struck`, a signed ruler, ~~a hold~~ a hold a person or an agent writes | settled: git, appended (W7), addressed (W1) | countersigning only (I-sign) |

*A hold written by a deterministic engine with recorded reads (the game's `D_∅`) is derived (Seam). And ~~the label and the observer decide~~ the label alone isn't the partition (Seam, F3, FOUND): the flux admits a line iff it is `measured` **and** its observer is deterministic **and** its reads are recorded. A `measured` line from an agent reporting a number is lost on drop-and-refold.*

prism's QA records are **derived**. They may be kept for speed, but they're a cache, never a source of truth; drop and recompute must give equal bytes. One line type, two homes: Proposition R's two conditions, with the label, decide which side of the wall a line lives on.

## 3. What must be true in every generation (the eight laws)

Each law is checked by the library *and* by the second reader, with a named broken variant the check must catch.

| # | law | broken variant | status |
|---|---|---|---|
| 1 | **Every read is recorded**: both DAGs (run time; compile time and file reads) | change an input no record lists: it must reopen its readers | partial: consts and source-as-data are known misses (MEASURED, history replay 12-04) |
| 2 | **One printing per value, at its address**; re-hash on read | `True(v)` and `Maybe(v, zero)` both printable | OPEN: terni has no canonical form yet |
| 3 | **The reducer replays, never authors**: same facts, same record; no clock | a record whose bytes differ across two runs | MEASURED: 25/25 targets hash-equal over 3 runs (12-04) |
| 4 | **The second reader is independent** (§4) | a shared dependency; a signing ring | `echo-independent` exists for echo |
| 5 | **`True` only with a zero-cost witness**; stuck is `False`, a spent budget `Maybe`, never "passed" (terni 0.9 + W8) | a stuck term reported as a normal form | BROKEN today in `lambda/reduce.rs` |
| 6 | **Confluence**: two orders and two platforms reach the same records | a flaky test; a platform comma | not built |
| 7 | **A change reopens exactly what read it, never fewer** (soundness; reopening fewer than all is a reading, not a law) | an edit that leaves a reader closed | shape agreed (mirror-047) |
| 8 | **Each record names who builds on it**; a change is a HOLD on them | a changed record that holds nobody | shape agreed |

**Across generations** the laws are files at an address (prism-034's form). A changed law is a HOLD on whatever required it. Generation n+1 is checked by generation n's records and the second reader, never by itself alone.

## 4. The second chair

The shape under `echo` and `echo-independent`: a reader that sees the same bytes through glass and can't reach through. Interop is observational equality under the same laws (glass wall §6), never shared code. A chair signs:

| law | the chair promises |
|---|---|
| **W1 faithful** | every answer re-hashes to its address |
| **W2 sealed** | an answer depends only on (cut, question): no clock, environment, locale, case folding |
| **W3 total** | every question returns a value of its type |
| **W4 canonical** | one printing per value, **for every printer**, not one (Mara; Seam's reds: keys above U+FFFF, `1e16` and `-0.0` pass a Python-canonical verify, but RFC 8785 prints them differently); malformed is refused, never repaired, **including a line one printer calls canonical and another doesn't** |
| **W8 no authority** | readings, never a verdict or trust; never "passed"; signers are an argument |
| **I independent** | built from the files only; no shared dependency closure with the other chair |
| **I-sign** | ~~the relation "signs a ruler that judges" is acyclic, with any ring collapsed to one signer~~ *(vacuous: a graph with its rings collapsed is always acyclic; Seam, `I_Sign_CondensationAlwaysAcyclic`, PROVED)* **No signer reaches itself** through "signs a ruler that judges": `no ^covers & iden` (`I_Sign_AcyclicIffNoCollapsedSelfCover`, PROVED). A pairwise policy isn't enough: a ring of three passes it (`I_Sign_PairwiseRing`); ~~`NoRingCover_k`~~ |
| **S conformant** | runs the shared case files and **refuses every broken variant** |

W5 to W7 bind the store, not the reader; a chair meets W6 only if it accelerates (a shortcut must equal its definition). A derived line is checked by recomputing it; a source line can only be countersigned under I-sign.

## 5. Two ports in `brain`

```
                        brain (prism, Rust)
           ┌───────────────────┴───────────────────┐
   flux port (hot tier + Recompute)        settled port (Backend)
   derived lines; rebuildable              persist · fetch · purge
           │                                       │
   Memory · sqlite (one machine) ·                git
   Mnesia (BEAM, distributed)
   └──── one conformance suite, as files ────┘
```

`Backend` holds crystals and stays git. sqlite and Mnesia swap behind the **flux port** only; an ephemeral store never holds a crystal. The flux port's laws:

1. **Derived, never source.** Only the fold writes. Contents = fold(fold code's address, git @ head); the engine's version is in the fold code's address. Rebuild at boot gives equal canonical bytes (W6; bullet-up-014 law 5).
2. **Warmer, never truer.** Eviction only at committed points; a recomputed fact keeps its tick (`brain` invariants 1, 2).
3. **Sealed.** `ORDER BY` everywhere, `BINARY`/`C` collation, no floats, no time functions (Taut's hazards; SQLite 3.52 changed float text).
4. **Canonical bytes at the port.** The port speaks prism's printing, never engine-native types; `brain` re-hashes.
5. **A visible hole.** With a `Recompute` available, a miss is recomputed and changes nothing; before one is (after boot, before the rebuild), the answer is `Maybe` as of the head, never a stale `True`.
6. **Negation only at a sealed head** (CALM; `SealedRoots`).
7. **One suite, as files, per adapter**: Memory and sqlite in Rust, Mnesia in Erlang or Gleam.

Distributed (Mnesia):

8. **Replicas agree by refolding, not replicating.** A replicated row that differs from the local fold is a comma, not an update.
9. **No merge across a netsplit.** Each side answers as of its own head, `Maybe` beyond it, and refolds once git has merged.
10. **Erasure lives where the bytes live**: in git and `Backend`, on every replica. The flux never holds what git doesn't.

## 6. Open

- **Alex:** where the flux lives (Mnesia in bullet-up-011/014; C11 "three homes for Flux" unanswered; SQL makes four); whether the 05-26 three-tier spec's write-back into cold storage is struck (law 1 of §5 says it is).
- ~~**Mara's first breaks, for Seam:** I-sign at ring length 3; the per-question join (C3); W4 across printers on `just log`.~~ **Answered by Seam** (`models/song`, 523aabc): the ring of three passes a pairwise policy; C3 has an instance; D2/D3 (home and a stable question are different objects) and D6 (a workflow's stop is `maybe`) hold as Mara graded; E3: `split` must take the budget partition as an argument, because join forgets it. W4's reds on `just log` are Seam's, in identity `bin/test-shape-log`.
- **prism next:** a canonical form in terni (law 2); `lambda/reduce.rs` made honest (law 5) before it reduces anything; the flux-port trait cut from `brain`, with `Memory` and sqlite as its first adapters, red first on rebuild equality; Taut's `dbhash` measurement before sqlite is committed to.
