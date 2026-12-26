# Spec 2017: mutations

`make mutate SPEC=2017-bsi-profile-fields [IDS="…"]` (spec 2014's shared runner) applies each mutation in `mutations.py`, runs the tests it names, and appends a verdict. The tests are `--lib --bins --test it`, filtered to every test named `bsi`, `installed_tree_licences`, `annotation_key` and `extractors`. Decision points only. `results.tsv` keeps every run, in order.

**First run (16, inside `make verify-pr` on `d29211152`):** 13 KILLED, 3 SURVIVED.
- **V1, a version overwritten:** the only "keeps its version" test used a lockfile package, which has no file, so the version check wasn't what kept it. A test now has a wheel, a package with both a version and a file. KILLED.
- **V2, an archive member takes a time:** **equivalent, then removed.** A member's path is never on disk, so reading its time fails either way. The guard also wrongly skipped a real file under a directory whose name ends in `!`. The guard is deleted, and so is the mutation; the archive-member test still passes. *Inference from the code: `archive/extract.rs` writes to a scratch directory deleted before generation.*
- **P5, a Go module not counted as a record:** no test had a Go binary. The suite's synthetic BuildInfo ELF gives no file-level component, and building a real one needs the Go toolchain on CI. A unit test (`generate::bsi::tests::binaries_with_records_by_path_and_by_nesting`) now covers both record rules and a binary with neither. KILLED. The probe's real Go binary (`bin-go`) is `structured` (`head.txt`).

**Result:** 15 of 15 KILLED; V2 removed with the code it tested.
