"""Spec 1963 T008: the census tables, from census-1963's documents.

Usage (from the repository root):
    python3 -I -B specs/1963-fingerprint-record-model/measurements/census.py <artifacts-dir>

<artifacts-dir> holds the run's three artifacts as `gh run download` writes
them (census-1963-linux/, census-1963-macos/, census-1963-windows/). Writes
measurements/census.json (every derived number) and prints the tables that
census.md quotes.

Ground truth for "which library is this file" never comes from the symbols
under test:
- the owning package, from the package manager's own database (owners-*.tsv),
  or the Homebrew keg;
- TheRock's renamed copies: `librocm_sysdeps_<x>` through waybill's own table
  `SYSDEPS_NAMES` (spec 1705), read from the source at this commit;
- vendored trees: the nested `embedded-source-path` components waybill emitted
  for the binary (spec 1534), read from waybill's own scan;
- Windows: a file's own version banner, and then the banner is not counted as
  a discriminator for that file (R8).

The known-answer check (research R11) comes first: the probe's predicted
matches against the `symbol-fingerprint` components waybill emitted.
"""

import collections
import json
import pathlib
import re
import sys

M = pathlib.Path("specs/1963-fingerprint-record-model/measurements")
JOIN = pathlib.Path("waybill-cli/src/scan_fs/package_db/therock/join.rs")

FORKS = ("openssl", "libressl", "boringssl")
# Package (or keg) name -> upstream library. Names are the distributions' own.
PACKAGE_LIBRARY = [
    (r"^(libssl|libcrypto)(1\.1|3|3t64)?$|^openssl(@[0-9.]+)?$|^libssl-dev$", "openssl"),
    (r"^libressl([0-9.]+-lib(crypto|ssl|tls))?$", "libressl"),
    (r"^android-libboringssl$", "boringssl"),
    (r"^(zlib|zlib1g)$", "zlib"),
    (r"^(sqlite|sqlite-libs|libsqlite3-0)$", "sqlite"),
    (r"^(pcre2|libpcre2-8-0)$", "pcre2"),
    (r"^(pcre|libpcre3|libpcre)$", "pcre"),
    (r"^(gnutls|libgnutls30|libgnutls30t64)$", "gnutls"),
    (r"^(curl|libcurl|libcurl4|libcurl4t64|libcurl3-gnutls|libcurl3t64-gnutls)$", "curl"),
    (r"^(expat|libexpat|libexpat1)$", "expat"),
    (r"^(xz|xz-libs|liblzma5)$", "liblzma"),
    (r"^(zstd|zstd-libs|libzstd1)$", "zstd"),
    (r"^(ncurses|libncursesw|libncursesw6|libncurses6|libtinfo6)$", "ncurses"),
]
# Record slug -> library (the `libcurl`/`curl` drift is a finding, not fixed here).
RECORD_LIBRARY = {"libcurl": "curl"}
BANNER_RE = {
    "openssl": re.compile(r"^OpenSSL \d+\.\d+\.\d+"),
    "libressl": re.compile(r"^LibreSSL \d+\.\d+\.\d+"),
    "boringssl": re.compile(r"^BoringSSL"),
}


def library_of_package(name):
    for pat, lib in PACKAGE_LIBRARY:
        if re.search(pat, name):
            return lib
    return None


def upstream_version(v):
    """Distribution version -> upstream: drop epoch, revision, Debian/Alpine suffixes."""
    v = v.split(":", 1)[-1]
    # Debian's "+really" names the upstream version actually packaged.
    if "+really" in v:
        v = v.split("+really", 1)[1]
    if not re.match(r"\d", v):
        return None  # not a version (owners-static.tsv carries descriptions)
    v = re.sub(r"(-r\d+|-\d+(ubuntu|\+deb|\.)?.*|\+.*|_\d+)$", "", v)
    v = re.sub(r"\.dfsg.*$", "", v)
    return v


def sysdeps_names():
    text = JOIN.read_text()
    body = text[text.index("SYSDEPS_NAMES: &[(&str, &str)] = &[") :]
    body = body[: body.index("];")]
    return dict(re.findall(r'\("([^"]+)",\s*"([^"]+)"\)', body))


def walk(components):
    for c in components:
        yield c
        yield from walk(c.get("components", []))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def waybill_doc(art, label):
    for d in art.glob("census-1963-*"):
        f = d / f"waybill-{label}.cdx.json"
        if f.exists():
            return json.loads(f.read_text())
    return None


