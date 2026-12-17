# Tasks: pkg-config `Name:` as identity evidence (#2005)

**Input**: `specs/1969-pkgconfig-name-identity/` (spec.md, plan.md, research.md, data-model.md, contracts/output.md, quickstart.md)
**Tests**: requested by the spec (each story's Independent Test, FR-009, SC-001 to SC-004), so each story writes its tests first and sees them fail.

**Iteration** (CLAUDE.md, memory):
- Each step runs a build-time subset: `cargo nextest run -p waybill --lib --bins --test pkgconfig_name_identity --test <touched suites>`.
- The gate is the only full suite.
- Never build while a suite runs.
- Never pipe a check through `head`.

## Format: `[ID] [P?] [Story] Description`

---

## Phase 1: Setup

- [X] T001 Record the census "before" in `specs/1969-pkgconfig-name-identity/measurements/census_before.json`, from census-1963 run 49898353691. It ran at `99e836daf`, whose output equals main `0ebb326`: the commits after it add only a test and a golden. For every `pkg:generic/{openssl,libcrypto,libssl,libtls,libressl}` component in `macos/waybill-brew-cellar.cdx.json` and `windows/waybill-strawberry.cdx.json`, record:
  - purl, `cpe`, `waybill:source-mechanism` and `waybill:source-files`;
  - its `dependencies` entry, and every entry naming it.

  Use `jq`. This is the census side of the masked diff in T018.

---

## Phase 2: Foundational (blocks both stories)

- [X] T002 [P] Add `IdentityCatalog::only_library_named_ignoring_case(name) -> Option<&str>` in `waybill-cli/src/scan_fs/binary/identity/mod.rs`: the one library whose slug or listed name equals `name` ignoring case; `None` for none or several. Unit tests in the same module:
  - `LibreSSL` → `libressl`;
  - `libcrypto` → none (shared);
  - `SQLite` → `sqlite`;
  - `GLib` → none.
- [X] T003 [P] Parse `Name:` in `waybill-cli/src/scan_fs/package_db/installed_lib/pkgconfig.rs`: `PkgConfig.name: Option<String>`, expanded like the other fields, trimmed, empty → `None`. Unit tests:
  - `Name: LibreSSL-libcrypto`;
  - `Name: ${x}` with `x` defined;
  - no `Name:` line;
  - `Name:` with an empty value.
- [X] T004 Carry it: `Record.module_name: Option<String>` in `waybill-cli/src/scan_fs/package_db/installed_lib/mod.rs`, set from the parse for `.pc` records, `None` for CMake records. Update every `Record { … }` literal: `rec`, `pc` and `pc_libs` in `resolve.rs`'s tests, and the versionless-config `Record` in `resolve.rs`.

**Checkpoint**: `Name:` is read and the catalog can look it up; no document changes yet. The subset is green.

---

## Phase 3: User Story 1 - LibreSSL is not reported as OpenSSL (Priority: P1)

**Goal**: LibreSSL's `openssl.pc` (`Name: LibreSSL`) is part of one `pkg:generic/libressl@<v>` component with LibreSSL's CPE. No OpenSSL CPE comes from LibreSSL's modules.

**Independent Test**: scan a tree with LibreSSL's four modules at 4.4.1. There is one `pkg:generic/libressl@4.4.1` with `openbsd:libressl`, and no OpenSSL CPE.

### Tests for User Story 1 (write first, see them fail)

- [X] T005 [US1] Create `waybill-cli/tests/pkgconfig_name_identity.rs` (`#![allow(clippy::unwrap_used)]`). Helper: write `.pc` files into a temp tree under `<prefix>/lib/pkgconfig/`, scan `--offline` with all three formats. Tests:
  - **`s1969_libressl_is_libressl`:** LibreSSL 4.4.1's `openssl.pc`, `libcrypto.pc`, `libssl.pc` and `libtls.pc`, with their real `Name:`, `Requires:` and `Libs:` lines from libressl/portable v4.4.1. Asserts:
    - no component anywhere has a CPE starting `cpe:2.3:a:openssl:openssl`;
    - exactly one `pkg:generic/libressl@4.4.1`, with `cpe:2.3:a:openbsd:libressl:4.4.1:…`;
    - its `waybill:source-files` lists `openssl.pc`, `libcrypto.pc` and `libssl.pc`;
    - `pkg:generic/libtls@4.4.1` unchanged, with LibreSSL's CPE;
    - no `pkg:generic/openssl@4.4.1`, `libcrypto@4.4.1` or `libssl@4.4.1`;
    - all three formats agree (the SPDX 2.3 and 3 package sets by purl);
    - the CycloneDX document validates (`common::cdx_schema`).
  - **`s1969_libressl_merges_with_its_banner`:** the same LibreSSL modules plus `lib/libcrypto.so.56` carrying the NUL-bounded banner `LibreSSL 4.4.1`. Build it as `tests/library_identity.rs::lib(banner)` does; the snapshot's `libressl` banner is prefix `LibreSSL `, `dotted-triple`, `nul-only`. Exactly one `pkg:generic/libressl@4.4.1`, carrying both the `manifest-analysis` and the `binary-analysis` identity methods (FR-003's merge, tested locally rather than only on the census).
  - **`s1969_openssl_is_unchanged`:** OpenSSL 3.6.5's `openssl.pc` alone (`Name: OpenSSL`). `pkg:generic/openssl@3.6.5` with `openssl:openssl`, as on main; no C336.
  - **`s1969_controls_change_nothing`:** `glib-2.0.pc` (`Name: GLib`), `sqlite3.pc` (`Name: SQLite`), and a `.pc` with no `Name:`. Each component equals the one main writes. Record main's components into the test as literals, taken by running the base binary first.

  US1's tests fail now; the controls pass now and must keep passing.

