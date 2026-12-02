#!/usr/bin/env python3
"""Spec 1678, User Story 1 (FR-001): the boot-library gap without the closure.

Run as:

    python3 -I -B probe.py --repo <waybill checkout> --snapshot-cache <dir> \
        [--nix-eval] [--system x86_64-linux] NAME=CHECKOUT [NAME=CHECKOUT ...]

For each named public-corpus Haskell target, it reads the committed golden
(`<repo>/waybill-cli/tests/fixtures/public_corpus/<NAME>/cdx.json`) and the
target's checkout, and reports:

1. The Hackage components with no version, by C170 reason, and the
   `compiler-supplied` ones by name.
2. The compiler each source names:
   - the flake text (series, package-set reference);
   - Nix evaluation of `<set>.ghc.version` at the pinned nixpkgs, only with
     `--nix-eval`;
   - Stack: the `compiler:` key, a compiler-only snapshot, a custom snapshot
     file's `compiler:`, and the locked remote snapshot. The locked snapshot is
     retrieved, checked against the lock's sha256 and size, and cached by sha256.
3. How many `compiler-supplied` names that compiler's table row holds, and
   which are in the union only because of another series.
4. `with-compiler:` occurrences in `cabal.project*`.
5. The predicted golden changes under the corpus's offline scan. Spec 1678
   changes the Stack source and C219; evaluation does not run offline.

Everything is computed from the files named. No waybill code is run. The
`--nix-eval` evaluation is of nixpkgs at the pinned revision, never of the
target's own flake. Every input file is listed with its sha256.
"""

import argparse
import datetime
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import urllib.request

REASON_STACK_NO_LOCK = "declared in stack.yaml / .cabal; no stack.yaml.lock fallback"
REASON_STACK_SNAPSHOT = (
    "declared in .cabal / package.yaml; the Stack snapshot sets its version, "
    "and snapshot package lists are not read"
)
REASON_STACK_BOOT = "supplied by the GHC the Stack snapshot names; compiler not established"
TABLE_REL = "waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv"
LINUX = "x86_64-linux"
SKIP_DIRS = {".git", "node_modules", "dist-newstyle", ".stack-work"}

INPUTS = []  # (label, path) for the sha256 listing


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 16), b""):
            h.update(chunk)
    return h.hexdigest()


def note_input(label, path):
    INPUTS.append((label, path))


# --- the boot-library table -------------------------------------------------

def load_table(repo):
    path = os.path.join(repo, TABLE_REL)
    note_input("boot-library table", path)
    table = {}
    observed = None
    with open(path, encoding="utf-8") as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("# observed:"):
                observed = line.split(":", 1)[1].strip()
            if not line or line.startswith("#") or line.startswith("ghc\t"):
                continue
            rel, lib, ver, _src, platform = line.split("\t")
            table.setdefault(rel, {})[lib] = (ver, platform)
    return table, observed


def table_union(table):
    names = set()
    for libs in table.values():
        names.update(libs)
    return names


def version_of(table, release, name, system):
    row = table.get(release, {}).get(name)
    if row is None:
        return None
    ver, platform = row
    if platform == "windows" and not (system.endswith("-windows") or system.endswith("-mingw32")):
        return None
    return ver


# --- the golden ----------------------------------------------------------------

def walk(components):
    for c in components:
        yield c
        yield from walk(c.get("components", []))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def load_golden(repo, name):
    path = os.path.join(repo, "waybill-cli/tests/fixtures/public_corpus", name, "cdx.json")
    note_input(f"golden {name}", path)
    with open(path, encoding="utf-8") as f:
        doc = json.load(f)
    meta = {p["name"]: p["value"] for p in doc.get("metadata", {}).get("properties", [])}
    hackage = []
    for c in walk(doc.get("components", [])):
        purl = c.get("purl", "")
        if not purl.startswith("pkg:hackage/"):
            continue
        p = props(c)
        try:
            files = json.loads(p.get("waybill:source-files", "[]"))
        except json.JSONDecodeError:
            files = []
        hackage.append({
            "name": c.get("name", ""),
            "purl": purl,
            "version": c.get("version", ""),
            "c170": p.get("waybill:haskell-version-unresolved-reason"),
            "c151": p.get("waybill:unresolved-reason"),
            "c218": p.get("waybill:boot-library-compiler"),
            "tier": p.get("waybill:sbom-tier"),
            "files": files,
        })
    return meta, hackage


