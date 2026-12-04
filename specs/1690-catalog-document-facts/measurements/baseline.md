# Baseline and results (spec 1690, FR-003)

**Base commit:** `main` `e0372ed1414accef1a5109b3076adb417330f6df` (0.20.1). **Date:** 2026-12-04.

## Saved at the base commit, before any production change

Written by the two test files below with `WAYBILL_UPDATE_CATALOG_FACTS_BASELINE=1`, then re-run without it (13 of 13 passed, twice in a row).

**`waybill-cli/tests/catalog_facts_byte_identity.rs`** → `waybill-cli/tests/fixtures/catalog_facts/`. Each case saves the masked CycloneDX document (tool name and version removed) and the reader's rows as they appear in all three formats; `assert_parity` runs on every case but the malformed one.

| Case | Flags | Control |
|---|---|---|
| `haskell` | none | rows `cabal-entries-skipped` and `hpack-read-outcome` present |
| `haskell-scope-dropped` | `--project-discovery=root-only` | the row names `other/package.yaml` under `manifests-dropped-by-scope` (the amendment after the reader) |
| `haskell-declared-member` | `--project-discovery=root-only` | the declared member is in the document (discovery read its directory from the summary) |
| `pants` | none | row `resolve-ownership` present, with a `jvm:` and a `python:` resolve |
| `gradle` | none | row `gradle-resolution-tier` present (`lockfile-only`) |
| `merged-archive` | none | all three rows present; the tree holds a tar with all three readers' inputs |
| `malformed` | none | document and sorted warnings (haskell, pants, pants_jvm and gradle warnings are among them) |

**`waybill-cli/tests/gradle_options_context.rs`** → `…/catalog_facts/gradle_options/`: the document and the wrapper's logged invocations for no option, `resolve`, `daemon`, `extra-configurations`, `resolve-buildscript` and `timeout`. See `gradle-options.md`.

## Found while writing the baseline (existing defects, filed)

- **#1843:** gradle's design-tier components record the project directory as an absolute host path. The gradle options test replaces the scan directory before comparing.
- **#1844:** a lone versionless main module has evidence in SPDX and none on the CycloneDX root, a parity gap. The malformed case skips the parity assertion.

## The first two fixture designs were wrong, and the controls caught them

- The first haskell membership fixture (a `cabal.project` leaving a package out) produced no `hpack-read-outcome` row at all: the reader's membership rule drops the package before any summary exists. The amendment needs `--project-discovery=root-only` and no `cabal.project`.
- The first gradle wrapper wrote its log path into the script, so the file tier hashed different bytes on every run.

## After the change

- **Saved documents:** all 13 cases of the two files pass against the base-commit files, after each of the three migrations and at the end.
- **Format goldens (SC-001):** `./scripts/regen-goldens.sh`, then `git status --short waybill-cli/tests/fixtures` lists only the new `catalog_facts/` directory. No golden changed.
- **Gate** (default features): `GATE_RESULT=pass`, `Summary [ 141.781s] 9902 tests run: 9902 passed (1 slow), 56 skipped`. Clippy was run and clean before the gate started.

## Corpus goldens (SC-002)

`public-corpus.yml` run 47436425737, `regen_goldens=true`, on this branch: `scanned commit: 1685ca6fa6ddeb3fdc7305e6f0ca0e4114629f1f` (the commit holding every code change of this feature), `test result: ok. 38 passed; 0 failed`. The 87 regenerated files were downloaded and compared with `cmp`: **files 87, differing 0, missing 0.** 43 of them carry the haskell row and 15 the Pants row.

The commit after it adds only this section and task ticks under `specs/`.
