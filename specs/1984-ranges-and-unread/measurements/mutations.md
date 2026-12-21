# Mutations (T029, 2026-12-21)

Spec 1983's runner (`mutations/run.py`), the plan's decision points (`mutations/mutations.py`). Tests selected per tasks.md: `--bins --test declared_ranges --test post_move_reader_fixes -E 'test(/spec1984/) | binary_id(waybill::declared_ranges) | binary_id(waybill::post_move_reader_fixes)'`.

- **Positive control:** the filter with nothing mutated runs 58 tests (12 `declared_ranges`, 42 `post_move_reader_fixes`, 4 `spec1984` unit tests), all passing.
- **Result:** 27 mutations; 26 killed, 1 equivalent. Each file was restored with a copy (new mtime), and `git status` showed only this spec's files afterwards.

| ID | Mutation | Result | Failing tests |
|---|---|---|---|
| R01 | composer = and == are not stripped | KILLED | `spec1984_exact_requirements`, `us1_exact_versions_keep_their_version_without_the_operator` |
| R02 | Gradle's strict v!! is not stripped | KILLED | `spec1984_exact_requirements`, `us1_exact_versions_keep_their_version_without_the_operator` |
| R03 | [v] is not stripped | KILLED | `spec1984_exact_requirements`, `us1_exact_versions_keep_their_version_without_the_operator` |
| R04 | [a,b] is taken as exact | SURVIVED: equivalent | none |
| R05 | unspecified is a version | KILLED | `spec1984_requirements_that_are_no_version` |
| R06 | whitespace does not mark a range | SURVIVED, then KILLED after a test was added | `spec1984_requirements_that_are_no_version` |
| R07 | a + segment (1.+) is a version | KILLED | `spec1984_requirements_that_are_no_version`, `us1_ranges_and_dynamic_versions_are_versionless` |
| R08 | any + marks a range (1.2.3+build) | KILLED | `spec1984_exact_requirements`, `us1_exact_versions_keep_their_version_without_the_operator` |
| R09 | a version must start with a digit (r09) | KILLED | `spec1984_exact_requirements`, `us1_exact_versions_keep_their_version_without_the_operator` |
| R10 | composer branches are versions | KILLED | `spec1984_requirements_that_are_no_version`, `us1_ranges_and_dynamic_versions_are_versionless` |
| R11 | Maven dynamic keywords are versions | KILLED | `spec1984_requirements_that_are_no_version`, `us1_ranges_and_dynamic_versions_are_versionless` |
| R12 | helm partial 1.2 is exact | KILLED | `spec1984_requirements_that_are_no_version`, `us1_ranges_and_dynamic_versions_are_versionless` |
| D01 | pub | KILLED | `us1_ranges_and_dynamic_versions_are_versionless`, `us1_two_declarations_keep_both_requirements_and_files` |
| D02 | composer | KILLED | `us1_exact_versions_keep_their_version_without_the_operator`, `us1_ranges_and_dynamic_versions_are_versionless`, `us1_two_declarations_keep_both_requirements_and_files` |
| D03 | helm | KILLED | `us1_ranges_and_dynamic_versions_are_versionless` |
| D04 | Kotlin DSL | KILLED | `us1_ranges_and_dynamic_versions_are_versionless` |
| D05 | maven, resolved value | KILLED | `us1_exact_versions_keep_their_version_without_the_operator`, `us1_maven_and_nuget_ranges_say_why`, `us1_ranges_and_dynamic_versions_are_versionless`, `us1_two_declarations_keep_both_requirements_and_files` |
| D06 | maven, transitive seeds | KILLED | `us1_exact_versions_keep_their_version_without_the_operator`, `us1_maven_and_nuget_ranges_say_why`, `us1_ranges_and_dynamic_versions_are_versionless`, `us1_two_declarations_keep_both_requirements_and_files` |
| D07 | nuget | KILLED | `us1_exact_versions_keep_their_version_without_the_operator`, `us1_maven_and_nuget_ranges_say_why`, `us1_ranges_and_dynamic_versions_are_versionless`, `us1_two_declarations_keep_both_requirements_and_files` |
| T01 | maven range C151 | KILLED | `us1_maven_and_nuget_ranges_say_why` |
| T02 | nuget range C151 | KILLED | `us1_maven_and_nuget_ranges_say_why` |
| C01 | conanfile.txt [test_requires] is not a section | KILLED | `us2_conanfile_txt_reads_test_requires` |
| C02 | conanfile.py test_requires = [...] is not matched | KILLED | `us2_conanfile_py_reads_a_spaced_range_and_test_requires` |
| C03 | the list ends at a ] inside quotes | KILLED | `spec1984_list_elements`, `us2_conanfile_py_reads_a_spaced_range_and_test_requires` |
| N01 | path-outside-scan-root is not counted | KILLED | `spec1984_every_reason_is_counted`, `us3_a_path_outside_the_root_counts_too` |
| N02 | compositions keeps pip, not pypi | KILLED | `us3_a_path_outside_the_root_counts_too`, `us3_pip_unread_requirements_lower_completeness` |
| U01 | Maven keeps the first declaration's range only | KILLED | `us1_two_declarations_keep_both_requirements_and_files` |

## The survivors

- **R06** (whitespace does not mark a range) survived the first run: every case with whitespace also held another range character. A hyphen range has none, so the unit table gains composer `1.0 - 2.0` and helm `1.2.3 - 1.4.5` (whose core has three parts, so the helm part count does not catch it). Rerun: killed.
- **R04** (`[a,b]` taken as exact) is equivalent: stripping the brackets of `[1.0,2.0]` leaves `1.0,2.0`, and `,` is a range character, so `exact` returns `None` either way. No input tells the mutant apart; no test is added.

## Also mutated, by hand (T023/T028)

- **pub keeps dropping a declaration whose package URL it has seen** (`dart.rs`, main's `if seen_purls.insert(…)` restored): `us1_a_lockless_declaration_of_a_locked_package_cites_its_file` fails (`b/pubspec.yaml not in ["a/pubspec.lock"]`). Restored with `cp`.
