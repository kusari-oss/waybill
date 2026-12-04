# Feature Specification: Vendored trees nested inside another vendored tree get their own identity

**Feature Branch**: `1687-nested-vendored-trees`
**Created**: 2026-12-04
**Status**: Draft
**Input**: #1819. Related: #1532 (spec 1534, embedded-path attribution), #1534 (closed: archive opening not needed for this gap), #1543.

## Context

**What spec 1534 does today.** Its embedded-path attribution reads absolute source paths compiled into a binary. A path under a vendoring convention names a **bundled tree**:
- the conventions are `third_party/`, `third-party/`, `thirdparty/`, `3rdparty/`, `external/`, `extern/` or `vendor/` followed by `<name>`, or `_deps/<name>-src`;
- each bundled tree becomes a versionless `pkg:generic/<name>` component nested under the binary, with evidence kind `embedded-source-path`;
- C228 (`waybill:bundled-source-trees`) counts them.

**The defect:** the rule takes only the **first** vendored directory in a path. So a tree vendored *inside* another is reported only as the outer tree.

**Measured** (`census-nested` run 47251519529, ROCm 7.14 SDK fixture, CI only; 1,708 ELF files and every member of 822 archives):

| Nested chain | Embedded paths | Where |
|---|---|---|
| grpc > boringssl-with-bazel | 607 | `bin/rdcd`, `lib/librdc_client.so.1.3`, and the archives `libcrypto.a`, `libssl.a` |
| grpc > protobuf | 263 | the same two binaries, 3 archives |
| grpc > abseil-cpp | 98 | the same two binaries, 28 archives |
| grpc > re2 | 44 | the same two binaries, `libre2.a` |
| timemory > gotcha | 4 | `lib/rocprofiler-systems/libgotcha.so.2.4.2` |

**What these findings mean:**
- **BoringSSL is there.** The literal string `BoringSSL` is in `bin/rdcd`, `lib/librdc_client.so.1.3` and `libcrypto.a`.
- **Nothing names it today.** The current document (`measure-full` run 47241934329) names only `pkg:generic/grpc` for both binaries; no component names BoringSSL or SSL.
- **No version is available.** No BoringSSL version or commit string was found.
- **The other nested trees are already identified elsewhere.** protobuf, abseil-cpp and re2 each have a versioned installed record in the tree (protobuf 31.1.0, absl 20250512, re2 9.0.0).

**Archives are not needed.** The two binaries that carry BoringSSL are shipped and already scanned. #1534 was closed on that basis.

## Clarifications

### Session 2026-12-04

- Q: What is a bundled tree's component called (FR-003)? → A: A measured alias table, growing only with measurement like `STOPLIST` and `BUNDLED_EXCLUSIONS`. One entry today: `boringssl-with-bazel` → `boringssl`. It applies to every bundled tree, top-level or nested. The directory name is kept in a property.
- Q: What does a nested tree that also has a versioned installed record elsewhere become (FR-004)? → A: A separate versionless bundled component, as a top-level bundled tree is today. Nothing is joined. Joining bundled trees to installed records, top-level or nested, is a separate follow-up issue.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A library vendored inside another vendored library is named (Priority: P1)

A security engineer scans an SDK whose daemon statically links gRPC, which in turn bundles BoringSSL. The document names BoringSSL as a bundled tree of the daemon, beside gRPC, so a reviewer can see the TLS library the binary carries.

**Why this priority**: a TLS library compiled into a shipped binary is exactly what a security review looks for, and today it is invisible.

**Independent Test**: scan a synthetic binary whose string region holds paths of the form `…/third_party/waybill-fixture-outer/…/third_party/waybill-fixture-inner/src/x.cc`. It carries bundled components for both trees, in all three formats.

**Acceptance Scenarios**:

1. **Given** a binary with compiled-source paths under `third_party/waybill-fixture-outer/source/third_party/waybill-fixture-inner/`, **When** scanned, **Then** it carries one bundled component for each, both versionless.
2. **Given** three levels of nesting, **When** scanned, **Then** each of the three trees is a bundled tree of the binary.
3. **Given** a binary whose nested paths are header paths only, **When** scanned, **Then** the result follows spec 1534's header rule, unchanged.

---

### User Story 2 - Exclusions and existing behaviour still hold (Priority: P1)

The measured exclusion list and stoplist apply to each tree in a chain. Binaries whose paths contain no nesting produce exactly the document they produce today.

**Why this priority**: the change has to be additive. A tree excluded today must not appear just because it now sits inside another.

**Independent Test**: synthetic paths with an excluded tree nested under a kept one, and the reverse; a binary with a single vendored level.

**Acceptance Scenarios**:

1. **Given** `third_party/waybill-fixture-outer/third_party/sysdeps/…`, **When** scanned, **Then** `waybill-fixture-outer` is bundled and `sysdeps` is counted as excluded, exactly as at the top level.
2. **Given** `third_party/sysdeps/third_party/waybill-fixture-inner/…`, **When** scanned, **Then** `sysdeps` is excluded and `waybill-fixture-inner` is bundled.
3. **Given** a binary whose paths have one vendored level, **When** scanned, **Then** its components and C228 contribution are unchanged.

