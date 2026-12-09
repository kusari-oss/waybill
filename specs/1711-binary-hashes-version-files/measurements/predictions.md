# Predictions (spec 1711, written before any production change)

Baselines of `tests/binary_hashes_version_files.rs` were saved at the base (`d26b5360` plus the new test file only): 22 trees × 5 files. Every tree but `hashes_already` and `lockfile_only` ships at least one ELF, so every other tree gains hashes. "+N hash" means N file-level components each gain exactly one SHA-256 entry (CycloneDX `hashes`, SPDX 2.3 `checksums`, SPDX 3 `verifiedUsing`) equal to their PURL's `file-sha256`, with no other field changed.

Correction to tasks.md T004 as first written: it listed `spell_wrong_case`, `include_absent`, `include_variable` and `include_in_block` as byte-identical. They are not. Under the narrowed guard (research R6, FR-013) none of them has a CMake version record: CMake reads none of those files, so spec 1710 makes a versionless package. That is the intended FR-013 behaviour. Every one of these trees also ships a library, so none is byte-identical.

## Hash trees

| Tree | Base | Predicted after |
|---|---|---|
| `hashes_elf` | library + application, 0 hashes | +2 hash |
| `hashes_device` | code object (`library`), 2 bundles and bitcode (`file`), 0 hashes | +4 hash |
| `hashes_already` | static library 1 hash, tar 1 hash | byte-identical |
| `hashes_copies` | `-c-copy.so.1` (both `lib/` paths, spec 1709 fold) and `lib64/…-c.so.1` | +2 hash, same digest on both |
| `hashes_test_input_copy` | one library; the test-input copy is not a file-tier component at the base either | +1 hash; no file-tier change (research R3 does not arise here: the file tier never listed the copy) |
| `lockfile_only` | no binary, no CMake | byte-identical |

## CMake trees (each also +1 hash on its library)

| Tree | Base | Predicted after |
|---|---|---|
| `spell_config_dash_version` | no record; C225 `version-file-present` 1 | record `pkg:generic/waybill-fixture-a@1.2.3` (C55 `cmake-package-version`, same shape as `spell_known_two`'s records); library attached and its file edge; `exported-targets.attached` 1, `no-package-version` 0, `version-file-present` absent; `cmake-version` read 1, emitted 1 |
| `spell_dash_config_Version` | same as above | record `waybill-fixture-b@2.3.4`, same changes |
| `spell_known_two` | `n1@1.0.0`, `n2@2.0.0` | +2 hash only |
| `spell_both_differ` | `d@1.0` (from `ConfigVersion`) | `d@2.0` (from `Config-version`, CMake's order); `cmake-version` read 1, emitted 1 |
| `spell_wrong_case` | `version-file-present` 1 | versionless `pkg:generic/waybill-fixture-e` (C55 `cmake-package-config`, C197 `not-declared`), library depends on it; `versionless` 1, `no-package-version` 0 |
| `spell_computed` | `version-file-present` 1, `cmake-version` read 0 | `cmake-version` read 1, emitted 0; `skipped.computed-version` 1; `version-file-present` 1 (unchanged: a record exists, with no version) |
| `include_literal` | `version-file-present` 1 | record `waybill-fixture-c@3.4.5` with C261 = `opt/waybill-fixture/lib/cmake/waybill-fixture-c/waybill-fixture-c-config.cmake`; attached 1; `cmake-version` read 1, emitted 1 |
| `include_quoted` | same | record `waybill-fixture-cq@3.4.6`, C261 likewise |
| `include_absent` | `version-file-present` 1 | versionless `pkg:generic/waybill-fixture-g` |
| `include_variable` | `version-file-present` 1 | versionless `pkg:generic/waybill-fixture-h` |
| `include_outside` | versionless `waybill-fixture-i` (files outside the directory never guarded) | hash only |
| `include_targets_file` | versionless `waybill-fixture-j` | hash only |
| `include_and_named` | `k@2.0` from `k-config-version.cmake` | hash only (the named file wins; the included one is not read; no C261) |
| `include_in_block` | `version-file-present` 1 | versionless `pkg:generic/waybill-fixture-l` |
| `guard_stray_module` | `version-file-present` 1 | versionless `pkg:generic/waybill-fixture-s` |
| `guard_empty_version` | `version-file-present` 1, `computed-version` 1 | hash only |

## Existing baselines

- 217 files / 385 components, per `baselines-predicted.tsv`: hash entries only.
- **Plus** `llvm_runtime_ownership/guard_version_file.*` (spec 1710): its `WaybillFixtureG1Config-version.cmake` is now a recognised name. Predicted:
  - a record `pkg:generic/waybillfixtureg1@0.1.0` appears, and its library is attached to it;
  - `exported-targets.version-file-present` goes 1 → absent, `attached` 0 → 1;
  - `cmake-version` read and emitted each go +1.

  The 1710 assertion `s1710_us1_the_guards_make_no_versionless_package` reads `version-file-present` = 1 for this tree and will fail by design. It moves to this spec's `guard_empty_version` tree, and the G1 tree asserts the record instead.
- No other test or fixture uses a new spelling or an included version file (`rg` over `waybill-cli/tests` and `waybill-cli/src`, 2026-12-09).
