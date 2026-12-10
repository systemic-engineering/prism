//! R-receipt (prism-036): echo replays a mirror `query` receipt
//! (docs/spec/echo.md §12).
//!
//! The spec, read at mirror `reed/ship` and never from mirror's engine:
//! - the gate audit `docs/audits/2026-12-08-seam-vertical-read-gate.md`,
//!   S-f (the receipt, l. 54), S-b (the call), S-d (the wall: commit → tree
//!   → entry per segment → blob, links and gitlinks never followed);
//! - the attack audit `docs/audits/2026-12-08-seam-vertical-read-attack.md`,
//!   C2 and C3 (a read that wasn't an answer carries its fault word:
//!   `missing`, `re-hash`, `malformed`) and §21–§32 (W4, one printing; a
//!   `maybe` is sticky; `record` binds the evaluation, not the answer);
//! - Mara's S-f addendum (identity `07572dac759`, mirror-050's Response):
//!   G, the read order, and R, what `record` hashes.
//!
//! **`True(Match)` is about the inputs, never the answer.** It says the
//! `read` lines are exactly the reads a wall makes at this cut for this
//! selection, and every object, `question` and `record` re-hashes. It never
//! says the answer is right: pact's record isn't injective on answers.
//!
//! The answer is in terni 0.9's arms, as echo's own types: `True(Match)`,
//! `True(Mismatch { at, expected, found })` (a refutation is a value),
//! `Maybe(reason)` where a check can't reach, and `False` only when the
//! receipt doesn't read (W4). Never "passed".

use core::fmt;

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::address::{self, Address};
use crate::facts::Position;
use crate::sha256::sha256;
use crate::zlib;

/// A git object's name in a sha256 repository (S-g), raw.
pub type Oid = [u8; 32];

/// The kind a `read` line names: the kind the wall asked for (C3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Commit,
    Tree,
    Blob,
}

const KINDS: [(&str, Kind); 3] = [
    ("commit", Kind::Commit),
    ("tree", Kind::Tree),
    ("blob", Kind::Blob),
];

/// C2, C3: why a fetch wasn't an answer. A closed set (the audit's §22: the
/// words are code constants); "not a commit" prints as `malformed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Missing,
    ReHash,
    Malformed,
}

const FAULTS: [(&str, Fault); 3] = [
    ("missing", Fault::Missing),
    ("re-hash", Fault::ReHash),
    ("malformed", Fault::Malformed),
];

fn word<T: PartialEq>(table: &[(&'static str, T)], v: T) -> &'static str {
    table.iter().find(|(_, x)| *x == v).map_or("", |(w, _)| w)
}

/// One `read` line: the address, the kind asked, the path for a blob, and
/// the fault word if the fetch wasn't an answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub oid: Oid,
    pub kind: Kind,
    pub path: Option<String>,
    pub fault: Option<Fault>,
}

/// One receipt line (S-f), in its kind's order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Cut(Oid),
    Question(Address),
    Read(Read),
    Selection(String),
    Scope(u64),
    Record(Address),
}

/// The keys, in S-f's order; `read` and `selection` repeat.
const KEYS: [(&str, usize); 6] = [
    ("cut", 0),
    ("question", 1),
    ("read", 2),
    ("selection", 3),
    ("scope", 4),
    ("record", 5),
];

/// Every key is padded to this many columns; the value starts after it.
const PAD: usize = 12;

impl Line {
    fn key(&self) -> &'static str {
        match self {
            Line::Cut(_) => "cut",
            Line::Question(_) => "question",
            Line::Read(_) => "read",
            Line::Selection(_) => "selection",
            Line::Scope(_) => "scope",
            Line::Record(_) => "record",
        }
    }
}

fn hex(f: &mut fmt::Formatter<'_>, a: &[u8; 32]) -> fmt::Result {
    a.iter().try_for_each(|b| write!(f, "{b:02x}"))
}

