# Corpus, quality and bench (T014)

macOS arm64, 2026-12-24. Predicted (`predictions.md`): no change. Both corpora scan with `--root-name` (`corpus_harness_195/harness.rs:291`, `xtask/src/quality/measure.rs:43`), which overrides every inferring rule.

- **Corpus** (`scripts/corpus-diff-local.sh 675047c`, this layer only): `no golden differs`. NOT COVERED here: the three `hpack-hs-*` and three `nix-closure-*` targets.
- **Quality** (18 targets, base and branch binaries, compared whole): 0 of 18 differ.
- **Bench:** the bench scans also pass `--root-name`; no root-selection input is reachable. Predicted (not measured): no change.
