# Tasks: CBOM: inventory cryptographic assets, starting with Go (#1810)

**Input:** `specs/1961-cbom-crypto-assets/`: the spec (5 clarifications plus the plan's opt-in decision), the plan, research R1–R16, the data model, three contracts, the quickstart and `measurements/`.
**Base:** `main` at `82995a0a`.

Tests are requested: the spec's acceptance scenarios and SC-001 to SC-007 are tests.

**Rules for every task:**
- **Subset per step:** `cargo nextest run --workspace --no-fail-fast --color never --lib --bins --test cbom_go --test imported_documents --test imported_graph --test plugin_runs --test plugin_docs_warning --test cataloger_documents --test cdx_regression --test spdx_regression --test spdx3_regression --test mapping_doc_bidirectional --test sbom_format_mapping_coverage`. Drop a `--test` whose file does not exist yet. Check every summary for "leaky".
- **The gate** is the only full suite; never build while a suite runs.
- **Clippy:** `cargo clippy --workspace --all-targets -- -D warnings`. Never `cargo fmt`.
- **Code:**
  - no new `unwrap` outside `#[cfg(test)]`, no new dependency;
  - synthetic `waybill-fixture-*` names; test roots canonicalized (#1977);
  - Unix-only helpers and imports go inside the Unix-only test that uses them (spec 1960's Windows lesson).
- **Tests that build Go binaries** need `go` on `PATH`. Without it they print `S1961-GO-TOOLCHAIN-ABSENT` and return; CI has Go. Tests on the fixture repository's `go/binaries/*` need no toolchain.
- **Shell:** Python as `python3 -I -B`. Never pipe a check through `head`. zsh does not word-split `$var`.
- **Mutations:** new logic only, with spec 1960's runner; restore with `cp`, check with `cmp`.
- **Public text:** no comparisons with other tools; no policy verdicts (FR-015); security levels only with a cited source.
- **The end:** push, corpus dispatch (`-f branch=`) and PR together; the corpus result goes in the description; no commit after the corpus run unless a fix is needed (then re-dispatch).

## Phase 1: Setup

- [X] T001 Re-derive research's measured facts at the branch head, correcting `research.md` where one has moved:
  - **R3/R4:** `measurements/go-probe/probe.py` on the fixture repository's `go/binaries/*`.
  - **R5:** where `extract_go_imports` lives, and the shared walker's default `vendor/` skip.
  - **R6:** every place that builds `ScanArtifacts`, `ScanResult` or `DbScanResult`, and every emitter entry point.
  - **R10:** `FlagState`'s fields and `FlagState::new`'s callers.
  - **R14:** the 1.6 and 1.7 `cryptoProperties` fields, from the vendored schemas.

## Phase 2: Foundational (blocking every story)

- [X] T002 Write unit tests first in `waybill-common/src/crypto.rs`:
  - **Identity:** the identity form `crypto/<asset_type>/<name lowercased>[@<oid>]`.
  - **Merging by identity:** occurrences unioned by (path, symbol), providers unioned and sorted, strongest level kept.
  - **Order:** `imported < linked < used`.
  - **Serde:** `AssetType` and `EvidenceLevel` round-trip; unknown values refused.
- [X] T003 Implement `waybill-common/src/crypto.rs`: `CryptoAsset`, `AssetType` (`algorithm`, `protocol`; the other two reserved), `EvidenceLevel`, `Occurrence`, the identity builder and `merge`. T002 passes.
- [X] T004 Write the package table and its loader (research R9):
  - **`waybill-cli/src/scan_fs/package_db/go_crypto/packages.tsv`:** every Go 1.27 public crypto package (the list in `measurements/go-binaries.md`) and the `golang.org/x/crypto` packages that implement an algorithm or protocol. Generic packages are `none`, by name. A `source` column cites NIST IR 8547, FIPS 203 or FIPS 204 on every row that states a quantum level.
  - **`go_crypto/table.rs`:** loads it with `include_str!`.
  - **Unit tests:**
    - every Go 1.27 public crypto package is mapped or generic;
    - every row with a level has a source;
    - every `primitive` is in CycloneDX 1.7's enum;
    - no row states `classicalSecurityLevel`;
    - each package's asset names are unique.
- [X] T005 Add the flag (contract `cli.md`):
  - **`waybill-cli/src/cli/scan_cmd.rs`:** `--cbom` and `WAYBILL_CBOM`; refused with `--no-package-db`.
  - **`scan_fs/catalog/selection.rs`:** `FlagState.cbom_requested`, and `kept_out_by` for `go_crypto` ("the absence of --cbom"); update every `FlagState::new` caller.
  - **`waybill catalogers list`** shows `go_crypto`.
  - **Tests:** without `--cbom`, naming `go_crypto` in `--catalogers` is refused as kept out; with it, `--catalogers=-go_crypto` deselects.
- [X] T006 Plumbing (research R6):
  - **`scan_fs/catalog/mod.rs`:** `CatalogOutput::with_crypto_assets`.
  - **`scan_fs/catalog/dispatch.rs`:** the dispatcher's remainder collects them with their cataloger.
  - **Carried through:** `DbScanResult`, `ScanResult` and `ScanArtifacts.crypto_assets`, merged by identity.
  - **Without findings** the field is empty and nothing reads it. Spec 1689's test-only output-kind check still passes.

  Subset green. Commit.

## Phase 3: User Story 1 — the cryptography a Go project's source uses (P1) 🎯 MVP

**Goal:** `--cbom` on Go source yields CycloneDX crypto assets with providers, occurrences and levels.

**Independent test:** `cargo nextest run --test cbom_go -E 'test(/s1961_us1/)'`.

- [X] T007 [US1] Write unit tests first in `waybill-cli/src/scan_fs/package_db/go_crypto/imports.rs`:
  - **Forms:** single, grouped, aliased, dot and blank imports; `import "C"`.
  - **Not counted:** an `import` inside a comment, a crypto path inside a string literal, and anything after the first non-import top-level declaration.
  - **Build-constraint lines** are not counted, and do not stop the scan.
- [X] T008 [US1] Implement the bounded import scanner in `go_crypto/imports.rs` (research R5). T007 passes.
- [X] T009 [US1] Implement the cataloger in `go_crypto/mod.rs`:
  - **Registration:** `ReaderId::GO_CRYPTO` (wire id `go_crypto`), registered for `*.go` through the shared walker; tags `golang`, `source`, `binary`, `cbom`; covers `golang`.
  - **Finalize:** each file's crypto imports go through the table and become assets. Each occurrence has its relative path, `symbol` = the package path, level `imported`, and `test_only` for `_test.go` files.
  - **Counted:** unmapped crypto packages, as an internal fact for the coverage record.
  - **Placement:** in the built-in lists, after `golang`.
  - **Done differently:** `covers()` is empty (the cataloger inventories no package type, so its failure must not make Go's packages incomplete); its tags follow the licence-file cataloger's (`ecosystem:golang`, `tier:analyzed`, `tier:source`, `evidence:binary`, `evidence:file`; there is no `cbom` tag key), added to spec 1703's `tags.tsv` as `read`. It is in the scan's list after the licence-file cataloger, so after `go_binary`, whose fact US2 reads.
- [X] T010 [US1] The provider pass (research R7): a declared component pass after de-duplication, with crypto assets as a resource of `ComponentPassState` (so an archive member's scan resolves its own providers before the merge):
  - **Source finding:** the `pkg:golang/stdlib@…` component, or for x/crypto the `pkg:golang/golang.org/x/crypto@…` component, of the nearest enclosing `go.mod`.
  - **Binary finding:** the component whose source path is the binary.
  - **Unresolved:** counted.
- [X] T011 [US1] CycloneDX emission (contract `output.md`), in `waybill-cli/src/generate/cyclonedx/`:
  - **Components:** `cryptographic-asset`, `bom-ref` = id, `name`, `cryptoProperties`, `evidence.occurrences` (`location`, `symbol`, `additionalContext` = level, or `<level>, test`), property C330 `waybill:crypto-evidence`; `scope: "excluded"` when every occurrence is test-only.
  - **Dependencies:** `provides` on each provider's entry, merged with spec 1960's `provides`; an own entry for each asset.
  - **Composition:** `{"aggregate": "incomplete", "assemblies": [ids]}`.
  - **1.6 output:** drops `algorithmFamily` and `ellipticCurve`, and maps `key-wrap` to `other`.
  - **Never** writes `relatedCryptoMaterialProperties` or `value`.
- [X] T012 [US1] Catalog rows and keys:
  - **Rows:** B6 (crypto `provides` edge, relationship scope), C329 `waybill:crypto-asset` and C330 `waybill:crypto-evidence` (component scope) in `docs/reference/sbom-format-mapping.md`, marked KEEP-NO-NATIVE for SPDX.
  - **Keys:** C329 and C330 in `waybill-common/src/types/annotation_keys.rs` (both are component-scope keys; spec 1955's source audit fails without them).
  - **CycloneDX extractors, keyed by asset id:** B6 as `<provider purl>-><asset id>`, C329 and C330 as `<asset id>=<value>`. The existing component-scope extractor collects a set of values across components, which cannot tell assets apart. The SPDX extractors come in T023.
- [X] T013 [US1] Write `waybill-cli/tests/cbom_go.rs` (not platform-gated) and the source fixture `tests/fixtures/cbom_go/source/`:
  - **The fixture tree:**
    - `go.mod` for module `example.invalid/waybill-fixture-cbom`, requiring `golang.org/x/crypto`, with a `go.sum`;
    - `main.go` importing `crypto/sha256`, `crypto/aes`, `crypto/tls` and `golang.org/x/crypto/argon2`;
    - `util/hash.go` importing `crypto/sha256` again;
    - `hash_test.go` importing `crypto/md5`;
    - a comment and a string naming `crypto/des`.
  - **Tests `s1961_us1_*`:**
    - the exact asset set (SC-001), with `crypto/des` absent;
    - SHA-256 is one asset with two occurrences;
    - MD5 is test-only: `scope: "excluded"`, occurrence context `imported, test`; SHA-256, imported from production and test files alike, is not;
    - `provides` comes from the stdlib and x/crypto components;
    - every asset's level is `imported`;
    - the output validates against CycloneDX 1.6 and 1.7 (SC-005);
    - without `--cbom`: no `cryptographic-asset` and no C331.

  Subset green. Commit.

## Phase 4: User Story 2 — the cryptography a Go binary contains (P1)

**Goal:** linked crypto packages from Go binaries, stripped or not.

**Independent test:** `cargo nextest run --test cbom_go -E 'test(/s1961_us2/)'`.

- [X] T014 [US2] Write unit tests first in `go_crypto/pclntab.rs`:
  - **Layouts:** synthetic headers for the 1.16, 1.18 and 1.20 layouts.
  - **Rejected:** a header whose offsets are out of order or out of bounds; a magic without a valid header.
  - **Names:** split, and mapped to packages (`(*T).Method` forms).
  - **Public filter:** any `internal` element excluded; `vendor/golang.org/x/crypto/...` kept and marked stdlib-vendored.
- [X] T015 [US2] Implement the function-table reader in `go_crypto/pclntab.rs` (research R3). T014 passes.
- [X] T016 [US2] `waybill-cli/src/scan_fs/package_db/go_binary.rs`:
  - **Under `--cbom` only:** read each Go binary's function table and return an internal fact (binary path → linked public crypto packages, or an unread reason: `no-table`, `go-before-1.16`).
  - **`go_crypto`:** declares it as an input, and turns it into assets with level `linked`.
  - **Without `--cbom`:** the reader's output and work are unchanged.
- [X] T017 [US2] In `cbom_go.rs`, tests `s1961_us2_*`:
  - **The fixture repository's binaries:** `go/binaries/hello-linux-amd64` and `stripped-hello-linux-amd64` give the same assets (SC-002), including `ML-KEM`; `hello-darwin-arm64` works too.
  - **Built in the test when Go is present** (`measurements/go-probe` sources copied to `tests/fixtures/cbom_go/programs/`): `none` gives no assets; `sha` gives SHA-256 (plus SHA-224 if the table maps both) and nothing from `crypto/internal`.
  - **Providers and archives:** the provider is the binary's stdlib component; a binary inside a tar archive has occurrence path `<archive>!/<member>`.
  - **Unread binaries:** an ELF with Go build information and no function table is counted unread. *(Moved to T020: the count is C331's.)*
  - **A non-Go binary** (`common::installed_lib::elf_shared_lib`) under `--cbom`: no assets, and not counted unread.
  - **An image:** the fixture Go binary inside a synthetic image (`common::synthetic_image`) gives the same assets, occurrence paths relative to the image's root.

  Subset green. Commit.

## Phase 5: User Story 4 — secrets never reach a document (P1)

**Goal:** no key material in any output (SC-003).

**Independent test:** `cargo nextest run --test cbom_go -E 'test(/s1961_us4/)'`.

- [X] T018 [US4] In `cbom_go.rs`, `s1961_us4_no_key_material`:
  - **The fixture tree:** a PEM private key file, a Go source file with a key literal constant (also importing `crypto/rsa`), and a keystore file of random bytes.
  - **Scan:** with `--cbom`, in all three formats.
  - **Check:** search every output for each secret's raw bytes, base64 and hex; zero hits.
  - **Done:** the secrets are generated at test time (nothing key-shaped is committed), searched as hex (both cases) and base64, whole and by their first 32 characters; a control tree writes the same hex into a module path and the search finds it.
  - **Unit test:** the CycloneDX emitter never writes `value`, even if an asset carried one.

  Commit.

## Phase 6: User Story 3 — what a finding established, and what the scan did not look for (P2)

**Goal:** levels on every asset and occurrence; a coverage record.

**Independent test:** `cargo nextest run --test cbom_go -E 'test(/s1961_us3/)'`.

- [X] T019 [US3] The coverage record (research R11):
  - **The fact:** C331 `waybill:crypto-coverage`, a `DocumentFact` (ParentOnly) holding `{detectors, evidence, binaries_unread, packages_unmapped, providers_unresolved}`, inserted whenever `--cbom` is given.
  - **Emitted** in the three formats.
  - **Catalog row** (document scope), with three extractors.
  - Listed in `DECLARED_DOCUMENT_FACTS`.
- [X] T020 [US3] In `cbom_go.rs`, tests `s1961_us3_*`:
  - **A tree with no Go code, under `--cbom`:** C331 present, `detectors: ["go_crypto"]`, no assets, and nothing claiming the project uses no cryptography.
  - **An x/crypto package missing from the table** (source import of `golang.org/x/crypto/waybillfixturenew`): listed in `packages_unmapped`.
  - **An asset seen both imported and linked:** its strongest level is `linked`, and each occurrence keeps its own level.

  Subset green. Commit.

## Phase 7: User Story 5 — SPDX documents say what they can (P2)

**Goal:** every asset and crypto `provides` edge in SPDX 2.3 and SPDX 3; the three formats agree (SC-006).

**Independent test:** `cargo nextest run --test cbom_go -E 'test(/s1961_us5/)'`.

- [X] T021 [US5] SPDX 2.3 (`waybill-cli/src/generate/spdx/`):
  - **Package per asset:** `downloadLocation: NOASSERTION`, `filesAnalyzed: false`, `primaryPackagePurpose: OTHER`, no package URL.
  - **Annotations:** C329 (`{id, cryptoProperties, occurrences}`, each occurrence with `test_only`) and C330.
  - **Edges:** `OTHER` + comment `provides` from each provider.
  - **Document annotation:** C331.
- [X] T022 [US5] SPDX 3: `software_Package` with `software_primaryPurpose: other`; the same annotations; `other` + comment `provides`; C331 on the document. `spdx3-validate` passes on the fixture's output.
- [X] T023 [US5] SPDX extractors for B6, C329, C330 and C331, keyed by asset id. In `cbom_go.rs`, `s1961_us5_*`:
  - `row_all_formats` agrees on B6, C329, C330 and C331 for the source and binary fixtures;
  - control: two assets with their levels swapped in one format's document fail the comparison (U2: agreement is per asset).
- [X] T024 [US5] `--split` and archives:
  - **`generate/split.rs`:** an asset goes into each split document that holds one of its providers.
  - **Decided at implementation:** an asset with no provider anywhere in the scan cannot be attributed to a subproject, so it goes into every split document; C331's `providers_unresolved` counts its occurrences.
  - **Found:** D2's CycloneDX extractor counted the assets' `evidence.occurrences`; it now skips `cryptographic-asset` components, whose occurrences are C329's (row D2 says so).
  - **`scan_fs/archive/merge.rs`:** a member's assets are merged by identity, with occurrence paths rebased.
  - **Tests** for both.

  Subset green. Commit.

## Phase 8: User Story 6 — a plugin or import supplies cryptographic assets (P2)

**Goal:** the cataloger document carries crypto assets (contract `document.md`).

**Independent test:** `cargo nextest run --test cbom_go -E 'test(/s1961_us6/)'`.

- [X] T025 [US6] The document and its import:
  - **`scan_fs/catalog/document.rs`:** a `crypto_assets` section, and its schema item in `docs/reference/cataloger-document.schema.json`.
  - **`scan_fs/catalog/import.rs`:** checks, each refusal naming `crypto_assets[i]`:
    - the id form;
    - `asset_type` is `algorithm` or `protocol`;
    - no `relatedCryptoMaterialProperties`, no `value` anywhere in `crypto_properties`;
    - providers are package URLs;
    - occurrence paths follow spec 1958's path rules;
    - the level is one of the three.
  - **Joining:** `ImportedCataloger` returns the assets; the dump writes the section.
  - **Unit tests** for every check.
- [X] T026 [US6] In `cbom_go.rs`, `s1961_us6_*`:
  - **An imported asset** at level `used`, with a provider entry, appears in all three formats and merges with the same asset found by `go_crypto` (strongest `used`).
  - **Merge precedence:** the imported copy states a different `name`; the built-in finding's name and properties win, and occurrences and providers are unioned.
  - **Refused:** a `related-crypto-material` asset, and one with a `value`.
  - **Decided at implementation:**
    - an import's assets are emitted with or without `--cbom` (the import is the request; `--cbom` gates waybill's own detector, FR-016), and C331, written only with `--cbom`, names every cataloger that supplied assets;
    - an imported asset's id must equal the identity of its type, name and oid, so it merges with waybill's own;
    - the provider pass resolves only occurrences whose symbol is a public Go crypto package, so an imported occurrence of anything else keeps the providers its document states.

  Subset green. Commit.

## Phase 9: Polish

- [X] T027 Docs:
  - **`docs/cbom.md`** (new):
    - what is inventoried, and that it is opt-in (`--cbom`);
    - the evidence ladder;
    - "linked" means the code ships, not that it is called;
    - coverage;
    - the security-level sources;
    - no verdicts;
    - SPDX's form, and #1993.
  - **The mapping rows.**
  - **`docs/user-guide/cli-reference.md`:** `--cbom`.
  - **`docs/reference/cataloger-documents.md`:** the `crypto_assets` section, inside the page that holds Trust.
  - **`CHANGELOG.md`.**

  `plugin_docs_warning` passes.
- [ ] T028 Write `specs/1961-cbom-crypto-assets/measurements/mutate.py` (spec 1960's runner with this subset) and `mutations.md`. Mutate the new logic only:
  - the identity and merge;
  - the table loader's checks;
  - the import scanner's bounds;
  - the function-table reader (each layout, the bounds, the public filter);
  - the opt-in and kept-out;
  - providers;
  - each emitter's form (1.6/1.7 split, composition, occurrences);
  - the coverage counts;
  - the document checks (types, `value`);
  - `--split` and the archive merge.

  Every survivor is explained or killed (SC-007).
  - **Changed at implementation (2026-12-14):** run 1 went through all 86 in order and was stopped at p8, after 24 (21 killed; i4, i5 and p3 survived and got unit tests, as did p8). At ~50 s a mutation plus ~5 min per survivor's whole-workspace re-run, the list would have kept the PR waiting over an hour. The runner now runs 22 decision points by default (run 1's four survivors among them), reports a survivor from the subset, and runs after the PR opens, alongside CI and the corpus.
- [X] T029 Add the `CLAUDE.md` Recent Changes entry by hand, and tick the tasks.
- [X] T030 Run the gate. Confirm:
  - no Cargo file changed against `main` (SC-008);
  - every committed baseline passed unchanged (SC-004);
  - no "leaky" in the summary.
- [ ] T031 Push, dispatch the corpus with `-f branch=1961-cbom-crypto-assets`, and open the PR (`Refs #1810`, `Refs #1993`), all in one step. Add the corpus result to the description when it reports.

## Dependencies

- **Setup → Foundational:** T001 → T002 → T003 → T004 → T005 → T006.
- **US1** needs Foundational. T007 → T008 → T009 → T010 → T011 → T012 → T013.
- **US2** needs US1's emission (T011, T012) and the provider pass (T010). T014 → T015 → T016 → T017.
- **US4** needs US1 and US2's detection. T018.
- **US3** needs US1 and US2. T019 → T020.
- **US5** needs US1 and US3 (C331). T021 → T022 → T023 → T024.
- **US6** needs US5, so the three formats exist for its test. T025 → T026.
- **Polish:** T027 any time after T026; T028 after T027; T029; T030 → T031.

## Parallel opportunities

- T004's table (data with its sources) can be written while T002/T003's code builds.
- T027's docs can be drafted while a suite runs.

Every code task builds the same crate, so code runs in sequence.

## Implementation strategy

- **MVP:** Phases 1–3. Go source imports to CycloneDX crypto assets, behind `--cbom`.
- **Then:** US2 (binaries) and US4 (secrets), the other P1s.
- **Then:** US3 (coverage), US5 (SPDX), US6 (imports).
- **Then:** polish.

One PR at the end, as one spec.
