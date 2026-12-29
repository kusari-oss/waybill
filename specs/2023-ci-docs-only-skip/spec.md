# Feature Specification: a pull request of docs and specs only skips the macOS, Windows and keyless lanes

**Feature Branch**: `ci-docs-only-skip`
**Created**: 2026-12-29
**Status**: Draft
**Input**: The maintainer approved (2026-12-28) skipping the test lanes on docs-only PRs, one of the levers on the PR loop's critical path, which on #2226 was the macOS test parts.

## The problem, measured

- On #2226, a docs-only PR, the macOS test parts took 15 to 28 minutes and Linux's 6 to 8. The PR was ready to land 32 minutes after its push, and its last check was a macOS part.
- 20 of the 370 PRs merged on main since 2026-10-30 changed only docs and spec records (`measurements/docs-only-prs.sh`, `docs-only-prs.txt`). Each ran every lane.

## Clarifications

### Decided by the maintainer

- **D1, docs-only PRs skip the slow lanes** (2026-12-28).

### Decided by default (agent), for review in the PR

- **D2, Linux keeps its lint and tests.** Tests read the docs and specs (the mapping-doc, release-gate, plugin-docs and CISA coverage-matrix tests among them), so a docs-only change can fail a test. The lanes skipped are the ones whose platform such a change cannot affect: `lint-macos`, `lint-and-test-macos`, `lint-and-test-windows` and `lint-and-test-keyless-sbom`.
- **D3, docs means:** a Markdown file outside `waybill-cli/`, `waybill-ebpf/`, `xtask/`, `examples/` and `tests/`, whose Markdown can be scanned as a fixture; or any file under `docs/` or `specs/`. Any other path, and an empty list, counts as code, so every lane runs.
- **D4, only pull requests skip.** Push and dispatch runs run every lane, and `main-red` still watches main.
- **D5, `ci-ok` is unchanged.** It already counts a skipped job as a pass, and it still fails when `changes` fails, so a failed classification cannot pass as a skip.

## Requirements

- **FR-001**: `scripts/changed-code.sh` MUST read changed paths, one per line, and print `code=false` only when every path is docs (D3), else `code=true`. It MUST log the path count and how many are code.
- **FR-002**: ci.yml's `changes` job MUST run it on pull requests only (D4) and export `code`.
- **FR-003**: The four lanes of D2 MUST need `changes` and be skipped on `code == 'false'`. No other job may read `code`.

## Success criteria

- **SC-001**: `waybill-cli/tests/changed_code.rs` checks FR-001's cases and FR-003's wiring, and every mutation in `measurements/mutations/mutations.py` fails it.
- **SC-002**: On this PR, a code change, the `changes` job lists every changed path, `.github/workflows/ci.yml` included, and every lane runs.
- **SC-003**: The first docs-only PR after this lands shows the four lanes skipped and `ci-ok` passing. Checked after the land, not in this PR.

## Out of scope

- The macOS own-crate compile on code PRs (about 12 min per part).
- The corpus and quality runs `make verify-pr` dispatches, on docs-only PRs too.
