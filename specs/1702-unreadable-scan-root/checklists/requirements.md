# Specification Quality Checklist: Refuse a scan root the scanner cannot read

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-06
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

- **The input was cut off** after "pinned by a test with a". The rest of it ("control. Unix-only tests for the mode cases (cfg(unix) at file scope). Zero new Cargo dependencies.") is restored from the drafted description, as FR-008 and FR-009.
- **Left to measurement, by the input** (not clarification questions): which modes count as unreadable (FR-002), and which other commands have the gap (FR-003).
