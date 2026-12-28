import csv, os, re, json, glob
from collections import defaultdict
D = os.path.dirname(os.path.abspath(__file__))
ANSI = re.compile(r'\x1b\[[0-9;?]*[A-Za-z]')
runs = {r[0]: r for r in csv.reader(open(f'{D}/all-runs.tsv'), delimiter='\t')}
att = {(r[0], r[1]): r for r in csv.reader(open(f'{D}/attempts.tsv'), delimiter='\t')}
ids = defaultdict(dict)
for l in open(f'{D}/parsed.tsv'):
    f, k, t = l.rstrip('\n').split('\t')
    if k != 'RERUN': ids[f[:-4]][t] = k
jobs = defaultdict(list)
for r in csv.reader(open(f'{D}/failed-jobs.tsv'), delimiter='\t'):
    jobs[(r[0], r[1])].append(r)

def step_cat(step, jobname):
    s = step
    if s.startswith('Clippy'): return 'clippy'
    if s.startswith('Container harness'): return 'ebpf container harness (#1322)'
    if s in ('Install sbomqs', 'Install syft', 'Set up the eBPF build environment') or s.startswith('Run actions/checkout') or s.startswith('Run dorny/paths-filter'):
        return 'infra (tool install / checkout / setup)'
    if s in ('Homoglyph check', 'Walker-audit allow-list check', 'Identity snapshot check'):
        return 'lint/policy check'
    if s == 'Build eBPF object': return 'build (eBPF object)'
    if s == 'Smoke test (blocking — milestone 101)': return 'smoke test'
    return None

def job_cat(j):
    rid, a, _, _, _, _, jid, jname, concl, steps, st, _ = j
    if jname == 'ci-ok': return ('aggregator', [])
    if jid in ids: return ('test failure', sorted(ids[jid]))
    step = steps.split('|')[0] if steps else ''
    sc = step_cat(step, jname)
    if st == 'log':
        txt = ANSI.sub('', open(f'{D}/logs/{jid}.log', encoding='utf-8', errors='replace').read())
        if sc: return (sc, [])
        if 'could not compile' in txt or re.search(r'^\S+Z error\[E\d+\]', txt, re.M):
            return ('build (compile error)', [])
        if 'exceeded the maximum execution time' in txt: return ('job timeout', [])
        return (f'other: {step or "no failed step"}', [])
    # expired
    if sc: return (sc + ' [logs expired]', [])
    if step.startswith('Tests') or step.startswith('Run keyless') or step.startswith('Smoke'):
        return (f'test step failed, tests unknown [logs expired] ({step})', [])
    if concl == 'timed_out': return ('job timeout [logs expired]', [])
    return ('unknown [logs expired, no step data]', [])

def ismain(r): return r[5] == 'main' and r[7] in ('push', 'schedule', 'workflow_dispatch')
# shas that ever passed
sha_pass = defaultdict(list)
for r in runs.values():
    if r[3] == 'success': sha_pass[r[6]].append(r[0])

rows = []
for (rid, a), ar in sorted(att.items(), key=lambda kv: (runs[kv[0][0]][4], int(kv[0][1]))):
    r = runs[rid]
    concl = ar[2]
    if concl != 'failure':
        continue  # success / cancelled / action_required attempts are not failures
    js = jobs.get((rid, a), [])
    cats = []; tids = set(); jnames = []
    for j in js:
        c, t = job_cat(j)
        cats.append(c); tids.update(t)
        if c != 'aggregator': jnames.append(f'{j[7]}:{c}')
    real = [c for c in cats if c != 'aggregator']
    alljobs = json.load(open(f'{D}/jobs/{rid}_{a}.json'))['jobs']
    if not alljobs: cat = 'other: workflow error (no jobs ran)'
    elif not js and all(j['conclusion'] in ('cancelled','skipped') for j in alljobs): cat = 'other: jobs cancelled, none failed'
    elif not js: cat = 'other: no job failed (jobs cancelled or ci-ok incomplete)'
    elif not real: cat = 'other: ci-ok aggregator failed, every other job passed'
    elif 'test failure' in real: cat = 'test failure'
    else:
        order = ['build', 'clippy', 'lint', 'ebpf container', 'infra', 'smoke', 'job timeout', 'test step failed', 'unknown', 'other']
        cat = sorted(set(real), key=lambda c: next((i for i, o in enumerate(order) if c.startswith(o)), 99))[0]
    later_pass = any(att.get((rid, str(n)), [None]*3)[2] == 'success' for n in range(int(a)+1, 20)) or (r[3] == 'success')
    sha_ok = bool(sha_pass.get(r[6]))
    rows.append(dict(run=rid, attempt=a, created=r[4], branch=r[5], sha=r[6], event=r[7], main='main' if ismain(r) else 'pr/other',
                     category=cat, same_run_rerun_passed='yes' if later_pass else 'no', same_sha_passed='yes' if sha_ok else 'no',
                     log='n/a' if not [j for j in js if j[7]!='ci-ok'] else 'expired' if all(j[10]=='expired' for j in js if j[7]!='ci-ok') else 'log',
                     jobs='; '.join(jnames), tests='; '.join(sorted(tids))))
keys = list(rows[0].keys())
with open(f'{D}/runs.tsv', 'w') as f:
    f.write('\t'.join(keys) + '\n')
    for x in rows: f.write('\t'.join(x[k] for k in keys) + '\n')
# per-test
T = defaultdict(lambda: dict(runs=set(), att=set(), shas=set(), br=set(), main=0, pr=0, dates=[], flaky=0, samesha=set()))
for x in rows:
    for t in [t for t in x['tests'].split('; ') if t]:
        d = T[t]
        if x['run'] not in d['runs']:
            if x['main'] == 'main': d['main'] += 1
            else: d['pr'] += 1
        d['runs'].add(x['run']); d['att'].add((x['run'], x['attempt'])); d['shas'].add(x['sha']); d['br'].add(x['branch']); d['dates'].append(x['created'][:10])
        if x['same_sha_passed'] == 'yes': d['samesha'].add(x['sha'])
with open(f'{D}/test-failures.tsv', 'w') as f:
    f.write('test_id\tfile\truns_failed\tattempts_failed\tdistinct_shas\tdistinct_branches\truns_on_main\truns_on_pr\tshas_that_also_passed_ci\tfirst\tlast\tbranches\n')
    for t, d in sorted(T.items(), key=lambda kv: (-len(kv[1]['runs']), kv[0])):
        fil = t.split('::')[0] if ' ' not in t.split('::')[0] else t.split(' ')[0]
        f.write('\t'.join(map(str, [t, fil, len(d['runs']), len(d['att']), len(d['shas']), len(d['br']), d['main'], d['pr'], len(d['samesha']), min(d['dates']), max(d['dates']), ','.join(sorted(d['br']))])) + '\n')
