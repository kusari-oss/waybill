# Data model

All of this is in process for one scan. None of it is serialised, except where a row already exists.

## Phase

`enum Phase { Tree, Resolved }`. A cataloger's `phase()` defaults to `Tree`.

- **Tree**: finalized by `read_all`'s dispatcher, inside `scan_path`, after the shared walk. This is every cataloger before this spec.
- **Resolved**: finalized by `dispatch::run_resolved`, with `ctx.resolved` set. It runs at two points: after the scan command's passes, and after each archive member's `scan_path`.

A cataloger listed in the other phase's list is rejected (C255 `registration-failed`).

## ResolvedSet

| Field | Meaning |
|---|---|
| `components: &[ResolvedComponent]` | the components in hand at the run's point |
| `accounted: &[PathBuf]` | paths accounted for without a component: the binary tier's skipped test inputs (C223) |

`ResolvedSet::EMPTY` is used in the tree phase.

## FileTierOptions

Built once per scan from `--file-inventory`, `--file-inventory-source-shapes`, `--file-inventory-size-limit` and `--image`. It is validated when built; an invalid pair is an error (R7).

| Field | Meaning |
|---|---|
| `mode: FileInventoryMode` | `Off`, `Orphan`, `Full`, or `SourceTree { restriction }` |
| `size_limit_bytes: u64` | the walker's size cap |
| `skip_build_dirs: bool` | `true` for directory scans and `false` for an image rootfs (#934) |

## ScanRequest

`scan_path`'s 13 arguments as named fields, plus `budget: archive::Budget` and `file_tier: FileTierOptions`.

`for_member(&self) -> ScanRequest` returns a copy with `scan_target_name: None` and `exclude_set` empty. These are the only two member differences (research R3).

## Facts

| Fact | Producer | Kind | Taken by |
|---|---|---|---|
| `file_tier::WALKER_STATS` (`WalkerStats`) | `FileTierCataloger` | internal | the scan site, into `ScanArtifacts.file_inventory_stats`. The member site takes it and drops it (D3) |
| `binary::ARCHIVES` (spec 1699, unchanged) | `BinaryTierCataloger` | internal | `scan_path`, into `ScanResult.archives`, where `scan_fs::scan` reads it for the descent |

## Failures

A resolved-phase run returns `CatalogOutputs` with its failures. They are appended to the failure list of the result they belong to (the scan's, or the member's), before anything reads that list for a document or an exit status.
