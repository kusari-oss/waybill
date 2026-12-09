# Research: Binary hashes in the hash fields, and CMake's other version-file spellings

All code facts are at `main` `d26b5360`. SDK facts are from a scan of the local sha256-verified copy at that commit, in all three formats (`measurements/base.md`). Scripts: `measurements/hash_coverage.py`, `measurements/hashless_per_document.py`, `measurements/cmake_probe.sh`.

## R1. Where a file-level binary's hash is dropped

**Measured.** Four builders in `scan_fs/binary/entry.rs` make a component whose PURL is `pkg:generic/<file>?file-sha256=<hex>`:

| Builder | Called from | `hashes` today |
|---|---|---|
| `make_file_level_component_hashed` (ELF, Mach-O, PE, GPU code objects) | `binary/mod.rs:1060`, the only call | `Vec::new()`, then `.with_sha256_placeholder(hash)`, which discards it |
| `make_device_code_component` (bitcode, offload bundles) | `binary/mod.rs:814` | the same |
| `make_static_library_component` (spec 1709) | `binary/mod.rs:677` | `vec![hash]` |
| `make_archive_component` (spec 1683) | `binary/mod.rs:634` | `vec![hash]` |

`scan_fs/mod.rs:1353` copies `entry.hashes` onto the resolved component for every reader (`component_hashes.extend(entry.hashes…)`). That is how static libraries and archives reach all three emitters today.

**Decision.**
- The two builders set `hashes: vec![hash]`, as the other two do. The digest is the one already in the PURL, computed once by the hashing pool. Nothing is re-hashed (FR-002).
- `with_sha256_placeholder` and its comment are deleted (FR-006).
- No emitter changes: the static-library path already writes `hashes`, `checksums` and `verifiedUsing` from the same field. `--no-hashes` (`include_hashes`) already gates all three.

**Alternatives rejected.**
- Deriving the hash from the PURL at emission. That would put a second source of truth in each emitter.
- Hashing in `scan_fs/mod.rs` from the occurrence's file read. Spec 1709's pool already did the work.

## R2. Can a file's hash end up on a package?

A package record that absorbed one file's hash would claim one file's digest for a multi-file package. That would be wrong (Principle IX). **Measured:** every pass that renames or merges entries touches a binary's file-level component in only these ways:

| Pass | What it does to the file-level component |
|---|---|
| `entry::rename_file_level` (spec 1536 auditwheel names) | Renames it and keeps `file-sha256`; the hash still describes the same bytes. |
| `library_identity::reconcile` (spec 1645) | Rewrites the *record* and the *curated version-string entry* to one PURL. The file-level component is a separate entry and is untouched. |
| `library_identity::reconcile_fingerprints` (spec 1685) | Same: the record and the fingerprint entry. |
| `installed_lib::resolve::match_binaries` (spec 1531/1681) | Records list the file's *path* in `extra_source_paths`. The component is not merged. |
| `owned::attach` (spec 1536) | Sets `parent_purl` and `depends`. |
| `therock::join` (spec 1705) | Merges a submodule into a record, not a file. |
| `CopyFold` (spec 1709) | Folds identical bytes into one component: same hash. |
| `resolve::deduplicator` S1 | Merges equal PURLs. A `file-sha256` PURL embeds the digest, so merged entries share it; `contains` keeps one copy (FR-003). |

