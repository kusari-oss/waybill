# Research: File-level components name the technique that identified them (spec 1964)

Each entry says whether it was **measured** (with the command), **read** (file and line at `main` `03e7381b`), or **predicted**. Predictions are checked at the task that uses them.

## R1. Where the technique and confidence are set (read)

- **One rule, two call sites.** A reader entry becomes a component in `scan_fs/mod.rs` (`technique: entry_technique(entry)`, `confidence: PACKAGE_DB_CONFIDENCE`, around line 1187). The Nix closure's store-contents path mirrors it (`package_db/nix/closure/contents.rs::component_from_entry`, around line 469), and a test pins that mirror to the scan's conversion field by field.
- **`entry_technique`** (`scan_fs/mod.rs`, around line 188): it takes the evidence kind's decision (spec 1648 `binary::binary_kind_technique`), else `PackageDatabase`. **`PACKAGE_DB_CONFIDENCE`** is 0.85 (`scan_fs/mod.rs:89`).
- **`PackageDbEntry` has no technique field,** so "set it in each builder" would mean adding a field to a 31-field struct and touching every constructor. Rejected.
- **The builders of file-level entries** (`scan_fs/binary/entry.rs`) all set `evidence_kind: None`:
  - `make_file_level_component(_hashed)` (around lines 707, 793);
  - `make_device_code_component` (around line 888);
  - `make_static_library_component` (around line 936).

  Archives, contained copies (spec 1714) and owned binaries (spec 1536) reuse these entries or their package URLs.
- **The file tier** builds its components directly (`scan_fs/file_tier/mod.rs:257`): `HashMatch`, confidence 1.0, no package URL.

**Decision:** set the rule in the conversion, keyed on the package URL. A new helper, beside `entry_technique`, gives `(HashMatch, 1.0)` for an entry whose package URL carries `?file-sha256=` and today's rule otherwise. Both call sites use it.
- **The `file-sha256` check is first,** because the identity is the hash whatever else the entry carries. No file-level builder sets an evidence kind (read), so the order changes nothing today.
- **`?file-sha256=` is the codebase's own test** for a file-level component. It's used in eight production places, among them spec 1714's containment (`installed_lib/contain.rs:42`), spec 1712's deployable files (`generate/bsi.rs:78`) and TheRock's join (`therock/join.rs:93`).

**Alternative rejected:** a new evidence kind (`file-hash`). It would put a new `waybill:evidence-kind` value in documents, which this spec forbids (FR-008, spec Constraints).

## R2. What reads the technique or confidence (read)

Production readers (`grep -rn "evidence.technique\|evidence.confidence\|effective_technique\|is_binary_side"`, test modules excluded):
- **The CycloneDX emitter** (`generate/cyclonedx/evidence.rs`): maps `HashMatch` to `hash-comparison` (also in `docs/architecture/generation.md`).
- **The SPDX 2.3 and SPDX 3 emitters** (`generate/spdx/annotations.rs:354`, `v3_annotations.rs:396`): the D1 annotation writes the kebab name, which for `HashMatch` is `hash-match` (`waybill-common/src/resolution.rs`).
- **The deduplicator** (`resolve/deduplicator.rs`):
  - `effective_technique` and `is_binary_side` test only for `BinaryAnalysis`;
  - the group sort orders by confidence;
  - `also` is recorded only when one side is binary-side.
- **Nothing compares a confidence to a value,** and `PACKAGE_DB_CONFIDENCE` has no other user (measured with `grep`).
- **D1 parity is `PresenceOnly`** (`parity/extractors/mod.rs:966`), so the new values cannot fail it.
- **Spec 1646's DEBUG census** (`census_entry_technique`, target `waybill::version_census`) reports a Go binary's file-level entry as `detected-go` with its technique. That technique becomes `hash-match`. No test asserts it: `tests/binary_kind_technique.rs` K5 checks only that `detected-go` entries are not `pkg:golang/` (read). The census now reports the technique the component gets, through `entry_technique` = `entry_evidence(..).0`.
- **The Nix closure mirror** (`closure/contents.rs::component_from_entry`) only converts modules recovered from a binary (cargo-auditable, Go BuildInfo), never a `file-sha256` entry, so its rule cannot change a document. It uses `entry_evidence` so the two cannot drift, and its field-by-field test now compares technique and confidence too.

