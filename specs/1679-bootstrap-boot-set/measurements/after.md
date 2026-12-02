# Spec 1679 T014–T015: the regenerated goldens

Regeneration run 46834932441 scanned `1ae39f7fee333480a286fae4a81c13a1e302d091`, the branch head (its `scanned commit:` line). The artifact's 87 files match the repository's file set, and all were copied in with `cp`. Exactly 15 files changed: the three formats of the five `nix-closure-*` targets. Every other golden is byte-identical.

## T014: against the predictions (SC-004)

`golden_diff.py` compares the goldens against `predictions.json`, which was committed in `7cc994c4` before any code change. Output: `golden-diff.txt`, with 6 mismatches and 1 miss. **SC-004, "0 mismatches, 0 misses", is not met as written.**

Every component-level prediction held on all five targets:
- the added purls (10, 13, 13, 6, 14);
- each one's C218, tier `build`, `scope: excluded`, C203 `bootstrap-compiler`, and C247 with no `absent`;
- each one's `dependsOn`, exactly the predicted set;
- no present component changed, and no present component's `dependsOn` changed except one root, below;
- the Hackage and `dependencies` compositions grew by exactly the added refs;
- both SPDX files gained exactly the added purls and lost none.

The 7 findings fall into two classes. Both are consequences of existing rules that `predict.py` did not model, and neither is a defect.

1. **`waybill:cpe-coverage`, 5 mismatches, one per target.** Only `addressable_without_cpe` moved, by exactly the number added: +10, +13, +13, +6, +14. Hackage components carry no CPE (spec 1373's decision), so each added library counts as addressable without one. No other field of the property moved.
2. **nix-closure-shellcheck's root, 1 mismatch and 1 miss.** The root's `dependsOn` gained 6 refs, and C190 did not gain the predicted `orphaned-components-detected: 13`.
   - Shellcheck's root has no outgoing scan relationship, so spec 1537's graph-top fallback (`generate::root_edges`) attaches every component that nothing targets to the root. Before this change the root already depended on 495 `excluded` components that way.
   - The 6 new targets are exactly the tops of the added subgraph: `Cabal@3.10.3.0`, `ghc-compact@0.1.0.0`, `ghc@9.8.4`, `haskeline@0.8.2.1`, `system-cxx-std-lib@1.0` and `xhtml@3000.2.2.1`. The other 7 added components are reached through them, so none is an orphan and C190 is correctly unchanged.
   - The edges are build-typed in both SPDX formats: `BUILD_TOOL_OF` / `BUILD_DEPENDENCY_OF` in SPDX 2.3, and `usesTool` / `dependsOn` with `scope: build` in SPDX 3.
   - On the other four targets the root has outgoing relationships, so the fallback is closed and the predicted orphan counts are what happened.

FR-004 is amended for class 2 (spec.md): the document root may gain edges to added components only through spec 1537's fallback, and such edges are build-typed.

## T015

- **SC-002**: a bootstrap `Cabal` is a component on all five targets: `Cabal@3.10.3.0` on moat, shellcheck, slack-web and slacklinker, and `Cabal@3.6.3.0` on openai. It is `scope: excluded` in CycloneDX. In SPDX 2.3 it has `BUILD_TOOL_OF` and incoming `BUILD_DEPENDENCY_OF`, and no `DEPENDS_ON` into it; its only `DEPENDS_ON` are its own outward edges to the project compiler's boot libraries at shared versions (spec 1655 R1). In SPDX 3 it has `usesTool` with `scope: build`.
- **SC-005**:
  - `golden_matrix_is_evaluable_and_gated` passes with the regenerated goldens. That is every invariant on every target, including I12, I13 and the new I16.
  - Before the regeneration, I16 failed on exactly the five targets, with the predicted counts (10, 13, 13, 6, 14).
  - Unreachable components with no orphan reason and no closure or boot-library explanation, per target before → after: moat 0 → 0, openai 0 → 0, shellcheck 0 → 0, slack-web 3 → 3, slacklinker 7 → 7. None was added.
- **FR-004**: on all five targets, no component outside the added set that is not `excluded` depends on an added component. The one exception is shellcheck's root, through the graph-top fallback (6 edges, build-typed), as described above.
