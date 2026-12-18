# Implementation Plan: A component's identity names a real package, or the document says it could not name one (#2049, #2036, #2045, #2037, #2038)

**Branch**: `1978-truthful-identities` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1978-truthful-identities/spec.md`

## Summary

Five readers stop emitting identities that look resolved and are not.
- **Identities:** where the evidence names a package, the reader names it.
- **Unnamed declarations:** where it cannot, the declaration is listed in one shared document record (C341).
- **Templates:** a template manifest is set aside and listed (C342).

The changes:
- **pip (#2049, R1–R3):**
  - **Path lines:** named from the target's own `pyproject.toml`, so a scanned project merges with its main module (one component, with the owner's edge).
  - **Archive URLs:** named and versioned from the wheel or sdist filename, with a `download_url` qualifier.
  - **VCS lines:** a repository identity when unnamed; `pkg:pypi/<name>?vcs_url=…` when named. A ref is never a version.
  - **Unnameable lines:** go to C341.
- **Gradle (#2036, R4):** one resolver for the Groovy and Kotlin DSL readers. It reads literal definitions only: `def`, `ext`, `val`, `extra`, `buildscript ext`, `gradle.properties`, in nearest-first order. One-line `dependencies { … }` blocks are read.
- **Dart (#2045, R9a):** SDK purls carry the lock's version. Git purls carry the lock's version with the commit in `vcs_url`.
- **JavaScript (#2037, R6):** each of the five lockfile readers classifies an entry's source, and one helper names it.
  - **Git:** `vcs_url` carries the commit, and the version is the lock's.
  - **Local:** merged with the project it names.
  - **Tarballs:** a `download_url` qualifier.
  - **`patch:`:** the base package.
  - **Never a version:** a specifier, or yarn's `0.0.0-use.local`.
- **One registry gate (R5):** spec 1971's `from_crates_io` becomes `from_public_registry`, for cargo, npm, pypi and pub. Supplier, registry URLs, deps.dev and ClearlyDefined all ask it.
- **Templates (#2038, R7):** a first entry pass finds names with `{{…}}` or `<%…%>` and drops each template's manifest, its entries and its same-ecosystem lockfile. It lists them in C342.
- **Credentials (R10):** every URL in a new qualifier is stripped of credentials (spec 1640).

Measured before (R0, `measurements/before.md`):
- **Real trees:** OctoPrint 1 `pkg:pypi/unknown`; an Android repository 13 `$variable` versions; flutter_pokedex 1 SDK mismatch; tauri 3 and wasm-pack-template 1 placeholder names.
- **Lockfiles written by the four package managers themselves:** all four misname a git dependency, and two duplicate a `file:` one.
- **Predictions (R9):**
  - **Committed documents:** only the three `declared_url_credentials/ctl-golden` documents change (one pip direct reference).
  - **Corpus goldens and quality bands:** unchanged.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).

**Primary Dependencies**: existing only.
- **Used:** `regex` (Gradle definitions and references, already used by both build-file readers), `toml` (`pyproject.toml`), `serde_json`/`serde_yaml` (lockfiles), `tracing`.
- **Reused:** `waybill_common::types::purl::Purl` (qualifier encoding via `from_parts`), spec 1640's `identifiers::sanitize::sanitize_declared_url`, spec 1530's `git_submodule::identity`, spec 1690/1722's fact channel and `DocumentFact`.
- **Zero new Cargo dependencies.**

**Storage**: N/A. In-process per scan.

**Testing**:
- **Suite:** cargo-nextest (the gate), and a new integration suite `waybill-cli/tests/truthful_identities.rs`, one module per user story.
- **Fixtures:** synthetic, written by the tests (`waybill-fixture-*` names; Dart SDK names as the ecosystem reserves them).
- **Committed lockfiles:** the JavaScript cases are committed under `tests/fixtures/truthful_identities/`, each as the real tool writes it, with synthetic names substituted, so the shapes are the tools' and not guessed.
- **Unit tests:** for the filename parser, the Gradle resolver, the source classifier per lockfile, the registry gate and the marker test.
- **Credentials:** `tests/declared_url_credentials.rs` gains the new qualifier cases.

**Target Platform**: Linux, macOS, Windows (the gate's three lanes). No subprocess is added.

**Project Type**: CLI (`waybill sbom scan`).

**Performance Goals**:
- **Gradle:** reads one `gradle.properties` and one root build file per project, at most.
- **Templates:** one pass over entries.
- **Path lines:** read one `pyproject.toml` per path line.
- No measurable change expected. The quality corpus's `wall_ms` bands are the check.

**Constraints**:
- documents change only as predicted (FR-020, R9);
- a scan writes nothing into its tree (spec 1975's debug check is on in every test);
- never read the host's `~/.gradle`;
- corpus goldens only through `regen_goldens`;
- quality bands dispatched on the branch before the PR.

**Scale/Scope**:
- `pip/requirements_txt.rs`, plus a new `pip/direct_reference.rs` (filename parser, VCS and path naming);
- a new `gradle/variables.rs`, used by `gradle/static_parser.rs` and `kotlin_dsl/build_script.rs`;
- `dart.rs`;
- a new `npm/source.rs`, used by `package_lock.rs`, `yarn_lock.rs`, `pnpm_lock.rs`, `bun_lock.rs`;
- a new `scan_fs/registry.rs` (the gate), replacing four `from_crates_io` call sites;
- `name_validation.rs` (the marker test) and `entry_passes.rs` (`pass:template-manifests`);
- two `DocumentFact`s (C341, C342) with three-format rows and extractors;
- the mapping doc, CHANGELOG and CLAUDE.md.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status |
|---|---|
| I. Pure Rust | Pass. No new crate, no subprocess. Gradle variables are read statically; nothing is evaluated. |
| III. Fail closed | Pass. A declaration that cannot be named gives no component and is listed (C341). It is never given a fallback identity. |
| IV. Type-driven | Pass. Purls are built through `Purl::from_parts`, never by string concatenation of qualifiers. The source classification is an enum (`npm::source::Source`); C341's reasons are a closed vocabulary. |
| V. Specification compliance | Pass. `vcs_url`, `download_url` and `repository_url` are purl-spec qualifiers. C341 and C342 are `metadata.properties` / annotations in all three formats, validated (SC-005). |
| VIII. Completeness | Pass. A dropped template's entries were not real dependencies of anything built. Every unnameable declaration is listed, not silently dropped. |
| IX. Accuracy | The point of the feature. No component claims a registry it did not come from, and no version is a variable, specifier or ref. |
| X. Transparency | Pass. Unresolved Gradle versions and unnamed VCS lines carry `waybill:unresolved-reason`; C341 and C342 record what was set aside. |
| XII. External data | Pass. Fewer registry lookups (the gate). No new source. |

Post-design re-check (after Phase 1): unchanged. The design adds two document records and one shared gate, and touches no principle's boundary.

## Project Structure

### Documentation (this feature)

```text
specs/1978-truthful-identities/
├── spec.md
├── plan.md               # this file
├── research.md           # R0–R10
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── requirement-lines.md
│   ├── gradle-variables.md
│   ├── js-non-registry.md
│   ├── templates.md
│   ├── registry-gate.md
│   └── records.md        # C341, C342
├── measurements/
│   ├── before.md, js_lockfiles_probe.sh, real_trees.sh,
│   │   count_defects.py, show_ident.py
│   └── (after.md, check.py at implementation)
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/
├── registry.rs                         # new: from_public_registry (R5)
├── mod.rs                              # supplier/external refs ask the gate
└── package_db/
    ├── name_validation.rs              # template_marker, REJECTED_TEMPLATES (R7)
    ├── entry_passes.rs                 # pass:template-manifests, first (R7)
    ├── mod.rs                          # C341/C342 DocumentFacts inserted in read_all
    ├── pip/
    │   ├── requirements_txt.rs         # path/URL/VCS branches (R1–R3)
    │   └── direct_reference.rs         # new: filename parser, naming
    ├── gradle/
    │   ├── variables.rs                # new: resolver (R4)
    │   └── static_parser.rs            # references, one-line blocks
    ├── kotlin_dsl/build_script.rs      # references via gradle::variables
    ├── dart.rs                         # SDK and git purls (R9a)
    ├── cargo/source.rs                 # from_crates_io wraps the gate
    └── npm/
        ├── source.rs                   # new: Source enum + naming (R6)
        ├── package_lock.rs, yarn_lock.rs, pnpm_lock.rs, bun_lock.rs
waybill-cli/src/enrich/{depsdev_source.rs, clearly_defined_coord.rs}   # ask the gate
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs             # C341, C342
waybill-cli/tests/truthful_identities.rs                               # new suite
waybill-cli/tests/declared_url_credentials.rs                          # new cases
waybill-cli/tests/fixtures/truthful_identities/                        # JS lockfiles
docs/reference/sbom-format-mapping.md                                  # C341, C342
```

**Structure Decision**: Each reader's own file decides what its evidence says. Shared naming lives in one new module per concern: `direct_reference`, `variables`, `npm::source`, `registry`. The template check is one entry pass, which every reader's entries already go through.

## Complexity Tracking

No constitution violations.
