"""Spec 1963 T009: do symbols added or removed across releases tell versions apart?

Usage (from the repository root):
    python3 -I -B specs/1963-fingerprint-record-model/measurements/versions.py <artifacts-dir>

Applies the ledgers (ledgers.py) to every census binary whose library is
OpenSSL or zlib and whose version is known from its package or keg (never
from the symbols under test). Writes measurements/versions.json and prints the
rows versions.md quotes.

Two rules are measured for OpenSSL. The first, from one ledger's introduction
labels, is kept because it fails: OpenSSL relabels symbols between branches.
The second compares each minor series' own exported set (ledgers.py
MINOR_TAGS): a minor is consistent with a binary when the binary defines no
symbol the minor does not export (among symbols any ledger knows), and at
least one symbol the minor added over the one before it.

The first rule, stated in full so it can be checked:
- OpenSSL series: of the three ledgers (1.1, 3, 4) the one with the fewest
  defined symbols it does not export; a tie is no series.
- Lower bound: the latest introduction in that series with at least one of its
  symbols defined. Upper bound: the next introduction (every symbol of it is
  absent, because the lower bound is the latest present), or none.
- zlib: symbols older than 1.2.0 are in no `zlib.map` node and count for
  nothing; the bounds come from the nodes.
- An OpenSSL series that a later series follows is closed: OpenSSL's tags
  (`git ls-remote --tags`, 2026-12-15) end 1.1 at 1.1.1w and 3 at 3.6.5, so the
  upper bound of a closed series' last introduction is the minor release that
  never came (1.1.1h -> 1.1.2, 3.6.0 -> 3.7.0). zlib's last node (1.3.2) is open: 1.4 introduced none.
- The range "names one release series" when every version in [lower, upper)
  shares lower's series: major.minor for OpenSSL, major.minor.patch for zlib.
  An open range never does.
"""

import importlib.util
import json
import pathlib
import re
import sys

M = pathlib.Path("specs/1963-fingerprint-record-model/measurements")
_s = importlib.util.spec_from_file_location("census", M / "census.py")
census = importlib.util.module_from_spec(_s)
_s.loader.exec_module(census)


def key(v):
    out = []
    for p in re.split(r"[._]", v):
        m = re.fullmatch(r"(\d+)([a-z]*)", p)
        out.append((int(m.group(1)), m.group(2)) if m else (0, p))
    while out and out[-1] == (0, ""):
        out.pop()
    return tuple(out)


def series_of(ledger_by_series, defined):
    best, scores = None, {}
    known = set().union(*(set(s) for s in ledger_by_series.values()))
    d = defined & known
    for series, syms in ledger_by_series.items():
        exported = {n for n, v in syms.items() if v["exist"]}
        scores[series] = len(d - exported)
    lo = min(scores.values())
    winners = [s for s, v in scores.items() if v == lo]
    return (winners[0] if len(winners) == 1 else None), scores


def bounds(syms, defined):
    intro = {}
    for n, v in syms.items():
        if v["exist"]:
            intro.setdefault(v["introduced"], set()).add(n)
    order = sorted(intro, key=key)
    present = [v for v in order if intro[v] & defined]
    if not present:
        return None, order[0] if order else None, {}
    lower = present[-1]
    i = order.index(lower)
    upper = order[i + 1] if i + 1 < len(order) else None
    return lower, upper, {v: len(intro[v] & defined) for v in order}


def contains(lower, upper, true):
    t = key(true)
    return (lower is None or key(lower) <= t) and (upper is None or t < key(upper))


def pad(k, n=4):
    return tuple(k) + ((0, ""),) * (n - len(k))


def one_series(lib, lower, upper):
    n = 2 if lib == "openssl" else 3
    if lower is None or upper is None:
        return False
    lo = pad(key(lower))
    end = list(lo[:n])
    end[-1] = (end[-1][0] + 1, "")
    return pad(key(upper)) <= pad(tuple(end))


NEXT_SERIES = {"1.1": "1.1.2", "3": "3.7.0"}


def minor_key(m):
    return tuple(int(x) for x in m.split("."))


def consistent_minors(minors, defined):
    order = sorted(minors, key=minor_key)
    known = set().union(*(set(v) for v in minors.values()))
    d = defined & known
    out, prev = [], None
    for m in order:
        e = set(minors[m])
        added = e - prev if prev is not None else e
        if d <= e and (not added or d & added):
            out.append(m)
        prev = e
    return out


