# Contract: CISA elements 12 and 13 recipes (Appendix A)

Each recipe prints one line, `<with> of <total> components carry a hash`, then `file-sha256: <with> of <total>` over the components whose package URL carries `file-sha256` (file-level binaries, static libraries, archives), then one line per component kind, `<kind>: <with> of <total>`. It prints nothing when no component carries a hash. So `cisa_2026_coverage_matrix.rs`'s non-empty rule still fails a document with no hashes.

- **Kind:** CycloneDX `type`; SPDX 2.3 `primaryPackagePurpose` (`NONE` when absent); SPDX 3 `software_primaryPurpose` (`none` when absent).
- **Components:** CycloneDX objects with `bom-ref` and `type` anywhere in the document (nested included, `metadata.component` included); SPDX 2.3 `packages[]`; SPDX 3 `software_Package` elements.
- **`file-sha256` line:** CycloneDX `purl`; SPDX 2.3 the `purl` external reference; SPDX 3 `software_packageUrl`. It is the line SC-004 reads (SDK before: 824 of 2,692).
- **Binding check:** this recipe reports and does not enforce; invariant I17 enforces (FR-007).
- **Element 13** prints the same share, counting a component when it has a hash whose algorithm is named.
