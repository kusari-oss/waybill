# Inventory (T001; counts after: T017)

All counts are `grep` over `waybill-cli/src` and `waybill-common/src`, and are **approximate** (research R1). The exact site lists come from the compiler when each field's type changes.

## Before, at `7481bc27`

| Field | Lines not `None` | `field: Some(` / `field = Some(` | compared to a quoted literal | `.as_deref()`/`.as_str()` compared |
|---|---|---|---|---|
| `evidence_kind` | 107 | 51 | 2 | 4 |
| `sbom_tier` | 399 | 186 | 34 | 31 |
| `binary_class` | 39 | 9 | 3 | 0 |
| `linkage_kind` | 6 | 0 | 0 | 0 |
| `binary_packed` | 6 | 1 | 0 | 0 |
| `buildinfo_status` | 12 | 3 | 3 | 3 |
| `confidence` | not measurable (numeric confidences share the name) | 7 (`Some("…")` only) | 0 | — |

**Columns:**
- **"Lines not `None`"** excludes `field: None` and the declaration.
- **The comparison columns** are lines where the field is followed, within 60 or 40 characters, by `==` or `!=` and a quoted literal, or by `.as_deref()`/`.as_str()` and a comparison.

**`waybill:source-mechanism`:** 121 lines in 41 files.

## After (T017), the same greps

| Field | Lines not `None` | `field: Some("…")` | compared to a quoted literal | `.as_deref()`/`.as_str()` compared |
|---|---|---|---|---|
| `evidence_kind` | 105 | 0 (was 51) | 0 (was 2) | 0 (was 4) |
| `sbom_tier` | 403 | 5 (was 186) | 1 (was 34) | 1 (was 31) |
| `binary_class` | 42 | 0 (was 9) | 0 (was 3) | 0 |
| `linkage_kind` | 9 | 0 | 0 | 0 |
| `binary_packed` | 9 | 0 (was 1) | 0 | 0 |
| `buildinfo_status` | 15 | 0 (was 3) | 0 (was 3) | 0 (was 3) |
| `confidence` | — | 0 (was 7) | 0 | — |

