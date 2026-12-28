import json, os, subprocess, sys, csv
from concurrent.futures import ThreadPoolExecutor
D = os.path.dirname(os.path.abspath(__file__))
R = 'repos/kusari-oss/waybill/actions'
def gh(path, out=None):
    p = subprocess.run(['gh','api','--allow-escape-sequences',path] if out else ['gh','api',path], capture_output=True)
    if out is not None:
        if p.returncode == 0:
            open(out,'wb').write(p.stdout)
        return p.returncode, p.stderr.decode()
    return p.returncode, p.stdout.decode(), p.stderr.decode()
units = []
for row in csv.reader(open(os.path.join(D,'all-runs.tsv')), delimiter='\t'):
    rid, att, status, concl = row[0], int(row[1]), row[2], row[3]
    if concl == 'failure':
        units += [(rid, a) for a in range(1, att+1)]
    elif att > 1:
        units += [(rid, a) for a in range(1, att)]
print(len(units), 'units', file=sys.stderr)
def do_unit(u):
    rid, a = u
    jf = os.path.join(D,'jobs',f'{rid}_{a}.json')
    if not os.path.exists(jf):
        rc, out, err = gh(f'{R}/runs/{rid}/attempts/{a}/jobs?per_page=100')
        if rc: return (rid,a,'jobs-error',err.strip())
        open(jf,'w').write(out)
    jobs = json.load(open(jf))['jobs']
    res = []
    for j in jobs:
        if j['conclusion'] in ('failure','timed_out'):
            lf = os.path.join(D,'logs',f"{j['id']}.log")
            ef = lf + '.err'
            if os.path.exists(lf) or os.path.exists(ef): continue
            rc, err = gh(f"{R}/jobs/{j['id']}/logs", lf)
            if rc: open(ef,'w').write(err)
    return (rid,a,'ok','')
with ThreadPoolExecutor(8) as ex:
    for r in ex.map(do_unit, units):
        if r[2] != 'ok': print(*r, sep='\t')
