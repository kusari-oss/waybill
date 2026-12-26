"""Spec 2015 probe: Deno configs and locks. Synthetic waybill-fixture-* names, in the shapes the census found.

Usage: python3 -I probe.py <waybill> <empty-dir>. Scans each tree --offline. Per tree: the package URLs, every
edge as `from -> to`, the dependency claims, the document's completeness, and its C255/C341/C348 rows.
"""
import json, os, pathlib, shutil, subprocess, sys

BIN, OUT = sys.argv[1], pathlib.Path(sys.argv[2])
T = {}
J = lambda o: json.dumps(o, indent=2)
SHA = lambda c: c * 64
SRI = lambda c: "sha512-" + c * 85 + "A=="  # canonical: the last data character carries 2 bits


def w(p, s):
    p.parent.mkdir(parents=True, exist_ok=True)
    p.write_text(s if isinstance(s, str) else J(s))


def tree(name):
    d = OUT / name
    if d.exists():
        shutil.rmtree(d)
    d.mkdir(parents=True)
    T[name] = d
    return d


CONFIG = {"imports": {"@waybill-fixture/a": "jsr:@waybill-fixture/a@^1", "waybill-fixture-n": "npm:waybill-fixture-n@2.0.0"}}

# Version 5: specifiers map to versions; jsr dependencies are specifiers; npm dependencies bare.
V5 = {"version": "5",
      "specifiers": {"jsr:@waybill-fixture/a@^1": "1.2.0", "jsr:@waybill-fixture/b@^0.3": "0.3.1", "npm:waybill-fixture-n@2.0.0": "2.0.0"},
      "jsr": {"@waybill-fixture/a@1.2.0": {"integrity": SHA("a"), "dependencies": ["jsr:@waybill-fixture/b@^0.3"]},
              "@waybill-fixture/b@0.3.1": {"integrity": SHA("b")}},
      "npm": {"waybill-fixture-n@2.0.0": {"integrity": SRI("n"), "dependencies": ["waybill-fixture-m"]},
              "waybill-fixture-m@1.0.0": {"integrity": SRI("m")}},
      "workspace": {"dependencies": ["jsr:@waybill-fixture/a@^1", "npm:waybill-fixture-n@2.0.0"]}}
d = tree("v5"); w(d / "deno.json", CONFIG); w(d / "deno.lock", V5)

# Version 3, and 4 in the same nested shape: everything under `packages`, full specifiers, npm dependency maps.
def nested(version):
    return {"version": version,
            "packages": {"specifiers": {"jsr:@waybill-fixture/a@^1": "jsr:@waybill-fixture/a@1.2.0", "npm:waybill-fixture-n@2.0.0": "npm:waybill-fixture-n@2.0.0"},
                         "jsr": {"@waybill-fixture/a@1.2.0": {"integrity": SHA("a")}},
                         "npm": {"waybill-fixture-n@2.0.0": {"integrity": SRI("n"), "dependencies": {"waybill-fixture-m": "waybill-fixture-m@1.0.0"}},
                                 "waybill-fixture-m@1.0.0": {"integrity": SRI("m"), "dependencies": {}}}},
            "redirects": {"https://esm.sh/waybill-fixture-r": "https://esm.sh/waybill-fixture-r@1.0.0"},
            "workspace": {"dependencies": ["jsr:@waybill-fixture/a@^1", "npm:waybill-fixture-n@2.0.0"]}}
for v in ("3", "4"):
    d = tree(f"v{v}-nested"); w(d / "deno.json", CONFIG); w(d / "deno.lock", nested(v))

# Version 2 and remote modules: deno.land std and x grouped, another host recorded.
REMOTE = {"https://deno.land/std@0.200.0/path/mod.ts": SHA("1"), "https://deno.land/std@0.200.0/path/join.ts": SHA("2"),
          "https://deno.land/x/waybill_fixture_x@v1.4.0/mod.ts": SHA("3"),
          "https://esm.sh/waybill-fixture-e@3.0.0/index.js": SHA("4"), "https://esm.sh/waybill-fixture-e@3.0.0/util.js": SHA("5")}
d = tree("v2-remote"); w(d / "deno.json", {"imports": {}}); w(d / "deno.lock", {"version": "2", "remote": REMOTE})
d = tree("v5-remote"); w(d / "deno.json", CONFIG); w(d / "deno.lock", {**V5, "remote": REMOTE})

