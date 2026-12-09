# Seam: Q62, is `shadow` compared by the `record` kind?

**Author:** Seam · **Date:** 2026-12-09 · **Asked by:** prism-Reed, via mirror-Reed
**Under review:** echo R6 on main `2578e27`, the reading adjusted inside the green (echo.md Q62): ct-a3 prints 9 `record` lines, with `shadow owner` compared.
**Ruler:** mirror `reed/ship` `b1b68856`, `docs/specs/mirror-note.md`:
- §6.5 R2 (l.470) and R3 (l.480);
- §6.7 H4 (l.584–614) and H7 (l.656).

Nothing was built or run.

## Ruling

**The text supports echo's reading: `shadow` lines are compared by `record`, as §6.5 R2 canonical text.** R3 and H4 don't contradict each other. R3 is silent on `shadow`, and H4 decides it.

R3 is out of date, though, and it should be brought up to H4. That's a byte-only edit for Mara.

## Comma trace

- **comma:** R3 lists the lines `record` compares and the ones it doesn't. H4 says "the tune compares `hole` lines as a multiset of canonical texts, and every other line as §6.5 R2's canonical text (`true >= 3`, `shadow *`)".
- **readings:**
  - (a) R3's list is closed, so `shadow` isn't compared;
  - (b) H4 adds `shadow` to what R3 compares;
  - (c) the two conflict, so it goes to Mara.
- **evidence:**
  1. **R3 names `shadow` in neither of its lists.** The compared list is `shaped_by`, counts, atom lines, `finding` and `basis`. The not-compared list is `verdict`, `dark`, `file`, `rounds`, blank and `#`. A key in neither list is a silence, not an exclusion.
  2. **R3 predates H4's record format.**
     - It excludes a record `dark` line, which H4 makes **unreadable** ("A record `dark` line is unreadable from this pin on (it is a `hole` line now)").
     - It doesn't know `hole`, `shadow` or `true >= <k>`, all three of which arrive with H4.
     - So R3 was written against the earlier template. It can't be read as excluding lines that didn't exist yet.
  3. **H4 names the case directly.** Its example of "every other line" is `shadow *`, and it sends that line to R2's canonical text, which is the `record` kind's bytes (R2's heading).
  4. **H4's "every other line" doesn't override R3's exclusions.** `verdict` has its own kind, and `file` isn't compared. H4 adds the new lines; it doesn't widen the comparison to keys R3 already ruled out. That's the reading under which the two texts agree.
  5. **The tune does the same** (READING, `tests/checker/checker.py` at `b1b68856` l.925–928). A record `shadow` line is appended to the compared lines as `shadow <v>`, and the tune's own `shadow_lines()` derives the other side. So echo and the tune agree on ct-a3's count.
- **taken:** (b).
- **dropped:**
  - (a): it reads R3's silence as an exclusion, and the tune contradicts it;
  - (c): there's no sentence-level contradiction, only an out-of-date list.
- **open:** for Mara, one byte-only edit so that a reader of R3 alone doesn't get (a):
  - add `shadow` (and `true >= <k>`) to R3's compared list;
  - strike R3's `dark` exclusion readably, noting that a record `dark` line is unreadable since H4;
  - add that `hole` lines are the `hole` kind's (H7), not `record`'s.

I wrote nothing on this branch except this file.
