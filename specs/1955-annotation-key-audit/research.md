# Research: every `waybill:` annotation key is catalogued

Measured at `add98268` (main at `115bb177` plus this spec's documents).

## R1. What the committed documents carry

**Method:** read every committed fixture document (1,165 under `waybill-cli/tests/fixtures`, all three formats), the way the planned document check will:
- CycloneDX: property names, recursing into nested components; `metadata.properties` and top-level `properties` count as document scope;
- SPDX 2.3: the annotation envelope `{"schema":"waybill-annotation/v1","field":…}` on packages (component) and on the document;
- SPDX 3: `Annotation` statements.

**Result:**
- **201 distinct `waybill:` keys are emitted. 30 have no catalog row:**
  - **26 at component scope:** `arch-source`, `cabal-build-tool-executable`, `cargo-auditable-kind`, `cargo-auditable-source`, `erlang-app-dep-kind`, `ghc-stdlib`, `gradle-configurations`, `helm-lock-authoritative`, `image-name`, `image-ref-raw`, `image-ref-unresolved`, `ipk-file-list`, `layer-name`, `license-source`, `otp-stdlib`, `pypi-source-url`, `requires-python`, `resolve-classification-source`, `service-endpoints`, `source-file`, `source-tier`, `stackage-resolver`, `vcs-declared-ref`, `vcs-ref`, `version-constraint`, `yocto-layer-version-missing`;
  - **4 at document scope:** `trace-integrity-events-dropped`, `trace-integrity-kprobe-attach-failures`, `trace-integrity-ring-buffer-overflows`, `trace-integrity-uprobe-attach-failures`.
- **Envelope fields that are not `waybill:` keys** (`compositions`, `evidence.identity`, `evidence.occurrences`) are the SPDX carriers of native CycloneDX structures, and are out of scope.

*(Amended at analyze, U1: the fixture tree also holds documents waybill did not write: test inputs (47 JSON files sit under `*input*` paths), `sbom edit` inputs, a schema. Producers cannot be told apart by `metadata.tools`, which is `null` in the baselines. R6 therefore reads only waybill's outputs, the format goldens and the baselines by directory, with a named exclusion list. T001 re-measures this count over that corpus.)*

**Consequence:** of the 91 production literals with no row, 30 are proven emitted (to be re-measured over R6's corpus). The other 61 are classified by reading their writers at implementation step 1 (`measurements/keys.tsv`), as one of:
- internal (withheld from emission);
- emitted, but by no committed fixture (they still need a row);
- read-only (another reader's key, checked but not written here);
- not a key at all.

## R2. Where the list lives, and its shape

**Decision:** `waybill-common/src/types/annotation_keys.rs`, beside `vocab.rs`:
- `pub enum KeyKind { Component, Internal }`;
- `pub const COMPONENT_KEYS: &[(&str, KeyKind)]`, sorted by key, so lookups are a binary search;
- `pub fn key_kind(key: &str) -> Option<KeyKind>`.

Document- and relationship-scope keys are not on it: the component boundary never sees them, and spec 1723 audits the declared document keys.

**Rationale:** component deserialisation (`vocab::deserialize_annotations`) is in `waybill-common`, so the list must be there. One list serves the boundary, the emitters' internal filter and the audit.

**Alternative considered:** a list generated from the catalog at build time. Rejected: it would need a build script that reads the documentation; a test that compares the two is simpler and fails just as loudly.

## R3. The internal filter

**Decision:** `generate/root_selector.rs::is_internal_emission_key` becomes `key_kind(key) == Some(KeyKind::Internal)`.
- Its current arms name constants held in `waybill-cli`. Each constant keeps its value, and a unit test asserts that each one the old function named is `Internal` on the list, so the filter's set does not change.
- `is_field_owned_annotation_key` keys (emitted from a field rather than the bag) are catalogued component keys. They stay `Component`, and the function keeps its own short list: it is about where a key is emitted from, not whether it is known.

## R4. The refusal

**Decision:** `vocab::deserialize_annotations` (spec 1954) also refuses, for each key that starts with `waybill:`, any key that is not `Some(KeyKind::Component)`:
- an unknown key is refused as `unknown annotation key waybill:…`;
- an internal key is refused as `internal annotation key waybill:… cannot be deserialised` (clarification 2).

Keys outside `waybill:` pass. The source mechanism's value check stays.

**Error type:** a new `UnknownKey { key, internal: bool }` (thiserror), passed through `serde::de::Error::custom`.

## R5. The source scan

**Decision:** a unit test in `waybill-cli`, built like spec 1954's guard: the production part of each file under `src`, excluding `parity/extractors`.
- **The rule:** every `"waybill:[a-z0-9-]+"` literal is on the list (`Component` or `Internal`), or is a catalogued key of document or relationship scope.
- **Failure:** the test names the key and the file.
- **Not-a-key literals** (T001's `not-a-key` class) go on a short named allowlist in the test, each with a reason. The control shows the allowlist is exact (amended at analyze, U2).
- **Dead reads,** of a key nothing writes any more, are removed, since no document changes, or recorded with a reason (amended at analyze, U3).
- **Control:** a synthetic source shows that it finds an unknown literal and ignores comments and test modules.

The dynamic key `waybill:enrichment-patch[N]` (`sbom/mutator.rs`) does not match the literal pattern, because of the `[`; R7 covers it.

## R6. The document check

**Decision:** a unit test in `waybill-cli` that reads waybill's committed outputs as R1 does.
- **The corpus** is the format goldens and the baselines, selected by directory. Paths holding inputs (test inputs, `sbom edit` inputs, schemas) are on a named exclusion list in the test, each with a reason. The test reports how many documents it read and how many it skipped (amended at analyze, U1).
- **Relationship-scope keys** are accepted wherever the catalog's row says they are written (amended at analyze, U4). T001 records where the four relationship-scope rows' keys appear.

The check: Every `waybill:` key it carries must be catalogued, and where the place states a scope, at that scope:
- CycloneDX component properties and SPDX 2.3 package annotations: component;
- CycloneDX `metadata` and top-level properties, and SPDX 2.3 document annotations: document;
- SPDX 3: catalogued, at any scope. Telling a document subject from a package needs each statement's subject resolved, which spec 1723's extractor tests already cover by key.

It also fails when a document carries an `Internal` key: an internal key must never be emitted (US1 scenario 3).

**Control:** a synthetic document with one uncatalogued key and one internal key fails, naming both.

**Rationale:** the scan catches keys written in code; the document check catches keys built indirectly and confirms where they land (clarification 1).

## R7. `waybill:enrichment-patch[N]`

**Measured:** `sbom/mutator.rs` writes it into the CycloneDX document's top-level `properties` when `sbom enrich` applies patch N. It is document-level, not a component annotation.

**Decision:**
- It stays off the component list.
- It gets a catalog row with document scope, whose label names the pattern: `waybill:enrichment-patch[N]`.
- The document check treats a property named `waybill:enrichment-patch[<digits>]` as that row.

If the parity extractor registry cannot take a patterned row, the row is written with a note and the registry exempts it by id. Decided at implementation, recorded either way.

## R8. New catalog rows need extractors

**Measured** (memory `sbom-format-mapping-extractor-gate`): every catalog row needs a `ParityExtractor` entry (`parity/extractors/mod.rs`) and its three extractors (`cdx_anno!`, `spdx23_anno!`, `spdx3_anno!`, one line each). The ten `holistic_parity` tests then check each row across formats on the ecosystem goldens.

**Consequence:** each new row is five lines plus its catalog row. A new row whose key one format emits and another drops fails parity. That would be a real finding, fixed or recorded; it is not a reason to skip the row.

## R9. Order and iteration

- **Step 1, classify:** the 91, plus the 30 from R1 (`keys.tsv`).
- **Step 2, the list:** `annotation_keys.rs`, with its catalog test, and the internal filter reading it.
- **Step 3, the rows:** catalog rows and extractors for every emitted uncatalogued key.
- **Step 4, the audits:** the source scan and the document check.
- **Step 5, the refusal.**

Targeted test subset per step, full suite after steps 2, 3 and 5, gate before the PR, and the corpus on the branch head (`-f branch=`).

## Implementation-time amendments (T001)

**What "catalogued" means.** A row's keys are the backticked `waybill:[a-z0-9-]+` tokens in its label column; a trailing `*` makes the token a prefix (C23 `waybill:trace-integrity-*`). By that rule the catalog holds 254 keys: 169 component, 85 document, and none of relationship scope (B1 to B4 carry no `waybill:` key, so U4 is moot). The parser's `extract_cdx_property_names_from_catalog_row` yields only 137 `waybill:` names, because many CycloneDX cells name no property; it is not the key list.

**Why 60 keys went uncatalogued.** `mapping_doc_bidirectional`'s forward check is the existing guard, but it reads only the nine ecosystem fixtures' CycloneDX output.

**R1 re-measured over R6's corpus.** The fixture tree holds 1,165 SBOM-shaped documents on disk (400 CycloneDX, 383 SPDX 2.3, 382 SPDX 3). *Corrected at T014: 34 of them were gitignored `*.actual.json` outputs of failed regression tests; the committed corpus is 1,131 (388, 372, 371, by `git ls-files`), and the check skips that suffix.*, selected by shape (`bomFormat`, `spdxVersion`, `@graph`); that excludes lockfiles, manifests, schemas and closure JSON. `cataloger_inputs` is spec 1693's feature name, not input documents: the analyze-time `*input*` count was wrong. No SBOM-shaped document carries a key waybill does not write, so the exclusion list starts empty; the test keeps it and reports its counts. Of the 30 emitted keys with no exact-label row, 5 are catalogued (`waybill:source-tier` by C65's label `waybill:source-tier = "declared"`, the four trace counters by C23's prefix), leaving **25 component keys**.

**Classification** (`measurements/keys.tsv`, 92 rows: the 91 literals and the dynamic key):

| Class | Count | Disposition |
|---|---|---|
| component, emitted by a committed document | 25 | catalog row |
| component, written by a reader no fixture exercises | 35 | catalog row |
| internal, on `is_internal_emission_key` | 19 | on the list as `Internal` |
| internal, removed before emission by the pass that reads it (`depends-pending`, `nested-licenses`) | 2 | on the list as `Internal` |
| dead read (`requirement-range`, `source-manifest`: no production writer; the reconciler reads and strips the pre-milestone-199 singular) | 2 | the reads are removed; the reconciler's test helper writes the plural |
| outside the component map | 4 | a named list (below) |
| already catalogued | 5 | none |

**R7 revised.** `waybill:enrichment-patch[N]`, `waybill:vex-binding-status` and `waybill:vex-propagation-refusals` are written only by `sbom enrich`, into a CycloneDX document's top-level properties or a vulnerability's properties; `waybill:vex-subcomponent` only by the CycloneDX VEX output, on a vulnerability (catalog F1 describes it). None is a scan key in three formats, so a catalog row would claim SPDX locations that do not exist. They go on one named list, "outside the component map", in the source scan and the document check, each with where it is documented (F1, `docs/user-guide/cli-reference.md`). R7's catalog row is not written.

**A gap found.** `waybill:service-endpoints` and the service form of `waybill:description` are written on SPDX 2.3 packages for a supplement's `services[]` (CycloneDX carries both natively); the SPDX 3 writer (`v3_annotations.rs`) writes neither. Fixing it would change committed SPDX 3 documents (`pre_join_passes`), so it is recorded and filed as #1984, not fixed here.
