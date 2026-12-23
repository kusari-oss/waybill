# Research: Erlang and Elixir readers (spec 1997)

Main `9eac1c5`.

## R1. Erlang project directories (#1873; D1)

- `scan_fs/mod.rs` `tag_components_with_workspace_member` derives `waybill:workspace-member` from each source file with `workspace_root::derive_workspace_root`, whose result is the file's directory; `waybill:workspaces-detected` and a `--split` manifest's `source_dir` read the same values. An Erlang main module's source file is `<dir>/src/<name>.app.src`, so all three say `<dir>/src`.
- Spec 1698 recorded the right directory, for root selection only, as the internal `MANIFEST_DIR_KEY` (`erlang.rs`). Cargo sets that key too, so the tagger cannot prefer it without moving cargo's documents.
- **Decision:** `derive_workspace_root` maps a path of the shape `<dir>/src/<name>.app.src` to `<dir>` (the OTP layout; no other reader's source file has that shape).

## R2. mix lock edges (#1298; D2)

- `elixir.rs` `parse_hex_entry` reads the version, hashes and repo, and skips both bracketed lists (managers, deps); every lock entry is built with `depends: Vec::new()`.
- `mix.lock`'s sixth element (measured on Phoenix's lock) is `[{:name, "req", [hex: :name, repo: "hexpm", optional: bool]}, …]`.
- **Decision:** `parse_hex_entry` also returns the dependency list as `(name, optional)` pairs. The lock entry's `depends` holds each non-optional name, and each optional name the lock holds. The generic resolver then gives edges to the names present and C115 for a missing non-optional name (milestone 867). Scope propagation follows the new edges (spec 179's classifier).

## R3. rebar profile dependencies beside a lock (#1299 reframed; D3)

- `erlang.rs` Pass 3 skips the whole design tier for a directory with a `rebar.lock`. Its comment gives rebar3's real behaviour ("test/dev deps are NOT written to the default rebar.lock") as the reason, which is why they must come from `rebar.config`.
- `compute_main_module_depends` already names every `rebar.config` dependency, profile ones included; the edge to a profile dependency is lost only because no component is emitted for it.
- **Decision:** with a lock, Pass 3 emits each `DeclaredDep` whose `profile` is set and whose name the directory's lock lacks, through `build_design_tier_component` as without a lock.
- **The fixture** `tests/fixtures/scope_propagation/rebar/rebar.lock` locks a test-profile dependency, which rebar3 does not write (measured); that name is in the lock, so it is not re-emitted, and its test's lock-entry assertion stands.

## R4. Predictions' population

- **Suite:** Erlang tests asserting `workspace-member`, `workspaces-detected` or `--split` `source_dir` with `src` (`erlang`/`rebar` suites, `split_*`); mix tests with non-empty lock dependency lists (none committed: the fixtures' lists are `[]`); rebar trees with a lock and profile dependencies (`scope_propagation_ecosystems`). Listed at T004.
- **Corpus, quality, bench:** no Erlang or Elixir target in the corpus goldens (#1873) or the quality corpus; the bench's fixtures listed at T003.

## R5. Found at implement time: a transitive mix entry's scope (FR-004)

With the edges in, `lint_core` still read `required`. Every lock entry `mix.exs` does not declare was given `LifecycleScope::Runtime` (`elixir.rs`, `.unwrap_or(LifecycleScope::Runtime)`), and scope propagation is strictly additive: it never changes a scope a reader assigned (`resolve/scope_propagation.rs`). Its own run said `assigned nothing immune=4 seeded_from=1`. A transitive entry's scope is not in the lock, so it is now left unset; propagation then gives `lint_core` `development` (`waybill:lifecycle-scope-derivation = transitive`), and the runtime packages it reaches stay `required` (immune). A declared dependency keeps the scope `mix.exs` gives it.

## R6. Found at implement time: the split manifest's directory (FR-001)

A `--split` manifest's `source_dir` is not derived by `derive_workspace_root` but by `generate/split.rs` `subproject_dir`, which takes a manifest file's parent. The same OTP rule is applied there. `project_discovery` uses `subproject_dir` too, so an Erlang project's directory is the same in `--project-discovery` as in the three fields FR-001 names.
