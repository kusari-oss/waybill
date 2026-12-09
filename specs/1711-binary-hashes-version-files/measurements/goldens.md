# Baseline changes (spec 1711)

## US1 (T007–T009): hashes on file-level binaries

**T007, before any regeneration.** `cargo nextest run --workspace --no-fail-fast --color never` with no update variable: 10,488 tests, 94 failed attempts (nextest retries each failure once). The failing tests are all in the 12 predicted suites plus this spec's own file:

| Suite | Failing tests |
|---|---|
| binary_hashes_version_files (this spec; baselines from the base) | 20 (the two predicted byte-identical trees passed) |
| binary_tier_cataloger | 12 |
| cataloger_pass_hooks | 3 |
| cataloger_selection | 3 |
| file_tier_archive_catalogers | 10 |
| installed_record_scope | 1 |
| llvm_runtime_ownership | 13 |
| os_readers_on_trait | 7 |
| rocm_versions_graph | 6 |
| shipped_binaries_complete | 10 |
| test_runner_evidence | 4 |
| version_string_boundary | 1 |
| wildcard_pins_note_os | 4 |

No unit test failed (T009: nothing to fix; no unit test asserted an empty `hashes` on a binary entry).

**Prediction misses, both explained:**
1. `pkg_alias_binding/image-baz.cdx.json` was predicted to change and did not. Its test compares through `common::normalize::normalize_cdx_for_golden`, which removes every component's `hashes` before comparing and before writing. The golden is hashless by construction, which is why `hashless_per_document.py` counted it. 216 JSON files changed, not 217.
2. `os_readers_on_trait/rpm.sha256` changed and was not predicted: it is a digest baseline (spec 1696; the tree holds real rpm package names), invisible to a JSON count. Its documents were dumped at the base and on the branch with a temporary, uncommitted patch to `case_with` (restored with `cp`, `cmp` clean). With `check_baseline_churn.py`'s `strip`, each format gained exactly 1 SHA-256 (the tree's one unowned ELF), with everything else equal and the warnings identical. `go-binary-real.sha256` did not change: that document has no hashless `file-sha256` component.

**T008, after regenerating** each suite through its own variable (12 suites; `pkg_alias_binding` not regenerated, per miss 1). Every suite re-run without the variable passes. `check_baseline_churn.py d26b5360 baselines-predicted.tsv <changed files>` over the 216 changed JSON baselines: **216 OK, 0 failures**. In every file the only difference is SHA-256 entries on `file-sha256` components equal to their PURL's digest, numbering exactly the prediction (`churn-us1.txt`).

## US2 (T012–T013): invariant I17

- Checker `tests/corpus_harness_195/invariants/checks/file_hash_present.rs`, registered as I17; catalog row and section in `docs/reference/sbom-invariants.md`. Unit tests: pass, n/a, a missing hash in each format, a different hash, a repeated hash.
- The hermetic golden matrix (`corpus_harness_self_tests::invariants_tests::golden_matrix_is_evaluable_and_gated`, run by the normal gate on the committed goldens) evaluates 20 targets. **Predicted:** `image-postgres16` fails until its goldens are regenerated, and every other target is n/a. **Measured:** `I17 / image-postgres16: UndeclaredFailure — file-hash-missing x3` (one per format, `pkg:generic/gosu`), with `I17: 1/20` applicable. No declarations file is needed: the regenerated golden (T014) is what makes the cell pass, and no target is meant to keep failing. No `invariant-must-pass.toml` exists at the base.

## US3–US4 (T015–T022): CMake version files

This spec's 22 trees, regenerated after US4 and compared with their base-state baselines (committed in `6236c252`):
- **Hash only, exactly as predicted** (`check_baseline_churn.py`, 33 files OK): `hashes_elf` 2, `hashes_device` 4, `hashes_copies` 2, `hashes_test_input_copy` 1, `spell_known_two` 2, `include_outside` 1, `include_targets_file` 1, `include_and_named` 1, `guard_empty_version` 1; `hashes_already` and `lockfile_only` byte-identical.
- **The 11 CMake trees whose record changes** each gained exactly 1 hash (their library) plus the change in `predictions.md`, read off each document (components, C55, C261, C225 `exported-targets` and `cmake-version`):
  - records `waybill-fixture-a@1.2.3` and `-b@2.3.4`;
  - `-d@1.0` → `@2.0`;
  - `-c@3.4.5` and `-cq@3.4.6`, with C261 = `opt/waybill-fixture/lib/cmake/<name>/<name>-config.cmake`;
  - versionless `-e`, `-g`, `-h`, `-l`, `-s`;
  - `spell_computed`: read 1, computed-version 1.

  All held.
- **One change not written in `predictions.md`:** `spell_computed.warnings.txt` gains the existing `installed-library file skipped … reason="computed-version"` WARN, because the file is now read. It is the same line `guard_empty_version` has had since the base.

Spec 1710's `llvm_runtime_ownership/guard_version_file.*`: as predicted.
- `pkg:generic/waybillfixtureg1@0.1.0` added, with the library's edge to it;
- `exported-targets` `attached` 0 → 1, `no-package-version` 1 → 0, `version-file-present` absent;
- `cmake-version` 0/0 → 1/1;
- one hash on its library.

Every other `llvm_runtime_ownership` file changed by hash entries only. The 1710 assertion now checks the G1 record, and the guard case is this spec's `guard_empty_version`.

## Corpus (T014)

Run 48373512997, `regen_goldens=true`, `scanned commit: 6236c252…` (the US1+US2 head); conclusion success. Predicted: only `image-postgres16`'s three goldens change, one ELF gaining one SHA-256 each. Measured: of the 87 JSON files in `corpus-goldens-regen` (84 goldens, 3 `recall-truth.json`), exactly `image-postgres16/{cdx,spdx-2.3,spdx-3}.json` differ from the branch. `check_baseline_churn.py`: each gained 1 SHA-256 (`pkg:generic/gosu`), rest equal. Committed with US3–US4. The hermetic invariant matrix then shows I17 `.` (pass) on `image-postgres16`, applicable on 1 of 20 targets.
