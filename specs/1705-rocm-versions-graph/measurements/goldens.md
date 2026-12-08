# FR-014: committed documents predicted to change

**Written late.** T009 asked for this list before any code. It was written after the code and before any golden was regenerated (the corpus run is still to come), so it is still a prediction, but the code existed when it was written.

## Method

Each committed CycloneDX document under `waybill-cli/tests/fixtures/` (232; every `bomFormat` document has `cdx` in its path) was read for the shapes each story touches, using the base document's own data:

- **US3:** file components that versioned installed records (`pkg-config`, `cmake-package-version`) list, and whether those records agree on one version.
- **US4:** bundled trees (`embedded-source-path`) whose name is an installed record's.
- **US5:** nested components with no scope whose every copy sits in an `excluded` container.
- **US1, US2:** any document containing `therock`.

The SPDX documents of each set change with its CycloneDX one.

## Predicted

| fixture | story | change |
|---|---|---|
| `binary_tier_cataloger/installed-c-library` | US3 | 1 file → package edge (and C225 gains `file-package-edges: {added: 1, ambiguous: 0}`); the root's edge to the package moves to the file |
| `installed_record_scope/ctl-golden` | US3 | the same, 1 edge |
| `rocm_versions_graph/*` | all | this spec's own trees, saved at the base: `exported`, `sysdeps`, `nested`, `bundled` gain US3's edges; `therock` gains US1's components and sources; `bundled` gains a C259 candidate; `nested` gets no scope (its two copies disagree); `control` is unchanged |

**No other document changes**, including:
- every public-corpus golden: `image-postgres16` carries C225, but its records are OS-owned and list no file;
- `cataloger_inputs`, whose records list no file component;
- `also_detected_via`.
