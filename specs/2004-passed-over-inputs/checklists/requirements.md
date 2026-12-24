# Specification Quality Checklist: what a scan passes over

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-24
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

- Document keys (`waybill:inputs-without-reader`, C255, C104/C105) are named because they are the product's output contract, the thing a reader of the SBOM sees, not an implementation choice.
- The probe table stands in for user scenarios, as in this repository's other specs: each row is a tree, what a user sees today, and (SC-001) what they see after.
- Edge cases: files a component already lists (FR-001), `--exclude-path` and directories the scan did not enter (FR-002), image scans (D6), `Pipfile` beside `Pipfile.lock` and non-packaging `setup.py` (D3).
