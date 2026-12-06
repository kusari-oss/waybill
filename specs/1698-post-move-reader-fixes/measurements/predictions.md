# Predictions (FR-017), written before any source change

## npm trees

For each tree, the document after the change is its `-removed` twin's document, plus:

1. C255 holds one entry per version 1 lockfile, `{"cataloger":"npm","file":"<dir>/package-lock.json","reason":"unsupported-lockfile-version"}`, in the row's order (by file). `npm-two-v1` has two entries (today: one).
2. `waybill:graph-completeness` is `partial`, and its reason is the twin's reasons followed by `cataloger-input-unsupported: npm`. Where the twin is `complete` it becomes `partial` with that one reason.
3. No composition (CycloneDX) and no equivalent statement (SPDX 2.3, SPDX 3) says `complete` for npm's inventory or dependencies, and the root's dependency claim is `incomplete`. The exact aggregate per group is whatever the existing rule gives for a known gap over npm; it is compared with the result, not guessed here.
4. Warnings: the twin's warnings plus one line per version 1 lockfile that contains `package-lock.json v1 unsupported` and the lockfile's path. The dispatcher's line `cataloger failed; its results are not in the document` is gone.
5. Exit status 0.

Per tree, the npm packages (`pkg:npm/waybill-fixture-…`):

| Tree | Packages after |
|---|---|
| `npm-v3-then-v1` | `web@1.0.0`, `new@1.0.4`, `legacy@1.0.0` |
| `npm-v1-then-v3` | `web@1.0.0`, `new@1.0.4`, `legacy@1.0.0`, `old` (no version) |
| `npm-v1-alone` | `legacy@1.0.0`, `old` (no version) |
| `npm-v1-with-yarn` | `legacy@1.0.0`, `old@1.0.7` |
| `npm-v1-workspace` | `mono@1.0.0`, `member@1.0.0`, `old`, `inner` (no versions) |
| `npm-two-v1` | `legacy@1.0.0`, `older@1.0.0`, `old`, `oldest` (no versions) |

Every `-removed` twin: byte-identical to its base baseline.

## Root inference on a tree with a version 1 project (no named root)

The components are the twin's, so the ladder picks what it picks for the twin. The pick is then withdrawn if and only if its own directory does not contain the version 1 lockfile's directory. So: a lone version 1 project is the inferred root (it contains its own loss), where today the root is a placeholder.

## Erlang

| Tree | After |
|---|---|
| `erlang-sub-with-loss` | root `pkg:hex/waybill_fixture_app@1.0.0`, as in its twin; C255 still names `sub/erl/assets/package-lock.json`; `waybill:root-selection-heuristic` no longer `synthetic-placeholder` and carries no `lost-catalogers`; the three root-withdrawal warnings gone; the npm warning as in point 4 |
| `erlang-sub-with-loss-removed`, `erlang-umbrella`, `erlang-flat`, `erlang-config-only` | byte-identical |

The hint `waybill:manifest-dir` is in no document.

## Exit status

| Tree | Without the flag | With `--fail-on-lost-reader` |
|---|---|---|
| `other`, every `-removed` twin | 0 | 0 |
| any tree with a version 1 lockfile | 0 | 3, documents written |
| `failing-reader` | 0 | 3, documents written |
| unsupported `Cargo.lock` | 1, no document | 1, no document |

Documents are byte-identical with and without the flag.

## Committed baselines of earlier specs

- `cataloger_errors/v1-lockfile.*`: the tree is a cargo project, `web/` (version 3) and `legacy/` (version 1, with a `package.json`). `legacy` sorts before `web`, so by the order rule in `npm-v1.md` the prediction is: npm packages `web@1.0.0`, `lib` at its locked version, `legacy@0.9.0` and `old` with no version; C255 unchanged (`legacy/package-lock.json`); completeness `partial` with `cataloger-input-unsupported: npm` after whatever the same tree without the lockfile gives; the named root unchanged; the two-line warning replaced as in point 4.
- `root_when_reader_lost/*`: byte-identical (helper changed as described in `baseline.md`).
- Format goldens and the 87 corpus goldens: byte-identical.

## Mismatches

Recorded after the code, before any file was edited to fit.

1. **A file component for `package.json` (npm-v3-then-v1).** The prediction was "the twin's document plus the record". The twin holds one more component than the tree: a file component for `b-legacy/package.json`. The file tier reports a `package.json` that has no lockfile beside it as a file; with the version 1 `package-lock.json` on disk it does not. That rule looks at the files present, not at what the npm reader read, and this change does not touch it. Every package and every edge is the twin's. The prediction was wrong to say "the document"; it holds for packages and edges, which is what the test compares (`inventory`), and FR-009 is worded accordingly. The other five trees have no such component in either form.
2. **Compositions, compared not guessed (point 3).** For a tree whose twin states npm `complete` (`npm-v1-with-yarn`, `npm-v3-then-v1`): npm's inventory is `incomplete`, each npm component's dependency list is `unknown`, the root's is `incomplete`; SPDX 3 gives the same per relationship (`incomplete`, `noAssertion`) and adds its usual `dependsOn NoAssertionElement` for an `unknown` list. For a tree whose twin already states npm `unknown`, only the root's claim moves, to `incomplete`. No statement about npm or the root says `complete` in any tree.
3. **Spec 1695's baselines were predicted byte-identical; 12 files changed.** Two causes, both missed when the prediction was written:
   - Eight `*.warnings.txt` files: the warning text changed and the dispatcher's line is gone, exactly as point 4 says for this spec's own trees. The prediction for the earlier baselines forgot that they record warnings too. No document among these eight trees changed.
   - `a-lost` (three documents and its warnings): its tree was a cargo project, a readable npm project and a version 1 one, and relied on the version 1 lockfile hiding the readable project as well. That is the defect fixed here, so the tree no longer had an unseen sibling for the root rule to act on (the two visible projects give no pick either way). The tree is now a cargo project and a lone version 1 lockfile in `web/`: the sibling is unseen again, the single-project rule picks the crate, and the pick is withdrawn. The documents differ from the saved ones in one value: the record names `web/package-lock.json` where it named `legacy/package-lock.json`. `h-split`, built from the same tree, is unchanged.
4. **`cataloger_errors/v1-lockfile`**: as predicted (npm packages `web@1.0.0`, `lib@2.1.0`, `legacy@0.9.0`, `old` with no version; the record unchanged; completeness `partial` with `transitive-edges-unresolvable: npm; cataloger-input-unsupported: npm`). Not stated in the prediction: the root-selection warning now lists the two npm projects among those not chosen. The test's assertions that no npm package is present and that the dispatcher warns were changed to the new behaviour.
