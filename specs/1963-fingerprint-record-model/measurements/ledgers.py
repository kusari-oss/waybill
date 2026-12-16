"""Spec 1963 T007: version ranges from the libraries' own symbol ledgers.

Sources, fetched over HTTPS (each recorded with its tag's commit and the
file's SHA-256):
- OpenSSL `util/libcrypto.num` and `util/libssl.num` at OpenSSL_1_1_1w (the
  last 1.1 release), openssl-3.6.5 (the last 3.x release) and openssl-4.1.1.
  Each line is `name number introduced-in STATUS::KIND:features`; a symbol
  whose status is not EXIST is listed but not exported.
- the same two files at the last release of every OpenSSL minor series
  (`MINOR_TAGS`, from `git ls-remote --tags`, 2026-12-15). A symbol's
  introduction label can change between branches: `EVP_CIPHER_CTX_dup` is
  3.1.0 in the 3.1.8 ledger and 3.2.0 in the 3.6.5 one. So each minor's own
  exported set is kept, and versions.py compares sets, not labels.
- zlib `zlib.map` at v1.4, whose version nodes (`ZLIB_<v> { ... }`) list the
  symbols each release introduced from 1.2.0 on. Symbols older than 1.2.0
  (`deflate`, `inflate`, ...) are in no node; a node's `local:` names are not
  exported.

Run from the repository root:
    python3 -I -B specs/1963-fingerprint-record-model/measurements/ledgers.py

Writes measurements/ledgers.json (per library and series, each symbol's
introducing version and status) and measurements/ledgers.md (counts).

What a ledger says, and nothing more:
- within one series, a defined symbol introduced at V gives a lower bound V;
  every symbol of the next introduction V' being absent suggests an upper
  bound V' (absence can also mean a feature was configured out, so T009 tests
  it on real binaries before anything is concluded);
- across series, the symbols one series exports and the other does not.
The ranges themselves are computed in T009 (versions.py) and checked there
against binaries of known version.
"""

import hashlib
import json
import pathlib
import re
import subprocess
import sys
import urllib.request

OUT = pathlib.Path("specs/1963-fingerprint-record-model/measurements")
OPENSSL = "https://raw.githubusercontent.com/openssl/openssl/{tag}/util/{file}"
ZLIB = "https://raw.githubusercontent.com/madler/zlib/{tag}/zlib.map"
OPENSSL_TAGS = {"1.1": "OpenSSL_1_1_1w", "3": "openssl-3.6.5", "4": "openssl-4.1.1"}
ZLIB_TAG = "v1.4"
MINOR_TAGS = {"1.1": "OpenSSL_1_1_1w", "3.0": "openssl-3.0.22", "3.1": "openssl-3.1.8", "3.2": "openssl-3.2.6",
              "3.3": "openssl-3.3.7", "3.4": "openssl-3.4.8", "3.5": "openssl-3.5.10", "3.6": "openssl-3.6.5",
              "4.0": "openssl-4.0.4", "4.1": "openssl-4.1.1"}
NUM = re.compile(r"^(\S+)\s+(\d+)\s+(\S+)\s+(\S+)")
NODE = re.compile(r"^(ZLIB_[0-9.]+)\s*\{(.*?)\}", re.S | re.M)


def fetch(url):
    with urllib.request.urlopen(url, timeout=60) as r:
        return r.read()


def commit(repo, tag):
    out = subprocess.run(["git", "ls-remote", f"https://github.com/{repo}", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}"],
                         capture_output=True, text=True, check=True).stdout.split()
    shas = dict(zip(out[1::2], out[0::2]))
    return shas.get(f"refs/tags/{tag}^{{}}") or shas[f"refs/tags/{tag}"]


def version_key(v):
    """'3_0_0' / '1_1_0d' / '1.2.0.8' -> sortable tuple."""
    parts = re.split(r"[._]", v)
    key = []
    for p in parts:
        m = re.fullmatch(r"(\d+)([a-z]?)", p)
        key.append((int(m.group(1)), m.group(2)) if m else (0, p))
    return tuple(key)


def openssl():
    lib, sources = {}, {}
    for series, tag in OPENSSL_TAGS.items():
        sha = commit("openssl/openssl", tag)
        for file in ("libcrypto.num", "libssl.num"):
            raw = fetch(OPENSSL.format(tag=tag, file=file))
            sources[f"openssl {tag} {file}"] = {"commit": sha, "sha256": hashlib.sha256(raw).hexdigest()}
            syms = {}
            for line in raw.decode().splitlines():
                m = NUM.match(line)
                if not m or line.startswith("#"):
                    continue
                name, _num, ver, status = m.groups()
                syms[name] = {"introduced": ver.replace("_", "."), "exist": status.startswith("EXIST")}
            lib.setdefault(file.removesuffix(".num"), {})[series] = syms
    return lib, sources


