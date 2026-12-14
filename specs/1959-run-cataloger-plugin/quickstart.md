# Quickstart: run a cataloger plugin

Read `docs/reference/cataloger-documents.md#trust` first. A plugin is arbitrary code that waybill runs with your permissions.

## Run the example as a plugin

```sh
waybill sbom scan --path examples/plugins/waybill-fixture-deps/project \
  --plugin examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py \
  --format cyclonedx-json --output /tmp/out.cdx.json
```

stderr:

```text
WARN running plugin examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py (sha256 …) with your permissions, unsandboxed; its output is accepted as written
```

The SBOM equals the one from importing the example's committed output, except that `waybill:imported-documents` names the plugin's digest.

## Pin it to the file you reviewed

```sh
shasum -a 256 examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py
waybill sbom scan --path … --plugin "examples/plugins/waybill-fixture-deps/waybill_fixture_deps.py@sha256:<that digest>" …
```

Change one byte of the script, and the scan refuses to run it.

## Write a plugin

- **Input:** read the scan root from your first argument. Optionally read the context from stdin: the root, the scan mode, and whether the scan is offline.
- **Output:** write one `waybill-cataloger-document/v1` to stdout, entries only (see `--import-catalogers`). Write anything else to stderr.
- **Exit status:** exit 0. Any other status ends the scan.
- **Offline:** respect `"offline": true`. waybill cannot enforce it.
