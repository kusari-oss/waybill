# Quality corpus and local corpus diff

## Quality corpus (18 targets), base `1c7c432` against the head

Run with `m2004/quality.sh` (each checkout scanned `--offline` with a fresh `HOME`, as xtask quality does). **13 are byte-identical.** Five differ: the five holding a setup.py or a Pipfile.

| Target | What changes |
|---|---|
| `cpp-mongo` | 5 packages added and 1 folded, from the setup.py files of vendored Python tools (`testscenarios@0.4` replaces `@unresolved`; `python-subunit`, `extras` at `0.0.0-unknown`, their versions computed). C341 gains 6 `form-not-read` items. `inputs-without-reader` loses `python-setuptools`. |
| `pants-backend-ai` | No component changes. `inputs-without-reader` loses `src/ai/backend/accelerator/ipu/setup.py`, whose `setup()` call has no literal field this reader reads. |
| `python-ansible` | 2 packages added, both test projects' setup.py files: `pkg:pypi/ansible-collections-python-dist@1.0.0rc2.post3.dev4` and `pkg:pypi/ansible-test-pip-chdir@0`. `inputs-without-reader` (on the base only `test/integration/targets/pip/files/setup.py`) empties. |
| `python-pytorch` | 10 packages added: the test and benchmark extensions' `setup.py` projects (`libtorch-agn-2-*`, `torch-test-cpp-extension`, …). `inputs-without-reader` empties. |
| `uv-meilisearch-python` | The root `setup.py` makes `meilisearch@0.11.1` the scan root's project. With the `Pipfile.lock` attach rule (the maintainer's call), its 29 lock packages are its direct dependencies: 30 edges, depth 2. Without the rule, the first head left 29 of them orphaned (2 edges). The Pipfile's names are all locked, so nothing new comes from it. |

**Bands** (`xtask quality --no-gate`, head binary, #2190's corpus file; `xtask-quality.md`): every value is in band except uv-meilisearch-python's `flat` (expected true, observed false). That is re-authored in `xtask/corpus/quality-corpus.toml`, with the trace beside it. sbomqs rose 6.40 → 6.75 there; cpp-mongo 6.11, pants-backend-ai 7.21, python-ansible 5.81, python-pytorch 6.13.

## Local corpus diff

`scripts/corpus-diff-local.sh origin/main`: no golden differs. Six targets are NOT COVERED here. No corpus checkout holds a setup.py, setup.cfg or Pipfile.
