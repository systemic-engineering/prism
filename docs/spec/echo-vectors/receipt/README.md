# Receipt vectors, for echo's slice R-receipt

**Author:** Seam, 2026-12-09. **Handoff:** identity `tasks/handoffs/prism/prism-036.md`, prism-Reed's Response (`154dcf918c1`). **Grade of the spec reading:** Mara (open, see the commas).

These are a second route. I attacked the receipt (mirror attack audit, C3 and §21–§32) but didn't build the wall. Each vector was written from S-f, and the merged binary only made the fixtures and the receipts. echo reads these files and mirror's spec. It never reads mirror's engine.

## What a `True(Match)` means

**`True(Match)` is about the inputs, never the answer.** It says the `read` lines are exactly the reads a wall makes at this cut for this selection, and that every object, `question` and `record` re-hashes. It doesn't say the answer is right. `record` hashes pact's record text, which isn't injective on answers. Two vectors show this:

- `m08` keeps the receipt and pairs it with a different answer;
- `m09-1` and `m09-2` have one `record` line and two answers. *[2026-12-09: under §6.5 R2 (mirror 7f720973) that collision is the binary's drift, not the spec. m09 now reads `True(Mismatch)` at the `record` line, recorded and never regenerated in place. `m09-spec-1` and `m09-spec-2` carry R2's records, which differ, and read `True(Match)`.]*

All three are `True(Match)`, with the scope named in their `note`.

## The binary and the sources

- **Binary.** mirror `reed/ship` `dc2a2828b410396cea31cbc1339aac8b04d4df47` (the slice A merge), built by `nix develop -c env CARGO_TARGET_DIR=<worktree>/rust/target cargo build --release --bin mirror`.
  - `rust/target/release/mirror` sha256 is **`f764f305593703e9759c700467065ced6fab5c8d7258047a67f276f467d34b95`**.
  - It was called over `serve --mcp` under `env -i` with PATH, HOME, TMPDIR and MIRROR_HOME only.
- **Spec.** All three are at `reed/ship`:
  - mirror `docs/audits/2026-12-08-seam-vertical-read-gate.md`, row S-f (l. 54) and S-d (l. 52);
  - `docs/audits/2026-12-08-seam-vertical-read-attack.md`: C2, C3 (V4) and §21–§32;
  - Mara's S-f in identity `tasks/handoffs/mirror/mirror-050.md` (Response, "Mara, 2026-12-08 (second)").
- **S-f's R and G** are Mara's addendum to mirror-050 (identity `07572dac759`).
- **Second route, MEASURED.**
  - `generate.py`'s `spec_receipt` replays S-f over each fixture's loose objects with its own reader (zlib, sha256, the tree format), not git and not mirror. `question` is b3sum 1.8.7 of `q`.
  - `record` is R: b3sum of P(B, `query`). P is the one borrowed piece, pact's record as `mirror pact eval` prints it, which R defines it to be.
  - Every binary receipt behind m01–m12 equals S-f's byte for byte, `record` included. On the g cases, S-f decides and the binary is measured against it.
  - Two runs gave byte-identical trees (`diff -r`).
- **Run:** `nix shell nixpkgs#b3sum -c python3 -I generate.py <mirror-bin> <this-dir> <work-dir>`.

## Layout

- `<id>/call`: `repo <fixture>`, `q "…"`, `cut <hex>`, and one `path "…"` per selected path, in order. The arguments of the `query` call.
- `<id>/receipt`: the receipt, byte for byte (the second content item). Each mutated vector changes one thing, named by its case.
- `<id>/answer`: the first content item. echo never reads it. It's there so the answer-level vectors can show it.
- `<id>/expect`: `case`, then `verdict`, plus:
  - `where`, `expected` and `found` for a mismatch, `expected` and `found` being the whole canonical lines quoted (`end` past the last line);
  - `reason` (`absent <addr>` or `store-local <addr>`) for a `Maybe`;
  - `why` for `False`, informational only;
  - `note` where a vector needs one.
- `fixtures/<name>.git`: the store, a bare sha256 repository of loose objects.
  - `one-forged` is `one` with the blob of `a.pact-text` (`8c2bb1aa…`) replaced by a blob that doesn't re-hash to it.
  - `one-absent` is `one` with that object removed.
  - `tag` is `one` plus an annotated tag `t`.
- `INDEX`: id, case, verdict.
- `DIFFS`: the g cases where the binary's receipt differs from S-f's. It reads `none` at dc2a2828. A difference would add `<id>-binary`, whose expected verdict is the Mismatch against S-f's receipt.

## How echo is to decide (my reading; Mara grades)

