"""Spec 1967 T001: write the identity corpus's `cpe/` from waybill's `cpe_table.toml`.

Run from the waybill repository root, with Python 3.11 or later (tomllib):

    python3.12 -I -B specs/1967-cpe-identity-corpus/measurements/toml_to_cpe.py <out dir> \
        [--table waybill-cli/src/generate/cpe_table.toml] [--evidence-prefix measurements/cpe]

Writes `<out>/cpe/index.json`, one `<out>/cpe/<slug>.json` per row (the
format in `contracts/cpe-data.md`), and `<out>/evidence.tsv` mapping each
cited evidence file to its corpus path. Every pair's fields are copied
exactly, in the row's order. An evidence path `specs/<dir>/measurements/
[cpe/]<file>` becomes `<prefix>/<dir>/<file>`: the per-directory level is
needed because three directories each hold an `nvd-titles.txt`.

Refuses a key that is not `pkg:generic/<slug>` and an evidence path outside
that pattern. Prints the counts (known answer: 84 rows, 99 pairs, 9 files).
"""

import argparse
import json
import pathlib
import re
import sys
import tomllib

EVIDENCE = re.compile(r"^specs/(?P<dir>[^/]+)/measurements/(?:cpe/)?(?P<file>[^/]+)$")
FIELDS = ("vendor", "product", "dictionary_entries", "observed", "dictionary_evidence", "title_evidence")


def corpus_path(path, prefix, mapping):
    m = EVIDENCE.match(path)
    if not m:
        sys.exit(f"evidence path outside specs/<dir>/measurements/: {path}")
    out = f"{prefix}/{m['dir']}/{m['file']}"
    if mapping.setdefault(path, out) != out:
        sys.exit(f"two corpus paths for {path}")
    return out


def dumps(value):
    return json.dumps(value, indent=2, ensure_ascii=False) + "\n"


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("out")
    ap.add_argument("--table", default="waybill-cli/src/generate/cpe_table.toml")
    ap.add_argument("--evidence-prefix", default="measurements/cpe")
    a = ap.parse_args()

    rows = tomllib.loads(pathlib.Path(a.table).read_text())["row"]
    out = pathlib.Path(a.out) / "cpe"
    out.mkdir(parents=True, exist_ok=False)
    mapping, index, pairs = {}, [], 0
    for row in rows:
        key = row["key"]
        if not key.startswith("pkg:generic/") or "@" in key or "?" in key:
            sys.exit(f"not a versionless pkg:generic key: {key}")
        slug = key.removeprefix("pkg:generic/")
        entry_pairs = []
        for p in row["pair"]:
            if set(p) != set(FIELDS):
                sys.exit(f"{slug}: pair fields {sorted(p)} are not {sorted(FIELDS)}")
            q = {f: p[f] for f in FIELDS}
            q["dictionary_evidence"] = corpus_path(p["dictionary_evidence"], a.evidence_prefix, mapping)
            q["title_evidence"] = corpus_path(p["title_evidence"], a.evidence_prefix, mapping)
            entry_pairs.append(q)
        pairs += len(entry_pairs)
        (out / f"{slug}.json").write_text(dumps({"slug": slug, "pairs": entry_pairs}))
        index.append({"slug": slug, "path": f"{slug}.json"})
    if [e["slug"] for e in index] != sorted(e["slug"] for e in index):
        sys.exit("the table's rows are not sorted by slug")
    (out / "index.json").write_text(dumps({"version": 1, "entries": index}))
    with open(pathlib.Path(a.out) / "evidence.tsv", "w") as f:
        for src, dst in sorted(mapping.items()):
            f.write(f"{src}\t{dst}\n")
    print(f"rows {len(index)}, pairs {pairs}, evidence files {len(mapping)}")


if __name__ == "__main__":
    main()
