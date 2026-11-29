import json,subprocess,sys
from collections import Counter
F='waybill-cli/tests/fixtures/public_corpus'
def old(p): return json.loads(subprocess.run(['git','show','HEAD:'+p],capture_output=True,check=True).stdout)
def new(p): return json.load(open(p))
def walk(cs):
    for c in cs or []:
        yield c; yield from walk(c.get('components'))
for t in ['moat','openai','shellcheck','slack-web','slacklinker']:
    d=f'{F}/nix-closure-{t}'
    o,n=old(d+'/cdx.json'),new(d+'/cdx.json')
    boot={c['purl'] for c in walk(n['components']) if any(p['name']=='waybill:boot-library-compiler' and p['value'].startswith('ghc-binary-') for p in c.get('properties',[]))}
    def norm(doc,strip):
        out={}
        for c in walk(doc['components']):
            c=dict(c); 
            if strip and c.get('purl') in boot:
                c.pop('scope',None); c['properties']=[p for p in c.get('properties',[]) if p['name']!='waybill:scope-classification-source']
            out[c.get('bom-ref')]=json.dumps(c,sort_keys=True)
        return out
    a,b=norm(o,False),norm(n,True)
    comp=[k for k in set(a)|set(b) if a.get(k)!=b.get(k)]
    dep=lambda d:{x['ref']:sorted(x.get('dependsOn',[])) for x in d.get('dependencies',[])}
    md=lambda d:json.dumps({k:v for k,v in d['metadata'].items() if k not in('timestamp',)},sort_keys=True)
    ex=[(k,v) for k,v in Counter(c.get('scope') for c in walk(n['components'])).items()]
    # spdx23 relationship delta by type
    def rels(p):
        d=p; return Counter((r['relationshipType']) for r in d['relationships'])
    r_o,r_n=rels(old(d+'/spdx-2.3.json')),rels(new(d+'/spdx-2.3.json'))
    print(t, 'cdx components differing (after stripping bootstrap scope+C203):',len(comp), comp[:3],
          '| deps equal:',dep(o)==dep(n), '| metadata equal:',md(o)==md(n),
          '| spdx23 rel delta:',{k:r_n[k]-r_o[k] for k in set(r_o)|set(r_n) if r_n[k]!=r_o[k]}, '| bootstrap:',len(boot))
