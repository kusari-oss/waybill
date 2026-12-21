# Implementation Plan: A declared version requirement is never a package URL's version, and a declaration waybill cannot read is recorded and counted

**Branch**: `1984-ranges-and-unread` | **Date**: 2026-12-21 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1984-ranges-and-unread/spec.md`

## Summary

One exact-version rule, three conan fixes, and one counting rule (research R1–R7):

- **Exact or not (R1):** `version_requirement::exact(grammar, raw)` returns the version when the declared requirement names one (A1), and `None` for a range, a dynamic version, a composer branch or a placeholder. One test table per grammar: composer, cocoapods, hex, maven (pom, Gradle, sbt), nuget, pub, helm.
- **Eleven readers (R2):** each design-tier path that now writes the declared string into the package URL calls `exact`. When it returns `None`:
  - the package URL has no version, and `waybill:requirement-ranges` holds the requirement as written;
  - the component is design tier, with the reader's C151.

  Maven and NuGet, whose ranges are source tier with no C151 today, take their existing unresolved paths, with a new C151 string each (R3).
- **Placeholders (R4):** cocoapods, pub and hex stop writing `unspecified` as a version, and stop writing `""`/`unspecified` as a requirement.
- **conan (R5):**
  - `[test_requires]` and `test_requires = [...]` are read, with test scope;
  - a `conanfile.py` list is read to its real closing `]`, one quoted element per requirement.
- **Counting (R6):** pip's three C341 reasons count under `pip` (`compositions[]`: `pypi`), so every C341 record counts.

## Technical Context

**Language/Version**: Rust stable, workspace pin (`rust-toolchain.toml`). No `+toolchain` on the gate.
**Primary Dependencies**: existing only (`regex`, `serde_json`, `tracing`, `packageurl` through `Purl`). **Zero new Cargo dependencies.**
**Storage**: N/A.
**Testing**: `cargo nextest`.
- **New suite** `tests/declared_ranges.rs` over `tests/fixtures/declared_ranges/` (one tree per reader from the probes, with range, dynamic, exact, placeholder and lockfile cases), plus conan and pip trees.
- **Unit tests:** `version_requirement.rs` (the grammar tables), `conan.rs` and `identity_records.rs`.
- **Loop:**
  - per step: `--bins` plus the suite, and clippy;
  - per story: the full suite, which is also the baseline census (spec 1983's lesson);
  - before the PR: `scripts/corpus-diff-local.sh`;
  - at the end: the gate, once.

**Target Platform**: the scanner on Linux, macOS and Windows.
**Project Type**: CLI (the `waybill-cli` crate).
**Performance Goals**: no measurable change (one string test per declaration).
**Constraints**:
- a scan writes nothing into its tree and reads nothing new outside it;
- documents change only as predicted, base binary against head, verified by a masked diff with controls;
- corpus goldens only through `public-corpus.yml` `regen_goldens`.

**Scale/Scope**: eleven readers' design-tier paths, conan, the unread count. No new field or property; C151 gains two display-only strings; `declarations-unread` names `pip`.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.* Constitution 4.2.0.

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency | Pass |
| II/III. Trace mode | Not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | `exact` returns `Option<String>`; purls through `Purl` | Pass (clippy `unwrap_used`) |
| V. Specification compliance | purl-spec: a version is a version; ranges go to `waybill:requirement-ranges`, the existing carrier; C151 stays iff design tier | Pass, strengthened |
| VI. Three-crate architecture | Changes stay in `waybill-cli` | Pass |
| VII. Test isolation | Offline, fresh `HOME`, synthetic `waybill-fixture-*` trees | Pass |
| VIII. Completeness | conan's skipped declarations are read; every unread declaration lowers completeness | Pass, strengthened |
| IX. Accuracy | No range, dynamic or placeholder value is a version (22 components in the probe, 75 in dart-lang/http) | Pass, strengthened |
| X. Transparency | Each versionless component keeps its requirement and says why (C151); C104 no longer contradicts C341 | Pass |
| XI/XII. Enrichment | A versionless component is enriched as npm's and pip's already are | N/A |

Post-design re-check: unchanged, all pass.

## Project Structure

### Documentation (this feature)

```text
specs/1984-ranges-and-unread/
├── spec.md, plan.md, research.md (R1–R7), data-model.md, quickstart.md
├── contracts/ranges-and-unread.md
├── measurements/before.md (M1–M5), ranges-probe.sh, noversion-probe.sh
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/
├── version_requirement.rs   # NEW (R1): exact(grammar, raw)
├── composer.rs, cocoapods.rs, dart.rs, elixir.rs, erlang.rs, scala.rs, helm.rs   # R2, R4
├── gradle/static_parser.rs, kotlin_dsl/build_script.rs   # R2
├── maven.rs, nuget/mod.rs   # R2, R3
├── conan.rs                 # R5
└── identity_records.rs      # R6
waybill-cli/src/generate/cyclonedx/compositions.rs   # R6: pip → pypi
waybill-cli/tests/declared_ranges.rs                 # NEW
waybill-cli/tests/fixtures/declared_ranges/          # NEW
docs/ecosystems.md (each reader), docs/reference/sbom-format-mapping.md (C151 strings, declarations-unread), CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: the rule lives once (R1); each reader decides only which grammar it speaks and keeps its own C151 words. conan and the count change where they are.

## Iteration and verification

- **Per user story:** red tests first, from the probes' trees; then the change; then a full nextest run, which is also the census of byte-compared baselines. Each changed baseline is explained by a masked diff (`check.py`, as in specs 1982 and 1983).
- **Before the PR:**
  - the probes and the real trees (dart-lang/http, cpp-mongo's composer range, the lockfile controls), base against head;
  - `scripts/corpus-diff-local.sh` (predicted: no golden differs);
  - `quality-corpus.yml` and `bench.yml` dispatched on the branch. Predicted: `cpp-mongo` changes one package URL and the bench is unchanged; any band or bench row that moves is re-authored with its measurement, bench rows replaced row by row.
- **The PR:** opens with the `public-corpus.yml` `regen_goldens` dispatch. Mutations run while it regenerates. Then the close-out, then the final read-only corpus run. No commit after it.

Mutations, decision points only:
- each grammar's exact forms (with the operator removed), and the shared not-exact test (`+` inside a version against `1.+`; `r09` stays exact);
- each reader's call (versionless when `None`);
- Maven's and NuGet's tier and C151;
- the placeholder rule;
- conan's `[test_requires]`, the `test_requires` attribute and the list reader;
- the count's reader mapping for pip, and `pip` → `pypi`.

## Complexity Tracking

No constitution violations.
