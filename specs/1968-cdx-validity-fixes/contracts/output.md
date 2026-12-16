# Contract: what changes in a CycloneDX document

## `licenses` (#1928)

For each license entry waybill writes, `license.id` holds an identifier only when the declared `specVersion`'s license list contains it.

```json
{"license": {"id": "MIT", "acknowledgement": "declared"}}
{"license": {"name": "SMAIL-GPL", "acknowledgement": "declared"}}
```

The first is listed in 1.6 and 1.7. The second is in neither 1.6's list nor written as an id there; in a 1.7 document, whose list has it, it is `{"id": "SMAIL-GPL"}`.

- **A component with `MIT AND SMAIL-GPL`:** two entries, `MIT` in `id` and `SMAIL-GPL` in `name`. The array form is unchanged.
- **An expression** (`expression`): unchanged. The schema does not check its operands against the list.
- **SPDX 2.3 and SPDX 3:** unchanged.

## Maven components (#2007)

- A Maven component's `name` is its artifact, whichever reader found it: `aws-lambda-java-core`, never `com.amazonaws:aws-lambda-java-core`.
- **The group:** remains in the package URL's namespace. waybill writes no CycloneDX `group` field today (checked on the reproduction), and this spec doesn't add one.
- **One component per package:** a package declared by a Gradle build and a pom is one component. Its tier is `source` when either record was `source`.
- **`bom-ref`s and dependency edges:** unchanged for every package.

## Order

The same scan of the same tree gives the same component order, including between components that share a package URL.