## R3. Can a merge change? (read; verified by the masked diff)

**The key.** The deduplicator groups by ecosystem, name, version, parent package URL, the Pants anchor namespace, and `content_hash(purl)`, the text after `file-sha256=` (`deduplicator.rs:127, 211`).
- A component with a `file-sha256` qualifier can only group with components carrying the same hash, the same name and the same parent.
- Every such component goes through the same rule, so all of them change together, from (`PackageDatabase`, 0.85) to (`HashMatch`, 1.0).

**The sort and the record.**
- **The sort is stable,** so equal confidences keep their order. The winner can't change.
- **`also` is written only when a side is binary analysis.** Neither old nor new technique is, so `also` can't change.

**Prediction:** no merge outcome changes. This is verified by the masked diff (R5), which would show any other field moving.

## R4. The documents that change (measured)

- **CycloneDX:** 381 file-level components in 160 committed documents under `waybill-cli/tests/fixtures` say `manifest-analysis` at 0.85 (`predict.py`, reading the tracked files at the base). Spec 1963's `output_audit.txt` said 382 in 161: it globbed the working tree, which held a gitignored failed-test output, `pkg_alias_binding/image-baz.cdx.actual.json`.
- **SPDX:** 376 file-level packages in 157 SPDX 2.3 documents, and 376 in 157 SPDX 3 documents, have a D1 annotation saying `package-database` at 0.85. This was measured by walking each document's packages, or `@graph`, for a `file-sha256` package URL and its `evidence.identity` annotation.
- **The gap** (381 against 376 components, 160 against 157 documents) is three suites that commit CycloneDX only: `catalog_facts`, `cataloger_errors` and `pkg_alias_binding`. They hold the other 5 components (`predict.py`).
- **Owning suites:** 479 JSON files under the fixtures contain `file-sha256=`, in 30 fixture directories. The largest are `binary_hashes_version_files` (63), `llvm_runtime_ownership` (51), `file_tier_archive_catalogers` (48), `shipped_binaries_complete` (36) and `binary_tier_cataloger` (36). `public_corpus` holds 5.
  - Not all of them change. Cataloger documents (spec 1957) carry entries, which have no technique.
  - The per-file prediction separates them.
- **Tests that assert the old value:** `tests/binary_kind_technique.rs` (K3–K5) and `tests/merged_binary_evidence.rs` assert `manifest-analysis` only for records, cargo-auditable, ELF package notes and Go BuildInfo, not for file-level components (read). They are unaffected.

## R5. How "nothing else moved" is checked (decided)

A comparison script, in the manner of spec 1956's `measurements/check_diff.py`:
1. **Walk the base and the new version of every changed document.**
2. **Mask only the predicted fields of the predicted components:**
   - CycloneDX: `evidence.identity[0]` `confidence` and `methods[0]` `technique`/`confidence`, on components whose package URL has `file-sha256`;
   - SPDX 2.3 and 3: the D1 annotation's `technique` and `confidence` on those packages.
3. **Require everything else to be equal.**
4. **Check the predicted fields hold the new values.**
5. **Controls:** one mutated field elsewhere (for example a component's name) must be reported. A document whose file-level component still says the old technique must also be reported.

## R6. Docs (read)

- **Catalog row D1** (`docs/reference/sbom-format-mapping.md:388`) lists which evidence is `binary-analysis` and which `manifest-analysis`. It gains: a file-level component, named by its own hash (`?file-sha256=`), is `hash-comparison` at 1.0, as the file tier's.
- **`docs/architecture/generation.md`** already maps `HashMatch` to `hash-comparison`; no change.
- **`docs/ecosystems.md`'s evidence lines** describe package readers only; no change.
