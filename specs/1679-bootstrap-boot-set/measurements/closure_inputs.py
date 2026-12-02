#!/usr/bin/env python3
"""Spec 1679 (1b, research R3): which closure components take the bootstrap
compiler as an input, read from the committed closure goldens.

    python3 -I -B closure_inputs.py <public_corpus dir>

A closure golden's CycloneDX `dependencies` project each derivation's inputs
(spec 1280), so a component whose `dependsOn` names the bootstrap compiler's
component (`pkg:generic/ghc-binary@<version>`) is a derivation built with it.
Also reports which of those components has a `Cabal` input, split by
whether a compiler supplies it (the component carries C218) or not; and
hadrian's inputs. With no Cabal input that no compiler supplies, `Setup.hs`
and any `Cabal` import resolve against a compiler's own package database
(research R4). Reads only committed files; prints
each input's sha256.
"""

import hashlib
import json
import os
import sys

C218 = "waybill:boot-library-compiler"


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def main():
    corpus = sys.argv[1]
    for target in sorted(os.listdir(corpus)):
        if not target.startswith("nix-closure-"):
            continue
        f = os.path.join(corpus, target, "cdx.json")
        raw = open(f, "rb").read()
        doc = json.loads(raw)
        comps = {c["bom-ref"]: c for c in walk(doc.get("components", [])) if "bom-ref" in c}
        ident = {r: (c.get("purl") or c.get("name") or r) for r, c in comps.items()}
        boot = {r for r, c in comps.items() if (c.get("purl") or "").startswith("pkg:generic/ghc-binary@")}
        hadrian = {r for r, c in comps.items() if (c.get("purl") or "").startswith("pkg:generic/hadrian@")}
        users = sorted(
            ident[d["ref"]] for d in doc.get("dependencies", []) if d["ref"] in comps and boot & set(d.get("dependsOn", []))
        )
        h_inputs = sorted(
            ident[t] for d in doc.get("dependencies", []) if d["ref"] in hadrian for t in d.get("dependsOn", []) if t in comps
        )
        print(f"## {target} (cdx.json sha256 {hashlib.sha256(raw).hexdigest()})")
        print(f"bootstrap compiler component(s): {sorted(ident[r] for r in boot)}")
        user_refs = [d for d in doc.get("dependencies", []) if d["ref"] in comps and boot & set(d.get("dependsOn", []))]
        def cabal_inputs(d):
            out = []
            for t in d.get("dependsOn", []):
                c = comps.get(t)
                if c and (c.get("purl") or "").startswith("pkg:hackage/Cabal@"):
                    out.append(f"{c['purl']}(C218={props(c).get(C218) or 'none'})")
            return out

        compiler_cabal = {ident[d["ref"]]: cabal_inputs(d) for d in user_refs if cabal_inputs(d)}
        separate = {k: v for k, v in compiler_cabal.items() if any("C218=none" in x for x in v)}
        print(f"components taking it as an input: {len(users)}")
        print(f"  with a Cabal input a compiler supplies (C218): {compiler_cabal or 'none'}")
        print(f"  with a Cabal input no compiler supplies (no C218): {separate or 'none'}")
        for u in users:
            print(f"  {u}")
        cabal = [i for i in h_inputs if i.startswith("pkg:hackage/Cabal@")]
        print(f"hadrian inputs: {len(h_inputs)}; Cabal components among them: {cabal or 'none'}")
        for i in h_inputs:
            print(f"  {i}")
        print()


if __name__ == "__main__":
    main()
