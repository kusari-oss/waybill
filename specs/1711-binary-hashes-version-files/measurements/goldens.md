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
