# Inputs and outputs (FR-001)

Read at `890c212`, in `waybill-cli/src/cli/scan_cmd.rs` (line numbers at that commit) and `scan_fs/{file_tier,archive}/`.

## The file tier

It is called at two sites. Both call `file_tier::walker::walk_file_tier(dir, &WalkerConfig)`, which returns `(Vec<FileTierEntry>, WalkerStats)` and no `Result`.

| Input | Scan site (6057–6128) | Member site (rescan closure, 4073–4115) |
|---|---|---|
| Mode | `FileInventoryMode::parse(&args.file_inventory)`, combined with `args.file_inventory_source_shapes.take()`; an unknown mode or a stray restriction is an error (6018–6051) | `parse(&args.file_inventory).filter(≠ Off)`; an unknown mode is `None` (no file tier) |
| Root excluded | `--exclude-path` matches the canonical root with its leading `/` stripped: skip, one INFO line | not checked |
| Exclusion globs | `content_shape::build_orphan_exclusion_globs()` | the same |
| De-duplication index | `Full`: empty; otherwise `DedupeIndex::build(&components).with_claimed_paths(&binary_test_inputs_skipped)`, over the post-pass components | the same, over the member's `result.components` and `result.binary_test_inputs_skipped`, straight from `scan_path` |
| Restriction | `Some(restriction.as_ref())` under `SourceTree` | `Some(args.file_inventory_source_shapes.as_ref())` under `SourceTree` |
| `size_limit_bytes` | `args.file_inventory_size_limit` | the same |
| `exclude_set` | the scan's `--exclude-path` set | empty |
| `skip_build_dirs` | `args.image.is_none()` | the same |

| Output | Scan site | Member site |
|---|---|---|
| Components | appended to `components` (`into_resolved_component`) | appended to the member's `result.components`; `merge` rewrites paths to `<archive>!/…` |
| `WalkerStats` | `file_inventory_stats` → `ScanArtifacts.file_inventory_stats` → C93 (oversize), C94 (special), C95 (unreadable), C168 (build directories) | discarded (`_stats`) |
| Log | one INFO "file-tier walker complete" | none |

Rows that read the mode, not the tier: C97 `waybill:file-inventory-mode` (`full` only) and C156 `waybill:file-inventory-source-shapes-active` (`source-tree` only). Both are built from `file_inventory_mode` at 6591–6625. C91 `waybill:component-tier = file` is on each file-tier component. C223 (the skipped test inputs) is an input to the index, not an output.

**Environment variables**: none are read in `scan_fs/file_tier/` (searched for `env::var`, `var_os`).

## The archive descent

| Input | Where from |
|---|---|
| The archives | `scan_result.archives.candidates`, which `scan_path` takes from the binary tier's internal fact `binary::ARCHIVES` (spec 1699) |
| Budget | `--archive-max-bytes`, `--archive-max-members`, `--archive-max-depth` (4052–4056) |
| Root | `root_path` |
| Rescan | a closure: `scan_path` with the scan's 13 arguments, except `scan_target_name: None` and an empty exclusion set; then the member's file tier |
| Scratch | `tempfile::Builder::new().prefix("waybill-archives-").tempdir()`, so `TMPDIR` |

| Output | Where to |
|---|---|
| Merged member results | the scan's `ScanResult`, by spec 1683's per-field rules (`archive::merge`) |
| Archives not opened | `archives.not_opened` → C252 `waybill:archives-not-opened` (4163) |
| Counters | the INFO line "archives (spec 1683)" |

**Environment variables**: none are read in `scan_fs/archive/`. `TMPDIR` is read implicitly by `tempfile`.

## Callers

`scan_path`, `walk_file_tier` and `archive::descend` are each called from `scan_cmd.rs` only, outside tests: `scan_path` at 4031 and 4076, `walk_file_tier` at 4112 and 6113, `descend` at 4117. `repo report` (`report/mod.rs`) calls `package_db::read_all` and runs neither part; its output on `tar-members` is a baseline. `--split` runs after both, on the merged and file-tier-extended components (`emit_split` at 6688).
