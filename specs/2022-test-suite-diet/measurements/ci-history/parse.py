"""Extract failing test ids from one GitHub Actions job log (cargo test/libtest or nextest)."""
import re, sys, os

TS = re.compile(r'^\d{4}-\d\d-\d\dT[\d:.]+Z ?')
ANSI = re.compile(r'\x1b\[[0-9;?]*[A-Za-z]')
NEXT = re.compile(r'^\s+(FAIL|TIMEOUT|SIG[A-Z]+|ABORT|LEAK-FAIL|TRY \d+ (?:FAIL|TIMEOUT|SIG[A-Z]+|ABORT)|FLAKY \d+/\d+|SETUP FAIL)\s+\[\s*[\d.]+s\]\s+(?:\(\s*\d+/\d+\)\s+)?(\S+) (\S+)\s*$')
RUNNING = re.compile(r'^\s*Running (\S+(?: \S+)?) \((\S+)\)\s*$')
DOCT = re.compile(r'^\s*Doc-tests (\S+)\s*$')
LIBT = re.compile(r'^test (.+?) \.\.\. (FAILED|ok|ignored)')
RERUN = re.compile(r'(?:to rerun pass |^\s+)`(-p \S+ (?:--test \S+|--lib|--bin \S+|--doc))`')

def norm_target(path, binpath):
    path = path.replace('\\', '/'); binpath = binpath.replace('\\', '/')
    b = os.path.basename(binpath)
    b = re.sub(r'-[0-9a-f]{16}(\.exe)?$', '', b)
    if path.startswith('tests/') or '/tests/' in path:
        return b  # integration-test binary == file stem
    if 'src/main.rs' in path or path.startswith('unittests src/bin') or 'src/bin/' in path:
        return f'{b}(bin)'
    return f'{b}(lib)'

def norm_nextest(binid, name):
    # waybill::it file::test -> file::test ; waybill::scan_pip test -> scan_pip::test
    # waybill::bin/waybill mod::t -> waybill(bin) mod::t ; waybill mod::t -> waybill(lib) mod::t
    if '::' in binid:
        crate, b = binid.split('::', 1)
        if b == 'it':
            return name
        if b.startswith('bin/'):
            return f'{b[4:]}(bin) {name}'
        return f'{b}::{name}'
    return f'{binid.replace("-", "_")}(lib) {name}'

def parse(text):
    lines = [ANSI.sub('', TS.sub('', l)) for l in text.splitlines()]
    nextest = {}   # id -> kind
    cands = {}     # libtest name -> list of candidate targets (in order seen)
    panic_file = {}
    target = None
    n = len(lines)
    rerun = set()
    PANIC = re.compile(r"^thread '([^']+)'.*panicked at (?:\S*/)?tests/([A-Za-z0-9_]+)\.rs:")
    for i, l in enumerate(lines):
        m = NEXT.match(l)
        if m:
            kind = m.group(1)
            tid = norm_nextest(m.group(2), m.group(3))
            if not kind.startswith('TRY') and not kind.startswith('FLAKY'):
                nextest.setdefault(tid, kind)
            continue
        m = RUNNING.match(l)
        if m:
            target = norm_target(m.group(1), m.group(2)); continue
        m = DOCT.match(l)
        if m:
            target = f'{m.group(1).replace("-","_")}(doc)'; continue
        m = LIBT.match(l)
        if m and m.group(2) == 'FAILED':
            cands.setdefault(m.group(1), []).append(target)
        m = PANIC.match(l)
        if m:
            panic_file.setdefault(m.group(1), m.group(2))
        if l == 'failures:':
            j = i + 1
            names = []
            while j < n and lines[j].strip() == '':
                j += 1
            while j < n and re.match(r'^    \S', lines[j]) and not lines[j].startswith('    ----'):
                names.append(lines[j].strip()); j += 1
            if names and j < n and (lines[j].strip() == '' or lines[j].startswith('test result')):
                for nm in names:
                    cands.setdefault(nm, []).append(target)
        for r in RERUN.findall(l):
            rerun.add(r)
    rerun_tgts = set()
    for r in rerun:
        p = r.split()
        if '--test' in p: rerun_tgts.add(p[p.index('--test')+1])
        elif '--lib' in p: rerun_tgts.add(p[1].replace('-','_')+'(lib)')
        elif '--bin' in p: rerun_tgts.add(p[p.index('--bin')+1]+'(bin)')
    libt = set()
    for nm, cs in cands.items():
        pick = None
        for c in cs:
            if c in rerun_tgts: pick = c; break
        if pick is None and nm in panic_file: pick = panic_file[nm]
        if pick is None: pick = cs[0]
        libt.add(f'{pick}::{nm}' if pick else f'?::{nm}')
    ids = dict(nextest)
    for t in libt:
        if not nextest or '(doc)' in t.split('::')[0]:
            ids[normlib(t)] = 'FAILED'
    return ids, rerun

def normlib(t):
    tgt, name = t.split('::', 1)
    if tgt.endswith('(bin)') or tgt.endswith('(lib)') or tgt.endswith('(doc)'):
        return f'{tgt} {name}'
    return f'{tgt}::{name}'

if __name__ == '__main__':
    for p in sys.argv[1:]:
        ids, rr = parse(open(p, encoding='utf-8', errors='replace').read())
        for t, k in sorted(ids.items()):
            print(os.path.basename(p), k, t, sep='\t')
        for r in sorted(rr):
            print(os.path.basename(p), 'RERUN', r, sep='\t')
