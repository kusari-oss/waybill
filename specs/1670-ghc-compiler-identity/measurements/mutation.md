# Mutation tests (spec 1670, 2026-11-28)

Command: `cargo nextest run --workspace --color never --no-fail-fast -E 'binary(compiler_advisory_identity) | test(c249)'`. Each mutation was reverted with copyfile plus utime and verified with `cmp` against the saved original.

## M1: `advisory_identity_value` drops bootstrap labels

```
        FAIL [   0.013s] (2/8) waybill::bin/waybill scan_fs::package_db::nix::haskell_packages::closure_compilers::tests::c249_names_every_compiler_sorted_bootstrap_included
        FAIL [   0.890s] (5/8) waybill::compiler_advisory_identity each_compiler_keeps_its_own_version
        FAIL [   0.890s] (6/8) waybill::compiler_advisory_identity c249_names_every_compiler_in_all_formats
        FAIL [   0.890s] (7/8) waybill::compiler_advisory_identity c249_compilers_match_c219
     Summary [   0.896s] 8 tests run: 4 passed, 4 failed, 9478 skipped
```

## M2: `advisory_identity_value` always returns `None`

```
        FAIL [   0.014s] (2/8) waybill::bin/waybill scan_fs::package_db::nix::haskell_packages::closure_compilers::tests::c249_names_every_compiler_sorted_bootstrap_included
        FAIL [   0.858s] (5/8) waybill::compiler_advisory_identity c249_compilers_match_c219
        FAIL [   0.858s] (6/8) waybill::compiler_advisory_identity each_compiler_keeps_its_own_version
        FAIL [   0.858s] (7/8) waybill::compiler_advisory_identity component_identities_unchanged
        FAIL [   0.860s] (8/8) waybill::compiler_advisory_identity c249_names_every_compiler_in_all_formats
     Summary [   0.864s] 8 tests run: 3 passed, 5 failed, 9478 skipped
```

## M3: the CycloneDX emitter adds a second document row besides C249 (stands in for tasks.md T012's CPE mutation; the fixture closure has no compiler-derivation component to put a CPE on)

```
        FAIL [   0.883s] (6/8) waybill::compiler_advisory_identity component_identities_unchanged
     Summary [   1.616s] 8 tests run: 7 passed, 1 failed, 9478 skipped
```

## After revert

```
Summary 8 tests run: 8 passed
```
