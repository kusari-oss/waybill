from collections import defaultdict
ids=defaultdict(set); rr=defaultdict(set)
for l in open('parsed.tsv'):
    f,k,t=l.rstrip('\n').split('\t')
    (rr if k=='RERUN' else ids)[f].add(t)
bad=0
for f in rr:
    for r in rr[f]:
        p=r.split()
        if '--test' in p: tgt=p[p.index('--test')+1]+'::'
        elif '--lib' in p: tgt=p[1].replace('-','_')+'(lib) '
        elif '--bin' in p: tgt=p[p.index('--bin')+1]+'(bin) '
        else: tgt='(doc) '
        if not any(t.startswith(tgt) for t in ids[f]):
            bad+=1; print('UNCOVERED',f,r,len(ids[f]))
print('rerun targets checked',sum(len(v) for v in rr.values()),'uncovered',bad)
