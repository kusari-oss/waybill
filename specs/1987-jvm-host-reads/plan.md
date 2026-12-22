# Implementation Plan: A JVM project's document depends only on its tree, unless the operator opts in to a host repository; what the host contributes is recorded; and a dependency list the scan read reaches the document as edges

**Branch**: `1987-jvm-host-reads` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1987-jvm-host-reads/spec.md`

## Summary

One gate, one change to the Gradle ladder's composition, one index out of the Maven walk, and one rule for when a list counts as read (research R1–R9):

- **The gate (R1):** `--gradle-host-cache` is a Gradle option, reaching the ladder through the catalog context as the other five do (spec 1690); `discover_cache(requested)` checks it first. `WAYBILL_TEST_GRADLE_CACHE` only says where the cache is.
- **The ladder (R2):** the static tier always runs unless the subprocess tier succeeds. With the gate, the cache only augments it:
  - edges on cached directs;
  - new components for walked coordinates;
  - the project component kept.

  Without the gate, a Gradle document is today's empty-`HOME` document.
- **The record (R3):** C345's helper moves to `package_db`, gaining `source` `gradle-cache` and `decided` `dependencies`. Cache-added coordinates get `waybill:source-type` `transitive`, as Maven's walked coordinates have.
- **Maven edges (R4, R5):** `bfs_transitive_poms` also returns a walked index (edges and POM source per POM read). Declared entries take edges from it, whatever the JAR gate decided about emission (#2122). With the flag, in manifest scope, host-sourced walked coordinates are emitted with `host-repository` / `dependencies` records (#2121).
- **The read rule (R6):** a walked list counts as read only when every edge reaches an emitted component; it is decided once, after emission.
- **The inventory (R8):** `measurements/host-reads.md`, with one new default host read found (cargo's registry `authors`), to be filed with Mike's approval.

## Technical Context

- **Language/Version:** Rust stable, workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only (`serde_json`, `clap`, `tracing`, `Purl`). **Zero new Cargo dependencies.**
- **Storage:** none.
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/jvm_host_reads.rs`, over `tests/fixtures/jvm_host_reads/`: the probe trees as committed fixtures, synthetic `waybill-fixture-*`, each scanned with a fresh `HOME`.
  - **Extended suites:**
    - `tests/gradle_ladder.rs`, `gradle_projects_merge.rs` and `cdx_validity.rs`: the gate is added where they set `WAYBILL_TEST_GRADLE_CACHE`, and one test per file asserts that the override alone reads nothing;
    - `tests/maven_resolution_rules.rs`: host edges, artifact scope.
  - **Unit tests:**
    - `cache_reader.rs`: the gate, the record's `from`;
    - `ladder.rs`: the augmentation;
    - `maven.rs`: the walked index and the read rule;
    - `package_db/mod.rs`: the C345 helper's ranking.
- **Target Platform:** the scanner on Linux, macOS and Windows. The `from` paths use `/` on every platform.
- **Project Type:** CLI (the `waybill-cli` crate). No `waybill-common` key is added.
- **Performance Goals:** none measurable.
  - **Default scans:** do less (no cache discovery).
  - **The walked index:** one map entry per POM the walk already parses.
- **Constraints:**
  - Documents change only as predicted, base binary against head, checked by a masked whole-document diff with controls in all three formats.
  - Corpus goldens change only through `public-corpus.yml` `regen_goldens`, dispatched with `-f branch=1987-jvm-host-reads`.
- **Scale/Scope:**
  - **Readers:** two (`gradle/{ladder,cache_reader,mod}.rs`, `maven.rs`).
  - **Shared code:** one helper moved, one flag, three format-mapping rows.
  - **Tests:** 7 existing cache-tier uses gain the gate.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | not touched (the m663 cache probe stays as it is) | N/A |
| IV. Type-driven, no production `.unwrap()` | the POM source is an enum (`PomFrom::{Tree, Host}`); the gate is one constant beside Maven's | Pass |
| V. Specification compliance | C345 is an existing bridge and gains vocabulary only; edges stay native `dependencies[]` and `relationships`; schema validators run in the suite | Pass |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | every new test uses a fresh `HOME` and an explicit gate. The tests that set `WAYBILL_TEST_GRADLE_CACHE` set the gate too, and one asserts the override alone reads nothing | Pass, strengthened |
| VIII. Completeness | no component removed. Under the opt-in, the project component and the static tier's C341 records are kept where today they are lost. A POM read without its JAR now gives edges | Pass, strengthened |
| IX. Accuracy | a default Gradle document no longer depends on the host. A list with a dropped edge target no longer claims `complete` (R6) | Pass, strengthened |
| X. Transparency | every host contribution is named in C345 with a relative path | Pass, strengthened |
| XII. External data sources | nothing is fetched | Pass |

