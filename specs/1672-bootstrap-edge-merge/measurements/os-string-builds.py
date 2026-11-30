"""Spec 1672 FR-001: every build of a package in a `nix derivation show -r`
capture, the GHC that compiled it, and who consumes it.

Reads the closure only, never waybill output. Run with `python3 -I -B`.

    os-string-builds.py <drv.json> [<path-info.json>] [--name os-string] [--boot-tsv <ghc_boot_libraries.tsv>]

The GHC of a derivation is the one `ghc-<X.Y.Z>` / `ghc-binary-<X.Y.Z>` store
path in its `nativeBuildInputs`, the rule of `closure_compilers.rs::compiler_of`
(`-ghc-` tried before `-ghc-binary-`, the remainder must start with a digit).
"""

import json
import re
import sys

GHC = re.compile(r"^[0-9a-z]{32}-ghc-(binary-)?([0-9][0-9.]*)$")


def basename(p):
    return p.rsplit("/", 1)[-1]


def load_drvs(path):
    doc = json.load(open(path))
    if isinstance(doc, dict) and "derivations" in doc and isinstance(doc["derivations"], dict):
        doc = doc["derivations"]
    return {basename(k): v for k, v in doc.items()}


def field_paths(drv, field):
    env = drv.get("env") or {}
    if field in env and isinstance(env[field], str):
        return env[field].split()
    sa = env.get("__json")
    if isinstance(sa, str):
        v = json.loads(sa).get(field)
        if isinstance(v, list):
            return [x for x in v if isinstance(x, str)]
        if isinstance(v, str):
            return v.split()
    return []


def ghcs(drv):
    found = set()
    for p in field_paths(drv, "nativeBuildInputs"):
        m = GHC.match(basename(p))
        if m:
            found.add(("ghc-binary-" if m.group(1) else "ghc-") + m.group(2))
    return found


def compiler(drv):
    g = ghcs(drv)
    return next(iter(g)) if len(g) == 1 else (None if not g else "AMBIGUOUS:" + ",".join(sorted(g)))


def input_drvs(drv):
    inp = drv.get("inputs")
    if isinstance(inp, dict) and isinstance(inp.get("drvs"), dict):
        return [basename(k) for k in inp["drvs"]]
    if isinstance(drv.get("inputDrvs"), dict):
        return [basename(k) for k in drv["inputDrvs"]]
    return []


def outs(drv):
    return [basename(o["path"]) for o in (drv.get("outputs") or {}).values() if isinstance(o, dict) and o.get("path")]


def runtime_set(path):
    doc = json.load(open(path))
    if isinstance(doc, dict):
        return {basename(k) for k in doc}
    return {basename(e["path"]) for e in doc if isinstance(e, dict) and "path" in e}


def main(argv):
    args, name, boot = [], "os-string", None
    it = iter(argv)
    for a in it:
        if a == "--name":
            name = next(it)
        elif a == "--boot-tsv":
            boot = next(it)
        else:
            args.append(a)
    drvs = load_drvs(args[0])
    runtime = None
    if len(args) > 1:
        try:
            runtime = runtime_set(args[1])
        except (OSError, ValueError):
            runtime = None
    env = lambda d, k: (d.get("env") or {}).get(k)
    mine = sorted(k for k, d in drvs.items() if (env(d, "pname") or "") == name)
    consumers = {k: [c for c, d in drvs.items() if k in input_drvs(d)] for k in mine}
    print(f"capture: {args[0]}  derivations: {len(drvs)}")
    print(f"runtime closure: {'not measured' if runtime is None else f'{len(runtime)} paths'}")
    for k in mine:
        d = drvs[k]
        rt = "not measured" if runtime is None else any(o in runtime for o in outs(d))
        print(f"\nBUILD {k}\n  version: {env(d, 'version')}\n  ghc: {compiler(d)}\n  runtime: {rt}")
        for c in sorted(consumers[k]):
            cd = drvs[c]
            print(f"  consumer: {env(cd, 'pname') or cd.get('name')}@{env(cd, 'version')}  ghc: {compiler(cd)}  ({c})")
    if not mine:
        print(f"\nno derivation with pname {name}")
    # Every GHC in the closure and, from the boot table, the version each ships.
    seen = sorted({g for d in drvs.values() for g in ghcs(d)})
    print(f"\ncompilers seen: {seen}")
    if boot:
        rows = [l.rstrip("\n").split("\t") for l in open(boot) if l.strip() and not l.startswith("#")]
        for g in seen:
            v = g.rsplit("-", 1)[-1]
            hit = [r[2] for r in rows if r[0] == v and r[1] == name]
            print(f"  {g} ships {name}: {hit[0] if hit else 'absent'}")


if __name__ == "__main__":
    main(sys.argv[1:])
