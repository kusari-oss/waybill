#!/usr/bin/env python3
"""Spec 1675 (#1763), US1: overlay pins in the public Haskell corpus.

Run as `python3 -I -B overlay_pins.py --nixpkgs-cache DIR --goldens DIR
--target NAME CLONE GOLDEN [--target ...]`. Standard library only; no network.

For every `.nix` file under each clone, with `#` and `/* */` comments outside
strings removed, it lists every overlay pin:
  cabal2nix-file           a file reached by `callPackage ./x.nix`
  packages-from-directory  a file in a `packagesFromDirectory { directory = ./d; }`
  call-hackage             `callHackage "<name>" "<version>"`
  call-hackage-direct      `callHackageDirect { pkg; ver; sha256; }`
  package-source-overrides a string value in `packageSourceOverrides { ... }`

For each pin it records whether it sits inside an overlay binding (the rest
of the expression after `overrides =`, `extend`, `overrideScope`,
`packageOverrides =`, `composeExtensions`, `composeManyExtensions`, or a
two-argument lambda `a: b:`), whether its version is a literal, its source kind,
the version the pinned package set carries (read from the cached
`hackage-packages.nix`), and every version the target's committed golden
carries for that name. The golden column is waybill output, labelled so; it
is the closure's built version for `nix-closure-*` targets.
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import sys

LIT = re.compile(r'^"([^"$\\]*)"$')


def strip_comments(text):
    out, i, n = [], 0, len(text)
    while i < n:
        c = text[i]
        if c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append(text[i:j + 1]); i = j + 1
        elif text.startswith("''", i):
            j = text.find("''", i + 2)
            j = n if j < 0 else j + 2
            out.append(text[i:j]); i = j
        elif c == "#":
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            j = n if j < 0 else j + 2
            out.append("\n" * text.count("\n", i, j)); i = j
        else:
            out.append(c); i += 1
    return "".join(out)


def depths(text):
    """Nesting depth before each character, ignoring brackets in strings."""
    d, out, i, n, in_str = 0, [0] * (len(text) + 1), 0, len(text), False
    while i < n:
        out[i] = d
        c = text[i]
        if in_str:
            if c == "\\":
                out[i + 1] = d if i + 1 < n else d; i += 2; continue
            if c == '"':
                in_str = False
        elif c == '"':
            in_str = True
        elif c in "{[(":
            d += 1
        elif c in "}])":
            d -= 1
        i += 1
    out[n] = d
    return out


TRIGGER = re.compile(
    r"\boverrides\s*=|\bpackageOverrides\s*=|\.extend\b|\boverrideScope\b|"
    r"\bcomposeExtensions\b|\bcomposeManyExtensions\b|"
    r"\b[A-Za-z_][\w']*\s*:\s*[A-Za-z_][\w']*\s*:(?!/)")


WORD = re.compile(r"\b(let|in)\b")


def overlay_spans(text, dep):
    """(start, end) spans: from a trigger to the end of its expression, i.e.
    the point the depth drops below the trigger's, or the first `;` at its
    depth that closes no `let` binding opened after the trigger."""
    spans = []
    for m in TRIGGER.finditer(text):
        s, d = m.start(), dep[m.start()]
        e, lets = m.end(), 0
        while e < len(text):
            if dep[e] < d:
                break
            if dep[e] == d:
                w = WORD.match(text, e)
                if w and (e == 0 or not (text[e - 1].isalnum() or text[e - 1] in "_'-")):
                    lets += 1 if w.group(1) == "let" else -1 if lets else 0
                    e = w.end()
                    continue
                if text[e] == ";" and lets == 0:
                    break
            e += 1
        spans.append((s, e))
    return spans


def in_spans(pos, spans):
    return any(s <= pos < e for s, e in spans)


def value_literal(v):
    v = v.strip()
    m = LIT.match(v)
    return m.group(1) if m else None


def binding_name(text, pos):
    """The attribute a call at `pos` is bound to: `name = ... call`, with no
    `;`, `{` or `(` opened between them at a lower depth."""
    start = max(text.rfind(";", 0, pos), text.rfind("{", 0, pos), text.rfind("[", 0, pos))
    seg = text[start + 1:pos]
    # The last `name =`, not the first: a binding after `let` has the keyword
    # between it and the delimiter.
    ms = list(re.finditer(r'"?([A-Za-z_][\w\'-]*)"?\s*=(?!=)', seg))
    return ms[-1].group(1) if ms else None


def parse_cabal2nix(path):
    try:
        t = strip_comments(open(path, encoding="utf-8", errors="replace").read())
    except OSError:
        return None
    # cabal2nix's signature: the file is a function whose argument set names
    # `mkDerivation`, and it calls that argument bare. `stdenv.mkDerivation`
    # (any other builder) is not one.
    head = re.match(r"\s*\{([^}]*)\}\s*:", t)
    if not head or not re.search(r"(^|[\s,])mkDerivation([\s,]|$)", head.group(1)):
        return None
    call = re.search(r"(?<![\w.])mkDerivation\s*\{", t)
    if not call:
        return None
    body = t[call.end():]
    pname = re.search(r'\bpname\s*=\s*([^;]+);', body)
    version = re.search(r'\bversion\s*=\s*([^;]+);', body)
    if not pname:
        return None
    src = "hackage"
    srcm = re.search(r"\bsrc\s*=\s*([^;{]*)", body)
    if srcm:
        head = srcm.group(1)
        if re.search(r"fetchgit|fetchFromGitHub|fetchFromGitLab", head):
            src = "git"
        elif re.search(r"fetchurl", head) and re.search(r"mirror://hackage|hackage\.haskell\.org", body):
            src = "hackage"
        else:
            src = "other"
    return {
        "pname": value_literal(pname.group(1)) or pname.group(1).strip(),
        "version": value_literal(version.group(1)) if version else None,
        "version_literal": bool(version and value_literal(version.group(1)) is not None),
        "src": src,
        "has_sha256": bool(re.search(r"\bsha256\s*=", body)),
    }


def scan_target(root):
    pins, cabal2nix_files, referenced_files, cc2n = [], {}, set(), 0
    nix_files = []
    for d, dirs, files in os.walk(root):
        dirs[:] = [x for x in dirs if x != ".git"]
        nix_files += [os.path.join(d, f) for f in files if f.endswith(".nix")]
    for f in nix_files:
        info = parse_cabal2nix(f)
        if info:
            cabal2nix_files[os.path.relpath(f, root)] = info
    for f in sorted(nix_files):
        rel = os.path.relpath(f, root)
        t = strip_comments(open(f, encoding="utf-8", errors="replace").read())
        dep = depths(t)
        spans = overlay_spans(t, dep)
        here = os.path.dirname(f)
        for m in re.finditer(r"\bcallPackage\s+(\.{1,2}/[^\s;{}()\[\]]+)", t):
            target = os.path.normpath(os.path.join(here, m.group(1)))
            if os.path.isdir(target):
                target = os.path.join(target, "default.nix")
            trel = os.path.relpath(target, root)
            if trel not in cabal2nix_files:
                continue
            ov = in_spans(m.start(), spans)
            referenced_files.add(trel) if ov else None
            info = cabal2nix_files[trel]
            pins.append(dict(form="cabal2nix-file", file=trel, via=rel, overlay=ov,
                             attribute=binding_name(t, m.start()), **info))
        for m in re.finditer(r"\bpackagesFromDirectory\s*\{[^}]*?\bdirectory\s*=\s*([^;]+);", t):
            # `./d`, or a filter over one literal directory
            # (`lib.sourceFilesBySuffices ./d [ ".nix" ]`); a string is not a path.
            lits = re.findall(r"""(?:^|[^\w"./'-])(\.{1,2}/[^\s;\[\](){}"]+)""", m.group(1))
            if len(lits) != 1:
                continue
            d = os.path.normpath(os.path.join(here, lits[0]))
            ov = in_spans(m.start(), spans)
            for name in sorted(os.listdir(d)) if os.path.isdir(d) else []:
                if not name.endswith(".nix"):
                    continue
                trel = os.path.relpath(os.path.join(d, name), root)
                info = cabal2nix_files.get(trel)
                if not info:
                    continue
                referenced_files.add(trel) if ov else None
                pins.append(dict(form="packages-from-directory", file=trel, via=rel, overlay=ov,
                                 attribute=name[:-4], **info))
        for m in re.finditer(r"\bcallHackage\s+(\S+)\s+(\S+)", t):
            pins.append(dict(form="call-hackage", file=rel, via=rel, overlay=in_spans(m.start(), spans),
                             attribute=binding_name(t, m.start()), pname=value_literal(m.group(1)),
                             version=value_literal(m.group(2)),
                             version_literal=value_literal(m.group(2)) is not None,
                             src="hackage", has_sha256=False))
        for m in re.finditer(r"\bcallHackageDirect\s*\{([^}]*)\}", t):
            body = m.group(1)
            g = lambda k: re.search(r"\b%s\s*=\s*([^;]+);" % k, body)
            pkg, ver = g("pkg"), g("ver")
            pins.append(dict(form="call-hackage-direct", file=rel, via=rel, overlay=in_spans(m.start(), spans),
                             attribute=binding_name(t, m.start()),
                             pname=value_literal(pkg.group(1)) if pkg else None,
                             version=value_literal(ver.group(1)) if ver else None,
                             version_literal=bool(ver and value_literal(ver.group(1)) is not None),
                             src="hackage", has_sha256=bool(g("sha256"))))
        for m in re.finditer(r"\bpackageSourceOverrides\s*\{([^}]*)\}", t):
            for a in re.finditer(r'"?([A-Za-z_][\w\'-]*)"?\s*=\s*([^;]+);', m.group(1)):
                v = a.group(2).strip()
                if v.startswith(("./", "../", "/")):
                    continue
                pins.append(dict(form="package-source-overrides", file=rel, via=rel,
                                 overlay=in_spans(m.start(), spans), attribute=a.group(1),
                                 pname=a.group(1), version=value_literal(v),
                                 version_literal=value_literal(v) is not None,
                                 src="hackage", has_sha256=False))
        cc2n += sum(1 for m in re.finditer(r"\bcallCabal2nix(WithOptions)?\b", t) if in_spans(m.start(), spans))
    unreferenced = sorted(set(cabal2nix_files) - referenced_files)
    return pins, cabal2nix_files, unreferenced, cc2n


def package_set_versions(path, names):
    out = {}
    if not path or not os.path.exists(path):
        return out
    text = open(path, encoding="utf-8", errors="replace").read()
    for name in names:
        m = re.search(r'^  "?%s"? = callPackage\b' % re.escape(name), text, re.M)
        if not m:
            continue
        v = re.search(r'\bversion\s*=\s*"([^"]+)"', text[m.end():m.end() + 4000])
        if v:
            out[name] = v.group(1)
    return out


def golden_versions(golden_dir, name):
    path = os.path.join(golden_dir, "cdx.json")
    if not name or not os.path.exists(path):
        return []
    d = json.load(open(path))

    def walk(cs):
        for c in cs:
            yield c
            yield from walk(c.get("components", []))
    return sorted({c.get("purl", "") for c in walk(d.get("components", [])) if c.get("name") == name})


def flake_nixpkgs_rev(root):
    p = os.path.join(root, "flake.lock")
    if not os.path.exists(p):
        return None
    lock = json.load(open(p))
    nodes = lock["nodes"]
    ref = nodes[lock["root"]].get("inputs", {}).get("nixpkgs")
    return nodes.get(ref, {}).get("locked", {}).get("rev") if isinstance(ref, str) else None


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for b in iter(lambda: f.read(1 << 20), b""):
            h.update(b)
    return h.hexdigest()


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--nixpkgs-cache", required=True)
    ap.add_argument("--goldens", required=True)
    ap.add_argument("--target", nargs=3, action="append", metavar=("NAME", "CLONE", "GOLDEN"), required=True)
    a = ap.parse_args()
    report = {"run_date": datetime.datetime.now(datetime.timezone.utc).isoformat(timespec="seconds"),
              "probe_sha256": sha256(os.path.abspath(__file__)), "targets": []}
    for name, clone, golden in a.target:
        rev = flake_nixpkgs_rev(clone)
        ps_path = os.path.join(a.nixpkgs_cache, rev, "hackage-packages.nix") if rev else None
        pins, files, unreferenced, cc2n = scan_target(clone)
        names = {p["attribute"] for p in pins if p["attribute"]}
        psv = package_set_versions(ps_path, names)
        gdir = os.path.join(a.goldens, golden)
        rows = []
        for p in pins:
            rows.append(dict(p, package_set_version=psv.get(p["attribute"], "absent" if ps_path else "no-package-set"),
                             golden_purls_waybill_output=golden_versions(gdir, p["attribute"])))
        by_attr = {}
        for r in rows:
            if r["overlay"] and r["attribute"]:
                by_attr.setdefault(r["attribute"], []).append(r["file"])
        report["targets"].append({
            "target": name, "head": os.popen("git -C '%s' rev-parse HEAD" % clone).read().strip(),
            "nixpkgs_rev": rev,
            "package_set_sha256": sha256(ps_path) if ps_path and os.path.exists(ps_path) else None,
            "golden_cdx_sha256": sha256(os.path.join(gdir, "cdx.json")) if os.path.exists(os.path.join(gdir, "cdx.json")) else None,
            "cabal2nix_shaped_files": sorted(files),
            "pins": rows,
            "misread": {
                "non_literal_version": sum(1 for r in rows if r["overlay"] and not r["version_literal"]),
                "pname_differs_from_attribute": sum(1 for r in rows if r["overlay"] and r["attribute"] and r["pname"] and r["pname"] != r["attribute"]),
                "several_pins_one_name": sorted(k for k, v in by_attr.items() if len(set(v)) > 1),
                "cabal2nix_files_not_reached_from_an_overlay": unreferenced,
            },
            "call_cabal2nix_in_overlay_not_statically_readable": cc2n,
        })
    json.dump(report, sys.stdout, indent=1, sort_keys=True)
    print()


if __name__ == "__main__":
    main()
