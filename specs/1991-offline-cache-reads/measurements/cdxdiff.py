import json,sys,collections
def comps(d):
    out={}
    def walk(cs):
        for c in cs or []:
            out[c.get("bom-ref")]=c; walk(c.get("components"))
    mc=d.get("metadata",{}).get("component")
    if mc: out["<root>"]=mc
    walk(d.get("components")); return out
def flat(c):
    f={}
    for k,v in c.items():
        if k in("components",): continue
        if k=="properties":
            for p in v: f["prop:"+p["name"]]=p["value"]
        else: f[k]=json.dumps(v,sort_keys=True)
    return f
a,b=[json.load(open(p)) for p in sys.argv[1:3]]
ca,cb=comps(a),comps(b)
cnt=collections.Counter(); ex={}
for r in set(ca)|set(cb):
    if r not in ca: cnt["component added"]+=1; continue
    if r not in cb: cnt["component removed"]+=1; continue
    fa,fb=flat(ca[r]),flat(cb[r])
    for k in set(fa)|set(fb):
        if fa.get(k)!=fb.get(k):
            cnt[k]+=1; ex.setdefault(k,(r,str(fa.get(k))[:90],str(fb.get(k))[:90]))
da={x["ref"]:sorted(x.get("dependsOn",[])) for x in a.get("dependencies",[])}
db={x["ref"]:sorted(x.get("dependsOn",[])) for x in b.get("dependencies",[])}
cnt["dependency lists changed"]=sum(1 for r in set(da)|set(db) if da.get(r)!=db.get(r))
ma={p["name"]:p["value"] for p in a.get("metadata",{}).get("properties",[])}; mb={p["name"]:p["value"] for p in b.get("metadata",{}).get("properties",[])}
for k in set(ma)|set(mb):
    if ma.get(k)!=mb.get(k): cnt["doc:"+k]+=1; ex["doc:"+k]=("",str(ma.get(k))[:90],str(mb.get(k))[:90])
for k,v in cnt.most_common():
    if v: print(f"{v:5} {k}  e.g. {ex.get(k,('','',''))}")
