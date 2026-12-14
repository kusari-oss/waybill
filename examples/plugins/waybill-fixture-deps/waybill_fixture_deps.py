#!/usr/bin/env python3
"""An example waybill plugin: reads a contrived manifest and writes a
cataloger document for `waybill sbom scan --import-catalogers`.

Usage: python3 -I -B waybill_fixture_deps.py <project-dir> > deps.json

It reads <project-dir>/waybill-fixture.deps and writes a
waybill-cataloger-document/v1 to stdout. Standard library only.

Read docs/reference/cataloger-documents.md#trust before running any plugin:
a plugin is arbitrary code, and runs with your permissions.
"""
import json
import sys
from pathlib import Path

CATALOGER = "waybill-fixture-deps"
MANIFEST = "waybill-fixture.deps"


def fail(message):
    print(f"waybill_fixture_deps: {message}", file=sys.stderr)
    return 1


def entry(name, version, **fields):
    # Paths are relative to the scan root: scan <project-dir> itself.
    return {
        "purl": f"pkg:generic/{name}@{version}",
        "name": name,
        "version": version,
        "source_path": MANIFEST,
        "sbom_tier": "source",
        **fields,
    }


def main(argv):
    if len(argv) != 2:
        return fail("usage: waybill_fixture_deps.py <project-dir>")
    path = Path(argv[1]) / MANIFEST
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except OSError as e:
        return fail(f"cannot read {path}: {e}")

    project = None
    packages = []
    for number, line in enumerate(lines, 1):
        fields = line.split("#", 1)[0].split()
        if not fields:
            continue
        if len(fields) != 3:
            return fail(f"{path}:{number}: expected three fields, found {len(fields)}")
        if fields[0] == "project":
            project = (fields[1], fields[2])
        else:
            packages.append(fields)
    if project is None:
        return fail(f"{path}: no project line")

    names = [name for name, _, _ in packages]
    entries = [
        # The project is the main module: waybill makes it the root when
        # nothing else in the scan is one.
        entry(project[0], project[1], depends=names, depends_ecosystem="generic", role="main-module"),
    ]
    for name, version, owner in packages:
        # A bare key: waybill emits it as waybill-fixture-deps:owner.
        entries.append(entry(name, version, annotations={"owner": owner}))

    document = {
        "schema": "waybill-cataloger-document/v1",
        "waybill_version": "0.21.1",
        "cataloger": CATALOGER,
        "status": "ran",
        "entries": entries,
    }
    json.dump(document, sys.stdout, indent=2)
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
