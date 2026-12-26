#!/usr/bin/env python3
"""Spec 2011 probe: pip inputs not read (#1583, #2041, #2039, #2125, #2076).
Usage: probe.py <waybill> <workdir>. Builds synthetic trees, scans each --offline,
prints per tree: pypi components (name@version, scope, source-files), C341 reasons,
C255 entries, graph completeness."""
import json, os, subprocess, sys, shutil
W, D = sys.argv[1], sys.argv[2]
P = "waybill-fixture"
TREES = {
 # 1583: -r and -c includes
 "r-include": {
  "requirements.txt": "-r requirements/base.txt\n-c constraints.txt\n",
  "requirements/base.txt": f"{P}-base==1.0\n",
  "requirements/dev.txt": f"-r base.txt\n{P}-dev==2.0\n",
  "constraints.txt": f"{P}-constrained==3.0\n",
 },
 "r-include-cycle": {
  "requirements.txt": f"-r requirements-b.txt\n{P}-a==1.0\n",
  "requirements-b.txt": f"-r requirements.txt\n{P}-b==1.0\n",
 },
 "r-include-outside": {"proj/requirements.txt": f"-r ../../outside.txt\n{P}-in==1.0\n"},
 "r-include-missing": {"requirements.txt": f"-r nothere.txt\n{P}-in==1.0\n"},
 "r-include-other-name": {
  "requirements.txt": f"-r deps/pinned.txt\n",
  "deps/pinned.txt": f"{P}-pinned==1.0\n",
 },

 "r-include-url": {"requirements.txt": f"-r https://example.invalid/reqs.txt\n{P}-in==1.0\n"},
 "r-include-shared": {
  "requirements.txt": f"--requirement deps/shared.txt\n",
  "requirements-dev.txt": f"--requirement=deps/shared.txt\n{P}-devonly==1.0\n",
  "deps/shared.txt": f"{P}-shared==1.0\n",
 },
 "names-constraints": {
  "requirements/base.txt": f"-c pins.txt\n{P}-base==1.0\n",
  "requirements/pins.txt": f"{P}-pinned-c==1.0\n",
  "requirements/constraints.txt": f"{P}-named-c==1.0\n",
  "requirements/test.txt": f"{P}-rtest==1.0\n",
 },
 "unknown-merge": {
  "requirements.txt": f"{P}-both-runtime==1.0\n",
  "reuse-requirements.txt": f"{P}-both-runtime==1.0\n{P}-both-dev==1.0\n{P}-only-unknown==1.0\n",
  "requirements-dev.txt": f"{P}-both-dev==1.0\n",
 },
 "pylock-sources": {"pylock.toml": f'''lock-version = "1.0"

[[packages]]
name = "{P}-idx"
version = "1.0.0"
index = "https://pypi.example.invalid/simple"
dependencies = [{{ name = "{P}-dir" }}]
wheels = [{{ url = "https://pypi.example.invalid/{P}_idx-1.0.0-py3-none-any.whl", hashes = {{ sha256 = "{"c"*64}" }} }}]

[[packages]]
name = "{P}-git"
version = "2.0.0"
vcs = {{ type = "git", url = "https://user:tok@example.invalid/x.git", commit-id = "{"d"*40}" }}

[[packages]]
name = "{P}-dir"
directory = {{ path = "./local" }}

[[packages]]
name = "{P}-arch"
version = "3.0.0"
archive = {{ url = "https://example.invalid/{P}-arch-3.0.0.tar.gz", hashes = {{ sha256 = "{"e"*64}" }} }}
'''},
 "pylock-bad-version": {"pylock.toml": f'lock-version = "2.0"\n\n[[packages]]\nname = "{P}-v2"\nversion = "1.0"\n'},
 "pylock-unparseable": {"pylock.toml": "lock-version = \"1.0\"\n[[packages]\nname = \n"},
 "uv-with-req": {
  "uv.lock": f'version = 1\n\n[[package]]\nname = "{P}-alpha"\nversion = "1.0.0"\nsource = {{ registry = "https://pypi.org/simple" }}\n',
  "requirements.txt": f"{P}-alpha\n",
 },
 # 2041: names
 "names": {
  "reuse-requirements.txt": f"{P}-reuse==1.0\n",
  "fixed-requirements.txt": f"{P}-fixed==1.0\n",
  "requirements/base.txt": f"{P}-rbase==1.0\n",
  "requirements/dev.txt": f"{P}-rdev==1.0\n",
  "requirements/prod.txt": f"{P}-rprod==1.0\n",
  "requirements-dev.txt": f"{P}-dev==1.0\n",
  "requirements.txt": f"{P}-run==1.0\n",
  "notes.txt": f"{P}-notes==1.0\n",
 },
 # 2039: pylock
 "pylock-only": {"pylock.toml": f'lock-version = "1.0"\ncreated-by = "uv"\n\n[[packages]]\nname = "{P}-alpha"\nversion = "1.0.0"\nsdist = {{ url = "https://files.pythonhosted.org/packages/x/{P}-alpha-1.0.0.tar.gz", hashes = {{ sha256 = "{"a"*64}" }} }}\n\n[[packages]]\nname = "{P}-beta"\nversion = "2.0.0"\nwheels = [{{ url = "https://files.pythonhosted.org/packages/x/{P}_beta-2.0.0-py3-none-any.whl", hashes = {{ sha256 = "{"b"*64}" }} }}]\n'},
 "pylock-named": {"pylock.docs.toml": f'lock-version = "1.0"\n\n[[packages]]\nname = "{P}-gamma"\nversion = "3.0.0"\n'},
 "pylock-with-req": {
  "pylock.toml": f'lock-version = "1.0"\n\n[[packages]]\nname = "{P}-alpha"\nversion = "1.0.0"\n',
  "requirements.txt": f"{P}-alpha\n",
 },
 # 2125: Pipfile, raw-name match
 "pipfile-only": {"Pipfile": f'[packages]\n{P}-pf = "==1.0"\n\n[dev-packages]\n{P}-pfdev = "*"\n'},
 "pyproject-case": {
  "pyproject.toml": f'[project]\nname = "{P}-app"\nversion = "0.1.0"\ndependencies = ["{P.upper()}-Flask>=1"]\n',
  "uv.lock": f'version = 1\n\n[[package]]\nname = "{P}-app"\nversion = "0.1.0"\nsource = {{ editable = "." }}\ndependencies = [{{ name = "{P}-flask" }}]\n\n[[package]]\nname = "{P}-flask"\nversion = "1.2.0"\nsource = {{ registry = "https://pypi.org/simple" }}\n',
 },
 # 2076: setup.py
 "setup-literal": {"setup.py": f'from setuptools import setup\nINSTALL_REQUIRES = ["{P}-a>=1", "{P}-b==2.0"]\nsetup(\n    name="{P}-setup",\n    version="0.3.0",\n    install_requires=INSTALL_REQUIRES,\n    extras_require={{"test": ["{P}-t"]}},\n)\n'},
 "setup-computed": {"setup.py": f'from setuptools import setup\nsetup(name="{P}-c", install_requires=open("reqs.txt").read().split())\n'},
}
os.makedirs(D, exist_ok=True)
def walk(o, out):
    for c in o.get("components", []) or []:
        out.append(c); walk(c, out)
