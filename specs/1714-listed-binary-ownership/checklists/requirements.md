# Specification Quality Checklist: Listed binaries are not orphans, and more of ROCm's unowned binaries get their owner

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-10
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

- **The three markers are resolved (Clarifications, session 2026-12-10):**
  - FR-002: native containment (SPDX `CONTAINS`/`contains`, CycloneDX nesting); reachability follows it;
  - FR-008: file → tree component → vendoring project (revised at T018: file → vendoring project, the tree kept as the file's nested identity);
  - FR-010: every marker spec 1687 knows.
- **Two rules follow from those answers.** FR-017 adds two orphan reasons, for "contained in an orphan" and for a tree whose project has no record, so invariant I7 keeps holding. The vendoring project is found as spec 1534 finds a package from a source path.
- **One question is still open, about version reading:** whether a vendored tree's version can be read is an assumption, read only where the tree states it, else versionless.
- **Product output, not implementation:** annotation rows (C227, `waybill:orphan-reason`), format relationships (SPDX `CONTAINS`) and the source files the measurements cite are named because they are the observable output or the measured evidence. FR-003 leaves the native-field choice to the Principle V audit.
- **A corrected claim:** the description implied pkg-config variables already resolve. The reader expands `${var}`, but defines no `${pcfiledir}` and reads no `Libs` line (`installed_lib/pkgconfig.rs`). The Assumptions section says so; FR-004 covers both.
- **Predictions:** SC-001 to SC-005's numbers are measured upper bounds or counts from `measurements/base.md`. The plan predicts exact lists with the final rules before the run (FR-015).