**Decision:** no pass needs a change. A test pins FR-003 on the copy case (spec 1709's fold) and the same-name, other-directory case (dedup).

## R3. The file tier treats a carried hash as coverage

**Measured.**
- `file_tier::dedupe::DedupeIndex::build` claims every SHA-256 any component carries. In the default `orphan` mode, `is_covered` then skips a file-tier candidate whose content hash is claimed. So once binaries carry their hash, a file-tier component with the same bytes at another path would disappear.
- Today, every binary already claims its path through its occurrence, so only a copy at a path the binary tier does not report could be affected: a test-input directory, or a skipped directory.
- SDK: 104 file-tier components, **0** of whose hashes equal a hashless binary's.
- Corpus: `image-postgres16` has 117 file-tier components, **0** of whose hashes equal its one hashless ELF's. No other golden has a hashless binary.
- `file_tier_orphan_emit.rs`'s ELF fixtures are truncated (`\x7FELF…rest-of-elf`). The binary tier does not emit them, so they carry no hash and nothing changes there.

**Decision:** keep FR-011's hybrid rule unchanged.
- **Predicted effect:** 0 file-tier components removed on the SDK and the corpus.
- **Consequence:** in `orphan` mode, an identical copy of a reported binary at an unreported path is now counted as covered. This is the rule's stated intent (content already in the document is not listed twice).
- **Test:** pins the consequence on a synthetic copy under a test-input directory, so the behaviour is deliberate rather than incidental.

## R4. CMake's version-file names, measured

`measurements/cmake_probe.sh`, CMake 4.5.1, on a case-sensitive filesystem (the SDK's sparse image):

1. **Both spellings for one config:** CMake reads `FooConfig-version.cmake` (2.0), never `FooConfigVersion.cmake` (1.0). For `bar-config.cmake` it reads `bar-config-version.cmake` (4.0), never `bar-configVersion.cmake` (3.0). The `-version` form wins, and the other is not opened.
2. **Wrong case:** `QuxConfig-Version.cmake` is not read (`Qux_VERSION` empty). Names match exactly.
3. **An included version file** (`include(${CMAKE_CURRENT_LIST_DIR}/baz-version.cmake)` from `BazConfig.cmake`):
   - `Baz_VERSION` is **not** set;
   - `PACKAGE_VERSION` leaks into the caller as 5.0;
   - `find_package(Baz 5.0)` **fails**.

   CMake's version selection treats such a package as having no version file.

**Decisions.**
- `classify_name` accepts exactly the four suffixes, case-sensitive: `ConfigVersion.cmake`, `Config-version.cmake`, `-config-version.cmake`, `-configVersion.cmake`.
  - The stem is what precedes `Config` or `-config`, as today.
  - The walker's `wanted_metadata` uses `classify_name`, so it picks up the two new names with no other change.
- **FR-011:** when a directory holds both spellings for one config file stem (`<X>Version.cmake` and `<X>-version.cmake`, `<X>` being `FooConfig` or `foo-config`), only the `-version` file becomes a record, as CMake does. The rule is CMake's own and is not a silent pick. A test pins it with different versions in the two files.
- Spellings for two different config stems (`FooConfigVersion.cmake` beside `foo-config-version.cmake`) are two config files to CMake and stay two records, as today.

## R5. A version file the config includes (clarification: A)

**Rule (FR-012).** A config file (`targets::classify_config`: `<Name>Config.cmake`, `<name>-config.cmake`) that contains a top-level `include(<arg>)` whose single argument is exactly `${CMAKE_CURRENT_LIST_DIR}/<file>` (quoted or not) names an included version file, provided:
- `<file>` contains no `/`, `$` or `..`;
- its name ends `-version.cmake` or `Version.cmake` (exact case, the two suffixes CMake's own version files use);
- it exists in the config's directory, resolved inside the root (`location::resolve_in_root`).

Such a file is read by `read_record` exactly as a version file is (`cmake_version::parse`), named for the config's stem (`rocprofiler-systems`). The record carries the config's path in a new field.

- **No duplicate.** If the directory already holds one of the four names for that config, that file is the version CMake uses, and the included file is not read.
- **Restricted names.** Configs commonly `include("${CMAKE_CURRENT_LIST_DIR}/FooTargets.cmake")`. Restricting the name to the two version suffixes keeps those out, so a targets file never becomes a version record.

**Recording it (C261).** The record's component carries a new row, `waybill:cmake-version-included-by`: the root-relative path of the config that includes the file. It is present only on such records.
- **Why it is needed:** R4 measured that CMake's `find_package` never sees this version. A consumer must be able to tell a version CMake would select from one only the package's own files state.
- **No native slot:** no format has a field for where a version was read (Principle V audit as for C253). C55 stays `cmake-package-version`. Every site that matches it (spec 1710's R5 table) should treat this record as the versioned CMake package it is. A new C55 value would require auditing every such site again, and would mean the same thing to each.

**SDK:** `lib/cmake/rocprofiler-systems/rocprofiler-systems-config.cmake` line 12. Its version file's `set(PACKAGE_VERSION "1.7.0")` (line 13) is top-level and literal, so it parses.

## R6. Narrowing spec 1710's guard (FR-013)

**Measured.** `resolve.rs::has_version_file` tests whether any file name in the directory ends `version.cmake`, case-insensitively.

**Decision.** The guard asks instead whether **a CMake version record**, of any outcome, came from that directory. The records are already in hand (`Phase1.records`, including those whose version is computed or empty, and R5's included ones). That is the intended meaning, "a version is declared here but not usable", with no directory read.
- **Unchanged:** a computed or empty version (rdc's `set(PACKAGE_VERSION "")`) still guards.
- **Changed:** a CMake module such as `ROCMSetupVersion.cmake` no longer does.
- **SDK:** both module directories also hold a recognised version record, which `package_record` finds before the guard is consulted. Predicted change: 0.

## R7. SDK predictions (base `d26b5360`, `measurements/base.md`)

**Hashes.**
- File-level components with `file-sha256` and no hash entry: 1,868 → **0** in CycloneDX, SPDX 2.3 and SPDX 3 alike (1,668 `elf`, 109 `clang-offload-bundle`, 91 `llvm-bitcode`). All 1,868 digests are distinct.
- CycloneDX components with at least one hash: 928 of 3,982 (23.3%) → **2,796** of 3,984 (70.2%; the two new CMake records carry none).
- File-tier components: 104, unchanged (R3).
- Size: each added entry is one `{alg, content}` pair, about 130 to 160 bytes pretty-printed. Predicted growth +1% to +2% per format. The measurement is reported, not this estimate.

**CMake.**
- `mxDataGenerator`: a new record `pkg:generic/mxdatagenerator@0.1.0`. Its export set is header-only (`INTERFACE IMPORTED`, no `IMPORTED_LOCATION`), so no location attaches and no file edge is added.
- `rocprofiler-systems`: a new record `pkg:generic/rocprofiler-systems@1.7.0` with C261 = `lib/cmake/rocprofiler-systems/rocprofiler-systems-config.cmake`. Its one location `lib/librocprof-sys-user.so.1.7.0` attaches, and spec 1705 adds the file edge to it.
- Neither PURL exists in the base document under any mechanism, so there are **+2 components** in each format.
- **C225 `exported-targets`:**
  - `version-file-present` 6 → **5** (rdc's 5 remain: empty version);
  - `no-package-version` 6 → **5**;
  - `attached` 906 → **907**;
  - every other key unchanged.
- **C225 elsewhere:**
  - `cmake-version.read` 84 → **86**, `emitted` 75 → **77**;
  - `skipped` unchanged (both versions are literal);
  - `file-package-edges.added` 990 → **991**;
  - `embedded-paths` and `package-config` unchanged.

**Corpus.**
- `image-postgres16`: one ELF component gains one SHA-256 entry in all three formats; nothing else changes.
- The other 27 targets: byte-identical. No other golden has a hashless `file-sha256` component; the corpus cache holds no `.cmake` file.

**Committed baselines.** 217 files across 13 test suites contain 385 hashless file-level components that each gain one entry (`measurements/baselines-predicted.tsv`, per file and format). The other 68 baselines that mention `file-sha256` hold only static libraries or archives and are predicted byte-identical. No committed baseline holds a CMake version file under a new spelling, or an included one.

## R8. The CISA coverage check (FR-007, FR-008)

**Measured.**
- `cisa_2026_coverage_matrix.rs` runs each Appendix A recipe against a Cargo-lockfile scan and requires non-empty output. The element 12 and 13 recipes print the first hash found (`| head -1`), so they pass on any one hash.
- The fixture has no binary, so the matrix test cannot see #1904 whatever the recipe says.

**Decision.**
- **Appendix A recipes:** each prints `<with-hash> of <total> components carry a hash`, then the same share over `file-sha256` components (SDK before: 824 of 2,692), then by kind; nothing when the count is 0. The matrix test keeps its pass condition, and a reader running the recipe sees the share. Component kinds in the breakdown: CycloneDX `type`, SPDX 2.3 `primaryPackagePurpose`, SPDX 3 `software_primaryPurpose`.
- **The binding check:** new corpus invariant **I17**, "every component whose PURL carries `file-sha256` has exactly one SHA-256 hash, equal to it, in every format". It is evaluated on every corpus golden on every corpus run; `image-postgres16` is the target where it applies. The new integration test asserts the same over synthetic binaries.
- **Rows 12 and 13 state:**
  - the SDK share (measured after the change);
  - that file-level binaries, static libraries and archives carry their SHA-256;
  - that lockfile entries carry the digest the lockfile records;
  - that a package assembled from records (pkg-config, CMake) or a manifest declaration carries none, because no single artifact's bytes identify it.

## R9. Agent context

`.specify/scripts/bash/update-agent-context.sh` is not run. CLAUDE.md's entry is written by hand at close-out, as for specs 1692 to 1710.
