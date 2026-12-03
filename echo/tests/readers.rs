//! What the certificate and record readers refuse, line by line, at the
//! least byte where the line can't continue (certificate §3.1.1 J), for
//! the forms the vectors don't reach. Columns count bytes from 1.

use echo::{certificate, record, Unreadable};
use Unreadable::*;

fn certificate_refused(text: &[u8]) -> (usize, usize, Unreadable) {
    match certificate::read(text) {
        Ok(_) => panic!("read {:?}", String::from_utf8_lossy(text)),
        Err(r) => (r.at.line, r.at.column, r.what),
    }
}

fn record_refused(text: &[u8]) -> (usize, usize, Unreadable) {
    match record::read(text) {
        Ok(_) => panic!("read {:?}", String::from_utf8_lossy(text)),
        Err(r) => (r.at.line, r.at.column, r.what),
    }
}

#[test]
fn certificate_lines_that_do_not_read() {
    for (text, at) in [
        // A `#` line is printable ASCII only.
        (&b"# fine\n#\x01\n"[..], (2, 2, Byte(0x01))),
        // A hole's text: printable, and not empty.
        (b"hole ab\x01\n", (1, 8, Byte(0x01))),
        (b"hole \n", (1, 6, Expected("a hole's text"))),
        // A rule id starts with a lowercase letter.
        (b"derive p by X\n", (1, 13, Expected("a rule id"))),
        // `dark 2 engine arity` names a predicate, not an atom with arguments.
        (
            b"dark 2 engine arity p(a)\n",
            (1, 21, Expected("a predicate name")),
        ),
        // `dark 2` is `at` or `engine`.
        (b"dark 2 x\n", (1, 8, Expected("`at` or `engine`"))),
        // A functional's name starts with a lowercase letter.
        (
            b"dark 255 functional X -> 1\n",
            (1, 21, Expected("a predicate name")),
        ),
        // Its key, none, one position or several, then ` -> `.
        (b"dark 255 functional p x\n", (1, 23, Expected(" -> "))),
        (b"dark 255 functional p(1) x\n", (1, 26, Expected(" -> "))),
        (
            b"dark 255 functional p(1, 2) x\n",
            (1, 29, Expected(" -> ")),
        ),
        (
            b"dark 255 functional p(1 2) -> 3\n",
            (1, 24, Expected(", ")),
        ),
    ] {
        assert_eq!(
            certificate_refused(text),
            at,
            "{:?}",
            String::from_utf8_lossy(text)
        );
    }
}

#[test]
fn record_lines_that_do_not_read() {
    for (text, at) in [
        // After the key, a space: a byte outside the grammar is itself.
        (&b"verdict\x01clear\n"[..], (1, 8, Byte(0x01))),
        (b"verdict:clear\n", (1, 8, Expected("a space"))),
        // A key with no value.
        (b"verdict   \n", (1, 11, Expected("a value"))),
        // The verdict stands once.
        (b"verdict clear\nverdict clear\n", (2, 1, Repeated)),
    ] {
        assert_eq!(
            record_refused(text),
            at,
            "{:?}",
            String::from_utf8_lossy(text)
        );
    }
}