def fingerprint_components(doc):
    """Each symbol-fingerprint component as (name, set of occurrence locations)."""
    out = []
    for c in walk(doc.get("components", [])):
        p = props(c)
        if "waybill:fingerprint-symbols-matched" in p or p.get("waybill:evidence-kind") == "symbol-fingerprint":
            locs = {o.get("location") for o in (c.get("evidence") or {}).get("occurrences", []) if o.get("location")}
            out.append((c.get("name"), locs))
    return out


def fingerprint_hits(doc):
    """(path, name) for every symbol-fingerprint component, and per path the vendored trees."""
    hits, trees = set(), collections.defaultdict(set)
    for c in walk(doc.get("components", [])):
        p = props(c)
        locs = [o.get("location") for o in (c.get("evidence") or {}).get("occurrences", []) if o.get("location")]
        if "waybill:fingerprint-symbols-matched" in p or p.get("waybill:evidence-kind") == "symbol-fingerprint":
            for loc in locs:
                hits.add((loc, c.get("name")))
        for child in c.get("components", []):
            if props(child).get("waybill:evidence-kind") == "embedded-source-path":
                for loc in locs:
                    trees[loc].add(child.get("name"))
    return hits, trees


def known(f, sysdeps):
    """(library, version, from) for a file, or None."""
    o = f.get("owner")
    if o:
        lib = library_of_package(o["package"])
        if lib:
            return lib, upstream_version(o["version"]), o["from"]
    m = re.match(r"(?:.*/)?librocm_sysdeps_([A-Za-z0-9_-]+?)\.(so|a)", f["path"])
    if f["root"] == "sdk" and m and m.group(1) in sysdeps:
        return sysdeps[m.group(1)], None, "path"
    if f["root"] in ("git", "strawberry", "openssl", "system32-dlls"):
        found = [(lib, s) for lib, rx in BANNER_RE.items()
                 for s in ((f.get("strings") or {}).get(prefix(lib)) or {}).get("versioned", []) if rx.match(s)]
        if len({lib for lib, _ in found}) == 1:
            m = re.match(r"^\S+ (\d+\.\d+\.\d+[a-z]?)", found[0][1])
            return found[0][0], m.group(1) if m else None, "banner"
    return None


def prefix(lib):
    return {"openssl": "OpenSSL ", "libressl": "LibreSSL ", "boringssl": "BoringSSL "}[lib]


def lib_kind(path):
    b = path.rsplit("/", 1)[-1].lower()
    if "crypto" in b:
        return "crypto"
    if "ssl" in b or "tls" in b:
        return "ssl"
    return "other"