/// `"` … `"`, with `"` and `\` escaped (S-f: "verbatim and escaped").
fn quote(f: &mut fmt::Formatter<'_>, s: &str) -> fmt::Result {
    f.write_str("\"")?;
    for c in s.chars() {
        if c == '"' || c == '\\' {
            f.write_str("\\")?;
        }
        write!(f, "{c}")?;
    }
    f.write_str("\"")
}

/// The one canonical printing (W4), without the LF.
impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:<PAD$}", self.key())?;
        match self {
            Line::Cut(a) | Line::Question(a) | Line::Record(a) => hex(f, a),
            Line::Read(r) => {
                hex(f, &r.oid)?;
                write!(f, " {}", word(&KINDS, r.kind))?;
                if let Some(p) = &r.path {
                    f.write_str(" ")?;
                    quote(f, p)?;
                }
                if let Some(w) = r.fault {
                    write!(f, " unreadable: {}", word(&FAULTS, w))?;
                }
                Ok(())
            }
            Line::Selection(p) => quote(f, p),
            Line::Scope(n) => write!(f, "{n}"),
        }
    }
}

/// A receipt that reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    pub lines: Vec<Line>,
}

/// Why a receipt doesn't read (W4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// No bytes.
    Empty,
    /// Not UTF-8.
    Utf8,
    /// A control character: C0 but LF (so CR and TAB), DEL, C1, U+2028 or
    /// U+2029 (the audit's §22, G1 and C7).
    Control,
    /// The last line has no LF.
    Unended,
    /// A key S-f doesn't have.
    Key,
    /// The key isn't padded to 12 columns.
    Padding,
    /// A line out of S-f's order, or a second `cut`, `question`, `scope` or
    /// `record`.
    Order,
    /// The receipt ends before its `record`.
    Short,
    /// Not 64 hex digits.
    Hex,
    /// An uppercase hex digit: one text per address.
    Uppercase,
    /// A kind other than `commit`, `tree` or `blob`.
    Kind,
    /// A fault word other than `missing`, `re-hash` or `malformed`.
    Fault,
    /// Not a decimal count: empty, a leading zero, or past 2^64 − 1.
    Count,
    /// A `\` not followed by `"` or `\`.
    Escape,
    /// A `selection` path that S-b refuses (empty, a leading `/`, an empty,
    /// `.` or `..` segment), or one not strictly after the one before it
    /// (G0): the wall refuses such a call and writes no receipt.
    Selection,
    /// Something else stood where this was expected.
    Expected(&'static str),
}

/// Where a receipt stops reading, and why. Located, never repaired.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hole {
    pub at: Position,
    pub what: Unfit,
}

/// The hole at byte `offset` of `bytes`.
fn at(bytes: &[u8], offset: usize, what: Unfit) -> Hole {
    let before = &bytes[..offset];
    let start = before
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |i| i + 1);
    Hole {
        at: Position {
            line: 1 + before.iter().filter(|b| **b == b'\n').count(),
            column: offset - start + 1,
        },
        what,
    }
}

/// A decimal count: digits, no leading zero, within `u64`.
fn decimal(s: &str) -> Option<u64> {
    let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    (digits && (s == "0" || !s.starts_with('0')))
        .then(|| s.parse().ok())
        .flatten()
}

/// S-b: a root-relative path with no empty, `.` or `..` segment.
fn path(p: &str) -> bool {
    p.split('/').all(|s| !s.is_empty() && s != "." && s != "..")
}

/// G0 and S-b: the selection a wall accepts.
fn accepted(paths: &[String]) -> bool {
    paths.iter().all(|p| path(p)) && paths.windows(2).all(|w| w[0] < w[1])
}

/// A cursor over one line.
struct Cursor<'a> {
    line: &'a str,
    at: usize,
    n: usize,
}

impl<'a> Cursor<'a> {
    fn hole(&self, what: Unfit) -> Hole {
        Hole {
            at: Position {
                line: self.n,
                column: self.at + 1,
            },
            what,
        }
    }

