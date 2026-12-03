# Contract: archives on the wire (spec 1683)

These catalog changes go in `docs/reference/sbom-format-mapping.md`, and their parity extractors land in the same change (the extractor gate is in the lib target).

## A13 (extended): the archive role

| `BinaryRole` | CycloneDX `type` | SPDX 2.3 `primaryPackagePurpose` | SPDX 3 `software_primaryPurpose` |
|---|---|---|---|
| `Archive` (**new**) | `file` | `ARCHIVE` | `archive` |

CycloneDX 1.6 has no archive type, so `file` is the closest. Both SPDX versions have a native archive purpose (research R6). The A13 extractor reads an archive from C10 `archive` on the CycloneDX side.

## C197 `waybill:version-absence` (extended)

Every archive component carries `by-construction`. An archive is never versioned from its name (FR-011), so there is no version to find. On an archive, C197 does not count as an orphan explanation: an unreachable archive takes C45 `unowned-archive`.

## C10 `waybill:binary-class` (extended)

| Value | Meaning |
|---|---|
| `elf`, `macho`, `pe`, `llvm-bitcode`, `clang-offload-bundle` | unchanged |
| `archive` | **new**: a tar, zip or 7z file, or a compressed stream the scan reports (data-model `ArchiveKind`) |

## C252 `waybill:archives-not-opened` (new, document scope)

**Scope:** emitted only when at least one archive was not descended into. A tree with no such archive has no C252 (FR-012).

**Value:** a JSON array sorted by `path`, in canonical JSON:

```json
[{"compression":"xz","format":"stream","path":"lib/payload.xz","reason":"unsupported-compression"},
 {"format":"zip","path":"share/tool.zip","reason":"not-supported-format"},
 {"format":"tar","path":"a.tar!/b.tar!/c.tar!/d.tar","reason":"nesting-depth"}]
```

- **`path`:** the occurrence-path form (data-model).
- **`reason`:** one of `unsupported-compression`, `not-supported-format`, `over-budget`, `nesting-depth`, `unreadable`.
- **`format`:** `tar`, `zip`, `7z` or `stream`.
- **`compression`:** omitted when there is none.

**Carriers:**
- CycloneDX: a `metadata.properties[]` entry;
- SPDX 2.3 and SPDX 3: a document-scope annotation in the standard waybill envelope.

Parity is `SymmetricEqual`.

**Justification (Principle V):** CycloneDX `compositions` can say a component's assemblies are `unknown`, and the cap below uses that. No format has a field for *why* part of the subject was not analysed. Audit in research R6.

## Native coverage: spec 1677's decision

When C252 is non-empty, the scan cannot know what the unopened archives hold. So every ecosystem's CycloneDX `assemblies` aggregate that would be `complete` becomes `incomplete`; `unknown` and `incomplete` stay as they are (FR-004, research R6). The same `Coverage` drives:
- the SPDX 2.3 and SPDX 3 E1 annotation, whose `complete_ecosystems` loses those ecosystems;
- SPDX 3's dependency-claims, which follow `dependencies` and are unchanged.

`dependencies` is unchanged: what is listed keeps its edge claims. The archive components themselves sit in the `generic` group like other file-level binary components.

## Occurrence paths

There is no new row. A component found inside an archive carries `<archive>!/<member>` in the fields that already hold its paths:
- C18 `waybill:source-files`;
- CycloneDX `evidence.occurrences[].location`;
- the spec 1681 alias paths.

For example: `wheels/_devel.tar!/lib/pkgconfig/hip.pc` (illustrative). A file that is both extracted beside the archive and inside it is one component listing both paths (US2 AS3).

## Absent when

- **No archive files:** no archive component, no C252, and the document is byte-identical to today (FR-012).
- **Excluded files:** an OS-owned or reader-claimed path, a path under a directory discovery skips, an `ar` archive, or a compressed single file the scan decodes. None of these is reported.
