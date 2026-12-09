#!/usr/bin/env python3
"""echo's receipt vectors (prism-036), written by Seam from mirror's S-f.

Usage (stdlib only; b3sum on PATH for the question cross-check):
  nix shell nixpkgs#b3sum -c python3 -I generate.py <mirror-bin> <out-dir> <work-dir>

The fixtures are built here and the merged binary answers each call over
them. `spec_receipt` replays S-f (Mara's G0-G5 and R, mirror-050 addendum
07572dac759) over the store's loose objects with its own reader; the only
borrowed piece is P, pact's record, which R defines as what `mirror pact
eval` prints. On a measured case the binary's receipt must equal S-f's, or
the run stops. On Mara's chosen cases (g*) S-f's receipt is the Match, and
a differing binary receipt is kept as `<id>-binary`, a Mismatch (DIFFS).
Every other receipt is one hand mutation of a kept one.
"""
import os
import shutil
import subprocess
import sys
import zlib
import json
import hashlib

BIN, OUT, WORK = (os.path.abspath(a) for a in sys.argv[1:4])
GIT_ENV = {
    "PATH": os.environ["PATH"],
    "HOME": os.path.join(WORK, "home"),
    "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_CONFIG_NOSYSTEM": "1",
    "TZ": "UTC",
    "GIT_AUTHOR_NAME": "f",
    "GIT_AUTHOR_EMAIL": "f@x.invalid",
    "GIT_COMMITTER_NAME": "f",
    "GIT_COMMITTER_EMAIL": "f@x.invalid",
    "GIT_AUTHOR_DATE": "2026-01-01T00:00:00Z",
    "GIT_COMMITTER_DATE": "2026-01-01T00:00:00Z",
}
Q1 = "rule hop hop(?x) requires ok(?x)"
Q2 = "rule hop hop(?x, ?y) requires ok(?x, ?y)"
GITLINK = "5ea4" * 16  # any 64-hex address: a gitlink is never fetched


def git(repo, *args):
    return subprocess.run(
        ["git", "-C", repo, *args], env=GIT_ENV, capture_output=True, check=True
    ).stdout.decode()


def repo(name, files, links=(), gitlinks=()):
    r = os.path.join(WORK, "repos", name)
    git(WORK, "init", "-q", "--object-format=sha256", "-b", "trunk", r)
    for path, text in files.items():
        os.makedirs(os.path.dirname(os.path.join(r, path)) or r, exist_ok=True)
        with open(os.path.join(r, path), "w") as f:
            f.write(text)
    for path, target in links:
        os.symlink(target, os.path.join(r, path))
    git(r, "add", "-A")
    for path in gitlinks:
        git(r, "update-index", "--add", "--cacheinfo", f"160000,{GITLINK},{path}")
    git(r, "commit", "-qm", "c")
    return r


def quote(s):
    return '"' + s.replace("\\", "\\\\").replace('"', '\\"') + '"'


def serve(r, q, cut, paths):
    """One `query` call over the binary's stdio; (answer, receipt)."""
    home = os.path.join(WORK, "home")
    tmp = os.path.join(WORK, "tmp")
    init = {"jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {"protocolVersion": "2024-11-05", "capabilities": {},
                       "clientInfo": {"name": "seam", "version": "0"}}}
    call = {"jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": {"name": "query",
                       "arguments": {"q": q, "cut": cut, "paths": paths}}}
    stdin = (json.dumps(init) + "\n" + json.dumps(call) + "\n").encode()
    out = subprocess.run(
        [BIN, "serve", "--mcp"], input=stdin, capture_output=True, check=True,
        env={"PATH": os.environ["PATH"], "HOME": home, "TMPDIR": tmp,
             "MIRROR_HOME": r},
        timeout=60,
    ).stdout.decode().splitlines()
    res = json.loads(out[1])["result"]
    if res["isError"]:
        return res["content"][0]["text"], None
    answer, receipt = (c["text"] for c in res["content"])
    return answer, receipt


def b3(data):
    p = subprocess.run(["b3sum", "--no-names"], input=data, capture_output=True,
                       check=True)
    return p.stdout.decode().split()[0]


def line(key, value):
    return f"{key:<12}{value}"