# --- sources: the flake ------------------------------------------------------

KNOWN_SERIES = ["9.16.x", "9.14.x", "9.12.x", "9.10.x", "9.8.x", "9.6.x", "9.4.x", "9.0.x"]


def flake_text_sources(root):
    path = os.path.join(root, "flake.nix")
    if not os.path.isfile(path):
        return None
    note_input("flake.nix", path)
    text = open(path, encoding="utf-8", errors="replace").read()
    series = [s for s in KNOWN_SERIES if "ghc" + s[:-2].replace(".", "") in text]
    non_literal = bool(re.search(r'haskell\.packages\.(\$\{|"\$\{)', text))
    literal = set()
    for m in re.finditer(r'haskell\.packages\.(?:"([A-Za-z0-9_.-]+)"|([A-Za-z0-9_-]+))', text):
        literal.add(m.group(1) or m.group(2))
    has_hp = bool(re.search(r"\bhaskellPackages\b", text))
    hp_lines = [i + 1 for i, l in enumerate(text.splitlines()) if re.search(r"\bhaskellPackages\b", l)]
    if non_literal:
        ref = ("not-literal", None)
    elif len(literal) > 1:
        ref = ("several", sorted(literal))
    elif len(literal) == 1:
        ref = ("named", next(iter(literal)))
    elif has_hp:
        ref = ("haskellPackages", None)
    else:
        ref = ("not-named", None)
    return {"series": series, "ref": ref, "hp_lines": hp_lines}


def pinned_nixpkgs(root):
    path = os.path.join(root, "flake.lock")
    if not os.path.isfile(path):
        return None
    note_input("flake.lock", path)
    lock = json.load(open(path, encoding="utf-8"))
    nodes = lock.get("nodes", {})
    root_node = nodes.get(lock.get("root", "root"), {})
    target = root_node.get("inputs", {}).get("nixpkgs")
    if not isinstance(target, str):
        return None
    locked = nodes.get(target, {}).get("locked", {})
    if locked.get("type") != "github" or not locked.get("rev"):
        return None
    return locked["owner"], locked["repo"], locked["rev"]


def nix_eval_compiler(pin, ref, system):
    owner, repo, rev = pin
    kind, name = ref
    if kind == "haskellPackages":
        query = "(builtins.tryEval pkgs.haskellPackages.ghc.version)"
        body = f'{{ compiler = let r = {query}; in if r.success then r.value else "failed"; }}'
    elif kind == "named":
        body = (
            f'{{ compiler = if pkgs.haskell.packages ? "{name}" then '
            f'(let r = builtins.tryEval pkgs.haskell.packages."{name}".ghc.version; '
            f'in if r.success then r.value else "failed") else "absent"; }}'
        )
    else:
        return None, None
    expr = (
        f'let pkgs = (builtins.getFlake "github:{owner}/{repo}/{rev}").legacyPackages.{system}; '
        f"in {body}"
    )
    t0 = time.monotonic()
    out = subprocess.run(["nix", "eval", "--json", "--expr", expr], capture_output=True, text=True)
    dt = time.monotonic() - t0
    if out.returncode != 0:
        return f"eval-error: {out.stderr.strip().splitlines()[-1] if out.stderr.strip() else out.returncode}", dt
    return json.loads(out.stdout)["compiler"], dt


# --- sources: Stack ----------------------------------------------------------

def top_scalar(text, key):
    m = re.search(rf"^{key}:[ \t]*([^\s#]+)", text, re.M)
    return m.group(1).strip("'\"") if m else None


