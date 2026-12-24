# Corpus, quality and bench (T014)

macOS arm64, 2026-12-24.

- **Corpus** (`scripts/corpus-diff-local.sh ac836de`, this layer only): **1 golden differs, as predicted**: `image-postgres16/spdx-2.3.json`, one line. `"name"` goes from `image@sha256:5016977addc7…` (the hash of the `manifest.json` waybill wrote saving the pull) to `docker.io/library/postgres@sha256:4c9405bd…`, the pinned reference. Its `cdx.json` and `spdx-3.json` are byte-identical: both name the document from `--root-name`. NOT COVERED here: the three `hpack-hs-*` and three `nix-closure-*` targets.
- **Quality** (18 targets, compared whole against spec 2000's head): 0 of 18 differ.
- **Bench:** no image scan without tags, no clean checkout, and no placeholder whose directory names a component. Predicted (not measured): no change.

## CI regeneration

`public-corpus.yml` `regen_goldens`, run 51529971356, `scanned commit: 34b16ab067061cb111feddb7ad0ad35a8bad91a8`, `heavy nix-closure targets: no`, `corpus targets: ran=25 ignored=0`, `test result: ok. 42 passed; 0 failed; 3 filtered out`. Changed: `image-postgres16: spdx-2.3` only, the one line predicted. Installed as the artifact holds it.
