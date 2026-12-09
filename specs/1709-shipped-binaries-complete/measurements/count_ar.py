import os, sys
def count(root):
    n=0; dirs={}
    for dp, dn, fn in os.walk(root):
        dn[:] = [d for d in dn if d != ".git"]
        for f in fn:
            p=os.path.join(dp,f)
            try:
                if os.path.islink(p) or os.path.getsize(p) < 8: continue
                with open(p,"rb") as h:
                    if h.read(8) == b"!<arch>\n":
                        n+=1; top="/".join(os.path.relpath(dp,root).split("/")[:2]); dirs[top]=dirs.get(top,0)+1
            except OSError: pass
    return n, sorted(dirs.items(), key=lambda x:-x[1])[:3]
for r in sys.argv[1:]:
    print(count(r), r)
