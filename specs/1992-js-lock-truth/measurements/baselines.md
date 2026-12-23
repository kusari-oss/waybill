# Baselines (T001–T004), main `a24256a45`, 2026-12-22, macOS arm64

## T001: CI and the suite

- **CI on main at `a24256a45`:** every job of `ci.yml` concluded `success`. The eBPF lane was `skipped`, as dispatched-only (#1322). `Realistic projects` also succeeded.
- **The base binary** (`<scratch>/m1992/waybill-base`) is byte-identical to `target/debug/waybill` built at `a24256a45`.
- **The suite:** `cargo nextest run --workspace --no-fail-fast --color never` gave `Summary [ 116.951s] 11947 tests run: 11947 passed, 63 skipped`. The names of the 11,947 passing tests are kept in `<scratch>/m1992/tests-base.txt` for the per-story comparisons.

## T002: the probe on the base binary

`js-probe.sh <waybill-base> trees <scratch>/m1992/base`: all 10 specify-time rows are byte-identical to `specify-time.md`. The two trees added at analyze (`member-pnpm`, `member-npm`) are as recorded there. The documents, in all three formats, are kept for T026.

## T003: npm C115 against C104 (R4)

**Population:** the 434 CycloneDX documents among the 1,554 committed JSON files under `waybill-cli/tests/`, including the 29 corpus targets' `cdx.json` in `waybill-cli/tests/fixtures/public_corpus/`.

| Document | C104 | npm C115 names |
|---|---|---|
| `fixtures/post_move_reader_fixes/npm-v3-then-v1-removed.cdx.json` | **complete** | `waybill-fixture-old` |
| `fixtures/post_move_reader_fixes/npm-v3-then-v1.cdx.json` | partial | `waybill-fixture-old` |

There are no other npm C115s, and none in a corpus golden. Both documents are `order-b`'s shape: `a-web/` has a v3 lock and `b-legacy/` has none, or only a v1 lock, which is not read (spec 1698). Under R2 and R3, `b-legacy` becomes standalone in both, so its C115 goes away and `waybill-fixture-old` becomes a design-tier component (`order-a`'s document). FR-004's new code is therefore predicted to fire in no committed document. It is exercised only by T012(c).

**Where `order-b`'s C159 = 1 is counted:** the npm reader writes C115 on the main module at `npm/mod.rs` ~490–507, and C159 is incremented only by the generic resolver (`scan_fs/mod.rs` ~1541). So the peer's unresolved names reach C159 by another route, which is **to confirm** in T016, by reading the code before the count is relied on. R4 counts C115 names on `pkg:npm` components and needs no C159.

## T003b: file-tier `package.json` components (R5)

Matched by `type == "file"`, `name == "package.json"` and a `pkg:generic/file-tier` bom-ref. A first query by `purl` matched nothing, because file-tier components carry no `purl`; `order-b`'s document was the control.

| Document | Its `package.json` |
|---|---|
| `fixtures/component_passes/npm_workspace.default.cdx.json` | `packages/runtime/package.json` |
| `fixtures/component_passes/npm_workspace.no-binary-scan-all.cdx.json` | `packages/runtime/package.json` |
| `fixtures/component_passes/npm_workspace.no-package-db.cdx.json` | `packages/runtime/package.json` |
| `fixtures/golden/cyclonedx/npm.cdx.json` | `package.json` |
| `fixtures/post_move_reader_fixes/npm-v3-then-v1-removed.cdx.json` | `b-legacy/package.json` |

There are none in a corpus golden.

## T004: names locked at two or more versions (R6)

**Method:** each cached yarn or pnpm project was scanned with the base binary (`--offline`, fresh `HOME`). The count is the npm names whose document holds two or more versions; these are the candidates whose dependents' links R6 can change. The count comes from the document, not from parsing the lock.

| Project (cache path) | Lock | Names at ≥2 versions |
|---|---|---|
| `quality-corpus/yarn-guac-visualizer` | yarn.lock | 72 |
| `quality-corpus/pnpm-vue-core` | pnpm-lock.yaml | 46 |
| `quality-corpus/ruby-rails` | yarn.lock | 27 |
| `quality-corpus/gradle-apache-solr` (`kotlin-js-store/wasm`) | yarn.lock | 24 |
| `quality-corpus/cpp-mongo` | pnpm-lock.yaml | 2 |
| corpus `486dfb97` (`clients/TypeScript`, repo and prepared) | yarn.lock | 88 each |
| corpus `486dfb97` (`server/dashboard`, repo and prepared) | yarn.lock | 11 each |
| waybill-fixtures `npm/pnpm-v8` (3 pins) | pnpm-lock.yaml | 0 |

**Corpus goldens:**
- Only two hold npm components (counted recursively): `npm-express` (44 components, none at two versions) and `pants-example-javascript` (303 components, 13 names at two versions).
- The latter's npm components come from `package-lock.json` only, so R6's yarn and pnpm changes can't reach it. FR-010's package-lock workspace change might (T024).
- Corpus source `486dfb97` (the ogmios targets) holds npm locks, but its goldens hold no npm component.

**Prediction:** an edge changes only from a dependent of a listed name, and only to another version of the same name. T026 and T028 check every changed edge against that, and spot-check a sample against the lock.

## T024 groundwork: `member-npm`'s extra root edge

Single-variable experiments on copies of `member-npm`, base binary:

| Change | The root's edges |
|---|---|
| none | `shared@1.0.0`, `shared@2.0.0` |
| (a) the lock's `packages/member` key removed | `member@0.2.0`, `shared@2.0.0` |
| (b) the member's `package.json` removed | `shared@2.0.0` |
| (c) `shared` removed from the member's `package.json` only | `shared@2.0.0` |
| (d) `workspaces` removed from the root and the lock | `shared@1.0.0`, `shared@2.0.0` |

The extra edge needs both the member's own bare declaration of `shared` (merged into its main module's links at `npm/mod.rs` ~477–483 and ~515–521) and the lock's entry for the member. How a member's link ends up drawn from the root is **to find** in T024.
