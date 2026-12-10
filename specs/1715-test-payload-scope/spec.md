# Feature Specification: Test payload that installed tests name is test-scoped, and the ROCm SDK's samples and examples are decided

**Feature Branch**: `1715-test-payload-scope`
**Created**: 2026-12-10
**Status**: Draft
**Input**: User description: "Test payload that installed tests name is test-scoped, and decide what the ROCm SDK's samples and examples are (#1913, #1896)." The full description, with its measurements, is in the conversation that created this branch; its facts are restated under Context.

## Context

An installed tree ships its tests, and the files those tests need, next to the product. Waybill already test-scopes a test program when evidence names it as a test:
- an installed CTest declaration (spec 1533);
- a Catch2 or GoogleTest discovery script (spec 1686);
- a test package's exported targets (spec 1533);
- a test or benchmark runner linked into it (spec 1706);
- a directory named `test`, `tests`, `unittests`, `test_plugins` or `.upstream-tests` (spec 1533).

What those tests launch or load, and what ships as samples and examples, is still emitted as runtime.

**Measured on the ROCm SDK** (gfx1150 `7.14.0a20260612`, local copy). The document is spec 1714's after-run, whose production code equals `main` at `7c14accc`. Name evidence was found by a raw byte search of each file. For `bin/rocrtst64` the names were confirmed in `.rodata`, which the binary reader reads.

The figures below are from a raw byte search. Plan research R13 re-measured them in the binary reader's string region; where they differ, the requirements and success criteria use the string-region figures.

