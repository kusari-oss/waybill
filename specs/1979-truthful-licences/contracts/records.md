# Contract: new component records (spec 1979)

Both are component scope, written in all three formats, each with a format-mapping row and an extractor per format. Each is absent when it has nothing to say.

## C343 `waybill:licence-disagreement`

- **Value:** a JSON array, sorted by `source` then `value`, of `{"source": "deps-dev" | "package", "value": "<expression or text>"}`.
- **`deps-dev`:** the lookup's expression that was not declared, because the package's own licence parses and means something else.
- **`package`:** the package's own licence text that was not declared, because it does not parse and the lookup's expression does.
- **CycloneDX:** a component property whose value is the array as a JSON string.
- **SPDX 2.3 and 3:** the `waybill-annotation/v1` annotation on the package.
- **Parity:** `SymmetricEqual`.
- **No native field** (R3).

## C344 `waybill:vcpkg-port-version`

- **Value:** a string of the port's non-zero `port-version` integer, e.g. `"2"`.
- **On:** a vcpkg component an overlay port provides.
- **CycloneDX:** a component property. **SPDX 2.3 and 3:** an annotation.
- **Parity:** `SymmetricEqual`.
- **No native field** (R7): the version is the upstream version.

## C294 `waybill:license-source`, one value added

`deps-dev`: the declared licence is the one deps.dev gave, either because the package states none, or because its own does not parse (FR-003b). The row is a plain string; only its catalog text changes.

## Unchanged, reused

C263 `waybill:licence-files` (spec 1713) on a Go module licensed from its own file. The internal `waybill:licence-sources` annotation carries the text and path; it is filtered from output.
