# Quickstart: reproduce the record

```sh
H=waybill-cli/src/scan_fs/package_db/nix/haskell_packages
# offline: the three-group split only
python3 -I -B specs/1674-whole-boot-set/measurements/whole_set.py \
  --libs $H/ghc_boot_libraries.tsv --deps $H/ghc_boot_dependencies.tsv \
  --corpus waybill-cli/tests/fixtures/public_corpus

# with runtime captures (downloaded into a fresh empty dir) and OSV
python3 -I -B specs/1674-whole-boot-set/measurements/whole_set.py \
  --libs $H/ghc_boot_libraries.tsv --deps $H/ghc_boot_dependencies.tsv \
  --corpus waybill-cli/tests/fixtures/public_corpus --captures <capture dir> --osv
```

Check that the Run block's positive control lists at least one advisory, then compare the per-target counts with `measurements/whole-set.md`.

If B was implemented:
`cargo nextest run -p waybill --test whole_boot_set` and the corpus invariant run, I14 included.
