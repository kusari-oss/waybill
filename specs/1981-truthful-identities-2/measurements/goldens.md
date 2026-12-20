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
