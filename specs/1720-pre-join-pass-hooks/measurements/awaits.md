# What each network step awaits (T001, FR-003)

Read at `9620aa56`. Files are under `waybill-cli/src/enrich/`. The scan command calls each step at the `scan_cmd.rs` line given.

| Step | Called at | Awaits | Spawns |
|---|---|---|---|
| deps.dev licences, initial | `scan_cmd.rs:4307` | `depsdev_source::enrich_components` (`depsdev_source.rs:830`) → `fetch_results` (`:911`, defined `:363`) → `JoinSet::join_next` (`:475`, batched; `:584`, per coordinate) | `set.spawn` of `fetch_chunk_batched` (`:472`) or `get_version` (`:573`) |
| ClearlyDefined | `scan_cmd.rs:4329` | `clearly_defined_source::enrich_components` (`clearly_defined_source.rs:187`) → `bulk_fetch` (`:231`, defined `:275`) → `join_next` (`:294`); then `per_coordinate_fetch` (`:237`, defined `:355`) → `join_next` (`:368`) | `set.spawn` of `post_definitions` (`:287`) and per-coordinate fetches (`:361`) |
| deps.dev graph | `scan_cmd.rs:4361` | `deps_dev_graph::enrich_dep_graph` (`deps_dev_graph.rs:69`) → `join_next` (`:148`) | `set.spawn` of `get_dependency_graph` (`:143`) |
| deps.dev licences, post-graph | `scan_cmd.rs:4431` | as the initial step | as the initial step |

**Conclusion.** Every step spawns its requests onto the runtime and awaits them concurrently. A synchronous pass would have to block on the runtime (`block_in_place` + `block_on`). That needs a multi-threaded runtime and panics under the current-thread runtime of `#[tokio::test]`, which is milestone 055's reason (`golang/go_mod_graph.rs:76–80`). So the async variant is needed (research R3).

**Offline, as read** (this corrects the spec's first wording):

| Step | Under `--offline` |
|---|---|
| deps.dev licences (both) | With the disk cache enabled, it serves what the cache holds and requests nothing (`depsdev_source.rs:889`, `:935`). With the cache disabled, it returns at once (`:842`). |
| ClearlyDefined | Returns at once with a DEBUG line (`clearly_defined_source.rs:191`). It serves nothing, not even from its caches. Its source is still built first, when enabled (`scan_cmd.rs:4328`), which opens its disk cache. |
| deps.dev graph | Returns at once (`deps_dev_graph.rs:75`). |
