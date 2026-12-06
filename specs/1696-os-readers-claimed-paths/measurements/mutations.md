# Mutations (SC-006)

`python3 -I -B specs/1696-os-readers-claimed-paths/measurements/mutate.py <out>`: each mutation is one edit, the named tests are run, and the file is restored with `cp` and checked with `cmp`. A mutation that does not compile, or for which no test ran, is an error in the script. Run on the branch at `c55e01b5` plus the tests added below.

35 mutations: 34 caught, 1 not.

| # | Mutation | Result | One test that failed |
|---|---|---|---|
| M1 | maven does not read claims | caught by 14 of 113 tests run | `the_claim_declarations_are_the_expected_ones` |
| M2 | go_binary does not read claims | caught by 10 of 113 tests run | `the_claim_declarations_are_the_expected_ones` |
| M3 | a claims reader is admitted with a claiming cataloger after it | caught by 2 of 113 tests run | `a_claims_reader_with_one_producer_after_it_is_rejected` |
| M4 | OS claims do not reach the OS set | caught by 3 of 113 tests run | `os_claims_reach_both_unions_and_other_claims_one` |
| M5 | other claims reach the OS set too | caught by 2 of 113 tests run | `an_untaken_cataloger_lands_in_the_remainder_with_every_kind` |
| M6 | OS claims do not reach the shared set | caught by 9 of 113 tests run | `a_claims_reader_sees_the_claims_before_it_and_nobody_else_does` |
| M7 | a lost claiming cataloger is not recorded against a reader | caught by 8 of 113 tests run | `a_lost_claim_producer_is_recorded_against_each_reader` |
| M8 | a lost cataloger that does not claim is recorded against a reader | caught by 10 of 113 tests run | `a_lost_cataloger_that_does_not_claim_is_not_recorded_against_a_reader` |
| M9 | undeclared claims are accepted | caught by 1 of 92 tests run | `undeclared_claims_discard_the_output` |
| M10 | a cataloger that does not read claims is handed them | caught by 1 of 92 tests run | `a_claims_reader_sees_the_claims_before_it_and_nobody_else_does` |
| M11 | a claims reader is handed the OS claims only | caught by 2 of 113 tests run | `a_claims_reader_sees_the_claims_before_it_and_nobody_else_does` |
| M12 | dpkg returns no claims | caught by 7 of 21 tests run | `a_database_inside_an_archive_is_unchanged` |
| M13 | apk returns no claims | caught by 2 of 21 tests run | `a_tree_with_two_databases_is_unchanged` |
| M14 | pacman returns no claims | caught by 1 of 21 tests run | `a_pacman_tree_is_unchanged` |
| M15 | rpm returns no claims | **survived** (21 tests run) |  |
| M16 | opkg returns no claims | caught by 1 of 21 tests run | `an_opkg_tree_is_unchanged` |
| M17 | the ipk reader returns no claims | caught by 1 of 21 tests run | `a_jar_an_ipk_installs_is_unchanged` |
| M18 | the ipk reader's claims are OS claims | caught by 1 of 113 tests run | `the_claim_declarations_are_the_expected_ones` |
| M19 | an unreadable database is a known gap | caught by 5 of 113 tests run | `an_unlistable_pacman_database_is_recorded` |
| M20 | an unsupported database format is a failure | caught by 1 of 113 tests run | `a_berkeley_db_rpm_database_is_a_known_gap` |
| M21 | dpkg swallows a read error | caught by 3 of 21 tests run | `an_unreadable_database_withdraws_an_inferred_root` |
| M22 | apk swallows a read error | caught by 1 of 21 tests run | `an_unreadable_apk_opkg_or_rpm_database_is_recorded` |
| M23 | pacman swallows a read error | caught by 1 of 21 tests run | `an_unlistable_pacman_database_is_recorded` |
| M24 | opkg swallows a read error | caught by 1 of 21 tests run | `an_unreadable_apk_opkg_or_rpm_database_is_recorded` |
| M25 | rpm swallows an unreadable sqlite file | caught by 1 of 21 tests run | `an_unreadable_apk_opkg_or_rpm_database_is_recorded` |
| M26 | rpm swallows a Berkeley DB database | caught by 1 of 21 tests run | `a_berkeley_db_rpm_database_is_a_known_gap` |
| M27 | the dpkg record names no file | caught by 3 of 21 tests run | `an_unreadable_database_withdraws_an_inferred_root` |
| M28 | a registry that cannot be built records nothing | caught by 1 of 92 tests run | `a_registry_that_cannot_be_built_records_every_cataloger` |
| M29 | the os-release identifier does not reach the readers | caught by 1 of 21 tests run | `a_tree_with_two_databases_is_unchanged` |
| M30 | the pip cataloger returns no record owners | caught by 1 of 21 tests run | `a_go_binary_a_wheel_owns_is_unchanged` |
| M31 | go_binary ignores the record owners | caught by 1 of 21 tests run | `a_go_binary_a_wheel_owns_is_unchanged` |
| M32 | the opkg ambiguity is not returned | survived the first run (88 tests); caught after a test was added | `the_moved_readers_other_results_reach_the_result` |
| M33 | the maven scan-target coordinate is not returned | survived the first run (175 tests); caught after a test was added | `the_moved_readers_other_results_reach_the_result` |
| M34 | go_binary returns no main modules | caught by 2 of 94 tests run | `a_real_go_binary_is_unchanged` |
| M35 | the OS-package entries are not taken first | survived the first run (113 tests); caught after a test was added | `the_os_package_entries_come_first_in_the_order_the_readers_ran` |

## The first run's four survivors

- **M32** (the opkg ambiguity is not returned) and **M33** (the maven scan-target coordinate is not returned): no test checked that either reaches `read_all`'s result. Added `the_moved_readers_other_results_reach_the_result` (`package_db/mod.rs`): a tree with an SDK environment script beside `etc/init.d`, and a jar named after one of three coordinates it embeds. Both are caught on the rerun.
- **M35** (the five pre-walk readers' entries taken in reverse order): no document shows it, because components are sorted on the way out (`order.md` measured the same thing at the base commit). FR-012 is about the entry list, so `the_os_package_entries_come_first_in_the_order_the_readers_ran` checks that list. Caught on the rerun.
- **M15** (the rpm reader returns no claims): **not caught, and not equivalent.** Killing it needs an rpm database whose packages carry file lists. The four sqlite rpm databases in the fixture cache (`rpm/{rocky,rhel,opensuse,amzn}-image`) were each scanned: 11 packages and 0 claimed paths every time, because they use the fixture row shape, which has no file list. The rpm reader's own unit tests do not exercise claim collection with real headers either, so this gap is older than this change. What does hold for rpm: its claims go through the same `with_os_claims` call and the same dispatcher path as dpkg, apk, pacman and opkg, whose equivalents M12, M13, M14 and M16 are caught; and the `rpm` baseline (a digest) is unchanged. A database with header blobs in the fixture repository would close it.

## What the list covers

- The two readers' declarations (M1, M2), the order rule (M3), where each kind of claim goes (M4, M5, M6, M18), what a reader is handed (M10, M11), the lost-producer record (M7, M8), undeclared claims (M9).
- Each reader's claims (M12 to M17) and each reader's read error (M21 to M26, M27), the two new reasons' kinds (M19, M20), the registry that cannot be built (M28).
- What else travels: the `os-release` identifier (M29), pip's record owners (M30, M31), the opkg ambiguity (M32), the maven coordinate (M33), go_binary's main modules (M34), entry order (M35).