### Implementation for User Story 1

- [X] T006 [US1] In `waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs`:
  - `resolve(…, catalog: &IdentityCatalog)`;
  - `Live.identity: String`;
  - for a `PkgConfig` record, `named = module_name` matched whole, else by its part before the first `-` (T002);
  - if `named` is `Some(L)` and `library_of(lname) != Some(L)`, `identity = L`, else `lname`;
  - the purl is `pkg:generic/<identity>@<version>`, and the entry `name` is `identity`;
  - every other use of `lname` is unchanged: `resolve_requires`, binary and link-name matching.
- [X] T007 [US1] In `waybill-cli/src/scan_fs/joined_entry_passes.rs`, pass `s.identity` to `resolve`, and declare `Resource::IdentityCatalog` in the `installed-lib-resolve` pass's `reads`.
- [X] T008 [US1] On an entry whose identity came from `Name:`, set C336 `waybill:pkg-config-name` to `[{"file": <root-relative .pc path>, "name": <Name:>}]`. Use a key constant beside the record code.
- [X] T009 [US1] Run the US1 subset: `--lib --bins --test pkgconfig_name_identity` plus the suites that write `.pc` files and touch identity:
  - `--test cpe_identity_corpus --test fingerprint_identity_output --test library_identity`;
  - `--test installed_lib_us1 --test installed_lib_us2 --test installed_lib_us3 --test listed_binary_ownership`.

  30 suites write `lib/pkgconfig/`; the gate runs the rest. T005 passes; nothing else changes.

**Checkpoint**: US1 complete; the false CPE is gone.

---

## Phase 4: User Story 2 - The shared module names say whose they are (Priority: P2)

**Goal**: OpenSSL's and LibreSSL's `libcrypto`/`libssl` records are identified by `Name:` and merge into their library's component.

**Independent Test**: OpenSSL's and LibreSSL's `libcrypto.pc` and `libssl.pc` side by side. Each joins its own library's component; a `libcrypto.pc` naming neither stays CPE-less.

### Tests for User Story 2 (write first, see them fail)

- [X] T010 [US2] Add to `waybill-cli/tests/pkgconfig_name_identity.rs`:
  - **`s1969_openssl_shared_names_join_openssl`:** OpenSSL 3.6.5's `openssl.pc`, `libcrypto.pc` and `libssl.pc` (real `Name:` lines). One `pkg:generic/openssl@3.6.5` with `openssl:openssl`; its source files list all three `.pc`; no `libcrypto@` or `libssl@` component.
  - **`s1969_two_forks_side_by_side`:** OpenSSL 3.6.5 under `openssl/3.6.5/` and LibreSSL 4.4.1 under `libressl/4.4.1/`. Each fork's records join its own component; neither carries the other's CPE.
  - **`s1969_a_shared_name_naming_nothing_stays`:** a `libcrypto.pc` with `Name: waybill-fixture-crypto`, and another with `Name: libcrypto` (a shared name names nothing, FR-002). Each gives `pkg:generic/libcrypto@<v>` with no CPE, as today. `cpe_identity_corpus::us1_a_shared_name_gets_none`, which has no `Name:`, stays as it is.
  - **`s1969_requires_reaches_the_merged_component`:** OpenSSL 3.6.5's three modules plus `waybill-fixture-app.pc` (`Requires: libcrypto`). The app's dependency edge points at `pkg:generic/openssl@3.6.5`, and no edge points at a `libcrypto` component (contracts/output.md).

### Implementation for User Story 2

- [X] T011 [US2] Confirm T006's condition covers a shared stem: `library_of(lname)` is `None` for `libcrypto`, so `Some(L) != None` fires. If T010 passes with no code change, say so in the task. Otherwise fix the condition in `resolve.rs`.
- [X] T012 [US2] Run the US2 subset. T010 passes, and US1's tests still pass.

---

## Phase 5: Showing why (FR-007, C336), cross-cutting

- [X] T013 Make C336 a catalog row:
  - `waybill-common/src/types/annotation_keys.rs`: `waybill:pkg-config-name` in `COMPONENT_KEYS`, sorted;
  - `docs/reference/sbom-format-mapping.md`: row C336, component scope, with the parity-bridge justification (research R4: CycloneDX native in the method `value`; SPDX has no identity-evidence field);
  - `waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs`: three extractors, `SymmetricEqual`, `Scope::Component`. `c336_cdx` reads it from the `manifest-analysis` method `value` (each `Name: <name> (<file>)` back to `{file, name}`).
