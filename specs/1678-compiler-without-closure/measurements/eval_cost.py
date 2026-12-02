#!/usr/bin/env python3
"""Spec 1678 T006: what the compiler attribute adds to the --nix-eval evaluation.

    python3 -I -B eval_cost.py --rev <40-hex> --system x86_64-linux --runs 5 \
        --names-from <golden cdx.json> [--cold-store-root <dir>]

There is one variable, the added attribute. Arm A is the expression the tier
evaluates today: `versions_expr` in `eval/invoke.rs` at d1c1380e, reproduced
here. Arm B is the same expression plus
`compiler = tryEval pkgs.haskellPackages.ghc.version`. Both use the same
revision, system and names.

Runs alternate A, B, A, B so that drift hits both arms. With
`--cold-store-root`, each run uses a fresh `--store <root>/<arm><i>` and a
fresh XDG_CACHE_HOME, so nixpkgs is fetched every time.
"""

import argparse
import json
import os
import statistics
import subprocess
import tempfile
import time


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def names_from(golden):
    doc = json.load(open(golden, encoding="utf-8"))
    out = set()
    for c in walk(doc.get("components", [])):
        if c.get("purl", "").startswith("pkg:hackage/"):
            props = {p["name"]: p["value"] for p in c.get("properties", [])}
            # The tier asks about every Haskell component except the main
            # module(s) (`is_main_module`), which carry this source type.
            if "hackage-main-module" in props.values():
                continue
            out.add(c["name"])
    return sorted(out)


def expr(rev, system, names, with_compiler):
    lst = " ".join(f'"{n}"' for n in names)
    versions = (
        "builtins.listToAttrs (map (n: { name = n; value = ver n; }) [ " + lst + " ])"
    )
    body = versions
    if with_compiler:
        body = (
            "{ versions = " + versions + "; compiler = let r = builtins.tryEval "
            "hp.ghc.version; in if r.success then r.value else null; }"
        )
    return (
        "let\n"
        f'  pkgs = (builtins.getFlake "github:NixOS/nixpkgs/{rev}").legacyPackages.{system};\n'
        "  hp = pkgs.haskellPackages;\n"
        "  ver = n:\n"
        "    let r = builtins.tryEval (if hp ? ${n} then (hp.${n}.version or null) else null);\n"
        "    in if r.success then r.value else null;\n"
        f"in {body}"
    )


def run(e, store, cache_home):
    argv = ["nix", "eval", "--json", "--option", "allow-import-from-derivation", "false"]
    env = dict(os.environ)
    if store:
        argv += ["--store", store]
        env["XDG_CACHE_HOME"] = cache_home
    argv += ["--expr", e]
    t0 = time.monotonic()
    out = subprocess.run(argv, capture_output=True, text=True, env=env)
    dt = time.monotonic() - t0
    if out.returncode != 0:
        raise SystemExit(f"nix eval failed: {out.stderr.strip()[-400:]}")
    return dt, json.loads(out.stdout)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--rev", required=True)
    ap.add_argument("--system", default="x86_64-linux")
    ap.add_argument("--runs", type=int, default=5)
    ap.add_argument("--names-from", required=True)
    ap.add_argument("--cold-store-root")
    a = ap.parse_args()
    names = names_from(a.names_from)
    exprs = {"A": expr(a.rev, a.system, names, False), "B": expr(a.rev, a.system, names, True)}
    times = {"A": [], "B": []}
    compiler = None
    for i in range(a.runs):
        for arm in ("A", "B"):
            store = cache = None
            if a.cold_store_root:
                store = os.path.join(a.cold_store_root, f"{arm}{i}")
                cache = tempfile.mkdtemp(prefix=f"xdg-{arm}{i}-", dir=a.cold_store_root)
            dt, out = run(exprs[arm], store, cache)
            times[arm].append(dt)
            if arm == "B":
                compiler = out.get("compiler")
    mode = "cold (fresh --store and XDG_CACHE_HOME per run)" if a.cold_store_root else "warm"
    print(f"names: {len(names)}; revision {a.rev}; system {a.system}; mode {mode}; runs {a.runs} per arm")
    print(f"arm B compiler: {compiler}")
    for arm in ("A", "B"):
        t = times[arm]
        print(f"{arm}: min {min(t):.2f} s, median {statistics.median(t):.2f} s, max {max(t):.2f} s "
              f"({', '.join(f'{x:.2f}' for x in t)})")


if __name__ == "__main__":
    main()
