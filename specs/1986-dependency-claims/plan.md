# Implementation Plan: A document claims only the dependency information the scan read, and says where what it holds came from

**Branch**: `1986-dependency-claims` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1986-dependency-claims/spec.md`

## Summary

One internal mark, set by eleven readers, decides two existing outputs. Then three records (research R1–R7):

- **The mark (R1, R2):** `waybill:dependencies-unread` is an internal component annotation. Its value is `"list"` (this component's own dependency list was not read) or `"declarations"` (this project declared dependencies the scan did not emit).
  - **Set by readers:** Maven, pip, NuGet, Bazel, Gradle, dart, conan, haskell, swift, cargo and gem.
  - **Merging:** a merged component stays marked only if every source of it was. deps.dev's graph clears the mark.
- **The claim (R3):** a marked component leaves every `complete` dependencies record and joins the shared `unknown` one; SPDX 3 gives it the "cannot determine" dependency. A marked subject drops the root's `complete` claim. The other components of its ecosystem keep their claims.
- **The reason (R4):** `transitive-edges-unresolvable` also names a `"list"`-marked component's ecosystem. A new sidecar field, which is not printed, keeps that cause from degrading the whole ecosystem.
- **Lockless manifests (R5):** three new C341 reasons, counted by `declarations-unread`.
  - **cargo and gem:** their parsers keep each declaration as written.
  - **swift:** gets a minimal `.package(` scanner.
- **#2116 (R6):** `EffectivePom` records missing imported BOMs, and C151 names them.
- **#2117 (R7):** artifact hashes carry their root, and a sidecar and JAR come from one root. C345 becomes an array of `{source, from, decided}` records, with `hashes` as a new `decided` value.

## Technical Context

- **Language/Version:** Rust stable, workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only (`serde_json`, `toml`, `tracing`, `Purl`). **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/dependency_claims.rs`, over `tests/fixtures/dependency_claims/`: the probe trees, renamed per case, synthetic `waybill-fixture-*`.
  - **Extended suites:**
    - `tests/maven_resolution_rules.rs`: the BOM C151 offline, plus 404 and failure through wiremock; the host hash; C345 as an array.
  - **Unit tests:**
    - `compositions.rs`: the projection rules and the root;
    - `graph_completeness/mod.rs`: the classifier's `unread_only`;
    - `deduplicator.rs`: the merge rule;
    - `identity_records.rs`: the three reasons;
    - the reader-local marks;
    - `maven.rs`: `missing_boms`, `ArtifactHashes`, `management_record`.
- **Target Platform:** the scanner on Linux, macOS and Windows.
- **Project Type:** CLI (the `waybill-cli` crate, plus one key in `waybill-common`).
- **Performance Goals:** no measurable change. The mark is one map insert per marked entry, and coverage stays O(N).
- **Constraints:**
  - No component or edge is added or removed, except the sidecar-and-JAR fix (R7).
  - Documents change only as predicted, base binary against head, checked by a masked whole-document diff with controls in all three formats.
  - Corpus goldens change only through `public-corpus.yml` `regen_goldens`, dispatched with `-f branch=1986-dependency-claims`.
- **Scale/Scope:**
  - **Readers:** eleven get marks; three get C341 records.
  - **Shared code:** coverage/compositions, the completeness classifier, the deduplicator, and the deps.dev graph pass.
  - **Maven:** the BOM, hashes and C345 changes.
  - **Format rows:** five rows change (C105, C341, C345, C151, plus the reachability docs).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | the mark's values are a small enum with `as_str`, and `UnnamedReason` stays a closed enum; the annotation key is registered in `annotation_keys` | Pass |
| V. Specification compliance | the claim stays in CycloneDX's native `compositions[]` and SPDX 3's native `completeness`. C105, C341 and C345 are existing bridges and change vocabulary or shape only; C345 has not shipped. The schema validators run in the suite | Pass |
| VI. Three-crate architecture | one key constant in `waybill-common`, everything else in `waybill-cli` | Pass |
| VII. Test isolation | deps.dev outcomes through wiremock (`WAYBILL_DEPS_DEV_URL`); host repository tests use a fresh `HOME`; offline elsewhere | Pass |
| VIII. Completeness | no component removed; cargo, gem and swift declarations become visible as C341 records | Pass, strengthened |
| IX. Accuracy | false `complete` claims removed: 30 in maven-guice and 1 in go-opentelemetry, plus every probe case; host hashes no longer mixed across roots | Pass, strengthened |
| X. Transparency | the unread lists and declarations, the absent BOM and the host hashes' source are all stated in the document | Pass, strengthened |
| XII. External data sources | deps.dev's graph, when it answers, still makes a Maven claim true; nothing new is fetched | Pass |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1986-dependency-claims/
├── spec.md, plan.md, research.md (R1–R10), data-model.md, quickstart.md
├── contracts/dependency-claims.md
├── measurements/claims-probe.sh, lockfile-probe.sh, corpus-reach.sh, specify-time.md, clarify-time.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-common/src/types/annotation_keys.rs          # R1: waybill:dependencies-unread (Internal)
waybill-cli/src/scan_fs/package_db/mod.rs            # R1: the mark's enum + helpers beside PackageDbEntry
waybill-cli/src/resolve/deduplicator.rs              # R1: merge rule
waybill-cli/src/enrich/deps_dev_graph.rs             # R1: clear on answered seeds and graph nodes
waybill-cli/src/scan_fs/package_db/maven.rs          # R2, R6, R7: marks, walk "read" signal, missing_boms, ArtifactHashes, C345 array
waybill-cli/src/scan_fs/package_db/pip/{mod.rs,requirements_txt.rs,pipfile.rs}   # R2
waybill-cli/src/scan_fs/package_db/nuget/{mod.rs,deps_json.rs,pe_clr.rs}         # R2
waybill-cli/src/scan_fs/package_db/bazel.rs          # R2
waybill-cli/src/scan_fs/package_db/gradle/{lockfile.rs,cache_reader.rs}         # R2
waybill-cli/src/scan_fs/package_db/{dart.rs,conan.rs,haskell.rs}                 # R2
waybill-cli/src/scan_fs/package_db/swift/{mod.rs,lockfile.rs,manifest.rs}        # R2, R5
waybill-cli/src/scan_fs/package_db/{cargo.rs,gem.rs} # R2, R5
waybill-cli/src/scan_fs/package_db/identity_records.rs                          # R5: three reasons
waybill-cli/src/generate/cyclonedx/compositions.rs   # R3, R4: unread refs, root, degraded_ecosystems
waybill-cli/src/generate/graph_completeness/{mod.rs,reason_codes.rs}            # R4
waybill-cli/src/generate/cyclonedx/evidence.rs       # R7: version element of the C345 array
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs                          # R7: C345 tests
waybill-cli/tests/dependency_claims.rs               # NEW
waybill-cli/tests/fixtures/dependency_claims/        # NEW
waybill-cli/tests/maven_resolution_rules.rs          # R6, R7
docs/reference/sbom-format-mapping.md, docs/reference/reading-a-mikebom-sbom.md, docs/ecosystems.md,
CHANGELOG.md, docs/development/spec-notes.md         # R9
```

**Structure Decision:**
- **The mark:** it lives in the component's annotation bag, so it travels through every merge and pass with no new struct field (R1).
- **The decision:** stays where milestone 866 put it, so CycloneDX and SPDX 3 cannot disagree.

## Iteration and verification

- **Per step:** red tests first, from the probe trees; then the change. A build-time subset (`--lib --bins --test dependency_claims`, plus the touched suite) and `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`. This is also the census of byte-compared baselines; each changed baseline is explained by a masked whole-document diff, base against head, in all three formats.
- **Before the PR:**
  - the probes and the quickstart's checks, base against head;
  - `scripts/corpus-diff-local.sh 21bf784`, comparing whole documents and the two logs' `FAILED` lists. Predicted: maven-guice and go-opentelemetry, nothing else, and no stale invariant declaration;
  - the local quality-corpus harness and the bench fixtures, base against head; then `quality-corpus.yml` and `bench.yml` dispatched on the branch. Predicted: maven-guice's sbomqs falls inside its band, and output-byte deltas stay under the bench threshold. Any band that moves is re-authored in this PR.
- **At the end:** the gate, once.
- **The PR:** opens with the `regen_goldens` dispatch (`-f branch=1986-dependency-claims`). Closes #2115, #2116 and #2117. Then mutations, the close-out, and the final read-only corpus run; no commit after it.

**Mutations** (decision points only, after the PR opens):
- the mark, per reader: one mutation each for maven (declared dependency; host POM), pip (requirements file without `# via`; `Pipfile.lock`), nuget (unlisted `PackageReference`), bazel, gradle lockfile, dart, conan, haskell, swift lock;
- the compiled-file test (pip), and the lock-listed test (NuGet);
- the merge rule (AND → OR), and the deps.dev clear;
- the projection (unread refs left in `complete`), the root rule, and `unread_only` (dropped, so the whole ecosystem degrades);
- the three C341 producers (cargo, gem, swift);
- `missing_boms` recording, and the BOM C151 text;
- the host-hash record, the same-root sidecar rule, and the C345 array's sort.

## Complexity Tracking

No constitution violations. The mark reuses the internal-key mechanism (spec 1955) rather than adding a struct field to 388 literals.
