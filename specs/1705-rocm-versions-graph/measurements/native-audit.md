# FR-005: standards-native fields, read from the vendored schemas

Read from `waybill-cli/tests/fixtures/schemas/{cyclonedx-1.6,spdx-2.3,spdx-3.0.1}.json` and the existing emitters, 2026-12-08.

| What | CycloneDX 1.6 | SPDX 2.3 | SPDX 3.0.1 | Decision |
|---|---|---|---|---|
| A component's source: repository and commit (FR-007) | `externalReferences[type=vcs]` (`vcs` is in the type enum: "Version Control System"). `pedigree.commits[{uid, url}]` also exists. | package `externalRefs[]`, category `OTHER`, type `vcs`. `sourceInfo` is free text. | `software_sourceInfo` | **Native.** An `ExternalReference { ref_type: "vcs", url: "git+<repo>@<commit>" }`: the path milestone 776 built and the existing vcs parity row checks. Each format already emits it (`cyclonedx/builder.rs:2150`, `spdx/packages.rs:582`, `spdx/v3_packages.rs:199`). The `git+<url>@<commit>` spelling is SPDX's `downloadLocation` VCS form, and carries both facts in one value. `pedigree.commits` has no SPDX counterpart, so it would break parity. |
| A submodule's own identity | PURL | PURL | PURL | **Native.** The git-submodule reader's `identity()` (`git_submodule/identity.rs:23`), unchanged: `pkg:github/rocm/rocm-libraries@<sha>`. |
| A submodule's path and patches | `pedigree.patches[]` requires a `type` (`unofficial`, `monkey`, `backport`, `cherry-pick`) the manifest does not state, and a diff the manifest only names by path. | none | none | **New annotation row** (`waybill:therock-submodule`: `{path, patches}`). Writing `pedigree.patches` would mean guessing each patch's type. |
| How the component was found | — | — | — | Existing row C55 `waybill:source-mechanism`, new value `therock-manifest`. |
| File → package (FR-010) | `dependencies[].dependsOn` | `DEPENDS_ON` | `dependsOn` relationship | **Native**, through the existing exact-PURL `depends` path (`resolve_exact_purl_dep`) spec 1681 uses for binary → file edges. |
| Inherited scope (FR-012) | `scope: excluded` (enum `required`, `optional`, `excluded`) | the container's relationship type (`TEST_DEPENDENCY_OF`, …) toward the same element | the relationship's `scope` (`LifecycleScopeType`) | **Native**, with the existing rows C42 `waybill:lifecycle-scope` and C62 `waybill:lifecycle-scope-derivation` gaining the value `inherited`. |
| The ROCm release (Clarification 3) | No field names a distribution's release. `metadata.component` is the document's subject, which root selection picks and need not be TheRock, and its `version` would make the release a version. | none | none | **New per-component row** on the TheRock component `pkg:github/rocm/therock@<the_rock_commit>` (`waybill:therock-release`: `{rocm_package_version, rocm_version, manifest}`). Per-component annotations reach all three formats through the existing channel; a document-scope row would add a field to every emitter for one value the component already carries. |
| A bundled tree's candidate record (FR-011) | `pedigree.variants` exists, but it says the relation is unknown, and SPDX has no counterpart. | none | none | Decided after `bundled.md` (T006): a join uses native fields (the record's version and PURL), and a candidate needs a new row. |
| Ambiguous file → package (no edge) | — | — | — | Count added inside C225's existing value (`file-package-edges`), no new row. |

**Result:** three new rows at most:
- `waybill:therock-submodule`;
- `waybill:therock-release`;
- the bundled-candidate row, only if T006 finds no join.

They also add one value to each of two existing rows: `inherited` to C62 and `therock-manifest` to source-mechanism. Everything else is native.