---

### Edge Cases

- **Mixed markers in one chain**, such as `third_party/x/vendor/y/` or `external/x/_deps/y-src/`: each tree is read.
- **The same tree in several chains** of one binary is one bundled component.
- **Path order inside the binary** never affects the result.
- **Deep chains:** chains are read to whatever depth the path has. The deepest measured is 3 (`grpc > boringssl-with-bazel > fiat`, in an archive), which is not scanned.
- **Paths at the top level of a nested tree** (`…/third_party/x/third_party/`, with no name after the marker) name no inner tree.
- **The binary's own package:** a nested tree's directory name equal to a versioned package name keeps spec 1534's rule that a vendored copy is bundled, not attributed.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: Before code, record:
  - **a.** the census probe (`census/nested_vendored.py`) and run 47251519529, committed beside the spec with the probe's sha256;
  - **b.** for each nested chain on the SDK, what today's document emits for each file it occurs in, and what it would emit after;
  - **c.** the probe run over the public-corpus trees and image locally, and a prediction of every golden change, written before any code change.
- **FR-002**: Every vendored directory in a compiled-source path MUST count, outermost first, so each tree in a chain is a bundled tree of the binary. `BUNDLED_EXCLUSIONS` and `STOPLIST` apply to each tree independently.
- **FR-003**: A bundled tree's component is named through a measured alias table, `BUNDLED_ALIASES`, which grows only with measurement, like `STOPLIST` and `BUNDLED_EXCLUSIONS`. Each entry cites its measurement.
  - **Today it has one entry:** `boringssl-with-bazel` → `boringssl` (census run 47251519529: the `BoringSSL` string in the same binaries).
  - **It applies to every bundled tree,** top-level or nested. A name with no entry keeps its directory name, as today.
  - **When an alias applies,** the directory name is kept in a new component property, C254 `waybill:bundled-tree-directory`. Research R4 records the Principle V audit: CycloneDX's `methods[].value` is only a partial native fit, and SPDX has no slot.
- **FR-004**: A nested tree that also has a versioned installed record elsewhere in the tree (protobuf, abseil-cpp, re2 on the SDK) becomes a separate versionless bundled component, exactly as a top-level bundled tree does today. It is not joined to the record, and takes no version from it. Joining bundled trees to installed records, top-level or nested, is a follow-up issue filed at close-out.
- **FR-005**: No version is derived from a path or a directory name.
- **FR-006**: C228's `components` count grows with every added tree, counted after aliasing. `binaries` grows only for a binary that gains its first kept tree, one whose only outer tree was excluded. Its definition is updated to say every tree in a chain counts.
- **FR-007**: Documents of trees whose binaries have no nested vendored path MUST be unchanged, except where a top-level bundled tree's directory has a `BUNDLED_ALIASES` entry: FR-003's alias applies to every bundled tree, so such a tree is renamed and carries C254. No measured tree has one (FR-001c).
- **FR-008**: All three formats carry the added components with equal content (`assert_parity`).
- **FR-009**: Deterministic; reads only the string region the scan already collects; no new Cargo dependency; no scan-time network.

### Key Entities

- **Vendored chain**: the ordered list of vendored directory names in one source path, outermost first.
- **Bundled tree**: a name from a chain, kept after exclusions and stoplist, becoming one versionless component per binary, named through `BUNDLED_ALIASES` when it has an entry.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the SDK fixture, `bin/rdcd` and `lib/librdc_client.so.1.3` each carry a bundled `pkg:generic/boringssl` component, with its directory name `boringssl-with-bazel` kept (FR-003). Before: none.
- **SC-002**: On the SDK fixture, every other change in the document is one FR-001b predicts, and is accounted for in the after-change measurement.
- **SC-003**: Regenerated public-corpus goldens match FR-001c's predictions with 0 mismatches.
- **SC-004**: Three scans of the same input produce identical documents once the serial number and timestamps are masked.
- **SC-005**: A mutation that restores the first-marker-only behaviour is caught by at least one test.

## Testing

**Fixtures:** synthetic `waybill-fixture-*` binaries whose string region holds nested vendored paths.

**Cases:**
- two and three levels of nesting;
- mixed markers;
- an excluded tree nested under a kept one, and the reverse;
- a `_deps/<x>-src` under `third_party`;
- header-only nested paths;
- a single-level control.

**Checks:**
- `assert_parity` across formats;
- a mutation per SC-005;
- the SDK fixture re-measured after the change;
- goldens regenerated only through the `public-corpus.yml` dispatch.

## Assumptions

- **Archives are out of scope** (#1534 closed). The code reaches the document through the two shipped binaries.
- **What identifies the tree:** the directory structure, and the `BoringSSL` string merely confirms the measurement. Reading identity strings is not part of this spec.
- **No version source exists in the binaries** for BoringSSL, so the component stays versionless, as every bundled tree is today.
- **One PR:** one gate, one PR. Refs #1819, #1532, #1534, #1543.
