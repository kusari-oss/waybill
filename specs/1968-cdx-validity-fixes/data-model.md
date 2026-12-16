# Data model: CycloneDX validity fixes

## Version license list

One per supported CycloneDX version (1.6, 1.7).

| Field | Meaning |
|---|---|
| version | `CycloneDxVersion::V1_6` or `V1_7` |
| source | that version's `spdx.schema.json`, embedded (`generate/cyclonedx/spdx-<v>.schema.json`), from CycloneDX/specification's `schema/` at the commit recorded in research R5 |
| identifiers | the schema's `enum`: license and exception identifiers, read once per process |

**Rule** (FR-005): `license.id` = an identifier the SPDX list (the `spdx` crate) knows AND the version's list contains. An identifier the crate knows that the version lacks goes to `license.name` (FR-006). Everything else is unchanged:
- a `LicenseRef-` or prose goes to `name`, as today;
- an expression goes to `expression`, as today.

## Maven component name

| Reader | Name before | Name after |
|---|---|---|
| pom (`maven.rs`) | artifact | artifact |
| `gradle.lockfile` | artifact | artifact |
| Gradle static parser, cache reader, subprocess | `group:artifact` | artifact |

The Gradle readers' **dependency names** stay `group:artifact`. They resolve through the edge index's `<namespace>:<name>` key (research R1).

## Merged Maven component

When a design-tier and a source-tier record of one Maven package merge, the component's tier is `source`, mirroring the Go rule for `analyzed` and `source` (research R2). The winner otherwise follows the existing rule: highest confidence, then reader order.

## Deduplicator order

`total_order` sorts by package URL, parent, content hash, first source path, **name**, then **canonical serialisation**. Groups are merged in sorted-key order.
