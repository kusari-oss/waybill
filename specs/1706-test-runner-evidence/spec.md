# Feature Specification: Recognise shipped test and benchmark programs by what is inside them

**Feature Branch**: `1706-test-runner-evidence`
**Created**: 2026-12-08
**Status**: Draft
**Input**: #1896. Recognise shipped test and benchmark programs by what is inside them, not by their names or by which project built them. Measure first, in CI only, on the ROCm SDK, on at least four installed trees from other projects, and on control trees that ship test frameworks as products.

## Context

Spec 1533 test-scopes an installed tree's test payload from declarations: installed CTest files, a test package's exported targets, and conventional test directories. It rejected name patterns as guesses. `rocblas-bench` may be a tool users run, and scoping a product file as test hides what ships.

What is left in the pinned TheRock SDK (fixture census run 47983310033, #1896): 10 test and benchmark programs nothing declares. They are `bin/hipblaslt-test`, `bin/hipfft-test`, `bin/rocfft-test`, `bin/rccl-UnitTests`, `bin/rocblas-bench`, `bin/rocblas-gemm-tune`, `bin/hipsparse-bench`, `share/rdc/rdctst_tests/rdctst`, and rdctst's own `libgtest.so` and `libgtest_main.so`. Because they stay runtime, googletest stays unscoped in every format under spec 1705's every-copy rule, although every other copy of it (435 of 445) sits in a test-scoped binary.

**The evidence must be generic.** A test or benchmark program carries its framework inside it: the runner's symbols, a `main` that comes from the framework, a framework tree compiled in. Any project's installed tree that ships such a program carries that evidence, whoever built it. Nothing in this spec may name a ROCm path, file name, project or layout. A rule that works only on the ROCm SDK is a defect.

## Clarifications

### Session 2026-12-08

- Q: Where does the rule apply? → A: Everywhere the binary tier reads a program, not only in a recognised installed tree: the evidence is the file's own. Source-tree corpus goldens change only where predicted.
- Q: Does the rule apply to files an OS package owns? → A: No, as spec 1533's rules do not: the package database is the authority for its own files.
- Q: How are benchmark programs recorded? → A: Test scope, like test programs, with a distinct C62 derivation for benchmark-runner evidence, so filters treat both alike and the difference stays visible.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Measure what identifies a test or benchmark program, across projects (Priority: P1)

An SBOM consumer needs to know whether a rule that scopes programs as test would hide a product file anywhere, not only in ROCm. Before any rule is written, every executable and shared library in the measured trees is recorded with what would identify a test or benchmark runner.

**Why this priority**: The rule comes from this measurement. A rule designed from the ROCm SDK alone would be tuned to one project's build.

**Independent Test**: The census runs in the fixture repository's CI on every tree listed in FR-002. It reports, per file, the evidence of FR-003, and per tree the counts, each predicted before the run.

**Acceptance Scenarios**:

1. **Given** the ROCm SDK, at least four installed trees from other projects that ship test or benchmark programs, and the control trees, **When** the census runs, **Then** every executable and shared library is listed with its runner evidence, its kind (program or library), and whether spec 1533's declarations already scope it.
2. **Given** the candidate trees, **When** they are chosen, **Then** they come from a recorded census of candidates (packages, images, environments, bottles whose contents link or embed a test or benchmark framework), not from memory.

---

### User Story 2 - A program carrying a test or benchmark framework's runner is test payload (Priority: P1)

An SBOM consumer filtering what ships (`--exclude-scope test`, or CycloneDX `scope: excluded`) gets a document in which a shipped test or benchmark program is test, in any project, with the evidence recorded, and in which no product is.

**Why this priority**: It closes #1896 in a way that holds for every project, and through spec 1705 it makes the frameworks compiled into those programs test as well.

**Independent Test**: Synthetic trees. A program carrying the runner evidence the adopted rule requires is test-scoped with the new derivation. A product program that does not meet the rule (for example, one linking a framework for a self-test mode, if the measurement shows the rule tells them apart) is not. Neither is the framework's own library shipped as a product.

**Acceptance Scenarios**:

1. **Given** a tree with a program carrying the runner evidence the adopted rule requires, and no declaration naming it, **When** it is scanned, **Then** it is test-scoped in all three formats, with a C62 derivation naming the evidence, and C226 counts it per rule and per framework.
2. **Given** a control tree that ships a test or benchmark framework as a product (its libraries, headers, and any tools of its own), **When** it is scanned, **Then** nothing in it is scoped by this feature.
3. **Given** a product tool whose name contains `test` or `bench`, or which links a framework for a self-test mode, **When** it is scanned, **Then** it is not scoped by this feature.
4. **Given** the ROCm SDK, **When** it is scanned, **Then** googletest becomes test in all three formats through spec 1705's every-copy rule, **if and only if** its last runtime copies were in programs this feature scopes.

---

### User Story 3 - A framework library shipped only for the programs it serves (Priority: P3)

rdctst ships `libgtest.so` and `libgtest_main.so` beside itself. Those libraries are test payload only because of where and why they ship, and the same file in a `-dev` package is a product.

**Why this priority**: It completes the ROCm case, but it is the riskiest call: only an independent signal, decided by the measurement, may make a framework library test payload.

**Independent Test**: The measurement records, for each framework library, what links it and where it ships. A library is scoped only where the measurement shows an independent signal holding with zero false positives on the controls (for example: it ships beside the programs it serves, and nothing else in the tree links it).

**Acceptance Scenarios**:

1. **Given** a framework library that only test-scoped programs link, shipped beside them, **When** the measurement shows that signal clean on every control, **Then** it is test-scoped with its own derivation. Otherwise it is not, and the reason is recorded.
2. **Given** `libgtest-dev` or googletest's own install, **When** scanned, **Then** its libraries are not scoped.

---

### Edge Cases

- **A program that links a test framework dynamically versus one that compiles it in.** Both are measured. The rule covers what the measurement shows is distinguishable, in every binary format the census includes.
- **A stripped program.** Its symbol tables may be gone. The census records what evidence survives stripping (the dynamic symbol table, strings, a compiled-in framework tree), and the rule uses only what survives.
- **A product that ships its own test-runner tool** (a CLI that runs a user's tests, such as a framework's own runner binary). It is in the controls. If the rule cannot tell it from a test program, the rule is not adopted.
- **A benchmark harness used as a product** (a tool users run to benchmark their own hardware). Benchmark payload is test payload for scoping, as spec 1533 already treats it. Whether a harness-based program is a product is the question US1's controls answer; a rule that scopes a control product is not adopted.
- **No rule is clean on the controls.** Nothing is scoped. The candidates are recorded in C226 with the reason, and the spec stops there (FR-009).
- **A test program an OS package installed** (a distribution's `*-tests` package, in an image). Not scoped; counted (FR-014).
- **A build directory or checked-out tree containing built test programs.** They are scoped like any other (FR-013).
- **A program spec 1533 already scopes.** It keeps its existing derivation. This feature only adds where nothing scoped it.
- **Trees with no test-framework evidence.** Byte-identical documents.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The census MUST run in CI only, never locally on ROCm or third-party artifacts. Every count it reports MUST be predicted in writing before the run, then marked held or failed.
- **FR-002**: The census MUST cover:
  - the pinned ROCm SDK;
  - at least four installed trees from other projects that ship test or benchmark programs, chosen from a recorded census of candidates (Debian or Ubuntu packages, container images, conda environments, Homebrew bottles) whose contents link or embed a test or benchmark framework;
  - (a Debian or Ubuntu candidate is measured as its extracted contents, with no package database: inside an image the same files are out of scope under FR-014);
  - control trees shipping the frameworks as products: googletest's own install, `libgtest-dev`, `libbenchmark-dev`, and Catch2 and doctest packages;
  - product tools whose names contain `test` or `bench`, or which link a framework for a self-test mode. **If the candidate census finds no real self-test product, the record says so,** the self-test case is checked only by a synthetic fixture, and the PR and `after.md` name that gap.
- **FR-003**: For every executable and shared library, the census MUST record:
  - each framework's runner evidence, defined or imported: googletest, Catch2, doctest, Boost.Test, cmocka, Unity, Google Benchmark, and any framework the candidate census finds;
  - whether `main` comes from the framework;
  - whether the file is a program or a library;
  - spec 1534's bundled-tree findings;
  - what links it;
  - whether spec 1533 already scopes it;
  - whether the file keeps a `.symtab` (stripped or not);
  - a **ground-truth label** (test, benchmark, product, unknown) from provenance that is not runner evidence: an `installed-tests` directory, a `*-tests` package, the upstream build or packaging declaring the file a test, spec 1533's declarations, or a control tree (product by construction). Labels are used only to **measure** rules, never as evidence (FR-005); a file with no provenance is `unknown` and counts toward neither coverage nor false positives.
- **FR-004**: The rule MUST be decided from FR-003's measurement: the rule with zero false positives on every control and the most coverage of the payload. Coverage is the share of files labelled test or benchmark (FR-003) the rule scopes; a false positive is a file labelled product that it scopes. The candidates include "a program carrying a framework's runner evidence" and the same with "and the framework supplied `main`". The adopted rule and each rejected candidate MUST be recorded with their counts.
- **FR-005**: A rule MUST NOT use a file's name, path, directory, project or vendor as evidence. Only what is inside the file, and what links it, counts.
- **FR-006**: A framework library MUST be scoped only where the measurement shows an independent signal clean on every control (US3); otherwise it is not scoped, and the reason is recorded.
- **FR-007**: A component this feature scopes MUST be test-scoped in all three formats, exactly as spec 1533's rules scope (CycloneDX `scope: excluded`, C42 `test`, SPDX relationship and purpose), with a new C62 `waybill:lifecycle-scope-derivation` value naming the evidence: one value for a test framework's runner and a distinct one for a benchmark framework's runner (for example `test-runner` and `benchmark-runner`; the names are fixed in the plan). A component another rule already scoped keeps its derivation.
- **FR-008**: C226 `waybill:test-scope-coverage` MUST count what this feature scoped per rule and per framework, and the candidates it did not scope with the reason. C226 MUST be present when any file had runner evidence, even where no declaration was read (spec 1533 emits it only then), and absent otherwise.
- **FR-009**: If no rule is clean on the controls, nothing is scoped; C226 records the candidates; the spec stops after recording why.
- **FR-010**: Spec 1705's every-copy rule MUST NOT change. googletest in the ROCm SDK becomes test only through it, and only if this feature scopes its last runtime containers.
- **FR-011**: Documents of trees with no test-framework evidence MUST be byte-identical, and every corpus golden that changes MUST be predicted with its reason before regeneration.
- **FR-012**: Zero new Cargo dependencies.
- **FR-013**: The rule MUST apply wherever the binary tier reads a program, including `--path` scans not recognised as installed trees (spec 1533 FR-015 gates only its path and name rules). The evidence is the file's own, so no layout condition is added. Every source-tree corpus golden that changes MUST be predicted with its reason.
- **FR-014**: The rule MUST NOT apply to a file an OS package database (dpkg, rpm, apk, alpm, opkg) owns, as spec 1533's rules do not; such files are counted in C226 as `owned-by-os-package`.

### Key Entities

- **Runner evidence**: per file, which framework's runner it carries, how (defined, imported, compiled-in tree, `main` supplied by the framework), and whether the file is a program or a library.
- **Candidate rule**: a predicate over runner evidence, with its coverage of the payload and its false positives on the controls.
- **Control tree**: a tree whose framework files and tools are products by construction, used to reject rules.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On every non-ROCm candidate tree, the programs labelled test or benchmark (FR-003) and declared by nothing are test-scoped. Each tree's count is predicted, then measured. Coverage below 100% is reported per tree with the reason.
- **SC-002**: **0** files labelled product are scoped, on every control and candidate tree.
- **SC-003**: On the ROCm SDK, the programs among #1896's 10 that the adopted rule covers are test-scoped. googletest becomes test in all three formats if and only if its last runtime copies were in them, as predicted.
- **SC-004**: Every adopted rule holds on at least two projects other than ROCm. A rule only the ROCm SDK exercises is not adopted.
- **SC-005**: Every corpus golden that changes is predicted with its reason; trees with no test-framework evidence are byte-identical.

## Assumptions

- **Benchmarks count as test payload,** as spec 1533 already treats them. CycloneDX `excluded` covers non-runtime purposes, and neither SPDX version has a benchmark purpose. Their C62 derivation differs from a test program's (Clarification 3).
- **The fixture repository hosts the census,** as for spec 1705. The non-ROCm trees are fetched there by pinned digest or version and sha256, never locally.
- **Per-copy identity for bundled trees** (#1896's second direction) is out of scope.
