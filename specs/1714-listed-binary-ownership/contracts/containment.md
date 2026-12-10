# Contract: a listed binary is contained in its lister (US1, FR-001, FR-002)

## Input

A binary file component (`?file-sha256=` PURL) owned in either of two ways:
- **Listed:** its root-relative path, or one of its alias paths, appears in the C227 `waybill:embedded-path-binaries` list of some component L. L is an installed record (spec 1534), a TheRock submodule (spec 1705) or a vendored-tree component (US3).
- **Attributed by records:** records attribute it through exported targets, the record name or `-l` names. Spec 1705's selection chooses its owners L: versioned records stating one version, else exactly one versionless record (FR-018).

The contained file's container is L, one copy per distinct L.

## Output, per format

| Format | Emitted |
|---|---|
| CycloneDX 1.6/1.7 | The file component nested in L's `components[]`, `bom-ref` `<file purl>#<L's bom-ref chain>` (existing nesting rule). Its `dependencies` entries use that `bom-ref`. |
| SPDX 2.3 | One package for the file. A relationship `L CONTAINS file`. |
| SPDX 3.0.1 | One `software_Package` for the file. A `Relationship` with `relationshipType: contains`, from L to the file. |

- **Several listers:** one SPDX package contained by each, and one CycloneDX copy under each (spec 1536).
- **C227 is unchanged** on L.

## Reachability and orphan reasons

- **L reachable:** the file is reachable and carries no `waybill:orphan-reason`.
- **L unreachable:** the file carries `contained-in-orphan`, unless the file is under test data, where `test-data-binary` stays.
- **Never `unowned-binary`** for a listed binary.

## Unchanged

- Spec 1705's file → package `dependsOn` edge is no longer emitted (FR-018). A file whose attributing records disagree on version is neither contained nor given an edge, and C225 `file-package-containment.ambiguous` counts it.
- A binary that already has a container keeps it: a pip-owned binary (spec 1536), or a vendored-tree build (US3). The pass skips it even if some C227 also lists it.
- A binary listed by nothing keeps `unowned-binary`.
