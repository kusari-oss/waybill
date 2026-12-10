"""Spec 1714 T004 (SC-002): a prediction, not a measurement.

Applies contracts/pkgconfig-link-names.md to every `.pc` file under a tree,
with its two constraints: (a) a `Libs:` line counts only when it names
exactly one library whose file is in the tree, and (b) a file a record
already lists (by its name or an exported target) is not attributed again.
The mechanics:
define `pcfiledir`, expand `${var}` in definition order, read `Libs:` into
`-L` directories and `-l` names, and look for `lib<name>.so`,
`lib<name>.so.<digits...>` or `lib<name>.a` in those directories. The files
found are matched to the binary file components of a base CycloneDX
document by root-relative path (any source path, so aliases count).

Usage: python3 -I -B pkgconfig_predict.py <tree root> <base waybill.cdx.json>
"""
import json, os, re, shlex, sys

root, doc_path = sys.argv[1], sys.argv[2]
doc = json.load(open(doc_path))
P = lambda c: {p["name"]: p["value"] for p in c.get("properties", [])}

# Binary file components by any source path; their current owners.
files, listed, record_listed = {}, set(), set()
def walk(cs):
    for c in cs or []:
        props = P(c)
        for e in json.loads(props.get("waybill:embedded-path-binaries", "[]")):
            listed.add(e["path"])
        if "waybill:binary-class" in props and "file-sha256" in c.get("purl", ""):
            for p in json.loads(props.get("waybill:source-files", "[]")):
                files[p] = c
        elif props.get("waybill:source-mechanism") in ("pkg-config", "cmake-package-version", "cmake-package-config"):
            # An installed record lists a file among its own source files
            # (spec 1705). Fingerprint identities and bundled trees also list
            # binary paths, but they are not records.
            for p in json.loads(props.get("waybill:source-files", "[]")):
                record_listed.add(p)
        walk(c.get("components"))
walk(doc.get("components"))

def expand(v, vars_):
    out, i = "", 0
    while i < len(v):
        if v.startswith("$$", i):
            out += "$"; i += 2
        elif v.startswith("${", i) and "}" in v[i:]:
            j = v.index("}", i)
            name = v[i + 2:j]
            out += vars_.get(name, "${" + name + "}"); i = j + 1
        else:
            out += v[i]; i += 1
    return out

found = []
for dirpath, _, names in os.walk(root):
    for n in names:
        if not n.endswith(".pc"):
            continue
        pc = os.path.join(dirpath, n)
        vars_, libs, version = {"pcfiledir": dirpath}, "", ""
        for line in open(pc, errors="replace"):
            line = line.split("#", 1)[0].rstrip("\n")
            m = re.match(r"^([A-Za-z0-9_.]+)\s*=\s*(.*)$", line)
            if m:
                vars_[m.group(1)] = expand(m.group(2).strip(), vars_)
                continue
            m = re.match(r"^([A-Za-z.]+)\s*:\s*(.*)$", line)
            if m and m.group(1) == "Libs":
                libs = expand(m.group(2), vars_)
            if m and m.group(1) == "Version":
                version = expand(m.group(2).strip(), vars_)
        try:
            toks = shlex.split(libs)
        except ValueError:
            toks = libs.split()
        dirs, k, pairs = [], 0, []
        while k < len(toks):
            t = toks[k]
            if t in ("-L", "-l") and k + 1 < len(toks):
                t = t + toks[k + 1]; k += 1
            if t.startswith("-L"):
                d = os.path.normpath(t[2:])
                if "${" not in d:
                    dirs.append(d)
            elif t.startswith("-l"):
                name = t[2:]
                for d in dirs:
                    if not d.startswith(os.path.normpath(root)) or not os.path.isdir(d):
                        continue
                    for f in sorted(os.listdir(d)):
                        if re.fullmatch(r"lib" + re.escape(name) + r"(\.so(\.\d+)*|\.a)", f):
                            rel = os.path.relpath(os.path.join(d, f), root)
                            pairs.append((os.path.relpath(pc, root), version, name, rel))
            k += 1
        # (a): exactly one library named on the line has a file in the tree.
        if len({n for _, _, n, _ in pairs}) == 1:
            found.extend(pairs)

seen = set()
print(f"{'record (.pc)':58s} {'version':10s} -l           file -> component (owner today)")
for pc, ver, name, rel in found:
    c = files.get(rel)
    if not c:
        continue
    props = P(c)
    key = (pc, c["bom-ref"])
    if key in seen:
        continue
    seen.add(key)
    paths = json.loads(props.get("waybill:source-files", "[]"))
    if any(p in record_listed for p in paths):
        continue  # (b): a record already lists it
    owner = "also C227" if any(p in listed for p in paths) else "unlisted"
    print(f"{pc:52s} {ver:8s} -l{name:12s} {rel} ({owner})")
print(f"\n{len(seen)} (record, component) pairs counted; the lines above are the new attributions")
