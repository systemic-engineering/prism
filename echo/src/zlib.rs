//! Inflate: one zlib stream (RFC 1950) around DEFLATE (RFC 1951), the form a
//! git loose object is stored in.
//!
//! echo reads the fixture store by its own route, written from the RFCs, so
//! its graph gains no crate. Inflate only, and strict: a stream that isn't
//! exactly one zlib stream (header, blocks, Adler-32, nothing after) is no
//! object (`None`). Never repaired.

use alloc::vec;
use alloc::vec::Vec;

/// RFC 1951 §3.2.5: the length codes 257..285, base and extra bits.
const LBASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEXT: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
/// The distance codes 0..29, base and extra bits.
const DBASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DEXT: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];
/// §3.2.7: the order the code length code lengths come in.
const ORDER: [usize; 19] = [
    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
];

/// Bits, least significant first within each byte (§3.1.1).
struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn bit(&mut self) -> Option<u32> {
        let byte = *self.data.get(self.pos / 8)?;
        self.pos += 1;
        Some(u32::from((byte >> ((self.pos - 1) % 8)) & 1))
    }

    fn bits(&mut self, n: u8) -> Option<u32> {
        (0..n).try_fold(0, |acc, i| Some(acc | (self.bit()? << i)))
    }

    fn align(&mut self) {
        self.pos = self.pos.div_ceil(8) * 8;
    }
}

/// A canonical Huffman code (§3.2.2): how many codes of each length, and
/// the symbols in code order.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

/// The code for `lengths` (each ≤ 15), or `None` if it is over-subscribed.
fn huffman(lengths: &[u8]) -> Option<Huffman> {
    let mut counts = [0u16; 16];
    for &l in lengths {
        counts[usize::from(l)] += 1;
    }
    counts[0] = 0;
    let mut left: i32 = 1;
    for &count in &counts[1..] {
        left = (left << 1) - i32::from(count);
        (left >= 0).then_some(())?;
    }
    let mut offs = [0u16; 16];
    for len in 1..15 {
        offs[len + 1] = offs[len] + counts[len];
    }
    let mut symbols = vec![0u16; lengths.len()];
    for (s, &l) in lengths.iter().enumerate().filter(|(_, l)| **l != 0) {
        symbols[usize::from(offs[usize::from(l)])] = s as u16;
        offs[usize::from(l)] += 1;
    }
    Some(Huffman { counts, symbols })
}

/// One symbol: the code's bits come most significant first (§3.1.1).
fn decode(bits: &mut Bits<'_>, h: &Huffman) -> Option<usize> {
    let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
    for &count in &h.counts[1..] {
        code |= bits.bit()? as i32;
        let count = i32::from(count);
        if code - count < first {
            return h
                .symbols
                .get((index + code - first) as usize)
                .map(|s| usize::from(*s));
        }
        index += count;
        first = (first + count) << 1;
        code <<= 1;
    }
    None
}

/// The stream's bytes, or `None` if it isn't exactly one zlib stream.
pub fn inflate(stream: &[u8]) -> Option<Vec<u8>> {
    let (cmf, flg) = (*stream.first()?, *stream.get(1)?);
    // RFC 1950 §2.2: deflate, a window ≤ 32 KiB, no preset dictionary, and
    // the check bits.
    let header = cmf & 0x0f == 8 && cmf >> 4 <= 7 && flg & 0x20 == 0;
    (header && (u16::from(cmf) << 8 | u16::from(flg)) % 31 == 0).then_some(())?;
    let mut bits = Bits {
        data: &stream[2..],
        pos: 0,
    };
    let mut out = Vec::new();
    loop {
        let last = bits.bit()?;
        match bits.bits(2)? {
            0 => stored(&mut bits, &mut out)?,
            1 => codes(&mut bits, &mut out, &fixed()?)?,
            2 => {
                let tables = dynamic(&mut bits)?;
                codes(&mut bits, &mut out, &tables)?
            }
            _ => return None,
        }
        if last == 1 {
            break;
        }
    }
    bits.align();
    let at = 2 + bits.pos / 8;
    let adler = u32::from_be_bytes(stream.get(at..at + 4)?.try_into().ok()?);
    (stream.len() == at + 4 && adler == adler32(&out)).then_some(out)
}

/// §3.2.4: a stored block.
fn stored(bits: &mut Bits<'_>, out: &mut Vec<u8>) -> Option<()> {
    bits.align();
    let at = bits.pos / 8;
    let h = bits.data.get(at..at + 4)?;
    let len = u16::from_le_bytes([h[0], h[1]]);
    (len == !u16::from_le_bytes([h[2], h[3]])).then_some(())?;
    let end = at + 4 + usize::from(len);
    out.extend_from_slice(bits.data.get(at + 4..end)?);
    bits.pos = end * 8;
    Some(())
}

/// §3.2.6: the fixed codes.
fn fixed() -> Option<(Huffman, Huffman)> {
    let mut lit = [8u8; 288];
    lit[144..256].fill(9);
    lit[256..280].fill(7);
    Some((huffman(&lit)?, huffman(&[5u8; 30])?))
}

/// §3.2.7: a dynamic block's codes.
fn dynamic(bits: &mut Bits<'_>) -> Option<(Huffman, Huffman)> {
    let hlit = bits.bits(5)? as usize + 257;
    let hdist = bits.bits(5)? as usize + 1;
    let hclen = bits.bits(4)? as usize + 4;
    let mut cl = [0u8; 19];
    for &o in &ORDER[..hclen] {
        cl[o] = bits.bits(3)? as u8;
    }
    let clh = huffman(&cl)?;
    let mut lengths: Vec<u8> = Vec::with_capacity(hlit + hdist);
    while lengths.len() < hlit + hdist {
        let (value, repeat) = match decode(bits, &clh)? {
            s @ 0..=15 => (s as u8, 1),
            16 => (*lengths.last()?, 3 + bits.bits(2)?),
            17 => (0, 3 + bits.bits(3)?),
            _ => (0, 11 + bits.bits(7)?),
        };
        lengths.extend(core::iter::repeat_n(value, repeat as usize));
    }
    (lengths.len() == hlit + hdist).then_some(())?;
    Some((huffman(&lengths[..hlit])?, huffman(&lengths[hlit..])?))
}

/// §3.2.5: literals, lengths and distances, to the end of the block.
fn codes(bits: &mut Bits<'_>, out: &mut Vec<u8>, (lit, dist): &(Huffman, Huffman)) -> Option<()> {
    loop {
        let sym = decode(bits, lit)?;
        if sym == 256 {
            return Some(());
        }
        if let Ok(byte) = u8::try_from(sym) {
            out.push(byte);
            continue;
        }
        let i = sym - 257;
        let len = usize::from(*LBASE.get(i)?) + bits.bits(LEXT[i])? as usize;
        let d = decode(bits, dist)?;
        let back = usize::from(*DBASE.get(d)?) + bits.bits(DEXT[d])? as usize;
        let from = out.len().checked_sub(back)?;
        for k in 0..len {
            out.push(out[from + k]);
        }
    }
}

/// RFC 1950 §8.2.
fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in bytes {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}
