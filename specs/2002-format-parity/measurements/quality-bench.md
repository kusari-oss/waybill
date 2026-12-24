# Corpus, quality and bench (T014)

macOS arm64, 2026-12-24. Predicted (`predictions.md`): no golden or quality change; the parity extractors write no document.

- **Corpus** (`scripts/corpus-diff-local.sh 6471d2d`, this layer only): `no golden differs`. The two runs fail the same 7 targets: the six NOT COVERED here (`hpack-hs-*`, three `nix-closure-*`), and `nix-closure-moat`, whose golden is Linux-only. So no corpus invariant moved with the extractors.
- **Quality** (18 targets, compared whole against spec 2001): 0 of 18 differ.
- **Bench:** no supplement and no parity check in the bench. Predicted (not measured): no change.
