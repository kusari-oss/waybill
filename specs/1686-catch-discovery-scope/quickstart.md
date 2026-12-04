# Quickstart: spec 1686

## Measure (before code)

1. **Commit the census probe and record the run.** `measurements/catch_discovery.py` must be byte-identical to the fixture repository's `census/catch_discovery.py`, and runs 47236988461 and 47237354993 go in `measurements/census.md`.
2. **Upstream forms (R2):** configure a minimal project locally with Catch2's `catch_discover_tests(... DISCOVERY_MODE PRE_TEST)` and CMake's `gtest_discover_tests(... DISCOVERY_MODE PRE_TEST)`, then commit the generated `_include.cmake` files with the CMake version and Catch2 tag (`measurements/upstream-forms/`).
3. **Golden prediction (R5):** check that no golden carries C226 and no cached corpus tree has a CTest file.

## Build

- **`installed_lib/discovery.rs`:** `recognise()`.
- **`installed_lib/ctest.rs`:** keep the `include()` words.
- **`installed_lib/resolve.rs`:** resolve each include (research R4).
- **`scan_fs/test_scope.rs`:** add `TestRule::CtestDiscoveryScript`.
- **Docs:** the C62 and C226 rows in `docs/reference/sbom-format-mapping.md`.

## Verify

```sh
cargo nextest run -p waybill --color never -E 'test(s1686) | binary(catch_discovery_scope) | binary(installed_test_scope)'
./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
gh workflow run measure-full.yml -R kusari-sandbox/waybill-fixture-therock-sdk -f waybill_ref=1686-catch-discovery-scope -f base_ref=main
gh workflow run public-corpus.yml -f branch=1686-catch-discovery-scope -f regen_goldens=true
```
