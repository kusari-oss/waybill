"""Replay merged PRs against the measured test map (spec 2022 measurement).

Inputs beside this script: out/<file>.tsv (run_all.sh), it-times.tsv.gz (one
timed gate run), prs.tsv and pr-files.tsv.gz. Usage: python3 -I replay.py <map commit>

For each PR (merge commit M, base M^1): which `it` test files would a
change-scoped gate have run, and what share of the suite's test time is that?
"""
import collections, glob, gzip, os, re, subprocess, sys
D = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, D)
import fnspans
REPO = subprocess.run(['git', '-C', D, 'rev-parse', '--show-toplevel'], capture_output=True, text=True).stdout.strip()
HEAD = sys.argv[1]  # commit the map was measured at

def git(*a):
    return subprocess.run(['git', '-C', REPO, *a], capture_output=True, text=True).stdout

# test time per file, from the timed full run
tt = collections.Counter()
for l in gzip.open(os.path.join(D, 'it-times.tsv.gz'), 'rt'):
    t, name = l.rstrip('\n').split('\t'); tt[name.split('::')[0]] += float(t)
TOTAL = sum(tt.values())

# map: (path, ident) -> test files; path -> test files
by_fn, by_path = collections.defaultdict(set), collections.defaultdict(set)
spans_head = {}
for f in glob.glob(os.path.join(D, 'out', '*.tsv')):
    mod = os.path.basename(f)[:-4]
    for l in open(f):
        path, a, b, _ = l.rstrip('\n').split('\t', 3)
        if path not in spans_head:
            spans_head[path] = fnspans.spans(git('show', f'{HEAD}:{path}'))
        e = fnspans.enclosing(spans_head[path], int(a))
        by_path[path].add(mod)
        if e: by_fn[(path, e[0])].add(mod)
MODS = set(tt)

ALL = re.compile(r'^(waybill-cli/tests/common/mod\.rs|Cargo\.(toml|lock)$|[^/]+/Cargo\.toml$|.*build\.rs$|\.cargo/|rust-toolchain\.toml$)')
NONE = re.compile(r'^(docs/|specs/|\.github/|scripts/|README|CHANGELOG|CLAUDE\.md|\.specify/|.*\.md$)')

def hunks(base, m, path):
    """Old-side line ranges a diff changes (an insertion counts as the line before it)."""
    out = []
    for l in git('diff', '-U0', base, m, '--', path).split('\n'):
        mm = re.match(r'@@ -(\d+)(?:,(\d+))? \+', l)
        if mm:
            a, n = int(mm.group(1)), int(mm.group(2) or 1)
            out.append((max(a, 1), max(a + n - 1, a)))
    return out