**What the tier's remaining hits are:** five doc comments quoting a reader's tier (`cargo.rs`, `gem.rs`, `golang/legacy.rs`, `pip/mod.rs`, `npm/walk.rs`), one comment (`scan_fs/mod.rs`), and one test lookup that takes the tier as text (`package_db/mod.rs`'s Go-filter test). None is production code. A search of production code, before each file's test module, finds no text comparison of the eight values.

**`_ =>` arms added by this spec:** two, both on a `SourceMechanism` (the CMake compile-edge candidates, `cmake_link_attach`'s record kind) and `binary_kind_technique`'s, each with the comment the task rule requires. The others in the diff are on other types: the device-code kind, the ecosystem string, and `FromStr`'s text match.

## Readers of tier text outside the component

- **`sbom edit`** (`waybill-cli/src/edit/mod.rs:465–470`) aggregates phases from tier strings read from documents, through `aggregate_phases_from_tiers` and `aggregate_spdx3_sbom_types_from_tiers`.
- **`--retier`'s source tier** (`waybill-cli/src/cli/edit.rs`, `EditOp::Retier { from: String, … }`) is matched against document text. Its target is already a typed `SbomType`.
- **`tier_matches`** (`waybill-cli/src/cli/scan_cmd.rs`) compares with `"source"`, `"design"` and `"binary"`; no reader produces `"binary"` (research R9).

## Removed, and why (T007, T009)

| Removed | Batch | Why |
|---|---|---|
| `BINARY_CONFIDENCE_VALUES` (`scan_fs/binary/mod.rs`) | 1 | `Confidence` is the list; a value outside it cannot be built. |
| drift test `every_confidence_in_this_module_is_listed` | 1 | It scanned source for `confidence: Some("…")` literals, and none can exist any more, so it would check nothing. |
| the confidence half of `the_drift_scan_actually_finds_something` | 1 | It was the control for the test above. |
| the builder's `debug_assert!`s on confidence, binary class, linkage, packing | 1 | The types make them true by construction. |
| `PackerKind::as_str` (`scan_fs/binary/packer.rs`) | 1 | It wrote `"upx"` a second time. `PackerKind::vocabulary()` now gives the C15 value, and the text is written once, in `vocab.rs`. |
| `BINARY_EVIDENCE_KINDS` (`scan_fs/binary/mod.rs`) | 2 | `EvidenceKind::is_binary`, an exhaustive match in `vocab.rs`. Its rationale (#759) moved to `is_binary_derived`'s doc. |
| drift test `every_evidence_kind_in_this_module_is_listed`, and `the_drift_scan_actually_finds_something` | 2 | They scanned reader source for `evidence_kind: Some("…")` literals, of which none can exist any more. |
| the builder's evidence-kind `debug_assert!` and its hand list of 31 kinds | 2 | The type replaces both. `rpmdb-bdb` left with it (research R6). |
| kept: `s1648_every_binary_kind_has_a_technique`, `s1648_each_kind_has_its_decided_technique` | 2 | They still check something the type does not: that each binary kind has a technique. They now iterate `EvidenceKind::ALL`. |

**Also in batch 2:**
- **The archive-file categoriser** (`package_db/mod.rs::is_archive_file_evidence_kind`) delegates to a new exhaustive `EvidenceKind::is_archive_file` in `vocab.rs`, so a new kind needs a decision there. Not in the plan; added for FR-005.
- **`binary_kind_technique` takes `EvidenceKind`.** It returns `None` early for non-binary kinds and matches the 8 binary kinds; its `_` arm carries the comment the task rule requires.
- **Not this field:** `"go-buildinfo"` in `go_binary.rs` is a census log label, not an evidence kind, and stays text.

**Also typed in batch 1:**
- `BinaryScan.binary_class` (`binary/entry.rs`), `&'static str` before: its comparisons in `binary/scan.rs` (19) and `binary/mod.rs` (3) are matches or equality on `BinaryClass`.
- `static_lib::CLASS` and `entry::ARCHIVE_CLASS` are `BinaryClass` constants.
- The Go reader's diagnostic takes `BuildinfoStatus`; its log lines keep their text, through `as_str()`.

## The source mechanism's vocabulary (T012)

**Produced, 33 values,** found by reading every write of the key (research R5 as corrected):

| Group | Values |
|---|---|
| CMake and C/C++ | `bazel-http-archive`, `cmake-fetchcontent`, `cmake-fetchcontent-git`, `cmake-fetchcontent-url`, `cmake-externalproject`, `cmake-file-download`, `cmake-find-package`, `cmake-package-config`, `cmake-package-version`, `cmake-pkg-check-modules`, `cmake-project`, `cmake-vendored`, `conan-recipe`, `git-submodule`, `pkg-config`, `therock-manifest`, `therock-sysdeps`, `vcpkg-manifest` |
| Other readers | `bitbake-recipe`, `dotnet-assembly-metadata`, `dotnet-deps-json`, `helm-chart-lock`, `helm-chart-yaml`, `helm-charts-tgz`, `helm-template-image-ref`, `ipk-file`, `ipk-file-archive-extraction`, `ipk-file-filename-fallback`, `maven-jar-nested`, `opkg-installed`, `pip-requirements-txt`, `yocto-image-manifest`, `yocto-layer-root` |

**What C55 listed and did not:**
- **15 produced values were not in C55:** `cmake-fetchcontent` and every value in the second row.
- **5 C55 values are produced nowhere:** `cpm-cmake`, `zephyr-west`, `idf-component`, `idf-component-local`, `vcpkg-classic`. They are dropped, as `rpmdb-bdb` was (research R6); no document carries them.
- **2 tokens in C55's prose are other rows' values:** `dataset` (C160) and `not-declared` (C197).

**Writes:**
- 25 literal inserts became `set_source_mechanism`.
- The variable-valued builders take the type: CMake's `build_cmake_entry`, ipk's `build_entry_from_control`, Helm's tuple, the installed-library `RecordKind::source_mechanism`, and the TheRock, git-submodule and CMake-project constants.

**Reads that branch** go through `source_mechanism()` and match: the reconciler, the CMake fetch, link and search passes, library identity, the Maven nested-JAR checks, the CMake compile-edge candidates and vendored fold, CMake fetches, Yocto recipes, test scope and the TheRock join.

**Copies** keep the text: `waybill:also-detected-via` (C56) and the CMake observer. They spell the key `SourceMechanism::KEY`.

**The guard:** `scan_fs/source_mechanism_guard.rs` fails when production code writes the key other than through the setter: the key as a literal, or the key constant made into an owned `String`. A control case shows that it finds a raw write.

## Release build (T018, SC-003)

`cargo test --release -p waybill-common s1954`: `test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 179 filtered out`. Those are the 7 vocabulary tests and the 5 boundary tests in `resolution.rs`: `s1954_an_unknown_value_is_refused_naming_its_key` covers all seven fields, the mechanism test covers an unknown string and a non-string value, and the round-trip and custom-key cases complete it. The refusal holds without debug assertions.
