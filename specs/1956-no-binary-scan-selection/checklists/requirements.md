# Specification Quality Checklist: `--no-binary-scan` is a cataloger deselection

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-14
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

- Waybill's users are operators and SBOM consumers. Catalog rows, cataloger identifiers and the C255/C256 records are the product's vocabulary, as in specs 1703 and 1955, not implementation details.
- One edge case is left to plan-time measurement rather than a clarification: which record wins when `--no-binary-scan` meets `--no-package-db`.
- Both product decisions were made before the spec (2026-12-14): fold the flag as a deselection, and drop item 3.