rows = []
nomap = [0]
for l in gzip.open(os.path.join(D, 'pr-files.tsv.gz'), 'rt'):
    num, when, nfiles, files, title = l.rstrip('\n').split('\t', 4)
    sha = [x for x in open(os.path.join(D, 'prs.tsv')) if x.startswith(num + '\t')][0].split('\t')[2]
    base = sha + '^1'
    sel, why_all, unmapped = set(), None, []
    contrib = []
    for p in files.split(','):
        if ALL.match(p):
            why_all = p; break
        if NONE.match(p):
            continue
        if p == 'waybill-cli/tests/it.rs':
            d = git('diff', '-U0', base, sha, '--', p).split('\n')
            body = [x for x in d if x[:1] and x[:1] in '+-' and not x.startswith(('+++', '---'))]
            mods = [re.match(r'^[+-]mod ([a-z0-9_]+);$', x) for x in body]
            if all(mods):
                sel |= {m.group(1) for m in mods}; continue
            why_all = p + ' (not only mod lines)'; break
        mh = re.match(r'^waybill-cli/tests/(common|corpus_harness_195)/(.+)\.rs$', p)
        if mh:
            helper = mh.group(2).replace('/mod', '').replace('/', '::')
            pat = f'{mh.group(1)}::{helper}' if mh.group(1) == 'common' else 'corpus_harness_195'
            out = git('grep', '-l', pat, sha, '--', 'waybill-cli/tests/*.rs')
            hit = {re.sub(r'^.*tests/|\.rs$', '', x) for x in out.split('\n') if x} & MODS
            sel |= hit
            if not hit: unmapped.append(p)
            continue
        if p.startswith('waybill-cli/tests/corpus_harness_195/'):
            out = git('grep', '-l', 'corpus_harness_195', sha, '--', 'waybill-cli/tests/*.rs')
            sel |= {re.sub(r'^.*tests/|\.rs$', '', x) for x in out.split('\n') if x} & MODS
            continue
        mt = re.match(r'^waybill-cli/tests/([a-z0-9_]+)\.rs$', p)
        if mt:
            sel.add(mt.group(1)); continue
        mf = re.match(r'^waybill-cli/tests/fixtures/([^/]+)/', p)
        if mf:
            d = mf.group(1)
            hit = {x for x in MODS if x == d or x.startswith(d) or d.startswith(x)}
            if not hit:
                out = git('grep', '-l', f'fixtures/{d}', sha, '--', 'waybill-cli/tests/*.rs')
                hit = {re.sub(r'^.*tests/|\.rs$', '', x) for x in out.split('\n') if x} & MODS
            sel |= hit or set(); 
            if not hit: unmapped.append(p)
            continue
        if not p.endswith('.rs'):
            unmapped.append(p); continue
        src = git('show', f'{base}:{p}')
        if not src:  # new file: its callers' changes select its tests
            continue
        sp = fnspans.spans(src)
        lines = src.split('\n')
        testmods = fnspans.test_mod_spans(src)
        def inert(ln):
            t = lines[ln - 1].strip() if 0 < ln <= len(lines) else ''
            return (not t or t.startswith('//') or t.startswith('use ') or t.startswith('pub use ')
                    or any(a <= ln <= b for a, b in testmods))
        for a, b in hunks(base, sha, p):
            live = [ln for ln in range(a, b + 1) if not inert(ln)]
            names = {e[0] for ln in live for e in [fnspans.enclosing(sp, ln)] if e}
            outside = any(fnspans.enclosing(sp, ln) is None for ln in live)
            for n in names:
                hit = by_fn.get((p, n))
                if hit is None:
                    nomap[0] += 1; continue
                h = hit
                sel |= h; contrib.append((len(h), f'{p.split("/src/")[-1]}::{n}' + ('' if hit is not None else ' (fn not in map: whole file)')))
            if outside:
                h = by_path.get(p, set()); sel |= h; contrib.append((len(h), f'{p.split("/src/")[-1]} outside any fn'))
    if why_all:
        share, sel_n = 1.0, len(MODS)
    else:
        sel &= MODS
        share, sel_n = sum(tt[x] for x in sel) / TOTAL, len(sel)
    contrib.sort(reverse=True)
    rows.append((num, when, int(nfiles), share, sel_n, why_all or '', len(unmapped), title, contrib[:3]))

rows.sort(key=lambda r: r[3])
print(f"suite test time {TOTAL:.0f}s over {len(MODS)} files; map from {len(glob.glob(os.path.join(D,'out','*.tsv')))} files")
for r in rows:
    print(f"#{r[0]} {r[1]} files={r[2]:3d} run={100*r[3]:5.1f}% ({r[4]:3d} test files) {('ALL: '+r[5]) if r[5] else ''} unmapped={r[6]}  {r[7][:60]}")
    for c in r[8]: print(f"      {c[0]:3d} test files <- {c[1]}")
sh = sorted(r[3] for r in rows)
n = len(sh)
print("changed functions no integration test executes:", nomap[0])
print(f"median {100*sh[n//2]:.1f}%  p75 {100*sh[(3*n)//4]:.1f}%  mean {100*sum(sh)/n:.1f}%  PRs at 100%: {sum(1 for x in sh if x >= 0.999)}/{n}")
