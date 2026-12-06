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

(Recorded here after the code, before any file is edited to fit.)
