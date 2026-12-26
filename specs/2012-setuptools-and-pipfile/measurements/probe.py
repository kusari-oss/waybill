#!/usr/bin/env python3
"""Spec 2012 probe: Pipfile (#2125) and setup.py (#2076), and setup.cfg beside them.
Usage: probe.py <waybill> <workdir>. Scans each synthetic tree --offline; prints
pypi/generic components (purl, scope, source-files), the subject, C255, C341 and
graph-completeness with its reason."""
import json, os, subprocess, sys, shutil
W, D = sys.argv[1], sys.argv[2]
P = "waybill-fixture"
SETUP_HEAD = "from setuptools import setup\n"
TREES = {
 "pipfile-only": {"Pipfile": f'[[source]]\nurl = "https://pypi.org/simple"\nname = "pypi"\n\n[packages]\n{P}-pf = "==1.0"\n{P}-range = ">=2"\n{P}-any = "*"\n{P}-git = {{git = "https://example.invalid/x.git", ref = "abc"}}\n{P}-path = {{path = "./local"}}\n\n[dev-packages]\n{P}-pfdev = "*"\n\n[requires]\npython_version = "3.12"\n'},
 "pipfile-with-lock": {
  "Pipfile": f'[packages]\n{P}-pf = "*"\n\n[dev-packages]\n{P}-pfdev = "*"\n',
  "Pipfile.lock": json.dumps({"_meta": {}, "default": {f"{P}-pf": {"version": "==1.0"}}, "develop": {f"{P}-pfdev": {"version": "==2.0"}}}),
 },
 "pipfile-bad": {"Pipfile": "[packages\nx = \n"},
 "setup-literal": {"setup.py": SETUP_HEAD + f'INSTALL_REQUIRES = ["{P}-a>=1", "{P}-b==2.0"]\nsetup(\n    name="{P}-setup",\n    version="0.3.0",\n    install_requires=INSTALL_REQUIRES,\n    extras_require={{"test": ["{P}-t"]}},\n)\n'},
 "setup-inline": {"setup.py": SETUP_HEAD + f'setup(name="{P}-inline", version="1.2", install_requires=["{P}-c"])\n'},
 "setup-computed": {"setup.py": SETUP_HEAD + f'setup(name="{P}-comp", install_requires=open("reqs.txt").read().split())\n'},
 "setup-version-computed": {"setup.py": SETUP_HEAD + f'import mod\nsetup(name="{P}-vc", version=mod.__version__, install_requires=["{P}-d"])\n'},
 "setup-with-pyproject": {
  "setup.py": SETUP_HEAD + f'setup(install_requires=["{P}-e"])\n',
  "pyproject.toml": f'[project]\nname = "{P}-pp"\nversion = "1.0"\ndependencies = ["{P}-f"]\n',
 },
 "setup-cfg": {
  "setup.py": SETUP_HEAD + "setup()\n",
  "setup.cfg": f'[metadata]\nname = {P}-cfg\nversion = 0.9\n\n[options]\ninstall_requires =\n    {P}-g>=1\n    {P}-h\n\n[options.extras_require]\ntest =\n    {P}-ct\n',
 },
 "setup-cfg-only": {
  "setup.cfg": f'[metadata]\nname = {P}-cfgonly\nversion = 1.0\n\n[options]\ninstall_requires =\n    {P}-x>=1\n',
  "pyproject.toml": '[build-system]\nrequires = ["setuptools"]\nbuild-backend = "setuptools.build_meta"\n',
 },
 "setup-cfg-attr": {"setup.cfg": f'[metadata]\nname = {P}-attr\nversion = attr: pkg.__version__\n\n[options]\ninstall_requires = file: reqs.txt\n'},
 "setup-dynamic-pyproject": {
  "pyproject.toml": f'[project]\nname = "{P}-dyn"\nversion = "2.0"\ndynamic = ["dependencies"]\n',
  "setup.py": SETUP_HEAD + f'setup(install_requires=["{P}-dyndep==3.0"])\n',
 },
 "setup-splat": {"setup.py": SETUP_HEAD + f'kw = dict(install_requires=["{P}-k"])\nsetup(name="{P}-splat", version="1", **kw)\n'},
 "setup-rebound": {"setup.py": SETUP_HEAD + f'REQ = ["{P}-r1"]\nREQ = REQ + ["{P}-r2"]\nsetup(name="{P}-rebound", version="1", install_requires=REQ)\n'},
 "pipfile-category": {"Pipfile": f'[packages]\n{P}-run = "==1.0"\n\n[docs]\n{P}-sphinxish = "*"\n'},
 "pipfile-lock-misses": {
  "Pipfile": f'[packages]\n{P}-locked = "*"\n{P}-notlocked = "*"\n',
  "Pipfile.lock": json.dumps({"_meta": {}, "default": {f"{P}-locked": {"version": "==1.0"}}, "develop": {}}),
 },
 "pyproject-pipfile-lock": {
  "pyproject.toml": f'[project]\nname = "{P}-proj"\nversion = "1.0"\ndependencies = ["{P}-direct"]\n',
  "Pipfile": f'[packages]\n{P}-direct = "*"\n\n[dev-packages]\n{P}-devtool = "*"\n',
  "Pipfile.lock": json.dumps({"_meta": {}, "default": {f"{P}-direct": {"version": "==1.0"}, f"{P}-transitive": {"version": "==2.0"}}, "develop": {f"{P}-devtool": {"version": "==3.0"}}}),
 },
 "setup-not-setuptools": {"setup.py": "print('hello')\n"},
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
    out = os.path.join(D, name + ".cdx.json")
    r = subprocess.run([W, "sbom", "scan", "--path", t, "--offline", "--format", "cyclonedx-json", "--output", f"cyclonedx-json={out}"], capture_output=True, text=True)
    print(f"=== {name} exit={r.returncode}")
    if r.returncode != 0: print(r.stderr[-800:]); continue
    doc = json.load(open(out)); comps = []; walk(doc, comps)
    for c in sorted(comps, key=lambda c: c.get("purl", "")):
        if not any(e in c.get("purl", "") for e in ("pypi", "generic/waybill")): continue
        props = {p["name"]: p["value"] for p in c.get("properties", [])}
        print(f"  {c['purl']} scope={c.get('scope','-')} files={props.get('waybill:source-files','-')} role={props.get('waybill:component-role','-')} tier={props.get('waybill:sbom-tier','-')} why={props.get('waybill:unresolved-reason','-')} deriv={props.get('waybill:optional-derivation','-')}")
    for d in doc.get("dependencies", []) or []:
        if d.get("dependsOn"):
            print(f"  edge {d['ref']} -> {sorted(d['dependsOn'])}")
    mc = doc.get("metadata", {}).get("component", {})
    print(f"  subject={mc.get('purl', mc.get('name'))}")
    for p in doc.get("metadata", {}).get("properties", []):
        if p["name"] in ("waybill:unnamed-declarations", "waybill:cataloger-failures", "waybill:graph-completeness", "waybill:graph-completeness-reason"):
            print(f"  {p['name']}={p['value'][:300]}")
