"""Spec 1969 research R2: what pkg-config `Name:` lines say, against the
identity corpus.

    python3 -I -B specs/1969-pkgconfig-name-identity/measurements/name_lines.py <root with .pc files>

For every `*.pc` under a `pkgconfig` directory: its stem, its `Name:`, the
corpus library its stem resolves to (own slug, else the one library listing the
name), and the library its `Name:` names (whole value, else the part before the
first `-`, ignoring case). Reads the embedded snapshot's `libraries/` and
`symbols/` (files may be byte-inverted). Prints counts and every file where the
two libraries differ.
"""
import collections, json, pathlib, re, sys

snap = pathlib.Path("waybill-cli/src/scan_fs/binary/identity/snapshot")
def load(p):
    raw = p.read_bytes()
    try:
        return json.loads(raw)
    except Exception:
        return json.loads(bytes(255 - b for b in raw))
by_name = collections.defaultdict(set)
for sub in ("libraries", "symbols"):
    for f in (snap / sub).glob("*.json"):
        d = load(f)
        if isinstance(d, dict) and "slug" in d:
            for n in [d["slug"], *(d.get("names") or [])]:
                by_name[n.lower()].add(d["slug"])
def library(name):
    s = by_name.get(name.lower(), set())
    return next(iter(s)) if len(s) == 1 else ("<shared>" if s else None)
def named(value):
    for cand in (value, value.split("-")[0]):
        lib = library(cand)
        if lib and lib != "<shared>":
            return lib
    return None
counts, differ = collections.Counter(), []
for pc in sorted(pathlib.Path(sys.argv[1]).rglob("*.pc")):
    if "pkgconfig" not in pc.parts:
        continue
    m = re.search(r"^\s*Name\s*:\s*(.*)$", pc.read_text(errors="replace"), re.M)
    if not m:
        counts["no Name"] += 1
        continue
    value = m.group(1).strip()
    counts["Name equals stem" if value.lower() == pc.stem.lower() else "Name differs"] += 1
    stem_lib, name_lib = library(pc.stem), named(value)
    if name_lib and name_lib != stem_lib:
        differ.append((str(pc.relative_to(sys.argv[1])), value, stem_lib, name_lib))
print(sum(counts.values()), "files:", dict(counts))
print("Name names a different corpus library than the stem:", len(differ))
for d in differ:
    print("  ", d)
