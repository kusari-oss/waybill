# Census: records the link half makes Optional (SC-001)

## Method

Events: `tracing::debug!` on target `waybill::cmake_conditions`, at a log-only
commit (scope unchanged):

- `kind="link"`: one per distinct link with conditions (file, name,
  conditions, eval), after dedup. Fields: `subject` (the linked name), `file`,
  `category`, `eval`, `function_body`, `conditions`.
- `kind="link-record"`: one per installed-library record whose links are all
  inside blocks. Fields: `subject` (PURL), `versioned`, `category`, `eval`
  (aggregate: holds > platform > unknown > does-not-hold), `function_body`,
  `search_required` (a package search already requires the record, so its
  scope is the search half's), `would_change` (a link runs and no search
  requires it), `conditions`.

**The fixture repository's summariser** (`kusari-sandbox/waybill-fixture-therock-sdk`,
`census/conditions.py`, read 2026-12-04): it keeps every event on the target
that has `kind` and `eval`, and tallies them by (kind, category, eval) in
`by_kind_category_eval` and the step summary. Its other fields (versioned,
would-change) are computed for `fetch` and `search` only. The workflow
(`census-conditions.yml`) uploads the whole `out/` directory, including the
raw scan log `out/scan-<target>.log`. So no change to the fixture repository
is needed: the (kind, category, eval) table comes from the summariser, and
the per-record figures (`would_change`, versioned, function body) from the
uploaded logs, tallied with `measurements/census-links.py`.

Matrix: TheRock (submodules), `cmake-nlohmann-json`, `python-pytorch` and
`cpp-mongo`, the quality corpus's CMake targets.

## Probe trees (T013, check of the events)

The 11 probe trees (`probe/probe.sh`), scanned at the log-only build with
`RUST_LOG=waybill::cmake_conditions=debug`, logs concatenated and tallied
with `census-links.py`. This checks the events against the control; it is
not a corpus figure.

- conditional links: 10
- records whose links are all inside blocks: 10
- of those, would change scope: 6 (6 versioned)
- of those, a package search already requires: 1
- records with a function-body link: 1
- records whose links are all in function bodies: 1

| link: category | eval | count |
|---|---|---|
| function-body | holds | 1 |
| option-off | does-not-hold | 2 |
| option-on | holds | 1 |
| platform | holds | 4 |
| superbuild | holds | 1 |
| unknown | unknown | 1 |

| link-record: category | eval | count |
|---|---|---|
| function-body | does-not-hold | 1 |
| option-off | does-not-hold | 2 |
| option-on | holds | 1 |
| platform | holds | 4 |
| superbuild | holds | 1 |
| unknown | unknown | 1 |

Six would change scope: the six in-scope rows of the control
(`if-linux`, `if-unix`, `else-of-win32`, `superbuild`, `option-on`,
`unknown-var`). `search+link-if-unix` is counted but already required by its
search; `option-off`, `function-body` and `search+link-option-off` do not run.
No local TheRock checkout exists, so TheRock is counted only in CI (T014).

## Public corpus (T015)

At the log-only commit the public-corpus goldens are unchanged (the commit
changes no output), so they are the measurement. Counted in
`waybill-cli/tests/fixtures/public_corpus/*/cdx.json` (28 targets), 2026-12-04:

| what | targets with any | total |
|---|---|---|
| C122 `cmake-conditional-link` | 0 | 0 |
| C235 `waybill:cmake-link-conditions` | 0 | 0 |
| installed-library records (C14 `cmake-package-version` or `pkg-config`) | 0 | 0 |
| any `cmake-*` C122 value | 0 | 0 |

The link half acts only on installed-library records, and the public corpus
has none, so this spec cannot change a public-corpus golden. Reproduce:

```sh
cd waybill-cli/tests/fixtures/public_corpus
for f in */cdx.json; do
  jq -r --arg f "$f" '[.. | objects | .properties[]?
    | select(.name=="waybill:source-mechanism" and (.value=="cmake-package-version" or .value=="pkg-config"))]
    | length | "\($f) \(.)"' "$f"
done
```
