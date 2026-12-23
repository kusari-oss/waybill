# Corpus, quality and bench (T016)

macOS arm64, 2026-12-23. Prediction: none changes (no Helm input).

- **Corpus** (`scripts/corpus-diff-local.sh`, HEAD's working tree against the merge base `90c29ff`): `no golden differs`, exit 0. NOT COVERED here: the three `hpack-hs-*` targets and three `nix-closure-*` targets; CI's final run checks them.
- **Quality** (18 cached targets, the harness's invocation, compared whole after masking serial number, timestamps and version, against spec 1995's head scans, which are main `90c29ff`'s source): 0 of 18 differ. The same comparison found 12 differing targets in spec 1995, so it can fail.
- **Bench:** no fixture in the fixtures cache holds a `Chart.yaml` or a `charts/*.tgz` (0 of each); nothing to compare.