1. **Read the receipt.** It's canonical or it's `False`. Every key is padded to 12 columns. The kinds come in this order:
   - one `cut`;
   - one `question`;
   - `read` lines;
   - `selection` lines;
   - one `scope`;
   - one `record`.

   Further rules:
   - Addresses are 64 lowercase hex.
   - A `read` line is `<addr> commit|tree|blob "<path>"`, optionally followed by ` unreadable: missing|re-hash|malformed`.
   - A count is decimal, with no leading zero.
   - The `selection` paths are bytewise strictly increasing (G0).
   - A `blob` line repeats an address only under another path (G5). A `tree` line never repeats an address (G2).
   - Paths are quoted with `\"` and `\\`, and they carry no raw control character.
   - The text is UTF-8, every line ends in LF, there's no CR and no trailing space.
2. **Replay.** echo builds the receipt a wall makes from the `call` over the store, and compares the two line by line. The first line that differs decides:
   - **`True(Mismatch { where, expected, found })`** when echo's line is witnessed. That means it follows from the call, from the receipt's own lines, or from objects in echo's store that re-hash to their address. Content addressing makes such an object the object, in every store.
   - **`Maybe(reason)`** when the difference traces to a gap. Either echo's store lacks the object (`absent`) or holds one that doesn't re-hash, or the receipt claims `missing` or `re-hash` on an object echo holds whole (`store-local`). Those two faults are facts about one store, and another store can't refute them. `malformed` is a fact about content, so it can be refuted (x04, x05).
   - **`True(Match)`** when no line differs.

## The commas

**G. What "get order" is.** Decided: Mara's G0–G5 (`07572dac759`), reading (c).
- **S-f's rule:** the commit first. Then the trees, first-need, walking the paths in strictly increasing selection order and de-duplicating by address. Then one blob line per blob path.
- **Pinned by these vectors:** m07 (the rule), x01b (breadth-first, a mismatch), x01c (per-path chains, a mismatch), g08 and g08x (`a-b/x`, `a/y`: root, `a-b`, `a`; a prefix sort is a mismatch).
- **The expects stand as written.** S-f now decides them, where before only the vectors did.

**R. What `record` hashes.** Decided: Mara's R (`07572dac759`).
- **S-f's rule:** record = BLAKE3(P(B, `query`)). B holds the whole unfaulted blobs in read order, then `q`, LF-joined, all verbatim. With no such blob, B is `q` alone (`1edb91d4…`: m04, m05, m10, m12).
- **x07** can now be decided from S-f.
- **Finding (MEASURED, g06): her consequence "the record does [change]" doesn't hold.**
  - With one blob address under two paths, B holds the blob twice.
  - P(B twice) has the same `record` as P(B once): `b9f97750…`, the same as g01's single path.
  - The law: pact's record is a function of the fact set, so B's multiplicity is quotiented out again. The `read` lines carry the second path; `record` doesn't.
  - g06x (one line per address) is still a mismatch, at the missing line.
  - The rule stands as written; only that sentence needs striking.

