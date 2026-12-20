# Corpus goldens, regenerated (T031)

`public-corpus.yml` with `regen_goldens` on the branch head `b1f118403` (run
50563797802, Linux) produced 88 golden files, the same set as committed.
Exactly the 9 files the local diff found differ (`corpus-local.md`):
`haskell-language-server`, `pants-example-django` and `pants-example-python`,
each `cdx.json`, `spdx-2.3.json` and `spdx-3.json`.

`check.py` (base `37f369eb0`): 16 changed files, 0 with unpredicted
differences, 0 predicted but unchanged; `--controls` reports all five damages.

One consequence was not in the local comparison, which read component and
metadata properties only: in `pants-example-django`, the 12 merged requirements
were the document's only design-tier components, so `design` leaves the
document's lifecycle phases (CycloneDX `metadata.lifecycles`
`[design, pre-build]` → `[pre-build]`; SPDX 3 `software_sbomType`
`[design, source]` → `[source]`, and the document comment's "Observed lifecycle
phases"). `check.py` now takes these out as consequences and prints them.

**Sequence.** #2084 was landed at `b1f118403` (merge `be28cfd`) before these
goldens and the tests from the mutation round (`mutations.md`) were pushed.
They follow in their own PR, whose read-only corpus run is the final one.

## Regenerated again, after the direct-requirements fix

The first regen's `pants-example-django` root depended on 12 components, not
15: `django`, `pytest` and `requests` were dropped (close-out.md, research R7).
After the fix, `regen_goldens` on `812ec5fc7` (run 50568744016) produced the
same 88 files; only `pants-example-django`'s three differ from the first regen,
as the local diff against main predicted. Its root depends on 15: the 12
reconciled requirements at their locked versions, `mypy`, the resolve anchor
and `get-pants.sh`. `check.py`: 16 changed files, 0 with unpredicted
differences, 0 predicted but unchanged. Its example-django positive check now
also requires the root edge to each locked twin, and reports the first regen's
three missing edges.
