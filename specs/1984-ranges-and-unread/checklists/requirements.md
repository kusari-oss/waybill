# Specification Quality Checklist: A declared version requirement is never a package URL's version (ranges and unread declarations)

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-21
**Feature**: [spec.md](../spec.md)

## Content Quality

- [x] No implementation details (languages, frameworks, APIs)
- [x] Focused on user value and business needs
- [x] Written for non-technical stakeholders
- [x] All mandatory sections completed

## Requirement Completeness

- [x] No [NEEDS CLARIFICATION] markers remain
- [x] Requirements are testable and unambiguous
- [x] Success criteria are measurable
- [x] Success criteria are technology-agnostic (no implementation details)
- [x] All acceptance scenarios are defined
- [x] Edge cases are identified
- [x] Scope is clearly bounded
- [x] Dependencies and assumptions identified

## Feature Readiness

- [x] All functional requirements have clear acceptance criteria
- [x] User scenarios cover primary flows
- [x] Feature meets measurable outcomes defined in Success Criteria
- [x] No implementation details leak into specification

## Notes

- The measured starting point names one code location (`identity_records.rs`, `unread_reader`) as the cause of #2093. It is evidence, as in this project's other specs, not design. The requirements state outcomes: package URLs, `waybill:requirement-ranges`, C151, C104/C105 and C341, which are the documents' own vocabulary.
- No [NEEDS CLARIFICATION] markers. The input routed its questions to `/speckit-clarify`, and each has an informed default (A1 to A8). A1 (what is an exact version) decides which declarations change, so clarify should take it first.
- Every number in the measured starting point was run this session on main `383eecb` (probe `measurements/ranges-probe.sh`). The corpus count (0 of 11,944 package URLs) was first run against the wrong file name and returned 0 for that reason; it was rerun against `cdx.json`, with the URL count as its control.
- Clarify (5 questions) confirmed:
  - **A1:** exact is a plain version and each ecosystem's explicitly exact form; NuGet's and Maven's bare versions stay exact.
  - **A5, A6:** all three pip reasons count; every C341 reason counts for every reader.
  - **A2:** dynamic versions and composer branch constraints take the range shape.
  - **A3:** exact versions in `waybill:requirement-ranges` stay as each reader has them.
  - **A4:** readers keep their own C151; Maven and NuGet range components (source tier, no C151 today) become design tier with a new string. Found while asking: their tier, measured on the probe's output.
- Analyze (I1–I5 applied):
  - **I1, measured:** explicitly exact forms carry their operator into the version today (`exactforms-probe.sh`); FR-004 and SC-002 now promise the bare version.
  - **I2, measured:** `r09` is `@r09` today. "Not exact" is decided by range syntax, so it stays exact; Maven `RELEASE`/`LATEST` are dynamic.
  - **I3:** npm's exact control is versionless; the statement is scoped to the eleven readers.
  - **I4:** hex and cocoapods lockfile controls added.
  - **I5:** helm partials, composer `@dev` and `||` settled as edge cases.