for name, files in TREES.items():
    t = os.path.join(D, name)
    if os.path.exists(t): shutil.rmtree(t)
    for rel, body in files.items():
        p = os.path.join(t, rel); os.makedirs(os.path.dirname(p), exist_ok=True)
        open(p, "w").write(body)
    root = os.path.join(t, "proj") if name == "r-include-outside" else t
    if name == "r-include-outside":
        open(os.path.join(D, "outside.txt"), "w").write(f"{P}-outside==9.9\n")
    out = os.path.join(D, name + ".cdx.json")
    r = subprocess.run([W, "sbom", "scan", "--path", root, "--offline", "--format", "cyclonedx-json",
                        "--output", f"cyclonedx-json={out}"], capture_output=True, text=True)
    print(f"=== {name} exit={r.returncode}")
    if r.returncode != 0: print(r.stderr[-800:]); continue
    doc = json.load(open(out)); comps = []; walk(doc, comps)
    for c in sorted(comps, key=lambda c: c.get("purl", "")):
        if "pypi" not in c.get("purl", ""): continue
        props = {p["name"]: p["value"] for p in c.get("properties", [])}
        sf = [p["value"] for p in c.get("properties", []) if p["name"] == "waybill:source-files"]
        extra = {k: props[k] for k in ("waybill:python-lockfile-format", "waybill:pypi-source-url", "waybill:source-type", "waybill:pypi-artifact-url", "waybill:dependencies-unread") if k in props}
        h = len(c.get("hashes", []))
        print(f"  {c['purl']} scope={c.get('scope','-')} req-scope={props.get('waybill:python-req-file-scope','-')} files={sf} hashes={h} {extra if extra else ''}")
    mc = doc.get("metadata", {}).get("component", {})
    print(f"  subject={mc.get('purl', mc.get('name'))}")
    for p in doc.get("metadata", {}).get("properties", []):
        if p["name"] in ("waybill:unnamed-declarations", "waybill:cataloger-failures", "waybill:graph-completeness", "waybill:declarations-unread"):
            print(f"  {p['name']}={p['value'][:600]}")
    for d in doc.get("dependencies", []) or []:
        if d.get("dependsOn") and "pypi" in d["ref"] + "".join(d["dependsOn"]):
            print(f"  edge {d['ref']} -> {sorted(d['dependsOn'])}")
