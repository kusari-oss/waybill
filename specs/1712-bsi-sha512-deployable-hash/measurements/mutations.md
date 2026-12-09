# Mutations (spec 1712, T024)

`mutate.py` applies each mutation alone, runs the named test, and restores the file with a copy compared byte for byte (never git). Run on the branch after US1, US2 and US3.

| | Mutation | Result | Killed by |
|---|---|---|---|
| (a) | a builder (file-level binaries) drops the SHA-512 | killed | `bsi_sha512_deployable_hash::s1712_us1_every_file_component_carries_both_digests` |
| (b) | the SHA-512 is computed from the hex SHA-256 instead of the bytes | killed | same |
| (c) | the file tier omits its SHA-512 | killed | same |
| (d) | CycloneDX ignores the profile | killed | `s1712_us2_profile_places_each_file_components_hash` |
| (e) | placement emitted without the profile | killed | `s1712_us2_no_profile_no_placement_and_spdx23_unchanged` |
| (f) | the `distribution` reference carries the SHA-256 | killed | `s1712_us2_profile_places_each_file_components_hash` |
| (g) | a placement on a non-file component (`deployable` returns Package for anything with a source path) | **survived first**, then killed | `s1712_us2_no_placement_on_lockfile_packages` (added) |
| (h) | an SPDX 3 distribution file for file-tier components | killed | `s1712_us2_profile_places_each_file_components_hash` |
| (i) | `url` not percent-encoded | killed | same |
| (j) | C262 missing (CycloneDX) | killed | same |
| (k) | I17's SHA-512 check removed | killed | `corpus_harness_self_tests::…::a_missing_repeated_or_differing_sha512_fails` |

**(g) survived the first run.** None of the profile test's trees holds a non-file component with a source path: their other components are the root and link-only soname stand-ins. A placement on a non-file component therefore could not appear there. The added test scans the `lockfile_sha512` tree, whose npm packages have both a source path (the lockfile) and a SHA-512 (its `integrity`). Its two control assertions check that both are present, so the test can fail. It passes on the branch and kills (g).

**(l) FR-002 (one read per file): verified by code review, not by a test.** The planned test counted opens of a file, but discovery already opens every candidate to read its magic before it is hashed (`binary/discover.rs`, unchanged since spec 1709). An open count cannot tell one hashing read from two. The review, `grep -rn "digest_file(\|digests(&\|Sha512::"` over `waybill-cli/src/scan_fs`:
- every site that hashes a file component calls `entry::digests(&bytes)` (bytes already in memory: `binary/mod.rs` prepare stage, twice, one per branch) or `entry::digest_file(path)` once;
- the `digest_file` sites are static libraries (`hash_files`), archives, the file tier, the artifact walker and Pants shell scripts;
- `digest_file` reads the file once, feeding each 64 KiB chunk to both hashers;
- no file component's site computes either digest any other way.

T023's `no512` variant keeps the same reads with no SHA-512 work and has the same `prepare_wall_ms` as the base (8509 against 8668 ms, medians). An extra read would not show up there either, so the timing is consistent with FR-002 but does not prove it.
