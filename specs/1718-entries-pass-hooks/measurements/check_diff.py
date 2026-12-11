"""Spec 1718 T013: every changed baseline differs from HEAD only in C255
(the cataloger-failures value) and C105 (the completeness reason). Prints,
per scan, the C255 entries added and the C105 text after."""
import json, subprocess, sys, re
C255, C105 = "waybill:cataloger-failures", "waybill:graph-completeness-reason"
files = [l[3:] for l in subprocess.run(["git","status","--short","waybill-cli/tests/fixtures"],capture_output=True,text=True).stdout.splitlines() if l.startswith(" M") and not l.endswith(".actual.json")]
def unwrap(t):
    for _ in range(4): t = t.replace('\\"','"').replace('\\\\','\\')
    return t
def c255(text):
    m = re.search(r'"value": ?"(\[\{\\"cataloger.*?\}\])"', text) or re.search(r'cataloger-failures.{0,40}?(\[\{.*?\}\])', unwrap(text))
    return m.group(1) if m else None
def blank(text):
    # remove every C255 array and C105 reason text wherever they appear
    t = re.sub(r'\[\{\\+"cataloger\\+".*?\}\]', '<C255>', text)
    t = re.sub(r'(cataloger-input-unavailable: )[a-z_:, -]+', r'\1<LIST>', t)
    return t
bad = 0
for f in sorted(files):
    old = subprocess.run(["git","show",f"HEAD:{f}"],capture_output=True,text=True).stdout
    new = open(f).read()
    if blank(old) != blank(new):
        bad += 1; print("DIFFERS ELSEWHERE:", f)
        continue
    added = sorted(set(re.findall(r'pass:[a-z-]+\\*",\\*"input\\*":\\*"[a-z_-]+\\*",\\*"reason\\*":\\*"input-[a-z]+', unwrap(new))) - set(re.findall(r'pass:[a-z-]+\\*",\\*"input\\*":\\*"[a-z_-]+\\*",\\*"reason\\*":\\*"input-[a-z]+', unwrap(old))))
    reason = re.findall(r'cataloger-input-unavailable: [a-z_:, -]+', unwrap(new))
    print(f.replace("waybill-cli/tests/fixtures/",""), [a.replace('\\','').replace('"','') for a in added], sorted(set(reason)))
print(len(files), "files;", bad, "differ outside C255/C105")
sys.exit(1 if bad else 0)