def get(gitdir, addr, kind):
    """One `get` from a store of loose objects, by S-d and W1: the body, or
    the fault word (`missing`, `re-hash`, `malformed`)."""
    p = loose(gitdir, addr)
    if not os.path.exists(p):
        return "missing", None
    try:
        raw = zlib.decompress(open(p, "rb").read())
    except zlib.error:
        return "re-hash", None
    if hashlib.sha256(raw).hexdigest() != addr:
        return "re-hash", None
    head, _, body = raw.partition(b"\0")
    if head.split(b" ")[0] != kind.encode():
        return "malformed", None
    return None, body


def entries(body):
    """A sha256 tree's entries: name -> (mode, address)."""
    out, i = {}, 0
    while i < len(body):
        sp = body.index(b" ", i)
        nul = body.index(b"\0", sp)
        out[body[sp + 1:nul].decode()] = (body[i:sp].decode(), body[nul + 1:nul + 33].hex())
        i = nul + 33
    return out


def pact_record(composed):
    """P(B, `query`): what `mirror pact eval` prints for a file named
    `query` holding B (Mara's R, mirror-050 addendum 07572dac759)."""
    d = os.path.join(WORK, "rec")
    os.makedirs(d, exist_ok=True)
    with open(os.path.join(d, "query"), "wb") as f:
        f.write(composed)
    return subprocess.run(
        [BIN, "pact", "eval", "query"], cwd=d, capture_output=True, timeout=60,
        env={"PATH": os.environ["PATH"], "HOME": os.path.join(WORK, "home")},
    ).stdout


def spec_receipt(gitdir, q, cut, paths, respell=()):
    """The receipt S-f says a wall writes (Mara's G0-G5 and R, mirror-050
    addendum 07572dac759), replayed over a store of loose objects by
    Seam's own reader: no git, no mirror code. `pact_record` is P."""
    assert all(a < b for a, b in zip(paths, paths[1:])), "G0: strictly increasing"
    out = [line("cut", cut), line("question", b3(q.encode()))]
    blobs_read = []
    fault, body = get(gitdir, cut, "commit")  # G1
    if fault is None and not body.startswith(b"tree "):
        fault = "malformed"
    out.append(line("read", f"{cut} commit" + (f" unreadable: {fault}" if fault else "")))
    if fault is None and paths:
        root = body[5:69].decode()
        trees = {}  # address -> entries, or None when faulted (G2: by address)

        def tree(addr):
            if addr not in trees:
                f, b = get(gitdir, addr, "tree")
                out.append(line("read", f"{addr} tree" + (f" unreadable: {f}" if f else "")))
                trees[addr] = None if f else entries(b)
            return trees[addr]

        wanted = []
        for p in paths:  # G2, G3, G4
            cur = tree(root)
            segs = p.split("/")
            for seg in segs[:-1]:
                if cur is None or seg not in cur or cur[seg][0] != "40000":
                    cur = None
                    break
                cur = tree(cur[seg][1])
            if cur is not None and segs[-1] in cur:
                mode, addr = cur[segs[-1]]
                if mode in ("100644", "100755"):
                    wanted.append((p, addr))
        for p, addr in wanted:  # G5: one line per path
            f, b = get(gitdir, addr, "blob")
            out.append(line("read", f"{addr} blob {quote(p)}" + (f" unreadable: {f}" if f else "")))
            if f is None:
                blobs_read.append(b)
    out += [line("selection", quote(p)) for p in paths]
    out.append(line("scope", str(len(paths))))
    composed = b"\n".join(blobs_read + [q.encode()])  # R
    rec = pact_record(composed)
    # §6.5 R2 (mirror reed/ship 7f720973): an argument prints in the spelling pact reads
    # back. The binary at dc2a2828 prints every sym bare (render_const drift), so where a
    # fixture's derived atoms hold a non-name sym, `respell` gives R2's line for the
    # binary's, written by hand from the fixture's typed facts.
    for bare, r2 in respell:
        assert rec.count(bare) == 1, (bare, rec)
        rec = rec.replace(bare, r2)
    out.append(line("record", b3(rec)))
    return unlines(out)


