"""Spec 1713 T003: predict, before the code exists, which licence files attach
to which package, from what the BASE waybill emitted.

It applies research R2 and R3 as written:
- Licence-bearing directories are `<P>/share/doc/<name>/`, containing a file whose
  base name starts (ASCII case-insensitive) with LICENSE, LICENCE, COPYING or
  NOTICE, or equals `copyright`. Files directly under `share/doc` are
  reported as not-in-a-package-directory.
- Candidates are package components (not `?file-sha256=`, not file-tier)
  whose name equals <name> ignoring ASCII case, with a source file
  (C18 `waybill:source-files`) under `<P>/` (any when `<P>` is empty).
- One distinct PURL attaches the directory; none gives no-component; more than one
  gives several-components. A component already carrying a licence keeps it.
- Each file's form: an SPDX header (first 4 KiB), DEP-5, text, or unread
  (over-size-limit > 128 KiB, not-utf8).

Component names and source paths come from the base document, not from
re-parsing anything waybill parses (OS claims are not modelled; the SDK
has no OS package database).

Usage: python3 -I -B attribution_predict.py <tree root> <base waybill.cdx.json>
"""
import collections, json, os, re, sys

root, doc = sys.argv[1:3]
d = json.load(open(doc))
comps = []
def walk(cs):
    for c in cs or []:
        comps.append(c); walk(c.get("components"))
walk(d.get("components"))
P = lambda c: {p["name"]: p["value"] for p in c.get("properties", [])}
def is_package(c):
    return "file-sha256=" not in (c.get("purl") or "") and P(c).get("waybill:component-tier") != "file"
by_name = collections.defaultdict(list)
for c in comps:
    if is_package(c):
        by_name[c["name"].lower()].append(c)

LIC = re.compile(r"^(licen[cs]e|copying|notice)", re.I)
def licence_named(f):
    return bool(LIC.match(f)) or f == "copyright"
HDR = re.compile(r"SPDX-License-Identifier:\s*([^\r\n*]+)")
DEP5 = re.compile(r"^Format:\s*https?://www\.debian\.org/doc/packaging-manuals/copyright-format/1\.0/?", re.I)

def form(path):
    b = open(path, "rb").read()
    if len(b) > 128 * 1024:
        return "over-size-limit"
    try:
        t = b.decode("utf-8")
    except UnicodeDecodeError:
        return "not-utf8"
    m = HDR.search(t[:4096])
    if m:
        return f"header:{m.group(1).strip()}"
    first = next((l for l in t.splitlines() if l.strip()), "")
    if DEP5.match(first):
        lic = sorted({l.split(":", 1)[1].strip() for l in t.splitlines() if l.startswith("License:")})
        return f"dep5:{'|'.join(lic)}"
    return "text"

dirs = collections.defaultdict(list)
loose = []
for dp, dn, fn in os.walk(root):
    rel = os.path.relpath(dp, root).replace(os.sep, "/")
    parts = rel.split("/")
    if len(parts) >= 2 and parts[-2:] == ["share", "doc"] or rel == "share/doc":
        for f in sorted(fn):
            if licence_named(f) and not os.path.islink(os.path.join(dp, f)):
                loose.append(f"{rel}/{f}")
    if len(parts) >= 3 and parts[-3:-1] == ["share", "doc"]:
        files = sorted(f for f in fn if licence_named(f) and not os.path.islink(os.path.join(dp, f)))
        if files:
            prefix = "/".join(parts[:-3])
            dirs[(prefix, parts[-1])] = files

attached = 0; out = []
for (prefix, name), files in sorted(dirs.items()):
    cands = [c for c in by_name.get(name.lower(), [])
             if not prefix or any(s.startswith(prefix + "/") for s in json.loads(P(c).get("waybill:source-files") or "[]"))]
    purls = sorted({c["purl"] for c in cands})
    rel_dir = (prefix + "/" if prefix else "") + f"share/doc/{name}"
    forms = [f"{f}={form(os.path.join(root, rel_dir, f))}" for f in files]
    if len(purls) == 1:
        has = [c for c in cands if c.get("licenses")]
        status = f"ATTACH {purls[0]}" + (" (keeps existing licence)" if has else "")
        attached += not has
    elif not purls:
        status = "no-component"
    else:
        status = f"several-components {purls}"
    out.append(f"{rel_dir}\t{status}\t{' '.join(forms)}")
for line in out:
    print(line)
for f in sorted(loose):
    print(f"{f}\tnot-in-a-package-directory\t{form(os.path.join(root, f))}")
print(f"directories {len(dirs)}; attached {attached}; no-component {sum('no-component' in l for l in out)}; "
      f"several-components {sum('several-components' in l for l in out)}; loose files {len(loose)}")
