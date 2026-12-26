# Predictions, written before the first full suite's result was read

Inference from the code and the census, not yet measured. Each is checked in `after.md`.

## Probe (`probe.py`, 19 trees)

As measured on the head while building (`head.txt` once final):
- Every tree gives its config's and lock's packages, with no `inputs-without-reader` row.
- `unknown-version` and `unparsable` give C255 `unsupported-lockfile-version` and `unreadable-entry`, and their imports become declarations with `declared in deno.json; deno.lock not read`.
- `v2-remote` and `v5-remote` give one `pkg:generic` per deno.land module version and one C341 `form-not-read` for `esm.sh/waybill-fixture-e@3.0.0`.
- `import-map-outside` gives C341 `form-not-read` for its `importMap`.

## The suite

- **Counting and listing tests:** they fail until updated (done before this run): `builtin.rs`'s 48, `cataloger_selection.rs`'s 48, 45 and 44, `cataloger_reachability.rs`'s module list, the finalize-order and pinned lists, spec 1703's `tags.tsv`, and the selection equivalence `-npm` = `-ecosystem:npm`, which becomes `-npm,-deno` = `-ecosystem:npm`.
- **Tests that used Deno as the example of an input with no reader** (`passed_over_inputs.rs`, `repo_report_ecosystems.rs`, `passed_over.rs` and `report/ecosystems.rs` unit tests): updated before this run to `configure.ac` (autotools), `pixi.toml` and `build.zig`, with a positive check that `deno` is now `supported`.
- **Saved baselines that list every cataloger that ran** (C256 `ran`): they fail, and change only by `deno` joining each list. That is checked by `check_c256.py`, copied from spec 1970. Expected in the files spec 1970 regenerated: `cataloger_selection`, `component_passes`, `joined_entry_passes`, `cataloger_pass_hooks`, `binary_tier_cataloger`, `file_tier_archive_catalogers`, `os_readers_on_trait`.
- **Walker log baselines** (`pre_join_passes/*.log.txt`): `registered_readers` rises by 1 and `"deno": 0` joins the dispatch counts, checked by `check_walker_logs.py`.
- **Nothing else fails.** No committed fixture outside these holds a Deno file, so no other document's components change.

## Quality corpus (18 targets) and public corpus

- No quality target and no public corpus target holds `deno.json`, `deno.jsonc` or `deno.lock` (to be confirmed by census before the PR). So every target is unchanged, its bands included, and no golden changes.
