# Baselines (FR-006, FR-007)

Saved at the base commit by `WAYBILL_UPDATE_POST_MOVE_BASELINE=1 cargo nextest run -p waybill --test post_move_reader_fixes`, then re-run without the variable: 18 tests, 18 passed. Each tree is scanned three times and the results must be identical; the three formats must hold the same packages. A baseline is five files: three masked documents, the WARN lines as a sorted set, and the exit status.

| Tree | Shows |
|---|---|
| `npm-v3-then-v1`, `npm-v1-then-v3` | a current and an old project, each sorting first once |
| `npm-v1-alone`, `npm-v1-with-yarn`, `npm-v1-workspace`, `npm-two-v1` | the old project alone, beside a `yarn.lock`, as a workspace root, and twice |
| each of the six with `-removed` | the same tree without its version 1 lockfile: the prediction for what the projects contribute |
| `erlang-sub-with-loss`, `-removed` | the #1866 tree, no named root |
| `erlang-umbrella`, `erlang-flat`, `erlang-config-only` | Erlang trees with no loss |
| `failing-reader` | a reader failure (Helm) for the exit status |
| `other` | none of the above |

Masks: the scan root is `<root>`; an archive scratch directory is `<archives>`.

## Committed files this change can alter (FR-006)

Searched: every file under `waybill-cli/tests/fixtures` holding `unsupported-lockfile-version`, every test that writes a `lockfileVersion` 1 `package-lock.json`, and every fixture with a `pkg:hex` component or an `.app.src`.

| File or test | Holds | Predicted |
|---|---|---|
| `tests/fixtures/cataloger_errors/v1-lockfile.*` (4 files) | a cargo project, a version 3 npm project and a version 1 npm project with a `package.json` | **changes** (see `predictions.md`) |
| `tests/cataloger_errors.rs`, the tar case | a version 1 project inside a tar | the tar's project is now read as one with no lockfile; the record is unchanged. The test's assertions are checked, no baseline file |
| `tests/fixtures/root_when_reader_lost/*-lost.*`, `c-`, `d-`, `e-`, `f-` (10 trees) | a version 1 lockfile as the "project the scan did not see" | **unchanged**, after the test's helper stops writing a `package.json` beside the lockfile (see below) |
| `tests/polyglot_legacy_lockfile_robustness.rs` | asserts exit 0, the C/C++ component present, and a warning containing `package-lock.json v1 unsupported` | passes unchanged; the new warning keeps that phrase |
| format goldens, `public_corpus/` | no version 1 lockfile, no Erlang project | unchanged |

**Spec 1695's helper.** Its trees used a version 1 project *with* a `package.json` to stand for a project the scan did not see. After this change such a project is seen (it contributes its main module), so those trees would stop testing what they were written to test. The helper now writes the lockfile alone. Checked at the base commit, before any source change: with the helper changed, all 17 tests of `root_when_reader_lost` pass against their saved baselines, so the baselines are byte-identical with and without the `package.json`.
