# T028: the quality corpus and the bench, base against head, 2026-12-22, macOS arm64

Base `waybill-base` (main `a24256a45`); head the branch's working tree, final binary (after the T028 fixes below).

## Quality corpus

`cargo run -p xtask -- quality --waybill-bin <bin> --no-gate --output <json>`, every target with each binary. `cmake-nlohmann-json` was unmeasurable in both runs (its local clone fails to fetch), as in specs 1988–1991.

| Target | Changed metrics (base → head) | Cause, verified |
|---|---|---|
| npm-express | `sbom_bytes` 70148 → 72578 | R1: 8 of 43 versionless declarations gain their exact version |
| yarn-guac-visualizer | `graph_completeness` partial → **complete**; edges 1926 = 1926 | R6: 161 edges re-pointed, each to another version of the same name from the same dependent. 155 match the dependent's lock entry; the 6 from the root main module match its `package.json` ranges. No orphans remain |
| ruby-rails | `pkgs` 745 → 752, `files` 19 → 14 | R5: 5 `package.json` file components gone. R2: 7 declarations of lockfile-less projects no workspace declares are design-tier components (on main they were checked against an unrelated lock). R6: 51 edges re-pointed; 44 match a lock entry, 7 point at those standalone declarations |
| pnpm-vue-core | `pkgs` 637 → 640, `files` 20 → 0, `edges` 940 → 941 | R5: 20 file components gone. R2: the download template (`packages-private/sfc-playground/src/download/template`, no importer) is standalone: `vite`, `vue`, `@vitejs/plugin-vue`. R6: 10 edges re-pointed to each importer's version (checked against the importers). FR-011: `@vitejs/plugin-vue -> vue` (`link:packages/vue`) is the new edge; on main its C115 named it |
| cpp-mongo | `pkgs` 418 → 421, `files` 308 → 306, `edges` 501 → 504 | R5: 2 file components gone. R2: `mongo-shell-debugger` (no lock, no workspace) contributes its 3 declarations, which on main were C115 names |
| gradle-apache-solr | `edges` 1523 → 1500 | R6 on `kotlin-js-store/wasm/yarn.lock`: 30 edges re-pointed, all 30 matching a lock entry. The other 23 removed edges ran from the scan subject to npm components that had no parent on main and have one now (the subject's graph-top attachment, spec 1972) |
| the other 11 | identical | |

**Violations, base:** none. **Head with the old bands:** pnpm-vue-core `files` 0 (band 19–25) and ruby-rails `files` 14 (band 17–23), both R5.

The bands moved in `xtask/corpus/quality-corpus.toml`, to 0–3 and 12–16. Re-run gated on those two targets: exit 0, no violations.

### Found by this run, and fixed before the final measurement

1. **A member's bare name took another project's design-tier component.** pnpm-vue-core `@vue/sfc-playground -> vite` pointed at the standalone template's versionless `vite`. A project's own dependencies, root or member, are now pinned to the lock's version whenever an entry holds it (research R6, "Changed at T028").
2. **A pnpm snapshot dependency `name: link:<path>`** was written `name link:<path>` and matched nothing: pre-existing, but now counted by FR-004. It is the bare name now, and resolves to the workspace project (FR-011).

Orphans in pnpm-vue-core: 416 on main, 494 with the first head, 419 after fix 1.

## Bench fixtures

`891f634` `benchmark/source-tier`, `--offline`, CycloneDX, fixed timestamp, `--no-deep-hash`; the masked diff compares sorted `jq -S` documents without the serial number.

| Fixture | Base bytes | Head bytes | Components | Masked diff |
|---|---|---|---|---|
| `bazel-monorepo-medium` | 52134 | 52134 | 34 → 34 | 0 |
| `cargo-workspace-medium` | 89516 | 89516 | 42 → 42 | 0 |
| `cmake-project-medium` | 136476 | 136476 | 76 → 76 | 0 |
| `conan-project-medium` | 82980 | 82980 | 42 → 42 | 0 |
| `gem-bundler-small` | 59682 | 59682 | 36 → 36 | 0 |
| `go-module-medium` | 103023 | 103023 | 37 → 37 | 0 |
| `gradle-multi-project-medium` | 134797 | 134797 | 47 → 47 | 0 |
| `maven-multi-module-medium` | 127386 | 127386 | 53 → 53 | 0 |
| `npm-monorepo-medium` | 101930 | 98588 | 45 → 43 | 107 lines: exactly 2 `package.json` file components, no edge |
| `nuget-solution-medium` | 85671 | 85671 | 42 → 42 | 0 |
| `pip-poetry-medium` | 90436 | 90436 | 37 → 37 | 0 |
| `vcpkg-project-medium` | 128421 | 128421 | 80 → 80 | 0 |

As predicted. The bench was measured before fixes 1 and 2. `npm-monorepo-medium` re-scanned with the final binary is identical to the measured head; the bench dispatch on the branch measures timing.