    fn rest(&self) -> &'a str {
        &self.line[self.at..]
    }

    fn lit(&mut self, s: &'static str) -> Result<(), Hole> {
        if !self.rest().starts_with(s) {
            return Err(self.hole(Unfit::Expected(s)));
        }
        self.at += s.len();
        Ok(())
    }

    fn end(&self) -> Result<(), Hole> {
        match self.rest().is_empty() {
            true => Ok(()),
            false => Err(self.hole(Unfit::Expected("end of line"))),
        }
    }

    fn hex(&mut self) -> Result<[u8; 32], Hole> {
        let mut out = [0u8; 32];
        for i in 0..64 {
            let v = match self.line.as_bytes().get(self.at) {
                Some(c @ b'0'..=b'9') => c - b'0',
                Some(c @ b'a'..=b'f') => c - b'a' + 10,
                Some(b'A'..=b'F') => return Err(self.hole(Unfit::Uppercase)),
                _ => return Err(self.hole(Unfit::Hex)),
            };
            out[i / 2] |= v << (4 * (1 - i % 2));
            self.at += 1;
        }
        Ok(out)
    }

    fn word<T: Copy>(&mut self, table: &[(&str, T)], what: Unfit) -> Result<T, Hole> {
        let rest = self.rest();
        let len = rest
            .find(|c: char| !(c.is_ascii_lowercase() || c == '-'))
            .unwrap_or(rest.len());
        let found = table.iter().find(|(k, _)| *k == &rest[..len]);
        let v = found.map(|(_, v)| *v).ok_or_else(|| self.hole(what))?;
        self.at += len;
        Ok(v)
    }

    fn quoted(&mut self) -> Result<String, Hole> {
        self.lit("\"")?;
        let mut out = String::new();
        let mut chars = self.rest().char_indices();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => {
                    self.at += i + 1;
                    return Ok(out);
                }
                '\\' => match chars.next() {
                    Some((_, e @ ('"' | '\\'))) => out.push(e),
                    _ => {
                        self.at += i;
                        return Err(self.hole(Unfit::Escape));
                    }
                },
                _ => out.push(c),
            }
        }
        self.at = self.line.len();
        Err(self.hole(Unfit::Expected("\"")))
    }

    fn count(&mut self) -> Result<u64, Hole> {
        let rest = self.rest();
        let len = rest
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let n = decimal(&rest[..len]).ok_or_else(|| self.hole(Unfit::Count))?;
        self.at += len;
        Ok(n)
    }

    fn read(&mut self) -> Result<Read, Hole> {
        let oid = self.hex()?;
        self.lit(" ")?;
        let kind = self.word(&KINDS, Unfit::Kind)?;
        let mut path = None;
        if kind == Kind::Blob {
            self.lit(" ")?;
            path = Some(self.quoted()?);
        }
        let mut fault = None;
        if !self.rest().is_empty() {
            self.lit(" unreadable: ")?;
            fault = Some(self.word(&FAULTS, Unfit::Fault)?);
        }
        Ok(Read {
            oid,
            kind,
            path,
            fault,
        })
    }
}

/// One line, and its key's rank in S-f's order.
fn line(text: &str, n: usize) -> Result<(usize, Line), Hole> {
    let (rank, mut c) = key(text, n, &KEYS)?;
    let l = match rank {
        0 => Line::Cut(c.hex()?),
        1 => Line::Question(c.hex()?),
        2 => Line::Read(c.read()?),
        3 => Line::Selection(c.quoted()?),
        4 => Line::Scope(c.count()?),
        _ => Line::Record(c.hex()?),
    };
    c.end()?;
    Ok((rank, l))
}

/// May a line of rank `r` follow one of rank `last`? `cut`, `question`,
/// `scope` and `record` once each, `read` and `selection` any number of
/// times, in S-f's order.
fn follows(last: Option<usize>, r: usize) -> bool {
    let from = last.map_or(0, |p| p + 1);
    let repeat = last == Some(r) && (r == 2 || r == 3);
    repeat || (from <= r && (from..r).all(|k| k == 2 || k == 3))
}

