# Quickstart: import a cataloger document

Read `docs/reference/cataloger-documents.md#trust` first: a plugin is arbitrary code, and waybill accepts its document as written.

## Run the example

```sh
cd examples/plugins/waybill-fixture-deps
python3 -I -B waybill_fixture_deps.py project > /tmp/waybill-fixture-deps.json
waybill sbom scan --path project --import-catalogers /tmp/waybill-fixture-deps.json \
  --format cyclonedx-json --output /tmp/out.cdx.json
```

stderr carries one line per imported document:

```text
WARN importing cataloger document /tmp/waybill-fixture-deps.json as cataloger waybill-fixture-deps (sha256 …); its contents were not produced by waybill and are accepted as written
```

The SBOM shows:
- the project, as the root;
- its packages, each with `waybill-fixture-deps:owner`;
- `waybill:imported-by` on each imported component;
- `waybill:imported-documents` in the metadata.

## Write your own

1. **Start from a dump:** `waybill sbom scan --path <tree> --dump-catalogers <dir>` shows v1 documents for every built-in cataloger.
2. **Write a document** with:
   - `schema` `waybill-cataloger-document/v1`;
   - `status` `ran`;
   - your own `cataloger` id;
   - `entries` only.
3. **Paths** are relative to the scan root.
4. **Keys:** put your own keys bare, or under `<your id>:`. `waybill:` keys are refused.
5. **Main module:** mark your project's main module with `"role": "main-module"`.
6. **Validate** against `docs/reference/cataloger-document.schema.json`, then scan with `--import-catalogers`.

## Check it is safe to run

Only run a plugin you trust completely and have read yourself. It runs with your permissions and can do anything you can.