def render(out, art):
    """census.md: every table, generated from census.json's numbers."""
    L = ["# Census tables (spec 1963 T008)", "",
         "Generated by `census.py` from the census-1963 artifacts; every number is in `census.json`. "
         "Runs, inputs and digests are in `inputs.md`.", ""]
    L += ["## Runs", "", "| job | date | probe SHA-256 | readers SHA-256 | records SHA-256 |", "|---|---|---|---|---|"]
    for k, v in sorted(out["runs"].items()):
        L.append(f"| {k} | {v['date']} | `{v['probe_sha256'][:16]}` | `{v['readers_sha256'][:16]}` | `{v['records_sha256'][:16]}` |")
    L += ["", "## Roots", "", "| root | files read | candidates | read errors |", "|---|---|---|---|"]
    for k, v in sorted(out["roots"].items()):
        L.append(f"| {k} | {', '.join(f'{n} {f}' for f, n in sorted(v['read'].items()))} | {v['candidates']} | {v['errors']} |")
    L += ["", "## 1. Known-answer check against waybill (research R11)", "",
          "Files the probe predicts a record matches on defined `.dynsym`/exported symbols, against the files waybill's "
          "`symbol-fingerprint` components list. \"waybill-only\" locations belonging to a component that also holds a "
          "predicted file are a reconciled record's other files (spec 1685).", "",
          "| root | built-in: both / predicted | bundled: both / predicted | same file, other name | waybill-only (merged / unexplained) |",
          "|---|---|---|---|---|"]
    for k, v in sorted(out["known_answer"].items()):
        if "built-in" not in v:
            L.append(f"| {k} | no waybill scan | | | |")
            continue
        b, u, w = v["built-in"], v["bundled"], v["waybill_only"]
        L.append(f"| {k} | {b['both']} / {b['predicted']} | {u['both']} / {u['predicted']} | "
                 f"{len(b['same_file_other_name']) + len(u['same_file_other_name'])} | {w['merged_with_predicted_file']} / {len(w['unexplained'])} |")
    L += ["", "## 2. Fork overlap: the built-in `openssl` record's 10 symbols", "",
          "| fork | version | root | file | defined (.dynsym) | defined (.symtab) | soname | symbol versions | version string | identity from |",
          "|---|---|---|---|---|---|---|---|---|---|"]
    for r in out["fork_overlap"]:
        L.append(f"| {r['fork']} | {r['version'] or '?'} | {r['root']} | `{r['path'].rsplit('/', 1)[-1]}` | {r['openssl_dyn']}/{r['of']} | "
                 f"{r['openssl_tab']}/{r['of']} | `{(r['soname'] or '-').rsplit('/', 1)[-1]}` | {', '.join(r['symbol_versions']) or '-'} | "
                 f"{', '.join(r['banner']) or '-'} | {r['known_from']} |")
    L += ["", "## 3. Symbols one fork defines in every build and no other fork defines", "",
          "| fork, file kind | builds | defined by all | defined by no other fork |", "|---|---|---|---|"]
    for k, v in out["fork_unique_symbols"].items():
        L.append(f"| {k} | {v['files']} | {v['core']} | {v['unique']} |")
    L += ["", "## 4. Discriminators among the three forks (research R8)", "",
          "Per root: files, present, decisive. Build IDs are present only. A file whose identity came from its banner is "
          "not counted for the version string.", ""]
    names = ["version-string", "soname", "file-name", "symbol-version", "symbol-present/absent", "section", "build-id"]
    L.append("| root | " + " | ".join(names) + " |")
    L.append("|---|" + "---|" * len(names))
    tot = {n: [0, 0, 0] for n in names}
    for r, v in sorted(out["discriminators"].items()):
        cells = []
        for n in names:
            x = v.get(n)
            if x:
                cells.append(f"{x['files']}/{x['present']}/{x['decisive']}")
                for i, kk in enumerate(("files", "present", "decisive")):
                    tot[n][i] += x[kk]
            else:
                cells.append("-")
        L.append(f"| {r} | " + " | ".join(cells) + " |")
    L.append("| **total** | " + " | ".join(f"**{t[0]}/{t[1]}/{t[2]}**" for t in tot.values()) + " |")
    L += ["", "Sonames by fork: " + "; ".join(f"`{s.rsplit('/', 1)[-1]}` {', '.join(v)}" for s, v in out["sonames_by_fork"].items()),
          "", "Symbol-version prefixes by fork: " + "; ".join(f"`{s}` {', '.join(v)}" for s, v in out["symbol_version_prefixes_by_fork"].items()) + ".",
          "", "## 5. Renamed private copies: TheRock's `librocm_sysdeps_*`", "",
          "| file | upstream in waybill's table | records reached (defined) | soname | symbol versions | banners |", "|---|---|---|---|---|---|"]
    for x in out["renamed_copies"]:
        recs = ", ".join(f"{k} {v['dyn']}/{v['of']}" for k, v in x["records"].items()) or "-"
        L.append(f"| `{x['path'].rsplit('/', 1)[-1]}` | {x['upstream'] or '(not in table)'} | {recs} | `{x['soname']}` | "
                 f"{x['n_symbol_versions']}: {', '.join(x['symbol_versions'][:2])} | {', '.join(x['banners']) or '-'} |")
    L += ["", "## 6. Vendored builds", "", "### 6a. The SDK's vendored trees with a record (waybill's `embedded-source-path` components)", "",
          "| file | tree | record | defined .dynsym | defined .symtab | listed by the probe |", "|---|---|---|---|---|---|"]
    for v in out["vendored"]:
        L.append(f"| `{v['path']}` | {v['tree']} | {v['record']} | {v['dyn']} | {v['tab']} | {v['probe_listed']} |")
    L += ["", "### 6b. Files that reach another library's record (owner from the package manager or keg)", "",
          "| root | owner | file | record | defined .dynsym | defined .symtab |", "|---|---|---|---|---|---|"]
    for x in out["vendored_by_owner"]:
        L.append(f"| {x['root']} | {x['owner']} | `{x['path']}` | {x['record']} | {x['dyn']}/{x['of']} | {x['tab']}/{x['of']} |")
    L += ["", "## 7. Static and stripped controls", "",
          "| file | defined .dynsym | defined .symtab | records (dyn / tab) | version banners kept |", "|---|---|---|---|---|"]
    for v in out["static"]:
        L.append(f"| `{v['path']}` | {v['dyn_defined']} | {v['tab_defined']} | {'; '.join(f'{k} {r}' for k, r in v['records'].items()) or '-'} | "
                 f"{'; '.join(f'{k.strip()}: {b[0]}' for k, b in v['banners'].items()) or '-'} |")
    L += ["", "## 8. What each built-in record matches today", "",
          "| record | files matched | known identities of the matched files |", "|---|---|---|"]
    for k, v in out["builtin_today"].items():
        ids = collections.Counter(x["known"] or "unknown" for x in v)
        L.append(f"| {k} | {len(v)} | {', '.join(f'{i} {n}' for i, n in sorted(ids.items()))} |")
    L += ["", "The built-in `openssl` record's matches: " + "; ".join(
        f"`{x['file']}` ({x['known']})" for x in out["builtin_today"].get("built-in:openssl", [])) + ".", ""]
    L += ["", "## 9. Strings beginning `OpenSSL ` in OpenSSL builds", "",
          "\"Digit after\" is the probe's `versioned` (a digit within two characters after the prefix, at most 8 kept); "
          "\"version banner\" is the subset matching `OpenSSL <n>.<n>.<n>`.", "",
          "| file | digit after | version banner | other |", "|---|---|---|---|"]
    for x in out["openssl_prefix_strings"]:
        L.append(f"| `{x['file']}` | {x['versioned']} | {x['version_banners']} | {x['other']} |")
    L += ["", "## 10. curl and libcurl in waybill's own output", "",
          "Library components (not file-level ones) whose package URL names `curl` or `libcurl`, from waybill's scans.", "",
          "| root | package URL | evidence kind | CPE |", "|---|---|---|---|"]
    for x in out["curl_components"]:
        L.append(f"| {x['root']} | `{x['purl']}` | {x['evidence_kind'] or '-'} | {'yes' if x['cpe'] else 'no'} |")
    L += ["", "## 11. Per format", "", "| format | files read | candidates | reach a record's `required` |", "|---|---|---|---|"]
    for k, v in sorted(out["formats"].items()):
        L.append(f"| {k} | {v['read']} | {v['candidates']} | {v['matched']} |")
    pe = out["pe_exports"]
    L += ["", f"PE candidates: {pe['files']} files, {pe['exports']} exports, {pe['named']} with a name.", ""]
    return "\n".join(L)


