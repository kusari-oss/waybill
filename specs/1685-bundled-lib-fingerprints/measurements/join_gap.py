"""FR-001b: what waybill emits today for each file defining a library's API (spec 1685).

Usage: python3 -I -B join_gap.py <sdk.json> <cdx.json> <api-dir> <out.json>

For every (file, library) in the probe output where the file defines at least
LIST_FLOOR of the library's pinned API, it lists the components whose
`waybill:source-files` name the file, with name, purl, version,
`waybill:evidence-kind` and `waybill:source-mechanism`, and says whether one
of them names the library (by `NAMES`, the slug plus the names a record or an
upstream project may use; research R6). A comparison of two outputs: it does
not model a reader.

LIST_FLOOR (3) is a listing floor for the report, not a design value.
"""

import json
import os
import sys

LIST_FLOOR = 3

NAMES = {
    "zstd": {"zstd", "libzstd"},
    "expat": {"expat", "libexpat"},
    "liblzma": {"liblzma", "xz", "lzma"},
    "libelf": {"libelf", "elfutils"},
    "libdw": {"libdw", "elfutils"},
    "libdrm": {"libdrm", "drm"},
    "numactl": {"numactl", "numa", "libnuma"},
    "ncurses": {"ncurses", "ncursesw", "ncursest", "ncursestw", "tinfo", "tinfow", "libtinfo"},
    "gmp": {"gmp", "libgmp"},
    "mpfr": {"mpfr", "libmpfr"},
    "libnl": {"libnl", "libnl-3.0", "libnl-3", "libnl3"},
    "libcap": {"libcap", "cap"},
    "libblkid": {"libblkid", "blkid", "util-linux"},
    "libmount": {"libmount", "mount", "util-linux"},
    "libva": {"libva", "va"},
}


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def norm(path):
    return path[2:] if path.startswith("./") else path


def purl_name(purl):
    if not purl:
        return ""
    body = purl.split("?", 1)[0].split("@", 1)[0]
    return body.rsplit("/", 1)[-1].lower()


def main(sdk_path, cdx_path, api_dir, out_path):
    sdk = json.load(open(sdk_path))
    cdx = json.load(open(cdx_path))
    api_size = {f[:-4]: sum(1 for l in open(os.path.join(api_dir, f)) if l.strip())
                for f in os.listdir(api_dir) if f.endswith(".txt")}
    by_path = {}
    for c in walk(cdx.get("components")):
        props = {p["name"]: p["value"] for p in c.get("properties") or []}
        try:
            paths = json.loads(props.get("waybill:source-files") or "[]")
        except ValueError:
            paths = []
        for p in paths if isinstance(paths, list) else [paths]:
            by_path.setdefault(norm(p), []).append({
                "name": c.get("name"),
                "purl": c.get("purl"),
                "version": c.get("version"),
                "evidence_kind": props.get("waybill:evidence-kind"),
                "source_mechanism": props.get("waybill:source-mechanism"),
                "fingerprint": props.get("waybill:fingerprint-symbols-matched"),
            })
    rows = []
    for r in sdk["records"]:
        comps = by_path.get(norm(r["path"]), [])
        for slug, e in sorted(r["libs"].items()):
            if e["defined"] < LIST_FLOOR:
                continue
            names = NAMES[slug]
            identified = [c for c in comps
                          if (c["name"] or "").lower() in names or purl_name(c["purl"]) in names]
            rows.append({
                "path": r["path"],
                "soname": r["soname"],
                "versions": r["versions"],
                "library": slug,
                "defined": e["defined"],
                "api": api_size[slug],
                "fraction": round(e["defined"] / api_size[slug], 3),
                "components": comps,
                "identified_by": [
                    {k: c[k] for k in ("purl", "version", "evidence_kind", "source_mechanism")}
                    for c in identified
                ],
            })
    out = {
        "inputs": {"sdk": os.path.basename(sdk_path), "cdx": os.path.basename(cdx_path)},
        "rows": rows,
    }
    with open(out_path, "w") as f:
        json.dump(out, f, indent=1, sort_keys=True)
        f.write("\n")
    for row in rows:
        how = ",".join(sorted({(c["source_mechanism"] or c["evidence_kind"] or "?") for c in row["identified_by"]})) or "-"
        print(f"{row['library']:9} {row['defined']:4}/{row['api']:<4} {how:28} {row['path']}  [{row['soname']}]")


if __name__ == "__main__":
    main(*sys.argv[1:5])
