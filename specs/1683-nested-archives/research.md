# Research: archives inside a scanned tree (spec 1683)

## Inputs

All measured on 2026-12-03. The SDK and the wheel were measured in CI only, never locally.

| Input | Identity |
|---|---|
| SDK tarball | `therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz` sha256 `efeb6b07211030d0dea0f89e15017fe269f80c8811e22b61799bfb32b0c8bc5a` (3,317,540,625 bytes) |
| ROCm devel wheel | `rocm_sdk_devel-10.1.0-py3-none-linux_x86_64.whl` from `https://stable.repo.amd.com/rocm/whl-next/`, sha256 `05ae5a21df8909c37e692dd74477ce58b083a740be8b3d857b43ab0808ef4a1a` (697,514,177 bytes) |
| Census | `kusari-sandbox/waybill-fixture-therock-sdk` `census-containers` run 47144434036, fixture commit `2509251`; `containers-sdk.json` sha256 `d2df0b8b8e02bc34bd0962587074ea8f59309241f403e297faec480fe0884832`, `containers-wheel.json` sha256 `4d2a8ad32193a36e24bcbaaa34c3ffd37040a6259efc7fb577de72881ee14fd6` |
| Probe | `measurements/containers.py` sha256 `48151e00fa7e0d30bd674d63672bbacb64fd4f8e3f437ad454661923e13f6842`, identical to the fixture repository's `census/containers.py`; `measurements/containers_join.py` |
| waybill scanned with | `bb8dc224` (main) |
| Corpus | `measurements/corpus/<target>.json`: the same probe, run locally over each public-corpus target's tree at its pinned commit (25 trees; the three `-no-generated-cabal` targets share their twin's tree) and over `postgres:16` at the pinned digest `sha256:4c9405bd…6bf56`, exported with `docker export` |

The probe classifies every regular file by magic and streams every container's members without extracting them. To find the cost of FR-001d, the workflow extracts the largest top-level tar three times with GNU tar.

## R1: What is in the trees (FR-001a, FR-001d)

