"""Spec 1970 (T002): predict the census Cellar document after the change.

Usage: python3 -I -B predict_cellar.py <main-cellar.cdx.json> <empty-scratch-dir> <out.json>

Downloads each cached `.gem` the document reports as a `pkg:generic/<file>.gem?file-sha256=`
component from rubygems.org, requires its SHA-256 to equal that `file-sha256`, and reads its
`metadata.gz` (name, version, licenses) with a small YAML reader that accepts only the shape
RubyGems writes (`name:`, a `version:` mapping, a `licenses:` list).
"""
import gzip, hashlib, io, json, pathlib, re, sys, tarfile, urllib.request

doc = json.load(open(sys.argv[1]))
scratch = pathlib.Path(sys.argv[2]); out_path = sys.argv[3]


def all_components(d):
    stack = [d.get("metadata", {}).get("component")] + list(d.get("components", []))
    while stack:
        c = stack.pop()
        if not c:
            continue
        yield c
        stack.extend(c.get("components", []))


def prop(c, name):
    return next((p["value"] for p in c.get("properties", []) if p["name"] == name), None)


comps = list(all_components(doc))
by_purl = {c["purl"]: c for c in comps if "purl" in c}
gem_files = sorted(p for p in by_purl if re.match(r"pkg:generic/[^@?]+\.gem\?file-sha256=", p))


def metadata(gem_bytes):
    with tarfile.open(fileobj=io.BytesIO(gem_bytes), mode="r:") as t:
        text = gzip.decompress(t.extractfile("metadata.gz").read()).decode()
    name = re.search(r"^name: (.+)$", text, re.M).group(1).strip()
    version = re.search(r"^version: !ruby/object:Gem::Version\n\s+version: (.+)$", text, re.M).group(1).strip()
    lic = re.search(r"^licenses:\n((?:- .*\n)+)", text, re.M)
    licenses = [l[2:].strip().strip("'\"") for l in lic.group(1).splitlines()] if lic else []
    return name, version, licenses


rows = []
for purl in gem_files:
    file = purl.split("/", 1)[1].split("?")[0]
    want = purl.split("file-sha256=")[1]
    path = scratch / file
    if not path.exists():
        urllib.request.urlretrieve(f"https://rubygems.org/downloads/{file}", path)
    data = path.read_bytes()
    got = hashlib.sha256(data).hexdigest()
    if got != want:
        sys.exit(f"SHA-256 differs for {file}: census {want}, rubygems.org {got}")
    name, version, licenses = metadata(data)
    installed = f"pkg:gem/{name}@{version}"
    assert installed in by_purl, f"no installed {installed}"
    cache_path = next(json.loads(prop(c, "waybill:source-files"))[0] for c in comps
                      if c.get("purl") == purl)
    rows.append({
        "archive": file, "installed": installed, "cache_path": cache_path,
        "sha256": got, "sha512": hashlib.sha512(data).hexdigest(),
        "licenses": licenses,
        "installed_licenses_before": by_purl[installed].get("licenses"),
    })

removed = sorted(gem_files
                 + [p for p in by_purl if re.match(r"pkg:gem/[^@]+@0\.0\.0-unknown$", p)]
                 + [p for p in by_purl if p == "pkg:generic/47@0.0.0-unknown"]
                 + [p for p in by_purl if p.startswith("pkg:generic/data.tar.gz?file-sha256=")
                    and ".gem!" in (prop(by_purl[p], "waybill:source-files") or "")])
root = doc["metadata"]["component"]
root_deps = next(d["dependsOn"] for d in doc["dependencies"] if d["ref"] == root["bom-ref"])
main_modules = sorted({c["purl"] for c in comps if prop(c, "waybill:component-role") == "main-module"})
props = {p["name"]: p["value"] for p in doc["metadata"].get("properties", [])}
prediction = {
    "gems": rows,
    "removed": removed,
    "root": {"before": root["purl"], "after_heuristic": "synthetic-placeholder",
             "losers": sorted(set(main_modules) - set(removed) - {"pkg:gem/resolv-replace@0.1.1"})},
    "resolv_replace_main_module_after": False,
    "file_tier_naming_a_gem": 0,
    "root_depends_on_after": sorted(set(root_deps) - set(removed)),
    "graph_completeness": props.get("waybill:graph-completeness"),
    "graph_completeness_reason": props.get("waybill:graph-completeness-reason"),
    "orphan_reasons": {c["purl"]: prop(c, "waybill:orphan-reason") for c in comps
                       if "purl" in c and c["purl"] not in removed and prop(c, "waybill:orphan-reason")},
    "compositions": doc.get("compositions"),
}


# The unreachable count is the binary's, not modelled here (a reimplementation of
# the completeness walk gave 4,123 against the document's 3,686). Predicted as bounds
# the census checker can test: the count falls by at most the number removed, and no
# remaining component gains or changes an orphan reason.
m = re.search(r"(\d+) component\(s\) not reachable", prediction["graph_completeness_reason"] or "")
prediction["unreachable_before"] = int(m.group(1)) if m else None
prediction["unreachable_after_bounds"] = [prediction["unreachable_before"] - len(removed), prediction["unreachable_before"]] if m else None
json.dump(prediction, open(out_path, "w"), indent=1, sort_keys=True)
print(f"{len(rows)} gems verified against the census; {len(removed)} components predicted removed; "
      f"{len(prediction['root']['losers'])} main modules remain; root targets {len(root_deps)} -> "
      f"{len(prediction['root_depends_on_after'])}; {sum(1 for r in rows if r['licenses'])} gems declare licences")
