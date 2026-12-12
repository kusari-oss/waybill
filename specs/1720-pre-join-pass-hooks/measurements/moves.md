# The network passes' bodies against their base lines (T016, research R6)

`moves.py` takes the four network steps' lines from `9620aa56`'s `scan_cmd.rs` and applies a fixed set of renames, from `execute`'s locals to the state's fields, outside string literals. It drops comments and the `target: "waybill::cli::scan_cmd"` the moved log calls gained, then compares token streams with each pass's body in `cli/pre_join_passes.rs`. Its output is saved in `moves.txt`.

| Pass | Base lines | Differences |
|---|---|---|
| `deps-dev-licences` | 4305–4319 | 0 |
| `clearly-defined` | 4327–4340 | 0 |
| `deps-dev-graph` | 4352–4371 | 17 tokens: `s.graph_added = s.components.len().saturating_sub(pre_graph_count);` |
| `deps-dev-licences-post-graph` | 4428–4445 | 0 |

**The one difference.** The base computed `graph_added` at line 4385, after the graph block, and lines 4372–4384 between them are comments. The pass computes the same value at its own end and writes it to the state for the post-graph pass, so the value is unchanged.

**First run's artefact.** The renames first rewrote `components` inside a log message ("deps.dev added licenses to components"), which showed as 2 spurious tokens in three passes. The script now leaves string literals alone.

**What this does not check.** The functions the passes call are unchanged files. The mock-server tests (`s1720_the_network_passes_ask_as_the_defaults_say` and the two after it) check that each pass asks exactly when the base conditions say.