def stack_members(text):
    m = re.search(r"^packages:[ \t]*\n((?:[ \t]*-.*\n|[ \t]*#.*\n|[ \t]*\n)*)", text, re.M)
    if not m:
        return ["."]
    members = []
    for line in m.group(1).splitlines():
        line = line.strip()
        if line.startswith("-"):
            members.append(line[1:].strip().strip("'\""))
    return members or ["."]


def lock_remote_snapshot(lock_text):
    # The `snapshots:` list; the first `completed` that has a url.
    sec = lock_text.split("snapshots:", 1)
    if len(sec) < 2:
        return None
    m = re.search(r"sha256:\s*([0-9a-f]{64})\s*\n\s*size:\s*(\d+)\s*\n\s*url:\s*(\S+)", sec[1])
    if not m:
        return None
    return {"sha256": m.group(1), "size": int(m.group(2)), "url": m.group(3)}


def snapshot_compiler(snapshot_text):
    m = re.search(r"^resolver:[ \t]*\n[ \t]+compiler:[ \t]*(\S+)", snapshot_text, re.M)
    if m:
        return m.group(1)
    return top_scalar(snapshot_text, "compiler")


def fetch_snapshot(snap, cache_dir):
    os.makedirs(cache_dir, exist_ok=True)
    path = os.path.join(cache_dir, snap["sha256"] + ".yaml")
    if os.path.isfile(path) and sha256_file(path) == snap["sha256"]:
        return path, "cache"
    if not snap["url"].startswith("https://"):
        return None, "not-https"
    with urllib.request.urlopen(snap["url"], timeout=60) as r:
        body = r.read(snap["size"] + 1)
    if len(body) != snap["size"] or hashlib.sha256(body).hexdigest() != snap["sha256"]:
        return None, "sha256-mismatch"
    with open(path, "wb") as f:
        f.write(body)
    return path, "retrieved"


def release_of(label):
    m = re.fullmatch(r"ghc-(\d+\.\d+\.\d+)", label or "")
    return m.group(1) if m else None


def stack_projects(root, cache_dir):
    found = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = sorted(d for d in dirnames if d not in SKIP_DIRS)
        if "stack.yaml" not in filenames:
            continue
        rel_dir = os.path.relpath(dirpath, root)
        sy = os.path.join(dirpath, "stack.yaml")
        note_input(f"{os.path.join(rel_dir, 'stack.yaml')}", sy)
        text = open(sy, encoding="utf-8", errors="replace").read()
        proj = {
            "dir": "" if rel_dir == "." else rel_dir,
            "members": stack_members(text),
            "compiler_key": top_scalar(text, "compiler"),
            "snapshot": top_scalar(text, "snapshot") or top_scalar(text, "resolver"),
            "lock": None, "custom_compiler": None, "remote": None, "fetch": None,
            "remote_compiler": None,
        }
        lock_path = os.path.join(dirpath, "stack.yaml.lock")
        if os.path.isfile(lock_path):
            note_input(f"{os.path.join(rel_dir, 'stack.yaml.lock')}", lock_path)
            proj["lock"] = os.path.join(proj["dir"], "stack.yaml.lock") if proj["dir"] else "stack.yaml.lock"
            proj["remote"] = lock_remote_snapshot(open(lock_path, encoding="utf-8").read())
        snap = proj["snapshot"] or ""
        if snap.endswith(".yaml") and os.path.isfile(os.path.join(dirpath, snap)):
            cp = os.path.join(dirpath, snap)
            note_input(f"{os.path.join(rel_dir, snap)}", cp)
            proj["custom_compiler"] = top_scalar(open(cp, encoding="utf-8").read(), "compiler")
        if proj["lock"] and proj["remote"]:
            path, how = fetch_snapshot(proj["remote"], cache_dir)
            proj["fetch"] = how
            if path:
                note_input(f"snapshot {proj['remote']['url'].rsplit('/', 3)[-3:]}", path)
                proj["remote_compiler"] = snapshot_compiler(open(path, encoding="utf-8").read())
        # Research R5 order.
        if proj["compiler_key"]:
            proj["established"] = (proj["compiler_key"], "stack-compiler-key", "stack.yaml")
        elif re.fullmatch(r"ghc-\d+\.\d+\.\d+", snap):
            proj["established"] = (snap, "stack-compiler-resolver", "stack.yaml")
        elif proj["custom_compiler"]:
            proj["established"] = (proj["custom_compiler"], "stack-compiler-key", snap)
        elif proj["remote_compiler"]:
            proj["established"] = (proj["remote_compiler"], "stack-snapshot", proj["lock"])
        else:
            proj["established"] = None
        found.append(proj)
    return found


