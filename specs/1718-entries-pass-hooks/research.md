# Spec 1718 research

Each item: what was read or measured at `5d6bb9b0`, the decision, and the alternatives rejected. Line numbers are at `5d6bb9b0`.

## R1. The stage, re-derived

**Read:** `scan_fs/mod.rs` 821–979, inside `if read_package_db` (705). The 20 steps of spec 1717's inventory are all there, in the same order. The base production code is `5d6bb9b0`; this branch's earlier commits change only the spec.

**Decision:** 13 passes, in base order, then the summaries (clarification 2):

| # | Pass | Today's step | Reads | Writes | Declares |
|---|---|---|---|---|---|
| 1 | `binary-join` | `binary_tier` taken; `installed_tree` (from the tier's test inputs, else `binary::installed_tree` over the records); skipped-input INFO; `db_entries.extend`; archives taken | `BinaryTier`, `InstalledLibRecords`, `Root`, `ScanMode`, `OsClaims` | `Entries`, `BinaryStart`, `EmbeddedFindings`, `OwnedBinaries`, `Archives`, `ArchiveEntries`, `InstalledTree` | `binary` |
| 2 | `installed-lib-resolve` | `resolve(...)`, then the splice at `binary_start` | `Entries`, `BinaryStart`, `InstalledLibRecords`, `Root`, `OsClaims`, `EmbeddedFindings` | `Entries`, `InstalledLibCoverage`, `FileAttributions`, `TestDeclarations` | `installed-lib` |
| 3 | `library-identity` | `library_identity::reconcile(_, false)` | `Entries` | `Entries` | |
| 4 | `library-fingerprints` | `reconcile_fingerprints` | `Entries` | `Entries` | |
| 5 | `file-package-owners` | `file_package_owners`; coverage's containment field | `Entries`, `FileAttributions`, `InstalledLibCoverage` | `FileOwners`, `InstalledLibCoverage` | |
| 6 | `therock-join` | `therock::join::join` | `Entries`, `EmbeddedFindings`, `Root` | `Entries`, `TherockSysdepsOwners` | |
| 7 | `join-bundled` | `join_bundled` | `Entries`, `Root` | `Entries` | |
| 8 | `owned-binaries` | `binary::owned::attach` | `Entries`, `OwnedBinaries` | `Entries`, `PythonOwnedCoverage` | |
| 9 | `vendored-owners` | `vendored_owners`, and its INFO | `Entries`, `EmbeddedFindings`, `FileOwners`, `Root` | `Entries`, `FileOwners` | |
| 10 | `therock-sysdeps-owners` | the `or_insert` merge | `FileOwners`, `TherockSysdepsOwners` | `FileOwners` | |
| 11 | `contain-listed` | `contain_listed`, and its INFO | `Entries`, `FileOwners`, `Root` | `Entries` | |
| 12 | `licence-attach` | `licence_files::attach::attach`, merged into the coverage | `Entries`, `LicenceFiles`, `Root`, `LicenceCoverage` | `Entries`, `LicenceCoverage` | `licence_files` |
| 13 | `archive-entries` | `db_entries.extend(archive_entries)` | `Entries`, `ArchiveEntries` | `Entries` | |

**The summaries, after `run_passes`:** C228 (`bundled_source_trees`), `installed_library_coverage` (`.wire()`), `python_owned_binaries` (`.wire()`), `test_scope_inputs`, `inventory_evidence`.

**Alternatives:**
- One pass per helper with `binary-join` split into four (installed tree, log, extend, archives). Rejected: each piece reads the tier, and clarification 1 makes the tier's output join at one pass.
- `therock-sysdeps-owners` folded into `therock-join`. Rejected: it runs after `vendored-owners` today and writes `FileOwners`, which `vendored-owners` also writes. Folding it would move a write across another writer of the same resource, which is an order change.

## R2. The place

**Read:** `catalog/passes.rs`. `Place::{Entries, Components, Command}`. `FixedPoint::BinaryJoin.place()` is `Components` (line 71), and no list holds it. `PassState::PLACE` is a const per state type. Admission refuses an anchor naming a point that is not in the state's place, or not in the list.

**Decision:** a new `Place::JoinedEntries`, with state `JoinedEntryState` and list `JOINED_ENTRY_PASSES`, in `scan_fs/joined_entry_passes.rs`.
- `FixedPoint::BinaryJoin.place()` becomes `JoinedEntries`. The list starts `[Point(BinaryJoin), Pass(binary-join), …]`, and `binary-join` declares `after: [Point(BinaryJoin)]`. A pass listed before the point and declared `before: [BinaryJoin]` therefore runs on the readers' entries before any binary entry joins.
- `Place::Entries` stays `read_all`'s.

**Why:** a place is a state type. The two stages hold different types (`PackageDbEntry` against `ResolvedComponent`), different resources, and different inputs. One place per state type is the model parts 1 and 2a already use.

**Alternative:** a second state at `Place::Components`. Rejected: one place with two state types would let a components pass name `BinaryJoin` and be refused only because the point is missing from its list, an error that says nothing true about why.

## R3. Kept out: where it is wrong today

**Read:**
- `package_db/mod.rs:2694–2719`: the pilot computes `skip_go_binary` and `skip_binary_tier` from `no_binary_scan`, a second definition beside `FlagState`, which `scan_cmd.rs:3407` builds from the same flag.
- `build_pilot_registry` does not register them.
- `finalize_all`'s unregistered branch (`dispatch.rs:213–225`) records `Deselected` when `ctx.deselected` holds the id, and otherwise `Lost`.
- `finalize_unwalked` (`dispatch.rs:455`) registers every admitted, non-deselected cataloger. So `nix_closure` without `--nix-closure`, and the file tier under `--file-inventory=off`, **run** and return nothing: their status is `Ran`, and a consumer reads `NotProduced` already.
- Under `--no-package-db`, nothing is dispatched.

**So only the walked pilot is wrong, for `go_binary` and the binary tier.**

**There are two more encodings of the same flag** (found by `/speckit-analyze`):
- `CatalogContext.no_binary_scan` (`catalog/mod.rs:59`). Its one reader is the binary tier's finalize (`binary/mod.rs:394`), which passes it to `binary::read`.
- `binary::read`'s own `--no-binary-scan=all` early return, with its INFO line (`binary/mod.rs:512`). `read`'s one production caller is that finalize, which never runs under `all`, because the tier is not registered (spec 1699). So the return cannot run from a scan.

T001 confirms both with a full list of callers and readers.

**Decision:**
- `FlagState` (already `Copy`) is built once in `scan_cmd` (the selection block's construction, hoisted) and carried by `ScanRequest.flags` and `CatalogContext.flags`. **`CatalogContext.flags` replaces `CatalogContext.no_binary_scan`**, so the context never carries the flag twice.
- `binary::read` loses its mode parameter and its unreachable early return. If T001 finds another caller, the return stays and reads `kept_out_by` instead.
- `build_pilot_registry` skips a cataloger when `ctx.flags.kept_out_by(c).is_some()`. `skip_go_binary` and `skip_binary_tier` are removed.
- `finalize_all`'s unregistered branch gives `Deselected` (unchanged), then `KeptOut` when `kept_out_by` says so, else `Lost`.
- New `CatalogerStatus::KeptOut` maps to `(Readable, Nothing)`: the consumer finds no fact and reads `NotProduced`, and nothing is recorded.
- `ScanRequest::for_member` keeps the flags (`..*self`). The other construction sites (`report/mod.rs`, tests) use `FlagState::DEFAULT`. `ScanRequest.no_binary_scan` stays, because C153 reads it through `ScanResult.no_binary_scan_mode`; it is a document field, not a gate.

**Alternatives:**
- Not inserting a status at all, so `None` maps to `NotProduced`. Rejected: `None` already means "nothing was dispatched". An explicit variant keeps the cases apart (Principle IV).
- A `kept_out` set in the context beside `deselected`. Rejected: it would be a second list, which FR-001 forbids.

## R4. Which pass declares which cataloger

**Decision (clarification 1, B):** a cataloger's output enters the stage at one pass, and that pass alone declares it:
- `binary-join` declares `binary`;
- `installed-lib-resolve` declares `installed-lib` (the producer of `installed_lib::RECORDS`, `ReaderId::INSTALLED_LIB`);
- `licence-attach` declares `licence_files`.

Every other pass reads the state.
- `binary-join` reads the records for its `installed_tree` fallback, as the stage's state; the records join the entries at `installed-lib-resolve`.
- `therock-join` reads `therock`'s entries, which are already entries, and declares nothing (spec Assumptions).

**Behaviour on a missing input** (FR-005):
- `binary-join` takes the tier's default value, so the result is the same as an empty tier, which is what a deselected or kept-out tier is today.
- `installed-lib-resolve` resolves an empty record set.
- `licence-attach` attaches nothing.

Nothing else changes.

## R5. Can any step fail?

**Read:** none of the 13 returns a `Result`. Their return types are a struct, a tuple, an `Option` or a coverage value.

**Decision:** no pass is `may_fail`. A unit test asserts this, as spec 1717's did. `JoinedEntryState::Saved = ()`.

## R6. The summaries that move

**Read and decided** (FR-002 requires evidence that a moved summary reads nothing written in between):

| Summary | Today | Reads | Written by, at or before its old position | Moves? |
|---|---|---|---|---|
| C228 | right after the binary join | `EmbeddedFindings` | `binary-join` only; every later pass borrows it | after `run_passes`: equivalent |
| `installed_library_coverage` | after the TheRock join | `InstalledLibCoverage` | `installed-lib-resolve`, `file-package-owners`, both earlier | equivalent |
| `python_owned_binaries` | its own step | `PythonOwnedCoverage` | `owned-binaries` only | equivalent |
| `test_scope_inputs` | after licence attachment | `InstalledTree`, `TestDeclarations`, OS claims, `include_test_binaries` | `binary-join`, `installed-lib-resolve` | equivalent |
| `inventory_evidence` | after the archive entries | `Entries` | already last | no move |

The OS claims are borrowed by passes 1–2 and moved into `test_scope_inputs` at the end. Today they are moved at the same point, the stage's end.

## R7. What changes, predicted (SC-002)

This holds only after US1. Without it, `lost-claimer-no-binary-scan-all` would gain a `pass:binary-join` `input-unavailable` entry, because its binary tier is `Lost` today.

**Committed baselines:** 14 scans, 42 files (spec Context item 5). C255 is sorted when rendered (`failures.rs:57`), so the new entries sort after `maven`.

| Scans | Added C255 entries | C105 |
|---|---|---|
| `cataloger_pass_hooks/dedup-deselect-{opkg,ipk_file}` | `pass:binary-join` (`binary`, `input-deselected`), `pass:licence-attach` (`licence_files`, `input-deselected`) | unchanged: `input-deselected` adds no code |
| `os_readers_on_trait/*-after` (9), `binary_tier_cataloger/lost-claimer`, `lost-claimer-no-binary`, rpm format golden | the same two, as `input-unavailable` | `cataloger-input-unavailable: binary, go_binary, licence_files, maven, pass:binary-join, pass:licence-attach` |
| `binary_tier_cataloger/lost-claimer-no-binary-scan-all` | `pass:licence-attach` only | `…, maven, pass:licence-attach` |

**Assertion tests:**
- `cataloger_selection.rs::s1703_deselecting_a_producer_records_its_consumers_without_alarm` asserts C255 exactly for 9 deselections, and 8 change:
  - `-pip`: + `pass:binary-join`;
  - `-installed-lib`: + `pass:binary-join` and `pass:installed-lib-resolve`;
  - `-dpkg`, `-apk`, `-alpm`, `-opkg`, `-rpm`, `-ipk_file`: + `pass:binary-join` and `pass:licence-attach`;
  - `-git-submodule`: unchanged.
- The three `contains("cataloger-input-unavailable: binary, go_binary, licence_files, maven")` assertions (`binary_tier_cataloger.rs:677`, `os_readers_on_trait.rs:883`, `:974`) still hold: the pass names sort after `maven`.

**Corpus:** 0 changes. No corpus target deselects or loses a producer.

## R8. Order measurement

**Decision:** spec 1717's `swaps.py`, adapted: 12 adjacent pairs, one full suite each.
- A swap that admission refuses (the later pass reads a resource only the earlier one writes) panics in every scan. It is recorded as "forced by data", not as a dependency.
- The two entry-order dependencies (FR-008) are measured the same way: the splice replaced by an append, and `archive-entries` moved before `contain-listed`, one suite each.
  - **Prediction for the splice:** some test of spec 1531's tier-keeping fails.
  - **Prediction for the archives:** no committed tree shows it. If so, a test is built in which a record lists an archive's path, which `contain-listed` would contain if the archive entries joined first.
  - **The archives are measured at two earlier positions:** right after `binary-join` (joined with the binary entries, as the spec 1683 comment describes the alternative), and just before `contain-listed`.
  - *Measured (T016, `order_deps.md`):* the splice prediction held. The archive prediction **failed for the first position**: this spec's archive tree shows it (C225 counts the archive as a binary read), so no extra tree was built. The second position changes nothing.

## R9. Test trees

`tests/common/installed_lib.rs` and `tests/common/archives.rs` already build installed-library and archive trees. The new `tests/joined_entry_passes.rs` uses them to add the flag variants that no committed suite covers: `--no-binary-scan=all`, `--no-binary-scan=go`, `--catalogers=-binary`, `-licence_files`, `-installed-lib`, and `--no-package-db`. Baselines are saved at the base commit.

The stage's other passes are pinned already by committed baseline suites, which run in the full gate: `listed_binary_ownership` (spec 1714), `installed_tree_licences` (1713), `shipped_binaries_complete` (1709), `llvm_runtime_ownership` (1710), `file_tier_archive_catalogers` (1700) and `binary_tier_cataloger` (1699).
