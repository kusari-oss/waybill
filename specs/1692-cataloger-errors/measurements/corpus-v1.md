# Does the public corpus hold a v1 `package-lock.json`? (T006)

Measured 2026-12-05 with `corpus_v1.py` (this directory): for every git target in `waybill-cli/tests/corpus_harness_195/manifest.rs`, the pinned commit's full file list from the GitHub git-trees API, then each `package-lock.json` blob's `lockfileVersion`.

| | Count |
|---|---|
| Targets in the manifest | 28 |
| Git targets listed | 27 (no listing was truncated) |
| `package-lock.json` files across them | 1 |
| …at `lockfileVersion` 1 | **0** |

The one file: `pants-example-javascript`, `package-lock.json`, `lockfileVersion` 2.

Not covered by this method:

- `image-postgres16` (an OCI image, not a git tree). Its three goldens contain no `pkg:npm/` component and it is a PostgreSQL server image; unmeasured, and the corpus run settles it.
- Files inside git submodules of a target (the tree API lists a gitlink, not its contents).

**Prediction for the corpus run (T034): 0 of 87 goldens change.**
