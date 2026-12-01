"""Spec 1674 (#1709): split each closure compiler's whole boot-library set into
component / spec-1655 / neither, and measure runtime membership and OSV matches
for the neither group.

    whole_set.py --libs <ghc_boot_libraries.tsv> --deps <ghc_boot_dependencies.tsv>
                 --corpus <public_corpus dir> [--captures <dir>] [--osv]

Python 3 stdlib only; run with `python3 -I -B`. Never runs waybill. The goldens
are read only to decide "already a component" (FR-001) and to find the
compilers (C249 lists every compiler C219 keys on).

spec-1655 group (re-derived, not read from C203): the boot libraries a directly
used boot library reaches through the dependency table, minus the directly used
ones. "Directly used" = a C218 component with an incoming edge from a
component that has no C218.
"""

import hashlib, json, os, re, sys, urllib.request

C218 = "waybill:boot-library-compiler"
C249 = "waybill:compiler-advisory-identity"
OSV = "https://api.osv.dev/v1"


def sha(p):
    return hashlib.sha256(open(p, "rb").read()).hexdigest()


def rows(path):
    for l in open(path):
        if l.startswith("#") or l.startswith("ghc\t") or not l.strip():
            continue
        yield l.rstrip("\n").split("\t")


def walk(cs):
    for c in cs:
        yield c
        yield from walk(c.get("components", []))


def props(c):
    return {p["name"]: p["value"] for p in c.get("properties", [])}


def zencode(s):
    out = []
    for ch in s:
        if ch.isalnum() and ch not in "zZ":
            out.append(ch)
        else:
            out.append({"z": "zz", "Z": "ZZ", "-": "zm", ".": "zi", "_": "zu", ":": "ZC"}.get(ch, "z%xU" % ord(ch)))
    return "".join(out)


def osv_batch(queries):
    """querybatch with paging; returns (list of id lists, pages)."""
    results = [[] for _ in queries]
    pending = list(range(len(queries)))
    tokens = {}
    pages = 0
    while pending:
        body = []
        for i in pending:
            q = dict(queries[i])
            if i in tokens:
                q["page_token"] = tokens[i]
            body.append(q)
        req = urllib.request.Request(OSV + "/querybatch", data=json.dumps({"queries": body}).encode(),
                                     headers={"Content-Type": "application/json"})
        resp = json.load(urllib.request.urlopen(req, timeout=60))
        pages += 1
        nxt = []
        for i, r in zip(pending, resp.get("results", [])):
            results[i] += [v["id"] for v in r.get("vulns", [])]
            if r.get("next_page_token"):
                tokens[i] = r["next_page_token"]
                nxt.append(i)
        pending = nxt
    return results, pages