/// The text S-f's lines are in: UTF-8, not empty, no control character but
/// LF, the last line ended; its lines' body, without the last LF.
fn body(bytes: &[u8]) -> Result<&str, Hole> {
    let text = core::str::from_utf8(bytes).map_err(|e| at(bytes, e.valid_up_to(), Unfit::Utf8))?;
    if text.is_empty() {
        return Err(at(bytes, 0, Unfit::Empty));
    }
    let control = |c: char| c != '\n' && (c.is_control() || c == '\u{2028}' || c == '\u{2029}');
    if let Some((i, _)) = text.char_indices().find(|(_, c)| control(*c)) {
        return Err(at(bytes, i, Unfit::Control));
    }
    text.strip_suffix('\n')
        .ok_or_else(|| at(bytes, bytes.len(), Unfit::Unended))
}

/// A line's key from `table`, padded to [`PAD`] columns; the cursor after it.
fn key<'a>(text: &'a str, n: usize, table: &[(&str, usize)]) -> Result<(usize, Cursor<'a>), Hole> {
    let mut c = Cursor {
        line: text,
        at: 0,
        n,
    };
    let rank = c.word(table, Unfit::Key)?;
    let pad = c.rest().bytes().take_while(|b| *b == b' ').count();
    let need = PAD - c.at;
    if pad != need {
        c.at += pad.min(need);
        return Err(c.hole(Unfit::Padding));
    }
    c.at = PAD;
    Ok((rank, c))
}

impl Receipt {
    /// Read a receipt: canonical, or a located hole (W4).
    pub fn read(bytes: &[u8]) -> Result<Receipt, Hole> {
        let body = body(bytes)?;
        let mut lines = Vec::new();
        let mut last = None;
        for (i, t) in body.split('\n').enumerate() {
            let (rank, l) = line(t, i + 1)?;
            if !follows(last, rank) {
                return Err(Hole {
                    at: Position {
                        line: i + 1,
                        column: 1,
                    },
                    what: Unfit::Order,
                });
            }
            if let Line::Selection(p) = &l {
                let after = match lines.last() {
                    Some(Line::Selection(q)) => q < p,
                    _ => true,
                };
                if !(path(p) && after) {
                    return Err(Hole {
                        at: Position {
                            line: i + 1,
                            column: PAD + 1,
                        },
                        what: Unfit::Selection,
                    });
                }
            }
            last = Some(rank);
            lines.push(l);
        }
        if last != Some(5) {
            return Err(Hole {
                at: Position {
                    line: lines.len() + 1,
                    column: 1,
                },
                what: Unfit::Short,
            });
        }
        Ok(Receipt { lines })
    }

    /// The canonical text: each line and an LF.
    pub fn print(&self) -> String {
        self.lines.iter().map(|l| l.to_string() + "\n").collect()
    }
}

/// The `query` call's arguments (S-b): `q`, the cut (a full commit
/// address), and the selected paths, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub q: String,
    pub cut: Oid,
    pub paths: Vec<String>,
}

/// A call's keys, in order: `q` once, `cut` once, then `path` any number of
/// times.
const CALL_KEYS: [(&str, usize); 3] = [("q", 0), ("cut", 1), ("path", 2)];