def export(r, name, edit=None):
    """The fixture as a bare repository of loose objects only."""
    dst = os.path.join(OUT, "fixtures", f"{name}.git")
    shutil.copytree(os.path.join(r, ".git"), dst)
    for junk in ("hooks", "logs", "info", "index", "description",
                 "COMMIT_EDITMSG", "ORIG_HEAD"):
        p = os.path.join(dst, junk)
        if os.path.isdir(p):
            shutil.rmtree(p)
        elif os.path.exists(p):
            os.remove(p)
    with open(os.path.join(dst, "config"), "w") as f:
        f.write("[core]\n\trepositoryformatversion = 1\n\tbare = true\n"
                "[extensions]\n\tobjectformat = sha256\n")
    assert not os.listdir(os.path.join(dst, "objects", "pack")), "loose only"
    if edit:
        edit(dst)
    for root, dirs, files in os.walk(dst):
        for d in dirs:
            os.chmod(os.path.join(root, d), 0o755)
        for f in files:
            os.chmod(os.path.join(root, f), 0o644)
    return dst


def loose(gitdir, addr):
    return os.path.join(gitdir, "objects", addr[:2], addr[2:])


def forge(addr, body):
    def edit(gitdir):
        p = loose(gitdir, addr)
        os.chmod(p, 0o644)
        with open(p, "wb") as f:
            f.write(zlib.compress(b"blob %d\0" % len(body) + body))
    return edit


def drop(addr):
    def edit(gitdir):
        os.remove(loose(gitdir, addr))
    return edit


VECTORS = []
DIFFS = []  # where the binary differs from S-f (the `-binary` vectors)


def vector(vid, case, fixture, q, cut, paths, receipt, answer, expect, note=None):
    d = os.path.join(OUT, vid)
    os.makedirs(d)
    call = [line("repo", fixture), line("q", quote(q)), line("cut", cut)]
    call += [line("path", quote(p)) for p in paths]
    with open(os.path.join(d, "call"), "w") as f:
        f.write("\n".join(call) + "\n")
    with open(os.path.join(d, "receipt"), "wb") as f:
        f.write(receipt.encode() if isinstance(receipt, str) else receipt)
    with open(os.path.join(d, "answer"), "w") as f:
        f.write(answer)
    exp = [line("case", case)] + expect
    if note:
        exp.append(line("note", note))
    with open(os.path.join(d, "expect"), "w") as f:
        f.write("\n".join(exp) + "\n")
    VECTORS.append((vid, case, expect[0].split()[-1]))


MATCH = [line("verdict", "True(Match)")]


def mismatch(honest, given):
    e, g = honest.split("\n")[:-1], given.split("\n")[:-1]
    for i in range(max(len(e), len(g))):
        a = e[i] if i < len(e) else None
        b = g[i] if i < len(g) else None
        if a != b:
            return [line("verdict", "True(Mismatch)"), line("where", f"line {i + 1}"),
                    line("expected", quote(a) if a is not None else "end"),
                    line("found", quote(b) if b is not None else "end")]
    raise AssertionError("no difference")


def maybe(reason):
    return [line("verdict", "Maybe"), line("reason", reason)]


def false(why):
    return [line("verdict", "False"), line("why", why)]


def lines(receipt):
    return receipt.split("\n")[:-1]


def unlines(ls):
    return "\n".join(ls) + "\n"


