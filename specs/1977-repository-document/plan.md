# Implementation Plan: A repository scan's document says what the repository is, under what licence, and who owns each file (#2053, #2050, #2023, #2015, #2016, #2051)

**Branch**: `1977-repository-document` | **Date**: 2026-12-18 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1977-repository-document/spec.md`

## Summary

Five changes, each keyed to evidence the scan already sees.
- **The subject (#2053, R1, R2):** a scan whose subject would be the placeholder, rooted at a clean git checkout's top, names the repository at its HEAD commit (`pkg:github/chipsalliance/caliptra-sw@8a529eb…`). A dirty tree keeps `0.0.0`, and C339 records the commit and how the tree differs. A new command pass decides this.
  - **Why the check avoids the index:** "clean" is read without loading it. Hardened `git status` still ran a filter program the repository's configuration named (measured). The check hashes tracked files with `hash-object --no-filters` against `ls-tree HEAD`, and asks `check-ignore --no-index` about everything else. It agreed with `git status` on 11 of 11 control cases and costs 0.1 to 0.5 s warm.
- **The licence (#2050, R3):** a single root licence file becomes the repository subject's declared licence. Spec 1713's shared classifier gains an exact-body step: the SHA-256 of a normalised body against six embedded hashes. Measured on 20 real root licence files, it identifies 15 and leaves the rest as `LicenseRef` with their text.
- **Submodule files (#2015, R4):** the submodule reader lists each checked-out submodule's pinned tree, and a command pass contains every unowned binary, archive and file-tier component that tree lists. On caliptra-sw: 38 binaries and 11 scripts.
- **Office documents (#2016, R5):** archive detection reads a zip's central directory and drops Office Open XML and OpenDocument files: no component, no C252. NuGet packages and EPUB books stay archives.
- **Git crates (#2023, R6):** a git crate's licence is read from the host's cargo checkout. The checkout must be at the pinned commit, which settles the same-named-fork question. The licence is marked with C340. On caliptra-sw, 10 of 19 crates.
- **`ci-tools/` (#2051, R7):** documentation only.

Corpus goldens are predicted unchanged (R9): the harness names its roots, and no corpus tree has Office files, git crates or checked-out submodules.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only. `zip` 0.6 (already direct; central directory), `toml` (checkout manifests), `serde`/`serde_json` (C339, C340), `sha2` + `data-encoding` (body hashes), `tracing`. Git is run as a subprocess through spec 1530's hardened runner, which gains stdin-from-file. **Zero new Cargo dependencies**; `sha1` stays transitive (R1).
**Storage**: N/A. In-process per scan, plus a scratch file per git call that takes stdin, under spec 1975's per-scan scratch directory.
**Testing**:
- **Suite:** cargo-nextest (the gate) and a new integration suite, `waybill-cli/tests/repository_document.rs`. It builds git repositories with `common::git_fixture` (fixed commit dates), a synthetic `CARGO_HOME`, and Office/NuGet/EPUB files written by the test with the `zip` crate.
- **Unit tests** for the body hashes, the clean check's verdicts, the ref resolver, the document rule and the containment rule.

**Target Platform**: Linux, macOS, Windows (the gate's three lanes). `git` is on every lane; the tests need it, as spec 1530's do.
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**:
- **The clean check:** 0.1–0.5 s warm on the measured trees (1.8 s cold on caliptra-sw's 110 MB), and only on scans whose subject would be the placeholder.
- **Submodule listing:** one `ls-tree` per checked-out submodule.
- **Office detection:** one central-directory read per zip-magic file.
- **Git crates:** one directory listing of the checkout cache, then file reads per git crate.

**Constraints**:
- documents change only as predicted (FR-013);
- a scan writes nothing into its tree (spec 1975's debug check runs in every test);
- no git command that loads the index (FR-006, R1);
- corpus goldens only through `regen_goldens`.

**Scale/Scope**:
- `generate/root_selector.rs` (new subject and heuristic) and its 12 callers;
- a new `scan_fs/repository/` module (checkout identity, clean check);
- `git_submodule/` (tracked lists, the runner's stdin);
- `licence_files/` (root placement, exact bodies);
- `archive/detect.rs` and a new `archive/documents.rs`;
- `cargo/` (a new `git_checkout.rs`);
- two command passes;
- three emitters' subject builders;
- two catalog rows with extractors.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status |
|---|---|
| I. Pure Rust | Pass. No new crate. `git` is a subprocess, as specs 1530 and 053 already run it. |
| III. Fail closed (scan mode → X) | Pass. A tree that is not shown clean keeps `0.0.0`. A licence that is not an exact body is a `LicenseRef` with its text. A checkout not at the pinned commit gives nothing. Each outcome is recorded (C339, C340). |
| IV. Type-driven | Pass. `ResolvedRootSubject::Repository`, `CheckoutState`, `Difference` and `NotVerified` are closed enums; package URLs stay `Purl`; licences stay `SpdxExpression`. No `unwrap` outside `#[cfg(test)]`. |
| V. Specification compliance | Pass. The subject's identity and licence go in native fields (CycloneDX `metadata.component`, SPDX 2.3 root package, SPDX 3 root element and `hasDeclaredLicense`). The download location uses SPDX 2.3 §7.7's VCS form. Containment is CycloneDX nesting and SPDX `CONTAINS`/`contains`. C339 and C340 go through the catalog with extractors. |
| VII. Test isolation | Pass. Git repositories are local, with fixed dates and an isolated `HOME`; the cargo home is synthetic; nothing is fetched. |
| VIII. Completeness | Pass. Nothing that was listed is dropped, except Office documents, which are not software (the clarified decision). |
| IX. Accuracy | This feature's point: a named, commit-anchored subject; a licence identified only when its text is exact; owners for 49 files. |
| X. Transparency | Pass. C339 states the check and its outcome; C340 marks facts from the host's cache; C263 names the licence file. |
| XI/XII. Enrichment | Pass. The checkout cache is external to the tree. Its licence carries provenance (C340), and it adds no components. |

