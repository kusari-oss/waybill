# Spec 2007: the local corpus diff and the quality targets, against `predictions.md`

## Corpus (`scripts/corpus-diff-local.sh origin/main`, HEAD `4eb92afdd` against `0999cde16`)

The goldens that differ are those of `hpack-lootbox` and `hpack-lootbox-no-generated-cabal`, in all three formats. Six targets are NOT COVERED here (three hpack Haskell, three nix closures); CI checks them.

In each document, only two things change, the same in all three formats:
- C105 gains `declarations-unread: 3 haskell`;
- C341 gains 3 `form-not-read` items, each a stack git extra-dep's URL in `stack.yaml.lock` (`int-index/caps`, `serokell/base-noprelude`, …).

Components, edges and compositions are unchanged.

**Against the prediction.** The change is the predicted one: 3 git extra-deps in one cached Haskell checkout. The targets are not. `predictions.md` named `hpack-hs-opentelemetry` and its variant, as inference from the checkout's `prepared-no-generated-cabal` directory; the checkout is lootbox's. The opentelemetry targets are NOT COVERED here, and nothing in the census predicts a change for them. The CI regeneration run checks both.

## Quality (`$S/m2004/quality.sh`, main's release binary against the head's)

- **`gradle-bitwarden-android`:** differs as predicted. C341 gains 70 `form-not-read` items from `kotlin_dsl` (`libs.androidx.compose.animation` in `app/build.gradle.kts`, …), and C105 gains `declarations-unread: 70 kotlin_dsl`. C104 stays `partial`. Components, compositions and dependencies are the same.
- **The other 17 targets:** identical.