def main():
    art = pathlib.Path(sys.argv[1])
    records = json.loads((M / "records.json").read_text())["records"]
    req = {f"{r['source']}:{r['slug']}": r["required"] for r in records}
    sysdeps = sysdeps_names()
    docs = {}
    for d in sorted(art.glob("census-1963-*")):
        for j in ("linux.json", "macos.json", "windows.json"):
            if (d / j).exists():
                docs[j.removesuffix(".json")] = json.loads((d / j).read_text())
    files = [f for doc in docs.values() for f in doc["files"]]
    out = {"runs": {k: {"probe_sha256": v["probe_sha256"], "records_sha256": v["records_sha256"],
                        "readers_sha256": v["readers_sha256"], "date": v["date"], "tools": v["tools"]}
                    for k, v in docs.items()},
           "roots": {lbl: info for doc in docs.values() for lbl, info in doc["roots"].items()}}

    # 1. Known-answer check (R11).
    ka = {}
    for label in out["roots"]:
        doc = waybill_doc(art, label)
        root_fmt = {f["format"] for f in files if f["root"] == label}
        pred = {src: {(f["path"], k.split(":", 1)[1]) for f in files if f["root"] == label
                      for k, v in (f.get("records") or {}).items()
                      if k.startswith(src + ":") and v["dyn"] >= v["required"]}
                for src in ("built-in", "bundled")}
        if doc is None:
            ka[label] = {"waybill": None, "predicted": {k: len(v) for k, v in pred.items()}}
            continue
        comps = fingerprint_components(doc)
        located = set().union(*(locs for _, locs in comps)) if comps else set()
        ka[label] = {"waybill_components": len(comps), "formats": sorted(root_fmt)}
        allpaths = {p for _, s in pred.items() for p, _ in s}
        for src, predicted in pred.items():
            paths = {p for p, _ in predicted}
            renamed = sorted(f"{p} -> {n} (as {', '.join(sorted(cn for cn, ls in comps if p in ls))})"
                             for p, n in predicted if p in located and not any(cn == n and p in ls for cn, ls in comps))
            ka[label][src] = {
                "predicted": len(paths), "both": len(paths & located),
                "probe_only": sorted(f"{p} -> {n}" for p, n in predicted if p not in located),
                "same_file_other_name": renamed,
            }
        extra = located - allpaths
        # A location only waybill has is explained when its component also
        # holds a predicted file (a reconciled record's other files).
        merged = {l for l in extra if any(l in ls and ls & allpaths for _, ls in comps)}
        ka[label]["waybill_only"] = {"merged_with_predicted_file": len(merged),
                                     "unexplained": sorted(extra - merged)}
    out["known_answer"] = ka

    # Known identities.
    for f in files:
        k = known(f, sysdeps)
        f["_known"] = k

    # 2. Fork overlap.
    fork = [f for f in files if f["_known"] and f["_known"][0] in FORKS and f.get("candidate")]
    rows = []
    for f in sorted(fork, key=lambda f: (f["_known"][0], f["root"], f["path"])):
        o = (f.get("records") or {}).get("built-in:openssl") or {"dyn": 0, "tab": 0, "of": 10}
        rows.append({"fork": f["_known"][0], "version": f["_known"][1], "root": f["root"], "path": f["path"],
                     "kind": lib_kind(f["path"]), "format": f["format"], "openssl_dyn": o["dyn"],
                     "openssl_tab": o["tab"], "of": o["of"], "soname": f.get("soname"),
                     "symbol_versions": sorted({re.sub(r"_[0-9][0-9A-Za-z._]*$", "", v) for v in f.get("symbol_versions", [])}),
                     "banner": sorted({lib for lib, rx in BANNER_RE.items()
                                       for s in ((f.get("strings") or {}).get(prefix(lib)) or {}).get("versioned", [])
                                       if rx.match(s)}),
                     "known_from": f["_known"][2], "defined": len(f.get("defined", []))})
    out["fork_overlap"] = rows

    # 3. Symbols present in every file of one fork and kind, and in no file of another fork.
    sets = collections.defaultdict(list)
    for f in fork:
        sets[(f["_known"][0], lib_kind(f["path"]))].append(set(f.get("defined", [])))
    uniq = {}
    for (fk, kind), ss in sets.items():
        core = set.intersection(*ss) if ss else set()
        others = set().union(*[s for (fk2, k2), sl in sets.items() if k2 == kind and fk2 != fk for s in sl])
        uniq[(fk, kind)] = core - others
    out["fork_unique_symbols"] = {f"{fk} {kind}": {"files": len(sets[(fk, kind)]), "core": len(set.intersection(*sets[(fk, kind)])),
                                                   "unique": len(u), "examples": sorted(u)[:8]}
                                  for (fk, kind), u in sorted(uniq.items())}

    # 4. Discriminators among the three forks, per root: present and decisive.
    sonames = collections.defaultdict(set)
    vprefix = collections.defaultdict(set)
    sections = collections.defaultdict(set)
    for f in fork:
        if f.get("soname"):
            sonames[f["soname"]].add(f["_known"][0])
        for v in f.get("symbol_versions", []):
            vprefix[re.sub(r"_[0-9][0-9A-Za-z._]*$", "", v)].add(f["_known"][0])
    for f in fork:
        for s in f.get("sections") or []:
            sections[s].add(f["_known"][0])
    disc = collections.defaultdict(lambda: collections.defaultdict(lambda: [0, 0, 0]))
    for f in fork:
        fk = f["_known"][0]
        root = f["root"]

        def mark(name, present, decisive):
            c = disc[root][name]
            c[0] += 1
            c[1] += int(bool(present))
            c[2] += int(bool(present) and bool(decisive))

        so = f.get("soname")
        mark("soname", so, so and sonames[so] == {fk})
        vs = f.get("symbol_versions", [])
        pre = {re.sub(r"_[0-9][0-9A-Za-z._]*$", "", v) for v in vs}
        mark("symbol-version", vs, pre and all(vprefix[p] == {fk} for p in pre))
        if f["_known"][2] != "banner":
            got = {lib for lib, rx in BANNER_RE.items()
                   for s in ((f.get("strings") or {}).get(prefix(lib)) or {}).get("versioned", []) if rx.match(s)}
            mark("version-string", got, got == {fk})
        mark("build-id", f.get("build_id"), False)
        d = set(f.get("defined", []))
        own = d & uniq.get((fk, lib_kind(f["path"])), set())
        oth = any(d & u for (fk2, k2), u in uniq.items() if fk2 != fk and k2 == lib_kind(f["path"]))
        mark("symbol-present/absent", own or oth, own and not oth)
        fn = f["path"].rsplit("/", 1)[-1]
        mark("file-name", fn, sum(1 for g in fork if g["path"].rsplit("/", 1)[-1] == fn and g["_known"][0] != fk) == 0)
        secs = set(f.get("sections") or [])
        mark("section", secs, any(sections[s] == {fk} for s in secs))
    out["discriminators"] = {r: {k: {"files": v[0], "present": v[1], "decisive": v[2]} for k, v in d.items()} for r, d in disc.items()}
    out["sonames_by_fork"] = {s: sorted(v) for s, v in sorted(sonames.items())}
    out["symbol_version_prefixes_by_fork"] = {s: sorted(v) for s, v in sorted(vprefix.items())}

    # 5. Renamed private copies (TheRock's librocm_sysdeps_*).
    ren = []
    for f in files:
        if f["root"] != "sdk" or "librocm_sysdeps_" not in f["path"]:
            continue
        k = f["_known"]
        lib = k[0] if k else None
        # Every record the file reaches, not only the mapped upstream's: waybill's
        # table spells some names differently (sqlite3, numa) or lacks them.
        best = {k2: v for k2, v in (f.get("records") or {}).items()
                if not k2.startswith("external") and max(v["dyn"], v["tab"]) >= v["required"]}
        ren.append({"path": f["path"], "upstream": lib, "records": best, "soname": f.get("soname"),
                    "symbol_versions": f.get("symbol_versions", [])[:6], "n_symbol_versions": len(f.get("symbol_versions", [])),
                    "banners": {t: v["versioned"][:2] for t, v in (f.get("strings") or {}).items() if v["versioned"]}})
    out["renamed_copies"] = ren

    # 6. Vendored builds: SDK binaries whose embedded source paths name a tree with a record.
    sdk_doc = waybill_doc(art, "sdk")
    vend = []
    if sdk_doc:
        _, trees = fingerprint_hits(sdk_doc)
        by_path = {f["path"]: f for f in files if f["root"] == "sdk"}
        slugs = {RECORD_LIBRARY.get(r["slug"], r["slug"]): f"{r['source']}:{r['slug']}"
                 for r in records if r["source"] != "external"}
        for path, ts in sorted(trees.items()):
            for t in sorted(ts):
                lib = {"boringssl": "openssl"}.get(t, t)
                key = slugs.get(lib)
                if not key:
                    continue
                f = by_path.get(path)
                v = ((f or {}).get("records") or {}).get(key) or {"dyn": 0, "tab": 0, "of": None}
                vend.append({"path": path, "tree": t, "record": key, "dyn": v["dyn"], "tab": v["tab"],
                             "of": v.get("of"), "required": req.get(key), "probe_listed": f is not None})
    out["vendored"] = vend
    # Vendored copies anywhere: a file whose owner is known and that reaches a
    # record (on either symbol table) for a library other than its owner's.
    # A package is the library's own when its name, without a leading `lib`,
    # starts with the record's slug or one of its record names (libblkid1,
    # libnuma1 for numactl's `numa`).
    names = {f"{r['source']}:{r['slug']}": r.get("record_names", []) for r in records}

    def is_own(pkg, lib, rnames):
        bare = re.sub(r"^lib", "", pkg)
        return pkg == lib or any(bare.startswith(re.sub(r"^lib", "", n)) for n in [lib, *rnames])

    other = []
    for f in files:
        o = f.get("owner")
        if not o:
            continue
        own = library_of_package(o["package"]) or o["package"]
        for k2, v in (f.get("records") or {}).items():
            if k2.startswith("external"):
                continue
            lib = RECORD_LIBRARY.get(k2.split(":")[1], k2.split(":")[1])
            if max(v["dyn"], v["tab"]) >= v["required"] and not is_own(own, lib, names.get(k2, [])):
                other.append({"root": f["root"], "path": f["path"], "owner": o["package"], "record": k2,
                              "dyn": v["dyn"], "tab": v["tab"], "of": v["of"]})
    out["vendored_by_owner"] = other

    # 9. What each built-in record matches today (defined .dynsym or exports
    # reaching `required`, the rule waybill applies since spec 1688), with the
    # file's known identity.
    today = collections.defaultdict(list)
    for f in files:
        for k2, v in (f.get("records") or {}).items():
            if k2.startswith("built-in") and v["dyn"] >= v["required"]:
                kn = f["_known"]
                today[k2].append({"file": f"{f['root']}:{f['path']}", "known": kn[0] if kn else None})
    out["builtin_today"] = {k: sorted(v, key=lambda x: x["file"]) for k, v in sorted(today.items())}

    # 10. Strings beginning `OpenSSL ` in OpenSSL builds: with a digit within two
    # characters after it (the probe's "versioned"), and the rest.
    noise = []
    for f in fork:
        if f["_known"][0] != "openssl":
            continue
        st = (f.get("strings") or {}).get("OpenSSL ") or {}
        banner = [x for x in st.get("versioned", []) if BANNER_RE["openssl"].match(x)]
        noise.append({"file": f"{f['root']}:{f['path']}", "versioned": len(st.get("versioned", [])),
                      "version_banners": len(banner), "other": st.get("other_count", 0)})
    out["openssl_prefix_strings"] = noise

    # 11. The libcurl/curl slug drift in waybill's own output: every component
    # whose package URL names curl or libcurl (not a file-level one), with its
    # evidence kind and whether it has a CPE.
    curl = []
    for label in sorted(out["roots"]):
        doc = waybill_doc(art, label)
        if not doc:
            continue
        for comp in walk(doc.get("components", [])):
            pu = comp.get("purl", "")
            if re.match(r"pkg:generic/(lib)?curl(@|$)", pu):
                curl.append({"root": label, "purl": pu, "evidence_kind": props(comp).get("waybill:evidence-kind"),
                             "cpe": bool(comp.get("cpe"))})
    out["curl_components"] = curl

    # 7. Static and stripped controls.
    out["static"] = [{"path": f["path"], "records": {k: f"dyn {v['dyn']} tab {v['tab']}/{v['of']}" for k, v in (f.get("records") or {}).items()
                                                     if not k.startswith("external")},
                      "banners": {t: kept for t, v in (f.get("strings") or {}).items()
                                  if (kept := [x for x in v["versioned"]
                                               if not any(t == prefix(lib) for lib in BANNER_RE)
                                               or any(rx.match(x) for rx in BANNER_RE.values())][:1])},
                      "dyn_defined": f["dyn_defined"], "tab_defined": f["tab_defined"]}
                     for f in files if f["root"] == "static"]

    # 8. Per format: candidates and how many reach `required` on defined symbols.
    fmt = collections.defaultdict(lambda: {"read": 0, "candidates": 0, "matched": 0})
    for doc in docs.values():
        for label, info in doc["roots"].items():
            for k, n in info["read"].items():
                fmt[k]["read"] += n
    for f in files:
        if f.get("candidate"):
            fmt[f["format"]]["candidates"] += 1
        if any(v["dyn"] >= v["required"] for k, v in (f.get("records") or {}).items() if not k.startswith("external")):
            fmt[f["format"]]["matched"] += 1
    pe = [f.get("pe_exports") for f in files if f["format"] == "pe" and f.get("pe_exports")]
    out["formats"] = dict(fmt)
    out["pe_exports"] = {"files": len(pe), "exports": sum(p["total"] for p in pe), "named": sum(p["named"] for p in pe)}

    for f in files:
        f.pop("_known", None)
    (M / "census.md").write_text(render(out, art))
    (M / "census.json").write_text(json.dumps(out, indent=1, sort_keys=True, default=sorted) + "\n")
    print(json.dumps({k: out[k] for k in ("known_answer", "fork_unique_symbols", "discriminators", "formats", "pe_exports")},
                     indent=1, default=sorted)[:6000])
    return 0


if __name__ == "__main__":
    sys.exit(main())