impl Call {
    /// Read a call's text: canonical, or a located hole. The grammar is
    /// S-f's (keys padded to 12 columns, paths quoted and escaped, lowercase
    /// hex, every line ended by LF): `q`, then `cut`, then one `path` per
    /// selected path, in selection order. A selection the wall refuses (G0)
    /// still reads: the wall refuses it, not the reader. The NIF takes the
    /// call this way (docs/spec/nif.md).
    pub fn read(bytes: &[u8]) -> Result<Call, Hole> {
        let mut q = String::new();
        let mut cut = [0u8; 32];
        let mut paths = Vec::new();
        let mut n = 0;
        for (i, t) in body(bytes)?.split('\n').enumerate() {
            let (rank, mut c) = key(t, i + 1, &CALL_KEYS)?;
            if rank != i.min(2) {
                return Err(Hole {
                    at: Position {
                        line: i + 1,
                        column: 1,
                    },
                    what: Unfit::Order,
                });
            }
            match rank {
                0 => q = c.quoted()?,
                1 => cut = c.hex()?,
                _ => paths.push(c.quoted()?),
            }
            c.end()?;
            n = i + 1;
        }
        if n < 2 {
            return Err(Hole {
                at: Position {
                    line: n + 1,
                    column: 1,
                },
                what: Unfit::Short,
            });
        }
        Ok(Call { q, cut, paths })
    }
}

/// echo's store: the loose object file `objects/<2>/<62>` as stored (zlib),
/// or `None` when the store doesn't hold it.
pub trait Store {
    fn loose(&self, oid: &Oid) -> Option<Vec<u8>>;
}

/// Why a check can't reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// echo's store lacks an object the receipt read whole, or faulted
    /// otherwise than `missing`: a gap, not a refutation.
    Absent(Oid),
    /// A fault that is a fact about one store (`missing`, `re-hash`), where
    /// echo's store holds the object whole, or echo's object doesn't re-hash
    /// and the receipt says otherwise: another store can't refute it.
    StoreLocal(Oid),
    /// `record`: R is BLAKE3 of pact's record P(B, `query`), and echo prints
    /// P only from certificate replay R6, not yet built.
    Unreplayed,
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Reason::Absent(a) => f.write_str("absent ").and_then(|_| hex(f, a)),
            Reason::StoreLocal(a) => f.write_str("store-local ").and_then(|_| hex(f, a)),
            Reason::Unreplayed => f.write_str("unreplayed record"),
        }
    }
}

/// What a replay found, inside the `True` arm.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// The inputs: every line is the line a wall writes.
    Match,
    /// The first line that differs, by its witness: `at` is its line (from
    /// 1), `expected` echo's canonical line, `found` the receipt's.
    Mismatch {
        at: usize,
        expected: String,
        found: String,
    },
}

/// echo's answer, in terni 0.9's arms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Verdict {
    True(Finding),
    Maybe(Reason),
    False(Hole),
}

impl Verdict {
    /// The arm as its wire string.
    pub fn status(&self) -> &'static str {
        match self {
            Verdict::True(_) => "true",
            Verdict::Maybe(_) => "maybe",
            Verdict::False(_) => "false",
        }
    }
}

// ── The wall, as echo replays it over its own store ──────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Tree,
    File,
    Link,
    Gitlink,
    /// A mode outside S-d's five: the entry parsed, its path is `maybe`.
    Odd,
}

#[derive(Clone, Debug)]
struct Entry {
    mode: Mode,
    name: Vec<u8>,
    oid: Oid,
}

/// What echo's store gives for one `get`.
#[derive(Clone, Debug)]
enum Got {
    Absent,
    Forged,
    Malformed,
    Commit(Oid),
    Tree(Vec<Entry>),
    Blob(Vec<u8>),
}

fn fault(got: &Got) -> Option<Fault> {
    match got {
        Got::Absent => Some(Fault::Missing),
        Got::Forged => Some(Fault::ReHash),
        Got::Malformed => Some(Fault::Malformed),
        _ => None,
    }
}

/// One `get` (S-d, W1): inflate, re-hash to the address, then read the
/// header and the body as the kind asked.
fn fetch(store: &dyn Store, oid: &Oid, kind: Kind) -> Got {
    let Some(stored) = store.loose(oid) else {
        return Got::Absent;
    };
    let Some(raw) = zlib::inflate(&stored).filter(|raw| sha256(raw) == *oid) else {
        return Got::Forged;
    };
    object(&raw, kind).unwrap_or(Got::Malformed)
}

