#!/usr/bin/env python3
"""echo's receipt vectors (prism-036), written by Seam from mirror's S-f.

Usage (stdlib only; b3sum on PATH for the question cross-check):
  nix shell nixpkgs#b3sum -c python3 -I generate.py <mirror-bin> <out-dir> <work-dir>

The fixtures are built here, the merged binary answers each call over
them, and its receipt is kept byte for byte. Every other receipt is one
hand mutation of a kept one. Before a receipt is kept, it is checked
against Seam's own reading of S-d/S-f (the walk below, from git's own
listing, and BLAKE3(q) by b3sum); a disagreement stops the run.
"""
import os
import shutil
import subprocess
import sys
import zlib
import json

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
    assert res["isError"] is False, res
    answer, receipt = (c["text"] for c in res["content"])
    return answer, receipt


def b3(data):
    p = subprocess.run(["b3sum", "--no-names"], input=data, capture_output=True,
                       check=True)
    return p.stdout.decode().split()[0]


def line(key, value):
    return f"{key:<12}{value}"


def my_reads(r, cut, paths):
    """Seam's reading of the get order (README, comma G), from git's own
    listing: the commit; with any path, its tree; then the trees on the
    way to each path's last segment, walking the paths in selection order,
    each tree once; then, in selection order, the blob of each path whose
    last entry is a regular file. A link, a gitlink, a tree or a missing
    entry is never fetched. Honest objects only (no faults)."""
    tree = git(r, "rev-parse", f"{cut}^{{tree}}").strip()
    reads = [line("read", f"{cut} commit")]
    if not paths:
        return reads
    reads.append(line("read", f"{tree} tree"))
    blobs = []
    seen = {tree}
    for p in paths:
        cur = tree
        segs = p.split("/")
        for i, seg in enumerate(segs):
            entries = {}
            for ent in git(r, "ls-tree", cur).splitlines():
                meta, name = ent.split("\t", 1)
                mode, kind, addr = meta.split()
                entries[name] = (mode, kind, addr)
            if seg not in entries:
                break
            mode, kind, addr = entries[seg]
            last = i == len(segs) - 1
            if kind == "tree" and not last:
                if addr not in seen:
                    reads.append(line("read", f"{addr} tree"))
                    seen.add(addr)
                cur = addr
                continue
            if kind == "blob" and mode in ("100644", "100755") and last:
                blobs.append(line("read", f"{addr} blob {quote(p)}"))
            break
    return reads + blobs


def check_mine(r, q, cut, paths, receipt):
    """The second route: the kept receipt agrees with Seam's reading."""
    want = [line("cut", cut), line("question", b3(q.encode()))]
    want += my_reads(r, cut, paths)
    want += [line("selection", quote(p)) for p in paths]
    want += [line("scope", str(len(paths)))]
    got = receipt.split("\n")
    assert receipt.endswith("\n"), receipt
    got = got[:-1]
    assert got[-1].startswith("record      "), got
    if got[:-1] != want:
        sys.exit(f"Seam's reading disagrees with the binary:\nmine {want}\nbin  {got}")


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
    def honest(r, q, cut, paths, check=True):
        ans, rec = serve(r, q, cut, paths)
        if check:
            check_mine(r, q, cut, paths, rec)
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
    ac1, rc1 = honest(c1, Q2, cutc1, A)
    ac2, rc2 = honest(c2, Q2, cutc2, A)
    assert lines(rc1)[-1] == lines(rc2)[-1], "the record lines were to collide"
    assert ac1 != ac2
    coll = ("record collides with the other collide vector while the answers differ: "
            "pact's record text is not injective; the reads tell them apart")
    vector("m09-record-collides-1", "answer-level", "collide-1", Q2, cutc1, A, rc1, ac1,
           MATCH, coll)
    vector("m09-record-collides-2", "answer-level", "collide-2", Q2, cutc2, A, rc2, ac2,
           MATCH, coll)

    af, rf = serve(forged, Q1, cut1, A)
    assert lines(rf)[4].endswith("unreadable: re-hash"), rf
    vector("m10-fault-re-hash", "fault-word", "one-forged", Q1, cut1, A, rf, af, MATCH)
    at, rt = serve(tag, Q1, cutt, A)
    assert lines(rt)[2].endswith("commit unreadable: malformed"), rt
    vector("m11-fault-malformed-tag-cut", "fault-word", "tag", Q1, cutt, A, rt, at, MATCH)
    missing = "f" * 64
    am, rm = serve(one, Q1, missing, A)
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

    with open(os.path.join(OUT, "INDEX"), "w") as f:
        for vid, case, verdict in VECTORS:
            f.write(f"{vid:<40}{case:<16}{verdict}\n")


main()
