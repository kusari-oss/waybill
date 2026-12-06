# What the scan's outer function still does (FR-015)

Written from `scan_fs/mod.rs::scan_path` on this branch, in order, from the point where the readers and the binary tier have returned. It is the starting point for the file tier, the archive descent and #1484. Classes: **copy** (one value from the result into a local the function returns), **join** (binary-tier results combined with entries other readers produced), **pass** (a step over the whole entry or component list), **tier** (a part of the scan that finds things and is not behind the interface).

| # | Step | Class |
|---|---|---|
| 1 | Set three environment variables from its own arguments (deep hash, the two rpm settings) and build the context | scan-wide input |
| 2 | `read_all_for_scan`: the dispatcher over the 40 package readers and the binary tier | the dispatcher |
| 3 | About 25 values copied from the result's diagnostics into locals (submodule coverage, CMake coverage and links, Go coverage and settings, Helm mode, pants and Haskell and gradle summaries, the scan-target coordinate, divergences, the lost-reader list, the BUILD files) | copy |
| 4 | Take the binary tier's result; decide what the tree is if the tier did not run; append its entries after the readers' entries | join |
| 5 | C228 from the embedded-path findings; one INFO line for skipped test inputs | copy |
| 6 | `installed_lib::resolve::resolve`: the install records joined to binary file components and embedded-path findings; its entries spliced in before the binary entries; C226's inputs | join |
| 7 | `library_identity::reconcile` and `reconcile_fingerprints` over all entries | pass |
| 8 | `binary::owned::attach`: owned binaries placed under their Python package; C230 | join |
| 9 | Append the archives' own file components | join |
| 10 | Whole-inventory evidence per ecosystem (spec 1677) | pass |
| 11 | Build the name-to-PURL indexes (flat, resolve-scoped, lock-scoped, and their case-folded twins) | pass |
| 12 | The apk and rpm per-package file lists and deep hashes | pass |
| 13 | Convert entries to components and their declared dependencies to edges, with the per-ecosystem rules (cross-ecosystem matching, full-PURL depends, Go cache-ZIP handling) | pass |
| 14 | Lifecycle scope rewritten onto edges | pass |
| 15 | Flake inputs attached to the project that builds them; requirements attached to their owner; CMake searches, fetches, compile edges, link directories and in-tree projects wired | pass (several, each ecosystem-specific) |
| 16 | Design-tier and source-tier reconciliation (milestone 191) | pass |
| 17 | `pants_go::enrich` with the BUILD files | pass |
| 18 | Cross-PURL canonicalisation and the Maven de-duplication | pass |
| 19 | Tag main modules with their workspace; finalise cross-ecosystem edges; requirements at the scan root | pass |
| 20 | Build the result, which carries what the binary tier decided the tree is, for the test-scope pass | result |

After `scan_path` returns, the scan command (`scan_cmd::execute`) runs, among its own passes: the **archive descent** (a scan of each tar the binary tier's walk found, merged into the result); the **test-scope pass** (spec 1533), with the inputs `scan_path` returned; and the **file tier** (files no component accounts for), which it calls itself, for the scan and again for each archive it opens. (Checked by searching for each call: neither the file tier nor the test-scope pass is called from `scan_path`.)

## What this says for the next slices

- Steps 4, 6, 8 and 9 are the binary tier's joins. They are in the outer function because each edits or reads entries other readers produced. They are the same kind of step as `read_all`'s cross-reader passes (`specs/1697-last-four-readers/measurements/read-all-steps.md`, steps 8 to 10), and belong to #1484.
- The file tier and the archive descent are the two tiers still outside the interface, and both are called from the scan command, not from `scan_path`. The file tier works from the resolved components, after the passes above; the descent needs the archives the binary tier found, which now arrive as a fact.
- Steps 13 to 19 hold most of the ecosystem-specific logic that is not in a reader.
