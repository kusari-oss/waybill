# Predictions, written before the full suite, the quality run and the corpus run

## Fixture directories

`fixture-diff.py`, whole documents, base `d3e750f` against the head: **0 of 685 directories change** (`fixture-diff.txt`). This is measured, not predicted, and checked against a census: no fixture holds a `-r` or `--requirement` line, a `pylock*.toml`, a `requirements/` directory or an other-prefix `*requirements*.txt`. The same head binary reads the probe's `pylock-only` tree (two components), so the zero is not a broken binary.

## Full suite

- **Fails:** `scan_dot_directory_manifests::d06_d07_d09_caches_test_suites_and_unlabellable_names_stay_out`. It asserts that `tox-requirements.txt` is not read, the guard #2041 removes (the maintainer's call). The update keeps the test's other assertions and checks the file is read as `unknown`.
- **Passes:** `truthful_identities::us1_a_line_naming_its_own_project_gives_nothing`. Its `requirements/base.txt` is now read, but its one line, `..`, names the file's own project and gives nothing.
- No baseline file changes: no fixture document changes.

## Quality corpus (18 targets)

From a census of each checkout (`find`/`grep`; the files listed in `quality-census.txt`):

| Target | Newly read | Predicted |
|---|---|---|
| `cpp-mongo` | `poetry_requirements.txt`; `src/third_party/.../test/3rdparty/testtools-2.7.1/readthedocs-requirements.txt` | the first file's packages, `unknown`; the second's, `test` (a `test` ancestor) |
| `pants-backend-ai` | six `tools/*-requirements.txt` | their packages, `unknown` (`tools` gives no scope; `pytest` is not the word `test`) |
| `python-ansible` | 14 `test/lib/ansible_test/_data/requirements/*.txt` and 7 `test/sanity/code-smell/*.requirements.txt` | their packages, `test`; `requirements/constraints.txt` not read (D4) |
| the other 15 | nothing new: nlohmann's `cmake/requirements/requirements-*.txt` and pytorch's `.github` and `.ci` files are already read, and pytorch's and pants-backend-ai's `-r` targets are read under their own names (D1) | the same |

## Public corpus

Predicted from the local corpus diff (`scripts/corpus-diff-local.sh`), written into `quality.md` with what it found, before the regen run.

## Observed

**First gate: 11771 tests, 1 failed, not predicted.** `repo_report_census::aggregated_directories_keep_their_counts_m924`, from a design error:
- To find `requirements/<name>.txt`, the first head added `**/*.txt` to the pip reader's walker patterns, since those patterns match a basename. The repository report counts a file matched by a reader's pattern as claimed, so every text file in a tree became one the pip reader claims, and the test's six unclaimed `.txt` files were counted as claimed.
- The fix was not a baseline update. The pattern was removed, and `on_pip_dir`, a directory callback that claims no file, makes a `requirements` directory holding a requirements file a project root.
- The probe's 22 trees give the same output before and after the fix. The fixture diff and the quality run were repeated on the fixed head (`quality.md`).

`truthful_identities` us1 passed, as predicted. `scan_dot_directory_manifests` d06/d07/d09 was updated to the new rule before the suite ran, so its predicted failure was not observed; it passes as updated.
