"""Spec 1713: census of the `license` stanza in installed Homebrew formula
sources (`<Cellar>/<formula>/<version>/.brew/<formula>.rb`), and of the
`share/doc/<dir>` convention in the same kegs.

Usage: python3 -I -B homebrew_census.py [<Cellar dir>]   (default /opt/homebrew/Cellar)
"""
import collections, glob, os, re, sys
cellar = sys.argv[1] if len(sys.argv) > 1 else "/opt/homebrew/Cellar"
forms = collections.Counter(); ex = collections.defaultdict(list)
for p in glob.glob(f"{cellar}/*/*/.brew/*.rb"):
    t = open(p, errors="replace").read()
    ms = list(re.finditer(r'^(\s*)license\s+(.*)$', t, re.M))
    if not ms:
        forms["none"] += 1; continue
    v = ms[0].group(2).strip()
    if re.fullmatch(r'"[^"]+"', v): k = "string"
    elif v.startswith(":"): k = "symbol"
    elif re.match(r'(any_of|all_of):', v): k = "any/all one line" if v.endswith("]") else "any/all multi-line"
    elif "with:" in v: k = "string with exception"
    else: k = "other"
    forms[k] += 1
    if len(ex[k]) < 3: ex[k].append(p.split("/")[-4] + ": " + v[:80])
kegs = glob.glob(f"{cellar}/*/*/")
doc = same = lic = 0
for k in kegs:
    formula = k.rstrip("/").split("/")[-2]; d = os.path.join(k, "share/doc")
    names = [x for x in os.listdir(d) if os.path.isdir(os.path.join(d, x))] if os.path.isdir(d) else []
    if not names: continue
    doc += 1; same += formula in names
    lic += any(re.match(r"(license|copying|notice)", f, re.I) for n in names for f in os.listdir(os.path.join(d, n)))
print(f"kegs {len(kegs)}; formula sources {sum(forms.values())}; license forms {dict(forms)}")
for k, v in ex.items():
    if k != "string": print(" ", k, v)
print(f"kegs with share/doc/<dir> {doc}; a dir named as the formula {same}; a licence file in share/doc/* {lic}")
