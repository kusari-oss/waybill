# Implementation Plan: component names (#2109, #2107, #1211, #1781, #1829)

**Branch**: `1993-component-names` | **Date**: 2026-12-23 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1993-component-names/spec.md`

## Summary

Five defects in four readers, one change each, plus two helm details:

- **US1 (helm, #2107, #2109):**
  - `Chart.yaml` dependencies are read one entry at a time; `version` is optional. A dependency without one is a versionless `pkg:helm/…` component; an entry that still cannot be read is a C341 record, and the rest of the chart is read (R2).
  - A templated image reference is no component. It is a C341 record with a new reason, `helm-image-templated`, which C105 counts as `declarations-unread: N helm` (R1).
  - A dependency's `source-files` names its `Chart.yaml` (or `Chart.lock`), and each kind of helm entry has a reason that describes it (R6).
- **US2 (gem, #1211):** a `Gemfile.lock` spec line splits at the first `-`, as Bundler does. Variants of one name and version are one component, carrying `waybill:gem-platforms` (R3).
- **US3 (pip, #1781):** pypi package URLs are PEP 503 (`normalize_pypi_name_for_purl`); pyproject coverage compares PEP 503 names; the unresolved reason names a lockfile when one is there (R4).
- **US4 (archives, #1829):** a member scan carries the outermost archive's name, and a reader that would name a module after the member's root directory uses it (R5).

## Technical Context

**Language/Version**: Rust, pinned by `rust-toolchain.toml`
**Primary Dependencies**: existing only (`serde_yaml`, `serde_json`, `regex`). Zero new crates.
**Storage**: N/A
**Testing**: `cargo nextest run --workspace`; a new integration suite `waybill-cli/tests/component_names.rs` over the probe trees (the archive trees built in the test from the same generator logic), plus unit tests in each reader
**Target Platform**: Linux, macOS and Windows (CI lanes)
**Project Type**: CLI (`waybill-cli`)
**Performance Goals**: none new. Every change is per entry or per line.
**Constraints**:
- documents change only as predicted, verified by a whole-document masked diff in every format;
- corpus goldens change only through `regen_goldens`.
**Scale/Scope**: about 12 source files; two C341 reasons, one property row, two rows marked not written; one integration suite

## Code confirmed at plan time (main `24eb73c`)

| Concern | Where | What it does today |
|---|---|---|
| Templated reference | `helm.rs` 846-860, 1055-1103 | `{{ … }}` → `__PLACEHOLDER_N__`; `pkg:generic/<slug>` with C289/C290; same-shape slugs merge |
| Chart parse | `helm.rs` 206-268, 570, 538-551; `dispatch.rs` 392-401 | `ChartDep.version: String` required; one bad dependency loses helm, docker and oci output |
| Dependency source and reason | `helm.rs` 1050, 1135-1140 | `source_path` `""`; one reason string on every helm entry |
| C341 → C105 | `identity_records.rs` 21-98; `graph_completeness/mod.rs` 615-635 | closed `UnnamedReason`; each has an `unread_reader` that C105 counts |
| Gem spec line | `gem.rs` 579-604, 758-813 | whole parenthesised text is the version; children as bare names |
| Same-name resolution | `scan_fs/mod.rs` 851-920 | lock-scoped and flat indexes keep the last entry per name |
| Dead entries | `orphan_reason.rs` 664-695 | an unreachable lockfile component with a reachable same-identity sibling |
| pypi package URL | `pip/mod.rs` 104 | lowercase, `_` → `-`, dots kept |
| pyproject coverage | `pip/mod.rs` 447-456, 699 | raw-name comparison |
| pip merge | `pip/mod.rs` 704-746; `deduplicator.rs` 298-299 | by exact package URL / its name rule |
| Resolver's pypi rule | `scan_fs/mod.rs` 2473-2510 | full PEP 503 already |
| Unresolved reason | `pip/mod.rs` 1351, 1480-1484 | set whenever there is no `==`, lockfile or not |
| Archive member scan | `archive/mod.rs` 213-255; `scan_fs/mod.rs` 329-341; `merge.rs` | numbered scratch dir scanned as its own root, `scan_target_name: None`; merge rewrites paths only |
| Directory-named modules | `gem.rs` 1866-1890; cocoapods 667-674; elixir 1072-1078; erlang 1402-1409; kotlin_dsl 435-442; gradle `static_parser.rs` 511; `npm/mod.rs` 754-880; `scala.rs` 1217-1221 | `file_name()` of the project directory |

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | no new dependencies | Pass |
| II/III. Trace mode | out of scope | N/A |
| IV. Type-driven, no production `.unwrap()` | the new C341 reasons are `UnnamedReason` variants; the optional version is `Option<String>` | Pass |
| V. Specification compliance | pypi names follow the current package-URL type definition (PEP 503). Native-field audit for the gem platforms (spec A3): the package-URL `platform` qualifier exists but names one platform per identity, and these components are unqualified per spec 1970 while standing for several platforms; neither CycloneDX nor SPDX has a package field for a platform list. So `waybill:gem-platforms` carries information the standards do not express, as V allows. The C341 reasons reuse an existing row | Pass, strengthened |
| VI. Three-crate architecture | all in `waybill-cli` | Pass |
| VII. Test isolation | the suite scans synthetic trees `--offline` with a fresh `HOME` | Pass |
| VIII. Completeness | a chart no longer loses everything over one entry; two templated references are two records, not one component | Pass, strengthened |
| IX. Accuracy | no invented names (`__PLACEHOLDER_`, `pkg:generic/2`), no false versions (`1.17.2-arm64-darwin`), no false reasons | Pass, strengthened |
| X. Transparency | an unread templated image lowers C104 with a counted reason | Pass, strengthened |
| XI/XII. Enrichment | unchanged | N/A |

Post-design re-check: unchanged, all pass. Two trade-offs are recorded: a gem's per-platform identity is a property, not a qualifier (A3, spec 1970); and C289/C290 are no longer written.

## Project Structure

### Documentation (this feature)

```text
specs/1993-component-names/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/wire.md
├── checklists/requirements.md
└── measurements/
    ├── probe.sh, mkarchives.py, trees/, specify-time.md
    ├── helm-accepts.md, bundler-split.md (+ bundler_split.rb, bundler-extra.lock)
    ├── baselines.md (+ quality-scan.sh)   # quality reach
    ├── predictions.md                      # T005, per test, golden and target
    └── after.md, corpus-local.md, quality-bench.md, mutations/
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── package_db/
│   ├── helm.rs                     # per-entry dependencies, templated refs as C341, sources, reasons (US1)
│   ├── identity_records.rs         # UnnamedReason::{HelmImageTemplated, HelmDependencyUnreadable} (US1)
│   ├── gem.rs                      # platform split, one entry per name+version, gem-platforms (US2)
│   ├── pip/mod.rs                  # PEP 503 name, coverage, reason (US3)
│   ├── (resolvers minting pypi URLs: resolve/…)  # same function, where they build package URLs (US3)
│   └── (cocoapods, elixir, erlang, kotlin_dsl, gradle, npm, scala)  # project_dir_name (US4)
├── archive/mod.rs, mod.rs (ScanRequest::for_member)   # the member's archive name (US4)
waybill-cli/src/generate/cyclonedx/compositions.rs     # helm in the reader-to-ecosystem map, if needed (US1)
waybill-cli/src/parity/extractors/                      # the gem-platforms row (US2)
waybill-cli/tests/component_names.rs                   # NEW: the probe trees as tests, all formats
docs/reference/sbom-format-mapping.md, docs/reference/purl-casing.md, docs/ecosystems.md, CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: every change sits in the reader that has the defect, plus one shared helper for directory-named modules, where the mutation can find it.

## Phases

- **Phase 0, research:** [research.md](research.md), R1–R7, with the two plan-time decisions.
- **Phase 1, design:**
  - [data-model.md](data-model.md);
  - [contracts/wire.md](contracts/wire.md);
  - [quickstart.md](quickstart.md).
- **Agent context:** `update-agent-context.sh` is not run, per the project's rule. The spec note goes in `docs/development/spec-notes.md` at close-out.

## Complexity Tracking

None. No principle is violated.
