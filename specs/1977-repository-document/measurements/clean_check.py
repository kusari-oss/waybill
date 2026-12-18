#!/usr/bin/env python3
"""Spec 1977 (research R1, R2): the index-free clean check, measured.

Tracked files: `ls-tree -r -z --full-tree HEAD` lists HEAD's entries;
`hash-object --no-filters --stdin-paths` hashes the working-tree files; a
blob whose hash differs, a missing file, a symlink whose target differs, or
a changed executable bit is a modification. A gitlink is checked by
comparing the submodule's HEAD with the pinned commit and recursing.

Untracked files: the working tree is walked (not `.git`, not gitlink
directories). A directory holding no tracked path is asked about whole; an
ignored one is not entered. Candidates go to `check-ignore --no-index
--stdin -z`; any it does not report as ignored is untracked.

Neither command loads the index (git_status_safety.txt). `--oracle` also
runs `git status --porcelain` -- only safe because the checkouts measured
here are trusted -- and prints whether the two verdicts agree.

Usage: python3 -I -B clean_check.py [--oracle] <checkout>
"""
import os
import stat
import subprocess
import sys
import time

H = ["-c", "core.fsmonitor=false", "-c", "core.hooksPath=/dev/null", "--no-pager"]
ENV = dict(os.environ, GIT_TERMINAL_PROMPT="0", GIT_OPTIONAL_LOCKS="0")


def git(repo, *args, stdin=None):
    return subprocess.run(["git", "-C", repo, *H, *args], input=stdin, capture_output=True, env=ENV).stdout


def check(repo, findings):
    tree = git(repo, "ls-tree", "-r", "-z", "--full-tree", "HEAD").split(b"\0")
    blobs, links, gitlinks, tracked = [], [], [], set()
    for rec in tree:
        if not rec:
            continue
        meta, path = rec.split(b"\t", 1)
        mode, kind, oid = meta.split(b" ")
        tracked.add(path)
        if kind == b"commit":
            gitlinks.append((oid.decode(), path.decode()))
        elif mode == b"120000":
            links.append((oid, path))
        else:
            blobs.append((mode, oid, path))
    present = [b for b in blobs if os.path.lexists(os.path.join(repo, os.fsdecode(b[2])))]
    for _, _, p in blobs:
        if not os.path.lexists(os.path.join(repo, os.fsdecode(p))):
            findings.append(("deleted", repo, p))
    hashed = git(repo, "hash-object", "--no-filters", "--stdin-paths",
                 stdin=b"\n".join(p for _, _, p in present) + b"\n").split(b"\n")
    for (mode, oid, p), h in zip(present, hashed):
        full = os.path.join(repo, os.fsdecode(p))
        if os.path.islink(full):
            findings.append(("type-changed", repo, p))
        elif h != oid:
            findings.append(("modified", repo, p))
        elif (mode == b"100755") != bool(os.stat(full).st_mode & stat.S_IXUSR):
            findings.append(("mode-changed", repo, p))
    for oid, p in links:
        full = os.path.join(repo, os.fsdecode(p))
        target = os.readlink(full).encode() if os.path.islink(full) else None
        blob = git(repo, "cat-file", "blob", oid.decode())
        if target != blob:
            findings.append(("symlink-changed", repo, p))
    dirs_with_tracked = {b""}
    for p in tracked:
        parts = p.split(b"/")
        for i in range(1, len(parts)):
            dirs_with_tracked.add(b"/".join(parts[:i]))
    gitlink_dirs = {p.encode() for _, p in gitlinks}
    candidates = []
    stack = [b""]
    while stack:
        d = stack.pop()
        full = os.path.join(repo, os.fsdecode(d)) if d else repo
        for name in sorted(os.listdir(full)):
            n = os.fsencode(name)
            rel = d + b"/" + n if d else n
            if rel == b".git" or rel in gitlink_dirs:
                continue
            fp = os.path.join(repo, os.fsdecode(rel))
            if os.path.isdir(fp) and not os.path.islink(fp):
                if rel in dirs_with_tracked:
                    stack.append(rel)
                else:
                    candidates.append(rel + b"/")
            elif rel not in tracked:
                candidates.append(rel)
    while candidates:
        ignored = set(git(repo, "check-ignore", "--no-index", "--stdin", "-z",
                          stdin=b"\0".join(candidates) + b"\0").split(b"\0"))
        nxt = []
        for c in candidates:
            if c in ignored:
                continue
            if c.endswith(b"/"):
                d = c[:-1]
                for name in sorted(os.listdir(os.path.join(repo, os.fsdecode(d)))):
                    rel = d + b"/" + os.fsencode(name)
                    fp = os.path.join(repo, os.fsdecode(rel))
                    nxt.append(rel + b"/" if os.path.isdir(fp) and not os.path.islink(fp) else rel)
            else:
                findings.append(("untracked", repo, c))
        candidates = nxt
    for pinned, p in gitlinks:
        sub = os.path.join(repo, p)
        if not os.path.exists(os.path.join(sub, ".git")):
            continue
        head = git(sub, "rev-parse", "HEAD").strip().decode()
        if head != pinned:
            findings.append(("submodule-commit", repo, p.encode()))
        check(sub, findings)


def main():
    args = sys.argv[1:]
    oracle = args[0] == "--oracle"
    repo = args[-1]
    t0 = time.time()
    findings = []
    check(repo, findings)
    dt = time.time() - t0
    print(f"index-free: {'clean' if not findings else 'modified'} in {dt:.3f}s; {len(findings)} finding(s)")
    for kind, r, p in findings[:8]:
        print(f"   {kind}: {os.path.relpath(r, repo)}/{os.fsdecode(p)}")
    if oracle:
        status = subprocess.run(["git", "-C", repo, "status", "--porcelain"], capture_output=True).stdout
        verdict = "clean" if not status.strip() else "modified"
        print(f"oracle git status: {verdict}; agree={verdict == ('clean' if not findings else 'modified')}")


if __name__ == "__main__":
    main()