**F. The fault words.** Decided: closed at `missing`, `re-hash` and `malformed`, the same words for a tree (Mara's fifth choice).
- **Pinned by:** g03 (re-hash), g04 (missing) and g05 (an entry that says tree over a blob object: malformed).
- **Nothing under a faulted tree is read.**

**M. Match's scope.** Taken from prism-Reed's condition, with the reason from Mara's grade-slice-a §3: the receipt binds the cause, and the evaluation is deterministic. No reading was dropped. Answer-level differences are `True(Match)`, and the `note` names the scope.

**U. "An unrecorded read" (prism-036's `Maybe`).**
- readings:
  - (a) a read the wall made that the receipt omits;
  - (b) a read the receipt names whose object echo's store doesn't hold.
- evidence: (a) is x03, the missing read, which is a witnessed mismatch. prism-036 gives `Maybe` "where a check can't reach".
- taken: (b), y01. The store-local pair is y02 and y03.
- dropped: (a) as `Maybe`.

**S. `scope`.**
- comma: S-f says "a count, never a criterion".
- readings: the count of selected paths, or of blobs read.
- evidence: MEASURED. It's `1` with no blob read (m03) and `0` for no paths (m04).
- taken: selected paths.

**P. The phase marker.**
- comma: prism-Reed calls these vectors the red. The hook's 🔴 means failing tests, and these are data that no test reads yet.
- taken: 🔧. It's data, and it doesn't commit echo's next commit to 🟢.
- open: none.

## A2

A2 (mirror gate §9, in flight) has pact hand mirror typed atoms. That changes how the answer is derived. It doesn't change the receipt's lines or pact's record text, which must stay byte-identical. So these vectors stand. If A2 ever changed pact's record bytes, every `record` line here would move.

## Count per case

| case | vectors | verdict |
|---|---|---|
| match (honest replay) | 7 (m01–m07) | `True(Match)` |
| answer-level difference, identical inputs | 3 (m08, m09-1, m09-2) | `True(Match)`, scope named. *[2026-12-09: m09-1 and m09-2 now read `True(Mismatch)` under §6.5 R2, see below; m08 stays `True(Match)`]* |
| fault word (C3) | 5: m10, m11, m12 match; x04 dropped, x05 added | 3 `True(Match)`, 2 `True(Mismatch)` |
| read order | 3 (x01, x01b, x01c) | `True(Mismatch)` |
| extra read | 1 (x02) | `True(Mismatch)` |
| missing read | 1 (x03) | `True(Mismatch)` |
| bad question hash | 1 (x06) | `True(Mismatch)` |
| bad record hash | 1 (x07) | `True(Mismatch)` |
| selection, scope | 2 (x08, x09) | `True(Mismatch)` |
| unrecorded read | 1 (y01) | `Maybe(absent …)` |
| store-local fault | 2 (y02, y03) | `Maybe(store-local …)` |
| non-canonical line (W4) | 15 (f01–f15) | `False` |

Mara's chosen, not measured (`07572dac759`). The binary was measured against S-f, and its receipt equals S-f's in every case (DIFFS `none`):

| choice | vectors | verdict |
|---|---|---|
| 1. a repeated path (G0) | g01. The receipt is hand-built: a wall refuses the call and writes none, and the binary's refusal is MEASURED. | `False` |
| 2. an intermediate blob, link, gitlink; a faulted tree (G3) | g02; g03 | `True(Match)` |
| 3. two paths, one blob address (G5, R) | g06, g06x | `True(Match)`, `True(Mismatch)` |
| 4. one tree under two directories (G2) | g07, g07x | `True(Match)`, `True(Mismatch)` |
| 5. the tree-fault format | g03, g04, g05 | `True(Match)` |
| the order isn't a prefix sort (G2) | g08, g08x | `True(Match)`, `True(Mismatch)` |

**Mara's (c)** (mirror-050 second addendum, identity `e9b7b7e4f20`): a tree entry whose mode is none of S-d's five makes its path `maybe (mode)`. Nothing is fetched and no read line is written, and the tree isn't `malformed`.

| case | vectors | verdict |
|---|---|---|
| an unknown entry mode: `40755 d` on the way, `100664 odd.pact-text` last | g09: S-f's receipt is commit, root and `a.pact-text` only | `True(Match)` |
| the binary, which differs (DIFFS: `g09`) | g09-binary | `True(Mismatch)` at line 5 |

**Finding (MEASURED, dc2a2828): the wall reads through modes S-d doesn't admit.**
- It takes `40755` as a tree and fetches `d`.
- It takes `100664` as a blob and fetches it.
- Its answer prints `true hop(x)` from `d/x.pact-text`, where S-f gives that path `maybe (mode)`.
- The law: S-d's mode set is closed, and the wall has to check the mode against it, not just its high bits. That's a red against mirror's wall.

**§6.5 R2 (mirror `reed/ship` 7f720973): arguments in the spelling pact reads back.**

| case | vectors | verdict |
|---|---|---|
| the binary's bare sym, two facts, one record | m09-record-collides-1, -2: the receipts from dc2a2828, unchanged | `True(Mismatch)` at the `record` line |
| R2's record | m09-spec-1, -2 | `True(Match)` |

- **The law:** a recorded receipt is never regenerated in place. A refuted one stays as the broken variant.
- **Where R2's record comes from.** `generate.py` respells the binary's one atom line by hand, from the fixture's typed facts (`respell`), and hashes pact's record with that line.
- **When the `render_const` red lands,** the fixed binary's receipt is added beside these.

**g09-fixed (MEASURED, Taut, 2026-12-09): the fixed wall writes S-f's receipt.** mirror `reed/ship` `b1b68856` carries the wall-mode fix (`taut/wall-mode` `713083ef`: S-d's mode set is closed, checked by membership before any fetch).
- **Binary.** Built by `nix develop --command env CARGO_TARGET_DIR=<worktree>/rust/target cargo build --release --manifest-path rust/Cargo.toml --config 'profile.release.overflow-checks=true' --config 'profile.release.debug-assertions=true'` (`just loop-measure`'s build line). `rust/target/release/mirror` sha256 is **`657642130b2f7605a9434e01b8ae883cde7550cc7c5eba384958e6c5d806168c`**.
- **Run.** One `query` call over `serve --mcp`, g09's `call`, against a scratch copy of `fixtures/mode-odd.git`, under `env -i` with PATH (`/usr/bin:/bin`), HOME, TMPDIR and MIRROR_HOME only. It was recorded by its own call, not by `generate.py`: regenerating from this binary would drop `g09-binary`, which stays recorded as the broken variant.
- **Result.** The receipt equals g09's S-f receipt byte for byte (`diff`). The answer is `maybe` (mode) for `d/x.pact-text` and `odd.pact-text`, plus `maybe q selection partly unread`, and no `true` line (a maybe is sticky). `expect`: `True(Match)`. echo confirms it independently. echo's `every_vector_answers_its_expect` pins it with the rest (58 vectors).

| case | vectors | verdict |
|---|---|---|
| the fixed binary (`b1b68856`) | g09-fixed | `True(Match)` |

**Total: 58** (42 + 11 + 3 + 2): m09-spec-1, -2 (Seam, `7ff4964`) and g09-fixed (Taut, `e80d332`), merged together on `reed/echo-q60`.