def openssl_minors():
    """Per minor series, the symbols its last release exports, per file."""
    out, sources = {}, {}
    for minor, tag in MINOR_TAGS.items():
        sha = commit("openssl/openssl", tag)
        for file in ("libcrypto.num", "libssl.num"):
            raw = fetch(OPENSSL.format(tag=tag, file=file))
            sources[f"openssl {tag} {file}"] = {"commit": sha, "sha256": hashlib.sha256(raw).hexdigest()}
            exported = sorted(m.group(1) for m in map(NUM.match, raw.decode().splitlines())
                              if m and m.group(4).startswith("EXIST"))
            out.setdefault(file.removesuffix(".num"), {})[minor] = exported
    return out, sources


def zlib():
    raw = fetch(ZLIB.format(tag=ZLIB_TAG))
    sha = commit("madler/zlib", ZLIB_TAG)
    syms = {}
    for node, body in NODE.findall(raw.decode()):
        # Only exported names: drop a node's `local:` section.
        body = body.split("local:", 1)[0].replace("global:", "")
        for name in re.findall(r"([A-Za-z_][A-Za-z0-9_]*)\s*;", body):
            syms.setdefault(name, {"introduced": node.removeprefix("ZLIB_"), "exist": True})
    return {"libz": {"1": syms}}, {f"zlib {ZLIB_TAG} zlib.map": {"commit": sha, "sha256": hashlib.sha256(raw).hexdigest()}}


def main():
    o, osrc = openssl()
    z, zsrc = zlib()
    minors, msrc = openssl_minors()
    ledgers = {**o, **z}
    # Known answers, measured at plan time (research R4).
    c3 = ledgers["libcrypto"]["3"]
    assert sum(1 for s in c3.values() if s["introduced"] == "3.0.0") == 5427, "3.0.0 count moved"
    z1 = ledgers["libz"]["1"]
    assert z1["compressBound"]["introduced"] == "1.2.0" and z1["deflatePrime"]["introduced"] == "1.2.0.8", z1
    assert "deflate_copyright" not in z1 and "deflate" not in z1, "local or base symbols read as introduced"
    assert "EVP_CIPHER_CTX_dup" in minors["libcrypto"]["3.1"] and "EVP_CIPHER_CTX_dup" not in minors["libcrypto"]["3.0"]
    # Each minor as additions and removals over the one before it (order by
    # version): the same sets, a fifth of the size.
    deltas = {}
    for lib, by_minor in minors.items():
        prev, d = set(), {}
        for m in sorted(by_minor, key=lambda x: tuple(int(p) for p in x.split("."))):
            cur = set(by_minor[m])
            d[m] = {"added": sorted(cur - prev), "removed": sorted(prev - cur)}
            prev = cur
        deltas[lib] = d
    (OUT / "ledgers.json").write_text(json.dumps({"sources": {**osrc, **zsrc, **msrc}, "ledgers": ledgers,
                                                  "openssl_minor_deltas": deltas}, sort_keys=True,
                                                 separators=(",", ":")) + "\n")

    lines = ["# Symbol ledgers (spec 1963 T007)", "",
             "Generated by `ledgers.py`; sources and their commits are in `ledgers.json`.", ""]
    for lib, by_series in ledgers.items():
        for series, syms in sorted(by_series.items()):
            counts = {}
            for s in syms.values():
                k = (s["introduced"], s["exist"])
                counts[k] = counts.get(k, 0) + 1
            versions = sorted({k[0] for k in counts}, key=version_key)
            lines.append(f"## {lib}, series {series}")
            lines.append("")
            lines.append("| introduced at | exported | listed, not exported |")
            lines.append("|---|---|---|")
            for v in versions:
                lines.append(f"| {v} | {counts.get((v, True), 0)} | {counts.get((v, False), 0)} |")
            lines.append("")
    # Across OpenSSL series: what one exports and the other does not.
    lines.append("## OpenSSL across series (exported symbols only)")
    lines.append("")
    lines.append("| library | only in 1.1 | only in 3 | in both | only in 3 vs 4 | only in 4 vs 3 |")
    lines.append("|---|---|---|---|---|---|")
    for lib in ("libcrypto", "libssl"):
        e = {s: {n for n, v in ledgers[lib][s].items() if v["exist"]} for s in OPENSSL_TAGS}
        lines.append(f"| {lib} | {len(e['1.1'] - e['3'])} | {len(e['3'] - e['1.1'])} | {len(e['1.1'] & e['3'])} "
                     f"| {len(e['3'] - e['4'])} | {len(e['4'] - e['3'])} |")
    lines.append("")
    (OUT / "ledgers.md").write_text("\n".join(lines))
    print("\n".join(lines[-6:]))
    return 0


if __name__ == "__main__":
    sys.exit(main())
