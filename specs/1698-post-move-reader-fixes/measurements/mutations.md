# Mutations

`python3 -I -B specs/1698-post-move-reader-fixes/measurements/mutate.py <out>`. Each mutation changes one place, runs the named tests, and is reverted with `cp` and confirmed with `cmp`. A mutation that does not compile, or for which no test ran, is an error.

**24 mutations, 24 caught.** One survived the first run:

- **M2, "the v1 `package-lock.json` is read like any other".** No test failed, because the package-lock parser finds nothing in a plain version 1 file (it has no `packages` section), so skipping the file and reading it gave the same entries. The skip matters for a file that says version 1 and carries a `packages` section. Added `s1698_nothing_is_read_from_a_file_that_says_version_1` (with a control: the same file at version 3 is read); M2 was run again and is caught.

| Mutation | Tests that failed |
|---|---|
| M1 one v1 lockfile empties the reader's output again | 5 |
| M2 the v1 package-lock.json is read like any other | 0 on the first run; 1 after the added test |
| M3 the reader names no skipped lockfile | 37 |
| M4 the reader names only the first skipped lockfile | 3 |
| M5 a lockfile with no version field is taken for v1 | 1 |
| M6 the cataloger returns no known gap | 34 |
| M7 the cataloger logs no warning for a skipped lockfile | 7 |
| M8 the dispatcher does not record a known gap | 36 |
| M9 the dispatcher records a known gap without its file | 15 |
| M10 the dispatcher discards an output that reports a known gap | 14 |
| M11 the dispatcher marks a cataloger with a known gap as lost | 1 |
| M12 a known gap does not give the status | 5 |
| M13 a failure does not give the status | 2 |
| M14 input-unavailable alone gives the status | 1 |
| M15 the status is given without the flag | 35 |
| M16 the flag is ignored | 5 |
| M17 the variable is not read | 1 |
| M18 the status is 1, the status of a scan that wrote nothing | 6 |
| M19 a split scan returns 0 whatever was lost | 1 |
| M20 the status is returned before the documents are written | 4 |
| M21 the Erlang hint is not set | 3 |
| M22 the Erlang hint names the src directory | 4 |
| M23 the Erlang hint is set for a descriptor outside src | 2 |
| M24 the Erlang hint names the scan root's parent side (two levels up) | 3 |

Not mutated, with the reason: the `KnownGap` type cannot be given a failure reason (it does not compile; there is nothing to run).
