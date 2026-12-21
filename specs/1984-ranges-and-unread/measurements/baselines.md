# Test baselines and pinned tests (spec 1984)

## US1 checkpoint (2026-12-21)

The full suite after US1 (T007–T017): 11,814 tests, 17 failing outside US2/US3's red tests. Every one pins output this spec changes on purpose, and each was read before it was changed:

| Kind | Tests | Pinned | Now |
|---|---|---|---|
| a range as the version | `composer_edge_cases::malformed_lockfile_falls_back_to_design_tier`, `::platform_requirements_dont_emit_as_components`; `dart_edge_cases::malformed_lockfile_falls_back_to_design_tier`; `elixir_edge_cases::malformed_mix_lock_falls_back_to_design_tier` | `@^3.5`, `@^6.1.0`, `@~>_1.7`, `symfony/console@…` | versionless |
| a placeholder version (FR-012) | `cocoapods_tier_fallbacks::design_tier_no_constraint_uses_unspecified_placeholder` (renamed `…_is_versionless`); three `elixir_source_discriminators`/`elixir_tier_fallbacks` tests (path, git, github); `erlang_source_discriminators::sc002_…`, `erlang_tier_fallbacks::sc009_…` | `@unspecified` | versionless (git keeps `vcs_url`) |
| Maven `@unknown` (FR-012, implement-time) | `maven_effective_pom::us1_a_chain_that_leaves_the_tree_names_the_missing_parent`, `::us3_a_version_managed_only_by_an_inactive_profile_is_not_applied` | `@unknown` | versionless |
| saved baselines | `post_move_reader_fixes::tree_erlang_{flat,sub_with_loss,umbrella}` (12 files) | `pkg:generic/kernel@unspecified`, `…/stdlib@unspecified` | versionless |

The saved baselines come from trees the tests write in code, which T003's census could not scan, as expected. Regenerated with `WAYBILL_UPDATE_POST_MOVE_BASELINE=1`, `check.py` reports `ok` for all 12 with only `kernel` and `stdlib` masked (their content-addressed SPDX ids follow; SPDX 2.3 `versionInfo` becomes `NOASSERTION`). They were then restored, to be regenerated together at T024.

Unit tests updated for the same reasons: `erlang.rs` (the main module's `depends` on `pkg:generic/kernel`), `elixir.rs::build_purl_path_uses_pkg_generic`, `maven.rs::without_an_effective_pom_the_old_behaviour_is_preserved`.

## T024: regenerated and checked (2026-12-21)

`WAYBILL_UPDATE_POST_MOVE_BASELINE=1` on the final head: `git status` lists only the 12 erlang baselines, all predicted; `check.py` reports `ok` for all 12 (only `kernel` and `stdlib` differ), and its 12 controls are reported. T003's census, rerun with the head binary over the 123 committed fixture directories: 0 range, dynamic or placeholder versions, 0 documents with pip reasons (it was 0 on the base too). No other committed baseline changed in the full suite, including after the merge fix found at T023.
