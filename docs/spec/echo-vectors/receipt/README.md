# Receipt vectors, for echo's slice R-receipt

**Author:** Seam, 2026-12-09. **Handoff:** identity `tasks/handoffs/prism/prism-036.md`, prism-Reed's Response (`154dcf918c1`). **Grade of the spec reading:** Mara (open, see the commas).

These are a second route. I attacked the receipt (mirror attack audit, C3 and §21–§32) but didn't build the wall. Each vector was written from S-f, and the merged binary only made the fixtures and the receipts. echo reads these files and mirror's spec. It never reads mirror's engine.

## What a `True(Match)` means

**`True(Match)` is about the inputs, never the answer.** It says the `read` lines are exactly the reads a wall makes at this cut for this selection, and that every object, `question` and `record` re-hashes. It doesn't say the answer is right. `record` hashes pact's record text, which isn't injective on answers. Two vectors show this:

- `m08` keeps the receipt and pairs it with a different answer;
- `m09-1` and `m09-2` have one `record` line and two answers.

All three are `True(Match)`, with the scope named in their `note`.

## The binary and the sources

- **Binary.** mirror `reed/ship` `dc2a2828b410396cea31cbc1339aac8b04d4df47` (the slice A merge), built by `nix develop -c env CARGO_TARGET_DIR=<worktree>/rust/target cargo build --release --bin mirror`.
  - `rust/target/release/mirror` sha256 is **`f764f305593703e9759c700467065ced6fab5c8d7258047a67f276f467d34b95`**.
  - It was called over `serve --mcp` under `env -i` with PATH, HOME, TMPDIR and MIRROR_HOME only.
- **Spec.** All three are at `reed/ship`:
  - mirror `docs/audits/2026-12-08-seam-vertical-read-gate.md`, row S-f (l. 54) and S-d (l. 52);
  - `docs/audits/2026-12-08-seam-vertical-read-attack.md`: C2, C3 (V4) and §21–§32;
  - Mara's S-f in identity `tasks/handoffs/mirror/mirror-050.md` (Response, "Mara, 2026-12-08 (second)").
- **Second route, MEASURED.**
  - Before `generate.py` keeps an honest receipt, it rebuilds every line except `record` from my reading. The `read` lines come from `git ls-tree` (comma G), and `question` is b3sum 1.8.7 of `q`. Every kept honest receipt agreed (m01–m09).
  - The `record` rule (comma R) is MEASURED black-box with `mirror pact eval`. It reproduces m01, m02, m04 and m09.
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
   - Paths are quoted with `\"` and `\\`, and they carry no raw control character.
   - The text is UTF-8, every line ends in LF, there's no CR and no trailing space.
2. **Replay.** echo builds the receipt a wall makes from the `call` over the store, and compares the two line by line. The first line that differs decides:
   - **`True(Mismatch { where, expected, found })`** when echo's line is witnessed. That means it follows from the call, from the receipt's own lines, or from objects in echo's store that re-hash to their address. Content addressing makes such an object the object, in every store.
   - **`Maybe(reason)`** when the difference traces to a gap. Either echo's store lacks the object (`absent`) or holds one that doesn't re-hash, or the receipt claims `missing` or `re-hash` on an object echo holds whole (`store-local`). Those two faults are facts about one store, and another store can't refute them. `malformed` is a fact about content, so it can be refuted (x04, x05).
   - **`True(Match)`** when no line differs.

## The commas

**G. What "get order" is.**
- comma: S-f says "`read` lines in `get` order", and S-d says "commit → tree → entry per segment → blob". Neither text fixes the order across paths.
- readings:
  - (a) per path, its trees and then its blob;
  - (b) trees level by level, then the blobs;
  - (c) the trees each path needs, walking the paths in selection order with each tree once, then the blobs in selection order.
- evidence: the binary does (c), MEASURED on `nested` and `wide`. The root tree is fetched only when a path is selected (m04). A tree, link or gitlink as the last segment is never fetched (m05, m06).
- taken: (c), pinned by m07, with x01b (reading b) and x01c (reading a) as mismatches.
- dropped: (a) and (b), because echo needs one order to call a mismatch, and the receipt records what the wall did.
- open: **yes, for Mara.** The rule should be written into S-f. Until then echo learns it from vectors, which is the weaker route.

**R. What `record` hashes.**
- comma: S-f says `record <H(record)>`, and S-c says "pact's full record goes to the receipt by address". Neither says which bytes pact reads.
- readings: none can be taken from the text.
- evidence: MEASURED black-box. `record` is BLAKE3 of what `mirror pact eval` prints for a file named `query`. The file holds the bytes of each blob read whole (no fault word), in read order, then `q`, joined by one LF each. A blob's own final LF stays, so a blank line follows it, and `q` has no LF after it. With no blob read whole, it's `q` alone (`1edb91d4…`: m04, m05, m10, m12 share it).
- taken: that rule, as data.
- dropped: nothing.
- open: **yes, for Mara.** echo can re-hash `record` from the spec only once S-f states this composition and the `query` label. echo already derives pact's record (certificate replay R6). Until then x07 is decidable only by vectors.

**M. Match's scope.** Taken from prism-Reed's condition, with the reason from Mara's grade-slice-a §3: the receipt binds the cause, and the evaluation is deterministic. No reading was dropped. Answer-level differences are `True(Match)`, and the `note` names the scope.

**F. The fault words.**
- comma: C3 says "its fault word", and C2 lists missing, re-hash, malformed and not a commit.
- readings: a closed set, or an open one.
- evidence:
  - the binary prints `missing` (m12), `re-hash` (m10) and `malformed` (m11; a tag cut is "not a commit");
  - the audit §22 table shows the words are code constants.
- taken: closed at those three. f13's `gone` is `False`.
- open: whether a fault on a tree is printed the same way, since there's no vector for it.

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
| answer-level difference, identical inputs | 3 (m08, m09-1, m09-2) | `True(Match)`, scope named |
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

**Total: 42.**
