# Mutations (T021)

`mutations.py <log> [ids...]` is spec 1974's runner. It breaks each decision point in turn, runs the named tests, and restores the source byte for byte.

| id | decision point | result |
|---|---|---|
| m01 | the scratch `GOWORK` | killed (5 of 27) |
| m02 | the `-modfile` argument | killed (3 of 27) |
| m03 | the upward `go.work` search | killed (2 of 27) |
| m04 | the `use` rewrite | killed (1 of 27) |
| m05 | the `replace` rewrite | killed (1 of 8) |
| m06 | `GOWORK=off` | killed (1 of 27) |
| m07 | `-buildvcs=false` | killed (4 of 27) |
| m08 | the preflight's scratch-failure skip | survived (0 of 19); equivalent, see below |
| m09 | `cargo metadata --locked` | killed (2 of 20) |
| m10 | the `--locked` refusal parser | killed (3 of 20) |
| m11 | the check's comparison | killed (1 of 19) |
| m12 | the check's exemption of C337's files | killed (1 of 19) |
| m13 | C337's record | killed (1 of 19) |
| m14 | Nix `--no-write-lock-file` | killed (10 of 36) |
| m15 | Gradle `--project-cache-dir` | killed (5 of 13) |

**m08** turns the preflight's `ScratchUnavailable` into success. The classifier then runs its `go mod why` chunks, each of which also fails to get a scratch, because the temporary directory is the same. The chunk path records the same skip reason, `scratch-unavailable`, so the document does not change. The two handlers each cover the other. Removing both together fails `us1_no_scratch_means_the_child_is_not_run` (run by hand), so the skip is guarded. m08 alone is an equivalent mutation for any failure that lasts the scan.
