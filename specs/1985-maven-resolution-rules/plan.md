# Implementation Plan: A Maven dependency graph follows Maven's resolution rules, and a Maven document does not depend on the scanning host

**Branch**: `1985-maven-resolution-rules` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1985-maven-resolution-rules/spec.md`

## Summary

Seven changes to the Maven reader and two to shared code (research R1–R8):

- **The walk (R1, R2):** a dependency's `test`, `provided`, `system` and optional dependencies are not followed. The project's managed version and scope apply to its transitive dependencies.
- **Edges (R3):** every Maven `depends` entry is a package URL, resolved by the existing exact match, as spec 1983 made Gradle's. This fixes #1235, #2028 and the walk's misdirected edge (A8).
- **The host's repository (R4):** read only with `--maven-host-repository`. A version or scope it decided is recorded (C345).
- **Online parents (R5):** an absent parent or imported BOM is resolved through deps.dev `:requirements` when not `--offline` or `--no-deps-dev`. It is a sync call on its own thread, memoized per scan, and recorded (C345, plus a CycloneDX `evidence.identity[]` version entry).
- **root-only (R7):** the Maven reader publishes the module directories `<modules>` reaches; project discovery keeps them, as it keeps Haskell's declared packages.
- **JARs (R8):** the Maven cataloger claims every JAR it identifies; a repository JAR is cited by its component.

## Technical Context

- **Language/Version:** Rust stable, workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
- **Primary Dependencies:** existing only: `reqwest` (`blocking` is already a workspace feature), `serde_json`, `tracing`, `packageurl` through `Purl`, and `wiremock` 0.6 for tests. **Zero new Cargo dependencies.**
- **Storage:** none; the parent lookup is memoized per scan, with no disk cache (R5).
- **Testing:** `cargo nextest`.
  - **New suite:** `tests/maven_resolution_rules.rs`, over `tests/fixtures/maven_resolution_rules/` (the probe trees, synthetic `waybill-fixture-*`), plus a wiremock deps.dev for US4.
  - **Unit tests:** `maven.rs` (the walk filter, managed values, depends purls, the requirements answer parser, `rootfs_jar_path`, root module directories), `catalog/builtin.rs` (claims order).
  - **Loop:**
    - Per step: `--bins` plus the suite, and clippy.
    - Per story: the full suite, which is also the baseline census.
    - Before the PR: `scripts/corpus-diff-local.sh`.
    - At the end: the gate, once.
- **Target Platform:** the scanner on Linux, macOS and Windows.
- **Project Type:** CLI (the `waybill-cli` crate).
- **Performance Goals:**
  - Offline: no measurable change.
  - Online: one deps.dev request per distinct absent parent (0.09–0.26 s measured), sequential.
- **Constraints:**
  - A scan reads nothing outside its root unless `--maven-host-repository` is given.
  - The only new network request is deps.dev `:requirements`, and it is off with `--offline`.
  - Documents change only as predicted, base binary against head, verified by a masked diff with controls.
  - Corpus goldens change only through `public-corpus.yml` `regen_goldens`.
- **Scale/Scope:**
  - One reader (`maven.rs`), the claims order, the project-discovery pass, the CLI.
  - One new property (C345) and one CycloneDX evidence entry.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | `reqwest::blocking` and `rustls` already in the tree | Pass |
| II/III. Trace mode | Not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | `ManagementSource` enum; purls through `Purl` | Pass (clippy `unwrap_used`) |
| V. Specification compliance | Native audit done (R6): CycloneDX `evidence.identity[]` carries a version's source; C345 bridges scope and SPDX, as C333 does | Pass |
| VI. Three-crate architecture | Changes stay in `waybill-cli` | Pass |
| VII. Test isolation | deps.dev response handling unit-tested; integration tests use wiremock through `WAYBILL_DEPS_DEV_URL`; offline and fresh `HOME` elsewhere | Pass |
| VIII. Completeness | Managed versions from absent parents (online); reactor modules under root-only | Pass, strengthened |
| IX. Accuracy | No test/provided/optional dependency of a dependency; edges to the declared version; one component per JAR | Pass, strengthened |
| X. Transparency | Host and deps.dev decisions recorded per component (C345 + evidence); failed lookups logged; absent parents keep C151 | Pass |
| XII. External data sources | Scan mode: deps.dev resolves what the scanned `pom.xml` declares (constraint 1); provenance annotated (2); unavailability degrades to today's output (3) | Pass |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1985-maven-resolution-rules/
├── spec.md, plan.md, research.md (R1–R10), data-model.md, quickstart.md
├── contracts/maven-resolution.md
├── measurements/maven2-probe.sh, realjar-probe.sh, parent-probe.sh, specify-time.md
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/maven.rs    # R1–R8: walk, management, depends, host roots, parent lookup, root modules, claims
waybill-cli/src/scan_fs/package_db/maven_requirements.rs   # NEW (R5): the deps.dev :requirements client and answer parser (beside maven_sidecar.rs)
waybill-cli/src/scan_fs/catalog/builtin.rs     # R8: order and pinned test
waybill-cli/src/cli/pre_join_passes.rs          # R7: PROJECT_DISCOVERY unions Maven's module dirs
waybill-cli/src/cli/scan_cmd.rs                 # R4, R5: --maven-host-repository; env bridges
waybill-cli/src/generate/cyclonedx/evidence.rs  # R6: evidence.identity version entry
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3}.rs   # R6: C345
waybill-cli/tests/maven_resolution_rules.rs     # NEW
waybill-cli/tests/fixtures/maven_resolution_rules/   # NEW
docs/reference/sbom-format-mapping.md (C345), docs/ecosystems.md (Maven), docs/reference/project-discovery.md (verified true), docs/user-guide/cli-reference.md (the flag), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision:** the deps.dev answer parser and client get their own module, which can be unit-tested against recorded answers. Everything else stays where the measured behaviour lives.

## Iteration and verification

- **Per user story:** red tests first, from the probe trees; then the change; then a full nextest run, which is also the census of byte-compared baselines. Each changed baseline is explained by a masked diff (`check.py`, as in specs 1982–1984).
- **Before the change for R8:** measure what the binary tier emits from inside JARs today (R8 risk).
- **Before the PR:**
  - the probes and real trees, base against head;
  - `scripts/corpus-diff-local.sh` (predicted: maven-guice changes, nothing else);
  - `quality-corpus.yml` and `bench.yml` on the branch. Predicted: no band moves, and the bench is unchanged unless the runner's `~/.m2` fed it.
- **The PR:** opens with the `regen_goldens` dispatch. Mutations run while it regenerates. Then the close-out, then the final read-only run. No commit after it.

Mutations, decision points only:
- the walk's scope set and its optional test;
- applying the managed version, and the managed scope;
- the main module's purl depends (back to `group:artifact`);
- the host-root opt-in, and the C345 record;
- the deps.dev lookup's enable test, its 404 path, and its precedence (tree before deps.dev);
- root module directories (one level only; none);
- the claim (none), and the repository JAR citation.

## Complexity Tracking

No constitution violations. A new network call in the scan phase follows two precedents (the Go proxy fetch, Hackage) rather than adding a third mechanism.
