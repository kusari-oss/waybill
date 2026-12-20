# Mutations (T021)

2026-12-20, after PR #2097 opened and while its golden regeneration ran in CI. `mutations/run.py` applies each mutation in `mutations/mutations.py` to `maven.rs` and runs the spec's tests. It reverts the file with `shutil.copy` (a new mtime, so cargo rebuilds), and checks the revert byte for byte.

**Tests run per mutation:** an `-E` filterset, `test(/spec1982/) | binary_id(waybill::maven_effective_pom) | binary_id(waybill::maven_declaring_files)`. That is 23 tests at the first round. Positive control: on the unmutated tree the filter selects 4 unit tests, 16 suite tests and 3 `maven_declaring_files` tests, and all pass. Each mutation took 19 to 44 s, median 27 s.

## Round 1: 27 mutations, 24 killed, 3 survived

| ID | Decision point | Result |
|---|---|---|
| M01 | The store key is `self_coord`, not the effective coordinates | killed |
| M02 | A missing parent is not recorded | killed |
| M03 | A missing parent is not inherited from the parent's effective POM | killed |
| M04 | The reason does not name the missing parent | killed |
| M05 | A managed scope is not stored | killed |
| M06 | An `import` managed scope is stored | **survived**: equivalent (below) |
| M07 | A parent's managed scopes are not inherited | killed |
| M08 | A BOM's managed scopes are not inherited | killed |
| M09 | A parent's managed scope beats the child's | killed |
| M10 | The managed scope beats a declared one | killed |
| M11 | `effective_scope` ignores the managed scope | killed |
| M12 | The entry is scoped from the declaration alone | killed |
| M13 | Declarations' scopes are not merged | killed |
| M14 | C122 is kept on a runtime merge | killed |
| M15 | Optional does not outrank test | killed |
| M16 | The winning optional declaration's C122 is not carried into the merge | **survived**, then killed |
| M17 | Plugin dependencies are kept | killed |
| M18 | Profile dependencies are read as the project's | killed |
| M19 | `activeByDefault` is ignored | killed |
| M20 | An active profile's properties are dropped | killed |
| M21 | The project's property beats an active profile's | killed |
| M22 | A profile dependency's id is not attached | killed |
| M23 | A profile dependency is not optional | killed |
| M24 | A profile dependency's C122 is `maven-optional-element` | killed |
| M25 | The transitive walk follows a profile dependency | killed |
| M26 | The walk's edges keep a profile dependency | killed |
| M27 | JAR edges keep a profile dependency | **survived**, then killed |

## The survivors

- **M16, a real gap:** `optional-test-merge` reads the optional declaration first, so the merged entry already carried its C122. The opposite read order was untested, though FR-006 says order must not matter.
  - **Added** `optional-test-merge-swapped` (module `a` declares test, `b` optional).
  - `us2_an_optional_declaration_outranks_a_test_one` now runs both orders. **Killed.**
- **M27, a real gap:** no test covered the JAR scan's edges.
  - **Added** the unit test `spec1982_jar_edges_skip_a_profile_dependency`. `foo`'s embedded pom declares `bar` plainly and `baz` only in a non-default profile, and both JARs are on disk. `foo` must depend on `bar` alone. **Killed.**
- **M06, equivalent:** a real BOM import (`<type>pom</type><scope>import</scope>`) is skipped before the guard (`is_bom_import`). An `import` scope without `<type>pom</type>` reaches it, but `lifecycle_scope_from_maven` maps `import` to runtime, the same as no scope, so the document does not change. The guard stays as defence against a malformed POM. No test asserts a meaning for one.

## Round 2

M06, M16 and M27 were rerun after the two tests were added: M16 and M27 killed, M06 survived (equivalent, as above). `maven.rs` matched its committed text after each revert, apart from the added unit test.

**Final:** 26 of 27 killed, and 1 equivalent.
