# Corpus regeneration (spec 1670)

Run 46211991943 (`public-corpus.yml`, branch `1670-ghc-compiler-identity`, regen_goldens=true) scanned `50e530e8`. 87 files; 71 byte-identical. The 16 that differ are the 15 below and `hpack-hs-temporal-sdk/spdx-3.json`, the known #1738 `Organization "Microsoft"` element, not committed.

"other diff: none" means the regenerated document with its C249 entry removed is JSON-equal to main's golden. Purl sets were extracted per format, `LC_ALL=C sort -u`, and diffed.

| target | format | C249 compilers | other diff | purls main→branch | pkg:hackage main→branch |
|---|---|---|---|---|---|
| nix-closure-moat | cdx | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 1640→1640 (diff lines 0) | 187→187 |
| nix-closure-moat | spdx-2.3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 1640→1640 (diff lines 0) | 187→187 |
| nix-closure-moat | spdx-3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 1640→1640 (diff lines 0) | 187→187 |
| nix-closure-openai | cdx | `["ghc-9.6.6","ghc-binary-9.2.4"]` | none | 1383→1383 (diff lines 0) | 292→292 |
| nix-closure-openai | spdx-2.3 | `["ghc-9.6.6","ghc-binary-9.2.4"]` | none | 1383→1383 (diff lines 0) | 292→292 |
| nix-closure-openai | spdx-3 | `["ghc-9.6.6","ghc-binary-9.2.4"]` | none | 1383→1383 (diff lines 0) | 292→292 |
| nix-closure-shellcheck | cdx | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 2096→2096 (diff lines 0) | 382→382 |
| nix-closure-shellcheck | spdx-2.3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 2096→2096 (diff lines 0) | 382→382 |
| nix-closure-shellcheck | spdx-3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 2096→2096 (diff lines 0) | 382→382 |
| nix-closure-slack-web | cdx | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 1260→1260 (diff lines 0) | 327→327 |
| nix-closure-slack-web | spdx-2.3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 1260→1260 (diff lines 0) | 327→327 |
| nix-closure-slack-web | spdx-3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 1260→1260 (diff lines 0) | 327→327 |
| nix-closure-slacklinker | cdx | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 2949→2949 (diff lines 0) | 428→428 |
| nix-closure-slacklinker | spdx-2.3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 2949→2949 (diff lines 0) | 428→428 |
| nix-closure-slacklinker | spdx-3 | `["ghc-9.10.3","ghc-binary-9.8.4"]` | none | 2949→2949 (diff lines 0) | 428→428 |
