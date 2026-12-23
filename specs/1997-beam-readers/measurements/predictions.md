# Predictions (T005), written before any source change

| Test or document | Predicted |
|---|---|
| `post_move_reader_fixes/erlang-*` (12 files) and their tests | `workspace-member` and `workspaces-detected` lose the `/src` (`apps/one/src` → `apps/one`, `src` → `.`); regenerated, each line checked |
| Erlang suites asserting `workspace-member`/`workspaces-detected`/`source_dir` with `src` | fail where they assert it; updated |
| `scope_propagation_ecosystems` mix case | unchanged by the code (its lock lists `[]`); its fixture gains the dependency list a real lock carries (`devtool` → `devtool_core`) and the test asserts the edge and the propagated scope |
| `scope_propagation_ecosystems` rebar case | unchanged: its test-profile dependency is in its lock, so it is not re-emitted |
| Elixir suites with `[]` lock lists | unchanged |
| every other test | unchanged |

**Corpus, quality, bench:** unchanged (no Erlang or Elixir input).

## Result (T010)

Full suite with all three stories: `Summary [ 153.411s] 12047 tests run: 12045 passed, 2 failed, 63 skipped`.

- **Predicted, seen:** `post_move_reader_fixes::tree_erlang_umbrella` and `tree_erlang_sub_with_loss`, which also writes `erlang-sub-with-loss-removed`. Regenerated with `WAYBILL_UPDATE_POST_MOVE_BASELINE` for those two tests (9 files). Every changed line is a project directory losing `/src` (`apps/one/src` → `apps/one`, `sub/erl/src` → `sub/erl`) in `waybill:workspace-member` and `waybill:workspaces-detected`, all three formats. `erlang-flat` is unchanged: its descriptor is not under `src/`.
- **The mix fixture:** `scope_propagation/mix/mix.lock` gained `devtool`'s dependency list; the test now asserts the edge and `development`/`transitive` on `devtool_core`.
- **Found at implement time (research R5, R6):** a transitive mix entry's `Runtime` scope blocked propagation and is now unset; the `--split` manifest's directory comes from `split::subproject_dir`, which got the same OTP rule.