No violations, so Complexity Tracking is empty. Re-checked after Phase 1: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1977-repository-document/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md, tasks.md
├── contracts/
│   ├── repository-subject.md
│   ├── clean-check.md
│   ├── licence-identification.md
│   ├── submodule-files.md
│   ├── office-documents.md
│   └── git-crate-licence.md
├── checklists/requirements.md
└── measurements/
    ├── caliptra.md, caliptra_profile.py
    ├── git_status_safety.sh/.txt, clean_check.py, clean_check_controls.sh/.txt, clean_check_cost.sh/.txt
    ├── licence_match.py/.txt, licence_bodies.py/.txt
    ├── office_probe.py/.txt
    └── predict.md, check.py, goldens.md, after.md   (at implement)
```

### Source Code (repository root)

```text
waybill-common/src/types/annotation_keys.rs        # C340 (component), the internal subject-licence key
waybill-cli/src/
├── generate/
│   ├── root_selector.rs                           # Repository subject, RepositoryCheckout heuristic, select_root(.., repository)
│   ├── cyclonedx/metadata.rs                      # subject builder; C339 rows
│   ├── spdx/{document.rs,annotations.rs}          # root package (licence, downloadLocation); C339
│   ├── spdx/{v3_document.rs,v3_annotations.rs}    # root element; C339
│   ├── graph_completeness/document.rs, openvex/mod.rs, split.rs   # pass the fact; split drops it
├── cli/command_passes.rs                          # pass:submodule-files, pass:repository-subject
├── scan_fs/
│   ├── repository/ (new)                          # checkout identity + index-free clean check
│   ├── archive/{detect.rs,documents.rs (new)}     # Office/ODF recognition
│   └── package_db/
│       ├── git_submodule/{gitlinks.rs,mod.rs}     # runner stdin; TRACKED_DOC
│       ├── licence_files/{mod.rs,text.rs,known.rs (new)}   # ROOT_FILES / ROOT_LICENCES_DOC; exact bodies
│       └── cargo.rs, cargo/git_checkout.rs (new)  # host checkout licence, C340
└── parity/extractors/                             # C339, C340
waybill-cli/tests/repository_document.rs (new), tests/common/git_fixture.rs (fixed dates)
docs/reference/sbom-format-mapping.md              # C339, C340; C69 value; downloadLocation note
docs/user-guide/cli-reference.md, CHANGELOG.md, CLAUDE.md
```

**Structure Decision**: the existing three-crate workspace.
- **Repository identity:** checkout identity and the clean check live in a new `scan_fs/repository/` module beside `archive/`. They read the scanned tree, and the command pass calls them. Its git runner is the submodule reader's, moved to be shared.
- **Licence identification:** extends spec 1713's classifier, so installed trees and the repository give one answer for one text.
- **Git crates:** the checkout lookup is a cargo submodule beside `cargo/source.rs`, because only the cargo reader knows a lock entry's source.

## Complexity Tracking

No constitution violations.
