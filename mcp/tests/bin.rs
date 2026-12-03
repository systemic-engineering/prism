//! The binary, `prism-mcp`: stdin to stdout (docs/spec/mcp.md §2, §4). It
//! answers what the library answers, reads a last line without LF, exits 0
//! at end of input, and exits 1 when it can't read or write.

use std::io::Write;
use std::process::{Command, Stdio};

use crate::common::{answers, get, initialize};
use prism_mcp::json::Value;

fn prism_mcp() -> Command {
    Command::new(env!("CARGO_BIN_EXE_prism-mcp"))
}

/// Run it with `input` on stdin; its exit code and stdout.
fn run(input: &[u8]) -> (Option<i32>, Vec<u8>) {
    let mut child = prism_mcp()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("runs");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input)
        .expect("writes");
    let o = child.wait_with_output().expect("exits");
    assert!(o.stderr.is_empty(), "nothing on stderr");
    (o.status.code(), o.stdout)
}

/// Its exit code with stdout a pipe whose reader closed before it started:
/// every write fails (EPIPE).
fn run_unwritable(input: &[u8]) -> Option<i32> {
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    let mut child = prism_mcp()
        .stdin(Stdio::piped())
        .stdout(writer)
        .spawn()
        .expect("runs");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(input)
        .expect("writes");
    child.wait().expect("exits").code()
}

#[test]
fn it_answers_each_line_and_exits_0_at_the_end() {
    let mut input = initialize(1).into_bytes();
    input.push(b'\n');
    let (code, out) = run(&input);
    assert_eq!(code, Some(0));
    let out = answers(&out);
    assert_eq!(out.len(), 1);
    assert_eq!(get(&out[0], &["id"]), &Value::Int(1));
    assert_eq!(out, answers(&prism_mcp::server::session(&input)));
}

#[test]
fn a_last_line_without_lf_is_read() {
    let (code, out) = run(initialize(2).as_bytes());
    assert_eq!(code, Some(0));
    let out = answers(&out);
    assert_eq!(get(&out[0], &["id"]), &Value::Int(2));
}

#[test]
fn no_input_is_no_output_and_exit_0() {
    assert_eq!(run(b""), (Some(0), Vec::new()));
}

/// A write that fails exits 1: an answer to a whole line (written as its
/// chunk is read), and an answer to the last line without LF (written at
/// the end).
#[test]
fn a_failed_write_exits_1() {
    let mut line = initialize(1).into_bytes();
    line.push(b'\n');
    assert_eq!(run_unwritable(&line), Some(1));
    assert_eq!(run_unwritable(initialize(1).as_bytes()), Some(1));
}

/// A failed read exits 1, with nothing written: stdin is a directory.
#[test]
fn a_failed_read_exits_1() {
    let dir = std::fs::File::open(env!("CARGO_MANIFEST_DIR")).expect("a directory");
    let o = prism_mcp().stdin(dir).output().expect("runs");
    assert_eq!(o.status.code(), Some(1));
    assert!(o.stdout.is_empty());
    assert!(o.stderr.is_empty());
}
