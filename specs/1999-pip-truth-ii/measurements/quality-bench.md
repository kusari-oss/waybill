# Corpus, quality and bench (T014)

macOS arm64, 2026-12-23, the branch's work tree on main `a1e1f7d`. Predicted (`predictions.md`): nothing changes. **That prediction was wrong**, because the reconciler census it rested on was broken (`after.md`).

- **Corpus** (`scripts/corpus-diff-local.sh`): **pants-example-django and pants-example-python differ**, all three formats each. Every differing line is an **addition**, and none is a removal. django has 12 components gaining `waybill:requirement-ranges` (48, 72 and 96 added lines in cdx, spdx-2.3 and spdx-3); python has 2 (8, 12, 16). Each range is the component's own `requirements.txt` declaration (`requests>=2.25.1`, `setuptools>=56.2.0,<57`, …), which spec 1981's Pants reconciliation matched to the locked package and the zip then dropped. CI's regeneration is the source of the committed goldens. NOT COVERED here: the three `hpack-hs-*` and three `nix-closure-*` targets.
- **Quality** (18 targets, compared whole against spec 1995's head scans, which main reproduces): **2 of 18 differ**, additions only:
  - **pants-backend-ai:** 122 `waybill:requirement-ranges` added, its own requirements' ranges (`attrs>=25.3`, `janus~=2.0`, …).
  - **python-pytorch:** 1 added (`librosa>=0.6.2 ; …`).
- **Bench:** the bench fixtures (`benchmark/` at `tests/fixtures.rev`) hold no requirements file and no CMake fetch. Predicted (not measured): no change.

## CI regeneration

`public-corpus.yml` `regen_goldens`, run 51490652348, `scanned commit: 4dbe311920b4490d6f18633889b6ca241f0ebd40`, `corpus targets: ran=28 ignored=0`, `test result: ok. 45 passed; 0 failed`. Changed: pants-example-django and pants-example-python, all three formats, as the local diff showed. 252 lines added, 0 removed, all of them `waybill:requirement-ranges` entries: 12 and 2 components in CycloneDX, the same counts as locally. Every other regenerated golden is byte-identical to the committed one.
