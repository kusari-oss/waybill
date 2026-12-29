# Feature Specification: split waybill-cli into crates whose dependencies point one way

**Feature Branch**: `2025-crate-split`
**Created**: 2026-12-29
**Status**: Draft
**Input**: The maintainer (2026-12-29): "make 4 the next thing to work on. I really wanna make sure that we look at the crate layout and look at how to fix a lot of this."

## The problem, measured

Measured on main 690363ab1.

- **One compile unit holds almost everything.** `waybill-cli/src` is 379,413 lines, and 38% of them are unit-test code. Apart from a small library (`binding`, `parity`, `identifiers`, `os_source_package`, `testing`), all of it is one binary crate, so every build compiles it as one unit. Every change rebuilds it twice: once as the program, and once with its unit tests.
- **That unit is what CI waits for.** With 3 jobs, locally:
  - the unit-test build peaks at 5.75 GB of memory, the program at 3.72 GB, and the integration suite at 2.68 GB;
  - on the 7 GB macOS runner this build swapped, and took 717–759 s against 276–283 s without the unit-test build (spec 2024);
  - locally the program compiles in about 46 s and its unit-test build in about 54 s, on whatever cores are free. Most of each compile can't be spread across cores.
- **The code is one dependency cycle.** In the module graph, built from every `crate::` and `super::` path:
  - at the top level, 12 of 21 modules, holding 96% of the lines, depend on each other in a cycle;
  - with each of the 69 package readers as its own node, 64 nodes and 82% of the lines are still one cycle;
  - outside it already: `oci_pull` (5.2k lines), and the `nuget` (5.7k), `gem` (3.7k), `erlang` (2.4k) and `elixir` (2.0k) readers.
- **The readers mostly depend on a shared interface,** not on each other:
  - the cataloger interface: 528 references to `catalog`, 196 to its facts and 167 to its losses;
  - the walker registry: 431 references;
  - the shared package entry and its helpers: 178;
  - path exclusion: 138;
  - the walker: 95.
- **What closes the cycle:**
  - document generation names reader modules for their property keys: 53, 32 and 32 references from three writers;
  - the scan command names readers 30 times, and the cataloger dispatch and facts another 51;
  - helpers several readers share (lockfile parsers, JSONC, version requirements, authors) sit among the readers.

## Clarifications

### Decided by the maintainer

- **D8** (2026-12-29): after phase 2's measurements (an edit rebuild 22–25 s against 19–21 s on main, `measurements/phase-2b.md`), continue to the thin binary: land phase 2 as the foundation, and measure each phase after it.

- **D1** (2026-12-29): work on the crate layout next, after the macOS lane change (spec 2024).

### Decided by default (agent), for review

- **D2, no behaviour changes.** The command line, its output, and every SBOM byte stay as they are. A step that changes a corpus golden, a fixture document or a quality measurement is wrong.
- **D3, one crate per pull request,** each measured on its own, in the order of FR-006. Phase 2's two crates (`waybill-catalog`, `waybill-os-packages`) land in one PR, because 2b's measurement decided whether 2a was worth landing.
- **D4, unit tests move with their code.** Every test runs in the crate that owns the code it tests. No test is deleted or merged in this spec.
- **D5, the crates are internal.** None is published, and their names are a working choice.
- **D6, reader granularity** (the maintainer, 2026-12-29): one crate per family of ecosystems that share code, about 12 to 15, with each ecosystem a module. Small ecosystems with no family share one crate, and a large one, such as Nix, may be a family of its own. The maintainer: "if one of the crates is entirely too big we can always split it up further in the future." One family, the OS package databases, is built first as a measured prototype before the rest follow. The maintainer rejected a crate per ecosystem, because about 60 crates would be hard for people and agents to follow, and grouping by size, because a crate should follow responsibility (`research.md` R1 to R4).
- **D7, Principle VI** (the maintainer, 2026-12-29): replace "exactly three crates" with crates by responsibility. The layers run from the command line down to the shared vocabulary, dependencies point down only, and a test enforces it. It lands as its own amendment PR before any crate moves. The maintainer: the principle's intent was "that not everything ends up in one crate, but also so that not everything sprawls across a bunch of random crates."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - An edit rebuilds what it touched (Priority: P1)

A contributor changes one package reader and rebuilds. The build recompiles that reader's crate and the crates above it, not the whole tool.

**Why this priority**: every local iteration and every CI run pays for the whole tool today, however small the change.

**Independent Test**: edit one line in a reader that sits in its own crate, rebuild, and compare the rebuild time and the list of compiled units against the same edit on main.

**Acceptance Scenarios**:

1. **Given** a built tree, **When** one line of a reader in its own crate changes, **Then** only that crate and the crates that depend on it are recompiled.
2. **Given** the same edit on main, **When** both rebuild times are measured, median of 3, **Then** the split tree's rebuild is the shorter.

### User Story 2 - Every CI build fits its runner (Priority: P1)

The macOS runner, and every other one, builds the test suite without swapping, because no single compile needs most of the machine's memory.

**Why this priority**: memory, not CPU, made the macOS compile 2 to 3 times slower (spec 2024). Fitting it is also what would let macOS run every test again.

**Independent Test**: measure the peak memory of each compile in the test build, locally with 3 jobs, and record swap on a CI macOS part.

**Acceptance Scenarios**:

1. **Given** the finished layout, **When** the test build runs with 3 jobs, **Then** no single compile peaks above 2.5 GB.
2. **Given** a CI macOS part, **When** it builds the full test suite, unit tests included, **Then** it uses no swap.

### User Story 3 - The layering can't decay (Priority: P2)

A later change that makes the shared interface depend on a reader, or a reader depend on document generation, fails to build, instead of quietly rebuilding the cycle.

**Why this priority**: an acyclic module layout inside one crate decays without anyone noticing. Crate boundaries enforce it at compile time.

**Independent Test**: add a dependency from the core crate on a reader crate; the build must fail.

**Acceptance Scenarios**:

1. **Given** the layout, **When** a lower crate names a higher one, **Then** the build fails.

### Edge Cases

- **Reader-owned property keys** that document generation reads: they move below the readers, and the readers and the writers both refer to that one definition.
- **Shared helpers living inside a reader** (a lockfile parser used by three readers): they move to the layer the readers share.
- **`pub(crate)` items used across the new boundaries** become public within the workspace. Nothing outside it can see them.
- **Integration tests that run the binary** keep running it. Tests that call internal functions move with those functions, or call them through the crate that now owns them.
- **Build-time code generation**, version embedding and feature flags, eBPF tracing in particular, work as before in every crate that needs them.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The target layout MUST be written down: each crate, what it owns, and the only directions its dependencies may point.
- **FR-002**: Each pull request MUST leave the corpus, fixture and quality diffs unchanged (D2), and the full gate passing.
- **FR-003**: Each pull request MUST record, for our crates:
  - the clean build time locally with 3 jobs and with all cores;
  - each compile's peak memory;
  - the rebuild time and the recompiled units after a one-line edit to a chosen reader;
  - the CI macOS and Linux test parts' compile times.
- **FR-004**: The number of tests MUST be unchanged, counted across all test binaries (D4).
- **FR-005**: The definitions that close the cycle (reader property keys read by the writers, shared helpers, the package entry and the cataloger and walker interfaces) MUST move below every crate that uses them.
- **FR-006**: The crates MUST land in this order:
  1. the pieces already outside the cycle, which prove the mechanics;
  2. the core interface crate;
  3. the reader crates;
  4. the scanner;
  5. document generation;
  6. the command-line binary, last.
- **FR-007**: A guard MUST fail the build when a lower crate depends on a higher one (US3).
- **FR-008**: No crate MAY land before the Principle VI amendment (D7).

### Key Entities

- **Core crate**: the package entry, the cataloger and walker interfaces, facts and losses, path exclusion, the walker, and the property keys every layer reads.
- **Ecosystem family crates**: one per family of ecosystems that share code (D6), each ecosystem a module, depending only on the cataloger interface, the shared helpers and the vocabulary.
- **Scanner crate**: the scan orchestration and dispatch, binary analysis, archives and image pulls.
- **Generation crate**: the CycloneDX, SPDX and OpenVEX writers.
- **Binary crate**: the command line, enrichment, resolution, tracing, attestation and editing, which depend on everything below them.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After a one-line edit to a reader in its own crate, the local rebuild takes less than half as long as on main (median of 3).
- **SC-002**: No compile in the test build peaks above 2.5 GB with 3 jobs.
- **SC-003**: A CI macOS part builds the full test suite, unit tests included, in under 6 minutes, without swapping.
- **SC-004**: Every pull request in this spec leaves every SBOM the corpus, fixtures and quality corpus produce byte-identical.
- **SC-005**: No module in any crate is part of a dependency cycle with another crate's module, because crates can't form cycles.

## Assumptions

- Rust compiles each crate as one unit, and independent crates compile in parallel. The gain comes from smaller units that can run side by side, not from less total work; some code may compile more than once across crates.
- CI's Rust cache keeps dependencies, not workspace crates, so on CI the gain comes from parallelism and memory per compile. Reusing unchanged workspace crates across CI runs, for example with a compilation cache, is a separate decision with its own measurement.
- The cycle census counts references by path, so a few edges may be missed (macro-generated or glob imports). The plan re-measures before each step.
