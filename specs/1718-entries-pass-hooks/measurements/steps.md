# Spec 1718 T001: the entries stage at `5d6bb9b0`

`waybill-cli/src/scan_fs/mod.rs`, inside `if read_package_db` (line 705). The stage runs from the binary tier's join (line 821) to `inventory_evidence` (line 979). The searches behind this file were saved whole and read as counts (scratch files `no_binary_scan.txt`, 33 lines; `binary_scan_mode.txt`, 28; `binary_read_calls.txt`, 8; `binary_read_paths.txt`, 7).

## Steps, and what each becomes

| Lines | Step | Reads | Writes | Becomes |
|---|---|---|---|---|
| 807 | `cataloger_statuses` taken from `scan_result` | | `cataloger_statuses` | state `statuses`, before the stage |
| 812 | `pants_go_build_files` taken | | | components stage (spec 1717) |
| 813–820 | `db_entries`, OS claims, `installed_lib_records`, `licence_files`, Homebrew counts taken from `scan_result` | | locals | state `START` fields |
| 821 | `binary_start = db_entries.len()` | `Entries` | `BinaryStart` | `binary-join` |
| 827 | `binary_tier = scan_result.binary_tier` | | | `binary-join` (`BinaryTier`) |
| 828–842 | `installed_tree`: the tier's test-inputs outcome, else `binary::installed_tree(scan_mode, &records, root, &claims)` | `BinaryTier`, `InstalledLibRecords`, `ScanMode`, `Root`, `OsClaims` | `InstalledTree` | `binary-join` |
| 843–845 | `binary_test_inputs_skipped = outcome.skipped` | `BinaryTier` | `binary_test_inputs_skipped` (a `ScanResult` field, also read by the archive descent at line 417) | `binary-join`, under `InstalledTree`'s write (data model, L1) |
| 846–847 | `embedded_findings`, `owned_binaries` taken | `BinaryTier` | `EmbeddedFindings`, `OwnedBinaries` | `binary-join` |
| 848 | `db_entries.extend(binary_tier.entries)` | `BinaryTier` | `Entries` | `binary-join` |
| 849–850 | `archives = binary_tier.archives`; `archive_entries = take(&mut archives.components)` | `BinaryTier` | `Archives`, `ArchiveEntries` | `binary-join` |
| 852–861 | C228 `bundled_source_trees` | `EmbeddedFindings` | `bundled_source_trees` | **summary**, after the passes |
| 862–868 | INFO "skipped binaries under test-input directories" | `binary_test_inputs_skipped` | | `binary-join` (same text, same condition) |
| 874–880 | `OsClaims` borrowed | `OsClaims` | | (borrow) |
| 881–887 | `installed_lib::resolve::resolve(records, root, &claims, &db_entries[binary_start..], &embedded_findings)` | `InstalledLibRecords` (by value), `Root`, `OsClaims`, `Entries`, `BinaryStart`, `EmbeddedFindings` | `resolved` | `installed-lib-resolve` |
| 888 | `coverage = resolved.coverage` | | `InstalledLibCoverage` | `installed-lib-resolve` |
| 889 | `db_entries.splice(binary_start..binary_start, resolved.entries)` | `BinaryStart` | `Entries` | `installed-lib-resolve` |
| 892 | `library_identity::reconcile(&mut db_entries, false)` | `Entries` | `Entries` | `library-identity` |
| 895 | `library_identity::reconcile_fingerprints(&mut db_entries)` | `Entries` | `Entries` | `library-fingerprints` |
| 900–904 | `file_package_owners(&db_entries, &resolved.file_attributions)`; `coverage.file_package_containment = …` | `Entries`, `FileAttributions`, `InstalledLibCoverage` | `FileOwners`, `InstalledLibCoverage` | `file-package-owners` |
| 907 | `therock::join::join(&mut db_entries, &embedded_findings, root)` | `Entries`, `EmbeddedFindings`, `Root` | `Entries`, `therock` (`TherockSysdepsOwners`) | `therock-join` |
| 908 | `installed_library_coverage = coverage.map(wire)` | `InstalledLibCoverage` | `installed_library_coverage` | **summary** |
| 911 | `join_bundled(&mut db_entries, root)` | `Entries`, `Root` | `Entries` | `join-bundled` |
| 914–915 | `python_owned_binaries = owned::attach(&mut db_entries, &owned_binaries).map(wire)` | `Entries`, `OwnedBinaries` | `Entries`, `PythonOwnedCoverage` | `owned-binaries`; the `.map(wire)` is a **summary** |
| 919–934 | `vendored_owners(&mut db_entries, &embedded_findings, &mut file_owners, root)`, and its INFO | `Entries`, `EmbeddedFindings`, `FileOwners`, `Root` | `Entries`, `FileOwners` | `vendored-owners` |
| 937–939 | `for (key, owners) in therock.sysdeps_owners { file_owners.entry(key).or_insert(owners) }` | `TherockSysdepsOwners`, `FileOwners` | `FileOwners` | `therock-sysdeps-owners` |
| 944–955 | `contain_listed(&mut db_entries, &file_owners, root)`, and its INFO | `Entries`, `FileOwners`, `Root` | `Entries` | `contain-listed` |
| 960 | `licence_coverage.merge(licence_files::attach::attach(&mut db_entries, licence_files, root))` | `Entries`, `LicenceFiles` (by value), `Root`, `LicenceCoverage` | `Entries`, `LicenceCoverage` | `licence-attach` |
| 961–968 | `test_scope_inputs = Inputs { installed_tree, declarations: resolved.tests, os claims, include_test_binaries }` | `InstalledTree`, `TestDeclarations`, `OsClaims` (moved) | `test_scope_inputs` | **summary** |
| 972 | `db_entries.extend(archive_entries)` | `ArchiveEntries` | `Entries` | `archive-entries` |
| 979 | `inventory_evidence(&db_entries)` | `Entries` | `inventory_evidence` | **summary** (already last) |

