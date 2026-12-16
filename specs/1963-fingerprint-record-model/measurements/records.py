"""Spec 1963 T002: the 29 current fingerprint records as one data file.

Inputs (read at the commit this file is committed at):
- waybill-cli/src/scan_fs/binary/symbol_fingerprint.rs  `FINGERPRINTS` (7)
- waybill-cli/src/scan_fs/binary/bundled_fingerprints.rs `BUNDLED_LIBRARIES` (15)
- kusari-sandbox/waybill-fingerprints `corpus/` (7 version-1 records plus the
  index) at the commit `tests/fingerprints.rev` pins, fetched over HTTPS from
  raw.githubusercontent.com.
- waybill-cli/src/scan_fs/binary/identity/snapshot/libraries/*.json, spec
  1962's 18 library entries: each banner (prefix, grammar, boundary) and
  anchor, carried for the census's version-string discriminator.

Run from the repository root:
    python3 -I -B specs/1963-fingerprint-record-model/measurements/records.py

Writes specs/1963-fingerprint-record-model/measurements/records.json.

The Rust tables are read with a parser that accepts only the shapes the two
tables use and fails on anything else. Known answers it must reproduce before
writing (memory: validate a probe against known-good input):
- 7 built-in and 15 bundled records, in that order;
- openssl's 10 symbols beginning `OPENSSL_init_ssl` with `required` 8, and
  expat's 12 symbols with `required` 6 and tag `R_2_7_1`, read by hand from the
  source;
- each of the 7 external records' symbols and `min_symbols` equal the built-in
  record of the same library (milestone 108 copied them; checked, not assumed).
"""

import hashlib
import json
import pathlib
import re
import sys
import urllib.request

ROOT = pathlib.Path.cwd()
BUILTIN = ROOT / "waybill-cli/src/scan_fs/binary/symbol_fingerprint.rs"
BUNDLED = ROOT / "waybill-cli/src/scan_fs/binary/bundled_fingerprints.rs"
PIN = ROOT / "tests/fingerprints.rev"
SNAPSHOT = ROOT / "waybill-cli/src/scan_fs/binary/identity/snapshot/libraries"
OUT = ROOT / "specs/1963-fingerprint-record-model/measurements/records.json"
RAW = "https://raw.githubusercontent.com/kusari-sandbox/waybill-fingerprints/{rev}/corpus/{name}"

STR = re.compile(r'"((?:[^"\\]|\\.)*)"')


def sha256(b):
    return hashlib.sha256(b).hexdigest()


def block(text, start):
    """The text between `start` and the `];` that closes its array."""
    i = text.index(start) + len(start)
    depth = 1
    j = i
    while depth:
        c = text[j]
        if c == "[":
            depth += 1
        elif c == "]":
            depth -= 1
        j += 1
    return text[i : j - 1]


def entries(body, struct):
    """Split an array body into `struct { ... }` bodies at brace depth 1."""
    out, i = [], 0
    while True:
        k = body.find(struct + " {", i)
        if k < 0:
            return out
        j = body.index("{", k) + 1
        depth = 1
        while depth:
            depth += {"{": 1, "}": -1}.get(body[j], 0)
            j += 1
        out.append(body[body.index("{", k) + 1 : j - 1])
        i = j


def field(body, name, kind):
    if kind == "str":
        m = re.search(rf"\b{name}:\s*\"([^\"]*)\"\s*,", body)
    elif kind == "usize":
        m = re.search(rf"\b{name}:\s*(\d+)\s*,", body)
    elif kind == "strs":
        m = re.search(rf"\b{name}:\s*&\[(.*?)\]\s*,", body, re.S)
    if not m:
        raise SystemExit(f"FAIL: field {name} not found in:\n{body}")
    if kind == "usize":
        return int(m.group(1))
    if kind == "strs":
        inner = m.group(1)
        vals = STR.findall(inner)
        # Nothing but strings, commas, whitespace and line comments.
        rest = STR.sub("", inner)
        rest = re.sub(r"//[^\n]*", "", rest)
        if rest.replace(",", "").strip():
            raise SystemExit(f"FAIL: unexpected tokens in {name}: {rest!r}")
        return vals
    return m.group(1)


def builtin():
    text = BUILTIN.read_text()
    body = block(text, "const FINGERPRINTS: &[SymbolFingerprint] = &[")
    recs = []
    for e in entries(body, "SymbolFingerprint"):
        lib = field(e, "library", "str")
        recs.append({
            "source": "built-in",
            "slug": lib,
            "purl": f"pkg:generic/{lib}",
            "symbols": field(e, "symbols", "strs"),
            "required": field(e, "required", "usize"),
        })
    return recs, sha256(BUILTIN.read_bytes())


