"""FR-001c: the SDK document changes predicted before code (spec 1688, T004).

Usage: python3 -I -B join_before.py <linux.json> <cdx.json> [--root sdk]

<linux.json> is census-defined's linux artifact; <cdx.json> today's
`measure-full` document of the same SDK. For every file and library the
census records on the root, it finds what today's document says about that
pair, and predicts (research R5, data-model.md):

| today's identification            | any >= req, defined < req | both >= req, counts differ |
|-----------------------------------|---------------------------|----------------------------|
| fingerprint component holds file  | file leaves the component | matched count changes      |
| version-string component, with    | annotation removed        | annotation recounted       |
|   `waybill:fingerprint-symbols-matched`                       |                            |
| nothing                           | no change                 | no change                  |

A fingerprint component left with no file disappears. Pairs with defined
>= required and equal counts change nothing and are only counted.
"""

import argparse
import json


def walk(cs):
    for c in cs or []:
        yield c
        yield from walk(c.get("components"))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties") or []}


def files(c):
    v = props(c).get("waybill:source-files") or "[]"
    try:
        out = json.loads(v)
    except ValueError:
        out = v.split(",")
    return out if isinstance(out, list) else [out]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("census")
    ap.add_argument("cdx")
    ap.add_argument("--root", default="sdk")
    a = ap.parse_args()
    census = json.load(open(a.census))
    doc = json.load(open(a.cdx))

    # (library, file) -> list of (kind, purl, matched annotation, all files)
    held = {}
    for c in walk(doc.get("components")):
        p = props(c)
        purl = c.get("purl") or ""
        if not purl.startswith("pkg:generic/"):
            continue
        lib = purl[len("pkg:generic/"):].split("@")[0].split("?")[0]
        kind = "fingerprint" if p.get("waybill:evidence-kind") == "symbol-fingerprint" else p.get("waybill:evidence-kind") or "other"
        for f in files(c):
            held.setdefault((lib, f), []).append((kind, purl, p.get("waybill:fingerprint-symbols-matched"), files(c)))

    rows, unchanged = [], 0
    for r in census["records"]:
        if r["root"] != a.root:
            continue
        for lib, v in sorted(r.get("existing7", {}).items()):
            req, anyc, d = v["required"], v["any"], v["defined"]
            today = held.get((lib, r["path"]), [])
            if anyc >= req and d < req:
                change = "lost"
            elif anyc >= req and d >= req and anyc != d:
                change = "recount"
            else:
                unchanged += 1
                continue
            if not today:
                rows.append((r["path"], lib, anyc, d, "not identified today", "no change"))
                continue
            for kind, purl, matched, fs in today:
                if change == "lost" and kind == "fingerprint":
                    pred = "file leaves the component" + (" (component disappears)" if len(fs) == 1 else f" ({len(fs) - 1} files remain)")
                elif change == "lost":
                    pred = f"`waybill:fingerprint-symbols-matched` removed (was {matched})" if matched else "no change (no annotation)"
                else:
                    pred = f"matched count {matched} -> {d}/{matched.split('/')[1]}" if matched else "no change (no annotation)"
                rows.append((r["path"], lib, anyc, d, f"{kind}: `{purl}`", pred))

    print("| File | Library | Any | Defined | Today | Predicted |")
    print("|---|---|---|---|---|---|")
    for row in rows:
        print("| `%s` | %s | %d | %d | %s | %s |" % row)
    print(f"\nPairs with no change (defined >= required, equal counts): {unchanged}")
    print(f"Pairs predicted to change: {sum(1 for r in rows if not r[5].startswith('no change'))}")


if __name__ == "__main__":
    main()