fn object(raw: &[u8], kind: Kind) -> Option<Got> {
    let nul = raw.iter().position(|b| *b == 0)?;
    let head = core::str::from_utf8(&raw[..nul]).ok()?;
    let body = &raw[nul + 1..];
    let (w, size) = head.split_once(' ')?;
    (w == word(&KINDS, kind) && decimal(size)? == body.len() as u64).then_some(())?;
    Some(match kind {
        Kind::Commit => Got::Commit(tree_line(body)?),
        Kind::Tree => Got::Tree(entries(body)?),
        Kind::Blob => Got::Blob(body.to_vec()),
    })
}

/// A commit's first line, `tree <64 hex>`.
fn tree_line(body: &[u8]) -> Option<Oid> {
    let h = body.strip_prefix(b"tree ")?.get(..65)?;
    (h[64] == b'\n').then_some(())?;
    let mut out = [0u8; 32];
    for (i, c) in h[..64].iter().enumerate() {
        let v = (*c as char)
            .to_digit(16)
            .filter(|_| !c.is_ascii_uppercase())? as u8;
        out[i / 2] |= v << (4 * (1 - i % 2));
    }
    Some(out)
}

/// A tree's entries, `<mode> <name>\0<32 bytes>`; `None` if one doesn't
/// read (malformed). A mode outside S-d's five reads, as `Odd`: the tree
/// parsed, and the fault words stay three.
fn entries(mut body: &[u8]) -> Option<Vec<Entry>> {
    let mut out = Vec::new();
    while !body.is_empty() {
        let sp = body.iter().position(|b| *b == b' ')?;
        let mode = match &body[..sp] {
            b"40000" => Mode::Tree,
            b"100644" | b"100755" => Mode::File,
            b"120000" => Mode::Link,
            b"160000" => Mode::Gitlink,
            _ => Mode::Odd,
        };
        let name = body[sp + 1..].iter().position(|b| *b == 0)?;
        let nul = sp + 1 + name;
        let oid = body.get(nul + 1..nul + 33).and_then(|o| o.try_into().ok());
        out.push(Entry {
            mode,
            name: body[sp + 1..nul].to_vec(),
            oid: oid?,
        });
        body = &body[nul + 33..];
    }
    Some(out)
}

/// The reads a wall makes at the cut for the selection, over echo's store
/// (Mara's G0–G5), and the selected paths that end `maybe` (mode).
struct Wall<'a> {
    store: &'a dyn Store,
    lines: Vec<(Read, Got)>,
    odd: Vec<String>,
}

impl Wall<'_> {
    fn get(&mut self, oid: Oid, kind: Kind, path: Option<String>) -> &Got {
        let got = fetch(self.store, &oid, kind);
        let fault = fault(&got);
        self.lines.push((
            Read {
                oid,
                kind,
                path,
                fault,
            },
            got,
        ));
        &self.lines[self.lines.len() - 1].1
    }

    /// G2: a tree, read once per address (one tree under two directories is
    /// one object, one line); its entries, or `None` if its `get` faulted.
    fn tree(&mut self, oid: Oid) -> Option<Vec<Entry>> {
        let seen = self
            .lines
            .iter()
            .find(|(r, _)| r.kind == Kind::Tree && r.oid == oid);
        let got = match seen {
            Some((_, g)) => g.clone(),
            None => self.get(oid, Kind::Tree, None).clone(),
        };
        match got {
            Got::Tree(e) => Some(e),
            _ => None,
        }
    }

    /// The entry a segment names, if any; one whose mode is outside S-d's
    /// five ends the path `maybe` (mode), with nothing fetched for it.
    fn entry<'e>(&mut self, entries: &'e [Entry], seg: &str, path: &str) -> Option<&'e Entry> {
        let e = entries.iter().find(|e| e.name == seg.as_bytes())?;
        if e.mode == Mode::Odd {
            self.odd.push(path.into());
            return None;
        }
        Some(e)
    }

    /// G2–G4: walk one path's directory prefixes; the blob its last segment
    /// names, if it's a regular file.
    fn resolve(&mut self, root: Oid, path: &str) -> Option<Oid> {
        let segs: Vec<&str> = path.split('/').collect();
        let (last, inner) = segs.split_last()?;
        let mut entries = self.tree(root)?;
        for seg in inner {
            // G3: an absent prefix is `not-there`; a blob, link or gitlink,
            // or a tree whose `get` faults, is `maybe`: no further line.
            // An odd mode is `maybe` (mode), as for a link.
            let e = self.entry(&entries, seg, path)?;
            (e.mode == Mode::Tree).then_some(())?;
            entries = self.tree(e.oid)?;
        }
        // G4: the last segment is looked up, never fetched in phase 1.
        let e = self.entry(&entries, last, path)?;
        (e.mode == Mode::File).then_some(e.oid)
    }
}