def bundled():
    text = BUNDLED.read_text()
    body = block(text, "pub(crate) const BUNDLED_LIBRARIES: &[BundledFingerprint] = &[")
    recs = []
    for e in entries(body, "BundledFingerprint"):
        lib = field(e, "library", "str")
        prov = e[e.index("Provenance {") :]
        recs.append({
            "source": "bundled",
            "slug": lib,
            "purl": f"pkg:generic/{lib}",
            "symbols": field(e, "symbols", "strs"),
            "required": field(e, "required", "usize"),
            "record_names": field(e, "record_names", "strs"),
            "provenance": {k: field(prov, k, "str") for k in ("project", "tag", "file", "sha256")},
        })
    return recs, sha256(BUNDLED.read_bytes())


def fetch(rev, name):
    with urllib.request.urlopen(RAW.format(rev=rev, name=name), timeout=60) as r:
        return r.read()


def external():
    rev = PIN.read_text().strip()
    if not re.fullmatch(r"[0-9a-f]{40}", rev):
        raise SystemExit(f"FAIL: pin is not a commit: {rev!r}")
    raw_index = fetch(rev, "index.json")
    index = json.loads(raw_index)
    files = {"index.json": sha256(raw_index)}
    recs = []
    for ent in index["entries"]:
        raw = fetch(rev, ent["path"])
        files[ent["path"]] = sha256(raw)
        d = json.loads(raw)
        expected = {"library", "symbols", "min_symbols", "target_purl", "version_hint", "notes"}
        if set(d) != expected:
            raise SystemExit(f"FAIL: {ent['path']} keys {sorted(d)} != {sorted(expected)}")
        recs.append({
            "source": "external",
            "slug": d["library"],
            "purl": d["target_purl"],
            "symbols": d["symbols"],
            "required": d["min_symbols"],
            "version_hint": d["version_hint"],
        })
    return recs, rev, files


def library_entries():
    out = {}
    for f in sorted(SNAPSHOT.glob("*.json")):
        if f.name == "index.json":
            continue
        d = json.loads(f.read_text())
        out[d["slug"]] = {k: d[k] for k in ("names", "banner", "anchor") if k in d}
    return out, {f.name: sha256(f.read_bytes()) for f in sorted(SNAPSHOT.glob("*.json"))}


def main():
    b7, b7_sha = builtin()
    b15, b15_sha = bundled()
    e7, rev, files = external()
    libs, lib_files = library_entries()
    assert len(libs) == 18, sorted(libs)
    assert libs["openssl"]["banner"]["prefix"] == "OpenSSL ", libs["openssl"]

    # Known answers, read by hand from the sources.
    assert [r["slug"] for r in b7] == ["openssl", "zlib", "libcurl", "sqlite", "pcre", "pcre2", "gnutls"], b7
    assert len(b15) == 15, len(b15)
    o = b7[0]
    assert o["symbols"][0] == "OPENSSL_init_ssl" and len(o["symbols"]) == 10 and o["required"] == 8, o
    x = b15[0]
    assert x["slug"] == "expat" and len(x["symbols"]) == 12 and x["required"] == 6, x
    assert x["provenance"]["tag"] == "R_2_7_1", x
    assert len(e7) == 7, len(e7)
    by = {r["slug"]: r for r in b7}
    same = {r["slug"]: (r["symbols"] == by[r["slug"]]["symbols"] and r["required"] == by[r["slug"]]["required"]) for r in e7}

    out = {
        "schema": "records-1963/v1",
        "sources": {
            "symbol_fingerprint.rs": b7_sha,
            "bundled_fingerprints.rs": b15_sha,
            "corpus_rev": rev,
            "corpus_files": files,
            "identity_snapshot_files": lib_files,
        },
        "library_entries": libs,
        "external_equals_builtin": same,
        "records": b7 + b15 + e7,
    }
    OUT.write_text(json.dumps(out, indent=1, sort_keys=True) + "\n")
    print(f"records: built-in {len(b7)}, bundled {len(b15)}, external {len(e7)}; "
          f"external equal to built-in: {sum(same.values())}/{len(same)}; "
          f"library entries {len(libs)} ({sum('banner' in v for v in libs.values())} with a banner)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
