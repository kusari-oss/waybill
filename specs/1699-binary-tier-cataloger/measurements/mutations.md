# Mutations

`python3 -I -B specs/1699-binary-tier-cataloger/measurements/mutate.py <out>`. Each mutation changes one place, runs the named tests, and is reverted with `cp` and confirmed with `cmp`. A mutation that does not compile, or for which no test ran, is an error.

**28 mutations, 28 caught.** Seven survived the first run:

- **M4, M10, M16, M17, M19, M20** (the embedded-path findings, the installed-library records, what the tree is, the installed prefixes, the embedded-path names). The first run named test files that do not cover those values. They are covered by the tests of the specs that introduced them (`installed_lib_embedded_paths`, `nested_vendored_trees`, `installed_test_scope`, `binary_test_inputs`, `orphan_explanations`), which the gate runs. With those named, each is caught. This spec's own baselines do not exercise them; that is stated here rather than hidden by the count.
- **M18** ("test inputs are skipped although an OS package database claims files") survived the second run too: no test anywhere checked that a directory tree with an OS package database keeps its test-input binaries. Added `a_tree_with_an_os_package_database_keeps_its_test_input_binaries` (with a control: the same tree without the database skips the binary); M18 is caught.

| Mutation | Tests that failed |
|---|---|
| M1 the cataloger returns no entries | 15 |
| M2 the owned binaries are returned empty | 14 |
| M3 the archives are returned empty | 1 |
| M4 the embedded-path findings are returned empty | 0 on the first run; 8 with the covering tests named |
| M5 the skipped test inputs are returned empty | 2 |
| M6 read_all leaves the tier's entries among the readers' entries | 2 |
| M7 scan_path does not append the tier's entries | 15 |
| M8 scan_path drops the owned binaries | 14 |
| M9 scan_path drops the archives | 1 |
| M10 scan_path drops the embedded-path findings | 0 on the first run; 8 with the covering tests named |
| M11 scan_path drops the skipped test inputs | 2 |
| M12 the tier is handed no OS claims | 1 |
| M13 the tier is handed no claims | 16 |
| M14 the tier ignores claims by file identity | 1 |
| M15 the tier does not read the RECORD owners | 14 |
| M16 the tier does not read the installed-library records | 0 on the first run; 4 with the covering tests named |
| M17 a tree with OS claims is not an installed system | 0 on the first run; 1 with the covering tests named |
| M18 test inputs are skipped although an OS package database claims files | 0 on the first two runs; 1 after the added test |
| M19 the installed prefixes are empty | 0 on the first run; 3 with the covering tests named |
| M20 the embedded-path names are empty | 0 on the first run; 1 with the covering tests named |
| M21 --include-test-binaries is ignored | 3 |
| M22 --include-test-binaries is always on | 4 |
| M23 the binary tier is in the default list | 20 |
| M24 the scan's list does not hold the binary tier | 19 |
| M25 the tier is registered under --no-binary-scan=all | 3 |
| M26 the tier is not registered under --no-binary-scan=go either | 2 |
| M27 the tier does not declare that it reads claims | 26 |
| M28 scan_path calls the binary tier directly again | 1 |
