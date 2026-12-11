# Spec 1718 data model

## `CatalogerStatus` (catalog/inputs.rs), one variant added

| Status | When | `input_state` | Consumer reads | Recorded |
|---|---|---|---|---|
| `Ran` | registered, finalized, no loss | Readable, Nothing | `Present` or `NotProduced` | nothing |
| `Degraded` | ran without one of its own inputs | Readable, Unavailable | `Present` | `input-unavailable` |
| `DeselectedDegraded` | ran without a deselected input | Readable, Deselected | `Present` | `input-deselected` |
| `Lost` | failed, refused, or not registered for any other reason | Unavailable, Unavailable | `Unavailable` | `input-unavailable` |
| `Deselected` | the operator's `--catalogers` | Unavailable, Deselected | `Unavailable` | `input-deselected` |
| **`KeptOut`** (new) | not registered because `FlagState::kept_out_by` names it | **Readable, Nothing** | **`NotProduced`** | **nothing** |
| *(no status)* | nothing dispatched (`--no-package-db`) | Readable, Nothing | `NotProduced` | nothing |

**Precedence** in `finalize_all`'s unregistered branch: `Deselected`, then `KeptOut`, then `Lost`.

## `FlagState` (catalog/selection.rs), now carried

Its fields are unchanged. It is built once, in `scan_cmd::execute`, and travels in:
- `ScanRequest.flags`, kept by `for_member`;
- `scan_path_with`'s parameters;
- `CatalogContext.flags`.

`kept_out_by` is the only definition of "kept out". Removed:
- the pilot's `skip_go_binary` and `skip_binary_tier`;
- `CatalogContext.no_binary_scan`, replaced by `flags`;
- `binary::read`'s mode parameter and its unreachable `all` early return (research R3).

`ScanRequest.no_binary_scan` stays, for C153 only.

## `Place::JoinedEntries` and `JoinedEntryState` (scan_fs/joined_entry_passes.rs)

`PLACE = JoinedEntries`; `INPUTS = [BINARY_TIER, INSTALLED_LIB, LICENCE_FILES]`; `Saved = ()` (R5).

| Field | Resource | Type | In START |
|---|---|---|---|
| `entries` | `Entries` | `Vec<PackageDbEntry>` | yes |
| `binary_tier` | `BinaryTier` | `binary::TierResult`; `binary-join` takes it | yes |
| `installed_lib_records` | `InstalledLibRecords` | `installed_lib::Phase1`; `installed-lib-resolve` takes it | yes |
| `licence_files` | `LicenceFiles` | `Vec<LicenceFile>`; `licence-attach` takes it | yes |
| `root` | `Root` | `PathBuf` | yes |
| `scan_mode` | `ScanMode` | `ScanMode` | yes |
| `os_claimed_paths`, `os_claimed_inodes` (unix) | `OsClaims` | as today | yes |
| `licence_coverage` | `LicenceCoverage` | `licence_files::attach::Coverage`, Homebrew counts preset | yes |
| `binary_start` | `BinaryStart` | `usize` | no; `binary-join` |
| `embedded_findings` | `EmbeddedFindings` | `BTreeMap<String, EmbeddedPathFinding>` | no; `binary-join` |
| `owned_binaries` | `OwnedBinaries` | `Vec<owned::OwnedBinary>` | no; `binary-join` |
| `archives` | `Archives` | `ArchiveFindings`, its components taken | no; `binary-join` |
| `archive_entries` | `ArchiveEntries` | `Vec<PackageDbEntry>` | no; `binary-join` |
| `installed_tree` | `InstalledTree` | as `test_scope::Inputs.installed_tree` | no; `binary-join` |
| `binary_test_inputs_skipped` | `BinaryTestInputsSkipped` | as today; also a `ScanResult` field the archive descent reads | no; `binary-join` |
| `installed_lib_coverage` | `InstalledLibCoverage` | `Option<…Coverage>` | no; `installed-lib-resolve` |
| `file_attributions` | `FileAttributions` | as `resolved.file_attributions` | no; `installed-lib-resolve` |
| `test_declarations` | `TestDeclarations` | as `resolved.tests` | no; `installed-lib-resolve` |
| `file_owners` | `FileOwners` | as `file_package_owners`'s first value | no; `file-package-owners` |
| `therock_sysdeps_owners` | `TherockSysdepsOwners` | from `therock::join::Outcome` | no; `therock-join` |
| `python_owned_coverage` | `PythonOwnedCoverage` | `Option<…>` | no; `owned-binaries` |
| `statuses` | (not a resource) | `BTreeMap<CatalogerId, CatalogerStatus>`, read by `status()` | — |

**The three declared inputs** (`binary_tier`, `installed_lib_records`, `licence_files`) arrive as `read_all` gives them today, with `unwrap_or_default`. Each declaring pass builds its `Input` from the status with `input_state`: `Unavailable` when the rule says so, and otherwise `Present` (empty when the cataloger produced nothing).
- An empty `Present` behaves exactly as `NotProduced` would, so `read_all`'s types do not change. This differs from spec 1717, which made `pants_go`'s value an `Option` because `enrich` had to tell the two apart to stop its walk.
- On `Unavailable` the pass uses the empty value (R4).

**New `Resource` variants (18; the plan said 17 before `BinaryTestInputsSkipped` was given its own, analyze finding L1):** `BinaryTier`, `InstalledLibRecords`, `LicenceFiles`, `OsClaims`, `LicenceCoverage`, `BinaryStart`, `EmbeddedFindings`, `OwnedBinaries`, `Archives`, `ArchiveEntries`, `InstalledTree`, `BinaryTestInputsSkipped`, `InstalledLibCoverage`, `FileAttributions`, `TestDeclarations`, `FileOwners`, `TherockSysdepsOwners`, `PythonOwnedCoverage`. `Entries`, `Root` and `ScanMode` are shared with the other places.

## `FixedPoint::BinaryJoin`

`place()` becomes `JoinedEntries`. `JOINED_ENTRY_PASSES` holds it first, and `binary-join` is anchored after it (R2).

## Stage summaries (not passes)

These are computed after `run_passes` from the state's final fields, in the outer function (R6): `bundled_source_trees` (C228), `installed_library_coverage`, `python_owned_binaries`, `test_scope_inputs`, `inventory_evidence`.
