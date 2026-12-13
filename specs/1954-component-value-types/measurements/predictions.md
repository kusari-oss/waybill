# Predictions (T002), written before any production change

Each is marked held or failed when its run happens (T014).

| # | Prediction | When | Result |
|---|---|---|---|
| P1 | No committed document changes, in any suite, after any batch. That covers the format goldens, every baseline holding the eight rows (4 to 368 files each, research R12), and the corpus. | after T007, T009, T011, T013, T016; corpus at T023 | **held** through all four batches: every committed document passed unchanged in each batch's full suite (11201, 11199, 11197 + 2 test fixes, 11202 + 1 test fix). Corpus at T023. |
| P2 | No log line changes. | each batch | **held**: no log assertion failed. The Go reader's BuildInfo status logs keep their text through `as_str()`. |
| P3 | Only the tests listed below change, plus tests that build components with string values (type changes only, same meaning). | each batch | **held, with additions:** the listed tests changed as predicted, except T1 (kept and moved to `image`). Four more changed, each recorded below; none changed what a scan writes. |

## Tests that change, named before the code changes

Found by searching for every changed name: the seven fields, `BINARY_EVIDENCE_KINDS`, `BINARY_CONFIDENCE_VALUES`, `is_binary_derived`, `binary_kind_technique`, `tier_to_phase`, `tier_to_spdx3_sbomtype_value`, `tier_matches`, `nonsense-tier`, `waybill-fixture-declared`.

| # | Test | Change |
|---|---|---|
| T1 | `generate/cyclonedx/metadata.rs`, the component with `sbom_tier: Some("nonsense-tier")` | Goes. An unknown tier cannot be built, and T003's refusal test covers it. |
| T2 | `cli/scan_cmd.rs`, `apply_tier_filter_source_and_binary_keeps_both` and the other `mk_tier_component` tests built on string tiers | They move to `SbomTier`. The `binary` case becomes an `analyzed` component that `SourceAndBinary` drops, as it does today (research R9). |
| T3 | `scan_fs/binary/mod.rs`, `binary_evidence_kind_drift`: `every_evidence_kind_in_this_module_is_listed`, `every_confidence_in_this_module_is_listed`, `the_drift_scan_actually_finds_something` | They go. They scan source for `field: Some("…")` literals, and none can exist any more. |
| T4 | the same module: `s1648_every_binary_kind_has_a_technique`, `s1648_each_kind_has_its_decided_technique` | They stay, over `EvidenceKind`. The `"requirements-txt"`/`""` cases become a package-database kind, which has no binary technique. |
| T5 | `scan_fs/mod.rs`: the test iterating `BINARY_EVIDENCE_KINDS` (about line 4108), and the `is_binary_derived` assertions (about 4142–4144, including `Some("requirements-txt")`) | They move to `EvidenceKind`. |
| T6 | `generate/cyclonedx/builder.rs`, `every_binary_evidence_kind_survives_cyclonedx_emission` | It iterates the binary variants of `EvidenceKind::ALL`. |
| T7 | `waybill-common/src/resolution.rs`, the two serde round-trip tests (about lines 990 and 1114) | They use typed values. Their serialised text is unchanged. |
| T8 | `resolve/deduplicator.rs`: the helper `binary(purl, kind: &str)` and `with_mechanism(…)` (values `pkg-config`, `git-submodule`, `cmake-package-version`, `cmake-fetchcontent-git`, `maven-jar-nested`, and `waybill-fixture-declared` elsewhere in the file) | The evidence-kind helper takes the type. Mechanism helpers write strings into the map, as today. The `waybill:also-detected-via` collection copies raw strings (research R5), so its tests keep their synthetic values. |
| T9 | `resolve/scope_propagation.rs`, synthetic mechanism `waybill-fixture-declared` | If its test reaches a branch on the mechanism, it moves to a real variant; otherwise unchanged. Decided at T012 from the compiler and the test. |
| T10 | `generate/lifecycle_phases.rs`, the `tier_to_phase` string tests | Unchanged: the string functions stay for `sbom edit`. |
| T11 | Every integration test | Unchanged. Integration tests build no components; they scan and read documents. |

## Unpredicted test changes (recorded as found)

| Batch | Test | Why |
|---|---|---|
| 3 | `metadata_unknown_tier_is_dropped_from_lifecycles` (T1) | **T1 failed:** predicted to go, it was kept and moved to `image`, a real tier with no lifecycle phase, and renamed `metadata_tier_without_a_phase_is_dropped_from_lifecycles`. The no-phase case still matters with real tiers. |
| 3 | `apply_tier_filter_analyzed_and_file_dropped_under_source_only` (`scan_cmd.rs`) | It built a component tiered `file`, a value no reader produces (milestone 232's spec assumed it). File-tier components carry no tier, so it now builds one with none. Caught by the refusal: the test helper parses its text. |
| 3 | `build_scope_comment_handles_empty_phases` (`spdx/document.rs`) | It used `not-a-known-tier` for "no phase"; it now uses `image`. Caught the same way. |
| 4 | `the_file_tier_and_the_descent_are_not_called_around_the_interface` (`tests/cataloger_reachability.rs`) | Not a behaviour change. The test treats everything after a file's first `#[cfg(test)]` as test code, and the guard module was first declared with `#[cfg(test)]` near the top of `scan_fs/mod.rs`. The declaration moved to the end of the file. |
| 4 | T8, T9 (synthetic mechanism strings in tests) | **Held:** the tests that insert synthetic values (`waybill-fixture-declared`) feed only `waybill:also-detected-via`'s raw copies, which still copy text, and passed unchanged. |