fn wall<'a>(call: &Call, store: &'a dyn Store) -> Wall<'a> {
    let mut w = Wall {
        store,
        lines: Vec::new(),
        odd: Vec::new(),
    };
    // G0, S-b: a selection the wall refuses reads nothing.
    if !accepted(&call.paths) {
        return w;
    }
    // G1: the commit first, always.
    let Got::Commit(root) = *w.get(call.cut, Kind::Commit, None) else {
        return w;
    };
    // G2–G4: phase 1, the trees; the root only if a path is selected.
    let mut blobs: Vec<(String, Oid)> = Vec::new();
    for path in &call.paths {
        if let Some(b) = w.resolve(root, path) {
            blobs.push((path.clone(), b));
        }
    }
    // G5: phase 2, one blob line per path, in selection order.
    // (two paths with one address are two lines; the second may be served
    // from the first fetch, after the re-hash)
    for (path, oid) in blobs {
        w.get(oid, Kind::Blob, Some(path));
    }
    w
}

/// The `read` lines a wall writes at the call's cut over `store` (Mara's
/// G), and the selected paths that end `maybe` (mode), in selection order.
pub fn reads(call: &Call, store: &dyn Store) -> (Vec<Read>, Vec<String>) {
    let w = wall(call, store);
    (w.lines.into_iter().map(|(r, _)| r).collect(), w.odd)
}

/// R's B: the bytes of every unfaulted blob line, in read order, then `q`,
/// one LF between consecutive items, all verbatim; with no blob, `q`.
pub fn composed(blobs: &[&[u8]], q: &str) -> Vec<u8> {
    let mut b = Vec::new();
    for blob in blobs {
        b.extend_from_slice(blob);
        b.push(b'\n');
    }
    b.extend_from_slice(q.as_bytes());
    b
}

/// **R** (Mara's addendum): `record` = BLAKE3 of P(B, `query`), pact's
/// record of B under the label `query`. echo has B, and P is certificate
/// replay R6's record text (`crate::verdict::record_text`). Where R6 has no
/// method for B yet (docs/spec/echo.md §10.12), `record` is a gap.
fn record(b: &[u8], found: &Line) -> Check {
    match crate::verdict::record_text(b, "query") {
        Some(p) => same(Line::Record(address::hash(p.as_bytes())), found),
        None => Check::Gap(Reason::Unreplayed),
    }
}

/// One line's check.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Check {
    Agree,
    Differ(String),
    Gap(Reason),
}

fn same(expected: Line, found: &Line) -> Check {
    match expected == *found {
        true => Check::Agree,
        false => Check::Differ(expected.to_string()),
    }
}