def main():
    art = pathlib.Path(sys.argv[1])
    lj = json.loads((M / "ledgers.json").read_text())
    ledgers, ledgers_minors = lj["ledgers"], {}
    for lib, d in lj["openssl_minor_deltas"].items():
        cur = set()
        for m in sorted(d, key=minor_key):
            cur = (cur | set(d[m]["added"])) - set(d[m]["removed"])
            ledgers_minors.setdefault(lib, {})[m] = sorted(cur)
    sysdeps = census.sysdeps_names()
    rows = []
    for d in sorted(art.glob("census-1963-*")):
        for j in ("linux.json", "macos.json", "windows.json"):
            if not (d / j).exists():
                continue
            for f in json.loads((d / j).read_text())["files"]:
                k = census.known(f, sysdeps)
                if not k or k[0] not in ("openssl", "zlib") or not k[1] or not f.get("defined"):
                    continue
                lib, true, src = k
                defined = set(f["defined"])
                if lib == "openssl":
                    kind = census.lib_kind(f["path"])
                    if kind not in ("crypto", "ssl"):
                        continue
                    ledger = ledgers["lib" + kind]
                    series, scores = series_of(ledger, defined)
                    if series is None:
                        rows.append({"library": lib, "file": f"{f['root']}:{f['path']}", "true": true, "series": None,
                                     "series_scores": scores, "range": None, "contains": False, "one_series": False})
                        continue
                    lower, upper, counts = bounds(ledger[series], defined)
                    if upper is None:
                        upper = NEXT_SERIES.get(series)
                    sets = consistent_minors(ledgers_minors["lib" + kind], defined)
                else:
                    series, scores = "1", {}
                    lower, upper, counts = bounds(ledgers["libz"]["1"], defined)
                    sets = None
                rows.append({
                    "library": lib, "file": f"{f['root']}:{f['path']}", "format": f["format"], "true": true,
                    "known_from": src, "series": series, "series_scores": scores,
                    "range": f">={lower}" + (f",<{upper}" if upper else ""),
                    "contains": contains(lower, upper, true), "one_series": one_series(lib, lower, upper),
                    "symbol_versions": f.get("symbol_versions", [])[-3:],
                    "sets_minors": sets,
                    "sets_contains": None if sets is None else ".".join(true.split(".")[:2]) in sets,
                    "sets_one_series": None if sets is None else len(sets) == 1,
                })
    rows.sort(key=lambda r: (r["library"], key(r["true"]), r["file"]))
    (M / "versions.json").write_text(json.dumps(rows, indent=1, sort_keys=True) + "\n")
    for r in rows:
        print(f"{r['library']:8} {r['true']:10} {r['range'] or '-':22} contains={r['contains']!s:5} one_series={r['one_series']!s:5} "
              f"sets={r.get('sets_minors')} {r['file']}")
    by = {}
    for r in rows:
        b = by.setdefault(r["library"], [0, 0, 0, 0, 0])
        b[0] += 1
        b[1] += r["contains"]
        b[2] += r["contains"] and r["one_series"]
        b[3] += bool(r.get("sets_contains"))
        b[4] += bool(r.get("sets_contains") and r.get("sets_one_series"))
    summary = {k: {"binaries": v[0], "labels_contains": v[1], "labels_one_series": v[2],
                   "sets_contains": v[3] if k == "openssl" else None, "sets_one_series": v[4] if k == "openssl" else None}
               for k, v in by.items()}
    print(summary)
    L = ["# Versions from symbols (spec 1963 T009)", "",
         "Generated by `versions.py` from the census artifacts and `ledgers.json`. The true version comes from the "
         "package or keg, or for Windows builds from the file's own banner.", "",
         "| library | true version | format | file | introduction labels: range | contains | one series | per-release sets: consistent minors |",
         "|---|---|---|---|---|---|---|---|"]
    for r in rows:
        sets = ", ".join(r["sets_minors"]) if r.get("sets_minors") is not None else "n/a"
        L.append(f"| {r['library']} | {r['true']} | {r.get('format', '')} | `{r['file']}` | `{r['range']}` | {r['contains']} | {r['one_series']} | {sets} |")
    L += ["", "| library | binaries | labels: contain the true version | labels: name one series | sets: contain | sets: one series |",
          "|---|---|---|---|---|---|"]
    for k, v in summary.items():
        L.append(f"| {k} | {v['binaries']} | {v['labels_contains']} | {v['labels_one_series']} | "
                 f"{'n/a' if v['sets_contains'] is None else v['sets_contains']} | {'n/a' if v['sets_one_series'] is None else v['sets_one_series']} |")
    (M / "versions.md").write_text("\n".join(L) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
