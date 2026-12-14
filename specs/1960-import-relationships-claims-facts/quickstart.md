# Quickstart: a CBOM-shaped plugin

Read `docs/reference/cataloger-documents.md#trust` first.

A plugin that inventories a crypto library might write:

```json
{"schema": "waybill-cataloger-document/v1", "waybill_version": "0.0.0", "cataloger": "waybill-fixture-cbom", "status": "ran",
 "entries": [
   {"purl": "pkg:generic/waybill-fixture-cryptolib@3.1.0", "name": "waybill-fixture-cryptolib", "version": "3.1.0", "source_path": "lib/libwaybill-fixture-crypto.so.3"},
   {"purl": "pkg:generic/waybill-fixture-crypto-api@1.0", "name": "waybill-fixture-crypto-api", "version": "1.0", "source_path": "lib/libwaybill-fixture-crypto.so.3"}
 ],
 "relationships": [{"from": "pkg:generic/waybill-fixture-cryptolib@3.1.0", "to": "pkg:generic/waybill-fixture-crypto-api@1.0", "type": "provides"}],
 "claims": {"other": ["lib/libwaybill-fixture-crypto.so.3"]},
 "facts": [{"id": "inventory-coverage", "value": {"assets": "libraries-only"}}]}
```

```sh
waybill sbom scan --path . --plugin ./waybill-fixture-cbom.sh --format cyclonedx-json --output out.cdx.json
```

In the SBOM:
- **The `provides` edge:** the library's `dependencies` entry has `"provides": ["pkg:generic/waybill-fixture-crypto-api@1.0"]`. SPDX writes `OTHER`/`other` with comment `provides`.
- **The claim:** the binary tier does not list `lib/libwaybill-fixture-crypto.so.3` a second time.
- **The fact:** `metadata.properties` has `waybill-fixture-cbom:inventory-coverage`.
- **The record:** `waybill:imported-relationships` lists the edge.

`waybill-fixture-crypto-api` is synthetic. How a CBOM names an algorithm is #1810's to decide; this spec implies no convention for it.
