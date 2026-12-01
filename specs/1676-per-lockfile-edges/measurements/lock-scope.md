# Record: lockfile-scoped edges in the public corpus (US1)

- **Run:** 2026-12-01T07:44:36Z.
- **Probe:** `lock_scope.py`, sha256 `4ea7528f1bb5c6e0111cc6f33432a54321058205fd2750b0deb661d310454eb1`, run as `python3 -I -B`.
- **Raw output:** `lock-scope.json`, sha256 `8edadcfbf70fdfa4c9c16574128bc03592d6f3c27135ba7663aec4d3775f0a4d`.
- **Inputs:** `inputs.md`; the reader survey is `survey.md`.

## Positive control (T004)

The probe was run on #1761's two shapes, rebuilt as synthetic trees and scanned with main's code (the edges are waybill output). It reports exactly what #1761 states:

| shape | dependent (lockfile) | own lockfile resolves | document edge (waybill output) |
|---|---|---|---|
| cargo | `waybill-fixture-app@0.1.0` (`Cargo.lock`) | shared 1.0.0 | 2.0.0 (**wrong**) |
| cargo | `waybill-fixture-helper@0.1.0` (`tools/helper/Cargo.lock`) | shared 2.0.0 | 2.0.0 |
| npm | `waybill-fixture-mid@1.0.0` (`web/yarn.lock`) | shared 1.0.1 | 1.0.2 (**wrong**) |
| npm | `waybill-fixture-mid@1.0.0` (`docs/package-lock.json`) | shared 1.0.2 | 1.0.2 |

**A probe defect was fixed before the recorded run.** The first run counted a name pinned at several versions *within one lockfile* (npm nesting, Cargo's `"name version"`) as a conflict, and counted edges to an ecosystem the golden filters out (#1677) as wrong. That produced 122 to 224 "wrong" edges on targets with a single lockfile. Conflicts are now names whose versions differ **between** lockfiles. An ecosystem absent from the document is `not-in-document`. Within-lockfile multi-version names are reported apart as context.

## Per-target table (T005/T006)

Lock readers parsed: `Cargo.lock`, `package-lock.json` v2/v3, `yarn.lock` v1. No public target has a pnpm, yarn Berry or bun lockfile (`inputs.md`). golang is not parsed: its names resolve by `"name version"` (survey). Hackage pins carry no dependency names, and Pants lockfiles are resolve-scoped (#910).

| target | lockfiles | cross-lockfile conflicts | wrong edges | within one lockfile (context) | document |
|---|---|---|---|---|---|
| hpack-ogmios | 2 (`clients/TypeScript/yarn.lock` 849 entries, `server/dashboard/yarn.lock` 212) | **30** | **95** (87 + 8) | 76 | unfiltered scan, waybill output, sha256 `18ab41ab…70e2f` |
| npm-express | 1 | 0 | 0 | 34 | golden |
| pants-example-javascript | 1 | 0 | 0 | 13 | golden |
| hpack-hs-temporal-sdk | 1 (cargo) | 0 | 0 | 22 | golden (cargo filtered out) |
| rust-ripgrep | 1 | 0 | 0 | 0 | golden |
| the other 23 | 0 parsed | 0 | 0 | 0 | golden |

hpack-ogmios has 95 wrong edges, 87 of them from `clients/TypeScript/yarn.lock`. One example: `@babel/code-frame@7.29.7` resolves `@babel/helper-validator-identifier` to 7.29.7 in its own lockfile, while the document gives 7.24.7, the other lockfile's version.

## Predicted golden churn (T006)

- **hpack-ogmios and hpack-ogmios-no-generated-cabal:** their goldens keep `pkg:hackage/*` components only (#1677), so none of the 95 npm edges appears in them. Only document-scope metadata the filter keeps can move: graph completeness and the orphan-reason counts that include npm components. Any such line must trace to these 95 edges.
- **Every other target:** no change. Each has at most one lockfile per ecosystem, so lock-scoped and flat lookups agree on every key (SC-003).

`dead-lockfile-entry` appears in **no** committed golden (0 occurrences), so no golden orphan reason of that name can change.

## Outcome

The defect is real in the public corpus, in hpack-ogmios's two yarn v1 lockfiles. The goldens can show it only through document-scope metadata, because the hpack goldens filter to Hackage. The cargo and npm fixtures (T008, T015) are therefore the primary evidence, and the unfiltered ogmios scan is checked before and after (T020).

## Corpus result (T020)

`public-corpus.yml` run 46605704498 at `38902c60`. The file set equals the committed one (87). Nine files differ, in three targets:

| target | change | explanation |
|---|---|---|
| hpack-ogmios, hpack-ogmios-no-generated-cabal | components and edges identical; `waybill:graph-completeness-reason` 194 → 173 components not reachable from root | **Predicted** (document-scope metadata only). Reproduced with the harness's own invocation (`--offline --root-name hpack-ogmios --root-version 435189a`): main's binary gives 194, this branch's 173, and the 21 newly reachable components are all `pkg:npm`. They are the versions each `yarn.lock` pins, which now take their incoming edges. |
| python-flask | `flask@3.1.2` loses 6 edges: blinker@1.6.2, click@8.1.3, itsdangerous@2.1.2, jinja2@3.1.2, markupsafe@2.1.2, werkzeug@2.3.3. No component or other edge changes. | **Not predicted**, and correct. Flask's main module (`source_path` = the repository root) resolved its bare dependency names through the scan-wide index, which also held the versions `examples/celery/requirements.txt` pins. So it pointed at those old pins as well as at the `uv.lock` versions. It now maps to the root `uv.lock` (research R3), and the edges to the example's pins go. The old versions stay components, reached from `flask@2.3.2`, the version that requirements file pins. |

**Why the probe missed flask:** it compares lockfile against lockfile. Here the other side is a pinned requirements file, a manifest, which the probe does not parse. The change is the main-module mapping working as designed, recorded rather than re-measured.
