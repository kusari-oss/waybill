# Baselines (T001–T004)

Main `9eac1c5`, debug build, macOS arm64, 2026-12-23.

- **T001:** the suite on main's tree. Spec 1996's gate ran on head `18780bab`, whose tree is main's apart from a mutation-results file under `specs/` that no test reads: `Summary [ 211.108s] 12041 tests run: 12041 passed (1 slow), 63 skipped`; names in `tests-base.txt`. Main's CI at `9eac1c5` is checked at T016.
- **T002:** `specify-time.md` is the probe on `$B`.
- **T003, census** (`waybill-cli/tests/fixtures/**` and the fixtures cache):
  - Erlang main modules in committed documents: `post_move_reader_fixes/erlang-{flat,umbrella,sub-with-loss,sub-with-loss-removed}.{cdx,spdx,spdx3}.json` (12 files);
  - `mix.lock` files with a non-empty dependency list: none (every committed lock lists `[]`); the fixtures cache holds no `mix.lock`, `rebar.lock` or `.app.src`;
  - a `rebar.lock` beside profile dependencies: `scope_propagation/rebar/` (which locks its test-profile dependency, a shape rebar3 does not write);
  - corpus goldens and quality targets: no Erlang or Elixir target (#1873's search; the 18 quality targets).
- **T004, tests:** `post_move_reader_fixes.rs` (the four Erlang cases); `scope_propagation_ecosystems.rs` 262 `mix_transitive_is_not_reached_because_the_reader_emits_no_edges` (asserts the gap; its lock lists `[]`) and the rebar case after it; `erlang_*`, `elixir_*` suites (`erlang_rebar_baseline`, `erlang_tier_fallbacks`, `erlang_edge_cases`, `erlang_source_discriminators`, `elixir_phoenix_baseline`, `elixir_tier_fallbacks`, `elixir_edge_cases`, `elixir_source_discriminators`).
