# Predictions (T006), written before the full suite and the corpus runs

## Suite

- `pip_truth_ii::editable_lines_inside_the_root_read_as_paths`: changed with T002 (the `-e git+…` line is now a component, with an edge from the project). Already updated; no other suite change from #2164 (no `-e` VCS or URL line in any other test or fixture).
- `cmake_build_tree` fixtures: their `build/` directories hold `_deps/*-subbuild/CMakeLists.txt` and a `CMakeCache.txt`, so D7 leaves them out. **No change.**
- `dependency_claims/flat-pipfile-lock`: its `Pipfile` has a `Pipfile.lock` beside it. **No change.**
- No other committed fixture, and no test that writes a tree inline, holds a reader's file under `build`, `dist`, `target` or `out`, or an input of a C348 kind (text search over `tests/fixtures` and `tests/*.rs`). **Prediction: no other test fails.**
- Baselines: none regenerated.

**Missed (found after D8 moved the collection into the shared walk):** the 13 `pre_join_passes/*.log.txt` baselines carry the shared walker's INFO line, which counts registrations (`registered_readers` 45 → 46) and lists each one's dispatch count (`"passed-over": N` added). Regenerated with `WAYBILL_UPDATE_PRE_JOIN_PASSES=1`; `git diff -U0` shows one line changed in each, and no changed line other than `shared walker completed …`. Also not predicted: `repo report` counted the registration's collected names as claims (`repo_report_ecosystems::no_table_entry_names_a_marker_a_reader_already_claims_m924` said `deno.json` was claimed by `passed-over`); `report::census::record_file` now leaves it out, as it leaves out the catch-all content probes.

## Public corpus (CI regeneration)

Changed, in all three formats each, gaining the C348 row (`compose`) and `inputs-without-reader: compose` at the end of C105's reason, and possibly the root's own dependency claim in `compositions[]` (CycloneDX) and SPDX 3's root completeness:
- `hpack-ogmios`, `hpack-ogmios-no-generated-cabal` (their `docker-compose.yml` files, root and `clients/TypeScript/`)
- `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal` (`examples/*/docker-compose.y*ml`)

All four are `partial` today, and stay `partial`. **Every other target: no change.**

## Quality corpus

C104 stays or becomes `partial` and C105 gains the code:
- `cpp-mongo`: `inputs-in-skipped-directories` for its `src/third_party/*/dist/` manifests (29 files by name); `compose` for `buildfarm/docker-compose.yml`.
- `gradle-apache-solr`: `compose`.
- `pants-backend-ai`: `compose`, `python-setuptools`.
- `python-ansible`: `python-setuptools` for `test/integration/targets/pip/files/setup.py` only (`lib/ansible/modules/setup.py` imports nothing from setuptools).
- `uv-meilisearch-python`: `python-setuptools` (its `Pipfile` has a lock).
- `ruby-rails`: `compose` for `.devcontainer/compose.yaml` and `railties/test/fixtures/.devcontainer/compose.yaml`: the readers enter `.devcontainer`.

- `python-pytorch`: `python-setuptools` for 11 of its 13 `setup.py` files (benchmarks and C++ extension tests); not its root one, which imports nothing from setuptools.
- `cpp-mongo` also gains `python-setuptools` (6 `setup.py`, outside its skipped directories).

Counted with a text match of the import lines over directories the scan enters. Every other quality target: no change.
