# Corpus (local) and quality, on the uncommitted head against `640f6eb`

- **Corpus:** `scripts/corpus-diff-local.sh 640f6ebf9` reports that no golden differs. Head and base each fail the same 7 targets locally: the 6 NOT COVERED (3 hpack, 3 heavy nix closures) and `nix-closure-moat` (its golden is Linux-only). `test result: FAILED. 38 passed; 7 failed` on both sides.
- **Quality:** 0 of 18 targets differ from spec 2002's binary (whole CycloneDX documents, `serialNumber` and timestamp removed).

Both as predicted.
