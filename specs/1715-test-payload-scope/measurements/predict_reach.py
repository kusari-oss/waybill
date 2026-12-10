"""Spec 1715: a prediction, not a measurement.

Applies contracts/naming-rule.md to the probe's output (`probe_1715`, one row
per binary: path, the tree file names its string region names with how, and
its compiled-source directory segments) and prints which files the rule
would scope, which runtime evidence would hold, and which neighbours no rule
reaches. The scan itself is the measurement; this script predicts it.

Rule, as specified:
  - a name counts as a whole string (W) or a path string's last segment (P);
  - the named file lies in the namer's own directory, unless that
    directory's own name is an install-layout name, or in a directory with
    a segment that is one of the namer's compiled-source segments, minus
    install-layout and build-tree names;
  - namers are test-scoped binaries; a file reached becomes one (closure);
  - a file a runtime binary names under the same rule stays runtime (FR-004).

Usage: python3 -I -B predict_reach.py <test-probe.tsv> <runtime-probe.tsv> <all-binary-paths.txt> [out.tsv]
"""
import collections, os, sys

LAYOUT = {"bin", "sbin", "lib", "lib32", "lib64", "libexec", "include", "share", "etc", "var"}
BUILD_TREE = {"src", "build", "test", "tests"}

test_tsv, runtime_tsv, all_txt = sys.argv[1:4]
out = sys.argv[4] if len(sys.argv) > 4 else None
by_name = collections.defaultdict(set)
for p in (l.strip() for l in open(all_txt)):
    if p:
        by_name[p.rsplit("/", 1)[-1]].add(p)

def load(f):
    d = {}
    for line in list(open(f))[1:]:
        prog, named, segs = line.rstrip("\n").split("\t")[:3]
        if named == "NOSCAN":
            continue
        names = [n for n, k in (x.rsplit(":", 1) for x in named.split(",") if x) if k in ("W", "P")]
        d[prog] = (names, {s for s in segs.split(",") if s})
    return d

test, runtime = load(test_tsv), load(runtime_tsv)
info = {**runtime, **test}

def reach(prog):
    names, segs = info.get(prog, ([], set()))
    pdir, got = os.path.dirname(prog), {}
    for n in names:
        for t in by_name[n]:
            if t == prog:
                continue
            tdir = os.path.dirname(t)
            if tdir == pdir:
                if tdir.split("/")[-1] not in LAYOUT:
                    got[t] = "same-directory"
            else:
                hit = (set(tdir.split("/")) & segs) - LAYOUT - BUILD_TREE
                if hit:
                    got[t] = "source-segment:" + ",".join(sorted(hit))
    return got

def reach_from(namers, blocked):
    """Everything the namers reach, never entering a blocked file."""
    got, frontier = {}, list(namers)
    while frontier:
        nxt = []
        for p in frontier:
            for t, how in reach(p).items():
                if t in namers or t in got or t in blocked:
                    continue
                got[t] = (how, p)
                nxt.append(t)
        frontier = nxt
    return got

# Runtime evidence counts only from files that stay runtime whatever happens,
# so a helper cycle is not held by its own members (contracts/naming-rule.md).
blocked, held = set(), {}
while True:
    why = reach_from(set(test), blocked)
    stays_runtime = set(runtime) - set(why)
    new_held = {}
    for r in stays_runtime:
        for t in reach(r):
            if t in why:
                new_held.setdefault(t, r)
    if not new_held:
        break
    held.update(new_held)
    blocked |= set(new_held)
scoped = set(test) | set(why)
blocked = held
dirs = {os.path.dirname(t) for t in why}
all_paths = {p for s in by_name.values() for p in s}
not_named = sorted(p for p in all_paths if os.path.dirname(p) in dirs and p not in scoped)
grp = lambda p: "/".join(p.split("/")[:2])
print("reached:", len(why), sorted(collections.Counter(grp(t) for t in why).items()))
print("held runtime by a runtime namer:", len(blocked), sorted(blocked.items())[:10])
print("not named, beside reached files:", len(not_named))
for p in not_named:
    print("   ", p)
if out:
    with open(out, "w") as f:
        for t in sorted(why):
            f.write(f"{t}\t{why[t][0]}\t{why[t][1]}\n")
