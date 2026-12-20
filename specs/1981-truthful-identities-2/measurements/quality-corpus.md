# Quality corpus (T028)

`quality-corpus.yml` dispatched on the branch head `b1f118403` (run
50563799942): 18 of 18 targets in band, "No violations. Every measured value
is inside its authored range (or unranged)." No band in
`xtask/corpus/quality-corpus.toml` moved, so none is re-authored.

Against main's nightly at `8feffa130` (run 50439109925), the two predicted
targets:

| Target | Main | Branch | Prediction (R8) |
|---|---|---|---|
| `pants-backend-ai` | 281 packages, sbomqs 7.19, 651 edges | 270 packages, sbomqs 7.23, 651 edges | reconciliation merges. 11 fewer packages; that all 11 are merges is inference, not checked name by name (the artifact holds no documents) |
| `python-pytorch` | 313 packages, sbomqs 5.86, `partial` | 313 packages, sbomqs 5.86, `partial` | `declarations-unread: N gradle` added; no component change |

The run's artifact holds the table, not the documents, so pytorch's C105 was
measured locally: a sparse checkout of the corpus pin `2b3ec34829036a65cd9d1398ea72a0167dc37470`
holding only its Gradle files (`/*.gradle`, `/gradle.properties`, `/android/`;
7 `build.gradle`/`settings.gradle` files). The Gradle reader reads only
those, so the count is the full tree's.

- **Main:** 4 Maven components; C105 `orphaned-components-detected: 41 …; transitive-edges-unresolvable: generic, maven`.
- **Branch:** the same 4; C105 gains `declarations-unread: 7 gradle`, and C341
  lists the 7: concatenations such as `'junit:junit:' + rootProject.junitVersion`
  and `'com.facebook.fbjni:fbjni-java-only:' + rootProject.fbjniJavaOnlyVersion`
  in `android/pytorch_android/build.gradle`.
