# Local corpus diff (T017)

2026-12-20, `scripts/corpus-diff-local.sh` on macOS: the working tree (this branch after T016's ranking change) against the merge base `ce6aa7f`.

## Result

Exit 1, with exactly one target's goldens differing:

```text
goldens that differ:
  maven-guice/cdx.json
  maven-guice/spdx-2.3.json
  maven-guice/spdx-3.json
```

NOT COVERED here, as on main (only CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`. None has a Maven input.

## Verified with `check.py`

`check.py`'s masked comparison and positive check, applied to the two local runs' `maven-guice` documents:

| Format | Outside the masked components | Positive check | Unmasked control |
|---|---|---|---|
| `cdx.json` | equal | truth test → runtime; error_prone_annotations optional → runtime | reported |
| `spdx-2.3.json` | equal | same | reported |
| `spdx-3.json` | equal | same | reported |

- **Masked:** `pkg:maven/com.google.truth/truth` (predicted, research M4) and `pkg:maven/com.google.errorprone/error_prone_annotations` (found at T016, `real-trees.md`).
- **One addition to the masking:** the first SPDX 3 comparison failed on three `LifecycleScopedRelationship`s with scope `test` whose only target was `truth`. On main, three packages depend on `truth` at test scope; with `truth` runtime, those edges are plain `dependsOn`. Masking `truth` left the test relationships empty on the base side only. `check.py` now drops a relationship whose every target is masked.
  - **Control:** a relationship emptied of an unmasked target is still reported.

`asm`, which a strict use of the deduplicator's rule would have made `test`, is unchanged, after the ranking decision (spec, implement session).