- [X] T014 CycloneDX:
  - `waybill-cli/src/generate/cyclonedx/evidence.rs` sets the `manifest-analysis` identity method's `value` from C336 (`Name: <name> (<file>)`, joined with `; `, in the array's sorted order);
  - `builder.rs` skips the C336 property, beside C283 and C333;
  - SPDX writes it through the existing annotation path; check both.
- [X] T015 `waybill-cli/src/resolve/deduplicator.rs`: union C336 across a merged group, sorted and deduplicated, beside C325's union. Unit test: two records' C336 arrays merge into one sorted array.
- [X] T016 Add `s1969_c336_in_three_formats` to `waybill-cli/tests/pkgconfig_name_identity.rs`:
  - the LibreSSL tree's C336 is equal through all three extractors;
  - the CycloneDX method `value` reads `Name: LibreSSL (…/openssl.pc); Name: LibreSSL-libcrypto (…); Name: LibreSSL-libssl (…)`;
  - both CycloneDX 1.6 and 1.7 validate.

---

## Phase 6: Polish & cross-cutting

- [X] T017 Write `specs/1969-pkgconfig-name-identity/measurements/predictions.md` before running the census (FR-009). Per T001's components:
  - **LibreSSL 4.4.1:** `openssl@4.4.1`, `libcrypto@4.4.1` and `libssl@4.4.1` become part of `libressl@4.4.1`, which keeps `openbsd:libressl` and gains C336. `libtls@4.4.1` is unchanged.
  - **The versionless `pkg:generic/libressl`** (symbols): either joins the record (spec 1965's rule, now that a record is named `libressl`) or stays. Name which, from the code, before running.
  - **OpenSSL 3.5.10 and 4.1.1** (Cellar) **and 3.3.0** (Strawberry): `libcrypto@X` and `libssl@X` join `openssl@X`, gaining `openssl:openssl` and C336.
  - **Edges:** edges among the merged records vanish; other edges retarget.
  - **Committed documents:** none change.
  - **The ROCm SDK:** no change.
- [X] T018 Run the gate (the only full suite):

  ```sh
  ./scripts/gate.sh --expect '>>> all pre-PR checks passed\.' --expect '^ +Summary \[ *[0-9.]+s\] [1-9][0-9]* tests? run: [1-9][0-9]* passed( \([0-9]+ slow\))?(, [0-9]+ skipped)?$' prepr -- ./scripts/pre-pr.sh
  ```

  Read `GATE_RESULT`. No committed baseline may change (R5): any baseline failure is an unpredicted change to investigate, not to regenerate.
- [X] T019 [P] `CHANGELOG.md` `[Unreleased]` `### Fixed`: LibreSSL's pkg-config modules no longer report OpenSSL; `libcrypto`/`libssl` records join their library by `Name:`; C336. Closes #2005.
- [X] T020 [P] `CLAUDE.md` Recent Changes: the spec 1969 line, at the top.
- [X] T021 Commit (`Assisted-by: Claude:claude-opus-5-5`), with every in-repo record ticked first (memory: no post-corpus commit). Push, open the PR ("Closes #2005"; the body ends with the attribution line), and in the same step dispatch:
  - `public-corpus.yml` read-only (no golden predicted to change, so no regeneration);
  - `census-1963` at main and at the branch;
  - `measure-full` at the branch.
- [ ] T022 Census: compare each branch document with main's, per document, by applying T017's predictions (a checker like spec 1968's `check_diff.py`, with controls that must each be reported). Record the outcome in the PR description, not a commit.
- [ ] T023 Mutations, after the PR opens, on the decision points only. Each is applied by exact replacement, runs its subset, and is restored with `cp`, checked by `cmp`:
  - not reading `Name:`;
  - matching only whole values;
  - matching only prefixes;
  - matching case-sensitively;
  - firing when `Name:` names the stem's own library (would rename `libtls`/`sqlite3`);
  - not firing on shared stems;
  - the purl renamed but the entry name not (or the reverse);
  - C336 not unioned;
  - the CycloneDX `value` not written.

  Record the results in the PR description.
- [ ] T024 Close-out: re-check each task's claim against the tree, confirm SC-001 to SC-004 from the census, and report.

---

## Dependencies & Execution Order

- T001 first (the census before), independent of code.
- T002–T004 block both stories.
- **US1** (T005–T009) before **US2** (T010–T012): US2 needs no new code if T006's condition is right; T011 checks it.
- **C336** (T013–T016) after US1's T008 writes the key; T016 needs T013–T015.
- **Polish:** T017 before T021 (predictions before the census). T018 before T021. T022–T024 after the PR opens.

## Parallel opportunities

- T002 and T003 (different files).
- T019 and T020 after T018.

## Implementation strategy

- **MVP:** Phases 2 and 3 remove the false CPE (#2005 itself).
- **US2 and C336** complete the identity and its record. One PR, as the spec scopes it.
