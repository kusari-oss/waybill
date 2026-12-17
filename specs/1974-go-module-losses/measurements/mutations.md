# Mutations (T017)

`mutations.py <log> [ids...]`: each decision point broken one at a time, running the named tests from `go_module_losses.rs` and the unit tests. The source file is restored byte for byte after each. It is spec 1973's runner, with its summary pattern widened: nextest can print `(N slow)` or `(N leaky)` after `passed`, and spec 1973's pattern then read no failures, which would score a killed mutation as surviving.

| id | decision point | result |
|---|---|---|
| m01 | the descend rule's exclusion | killed (1 of 1) |
| m02 | the Go registration's dot-directory include | killed (1 of 16) |
| m03 | `_` directories filtered again | killed (2 of 17) |
| m04 | no `<name>@v<semver>` cache rule | killed (2 of 17) |
| m05 | no `testdata` rule | killed (2 of 17) |
| m06 | no hidden-directory scope | killed (2 of 21) |
| m07 | the no-`go.sum` path never taken | killed (2 of 25) |
| m08 | no workspace members | survived, then killed (1 of 27) |
| m09 | the residue filter's requirement check | killed (2 of 21) |
| m10 | bare `.` and `..` not directories | killed (2 of 2) |
| m11 | a module's imports use the discovery rule | killed (1 of 1) |
| m12 | the fallback walk skips `.` and `_` again | killed (1 of 1) |

**m08** survived the first run, including the whole-document baseline comparison. For a member under the scan root, the design/source reconciler (milestone 191) folds the member's `design` requirement into the scanned member, so no document changes. Measured by applying m08 and scanning the `workspace-no-gosum` tree: the reconciler logs the fold, and the components equal the unmutated scan's. The skip keeps the reader's own entries true, since a member is built from its directory and not downloaded. A reader-level unit test, `s1974_a_workspace_member_requirement_is_not_an_entry`, now kills it.
