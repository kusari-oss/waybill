# Predictions (T005), written before any source change

Written 2026-12-22, from the base binary (`a24256a45`) and `baselines.md`.

- **"Predicted"** means derived from the base documents and the decided rules.
- **"Exact count to measure"** marks numbers that only the head binary can give. These are bounded here, and each bound is a claim the measurement can falsify.

## Mechanisms and where they reach

| Rule | What it changes | Where it reaches (base evidence) |
|---|---|---|
| R1 exact versions (US1) | design-tier npm components from a lockfile-less `package.json` whose requirement is exact gain a version | the probe's `exact`; **npm-express** (quality target and corpus golden): 8 of 43 versionless components (`0.8.2`, `1.4.7`, `2.1.0`, `8.47.0`, `4.2.0`, `3.0.0`, `1.10.0`, `1.2.1`); no other quality target has versionless npm components |
| R2/R3 member rule, two passes (US2) | a lockfile-less non-member read after a lockfile project becomes standalone | `order-b`; `post_move_reader_fixes/npm-v3-then-v1{,-removed}`. Nothing else known; pnpm-vue-core's members are importers, so they stay members |
| R4 C105 code (FR-004) | C104 `partial` plus the code when npm C115 names remain | no committed document after R3 and R9 (baselines T003). Quality: **cpp-mongo** keeps 2 npm C115s (`eslint@9.19.0 -> jiti`; `mongo-shell-debugger` -> 3 `@vscode`/`@types` names), so its C105 gains the code, if neither is a sibling (R9). Its C104 is already `partial` |
| R5 claimed manifests (FR-009) | file-tier `package.json` components that are npm project manifests are not emitted | `golden/*/npm.*` (root `package.json`), in all three formats; `component_passes/npm_workspace.{default,no-binary-scan-all}` (`packages/runtime/package.json`); **not** `npm_workspace.no-package-db`, where the npm reader does not run; `post_move_reader_fixes/npm-v3-then-v1-removed`. Quality: up to 20 in pnpm-vue-core, 5 in ruby-rails, 2 in cpp-mongo (exact count to measure: only those under a project root the reader took). Bench: **npm-monorepo-medium** loses its 2 |
| R6 ambiguous names (US3) | an edge from a dependent of a name at ≥2 versions moves to the version its descriptor or importer names | quality: yarn-guac-visualizer (72 names), pnpm-vue-core (46), ruby-rails (27), gradle-apache-solr (24, its `kotlin-js-store/wasm` lock), cpp-mongo (2). Corpus: none (`pants-example-javascript` is package-lock only; the ogmios goldens hold no npm). Exact counts to measure |
| FR-010 member links | member edges to ambiguous names; `member-npm`'s extra root edge | pnpm-vue-core's members (46 candidate names); pants-example-javascript **only if** it is a package-lock workspace whose members redeclare a two-version name (T024 decides) |
| R9 sibling links (FR-011) | member declarations of siblings become edges and leave C115 | pnpm-vue-core: 33 C115 names on 15 members, nearly all `@vue/*` and `vue` siblings, become edges. Upper bound: +33 edges. `@vitejs/plugin-vue`'s `vue` is not a member's declaration and stays |

## The suite

These tests are predicted to change. Each needs its golden regenerated or its assertion corrected, and each change is checked against this table.

| Test | Predicted change |
|---|---|
| `post_move_reader_fixes::tree_npm_v3_then_v1`, `tree_npm_v3_then_v1_removed` | `b-legacy` standalone: `waybill-fixture-old` as a design-tier component, no C115, C104 `partial` (`transitive-edges-unresolvable: npm`); `-removed` also loses `b-legacy/package.json`'s file component |
| `post_move_reader_fixes::a_tree_with_no_v1_lockfile_records_nothing` | its `("complete", "")` assertion is the `order-b` defect. It becomes `("partial", "transitive-edges-unresolvable: npm")`, as its `npm-v1-then-v3` twin already reads |
| `component_passes::s1717_npm_workspace` | `.default` and `.no-binary-scan-all` lose one file component; `.no-package-db` is unchanged |
| `cdx_regression_npm` and the SPDX 2.3 and SPDX 3 golden tests for `npm` | the root `package.json` file component and its relationships go |
| tests asserting a versionless npm design-tier component for an exact requirement | none known; any that exists changes by R1 only |

