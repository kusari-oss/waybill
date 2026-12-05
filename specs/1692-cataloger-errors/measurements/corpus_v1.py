"""For every git corpus target: package-lock.json files at the pinned commit and their lockfileVersion."""
import base64, json, re, subprocess, sys
text = open(sys.argv[1]).read()
blocks = re.split(r"CorpusTarget \{", text)[1:]
for b in blocks:
    m = re.search(r"name: \"([^\"]+)\"", b)
    if not m: continue
    name = m.group(1)
    url = re.search(r'clone_url:\s*"https://github.com/([^"]+)"', b)
    sha = re.search(r'hex:\s*"([0-9a-f]{40})"', b)
    if not url or not sha:
        print(f"{name}\tNOT-GIT-OR-NO-SHA"); continue
    repo, sha = url.group(1), sha.group(1)
    r = subprocess.run(["gh", "api", f"repos/{repo}/git/trees/{sha}?recursive=1"], capture_output=True, text=True)
    if r.returncode != 0:
        print(f"{name}\tAPI-ERROR\t{r.stderr.strip()[:80]}"); continue
    tree = json.loads(r.stdout)
    locks = [e for e in tree["tree"] if e["path"].split("/")[-1] == "package-lock.json" and e["type"] == "blob"]
    row = [name, f"files={len(tree['tree'])}", f"truncated={tree.get('truncated')}", f"locks={len(locks)}"]
    for e in locks:
        blob = json.loads(subprocess.run(["gh", "api", f"repos/{repo}/git/blobs/{e['sha']}"], capture_output=True, text=True, check=True).stdout)
        raw = base64.b64decode(blob["content"])
        try:
            v = json.loads(raw).get("lockfileVersion")
        except Exception as ex:
            v = f"unparseable({type(ex).__name__})"
        row.append(f"{e['path']}:v{v}")
    print("\t".join(row))
