# Specification Quality Checklist: A component's closed values are typed

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-13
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

- **Code names:** as in specs 1689–1723, the spec names the structures it changes: the two component forms, the builder's checks, the catalog rows. Its users are maintainers and plugin authors, and its requirements are only testable in those terms.
- **Clarified 2026-12-13:**
  - an unknown value is refused, but custom annotation keys are not (FR-008, FR-011);
  - `confidence` and `buildinfo_status` join, making eight values; `source_type`, `npm_role` and `co_owned_by` stay out.
- **Corrections to the input, from measurement:**
  - five values are checked in debug builds, not one;
  - C4's value list is stale (5 values the builder rejects, most of the 39 it accepts missing);
  - C5, C12 and C15 list no values.