Post-design re-check: unchanged, all pass. R6 can move existing claims from `complete` to `unknown`; that is IX, and the census predicts it.

## Project Structure

### Documentation (this feature)

```text
specs/1987-jvm-host-reads/
├── spec.md, plan.md, research.md (R1–R9), data-model.md, quickstart.md
├── contracts/jvm-host-reads.md
├── measurements/gradle-cache-probe.sh, edges-probe.sh, specify-time.md, host-reads.md
│                (to add: synthetic-cache.sh, check.py, plan-time and implement-time records)
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/cli/scan_cmd.rs                      # R1: --gradle-host-cache, env bridge, help
waybill-cli/src/scan_fs/package_db/gradle/cache_reader.rs   # R1 gate; R2 augment(); R3 record, source_type
waybill-cli/src/scan_fs/package_db/gradle/ladder.rs  # R2: static always, cache augments
waybill-cli/src/scan_fs/package_db/gradle/mod.rs     # R2: project component for any static run; per-component tier
waybill-cli/src/scan_fs/package_db/mod.rs            # R3: add_management_records moved here, `dependencies` rank
waybill-cli/src/scan_fs/package_db/maven.rs          # R4 walked index; R5 host emission; R6 read rule
waybill-cli/tests/jvm_host_reads.rs                  # NEW
waybill-cli/tests/fixtures/jvm_host_reads/           # NEW
waybill-cli/tests/{gradle_ladder,gradle_projects_merge,cdx_validity,maven_resolution_rules}.rs
docs/reference/sbom-format-mapping.md, docs/ecosystems.md, CHANGELOG.md,
docs/development/spec-notes.md, CLAUDE.md (m235 section, one line)   # R9
```

**Structure Decision:**
- **The ladder:** the change stays inside it, so `gradle/mod.rs` keeps one entry point and the static tier stays the single source of direct declarations (R2).
- **The Maven walk:** returns more, and its emission rule is touched only for host POMs in manifest scope (R4, R5).

## Iteration and verification

- **Before any change:**
  - the probes and the synthetic real-tree caches on the base binary (`$S/m1987/waybill-main`);
  - CI's last quality metrics for the two Gradle targets against a local empty-`HOME` measurement (R7);
  - the census of committed documents that cite the cache tier or a Maven walk.
- **Per step:** red tests first, from the probe trees; then the change. A build-time subset (`--lib --bins --test jvm_host_reads`, plus the touched suite) and `cargo clippy --workspace --all-targets`.
- **Per user story:** one full `cargo nextest run --workspace --no-fail-fast`. This is also the census of byte-compared baselines; each changed baseline is explained by a masked whole-document diff, base against head, in all three formats.
- **Before the PR:**
  - the probes and the quickstart's checks, base against head;
  - `scripts/corpus-diff-local.sh 32aabe9`, comparing whole documents and the two logs' `FAILED` lists. Predicted: no Gradle target exists. maven-guice changes only if R4 or R6 reaches it, which the census decides;
  - **every** quality-corpus target with the local harness, base against head. Predicted: the two Gradle targets are unchanged, because the harness's `HOME` is empty and the gate is off. Maven and image targets change only as R6 predicts;
  - the bench fixtures base against head;
  - then `quality-corpus.yml` and `bench.yml` dispatched on the branch. Any band that moves is re-authored in this PR.
- **At the end:** the gate, once.
- **The PR:** opens with the `regen_goldens` dispatch (`-f branch=1987-jvm-host-reads`). Closes #2120, #2121 and #2122. Then mutations, the close-out, and the final read-only corpus run; no commit after it.

**Mutations** (decision points only, after the PR opens):
- the gate (always on; the test override opening it);
- the augmentation: replace instead of add; drop the project component; cached directs promoted to source tier;
- the `gradle-cache` record: an absolute `from`, or missing on a transitive;
- `source_type` `transitive` unset;
- #2122: edges taken only from emitted entries (today's rule);
- #2121: host coordinates emitted in artifact scope, or not in manifest scope; the `host-repository` / `dependencies` record missing;
- R6: the every-target-emitted check dropped;
- the C345 rank order.

## Complexity Tracking

No constitution violations. The ladder's change replaces "first tier wins" with "static, then the cache adds" for one tier pair. The subprocess tier keeps first-wins, since it runs the project's own build (out of scope).