All other tests are predicted unchanged: the 11,947 passing names in `tests-base.txt` minus the rows above.

## Corpus goldens (`regen_goldens` and `corpus-diff-local.sh`)

- **npm-express:** 8 components gain a version (R1) in `cdx.json`, `spdx-2.3.json` and `spdx-3.json`, and their package URLs and bom-refs change with them. The edges to them are re-keyed, not added or removed.
- **Every other target:** unchanged.

## Quality corpus (17 measurable targets)

| Target | Predicted |
|---|---|
| npm-express | `pkgs`, `edges` unchanged; `graph_completeness` stays `partial` (design tier); `sbom_bytes` grows |
| pnpm-vue-core | `pkgs` falls by its claimed file components (≤20); `edges` rise by sibling links (≤33), with re-pointed edges unchanged in count; `graph_completeness` stays `partial` |
| yarn-guac-visualizer, ruby-rails, gradle-apache-solr, cpp-mongo | edges re-pointed (counts unchanged, except where a dependent's two declarations merge); `max_depth` may change; ruby-rails and cpp-mongo `pkgs` fall by their claimed file components (≤5, ≤2); `graph_completeness` stays `partial` |
| the other 11 | unchanged |

## Bench (12 fixtures)

- **npm-monorepo-medium:** exactly 2 fewer components (its members' `package.json` file components); nothing else.
- **The other 11:** byte-identical.
- **Wall time:** no measurable change predicted, since the work is one map per lock. The dispatch on the branch checks it.

## Misses, found by the US2 story run (2026-12-22)

The US2 suite run failed 13 tests: the 7 predicted above, and **6 that were not predicted**. Their cause is one rule (R5), so these are R5 prediction misses.

| Test | Cause | Resolution |
|---|---|---|
| `no_hashes_flag::m1002_no_hashes_suppresses_content_hashes_in_every_format` | its fixture (`npm/node-modules-walk`, the npm golden's) had one hashed component, the file-tier root `package.json`; R5 removes it, so the control found no hash to suppress | the test copies the fixture and adds a `tool.sh` for the file tier to hash; its assertion is unchanged |
| `project_discovery_haskell::{us1_unlisted_manifest_name_is_root_level, us2_strict_ignores_declarations, us3_cdx_compositions_not_complete_for_dropped_ecosystem, us3_f1_positive_control_records_drop, us3_symlinked_root_c200_matches}` | under `--project-discovery` the npm project is dropped and its `package.json` file component was the only CycloneDX component with identity evidence. Without it, parity row D1 read CycloneDX "absent" against SPDX's subject Package: the D1 CycloneDX extractor walked `components[]` only | D1's CycloneDX extractor walks the subject too, as D2's has since milestone 133 (research R10) |

The census missed both because it looked for npm *documents*. The miss: the `package.json` file component was also the only carrier of a hash (no_hashes_flag) or of identity evidence (project discovery) in documents that are not about npm.

## Misses, found by the local corpus diff (T028)

- **hpack-ogmios (both targets), predicted unchanged; changed.**
  - The prediction read the committed golden, which the harness normalises: it carries no npm component and no orphan reason. The source holds two yarn v1 workspaces with 88 and 11 names at two or more versions.
  - R6 re-points 174 edges, every one verified against the lockfiles (`corpus-local.md`), and removes 2 wrong second edges.
  - C105's orphan count drops from 174 to 1, and 3 `package.json` file components go (R5).
- **npm-express, predicted to gain 8 versions; unchanged locally.**
  - The local cache holds an untracked `package-lock.json` (express ignores it), so the local scan reads a lock CI's clone does not have.
  - The prediction stands for CI's `regen_goldens`.