| Tree | Files | Containers and compressed files by magic |
|---|---|---|
| SDK | 39,732 | 822 `ar` (excluded, #1534); 4 bzip2 single files, all under `tests/rocgdb/gdb/testsuite/gdb.arch/` (gdb test cores and a kernel module) |
| Devel wheel (unpacked) | 8 | 1 uncompressed tar: `rocm_sdk_devel/_devel.tar` |

**The SDK holds no tar, zip, 7z, gzip, xz or zstd file at all.** Every archive this feature would open on the motivating inputs is the wheel's one tar.

**`rocm_sdk_devel/_devel.tar`:**
- **Size:** 3,124,981,760 bytes on disk, 3,089,222,884 bytes of member data.
- **Members:**
  - 15,716 regular files and 3,388 symlinks;
  - no hard links, devices or FIFOs;
  - no absolute or `..` names;
  - no nested container (depth 1 only).
- **The members by class:**

| Class | Files | Bytes |
|---|---|---|
| `ar` (static libraries) | 650 | 2,032,544,874 |
| headers | 10,827 | 259,431,126 |
| ELF shared objects / executables | 10 / 5 | 198,751,136 / 4,249,336 |
| CMake package config / version files | 100 / 74 | 321,973 / 173,040 |
| pkg-config `.pc` | 43 | 16,329 |
| other | 4,007 | 593,735,070 |

- **Largest member:** 220,675,904 bytes.
- **Extraction cost (FR-001d), GNU tar on `ubuntu-24.04`, three runs:**
  - wall time 2.96 s, 2.83 s and 2.85 s (median 2.85 s);
  - peak RSS 4,028–4,064 KiB;
  - 3,089,487,092 bytes on disk;
  - 15,716 files.

**#1530's wheel:** the layout matches #1530's description: a wheel of a few Python files plus a 3.3 GB `_devel.tar`. The counts do not:

| | #1530 | Measured |
|---|---|---|
| Entries | 21,350 | 15,716 files + 3,388 symlinks; directories were not counted |
| Static libraries | 725 | 650 `ar` by magic |
| pkg-config files | 44 | 43 |
| CMake version files | 78 | 74 |

Whether #1530 measured another release or counted by name is not known (inference).

## R2: What waybill emits today, and the corpus prediction (FR-001b, FR-001c)

**Today (waybill `bb8dc224`):**

| Tree | Result |
|---|---|
| **Devel wheel** | 0 components. The one tar is not in the document, and nothing says it was skipped. Scan time 0.013–0.015 s (three runs). |
| **SDK** | 3,117 components. 758 of the 822 `ar` files are named by some component (`waybill:source-files` or an occurrence). The 4 bzip2 files are named by none. Scan time 33.8 s, 23.1 s and 22.6 s (median 23.1 s). |

**Discovery and the test-input rule.** Archive discovery uses the binary tier's walk (R2a below). So in a tree with no OS package database, a file under a test-input directory (`test`, `tests`, `unittests`, `Inputs`; #1524) is skipped, as a binary there is.
- **SDK:** the 4 bzip2 files are under `tests/`, so they are skipped, and the SDK document is predicted unchanged.
- **Accounting:** these archives are not added to C223's skipped-binaries count. They are counted in the FR-014 line instead, so documents whose test directories hold archives keep their C223.
- **Spec:** the Edge Cases section is amended to say so.

**Corpus (28 targets, 84 golden files):**

| Target | Archives by magic, outside skipped and OS-owned paths | Predicted change |
|---|---|---|
| `hpack-ogmios`, `hpack-ogmios-no-generated-cabal` | `clients/TypeScript/docs/ogmios-typedoc-theme.tar.gz`: a gzip tar of 32 css/js/png/hbs members | +1 archive component (role `Archive`, C10 `archive`, orphan reason `unowned-archive`), opened, so no C252. No member component is predicted, since no reader or binary magic matches those members. The `generic` composition record gains the archive's ref. 6 golden files. |
| `image-postgres16` | 453 gzip single files, all dpkg-owned (excluded); `var/log/apt/eipp.log.xz`, owned by no package | +1 archive component for the xz stream; C252 `[{compression: xz, format: stream, path: var/log/apt/eipp.log.xz, reason: unsupported-compression}]`; both `complete` `assemblies` records (142 and 3 refs) become `incomplete`, and the E1 annotation's `complete_ecosystems` loses them (R6). 3 golden files. |
| `rust-ripgrep` | 5 compressed single files (`bz2`, `gz`, `lz4`, `xz`, `zst`), all under `tests/data/` | none (test-input directory) |
| the other 23 targets | none | none: byte-identical |

**Correction (measured after the change, `measure-full` run 47159482493): the SDK prediction was wrong.** The SDK's four bzip2 files under `tests/` are not skipped. The test-input rule applies only outside an installed library's prefix, the SDK root is one (spec 1531's records), and binaries under `tests/` are scanned there too.

The branch therefore adds four archive components to the SDK document:
- each is test-scoped (C62 `test`, test-scope coverage `test-directory` 89 → 93);
- each appears in C252 as `unsupported-compression`;
- the cap turns one `complete` assemblies record (2 refs) into `incomplete`.

Every component from `main` is present and unchanged (SC-003), and CPE coverage's `unaddressable` rises by the same four. One count also moved that should not have: installed-library coverage's `embedded-paths.read` rose by four, because the archive components sat among the binary entries the resolver counts. Archive components are now added after that pass (`archives_do_not_move_other_coverage`, mutation M6).

**Correction for `hpack-ogmios` (corpus run 47165375771):** its tarball was already an anonymous file-tier component. The archive component replaces it, moving it from the file-tier composition group to its own `generic` group, and `waybill:graph-completeness-reason` gains `generic` (one more unreachable component). The predicted set of changed goldens held exactly (9 of 84). See `measurements/after.md`.

## R2a: Discovery shares the binary walk

**Decision:** `binary/discover.rs::discover_binaries` also returns archive candidates from the same walk and the same `is_supported_binary` read of the first bytes, extended to 1 KiB for the tar magic at offset 257. A candidate therefore obeys every exclusion a binary does:
- reader-claimed paths, for example Maven jars;
- OS-owned paths;
- `--exclude-path`;
- `.git`, `target`, `node_modules`, `.cargo`, `__pycache__`, `.venv`;
- the walk-depth limit of 16;
- test-input directories in a source tree.

**Still needed: an explicit exclusion for files another reader opens without claiming them.**
- **Helm:** the chart reader opens `charts/*.tgz` without claiming it (`package_db/helm.rs:623`). The predicate is exported and reused.
- **`.ipk`:** the reader's candidates are excluded through `ipk_file::is_ipk_candidate`, because an old-format ipk is a gzip tar.
- **`.rpm`:** needs no rule, because the RPM lead magic is none of the archive magics.

**Rejected: a second walk.** It would duplicate the exclusion logic, and the two walks would drift apart.

## R3: Which compressions are read (FR-007)

**Measured:** on the SDK, the devel wheel and all 28 corpus trees, no tar is compressed with anything but gzip (ogmios, 1 file). No xz, zstd, bzip2, lz4 or lzip stream holds a tar. The streams in those compressions are all single files:
- 4 bzip2 on the SDK, under `tests/`;
- 1 xz on postgres16, an apt log;
- 4 under ripgrep's `tests/data`.

**Decision: gzip only; no new dependency.**
- **gzip:** read through `flate2`, already in the tree.
- **The rest:** for xz, zstd, bzip2, lz4 and lzip, no measured case shows content the scan misses, so a decoder cannot be justified against the census (Principle I, FR-007). Each such stream outside the exclusions is reported `unsupported-compression` (Clarifications Q1).
- **Measured cost of that choice:** one corpus document, postgres16, gains a C252 entry for its apt log, and its `assemblies` claims drop to `incomplete` (R2).

**Recorded for later:**
- **zstd:** a pure-Rust decoder (`ruzstd`) would also unblock #1808 (69 zstd offload bundles and 543 zstd `.hip_fatbin` sections on the SDK, spec 1682 R1). If #1808 adds it, this feature's detection reads zstd too, at no extra cost.
- **xz:** `lzma-rs` is the pure-Rust candidate. The only measured benefit is postgres16's log.

## R4: The budget (FR-005, SC-001, SC-005)

**Measured maxima:** 3,089,222,884 member bytes and 19,104 members (15,716 files + 3,388 symlinks), both in the devel tar, which must be admitted by default (Clarifications Q3).

**Rule:** each default is the smallest power of two at least twice the measured maximum, so a release that doubles in size is still opened.

| Limit | Default | Measured maximum | Headroom |
|---|---|---|---|
| `--archive-max-bytes` | 8 GiB (8,589,934,592) | 3,089,222,884 | 2.78× |
| `--archive-max-members` | 65,536 | 19,104 | 3.43× |

**Scope:** the budget is scan-wide, archives are taken in path order, and an archive is abandoned whole when it would exceed what is left (data-model).

**Off switch:** `--archive-max-bytes 0` disables descent, because every tar is then reported `over-budget` and reporting stays on. A separate flag is not needed (spec Assumptions).

**Disk:** extraction is one archive at a time, so peak scratch use is that archive's bytes: about 3.09 GB on the devel wheel.

**SC-005, as ratios:**
- **Trees with no archive to open** (the SDK, the corpus but ogmios): scan time stays within the run-to-run spread of `base`. The SDK's three runs gave 22.6, 23.1 and 33.8 s; the first includes cold caches.
- **The devel wheel:**
  - **Bound, revised 2026-12-03 before its second measurement:** median scan time ≤ median(extraction) + median(SHA-256 of the archive) + median(scan of the extracted `_devel` tree as a directory) + the spread (max − min) of that directory scan's runs.
  - **Why it was revised:** the first bound left out the archive's own hash, which FR-002 requires. That omission was found when the first measurement exceeded it: 12.1 s against 8.1 s, run 47159475013. That run also kept the branch's scratch on the runner's root disk while the baseline extracted to `/mnt`. The second run puts both on the same disk and times the hash alone.
  - **Baseline:** every term is measured by the post-change task (T037) in the same run, three times each. No factor is chosen in advance: the tolerance is the run-to-run spread measured there.
  - **Extraction alone:** 2.85 s median with GNU tar (R1).
  - **The directory scan of the extracted tree:** not yet measured.

## R5: Nesting depth (FR-008)

**Measured:** no nested container on the SDK, the wheel or the corpus; the maximum depth is 1.

**Decision:** `--archive-max-depth` defaults to 3. That admits a tar holding a tar holding a tar. A `docker save` tarball is the known case: its layers are tars, and they can hold tars. That is reasoning from the format, not a measurement. Depth 4 and deeper is reported `nesting-depth`. The limit bounds recursion of sub-scans independently of the bytes budget.

## R6: What the formats say natively (FR-004, Principle V)

| Need | CycloneDX 1.6 | SPDX 2.3 | SPDX 3.0.1 | Decision |
|---|---|---|---|---|
| "This component is an archive" | component `type` has no archive value; `file` is closest | `primaryPackagePurpose: ARCHIVE` | `software_primaryPurpose: archive` | Native. A new `BinaryRole::Archive` through row A13. CycloneDX also carries C10 `archive`, so the A13 extractor can tell an archive `file` from an object `file`. |
| "The content of this part is not known" | `compositions[].aggregate` (`unknown`, `incomplete`) over `assemblies` | none. `filesAnalyzed` exists, but waybill emits `false` on every package (milestone 010), so it cannot single one out | `Relationship.completeness` exists, but it qualifies a relationship, and the spec forbids a containment edge (#1807) | Native in CycloneDX through spec 1677's coverage: a non-empty C252 caps every ecosystem's `assemblies` at `incomplete`. The E1 annotation carries the same decision to both SPDX formats. |
| Why each archive was not opened | none | none | none | C252, document scope. This is the only new row. Every archive in C252 also has its own component (FR-002); an archive past the depth limit gets one from its parent's sub-scan, which discovers it before `descend` declines it. |

**Why the cap applies to every ecosystem.** Spec 1677 says every non-root component is in exactly one record's `assemblies`, so a per-archive `unknown` record would break that. And the scan cannot tell which ecosystems an unopened archive holds. "At most `incomplete` for the content it may hold" (FR-004) therefore means every ecosystem. `dependencies` is untouched, because the listed components' edges are as known as before.

**What the cap does on the corpus:** see R2. On the measured trees it fires only where R3's decoder decision leaves an undecoded stream.

## R7: Extraction safety

**Decision:** members are written by waybill's own loop over `tar::Archive::entries()`, not by `Entry::unpack_in`.
- **Names:** `unpack_in` strips a leading `/` and writes `/etc/x` as `<dst>/etc/x`. The spec counts such a member as skipped (US3 AS2), and a hand-written path check makes the rule explicit and testable.
- **Path check:** after the `tar` crate's own name decoding (GNU long names, pax `path`), the name must be relative, contain no `..`, and have no root or prefix component. Otherwise it is skipped and counted `unsafe-name`.
- **Files:** opened with `create_new` under the validated path, so an existing path is never overwritten or followed. Bytes are copied through a counter that enforces the budget (R4).
- **Directories:** created as needed. Mode bits are not applied, and nothing is made executable; the readers only read.
- **Links:** symlink and hard-link members are deferred. After the last regular file is written, each is created if its target, joined to the link's directory and normalised lexically, stays inside the archive's subdirectory. Otherwise it is counted `link-outside`.
  - **Why deferring is safe:** no file is written after any link exists, so no write can pass through one.
  - **Why links are kept:** the devel wheel's tar holds 3,388 symlink members (R1), the usual `libfoo.so → libfoo.so.1` chains. Spec 1681's alias handling needs them to report each library once with its link names.
- **Devices, FIFOs:** not created; counted `special`.
- **Windows:** links are counted and not created, because creating one needs a privilege. On Windows a member reached only through a link is missing, and the counter says so.
- **Removal:** each archive's subdirectory is removed once its sub-scan is merged, and the scan's `TempDir` is removed on drop, success or error (FR-009, US3 AS3).

**Rejected:**
- **Streaming members to readers without extraction:** every reader takes a filesystem path, and many read siblings (a `.pc` file's directory, a CMake package's directory). A virtual filesystem would touch every reader.
- **Selective extraction** (only names or magics some reader wants): the devel tar's headers are 259 MB of 3.09 GB (R1), so skipping them saves 8%. And it would make SC-002 (equal to extraction) depend on a second copy of every reader's file rules.

## R8: Sub-scan and merge

**Decision:** each opened archive's extracted tree is scanned by `scan_fs::scan_path`, with the parent scan's flags. Three things differ:
- `scan_target_name` is `None` (the archive is not the subject);
- the exclusion set is empty (`--exclude-path` patterns are relative to the scan root and match the archive file itself; inside, there is nothing for them to match);
- the depth is one more.

Its result is merged into the parent's `ScanResult` before `scan_cmd` runs `deduplicate`.

**Why not a single walk:** waybill never writes into the scanned tree, so the members cannot appear under it. Making `scan_path` walk a second root would mean a second prefix at every path-normalisation site. There are 11 `normalize_sbom_path_relative` calls and 31 `strip_prefix(root…)` / `strip_prefix(rootfs…)` calls (counted 2026-12-03), and every reader that reads a sibling file would need checking.

**Path rewriting:**
- **Root-relative strings** `r` (every `source_file_paths` entry, alias paths, occurrence locations) become `<rel>!/<r>`.
- **Absolute paths** under the archive's scratch subdirectory `S` become `<root>/<rel>!/<P relative to S>`, so a later `strip_prefix(root)` gives the occurrence path.

**Merge table:** every `ScanResult` field (31 at `bb8dc22`) gets one rule. `merge.rs` matches the struct exhaustively, so a field added later does not compile until it is given a rule.

| Rule | Fields |
|---|---|
| **Append, paths rewritten** | `components`, `relationships`, `binary_test_inputs_skipped`, `go_toolchains_detected`; in `test_scope_inputs`, `declarations` and the OS-claim paths and inodes |
| **Parent only, inside `test_scope_inputs`** | `installed_tree` and `include_test_binaries`: they describe the scanned tree and the operator's flag, not a subtree |
| **Union, sorted** | `inventory_evidence`, `declared_root_anchors`, `non_runtime_declared_anchors` |
| **Sum** | `unresolved_declared_dep_count` |
| **Sum every number in a count object** | the count-object summaries: `installed_library_coverage`, `cmake_fetch_coverage`, `cmake_build_tree_coverage`, `cmake_find_coverage`, `git_submodule_coverage`, `python_owned_binaries`, `bundled_source_trees`, `declared_downloads`. A task checks each one's wire shape first, and a field that is not purely counts moves to the next row. |
| **Parent only** (describes the scan or its root, not a subtree) | `os_release_missing_fields`, `no_binary_scan_mode`, `helm_extraction_mode`, `scan_target_coord`, `go_cache_warming`, `go_workspace_mode`, `go_mod_why`, `go_transitive_coverage`, `go_transitive_fallback_count`, `cross_ecosystem_edges_report`, `pants_resolve_summary`, `haskell_parse_summary`, `gradle_scan_summary`, `divergence_records` |
| **New** | `archives`: the sub-scan's own not-opened list, with paths rewritten. |

A sub-scan value dropped under "parent only" is counted in the FR-014 line as `summaries_not_merged`, so the loss is visible.

**Verified (T023, against each row's documented wire in `docs/reference/sbom-format-mapping.md`):**
- **Pure count objects** (every leaf a number), summed:
  - `git-submodule-coverage`;
  - `declared-downloads`;
  - `cmake-fetch-coverage`;
  - `python-owned-binaries`;
  - `bundled-source-trees`.
- **Count objects whose keys can differ between scans**, summed when the key sets match:
  - `installed-library-coverage`: `exported-targets` and `embedded-paths` appear only when used;
  - `cmake-build-tree-coverage`.
- **Not purely counts:** `cmake-find-coverage` carries an `in-tree` list of names, and `paired.project` appears only when non-zero.
- **Fallback:** `sum_counts` refuses arrays and differing key sets. In those cases the parent's value is kept and counted in `summaries_not_merged`; a parent with no value takes the sub-scan's. No field had to move rows.
- **`os_release_missing_fields`:** dropped, not counted. A directory scan with no `/etc/os-release` always reports its fields missing, and a scan of the tree with the archive extracted would never read one below the root.
- **Path fields rewritten** (component paths):
  - `evidence.source_file_paths`;
  - `occurrences[].location`;
  - the legacy `waybill:source-files` annotation.
- **Not rewritten:** paths that a reader embeds inside other annotation values (for example C200's manifest names) stay relative to the archive's root. This is a known limit.

**The file tier.** It runs in `scan_cmd`, not in `scan_path`. The first after-measurement found 3 file-tier components (scripts) inside the devel tar that the archive scan missed: 179 components against the extracted directory's 182, run 47159475013. So each archive's sub-scan now also runs the file-tier walker, with the parent's mode and size limit, deduplicated against that archive's own components (`file_tier_sees_members`, mutation M5). The walker's statistics are not merged into the parent's.

**Known limit:** a binary inside the archive and a library outside it (or the reverse) do not resolve to each other under spec 1681's in-tree linkage. That would need the combined walk rejected above. The devel tar is a self-contained prefix (`lib/`, `include/`, `lib/cmake`, `lib/pkgconfig`; R1), so its own links resolve inside the sub-scan.

**Deduplication:** a member identical to a file elsewhere (US2 AS3) has the same purl and hash. `scan_cmd`'s `deduplicate` already folds such components, so it is one component with both paths. Two identical members in different archives fold the same way (spec Edge Cases).

## R9: Orphan reason of an archive component

An archive component has no package that owns it and no edge, so it is unreachable, and invariant I7 requires a reason. The binary-file branch of `orphan_reason.rs` would call it `unowned-binary`, which misnames it.

**Decision:** a new code, `unowned-archive`, in that branch, chosen by `BinaryRole::Archive`. The test-data rule is unchanged: an archive whose every path is under a test-data directory is `test-data-binary`, as a binary there is.

**Invariant I8 (found by the first corpus dispatch, run 47159487257).** The archive component has an empty version and nothing explained it. `hpack-ogmios` failed I8; on `image-postgres16` the same gap was hidden by an existing I8 declaration. An archive has no version to find (FR-011), so it now carries C197 `waybill:version-absence` = `by-construction`.

C197 is also on the orphan classifier's "already explained" list. On an archive it is exempted there: C197 explains the empty version, not why nothing reaches the archive, so an unreachable archive still takes `unowned-archive`.
