# Order (T014, FR-009)

Checked against `cli/pre_join_passes.rs` on the branch. `admit` takes the earliest-listed ready step. Every edge runs from an earlier pass to a later one, so the admitted order is the list (`s1720_the_list_is_admitted_in_its_order`). Anchors therefore state constraints; they reorder nothing in the built-in list. `s1720_each_anchor_holds` shows each one binds when its pass is listed out of place.

## Constraints and how each is expressed

| Constraint | Expressed as | Reason (in the pass's doc comment) |
|---|---|---|
| `mark-uncontained` → `root-heuristic-warning` | data: Components | the warning's root selection skips what is marked (spec 1695) |
| `root-heuristic-warning` before the enrichments | data: Components | it reads the components before enrichment changes them |
| `deps-dev-licences` → `clearly-defined` → `deps-dev-graph` → `enriched-dedup` | data: Components | each reads what the last wrote; the dedup folds what the graph added |
| `deps-dev-graph` → `deps-dev-licences-post-graph` | data: GraphAdded | the post-graph pass runs only on what the graph added (#877) |
| `deps-dev-licences` → `deps-dev-licences-post-graph` | data: EnrichmentOutcome | the degradation record is cumulative |
| `enriched-design-source-reconcile` → `early-tier-filter` | data: Components, Relationships | — |
| `pkg-alias` after the network passes | anchor: `after deps-dev-licences-post-graph` | FR-005: a conflicting alias fails after the same requests as before |
| `pkg-alias` → `bind-to-source` | data: PkgAliasMap | — |
| `user-metadata` after `bind-to-source` | anchor | FR-005: a bad source SBOM is reported before bad metadata, as before |
| `supplement` after `user-metadata` | anchor | FR-005: bad metadata is reported before a bad supplement, as before |
| `supplement` after `bind-to-source` | data: Components | — |
| `supplement` → `reader-root-anchors` → `layer-digest` → `workspace-member` → `project-discovery` → `conclude-licenses` | data: Components (and Relationships) | `project-discovery` reads the workspace-member tags (milestone 220); `conclude-licenses` sees what no enricher filled (#363) |
| `nix-eval-config` after `supplement` | anchor | FR-005: a bad supplement is reported before a bad `--nix-eval-system` |
| `nix-eval-config` → `nixpkgs-haskell` | data: NixEvalConfig | — |
| `closure-compilers` → `nixpkgs-haskell` | data: ClosureCompilers | classify with the exact compiler (milestone 966) |
| `stack-compiler` → `nixpkgs-haskell` | data: Components | spec 1678 FR-002 |
| `nixpkgs-haskell` → `nixpkgs-haskell-edges` | data: NixpkgsHaskellSummary | — |
| `closure-compilers`, `stack-compiler`, `nixpkgs-haskell`, `nixpkgs-haskell-edges` before the closure join | `before: [ClosureJoin]` | the join, inline in `execute` and so not a pass that could declare reads, reads what each writes (spec 1701) |

## Pairs the code treats as order-free (not anchored)

- `identifiers` with its neighbours. Its `git` subprocess produces no output another pass reads, and its result is read only after the list.
- `supplement` and `reader-root-anchors` as thread-local installers. They write different cells (`ACTIVE_ROOT_ANCHORS` and `READER_ROOT_ANCHORS`), and `current_root_anchors` unions them. Their order is still fixed, by data (Components).

## Corrections to research R8

1. **`nix-eval-config` had a `before: [ClosureJoin]` in the first draft of the code.** R8 did not list it, and the join reads nothing it writes, so it was removed. It precedes the join only through `nixpkgs-haskell`, by data.
2. **`stack-compiler` and the join never both act in one scan.** The Stack pass acts only when the closure did not resolve; the join acts only when it did. The `before` stands, because both are declared over Components and the join cannot declare reads.
3. **The removal mutations.** The `before` on `closure-compilers`, `stack-compiler` and `nixpkgs-haskell` is also implied by data flow into `nixpkgs-haskell-edges`, so removing it alone is equivalent by construction. Only `nixpkgs-haskell-edges`' is visible (`s1720_the_last_haskell_pass_precedes_the_join`).
