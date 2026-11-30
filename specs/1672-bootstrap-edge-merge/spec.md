# Feature Specification: A runtime package attributed only to the bootstrap compiler

**Feature Branch**: `1672-bootstrap-edge-merge`
**Created**: 2026-11-29 (re-scoped the same day, after research R1–R4)
**Status**: Draft
**Input**: #1751 as filed is already met by spec 1671 in both SPDX formats (research R2). One measured defect remains: `os-string`. Refs #1751, #1708.

## Background

#1751 reported `utf8-string` (runtime) → `base@4.19.2.0` (`ghc-binary-9.8.4`).
Research measured two things:

- **R1.** `utf8-string` is built once by each GHC. Milestone 966 deliberately
  gives such a package an edge to each compiler's library.
- **R2.** Since spec 1671, every edge into a bootstrap boot library is build-typed
  in SPDX 2.3 and SPDX 3. That is 403 edges across the five closure goldens, none
  of them runtime. CycloneDX has no edge type, and its target carries
  `scope: excluded`.

The original defect needs no change.

**R4.** One component doesn't fit. `os-string@2.0.10` has no scope on moat and
shellcheck, so it reads as runtime. Yet every edge it has goes into a bootstrap
compiler's boot library: `base`, `bytestring`, `deepseq`, `exceptions` and
`template-haskell`, all `ghc-binary-9.8.4`. Either a runtime package depends on a
package only the bootstrap compiler built, or waybill attributes the wrong compiler
or makes the wrong join. These hypotheses are inferred, not measured:

- **(a)** `ClosureCompilers.by_member` records the bootstrap compiler for a member
  that the project compiler also built.
- **(b)** The project compiler's `os-string` lives elsewhere: shipped inside GHC
  9.10.3, or built at another version. A runtime package's edge into
  `os-string@2.0.10` is then the wrong join.
- **(c)** Something else that the measurement shows.

## Clarifications

### Session 2026-11-29

- Q: Where do the bootstrap build's edges go, given one component per purl? → A: They stay on the merged component, typed as build dependencies in all three formats. Runtime edges come only from the project compiler's build. *(Research R2: main already emits this; no change needed.)*
- Q: What does 1672 become after R2? → A: Re-scoped to the `os-string` anomaly (R4): measure on the Linux closures, then fix whichever cause they show.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The cause is measured on the corpus closures (Priority: P1)

The fix is decided by what the Linux closures say, not by the darwin stand-in or
by waybill's own output.

**Independent Test**: a committed, dated record of the measurement, together with
the probe that produced it. The record answers FR-001 for moat and shellcheck.

**Acceptance Scenarios**:

1. **Given** the CI-captured `nix derivation show -r` closures of moat and
   shellcheck at their corpus pins, **When** the probe runs, **Then** the record
   lists for `os-string`:
   - every derivation whose name is `os-string-*`;
   - the GHC each one was built with, read from its `inputs.drvs`;
   - every derivation that names each one as an input, with that derivation's
     own GHC;
   - whether each one's output is in the runtime closure;
   - and, for GHC 9.10.3, whether the compiler ships `os-string` and at which
     version.
2. **Given** the record, **Then** it names hypothesis (a), (b) or (c), with the
   rows that decide it.

### User Story 2 - A runtime component reaches only its own compiler's packages (Priority: P1)

**Independent Test**: a stub-nix closure fixture reproducing the measured shape,
with `waybill-fixture-*` names. After the fix, no component without a non-runtime
marker has a runtime edge path to a component built only by a bootstrap compiler,
in all three formats.

**Acceptance Scenarios**:

1. **Given** the fixture, **When** scanned, **Then** the `os-string`-shaped
   component is attributed and joined as the measurement says. A package built only
   by the bootstrap compiler is reached only through build-typed edges, or carries
   a non-runtime marker.
2. **Given** moat and shellcheck, **Then** `os-string` either gets the scope its
   measured role implies, or its runtime edges lead to the project compiler's
   libraries. Which one is decided by US1.

### User Story 3 - Nothing else moves (Priority: P1)

**Acceptance Scenarios**:

1. **Given** the closure goldens, **Then** every changed line is explained by the
   measurement record.
2. **Given** closures with one GHC, and non-closure scans, **Then** the output is
   byte-identical to main.

### Edge Cases

- **The record shows `os-string` really is used at runtime and only the bootstrap
  compiler built it:** that is a correct closure fact. The deliverable is then a
  documented finding plus the invariant (FR-005). No code change.
- **openai, slack-web and slacklinker carry no unscoped `os-string`:** they are
  negative controls. Their goldens must not change unless the record explains why.
- **A second package turns up with the same shape:** FR-005's invariant catches
  it. It is in scope only if the same cause explains it.

## Requirements *(mandatory)*

### Functional Requirements

**Measurement, before any design:**

- **FR-001**: Capture the moat and shellcheck closures in CI at their corpus pins,
  with the reader's own argv (the stub-nix recipe, step 1). Also capture openai as
  a control. Commit a probe (Python 3 stdlib, run with `-I -B`) and its dated
  output answering US1 scenario 1. The probe reads the closure, not waybill's
  output.
- **FR-002**: Record where waybill decides `os-string`'s compiler
  (`ClosureCompilers.by_member`) and its incoming edges (`closure/graph.rs`,
  `closure_identity::emit_declared_edges`), and which of them produces each
  incoming edge in the goldens.

**Decision, from the measurement:**

- **FR-003**: Fix the cause FR-001 names. Decide by a derivation's compiler
  (`inputs.drvs`), never by a package-name list.
- **FR-004**: When an edge or scope changes, the three formats agree under the
  parity check.
- **FR-005**: Add a corpus invariant, or extend I12 if the measurement shows the
  shape fits there. It asserts that no component without an excluded or non-runtime
  marker has edges only into bootstrap compilers' boot libraries while being reached
  by a runtime edge. Kind name and placement are decided in the plan.

**Boundaries:**

- **FR-006**: Milestone 966's per-compiler edges (R1) and spec 1671's role-based
  scope are unchanged. #1709 is out of scope.
- **FR-007**: Zero new Cargo dependencies and no scan-time network access.
- **FR-008**: Regenerate goldens only through the `public-corpus.yml` dispatch,
  excluding the #1738 element in `hpack-hs-temporal-sdk/spdx-3.json`.

### Key Entities

- **Build of a package**: one derivation, with its compiler (from `inputs.drvs`),
  its consumers and its runtime-closure membership.
- **Measurement record**: the per-derivation table behind FR-003.

## Success Criteria *(mandatory)*

- **SC-001**: The FR-001 record exists, is reproducible from the committed probe
  and captures, and names a hypothesis.
- **SC-002**: The FR-005 invariant passes on all five closure goldens.
- **SC-003**: Golden changes are confined to moat and shellcheck (prediction,
  until FR-001), and every changed line is explained by the record.
- **SC-004**: A mutation that restores the pre-fix behaviour makes at least one
  test fail. The positive-control fixture fails on main.
- **SC-005**: The negative controls (one GHC, a non-closure scan, openai) are
  byte-identical to main.

## Assumptions

- The corpus closure pins are Linux-only. The darwin closure in research R1 is a
  stand-in and decides nothing.
- A derivation's compiler can be read from its `inputs.drvs`, as
  `ClosureCompilers` already does.
