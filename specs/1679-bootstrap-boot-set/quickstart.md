# Quickstart: verify spec 1679

## 1. Before (main): what is missing

```sh
python3 -I -B specs/1679-bootstrap-boot-set/measurements/boot_sets.py \
  waybill-cli/tests/fixtures/public_corpus \
  waybill-cli/src/scan_fs/package_db/nix/haskell_packages/ghc_boot_libraries.tsv
```

Expect, per closure golden, the bootstrap compiler, 35 or 37 table rows, and the libraries that would be added. Totals: 74 present, 109 absent, 53 held by another purl, 56 to add.

## 2. Unit and end-to-end tests

```sh
cargo nextest run -p waybill --no-fail-fast --color never -E 'test(/s1679/)'
```

- The synthetic closure (project GHC plus a bootstrap GHC) gains the bootstrap release's missing libraries.
- Each is `excluded` in CycloneDX, `BUILD_TOOL_OF` in SPDX 2.3, `usesTool` in SPDX 3, and carries C203 `bootstrap-compiler`.
- A library at a purl the project compiler holds is unchanged.
- A bootstrap release absent from the table adds nothing.
- A closure with no bootstrap compiler is byte-identical.

## 3. Gate

```sh
./scripts/gate.sh \
  --expect '>>> all pre-PR checks passed\.' \
  --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' \
  prepr -- ./scripts/pre-pr.sh
```

## 4. Corpus

1. Write the per-golden predictions from step 1: the added purls, plus the document-scope counts (C190, compositions).
2. Dispatch `public-corpus.yml` with `regen_goldens=true`, and check the run's `scanned commit:` line against the branch head.
3. Diff the 15 closure golden files against the predictions: 0 mismatches and 0 misses.
4. Every non-closure golden is byte-identical, and I12, I13 and the new I16 pass on all targets.
