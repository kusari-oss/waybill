"""Spec 1673 US5 (T022): summarise the msvc-probe captures.

Usage: python3 -I -B summarise.py <downloaded artifacts dir>
Per configuration: the token(s) before the compiler in compile_commands.json,
whether the launcher appears, the spelling of each include of `inc` (own) and
of the dependency (`prefix/include`), and the file-API reply's includes
(with isSystem) and any include-looking flag in compileCommandFragments.
"""
import glob
import json
import os
import re
import sys

FLAG = re.compile(r'^(/external:I|-external:I|/I|-I|-imsvc|-isystem|-iquote|-idirafter)(.*)$')


def spellings(tokens):
    out, it = [], iter(tokens)
    for t in it:
        t = t.strip('"')
        m = FLAG.match(t)
        if not m:
            continue
        val = m.group(2) or next(it, "").strip('"')
        kind = "dep" if "prefix" in val.replace("\\", "/") else ("own" if val.replace("\\", "/").rstrip("/").endswith("inc") else "other")
        out.append("%s%s" % (m.group(1), "(%s)" % kind))
    return out


def main(root):
    for runs in sorted(glob.glob(os.path.join(root, "*", "runs.txt"))):
        art = os.path.dirname(runs)
        for d in sorted(glob.glob(os.path.join(art, "*-*-*"))):
            if not os.path.isdir(d):
                continue
            name = os.path.basename(d)
            row = [name]
            cc = os.path.join(d, "compile_commands.json")
            if os.path.exists(cc):
                e = json.load(open(cc))[0]
                toks = e["arguments"] if "arguments" in e else e["command"].split()
                head = [os.path.basename(t.strip('"').replace("\\", "/")) for t in toks[:2]]
                launcher = any("launch" in t for t in toks)
                row.append("db: first=%s launcher=%s incs=%s" % (head, launcher, spellings(toks)))
            else:
                row.append("db: ABSENT")
            reply = os.path.join(d, "reply")
            tf = glob.glob(os.path.join(reply, "target-app-*.json"))
            if tf:
                t = json.load(open(tf[0]))
                for g in t.get("compileGroups", []):
                    incs = ["%s%s" % ("dep" if "prefix" in i["path"] else "own", "+sys" if i.get("isSystem") else "") for i in g.get("includes", [])]
                    frags = spellings(" ".join(f["fragment"] for f in g.get("compileCommandFragments", [])).split())
                    row.append("api: includes=%s fragment-incs=%s" % (incs, frags))
            print(" | ".join(row))


if __name__ == "__main__":
    main(sys.argv[1])