def with_compiler_lines(root):
    hits = []
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]
        for fn in filenames:
            if fn.startswith("cabal.project"):
                p = os.path.join(dirpath, fn)
                for i, line in enumerate(open(p, encoding="utf-8", errors="replace"), 1):
                    if re.match(r"\s*with-compiler\s*:", line):
                        hits.append(f"{os.path.relpath(p, root)}:{i}: {line.strip()}")
    return hits


def governs(proj, files):
    bases = [os.path.normpath(os.path.join(proj["dir"], m)) for m in proj["members"]]
    for f in files:
        d = os.path.dirname(os.path.normpath(f))
        for b in bases:
            if b == "." or d == b or d.startswith(b + os.sep):
                return True
    return False


# --- the report ---------------------------------------------------------------

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", required=True)
    ap.add_argument("--snapshot-cache", required=True)
    ap.add_argument("--nix-eval", action="store_true")
    ap.add_argument("--system", default=LINUX)
    ap.add_argument("targets", nargs="+")
    a = ap.parse_args()

    table, observed = load_table(a.repo)
    union = table_union(table)
    out = []
    w = out.append
    w("# probe-before (spec 1678, US1)\n")
    w(f"- run: {datetime.date.today().isoformat()}")
    w(f"- table observed: {observed}; releases: {len(table)}; union of library names: {len(union)}")
    w(f"- evaluation: {'on, system ' + a.system if a.nix_eval else 'off'}\n")

    predictions = []
    for spec in a.targets:
        name, root = spec.split("=", 1)
        meta, hackage = load_golden(a.repo, name)
        w(f"## {name}\n")
        versionless = [c for c in hackage if not c["version"]]
        by_c170 = {}
        for c in versionless:
            by_c170[c["c170"] or "(none)"] = by_c170.get(c["c170"] or "(none)", 0) + 1
        supplied = sorted(c["name"] for c in versionless if c["c170"] == "compiler-supplied")
        w(f"- Hackage components: {len(hackage)}; versionless: {len(versionless)}; by C170: {json.dumps(by_c170, sort_keys=True)}")
        w(f"- versionless `compiler-supplied` ({len(supplied)}): {', '.join(supplied) or '-'}")
        w(f"- C219 in golden: {'yes' if 'waybill:ghc-boot-libraries' in meta else 'no'}; C174 in golden: {'yes' if 'waybill:nixpkgs-haskell-resolution' in meta else 'no'}")

        is_closure = name.startswith("nix-closure-")
        flake = flake_text_sources(root) if not is_closure else None
        pin = pinned_nixpkgs(root) if not is_closure else None
        eval_release = None
        if flake:
            w(f"- flake text: series {flake['series'] or '-'}; package-set reference {flake['ref'][0]}"
              + (f" {flake['ref'][1]}" if flake['ref'][1] else "")
              + (f"; `haskellPackages` on lines {flake['hp_lines']}" if flake['hp_lines'] else ""))
        if pin:
            w(f"- pinned nixpkgs: {pin[0]}/{pin[1]}@{pin[2]}")
            if a.nix_eval and flake:
                got, dt = nix_eval_compiler(pin, flake["ref"], a.system)
                # Timing is not reported here: it would make the output irreproducible.
                # eval-cost.md measures it.
                w(f"- evaluated compiler: {got}" if got is not None else "- evaluated compiler: not queried (no single set)")
                eval_release = got if isinstance(got, str) and re.fullmatch(r"\d+\.\d+\.\d+", got or "") else None

        projects = [] if is_closure else stack_projects(root, a.snapshot_cache)
        for p in projects:
            est = p["established"]
            w(f"- Stack `{os.path.join(p['dir'], 'stack.yaml') if p['dir'] else 'stack.yaml'}`: snapshot {p['snapshot']}, "
              f"compiler key {p['compiler_key'] or '-'}, custom snapshot compiler {p['custom_compiler'] or '-'}, "
              f"lock {p['lock'] or '-'}, locked snapshot {p['remote']['url'].rsplit('/', 3)[-3:] if p['remote'] else '-'} "
              f"({p['fetch'] or '-'}), its compiler {p['remote_compiler'] or '-'} → established: "
              + (f"{est[0]} via {est[1]} ({est[2]})" if est else "none"))
        hits = [] if is_closure else with_compiler_lines(root)
        w(f"- `with-compiler:` in cabal.project*: {len(hits)}" + (f" ({'; '.join(hits)})" if hits else ""))

        # US1 counts against the compiler the project actually uses.
        release = eval_release
        locked = [p for p in projects if p["lock"]]
        for p in locked:
            if p["established"]:
                release = release or release_of(p["established"][0])
        if release and release in table:
            in_row = [n for n in supplied if version_of(table, release, n, a.system) is not None]
            union_only = [n for n in supplied if n not in table[release]]
            w(f"- against ghc-{release}: in the table row {len(in_row)} of {len(supplied)}; "
              f"union-only (another series' boot library): {', '.join(union_only) or '-'}")
        elif release:
            w(f"- against ghc-{release}: absent from the table")
        w("")

        # Predictions: the corpus scans offline, so only the Stack source and C219 move.
        if is_closure:
            predictions.append(f"{name}: unchanged (FR-010)")
            continue
        stack_est = None
        changed = 0
        for p in locked:
            est = p["established"]
            rel = release_of(est[0]) if est else None
            for c in hackage:
                if c["version"] or not governs(p, c["files"]):
                    continue
                if rel and rel in table and c["name"] in table[rel]:
                    v = version_of(table, rel, c["name"], LINUX)
                    if v:
                        predictions.append(f"{name}: {c['purl']} -> @{v}, C218 ghc-{rel}, tier source, no C151/C170")
                    else:
                        predictions.append(f"{name}: {c['purl']} stays versionless (platform row), C170 compiler-supplied, C151 {REASON_STACK_BOOT!r}")
                    changed += 1
                elif not rel and c["name"] in union:
                    predictions.append(f"{name}: {c['purl']} stays versionless, C170 compiler-supplied, C151 {REASON_STACK_BOOT!r}")
                    changed += 1
                elif c["c151"] == REASON_STACK_NO_LOCK:
                    predictions.append(f"{name}: {c['purl']} C151 -> {REASON_STACK_SNAPSHOT!r}")
                    changed += 1
            if est and rel:
                stack_est = (rel, est[1], est[2])
        applicable = "waybill:nixpkgs-haskell-resolution" in meta or bool(locked)
        if applicable:
            if stack_est:
                c219 = {"compilers": {f"ghc-{stack_est[0]}": "in-table" if stack_est[0] in table else "absent-from-table"},
                        "evidence": stack_est[2], "project": f"ghc-{stack_est[0]}", "schema": 1,
                        "source": stack_est[1], "system": LINUX, "table": observed}
            else:
                c219 = {"compilers": {}, "project": None, "reason": "not-requested", "schema": 1,
                        "source": None, "system": None, "table": observed}
            predictions.append(f"{name}: C219 added {json.dumps(c219, sort_keys=True, separators=(',', ':'))}")
        if not applicable and not changed:
            predictions.append(f"{name}: unchanged")

    w("## Predicted golden changes (offline corpus scan)\n")
    w("Compared against the regenerated goldens in T043. The Nix-evaluation path does not run offline, so it is not predicted here; T044 measures it.\n")
    for line in predictions:
        w(f"- {line}")
    w("\n## Inputs\n")
    for label, path in INPUTS:
        w(f"- `{sha256_file(path)}` {label}")
    sys.stdout.write("\n".join(out) + "\n")


if __name__ == "__main__":
    main()
