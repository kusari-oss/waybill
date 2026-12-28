import re,glob,os,sys
sys.path.insert(0,'.')
from parse import parse, TS, ANSI
from collections import defaultdict
ids=defaultdict(dict)
for l in open('parsed.tsv'):
    f,k,t=l.rstrip('\n').split('\t')
    if k!='RERUN': ids[f][t]=k
ok=bad=0
for p in sorted(glob.glob('logs/*.log')):
    f=os.path.basename(p)
    lines=[ANSI.sub('',TS.sub('',l)) for l in open(p,encoding='utf-8',errors='replace').read().splitlines()]
    lib=sum(int(m.group(1)) for l in lines for m in [re.match(r'^test result: FAILED\. \d+ passed; (\d+) failed',l)] if m)
    nx=0; seen=False
    for l in lines:
        m=re.match(r'^\s+Summary \[.*?\] .*',l)
        if m:
            seen=True
            for k in ('failed','timed out','leaky failed'):
                mm=re.search(r'(\d+) '+k+r'\b',l)
                if mm: nx+=int(mm.group(1))
    got=ids.get(f,{})
    n_nx=sum(1 for t,k in got.items() if k!='FAILED')
    n_lib=sum(1 for t,k in got.items() if k=='FAILED')
    exp_nx=nx
    # libtest counts include doctest results; nextest era libtest lines inside captured output are indented so not counted
    if (exp_nx!=n_nx) or (lib!=n_lib):
        bad+=1; print('MISMATCH',f,'nextest summary',exp_nx,'got',n_nx,'| libtest result',lib,'got',n_lib)
    elif got: ok+=1
print('logs with ids matching counts',ok,'mismatch',bad)
