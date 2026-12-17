# Committed documents (T016)

Every baseline regenerated (`WAYBILL_UPDATE_*`, all 53 but the frozen `WAYBILL_UPDATE_C249_BASELINE`) at `c006f9f36`. Base for the comparison: `766dcf045` (main's committed documents).

## What changed

Five committed CycloneDX documents with their SPDX twins (15 files); the sixth predicted, the corpus `haskell-security-advisories`, regenerates through `public-corpus.yml`.

- `subject_and_reach/projects/{none,root-name,root-purl}` and `subject_and_reach/flake-unreferenced/none`: the flake in `infra/` has no project above it, so the subject gains an edge to each root input (2), and the three referenced inputs lose `reachable-only-through-unemitted-package`. The unreferenced node keeps `unreferenced-lock-node`.
- `declared_url_credentials/ctl-golden`: `nix/flake.lock` is owned by the CMake project at the scan root (`waybill_fixture_superbuild`), which gains an edge to the flake's one input; the input loses its reason.

## The prediction, and its miss

`predict.py` first ran at `766dcf045`, before any source change, and predicted six documents: the five above and the corpus golden. For `ctl-golden` it predicted the wrong owner, the subject, not the CMake project. It found projects by the emitted `waybill:component-role = main-module`, which CMake projects do not emit, so it saw no project above the flake. Research R2 and the tasks-session clarification made the same claim ("no committed document has a project above a flake") on the same evidence; both are corrected.

`predict.py` now counts CMake projects (`waybill:source-mechanism = cmake-project`) and applies the walk-up rule to unowned flakes. Re-run, it predicts `ctl-golden`'s one project edge. `check.py` (spec 1972's `check_diff.py` with predicted project edges applied to the base) then finds 0 unpredicted differences in the 5 documents.

Controls, each reported: a root edge dropped from `subject_and_reach/projects/none`; the predicted project edge removed from `ctl-golden`.

## Outside the committed documents

`tests/closure_overlapping_edges.rs` scans a live fixture (`nix_closure_overlapping_edges/project`: a Cargo project beside its `flake.lock`) and asserts edge counts. Its crate now owns the flake (#2026), so each count gains the one crate-to-`nixpkgs` edge (3 → 4, 6 → 7 internal), and the root's out-edges gain `nixpkgs` in all three formats; the cross-format equalities hold. The prediction covered committed documents only, so this was found by the suite, not predicted.