def main():
    if os.path.exists(OUT) and os.listdir(OUT):
        for e in os.listdir(OUT):
            if e not in ("generate.py", "README.md"):
                p = os.path.join(OUT, e)
                shutil.rmtree(p) if os.path.isdir(p) else os.remove(p)
    shutil.rmtree(WORK, ignore_errors=True)
    for d in ("home", "tmp", "repos"):
        os.makedirs(os.path.join(WORK, d))

    one = repo("one", {"a.pact-text": "fact ok(a)\nfact ok(b)\n"})
    nested = repo("nested", {
        "a.pact-text": "fact ok(a)\n",
        "d/b.pact-text": "fact ok(b)\n",
        "d/e/c.pact-text": "fact ok(c)\n",
        "z.pact-text": "fact ok(z)\n",
    }, links=[("lnk", "a.pact-text")], gitlinks=["sub"])
    wide = repo("wide", {
        "d/e/c.pact-text": "fact ok(c)\n",
        "d/h.pact-text": "fact ok(h)\n",
        "f/g.pact-text": "fact ok(g)\n",
    })
    c1 = repo("collide-1", {"a.pact-text": 'fact ok(sym "a, b", c)\n'})
    c2 = repo("collide-2", {"a.pact-text": 'fact ok(a, sym "b, c")\n'})
    tag = repo("tag", {"a.pact-text": "fact ok(a)\nfact ok(b)\n"})
    git(tag, "tag", "-a", "t", "-m", "t")

    cut1 = git(one, "rev-parse", "HEAD").strip()
    blob_a = git(one, "rev-parse", "HEAD:a.pact-text").strip()
    cutn = git(nested, "rev-parse", "HEAD").strip()
    blob_z = git(nested, "rev-parse", "HEAD:z.pact-text").strip()
    cutw = git(wide, "rev-parse", "HEAD").strip()
    cutc1 = git(c1, "rev-parse", "HEAD").strip()
    cutc2 = git(c2, "rev-parse", "HEAD").strip()
    cutt = git(tag, "rev-parse", "t").strip()
    assert git(tag, "rev-parse", "HEAD").strip() == cut1  # same bytes, same commit

    export(one, "one")
    export(nested, "nested")
    export(wide, "wide")
    export(c1, "collide-1")
    export(c2, "collide-2")
    export(tag, "tag")
    forged_body = b"fact ok(x)\n"
    export(one, "one-forged", forge(blob_a, forged_body))
    export(one, "one-absent", drop(blob_a))

    # The forged store, for the binary: the same edit on a working copy.
    forged = os.path.join(WORK, "repos", "one-forged")
    shutil.copytree(one, forged, symlinks=True)
    forge(blob_a, forged_body)(os.path.join(forged, ".git"))

    A = ["a.pact-text"]
    N = ["a.pact-text", "d/b.pact-text", "d/e/c.pact-text", "d/none.pact-text"]
    L = ["lnk", "lnk/x.pact-text", "sub/x.pact-text"]
    WD = ["d/e/c.pact-text", "d/h.pact-text", "f/g.pact-text"]

    # ── True(Match): the binary's own receipts over their own stores ──
    def honest(r, q, cut, paths):
        """Measured choices: the binary's receipt must equal S-f's."""
        ans, rec = serve(r, q, cut, paths)
        spec = spec_receipt(os.path.join(r, ".git"), q, cut, paths)
        if rec != spec:
            sys.exit(f"S-f and the binary disagree on a measured vector:\n{spec}\n{rec}")
        return ans, rec

    a1, r1 = honest(one, Q1, cut1, A)
    vector("m01-one-file", "match", "one", Q1, cut1, A, r1, a1, MATCH)
    an, rn = honest(nested, Q1, cutn, N)
    vector("m02-nested-each-tree-once", "match", "nested", Q1, cutn, N, rn, an, MATCH)
    a, r = honest(one, Q1, cut1, ["none.pact-text"])
    vector("m03-not-there", "match", "one", Q1, cut1, ["none.pact-text"], r, a, MATCH)
    a, r = honest(one, Q1, cut1, [])
    vector("m04-empty-selection", "match", "one", Q1, cut1, [], r, a, MATCH)
    a, r = honest(nested, Q1, cutn, L)
    vector("m05-link-and-gitlink", "match", "nested", Q1, cutn, L, r, a, MATCH)
    a, r = honest(nested, Q1, cutn, ["d"])
    vector("m06-tree-as-last-segment", "match", "nested", Q1, cutn, ["d"], r, a, MATCH)
    aw, rw = honest(wide, Q1, cutw, WD)
    vector("m07-trees-first-need-then-blobs", "match", "wide", Q1, cutw, WD, rw, aw, MATCH)

    scope_note = ("inputs only: the same receipt stands beside a different answer; "
                  "echo never reads the answer")
    other = unlines(lines(a1) + [line("true", "hop(zz)")])
    vector("m08-answer-differs-inputs-identical", "answer-level", "one", Q1, cut1, A,
           r1, other, MATCH, scope_note)
    # m09: the binary's receipts, recorded and never regenerated in place. Under §6.5 R2
    # (mirror 7f720973) their bare `hop(a, b, c)` record is refuted, so each is the broken
    # variant beside its m09-spec, as g09-binary is beside g09.
    ac1, rc1 = serve(c1, Q2, cutc1, A)
    ac2, rc2 = serve(c2, Q2, cutc2, A)
    assert lines(rc1)[-1] == lines(rc2)[-1], "the binary's record lines collide"
    assert ac1 != ac2
    bare = b"true        hop(a, b, c)\n"
    sc1 = spec_receipt(os.path.join(c1, ".git"), Q2, cutc1, A,
                       [(bare, b'true        hop(sym "a, b", c)\n')])
    sc2 = spec_receipt(os.path.join(c2, ".git"), Q2, cutc2, A,
                       [(bare, b'true        hop(a, sym "b, c")\n')])
    assert lines(sc1)[:-1] == lines(rc1)[:-1] and lines(sc2)[:-1] == lines(rc2)[:-1]
    assert lines(sc1)[-1] != lines(sc2)[-1], "under R2 the records differ (W4)"
    broken = ("the binary at dc2a2828 prints the sym bare, so two different facts give one "
              "record (not injective); superseded by §6.5 R2, mirror 7f720973. Recorded, "
              "never regenerated in place")
    vector("m09-record-collides-1", "answer-level", "collide-1", Q2, cutc1, A, rc1, ac1,
           mismatch(sc1, rc1), broken)
    vector("m09-record-collides-2", "answer-level", "collide-2", Q2, cutc2, A, rc2, ac2,
           mismatch(sc2, rc2), broken)
    spelled = ("§6.5 R2's record: each argument in the spelling pact reads back, so the two "
               "collide fixtures' records differ (W4)")
    vector("m09-spec-1", "answer-level", "collide-1", Q2, cutc1, A, sc1, ac1, MATCH, spelled)
    vector("m09-spec-2", "answer-level", "collide-2", Q2, cutc2, A, sc2, ac2, MATCH, spelled)

    af, rf = honest(forged, Q1, cut1, A)
    assert lines(rf)[4].endswith("unreadable: re-hash"), rf
    vector("m10-fault-re-hash", "fault-word", "one-forged", Q1, cut1, A, rf, af, MATCH)
    at, rt = honest(tag, Q1, cutt, A)
    assert lines(rt)[2].endswith("commit unreadable: malformed"), rt
    vector("m11-fault-malformed-tag-cut", "fault-word", "tag", Q1, cutt, A, rt, at, MATCH)
    missing = "f" * 64
    am, rm = honest(one, Q1, missing, A)
    assert lines(rm)[2].endswith("commit unreadable: missing"), rm
    vector("m12-fault-missing-cut", "fault-word", "one", Q1, missing, A, rm, am, MATCH)

    # ── True(Mismatch): one hand mutation each, with its witness ──
    ln = lines(rn)
    reads = [i for i, l in enumerate(ln) if l.startswith("read ")]
    sw = list(ln)
    sw[reads[2]], sw[reads[3]] = sw[reads[3]], sw[reads[2]]
    vector("x01-read-order", "read-order", "nested", Q1, cutn, N, unlines(sw), an,
           mismatch(rn, unlines(sw)))
    lw = lines(rw)
    # lw: cut, question, commit, root, d, d/e, f, c, h, g, ...
    bfs = lw[:5] + [lw[6], lw[5]] + lw[7:]
    vector("x01b-read-order-breadth-first", "read-order", "wide", Q1, cutw, WD,
           unlines(bfs), aw, mismatch(rw, unlines(bfs)),
           "trees level by level is not the get order (comma G)")
    chain = lw[:6] + [lw[7], lw[8], lw[6], lw[9]] + lw[10:]
    vector("x01c-read-order-per-path-chain", "read-order", "wide", Q1, cutw, WD,
           unlines(chain), aw, mismatch(rw, unlines(chain)),
           "each path's blob before the next path's trees is not the get order (comma G)")
    ex = list(ln)
    ex.insert(reads[-1] + 1, line("read", f"{blob_z} blob {quote('z.pact-text')}"))
    vector("x02-extra-read", "extra-read", "nested", Q1, cutn, N, unlines(ex), an,
           mismatch(rn, unlines(ex)))
    ms = [l for i, l in enumerate(ln) if i != reads[-1]]
    vector("x03-missing-read", "missing-read", "nested", Q1, cutn, N, unlines(ms), an,
           mismatch(rn, unlines(ms)))
    lt = lines(rt)
    lt[2] = lt[2].removesuffix(" unreadable: malformed")
    vector("x04-fault-word-dropped", "fault-word", "tag", Q1, cutt, A, unlines(lt), at,
           mismatch(rt, unlines(lt)),
           "the object at the cut re-hashes and is a tag: malformed is content, not store")
    l1 = lines(r1)
    fa = list(l1)
    fa[4] = fa[4] + " unreadable: malformed"
    vector("x05-fault-word-added", "fault-word", "one", Q1, cut1, A, unlines(fa), a1,
           mismatch(r1, unlines(fa)),
           "the blob re-hashes and is a blob: malformed is content, not store")

    def flip(h):
        return h[:-1] + ("0" if h[-1] != "0" else "1")

    bq = list(l1)
    bq[1] = line("question", flip(bq[1].split()[1]))
    vector("x06-bad-question-hash", "question-hash", "one", Q1, cut1, A, unlines(bq), a1,
           mismatch(r1, unlines(bq)))
    br = list(l1)
    br[-1] = line("record", flip(br[-1].split()[1]))
    vector("x07-bad-record-hash", "record-hash", "one", Q1, cut1, A, unlines(br), a1,
           mismatch(r1, unlines(br)))
    bs = [line("selection", quote("b.pact-text")) if l.startswith("selection ") else l
          for l in l1]
    vector("x08-selection-not-the-call", "selection", "one", Q1, cut1, A, unlines(bs), a1,
           mismatch(r1, unlines(bs)))
    bc = [line("scope", "2") if l.startswith("scope ") else l for l in l1]
    vector("x09-scope-not-the-count", "scope", "one", Q1, cut1, A, unlines(bc), a1,
           mismatch(r1, unlines(bc)))

    # ── Maybe: a check that can't reach (a gap in echo's own store) ──
    vector("y01-unrecorded-read", "unrecorded-read", "one-absent", Q1, cut1, A, r1, a1,
           maybe(f"absent {blob_a}"),
           "the receipt's blob is not in echo's store: absence is a gap, not a refutation")
    vector("y02-fault-claimed-store-intact", "store-local", "one", Q1, cut1, A, rf, af,
           maybe(f"store-local {blob_a}"),
           "the receipt says re-hash; echo's object re-hashes: the wall's store can't be refuted")
    vector("y03-fault-in-echo-store", "store-local", "one-forged", Q1, cut1, A, r1, a1,
           maybe(f"store-local {blob_a}"),
           "echo's object fails re-hash; the receipt read it whole: echo's store is the gap")

    # ── False: the receipt can't be read (W4, not canonical) ──
    def bad(vid, why, data):
        vector(vid, "non-canonical", "one", Q1, cut1, A, data, a1, false(why))

    raw = r1
    bad("f01-key-padding", "a key not padded to 12 columns",
        raw.replace("question    ", "question   ", 1))
    bad("f02-uppercase-hex", "an address in uppercase hex",
        unlines([l1[0], line("question", l1[1].split()[1].upper())] + l1[2:]))
    bad("f03-unknown-key", "a key S-f doesn't have",
        unlines(l1[:2] + [line("reader", "seam")] + l1[2:]))
    bad("f04-trailing-space", "a trailing space", unlines(l1[:-1] + [l1[-1] + " "]))
    bad("f05-crlf", "CRLF line ends", raw.replace("\n", "\r\n"))
    bad("f06-no-final-lf", "no LF after the last line", raw[:-1])
    bad("f07-path-unquoted", "a blob path not quoted",
        raw.replace(quote("a.pact-text"), "a.pact-text", 1))
    sel = [l for l in l1 if l.startswith("selection ")]
    rest = [l for l in l1 if not l.startswith("selection ")]
    bad("f08-kinds-out-of-order", "selection before the read lines",
        unlines(rest[:2] + sel + rest[2:]))
    bad("f09-empty", "no bytes", "")
    bad("f10-two-cuts", "two cut lines", unlines([l1[0]] + l1))
    bad("f11-short-hash", "a 63-hex record",
        unlines(l1[:-1] + [line("record", l1[-1].split()[1][:-1])]))
    bad("f12-scope-leading-zero", "a count with a leading zero",
        unlines([line("scope", "01") if l.startswith("scope ") else l for l in l1]))
    bad("f13-unknown-fault-word", "a fault word outside missing, re-hash, malformed",
        unlines(l1[:4] + [l1[4] + " unreadable: gone"] + l1[5:]))
    bad("f14-raw-control-in-path", "a raw TAB inside a quoted path",
        raw.replace(quote("a.pact-text"), quote("a\t.pact-text")))
    bad("f15-not-utf8", "bytes that aren't UTF-8", raw.encode()[:-1] + b"\xff\n")

    # ── Mara's chosen-not-measured cases (mirror-050 addendum 07572dac759) ──
    # S-f decides; the binary is measured against it. Where they differ, the
    # binary's receipt is the broken variant `<id>-binary`, a Mismatch.
    def variant(src, name, edit):
        export(src, name, edit)
        w = os.path.join(WORK, "repos", name)
        shutil.copytree(src, w, symlinks=True)
        edit(os.path.join(w, ".git"))
        return w

    def judged(vid, case, fixture, r, q, cut, paths, note):
        ans, rec = serve(r, q, cut, paths)
        spec = spec_receipt(os.path.join(r, ".git"), q, cut, paths)
        vector(vid, case, fixture, q, cut, paths, spec, ans, MATCH, note)
        if rec != spec:
            vector(vid + "-binary", case, fixture, q, cut, paths, rec, ans,
                   mismatch(spec, rec), "the binary at dc2a2828 differs from S-f here")
            DIFFS.append(vid)
        return spec

    shapes = repo("shapes", {
        "a.pact-text": "fact ok(a)\n",
        "b.pact-text": "fact ok(a)\n",
        "d1/x.pact-text": "fact ok(x)\n",
        "d2/x.pact-text": "fact ok(x)\n",
        "a-b/x.pact-text": "fact ok(p)\n",
        "a/y.pact-text": "fact ok(q)\n",
        "f.pact-text": "fact ok(f)\n",
    }, links=[("lnk", "a.pact-text")], gitlinks=["sub"])
    cuts = git(shapes, "rev-parse", "HEAD").strip()
    export(shapes, "shapes")
    tree_d = git(nested, "rev-parse", "HEAD:d").strip()
    tforged = variant(nested, "nested-tree-forged", forge(tree_d, b"not a tree\n"))
    tabsent = variant(nested, "nested-tree-absent", drop(tree_d))
    # A root tree whose `dir` entry says tree (40000) but names a blob.
    bad = repo("tree-malformed", {"a.pact-text": "fact ok(a)\n"})
    blob_m = git(bad, "rev-parse", "HEAD:a.pact-text").strip()
    raw = (b"100644 a.pact-text\0" + bytes.fromhex(blob_m)
           + b"40000 dir\0" + bytes.fromhex(blob_m))
    root_m = subprocess.run(
        ["git", "-C", bad, "hash-object", "-t", "tree", "--literally", "-w", "--stdin"],
        env=GIT_ENV, input=raw, capture_output=True, check=True).stdout.decode().strip()
    cutm = git(bad, "commit-tree", root_m, "-m", "c").strip()
    git(bad, "update-ref", "refs/heads/trunk", cutm)
    export(bad, "tree-malformed")
    NT = ["a.pact-text", "d/b.pact-text", "d/e/c.pact-text"]

    # 1. G0: a repeated path is refused; a receipt naming one can't be canonical.
    ans, rec = serve(shapes, Q1, cuts, ["a.pact-text", "a.pact-text"])
    base = spec_receipt(os.path.join(shapes, ".git"), Q1, cuts, ["a.pact-text"])
    lb = lines(base)
    dup = lb[:-3] + [lb[-3], lb[-3], line("scope", "2"), lb[-1]]
    vector("g01-repeated-path", "repeated-path", "shapes", Q1, cuts, ["a.pact-text"] * 2,
           unlines(dup), ans, false("selection not strictly increasing (G0)"),
           "the call is refused, nothing is read; the binary refuses it (MEASURED)"
           if rec is None else "the binary answered a repeated path")
    if rec is not None:
        vector("g01-repeated-path-binary", "repeated-path", "shapes", Q1, cuts,
               ["a.pact-text"] * 2, rec, ans, false("G0: a repeated path is refused"))
        DIFFS.append("g01")
    # 2. G3: an intermediate blob, link and gitlink; a faulted tree.
    judged("g02-intermediate-not-a-tree", "intermediate", "shapes", shapes, Q1, cuts,
           ["f.pact-text/z", "lnk/z", "sub/z"],
           "a blob, a link and a gitlink on the way end the walk: root tree only")
    judged("g03-tree-fault-re-hash", "tree-fault", "nested-tree-forged", tforged, Q1, cutn,
           NT, "d's tree fails re-hash: its line carries the word, nothing under it is read")
    judged("g04-tree-fault-missing", "tree-fault", "nested-tree-absent", tabsent, Q1, cutn,
           NT, "d's tree is missing: its line carries the word, nothing under it is read")
    judged("g05-tree-fault-malformed", "tree-fault", "tree-malformed", bad, Q1, cutm,
           ["a.pact-text", "dir/x.pact-text"],
           "the entry says tree, the object is a blob: malformed")
    # 3. G5 and R: two paths, one blob address: two lines, B holds it twice.
    s = judged("g06-two-paths-one-blob", "same-blob", "shapes", shapes, Q1, cuts,
               ["a.pact-text", "b.pact-text"], "one line per path; B holds the blob twice")
    ls_ = lines(s)
    body = b"fact ok(a)\n"
    once = [l for l in ls_ if not l.endswith('blob "b.pact-text"')]
    once[-1] = line("record", b3(pact_record(body + b"\n" + Q1.encode())))
    vector("g06x-one-line-per-address", "same-blob", "shapes", Q1, cuts,
           ["a.pact-text", "b.pact-text"], unlines(once), "", mismatch(s, unlines(once)),
           "reading (b), one line per address, is not S-f's G5")
    # 4. G2: one tree address under two directories is one line.
    s = judged("g07-one-tree-two-dirs", "same-tree", "shapes", shapes, Q1, cuts,
               ["d1/x.pact-text", "d2/x.pact-text"], "d1 and d2 are one tree: one line")
    lt2 = lines(s)
    ti = [i for i, l in enumerate(lt2) if l.endswith(" tree")][-1]
    twice = lt2[:ti + 1] + [lt2[ti]] + lt2[ti + 1:]
    vector("g07x-tree-per-directory", "same-tree", "shapes", Q1, cuts,
           ["d1/x.pact-text", "d2/x.pact-text"], unlines(twice), "",
           mismatch(s, unlines(twice)), "trees are de-duplicated by address (G2)")
    # Mara's order case: first-need in selection order is not a sort of prefixes.
    s = judged("g08-order-not-a-sort", "read-order", "shapes", shapes, Q1, cuts,
               ["a-b/x.pact-text", "a/y.pact-text"], "root, a-b, a: '-' sorts before '/'")
    lo = lines(s)
    srt = lo[:4] + [lo[5], lo[4]] + lo[6:]
    vector("g08x-prefixes-sorted", "read-order", "shapes", Q1, cuts,
           ["a-b/x.pact-text", "a/y.pact-text"], unlines(srt), "", mismatch(s, unlines(srt)),
           "a bytewise sort of the prefixes (root, a, a-b) is not G2")
    # Mara's (c) (mirror-050 second addendum, identity e9b7b7e4f20): a tree
    # entry whose mode is none of S-d's five makes its path `maybe (mode)`,
    # with nothing fetched and no read line; the tree isn't malformed.
    odd = repo("mode-odd", {"a.pact-text": "fact ok(a)\n", "d/x.pact-text": "fact ok(x)\n"})
    blob_o = git(odd, "rev-parse", "HEAD:a.pact-text").strip()
    tree_o = git(odd, "rev-parse", "HEAD:d").strip()
    raw = (b"100644 a.pact-text\0" + bytes.fromhex(blob_o)
           + b"40755 d\0" + bytes.fromhex(tree_o)
           + b"100664 odd.pact-text\0" + bytes.fromhex(blob_o))
    root_o = subprocess.run(
        ["git", "-C", odd, "hash-object", "-t", "tree", "--literally", "-w", "--stdin"],
        env=GIT_ENV, input=raw, capture_output=True, check=True).stdout.decode().strip()
    cuto = git(odd, "commit-tree", root_o, "-m", "c").strip()
    git(odd, "update-ref", "refs/heads/trunk", cuto)
    export(odd, "mode-odd")
    judged("g09-unknown-entry-mode", "entry-mode", "mode-odd", odd, Q1, cuto,
           ["a.pact-text", "d/x.pact-text", "odd.pact-text"],
           "modes 40755 (on the way) and 100664 (last): each path maybe (mode), "
           "nothing fetched, no read line; the root tree isn't malformed")

    with open(os.path.join(OUT, "DIFFS"), "w") as f:
        f.write("".join(d + "\n" for d in DIFFS) or "none\n")

    with open(os.path.join(OUT, "INDEX"), "w") as f:
        for vid, case, verdict in VECTORS:
            f.write(f"{vid:<40}{case:<16}{verdict}\n")


main()