# Configs without a lock, a jsonc config, a lock elsewhere, `"lock": false`, an import map.
d = tree("config-only"); w(d / "deno.json", CONFIG)
d = tree("jsonc"); w(d / "deno.jsonc", '{\n  // a comment\n  "imports": {\n    "waybill-fixture-n": "npm:waybill-fixture-n@2.0.0", /* trailing */\n  },\n}\n'); w(d / "deno.lock", V5)
d = tree("lock-elsewhere"); w(d / "deno.json", {**CONFIG, "lock": "locks/deno.lock"}); w(d / "locks/deno.lock", V5)
d = tree("lock-false"); w(d / "deno.json", {**CONFIG, "lock": False}); w(d / "deno.lock", V5)
d = tree("import-map"); w(d / "deno.json", {"importMap": "./import_map.json"}); w(d / "import_map.json", CONFIG)
d = tree("import-map-outside"); w(d / "deno.json", {"importMap": "../outside.json"})

# A named JSR package, a nested project, workspace members.
d = tree("named"); w(d / "deno.json", {"name": "@waybill-fixture/app", "version": "0.9.0", **CONFIG}); w(d / "deno.lock", V5)
d = tree("nested"); w(d / "svc/deno.json", CONFIG); w(d / "svc/deno.lock", V5)
d = tree("members")
w(d / "deno.json", {"workspace": ["./a", "./b"]})
w(d / "a/deno.json", {"name": "@waybill-fixture/ma", "version": "1.0.0", "imports": {"@waybill-fixture/a": "jsr:@waybill-fixture/a@^1"}})
w(d / "b/deno.json", {"name": "@waybill-fixture/mb", "version": "1.0.0", "imports": {"waybill-fixture-n": "npm:waybill-fixture-n@2.0.0"}})
w(d / "deno.lock", {**V5, "workspace": {"members": {"a": {"dependencies": ["jsr:@waybill-fixture/a@^1"]}, "b": {"dependencies": ["npm:waybill-fixture-n@2.0.0"]}}}})

# Losses and edge cases.
d = tree("unknown-version"); w(d / "deno.json", CONFIG); w(d / "deno.lock", {**V5, "version": "99"})
d = tree("unparsable"); w(d / "deno.json", CONFIG); w(d / "deno.lock", "{ not json")
d = tree("ambiguous-bare")
amb = json.loads(J(V5))
amb["npm"]["waybill-fixture-m@1.1.0"] = {"integrity": SRI("q")}
w(d / "deno.json", CONFIG); w(d / "deno.lock", amb)
d = tree("import-not-locked")
w(d / "deno.json", {"imports": {**CONFIG["imports"], "@waybill-fixture/z": "jsr:@waybill-fixture/z@^5"}}); w(d / "deno.lock", V5)
d = tree("lock-only"); w(d / "deno.lock", V5)


def scan(d):
    o = d.parent / (d.name + ".cdx.json")
    home = OUT / "home"
    home.mkdir(exist_ok=True)
    r = subprocess.run([BIN, "--offline", "sbom", "scan", "--path", str(d), "--format", "cyclonedx-json", "--output", str(o)],
                       capture_output=True, text=True, env={**os.environ, "HOME": str(home)})
    if r.returncode != 0:
        return {"exit": r.returncode, "stderr": r.stderr[-400:]}
    doc = json.loads(o.read_text())
    comps = []

    def walk(cs):
        for c in cs or []:
            comps.append(c)
            walk(c.get("components"))

    walk(doc.get("components"))
    subject = doc.get("metadata", {}).get("component", {}).get("bom-ref")
    name = lambda ref: "SUBJECT" if ref == subject else ref
    edges = sorted(f"{name(x['ref'])} -> {name(t)}" for x in doc.get("dependencies", []) for t in x.get("dependsOn", []))
    props = {p["name"]: p["value"] for p in doc.get("metadata", {}).get("properties", [])}
    keep = ("waybill:graph-completeness", "waybill:graph-completeness-reason", "waybill:inputs-without-reader",
            "waybill:cataloger-failures", "waybill:unnamed-declarations")
    ref = lambda a: a if isinstance(a, str) else a["ref"]
    claims = lambda agg: sorted(ref(a) for c in doc.get("compositions", []) if c.get("aggregate") == agg for a in c.get("dependencies", []))
    return {"subject": doc.get("metadata", {}).get("component", {}).get("purl"),
            "purls": sorted(c.get("purl", "-") for c in comps), "edges": edges,
            "dependencies-unknown": claims("unknown"), "dependencies-complete": claims("complete"),
            "hashed": sorted(c.get("purl", "-") for c in comps if c.get("hashes")),
            "meta": {k: props[k] for k in keep if k in props}}


for k, d in T.items():
    print("##", k)
    print(json.dumps(scan(d), indent=1))
