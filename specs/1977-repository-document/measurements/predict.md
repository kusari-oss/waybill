# Predicted document changes (T002)

Written before any code. A committed document changes only through:
- a placeholder subject at a git checkout's top (US1, US2);
- a binary, archive or file-tier component inside a checked-out submodule (US3);
- an Office or OpenDocument file (US4);
- a git-sourced crate whose pinned commit is in the cargo checkout cache the scan reads (US5).

## Suites that build git repositories

All 23 files matching `grep -l 'git_fixture\|"init"' waybill-cli/tests/*.rs` were checked. For each committed CycloneDX baseline under the fixture directories they write, the base binary's subject (`metadata.component.purl`) was read, and whether the scan root is the repository's top was read from the test.

| Suite | Baseline | Root is the repository's top | Placeholder subject today | Predicted change |
|---|---|---|---|---|
| `read_only_scan` | `cargo-stale`, `cargo-fresh`, `plugin` (`o.*.json`) | yes (`gitify(tree)`, then scan `tree`) | yes | subject → `pkg:generic/tree@<commit>`, C339 clean (no remote). The commit is fixed only after `git()` gains fixed dates; without them the subject differs per run. |
| `read_only_scan` | the Go cases | yes | no (Go main modules) | none |
| `requirements_owner` | `b1-golden` | yes (`commit_all(fx, "tree")`, scan `tree`, output in a separate tempdir) | yes | subject → `pkg:generic/tree@<commit>`, C339 clean; fixed by T005's dates |
| `document_facts` | `anchors-with-supplement` | yes (the `app` repository; dates set in process) | yes | subject → `pkg:generic/app@<commit>`, C339 clean. Its checked-out submodule holds no file component (0 `file` components), so no containment. |
| `document_facts` | `archive-members`, `split/*` | no | — | none |
| `cataloger_inputs` | `with-submodule` and the rest | yes | no (a CMake project) | none (0 file components) |
| `cmake_project_components` | `ctl-golden` | no (tempdir, no git) | yes | none |
| `dedup_precedence_determinism` | `golden_inputs/dedup_collision` | — | — | run-to-run comparison only; fixed dates keep it byte-identical |
| `spdx3_conformance` | the two `git init` cases | yes | asserts validation only | none committed; `spdx3-validate` must still accept `software_downloadLocation` |
| the other suites in the list | — | — | no placeholder baseline, or not at a repository top | none |

**Licence:** none of these trees has a root `LICENSE*`/`LICENCE*`/`COPYING*` file (their builders write none), so no subject gains a licence.

## Elsewhere

- **Corpus goldens:** none (research R9).
  - the harness passes `--root-name`/`--root-version`, so subjects are overrides;
  - no Office files;
  - no git crates;
  - haskell-language-server's submodules are not checked out.
- **Office files:** no committed fixture (`git ls-files` for `.xlsx|.docx|.pptx|.odt|.ods|.odp`).
- **Git crates:** no committed lockfile but waybill's own has a git source; no test scans waybill's root.
- **The shared licence classifier (R3):** no committed fixture has a real licence text under `share/doc/`.

## Total

15 committed documents: 3 formats × 5 scans (`read_only_scan` × 3, `requirements_owner` b1, `document_facts` anchors). Each changes only in the subject's identity and download location and in C339 (C69 only where the scan had main modules that lost).

**Missed, found by `check.py` at T037:** the SPDX 2.3 root also loses its `supplier: Organization: waybill contributors`. The repository subject deliberately has none. Every SPDX 3 element ID derived from the root's changes with it, and so does the `@graph`'s order (`goldens.md`).