/// A receipt's `read` line against the wall's: the same read, then the
/// fault word. `missing` and `re-hash` are facts about one store; a
/// `malformed` is a fact about content, so it can be refuted.
fn claim(mine: &Read, got: &Got, found: &Read) -> Check {
    let differ = || Check::Differ(Line::Read(mine.clone()).to_string());
    if (mine.oid, mine.kind, &mine.path) != (found.oid, found.kind, &found.path) {
        return differ();
    }
    match (got, found.fault) {
        (Got::Absent, Some(Fault::Missing)) | (Got::Forged, Some(Fault::ReHash)) => Check::Agree,
        (Got::Absent, _) => Check::Gap(Reason::Absent(mine.oid)),
        (Got::Forged, _) => Check::Gap(Reason::StoreLocal(mine.oid)),
        (_, Some(Fault::Missing | Fault::ReHash)) => Check::Gap(Reason::StoreLocal(mine.oid)),
        _ if mine.fault == found.fault => Check::Agree,
        _ => differ(),
    }
}

/// Lines in order; the first refutation ends it, a Maybe is kept (the
/// first one) and is sticky.
#[derive(Default)]
struct Judge {
    maybe: Option<Reason>,
}

impl Judge {
    fn see(&mut self, at: usize, found: &Line, check: Check) -> Result<(), Finding> {
        match check {
            Check::Agree => Ok(()),
            Check::Differ(expected) => Err(Finding::Mismatch {
                at,
                expected,
                found: found.to_string(),
            }),
            Check::Gap(r) => {
                self.maybe.get_or_insert(r);
                Ok(())
            }
        }
    }
}

fn judge(r: &Receipt, call: &Call, store: &dyn Store) -> Result<Option<Reason>, Finding> {
    let mut j = Judge::default();
    let lines = &r.lines;
    j.see(1, &lines[0], same(Line::Cut(call.cut), &lines[0]))?;
    let question = Line::Question(address::hash(call.q.as_bytes()));
    j.see(2, &lines[1], same(question, &lines[1]))?;

    let found: Vec<&Read> = lines[2..]
        .iter()
        .map_while(|l| match l {
            Line::Read(x) => Some(x),
            _ => None,
        })
        .collect();
    let tail_at = 3 + found.len();
    let tail = &lines[2 + found.len()..];
    let mut expected: Vec<Line> = call
        .paths
        .iter()
        .map(|p| Line::Selection(p.clone()))
        .collect();
    expected.push(Line::Scope(call.paths.len() as u64));

    let w = wall(call, store);
    let mut open = true;
    for (i, read) in found.iter().enumerate() {
        let check = match w.lines.get(i) {
            None => Check::Differ(expected[0].to_string()),
            Some((mine, got)) => claim(mine, got, read),
        };
        open = check == Check::Agree;
        j.see(3 + i, &lines[2 + i], check)?;
        if !open {
            break;
        }
    }
    if let Some((mine, _)) = w.lines.get(found.len()).filter(|_| open) {
        j.see(
            tail_at,
            &tail[0],
            Check::Differ(Line::Read(mine.clone()).to_string()),
        )?;
    }
    for (i, (e, f)) in expected.iter().zip(tail).enumerate() {
        j.see(tail_at + i, f, same(e.clone(), f))?;
    }

    let blobs: Vec<&[u8]> = w
        .lines
        .iter()
        .filter_map(|(_, g)| match g {
            Got::Blob(b) => Some(&b[..]),
            _ => None,
        })
        .collect();
    let last = lines.len();
    // After a gap (an object echo lacks, or a fault about one store), B
    // isn't witnessed: a `record` that differs may trace to it, so it can't
    // refute (README "How echo is to decide" 2).
    let found = &lines[last - 1];
    let check = match j.maybe {
        Some(_) => Check::Gap(Reason::Unreplayed),
        None => record(&composed(&blobs, &call.q), found),
    };
    j.see(last, found, check)?;
    Ok(j.maybe)
}

/// Replay `receipt` against `call` over `store`.
pub fn replay(receipt: &[u8], call: &Call, store: &dyn Store) -> Verdict {
    let r = match Receipt::read(receipt) {
        Ok(r) => r,
        Err(h) => return Verdict::False(h),
    };
    match judge(&r, call, store) {
        Err(m) => Verdict::True(m),
        Ok(Some(reason)) => Verdict::Maybe(reason),
        Ok(None) => Verdict::True(Finding::Match),
    }
}
