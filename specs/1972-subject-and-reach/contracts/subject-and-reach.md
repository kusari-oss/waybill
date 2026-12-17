# Contract: a document's subject and what its root reaches

Applies to every `sbom scan` document, in all three formats, and to each `--split` document over its own components.

## S1. Which JAR is the subject

| Scan | A JAR's primary coordinate is the subject when | Otherwise |
|---|---|---|
| `--image` | never | the image is the subject (#1170) |
| `--path` | (a) its artifactId equals the scan's target name, ignoring case; or (b) it is unclaimed, at `<scan root>/target/<artifactId>-<version>.jar` | the root ladder, as if there were no coordinate |

- Only the first JAR satisfying S1 is the subject. Every other JAR, matching or not, is a component with its own coordinate.
- A main module with the same package URL as the coordinate still takes precedence (`pass:scan-target-coord`, unchanged).

## S2. The subject's reference

A JAR subject is named by `pkg:maven/<group>/<artifact>@<version>` in:
- CycloneDX: `metadata.component.bom-ref`, `metadata.component.purl`, and the root's `dependencies[].ref`;
- SPDX 2.3: the package `documentDescribes` names (SPDXID derived from the package URL; `externalRefs` carries it);
- SPDX 3: the `rootElement` package's `software_packageUrl`.

Every CycloneDX `dependencies` reference, whether `ref`, `dependsOn` or `provides`, is a `bom-ref` the document contains (FR-005).

## S3. The root's targets

The root's targets are:
- its own relationships;
- an edge to every main module other than itself;
- its anchors;
- lockfile-resolve components;
- and, only when the scan is an image or has no main module, every component that has no container and that no relationship targets.

The result does not depend on `--root-name`, `--root-version`, `--root-purl` or any other root flag (FR-007). Main modules are counted before a named root demotes them.

## S4. Reasons

- In a scan with main modules (and not an image), every unreachable component that is not file-tier carries `waybill:orphan-reason` (FR-006).
- A reachable component carries none (FR-013).
- See [orphan-labels.md](orphan-labels.md).

## Invariants checked by tests

| Id | Statement | Where |
|---|---|---|
| R1 | the same tree, scanned with no flag and with `--root-name`, has the same reachable set and the same `waybill:orphan-reason` per component, in each format | `subject_and_reach.rs` |
| R2 | every CycloneDX `dependencies` reference resolves | `cdx_validity.rs`, over every committed document |
| R3 | the three formats name the same subject package URL | `subject_and_reach.rs` |
| R4 | no reachable component carries `waybill:orphan-reason` | `subject_and_reach.rs`, plus a check over every committed document |