- **`share/hip/catch_tests`:** 56 programs are test-scoped (spec 1686's discovery scripts). 61 files are runtime: 22 programs and 39 GPU code objects.
  - **What they are:** helpers the tests launch (`ChkPtrdiff_t_Exe`, `chkUUIDFrmChildProc_Exe`) and kernel files they load (`copyKernel.code`, `addKernel-bundle.spv`). No CTest declaration names them.
  - **Named by a test:** 58 of the 61 are named by exact file name in a test-scoped program in the same directory.
  - **Named through a helper:** 1 more, `kernel_composite_test.code`, is named by a helper (`testhipModuleLoadUnloadFunc_exe`).
  - **Named by nothing:** 2, `chkUUIDInGrandChild_Exe` and `hipDeviceGetP2PAttribute_exe`.
- **`share/rocrtst`:** 297 GPU kernel files on disk, 273 components after copies fold, all runtime. They are 11 kernel names in each of 27 GPU-target directories (`share/rocrtst/<gfx>/`).
  - `bin/rocrtst64` is test-scoped. Its `.rodata` names 10 of the 11 by file name only (270 files); the directory is built at run time.
  - The 11th, `vector_add_memory_fault_kernels.hsaco` (27 files), is named by no file in `bin/`.
- **`share/rdc/rdctst_tests`:** `libgtest.so` and `libgtest_main.so` are runtime; spec 1714 gives them `unrecorded-vendoring-project`.
  - `rdctst` beside them is test-scoped (spec 1706), but the document has no edge from `rdctst` to either library.
  - The other 8 programs of #1896 are already test-scoped (spec 1706).
- **`libexec/hipblaslt-samples`:** 41 programs (`sample_hipblaslt_*`), runtime.
- **`share/rocprofiler-systems/examples`:** 27 programs and 6 Python files, runtime. rocprofiler-systems' installed CTest file has 474 `add_test` commands, all running a pytest archive through a variable. 3 of the 27 examples appear in it by name.
- **Nothing installed names the samples or examples:** no CMake, CTest, JSON, YAML, Python or shell file.
- **Directory names:**
  - `catch_tests` and `rdctst_tests` match none of spec 1533's five names.
  - In the SDK, exactly four directories hold ELF files and have a name ending in `_tests` or `-tests`, or naming samples or examples: `share/hip/catch_tests` (78 ELF), `libexec/hipblaslt-samples` (41), `share/rocprofiler-systems/examples` (27) and `share/rdc/rdctst_tests` (3).
  - The other directories so named hold no ELF: rocprofiler-sdk's unit-test data, `lib/cmake/rocprofiler-sdk-tests`, documentation examples.
- **Precedent:** for source trees, spec 1618 already scopes an in-tree CMake project under a directory named `example`, `examples`, `sample`, `samples`, `benchmark`, `benchmarks`, `bench`, `doc`, `docs` or `documentation` as Development (C62 `source-example-directory`). No such rule exists for installed trees.

## Clarifications

### Session 2026-12-10

- Q: Does a file name a test names count when the file is in another directory (FR-003)? → A: Only in a directory whose name is a segment of the naming program's own compiled-source paths, as the binary reader reads them. For example, `bin/rocrtst64`'s sources lie under `…/rocr-runtime/rocrtst/…`, so `share/rocrtst/<gfx>/` counts. Not the containing package's name: in the document that is TheRock's `rocm-systems` submodule, which names no directory. Not the program's file name either (FR-012).
- Q: How are samples and examples in an installed tree scoped (FR-006)? → A: `Development`, from the directory name, as spec 1618 does for source trees. The names are spec 1618's, plus `<x>-samples` and `<x>-examples`.
- Q: What happens to the files no test names (FR-007)? → A: They stay runtime and are listed in C226.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A file an installed test names is test payload (Priority: P1)

A test program that launches a helper or loads a kernel file names it in its own read-only data. Such a file is part of the test, not the product. A consumer filtering the SBOM to what runs in production should not see it as runtime.

**Why this priority**: It covers the most files: 58 of 61 in HIP's catch_tests, and up to 270 rocrtst kernels. The evidence is in the test's own bytes, not in a name or a directory.

**Independent Test**: A synthetic installed tree in which a test-scoped program's read-only data names a helper program and a kernel file in its directory. The helper and the kernel are test-scoped in all three formats, with a new C62 value. A file beside them that no test names stays runtime and is listed in C226 (FR-007).

**Acceptance Scenarios**:

1. **Given** a test-scoped program whose read-only data contains the exact file name of a file in the same directory, **When** the tree is scanned, **Then** that file is test-scoped, and its C62 names the new rule.
2. **Given** a helper made test payload by scenario 1 that names a further file, **When** the tree is scanned, **Then** that file is test-scoped too.
3. **Given** a runtime program (not test-scoped) that names a file, **When** the tree is scanned, **Then** the file's scope does not change.
4. **Given** a test-scoped program that names a file in another directory by file name only, **When** that directory's name is a segment of the program's own compiled-source paths, **Then** the file is test-scoped. **When** it is not, **Then** the file's scope does not change (FR-003).
5. **Given** a name that is a substring of a longer string (`copyKernel.code` inside `copyKernel.code.bak`), **When** the tree is scanned, **Then** it does not match: only an exact file name counts.

---

### User Story 2 - The gtest pair's missing edge is explained (Priority: P2)

`rdctst`'s own `libgtest.so` and `libgtest_main.so` sit beside the test-scoped `rdctst` but stay runtime, and the document has no edge from `rdctst` to them.

**Outcome at plan (research R4):** `rdctst` neither links nor names them, so the missing edge is correct and neither fix applies. This story is answered by the recorded cause, with no rule (FR-009).

**Why this priority**: An absent link edge would have been a reader defect reaching beyond 2 files. The finding (R4) shows the edge is correctly absent, so this story is a recorded explanation and a guard test.

**Independent Test**: The recorded cause, read with the binary reader (research R4): `rdctst`'s `DT_NEEDED`, `RUNPATH` and string-region names.

**Acceptance Scenarios**:

1. **Given** the SDK, **When** `rdctst` is read with the binary reader, **Then** neither library is among its `DT_NEEDED` entries or its names, so the document has no edge and no rule applies (FR-009).

---

### User Story 3 - Samples and examples in an installed tree are development code (Priority: P3)

hipBLASLt's 41 samples and rocprofiler-systems' 27 example programs ship in directories named for samples and examples, and nothing else names them.

**Why this priority**: 68 programs. The only evidence is their directory's name, which is weaker than US1's.

**Independent Test**: A synthetic installed tree with programs under `libexec/<x>-samples/` and `share/<x>/examples/`. They are `Development` in all three formats, with a new C62 value.

**Acceptance Scenarios**:

1. **Given** programs under a directory FR-006 names, in an installed tree, **When** the tree is scanned, **Then** they are `Development`, with a C62 value saying why.
2. **Given** a directory so named that holds no binaries (documentation examples), **When** the tree is scanned, **Then** nothing changes.

---

### Edge Cases

- **A name that is also a common word** (`test`, `data`, `config`): only names of files present in the scanned tree count. Short names are measured for false matches before predictions are made (FR-002).
- **A file named by both a test-scoped and a runtime program:** stays runtime (FR-004).
- **Two copies of one file**, one named by a test and one not:
  - **Same name and bytes, neither contained:** the deduplicator makes them one component with two paths, and it stays runtime, because not every path is named (FR-008).
  - **Contained in different packages:** they stay separate components sharing one PURL. SPDX holds them as one package, so neither is scoped unless every component with that PURL is reached, as spec 1705 decides nested scope.
  - **Different names:** they are separate PURLs, decided separately.
- **A name built at run time** (`<dir>/<gfx>/<name>.hsaco`): only the file name is in the bytes. FR-003's source-path segment decides which directories count.
- **A program whose source paths name many directories** (a monorepo build): each candidate directory is listed in the probe's output, and the false-match measurement covers it.
- **A cycle among helpers** (A names B, B names A): the transitive closure terminates.
- **A program with a non-runtime scope other than test** (development, benchmark): it passes on the scope it carries, under FR-001's rule. *As implemented:* benchmark programs are Test-scoped (spec 1706), and a Development program passes Development when FR-006 scoped it (`named-by-example`). No other Development binary exists on the SDK: every non-runtime binary at the base is Test, by the six existing rules (`measurements/base.md`).
- **Files that are not binaries** (`.spv`, `.code`, data): scoped by the same rule when the scan emits them as components.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A file component MUST be given the non-runtime scope of a test-scoped program whose read-only data (the region the binary reader reads) contains the file's exact name. Its C62 `waybill:lifecycle-scope-derivation` is a new value, for example `named-by-test`.
- **FR-002**: The match MUST be on an exact file name, delimited as a whole string or path segment, never a substring of a longer name. Before predicting, the measurement MUST count how many names in the SDK and the corpus match more than one file.
- **FR-003**: A name matches a file in the naming program's own directory, or in a directory whose path has a segment equal to a segment of the naming program's own compiled-source paths (spec 1534's embedded paths, read from the same string region). Example: `bin/rocrtst64` → `share/rocrtst/<gfx>/`. A file anywhere else MUST NOT match.
  - **Not these:** the containing package's name, the program's file name, or its install directory (FR-012).
  - **Names too common to count** (amended at plan, research R2):
    - **Install-layout names:** `bin`, `sbin`, `lib`, `lib32`, `lib64`, `libexec`, `include`, `share`, `etc`, `var`, the GNU installation directories plus multilib. They never qualify a directory under the source-segment arm. The same-directory arm does not apply when the shared directory's own name is one of them: every program installs into `bin/`, so sharing it is no evidence.
    - **Build-tree names:** `src`, `build`, `test`, `tests`. They never qualify under the source-segment arm.
    - **Measured on the SDK:** without the lists, `bin` would test-scope 3 runtime tools (`MIOpenDriver`, `hipblaslt-bench`, `hipsparselt-bench`) and `lib` 5 runtime libraries (`librocprofiler-sdk.so`, …). `test` fired only at token strength. The other entries withhold only.
- **FR-004**: A file also named by a runtime program, or depended on by one, MUST stay runtime. Test scope never overrides runtime evidence. "Named by" is FR-001's relation, under FR-002 and FR-003 (amended at plan, research R3): RDC's runtime `librdc_rocr.so` names `gpuReadWrite_kernels.hsaco` but loads its own copies from `lib/rdc/hsaco/`, so a name found anywhere would have held rocrtst's 27 copies runtime.
- **FR-005**: FR-001 MUST apply transitively: a file made test payload by it, if it is a program, passes the scope on to the files it names. The closure MUST terminate on cycles.
- **FR-006**: In an installed tree whose path rules apply (spec 1533's FR-015), a component under a directory named like spec 1618's source-tree rule MUST be `Development`, with a new C62 value, for example `installed-example-directory`. The names are spec 1618's (`example`, `examples`, `sample`, `samples`, `benchmark`, `benchmarks`, `bench`, `doc`, `docs`, `documentation`, compared case-insensitively), plus `<x>-samples` and `<x>-examples`.
  - **Test rules win:** a component an existing test rule or FR-001 already scopes keeps that scope.
  - **Runtime evidence wins:** FR-004 applies, so a component a runtime program depends on stays runtime.
- **FR-007**: A file in a directory that holds test payload under FR-001, but which no rule reaches, MUST stay runtime. C226 lists it (root-relative path) in its `not-named` key (`contracts/wire.md`), so that a reader sees what was left.
  - **On the SDK:** three catch_tests files (`chkUUIDInGrandChild_Exe`, `hipDeviceGetP2PAttribute_exe`, and `uuidList`, which `DeviceTest` names only in its code, research R13), and rocrtst's 27 `vector_add_memory_fault_kernels.hsaco`.
  - **Rejected:** no sibling rule and no directory-suffix rule.
- **FR-008**: The scope MUST be stated in all three formats as the existing test-scope rules state it: CycloneDX `scope: excluded` with `waybill:lifecycle-scope`, the SPDX 2.3 inverted relationship, SPDX 3 `LifecycleScopedRelationship`. Copies and containment behave as spec 1709 and spec 1714 define.
- **FR-009**: The cause of the absent `rdctst` → `libgtest` edge MUST be found and recorded before a fix is chosen. The fix is either the edge, so that spec 1269's propagation scopes the library, or FR-001, if `rdctst` names the library.
  - **Found at plan (research R4):** `rdctst`'s `DT_NEEDED` is `libc.so.6`, `libgcc_s.so.1` and `libstdc++.so.6` only, and its string region names neither library. There is no link to record and no name to follow. The document's lack of an edge is correct.
  - **Result:** no rule. Across the SDK no runtime library has only test-scoped dependents, and the corpus has no test-scoped binary. The pair stays runtime, with spec 1714's `unrecorded-vendoring-project`.
- **FR-010**: C226 `waybill:test-scope-coverage` MUST count the new rules, under its existing `scoped` object. A tree where no new rule applies keeps C226 byte-identical.
- **FR-011**: The name match MUST use the binary reader's own string region, never the raw bytes. Names found only in debug sections do not count. A probe, committed with the spec, MUST report per file which rule reaches it, using the reader's own functions, as spec 1714's probe does.
- **FR-012**: Install location and file name MUST NOT decide test scope under FR-001: only a naming test program does. A directory-name rule exists only if FR-006 or FR-007 adopts one.

### Key Entities

- **Test payload:** a file a test-scoped program names in its read-only data, directly or through a helper (FR-001, FR-005).
- **Naming program:** a test-scoped binary, by any existing test-scope rule, whose read-only data carries file names.
- **Sample or example program:** a program in an installed tree under a directory named for samples or examples (FR-006).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001 (SDK, US1)**: Of catch_tests' 61 runtime files, 58 become test-scoped, `kernel_composite_test.code` among them through a helper. The 3 not named in any string region stay runtime and are listed in C226 (FR-007). Predicted per file before the run.
- **SC-002 (SDK, US1, FR-003)**: rocrtst's 270 named kernel files (246 components) are test-scoped through `rocrtst64`'s source-path segment `rocrtst`. The 27 memory-fault kernels stay runtime and are listed in C226.
- **SC-003 (SDK, US2)**: The cause of the absent `rdctst` → `libgtest` edge is recorded (research R4). Both libraries stay runtime: nothing links or names them.
- **SC-004 (SDK, US3)**: The 41 hipBLASLt samples and 27 rocprofiler-systems examples are `Development`, unless another rule or FR-004 applies to one of them, which is listed. Directories so named that hold no component change nothing.
- **SC-005 (no false scope)**: 0 files a runtime program names or depends on change scope. On the SDK, every file a new rule reaches is listed, with the program that named it, and reviewed.
- **SC-006 (no regression)**: The corpus goldens change only on targets predicted before the run: those with a test program naming files, or with FR-006's directories. All other committed baselines are byte-identical, unless a change is predicted with its cause.
- **SC-007 (validity)**: The SDK documents and this spec's fixture documents validate against the CycloneDX 1.6 and 1.7 schemas and the SPDX 2.3 schema, and pass `spdx3-validate`, each with a positive control.
- **SC-008 (size and time)**: Document sizes in three formats, and scan wall time, are measured against the base. Predicted before the run.

## Assumptions

- **The string region is enough.** The binary reader's string region (`.rodata` and its kind) holds the names tests use to launch helpers and load kernels. Confirmed for `rocrtst64`; FR-011's probe confirms it per file for catch_tests before predictions.
- **Scope, not ownership.** This spec decides scope only. Who ships the GPU code objects is #1807.
- **A test-scoped program's scope is final input.** The existing rules (spec 1533, 1686, 1706) run first; this spec adds rules after them and never removes a scope they give.
- **Fixtures are synthetic** (`waybill-fixture-*`), with real ELF bytes and names chosen to exercise each rule.

## Out of Scope

- Ownership of GPU code objects (#1807).
- The eBPF lane (#1322).
- Reading names from debug sections, or from Python and shell scripts.
- Test payload in source trees: spec 1618's rules cover those.
