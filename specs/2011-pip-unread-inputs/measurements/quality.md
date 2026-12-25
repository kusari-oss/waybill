# Quality corpus and local corpus diff

## Quality corpus (18 targets), base `d3e750f` against the head

Run with `m2004/quality.sh` (each checkout scanned `--offline` with a fresh `HOME`, as xtask quality does). Whole documents are compared, with `serialNumber` and `timestamp` removed.

**15 targets are byte-identical.** The three that differ are the three the census predicted (`predictions.md`):

| Target | Predicted | Observed |
|---|---|---|
| `cpp-mongo` | `poetry_requirements.txt` read as `unknown`; `readthedocs-requirements.txt` as `test` | 1 component added, the `test` file's. `poetry_requirements.txt` pins packages `poetry.lock` already has, so 40 lock components gain that file in `source-files` and its ranges, and keep the lock's scope. Orphans fall from 211 to 171, because the file attaches those packages to the project. C105's CPE coverage counts the added component. |
| `pants-backend-ai` | six `tools/*-requirements.txt` read as `unknown` | No component added. Each file pins what its tool's lock pins, so 18 lock components gain the file. One, `mypy`, carries C155 `unknown` beside its lock's non-runtime scope, since the lock entry is not a runtime requirements declaration (D5). It is the one file line that is an exact pin (`mypy==1.18.2`). The other 17 are ranges (`black~=24.8`) and carry no label. *Inference, from where the merge happens: a range is a PURL with no version, which the deduplicator folds into the locked version without the label rule; an exact pin is the same PURL and merges by it. That is how a scoped file's label already behaves.* |
| `python-ansible` | the `test/` files read as `test`; `requirements/constraints.txt` not read | 66 components added, all C155 `test`; the base had 6 `test` components and the head has 71. The unversioned `pkg:pypi/typing-extensions` folds into the now-pinned `4.15.0`. The `requirements` directory joins `waybill:workspaces-detected`, as any directory that holds a requirements file does. |

**Not predicted, and changed before the suite:** the first head took a scope word from any token of a `requirements/<stem>.txt` stem. So ansible's `requirements/sanity.ansible-doc.txt`, the requirements of the `ansible-doc` sanity test, read as `docs` (4 components). The rule now takes only the stem's first token, as `requirements-<word>` does for a file name, and those packages are `test` by their `test/` ancestor. The counts above are from the head after that change.

## Local corpus diff

`scripts/corpus-diff-local.sh origin/main`: **no golden differs**. Six targets are NOT COVERED here (3 hpack, 3 nix closures); only CI checks them.

The empty result was checked against a census of the 25 corpus checkouts in `~/.cache/waybill/corpus`. They hold Python inputs (3 `requirements*.txt` at depth 4 or less, 5 `pyproject.toml`), but no `-r` or `--requirement` line, no `pylock*.toml`, no `requirements/*.txt` and no other-prefix `*requirements*.txt`. The regeneration run is predicted to change no golden.

## On the fixed head (`on_pip_dir`, `predictions.md` "Observed")

The fixture diff and the quality run were repeated. The fixture diff is still 0 of 685 directories. The same 15 quality targets are byte-identical to the base. The three that differ give documents identical to the earlier head's (normalised): `cpp-mongo` 727 components (2 `test`), `pants-backend-ai` 326 (1 `unknown`), `python-ansible` 437 (71 `test`).
