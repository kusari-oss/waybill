# Mutations (T014)

Script: `mutate.py`. Each mutation is built, then `binary(cyclonedx_1_7) | test(/s1708|accepts_cdx|wrong_spec_version|detect/) | binary(cdx_regression)` is run. Files are restored with `cp` and checked with `cmp`. None failed to compile.

- M1 the builder ignores the version: KILLED by s1708_us1_every_format_tree_at_1_7, s1708_us1_every_split_document, …
- M2 sbom scan does not pass the flag on: KILLED by s1708_us1_every_format_tree_at_1_7, s1708_us1_every_split_document, …
- M3 narrow() drops the version (split documents fall back to 1.6): KILLED by s1708_us1_every_split_document
- M4 sbom generate ignores the flag: KILLED by s1708_us1_sbom_generate
- M5 trace run does not pass the flag on: SURVIVED Summary [   1.423s] 201 tests run: 201 passed, 9770 skipped
- M6 the environment variable removed: KILLED by s1708_us1_the_environment_variable_and_precedence
- M7 the supplement parser refuses 1.7: KILLED by s1708_us3_a_1_7_supplement_in_a_1_6_scan, supplement::parser::tests::accepts_cdx_1_4_to_1_7
- M8 sbom edit refuses 1.7: KILLED by edit::tests::detect_each_format_and_refusals, s1708_us3_sbom_edit_keeps_1_7
- M9 CycloneDx17 labelled cyclonedx-1.6: KILLED by edit::tests::detect_each_format_and_refusals, s1708_us3_sbom_edit_keeps_1_7
- M10 the 1.7 validator loses cryptography-defs: KILLED by s1708_the_1_7_validator_rejects_broken_documents, s1708_us1_every_format_tree_at_1_7, …

**9 of 10 caught.**

**M5 survived, as predicted before the run.** `trace run` writes CycloneDX through `GenerateArgs`, but it needs eBPF on Linux, and no test in the suite runs it. The flag's parsing is shared with `sbom generate` (M4, caught), and `trace run` only copies the parsed value into `GenerateArgs` (`cli/run.rs`). Covering that line would need `trace run`'s argument mapping extracted into a function a test can call: a refactor outside this spec, recorded here instead.
