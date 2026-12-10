# Research: googletest's test scope in the ROCm SDK

**SDK:** ROCm SDK (gfx1150 `7.14.0a20260612`), spec 1715's after-run document. Its production code equals `main` at `299e6e5b`, and the scanning binary is `waybill-after-1715`.

**Controls:** built in containers with Docker, or downloaded and checksum-verified into a scratch directory. Nothing was installed on the developer's machine. The scripts are in `measurements/`.

## R1. The controls, measured

| Control | How built | Libraries carrying runner evidence (C226) | Signals | Scoped by the rule |
|---|---|---|---|---|
| googletest's own CMake install | v1.14.0 from its release tarball, `BUILD_SHARED_LIBS=ON`, installed into a prefix (`build-gtest.sh`, Debian bookworm container) | 5 (`googletest.library`) | Every library is contained in a record (`gtest@1.14.0` through `GTestTargets*.cmake`; `gmock`, `gtest_main`, `gmock_main` through their `.pc` files). None ships beside a test program. | 0 |
| Fedora `gtest` | `fedora:41`, `dnf install gtest` (`gtest-1.14.0-5.fc41`: `libgtest.so.1.14.0`, `libgtest_main.so.1.14.0`), container exported | none: the rpm database claims both, so the binary tier never emits them | OS-owned | 0 |
| Debian `libgtest-dev` | `debian:bookworm-slim`, `apt-get install libgtest-dev` (1.12.1-0.2), exported | none: it ships `libgtest.a` and `libgtest_main.a` only | static | 0 |
| Homebrew `googletest` | bottle 1.18.0 (`arm64_golden_gate`), sha256 `c0020192…393c` verified, extracted into a scratch `Cellar` | none: it ships `.a` files only | static | 0 |
| spec 1706's products tree | synthetic (`tests/test_runner_evidence.rs`) | `libgtest.so` and `libgtest_main.so` in `lib/` | No test program in `lib/` | 0 |
| The SDK's other libraries | | `googletest.library` 2, which are the pair; `catch2` and `google-benchmark` libraries 0 | | |

**Finding.** Two of the spec's controls, Debian and Homebrew, ship only static archives. Spec 1709 never opens those, so they carry no evidence, and the rule cannot reach them whatever its signals. Fedora is the real OS-owned control for shared googletest. The spec is amended at plan: SC-003 gains Fedora, and records that Debian and Homebrew are static-only.

**What each signal rejects.** In googletest's own install, two signals each reject every library: ownership (a record contains each one) and location (no test program in `lib/`). The products tree is rejected by location alone. Fedora's libraries are rejected before any signal, because an OS package owns them.

## R2. The pair's signals, measured

| Signal | `libgtest.so.1.14.0` | `libgtest_main.so.1.14.0` |
|---|---|---|
| Runner evidence | googletest (C226 counts 2 libraries) | googletest |
| Beside a test | `rdctst` (test-scoped, `test-runner`) is in `share/rdc/rdctst_tests/` | same |
| No runtime evidence | No incoming dependency edge. No binary names it: 0 whole-string or path names of `libgtest*.so*` across spec 1715's 654 test-scoped and 1,014 runtime ELF files. `rdctst`'s `DT_NEEDED` is `libc.so.6`, `libgcc_s.so.1`, `libstdc++.so.6`. | same |
| Unowned | No parent: spec 1714 records `unrecorded-vendoring-project`. No OS package database in the tree. | same |
| Paths | `libgtest.so` (a link) and `libgtest.so.1.14.0`, in one directory | `libgtest_main.so` and `libgtest_main.so.1.14.0` |

What each library contains: one nested component, `pkg:generic/googletest`.

## R3. Why Test, and the 446 copies

**Decision.** Test (clarification Q3).

**Measured.**
- **Copies:** googletest's nested copies number 446, with one PURL, which SPDX 2.3 holds as one package.
- **Containers:** 444 are test-scoped (`excluded`); the 2 runtime ones are the pair.

**The code** (`resolve/scope_propagation.rs::inherit_nested_scope`). It collects, per nested PURL, the set of its containers' non-runtime scopes (`Test`, `Development` or `Build`; `None` for runtime). It gives a copy that scope only when the set has exactly one member and that member is not `None`.
- **With the pair Test:** the set is `{Test}`, so all 446 copies inherit.
- **With the pair Development:** the set would be `{Test, Development}`, and nothing would inherit.

**Prediction.** 446 `inherited`, from one rule applied to 2 libraries.

## R4. Where the rule runs

**Decision.** A new step in `test_scope::apply`, after spec 1715's step 2 (`named-by-test`) and before step 3 (examples).
- **Candidates:** binary file components that carry the runner evidence (`binary::test_runner::EVIDENCE_KEY`) and are not programs (`binary_role != Application`, as spec 1706 counts libraries), with no scope, not truncated, and not OS-owned. In addition:
  - **Unowned:** `parent_purl` is `None`. Containment is how spec 1714 records ownership, including record attribution and C227 listings; spec 1536 does the same for pip `RECORD`s.
  - **Beside a test:** every root-relative path's directory holds a test-scoped program (`binary_role == Application`, scope Test). Changed from "component" at analysis, to follow the clarification and fail closed.
- **Runtime evidence:** spec 1715's `naming::Index::hold_fixpoint`. A candidate is held when a component outside the candidates that stays runtime names it, or depends on it with `DependsOn`/`OptionalDependsOn`. A held candidate becomes evidence against the rest, and same-PURL copies go together.
- **Scope:** Test, C62 `test-framework-library`.
- **After the step:** `inherit_nested_scope` already runs after `test_scope::apply` in `scan_cmd`, so googletest's copies follow with no change.

**Alternatives.**
- **A separate pass after `inherit_nested_scope`:** rejected. The copies would not inherit unless the pass ran again.
- **Reading C227 listings directly for ownership:** rejected. By the time this step runs, spec 1714 has turned them into `parent_purl`.

## R5. Wire

- **C62:** a new value, `test-framework-library` (Test).
- **C226:** `scoped` gains it only when it is non-zero, as spec 1715's rules do. `runner-evidence.<fw>.library` is counted in the per-component loop, before the step, so its meaning and value do not change.
- **SPDX 3 purpose:** the rule joins `scoped_by_this_feature`, so its libraries carry `software_primaryPurpose: test` with `library` kept as an additional purpose, as for spec 1533's and 1715's installed test payload. Spec 1706's `test-runner` and `benchmark-runner` are not in that set today, which this spec does not change.

## R6. Diagnostics: the scan as its own probe

Each signal depends on the scan's final state (scopes, ownership, edges), so a file-level probe cannot compute it. Instead, the step writes one DEBUG event per candidate library carrying runner evidence, under target `waybill::test_scope::framework_library`, with `{path, framework, beside_test, owner, held_by, decision}`. FR-009's per-library listing comes from these events on the SDK and on every control.

## R7. Corpus

No corpus target has a test-scoped binary or a binary carrying runner evidence (spec 1715 research R10). Predicted: 0 changes.

## R8. Size and time (predictions)

From spec 1715's measured cost per scoped component:
- **CycloneDX:** about 245 B per component, × 448 (2 libraries + 446 copies), so about +110 KB (+0.55%).
- **SPDX 2.3 and SPDX 3:** googletest's copies are one package, so 3 packages change: about +2 KB and +3 KB (≈ +0.01%).
- **Time:** within noise. The step reads a handful of candidates.
