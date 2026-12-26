# Predictions, written before the full suite and the corpus run

## Fixture directories

`fixture-diff.py`, whole documents, base `1c7c432` against the head: **0 of 685 directories change** (`fixture-diff.txt`). This is measured, both before and after the `Pipfile.lock` attach rule. No fixture directory holds a setup.py, setup.cfg, Pipfile or Pipfile.lock with a project beside it.

## Full suite

- **Fails, then updated:** `passed_over_inputs::inputs_without_reader_are_listed`, which expects `python-setuptools` among C348's kinds (D6 retires it). *Observed before the suite:* it failed exactly so, and is updated to `compose, deno`.
- **`unresolved_reason_universal`:** passes; the two Pipfile strings are locked, and the file count is 22.
- **`scan_nested_req_scope` and `cdx_graph_root_matches_subject`:** each writes a `setup.py`. *Observed before the suite:* both pass. The first's vendored `setup.py` names a project under `tests/`. The second's `setup()` has no arguments, so it names nothing.
- No baseline file changes.

## Quality corpus

From a census (setup.py in cpp-mongo 7, pants-backend-ai 2, python-ansible 2, python-pytorch 13, uv-meilisearch-python 1; Pipfile in uv-meilisearch-python), and the head measured locally (`quality.md`): the same five targets differ and the other 13 are byte-identical. Against #2190's bands, one value fails: uv-meilisearch-python's `flat` (now `false`), re-authored here.

## Public corpus

Local corpus diff: no golden differs. No corpus checkout holds a setup.py, setup.cfg or Pipfile. The regeneration run is predicted to change no golden.
