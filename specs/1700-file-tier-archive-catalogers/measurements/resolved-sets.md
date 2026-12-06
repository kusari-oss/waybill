# What each file-tier site de-duplicates against (FR-004)

## Scan site

`walk_file_tier(&root_path, …)` at `scan_cmd.rs` 6113 builds its index from `components` as they stand at 6087. That is after every pass from the `ScanResult` destructure (4140) to there, including:
- the twin merge (5375);
- the propagation of non-runtime scope, which seeds from `select_root` at 5632 (5719);
- declarations (5964).

It runs before the CI- and test-scope passes (6145, 6146). The components include every archive member's components, merged by `descend`, with occurrence paths (`<archive>!/…`).

## Member site

`walk_file_tier(dir, …)` at 4112 builds its index from the member's `result.components` exactly as `scan_path` returned them, before `merge` and before any of the scan command's passes. `dir` is the archive's scratch directory.

## D6 holds, and cannot be removed

`level` deletes each archive's scratch directory (`archive/mod.rs` 229, 236, 264) before the next archive, and so long before the scan site. The member's file tier can run only inside the descent, against what the member's scan found: the scan site has no directory to walk and no member component with a scratch path to match. So the file tier has two points, and research R2's decision holds: one cataloger in a resolved phase, run at both points, each with the set in hand there.

On `tar-members-orphan` (baseline): the member's index holds the member's binary (`bin/waybill-fixture-inner`, reported by the binary tier), so the member's walk reports only the script `waybill-fixture-inner-run`. Test `an_archive_members_file_tier_runs_against_the_members_own_components` pins this, with a control (`off`).

**Stop condition (T006)**: research R2 confirmed. **Not stopped.**
