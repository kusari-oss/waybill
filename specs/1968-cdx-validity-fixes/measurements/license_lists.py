"""Spec 1968 research R5: the CycloneDX versions' license lists against waybill's.

    python3 -I -B specs/1968-cdx-validity-fixes/measurements/license_lists.py <spdx-1.6.schema.json> <spdx-1.7.schema.json> <spdx crate identifiers.rs>

The schema files are CycloneDX/specification's `schema/spdx.schema.json` on
its `1.6` and `1.7` branches; the crate file is the `spdx` crate's
`src/identifiers.rs` (0.10.9, SPDX License List 3.27.0). Prints each list's
size and the crate license ids each version's enum lacks. The enums also hold
exception ids, which the crate keeps in a separate list.
"""
import json, re, sys, pathlib

v16, v17, crate = (pathlib.Path(a) for a in sys.argv[1:4])
src = crate.read_text()
body = src.split("pub const LICENSES: &[(&str, &str, u8)] = &[", 1)[1].split("\n];", 1)[0]
ids = sorted(set(re.findall(r'\(\s*"([^"]+)"\s*,\s*r?#?"', body)))
version = re.search(r'pub const VERSION: &str = "([^"]+)"', src).group(1)
print(f"spdx crate: SPDX License List {version}, {len(ids)} license ids")
for label, path in (("1.6", v16), ("1.7", v17)):
    enum = set(json.loads(path.read_text())["enum"])
    missing = sorted(set(ids) - enum)
    print(f"CycloneDX {label}: enum {len(enum)}; crate license ids it lacks: {len(missing)}")
    print("  " + " ".join(missing))
