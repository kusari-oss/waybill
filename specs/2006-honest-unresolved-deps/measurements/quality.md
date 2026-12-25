# Spec 2006: the local corpus diff and the quality targets, against `predictions.md`

## Corpus (`scripts/corpus-diff-local.sh origin/main`, HEAD `7e0f2d192` against `7450483b9`)

The goldens that differ are those of `image-postgres16`, `pants-clojure-polyglot`, `pants-example-django` and `pants-example-python`, in all three formats: the four predicted targets and no other. Six targets are NOT COVERED here (three hpack Haskell, three nix closures); CI checks them, and none has a pypi, deb or opkg C115 in its golden.

Whole documents compared (`jq -S`; SPDX 2.3 annotations also compared as a set per package, since a new annotation shifts the array):
- **`image-postgres16`:** C115 leaves the 10 deb components. No edge, component or composition changes.
- **The three pants targets:** each C115 becomes C349, written as the lock writes it. C104 stays `complete`. Nothing else changes.
- **Not predicted:** the document property `waybill:unresolved-declared-dep-count` (milestone 867's count of C115 names) now counts only the names still in C115: 13 → 0, 8 → 0, 2 → 0, and so on. It follows from C115 shrinking, but `predictions.md` did not name it.

## Quality (`$S/m2004/quality.sh`, main's release binary against the head's)

- **`pants-backend-ai`:** differs as predicted. Its 13 C115 properties become C349, and compositions and dependencies are the same. `waybill:unresolved-declared-dep-count` goes 16 → 0, the same unpredicted property as above.
- **The other 17 targets:** identical.