def main(argv):
    a = {"--captures": None, "--osv": False}
    it = iter(argv)
    for x in it:
        a[x] = True if x == "--osv" else next(it)
    ver, deps = {}, {}
    for g, lib, v, _src, plat in rows(a["--libs"]):
        if plat in ("all", "linux", "unix"):
            ver[(g, lib)] = v
    for g, lib, _v, d, _ in rows(a["--deps"]):
        deps[(g, lib)] = [] if d in ("", "-") else d.split()

    inputs = {a["--libs"]: sha(a["--libs"]), a["--deps"]: sha(a["--deps"])}
    neither_all, control_1655 = {}, {}
    print("target\tcompiler\trole\twhole\tcomponent\tspec1655\tneither")
    per_target = {}
    for t in sorted(os.listdir(a["--corpus"])):
        if not t.startswith("nix-closure-"):
            continue
        cp = os.path.join(a["--corpus"], t, "cdx.json")
        inputs[cp] = sha(cp)
        d = json.load(open(cp))
        comps = list(walk(d.get("components", [])))
        purls = {c.get("purl") for c in comps}
        doc = props(d.get("metadata", {}))
        compilers = json.loads(doc[C249])["compilers"] if C249 in doc else []
        boot_of = {c.get("purl"): props(c)[C218] for c in comps if C218 in props(c)}
        used = set()
        for dep in d.get("dependencies", []):
            if dep.get("ref") in boot_of:
                continue
            for to in dep.get("dependsOn", []):
                if to in boot_of:
                    used.add(to)
        rows_t = []
        for g in compilers:
            v = g.rsplit("-", 1)[-1]
            role = "bootstrap" if g.startswith("ghc-binary-") else "project"
            whole = sorted(lib for (gg, lib) in deps if gg == v)
            direct = {lib for lib in whole if f"pkg:hackage/{lib}@{ver.get((v, lib))}" in used and boot_of.get(f"pkg:hackage/{lib}@{ver.get((v, lib))}") == g}
            reach, stack = set(), list(direct)
            while stack:
                for n in deps.get((v, stack.pop()), []):
                    if n not in reach and n not in direct and (v, n) in deps:
                        reach.add(n)
                        stack.append(n)
            groups = {"component": [], "spec1655": [], "neither": []}
            for lib in whole:
                if (v, lib) not in ver:
                    groups["neither"].append((lib, None))
                    continue
                p = f"pkg:hackage/{lib}@{ver[(v, lib)]}"
                if lib in reach:
                    groups["spec1655"].append((lib, p))
                    control_1655.setdefault(p, set()).add(t)
                elif p in purls:
                    groups["component"].append((lib, p))
                else:
                    groups["neither"].append((lib, p))
                    neither_all.setdefault(p, set()).add((t, g))
            print(f"{t}\t{g}\t{role}\t{len(whole)}\t{len(groups['component'])}\t{len(groups['spec1655'])}\t{len(groups['neither'])}")
            print(f"\tspec1655: {' '.join(l for l, _ in groups['spec1655'])}")
            print(f"\tneither: {' '.join(l if p else l + '(no-version)' for l, p in groups['neither'])}")
            rows_t.append((g, role, groups))
        per_target[t] = rows_t
        s1655 = {p for _, _, gr in rows_t for _, p in gr["spec1655"]}
        snei = {p for _, _, gr in rows_t for _, p in gr["neither"] if p}
        print(f"{t}\tdistinct spec1655={len(s1655)}\tdistinct neither={len(snei)}")

    # Runtime membership from captures.
    if a["--captures"]:
        print("\n# runtime")
        for t, rows_t in per_target.items():
            short = t[len("nix-closure-"):]
            st = os.path.join(a["--captures"], short + ".status")
            if not os.path.exists(st):
                print(f"{t}\tnot-measured (no capture)")
                continue
            inputs[st] = sha(st)
            status = open(st).read().strip()
            if not status.startswith("built"):
                print(f"{t}\tnot-measured ({status})")
                continue
            pi = os.path.join(a["--captures"], short + ".path-info.json")
            nmf = os.path.join(a["--captures"], short + ".nm.txt")
            uid = os.path.join(a["--captures"], short + ".unit-ids.txt")
            for f in (pi, nmf, uid):
                inputs[f] = sha(f)
            pdoc = json.load(open(pi))
            rt = {os.path.basename(k) for k in (pdoc if isinstance(pdoc, dict) else [e["path"] for e in pdoc])}
            ghc_in = sorted(r for r in rt if re.match(r"^[0-9a-z]{32}-ghc-(binary-)?[0-9]", r))
            print(f"{t}\t{status}\truntime-paths={len(rt)}\tcompiler-outputs-in-runtime={ghc_in or 'none'}")
            ghc_dirs = tuple("/nix/store/" + r + "/" for r in ghc_in)
            proj = [(g, gr) for g, role, gr in rows_t if role == "project"]
            libs = {}
            for g, gr in proj:
                v = g.rsplit("-", 1)[-1]
                for grp, items in gr.items():
                    for lib, pv in items:
                        if pv:
                            lv = pv.rsplit("@", 1)[1]
                            libs[lib] = (grp, lv, v)
            # symbol prefix: z-encoded "<lib>-<ver>" then "zm<hash>_" or "_" (unhashed ids)
            pref = {zencode(f"{lib}-{lv}"): lib for lib, (_, lv, _) in libs.items()}
            sym_re = re.compile(r"^(?:_?)(" + "|".join(sorted(map(re.escape, pref), key=len, reverse=True)) + r")(?:zm[0-9a-z]+)?_")
            so_re = {lib: re.compile(r"^libHS" + re.escape(f"{lib}-{lv}") + r"(-[0-9A-Za-z]+)?-ghc" + re.escape(gv) + r"\.so$") for lib, (_, lv, gv) in libs.items()}
            ev = {lib: {"needed_by": set(), "imported_by": set(), "defined_in": set()} for lib in libs}
            outside = lambda f: not f.startswith(ghc_dirs)
            lk = os.path.join(a["--captures"], short + ".links.txt")
            inputs[lk] = sha(lk)
            for l in open(lk):
                f, kind, val = (l.rstrip("\n").split("\t") + ["", ""])[:3]
                if not outside(f):
                    continue
                if kind == "NEEDED":
                    for lib, r in so_re.items():
                        if r.match(val):
                            ev[lib]["needed_by"].add(f)
                elif kind == "UNDEF":
                    m = sym_re.match(val)
                    if m:
                        ev[pref[m.group(1)]]["imported_by"].add(f)
            for l in open(nmf):
                f, _, rest = l.partition("\t")
                if not outside(f):
                    continue
                parts = rest.split()
                if parts:
                    m = sym_re.match(parts[-1])
                    if m:
                        ev[pref[m.group(1)]]["defined_in"].add(f)
            ctl = ev.get("base")
            ok = bool(ctl and any(ctl.values()))
            print(f"\tcontrol base: needed={len(ctl['needed_by']) if ctl else 0} imported={len(ctl['imported_by']) if ctl else 0} defined={len(ctl['defined_in']) if ctl else 0}")
            for lib in sorted(libs):
                grp, lv, gv = libs[lib]
                e = ev[lib]
                if not ok and not any(r.endswith("-ghc-" + gv) for r in ghc_in):
                    cls = "absent (compiler output not in runtime closure; link evidence not-measured)"
                elif not ok:
                    cls = "not-measured (control failed)"
                elif any(e.values()):
                    cls = "linked"
                elif any(r.endswith("-ghc-" + gv) for r in ghc_in):
                    cls = "present-only"
                else:
                    cls = "absent"
                print(f"\tghc-{gv}\t{grp}\t{lib}@{lv}\t{cls}\tneeded={len(e['needed_by'])} imported={len(e['imported_by'])} defined={len(e['defined_in'])}")
            counts = {}
            for lib in libs:
                grp = libs[lib][0]
                e = ev[lib]
                c = "linked" if any(e.values()) else ("present-only" if ghc_in else "absent")
                counts.setdefault(grp, {}).setdefault(c, 0)
                counts[grp][c] += 1
            print(f"\tsummary {json.dumps(counts, sort_keys=True)}")

    if a["--osv"]:
        print("\n# osv")
        probe, _ = osv_batch([{"package": {"name": n, "ecosystem": "Hackage"}} for n in ("base", "process")])
        print(f"positive-control ids (no version): base={probe[0]} process={probe[1]}")
        vctl, _ = osv_batch([{"package": {"name": "base", "ecosystem": "Hackage"}, "version": "4.17.0.0"},
                             {"package": {"purl": "pkg:hackage/base@4.17.0.0"}}])
        print(f"positive-control ids (versioned base@4.17.0.0): by-name={vctl[0]} by-purl={vctl[1]}")
        if not (probe[0] or probe[1]) or not (vctl[0] and vctl[1]):
            print("VOID: positive control returned nothing")
            return 2
        targets = sorted(neither_all) + sorted(control_1655)
        qs = []
        for p in targets:
            n, v = p[len("pkg:hackage/"):].rsplit("@", 1)
            qs.append({"package": {"name": n, "ecosystem": "Hackage"}, "version": v})
            qs.append({"package": {"purl": p}})
        res, pages = osv_batch(qs)
        print(f"queries={len(qs)} pages={pages}")
        for i, p in enumerate(targets):
            grp = "neither" if p in neither_all else "spec1655"
            print(f"{grp}\t{p}\tby-name={res[2*i]}\tby-purl={res[2*i+1]}")

    print("\n# inputs")
    for k, v in sorted(inputs.items()):
        print(f"{v}  {k}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
