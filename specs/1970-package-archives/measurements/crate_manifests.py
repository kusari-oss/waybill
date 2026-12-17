"""Spec 1970: what a .crate's own Cargo.toml says, over a directory of crates.

Usage: python3.11+ -I -B crate_manifests.py <dir>   (e.g. ~/.cargo/registry/cache/<index>)

For every *.crate: the member that is `<top>/Cargo.toml` (one directory deep),
its size, whether [package] name and version are plain strings, and whether
the top directory is `<name>-<version>`. Prints a summary and every exception.
"""
import sys, tarfile, tomllib, pathlib, collections

root = pathlib.Path(sys.argv[1]).expanduser()
crates = sorted(root.rglob("*.crate"))
sizes, problems, tally = [], [], collections.Counter()
for c in crates:
    try:
        with tarfile.open(c, "r:gz") as t:
            manifests = [m for m in t.getmembers() if m.name.count("/") == 1 and m.name.endswith("/Cargo.toml")]
            if len(manifests) != 1:
                problems.append((c.name, f"{len(manifests)} depth-1 Cargo.toml")); tally["manifest-count"] += 1; continue
            m = manifests[0]
            sizes.append(m.size)
            pkg = tomllib.loads(t.extractfile(m).read().decode()).get("package", {})
            name, version = pkg.get("name"), pkg.get("version")
            if not (isinstance(name, str) and isinstance(version, str)):
                problems.append((c.name, f"name={name!r} version={version!r}")); tally["not-literal"] += 1; continue
            if m.name.split("/")[0] != f"{name}-{version}":
                problems.append((c.name, f"top {m.name.split('/')[0]} != {name}-{version}")); tally["top-dir"] += 1
            if c.name != f"{name}-{version}.crate":
                problems.append((c.name, f"file name != {name}-{version}.crate")); tally["file-name"] += 1
            tally["read"] += 1
    except Exception as e:  # noqa: BLE001 - a measurement: report and go on
        problems.append((c.name, f"error {type(e).__name__}: {e}")); tally["error"] += 1
sizes.sort()
print(f"crates {len(crates)}  {dict(tally)}")
if sizes:
    print(f"Cargo.toml bytes: min {sizes[0]}  median {sizes[len(sizes)//2]}  max {sizes[-1]}")
for p in problems:
    print("  ", *p)