**R1 holds:** 13 passes and 5 summaries. The `.map(wire)` on owned binaries is a summary, which R1 already listed as `python_owned_binaries`.

**One correction to R1:** `binary_test_inputs_skipped` is a `ScanResult` field, which the archive descent reads, not only the INFO line's input. It is written by `binary-join` and carried out of the state like the summaries. The data model's "part of `InstalledTree`'s write" stands, but the field must be returned.

## Summaries that move (R6, FR-002)

| Summary | Old position | Passes between old and new | Why none writes what it reads |
|---|---|---|---|
| C228 | after line 850 | 2–13 | Every later step takes `&embedded_findings` (lines 886, 907, 922); none takes `&mut` or moves it. |
| `installed_library_coverage` | line 908 | 7–13 | `coverage` is written at 888 and 903, before the old position; nothing after names it. |
| `python_owned_binaries` | line 915, in `owned::attach(…).map(wire)` | 9–13 | `attach` returns its coverage once; nothing after names it. |
| `test_scope_inputs` | line 961, after licence attachment | 13 (`archive-entries`) | `archive-entries` reads `ArchiveEntries` and writes `Entries`; the summary reads `InstalledTree`, `TestDeclarations` and the OS claims. |
| `inventory_evidence` | line 979 | none | already last |

## Can any step fail? (R5)

None returns a `Result`:

| Helper | Returns |
|---|---|
| `resolve` | `Resolved` |
| `reconcile`, `reconcile_fingerprints` | values, unused |
| `file_package_owners` | a tuple |
| `therock::join::join` | `Option<Outcome>` |
| `join_bundled` | `()` and an INFO line |
| `owned::attach` | `Option<…Coverage>` |
| `vendored_owners` | `VendoredCoverage` |
| `contain_listed` | `ContainCoverage` |
| `licence_files::attach::attach` | `Coverage` |

**No pass is `may_fail`.**

## Every encoding of `--no-binary-scan` (R3, I1)

| Site | What it is | Decision |
|---|---|---|
| `cli/scan_cmd.rs:2250` | the argument | stays |
| `cli/scan_cmd.rs:3408–3409` | `FlagState` for the selection | becomes `FlagState::new`, hoisted |
| `cli/scan_cmd.rs:4058` | the C153 annotation | stays: a document field |
| `cli/scan_cmd.rs:4148` | `ScanRequest.no_binary_scan` | stays (C153 through `ScanResult.no_binary_scan_mode`); `flags` is added beside it |
| `scan_fs/mod.rs:342, 387, 460–467, 747, 1873` | `ScanRequest`, `scan_path(_with)`, the `CatalogContext` built in `scan_path_with`, and `ScanResult.no_binary_scan_mode` | the context gets `flags` instead; the result field stays |
| `catalog/mod.rs:59` | `CatalogContext.no_binary_scan` | **replaced by `flags`** |
| `package_db/mod.rs:1738–1843` | `read_all_with` destructures it and passes it to the pilot | `ctx.flags` |
| `package_db/mod.rs:2684–2719` | the pilot's `skip_go_binary`, `skip_binary_tier` | **removed**; `kept_out_by` |
| `package_db/mod.rs:2329` | `DbScanResult.no_binary_scan_mode` | follows the context's value; checked at T005 |
| `binary/mod.rs:394` | the tier's finalize passes `ctx.no_binary_scan` to `read` | the parameter goes |
| `binary/mod.rs:512` | `read`'s `all` early return and INFO | **removed** |

**`binary::read`'s callers:** the tier's finalize (line 387), and five unit tests (lines 2162–2274), all passing `None`. The finalize runs only for a registered tier, and the tier is not registered under `all` (spec 1699). So the early return cannot run from a scan, and nothing has ever seen its INFO line. The other test contexts that set the flag (`package_db/mod.rs:2985–4546`, `dispatch.rs:545`, `catalog/mod.rs:136`, `report/mod.rs:88`, `scan_cmd.rs:9621`) move to `flags`.

## Which committed suite exercises what (FR-012)

| Pass or case | Committed suite and tree |
|---|---|
| TheRock (`therock-join`, `therock-sysdeps-owners`) | `rocm_versions_graph.rs` (spec 1705, `WAYBILL_UPDATE_ROCM_VERSIONS_GRAPH`); `listed_binary_ownership.rs` US4 (sysdeps) |
| Python-owned binaries (`owned-binaries`) | `binary_tier_cataloger.rs` `python-record-owned` |
| Installed libraries (`installed-lib-resolve`, `file-package-owners`, `contain-listed`) | `binary_tier_cataloger.rs` `installed-c-library`; `listed_binary_ownership.rs` |
| Vendored trees (`vendored-owners`) | `listed_binary_ownership.rs` US3 |
| Bundled trees (`join-bundled`) | `rocm_versions_graph.rs` (spec 1705 US4) |
| Licences (`licence-attach`) | `installed_tree_licences.rs` (spec 1713) |
| Archives (`archive-entries`) | `binary_tier_cataloger.rs` `tar-with-binary`; `file_tier_archive_catalogers.rs` |
| Identity reconciliation (`library-identity`, `library-fingerprints`) | `library_identity.rs` (spec 1645) and `bundled_fingerprints.rs` (spec 1685), to be confirmed by T017 |
| Claims-producer deselections | `cataloger_pass_hooks.rs` `dedup-deselect-{opkg,ipk_file}` |
| `--no-binary-scan=go`, `=all` | `binary_tier_cataloger.rs` `no-binary-scan-{go,all}` |

T017's removal mutations check each row.
