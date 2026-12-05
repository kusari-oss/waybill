# Implementation Plan: Releases without golden churn or a development-bump PR

**Branch**: `1691-release-without-churn` | **Date**: 2026-12-04 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1691-release-without-churn/spec.md`

## Summary

Golden documents state a fixed placeholder version, set by a switch that only debug builds honour, so a version bump changes three files and no fixture. The build works out its own version: the tag's at a release or nightly tag, the next patch with `-dev` anywhere else, `Cargo.toml`'s with no git metadata. `Cargo.toml` holds the last released version between releases (it goes back from `0.20.1` to `0.20.0` here). The development-bump workflow, the version-only check and release-time golden regeneration are removed, and RELEASING.md is rewritten. A check keeps the changelog's unreleased section free of duplicate headings.

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1); Python 3 (`-I -B`) and bash for the release scripts; GitHub Actions YAML. No nightly; `waybill-ebpf` untouched apart from its lockfile's version line.
**Primary Dependencies**: existing only. `git` at build time, which `build.rs` already requires for the fixture cache. **Zero new Cargo dependencies** (FR-022).
**Storage**: N/A.
**Testing**: `cargo nextest` (two new integration test files, `release_gates.rs` updated), the format goldens (regenerated once), the corpus goldens (unchanged), mutation tests, hand checks of `--version` at a tag, off a tag and in an exported tree.
**Target Platform**: Linux, macOS, Windows.
**Project Type**: CLI plus its release tooling.
**Performance Goals**: a commit that does not change the reported version recompiles nothing (FR-015).
**Constraints**: a real scan at a release tag emits what it emits today (FR-021); the placeholder never reaches a release build (FR-008).
**Scale/Scope**: about 10 source sites, `build.rs`, 2 test helpers, 34 fixtures regenerated once, 4 scripts, 1 workflow removed, RELEASING.md and 4 other documents.

## Constitution Check

*GATE: checked before Phase 0 and again after Phase 1.*

| Principle | Status |
|---|---|
| I. Pure Rust, statically linked | Pass. No new dependency; `git` is a build-time tool already in use. |
| IV. Type-driven correctness | Pass. `build.rs` fails closed on an invalid override and on a stable tag that disagrees with `Cargo.toml`. |
| V. Specification compliance | Pass. No emitted field changes. |
| VII. Test isolation | Pass. The switch is set on child processes by a helper; no test mutates its own environment. |
| IX. Accuracy, X. Transparency | Pass, and the reason for the debug-only switch: a released binary cannot be made to misstate the tool that produced a document. `sbom edit` and the report stop ignoring the build-time version, so one build states one version. |
| Pre-PR verification | The full gate, default features. |

No violations; Complexity Tracking is empty.

**Post-design re-check:** unchanged. The one behaviour change an operator can observe is intended and stated (FR-021): a build that is not a release reports `…-dev`.

## Project Structure

### Documentation (this feature)

```text
specs/1691-release-without-churn/
├── plan.md, research.md, data-model.md, quickstart.md
├── contracts/version.md
├── checklists/requirements.md
├── measurements/          # version-sites.md, release-inputs.md, experiment.md, mutations.md, mutate.py
└── tasks.md               # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml, Cargo.lock, waybill-ebpf/Cargo.lock     # 0.20.1 → 0.20.0 (research R6)
waybill-cli/build.rs                                # VERSION from tag / dev rule / Cargo.toml
waybill-cli/build_version.rs                        # NEW: the pure part (arithmetic, tag choice), included by build.rs and a test
waybill-cli/src/version.rs                          # PLACEHOLDER, stated()
waybill-cli/src/config.rs, cli/scan_cmd.rs, generate/cyclonedx/metadata.rs, generate/split.rs,
  attestation/builder.rs, edit/spdx23.rs, edit/derivation.rs, report/mod.rs   # call stated()
waybill-cli/tests/common/normalize.rs               # apply_placeholder_version
waybill-cli/tests/{cdx,spdx,spdx3}_regression.rs, pkg_alias_binding_us1.rs     # use it
waybill-cli/tests/fixtures/golden/**, fixtures/pkg_alias_binding/image-baz.cdx.json   # regenerated once
waybill-cli/tests/version_placeholder.rs            # NEW: bump experiment, one version per build, real version
waybill-cli/tests/version_development.rs            # NEW: tag / dev / no-git, ordering
waybill-cli/tests/release_gates.rs                  # changelog check; scripts that changed
scripts/release-bump.sh                             # three files only
scripts/check-version-bump.py                       # removed
scripts/check-release-version.py                    # docstring only
.github/workflows/post-release.yml                  # removed
.github/workflows/ci.yml, .github/pull_request_template.md, CONTRIBUTING.md,
  RELEASING.md, docs/user-guide/configuration.md    # references updated
```

**Structure Decision**: the version logic stays in `build.rs` and `src/version.rs`, where it is today.

## Phases

**Phase A, measure (no code).** FR-001 to FR-003 records, including how every published artifact (archives and the container image) is built. A spike for FR-015a: whether a re-run build script with unchanged output recompiles the crate; it decides what the version rule watches (research R5). FR-004's experiment needs the placeholder, so it is done on a scratch commit: the minimal `stated()` plus the helper, goldens regenerated at two `WAYBILL_VERSION` values, compared, then the scratch is kept as the start of Phase B if it holds.

**Phase B, the placeholder.** `stated()` and its consumers; the helper and the four harnesses; regenerate the 34 fixtures once and verify the only differences are where the version, or a hash of it, appeared; `version_placeholder.rs`.

**Phase C, the development version.** `build.rs` rules and re-run triggers; `Cargo.toml` back to `0.20.0`; `version_development.rs`; the hand checks.

**Phase D, the release flow.** Scripts, the removed workflow, the gates test, the changelog check, RELEASING.md and the other documents.

**Phase E, verify.** Mutations, gate, corpus dispatch, PR. After merge: delete the `release/begin-*` branches; close #1841; note on #1136.

## Risks

| Risk | Mitigation |
|---|---|
| A golden harness is missed and still carries the real version | The bump experiment regenerates everything at two versions and requires 0 differences; a fixture sweep for the real version string |
| The one-time regeneration hides an unrelated golden change | Compare old and new fixtures after replacing version strings and masking identifiers that hash it; the corpus goldens (no version) must be byte-identical |
| `build.rs` cannot see the tag in CI's shallow checkout, so a release reports `-dev` | `release.yml` already runs `waybill --version` in a smoke step; make it assert the tag's version, so a release cannot publish with the wrong one |
| `git` output differs on Windows, or in a worktree | Use `git rev-parse --git-dir` and plain porcelain output; the test builds in a temp clone |
| Re-running the script on every commit recompiles the crate | Measured by a spike before the rule is built (FR-015a), with a stated fallback (watch tag refs only) |
| The container image is built without git metadata and reports the last release | T003 records how it is built; the workflow passes the version explicitly if needed and asserts the image's `--version` |
| A release build step dirties the tree, so the release reports `-dev` and its assertion fails | The first nightly after merge proves the path (SC-010) before any stable release depends on it |
| Moving `Cargo.toml` backwards breaks a check | R6: the release-version check and the eBPF lockfile test are run in that state before anything else |

## Complexity Tracking

None.
