# Specification Quality Checklist: Every `waybill:` annotation key is catalogued, and unknown ones are refused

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

- **Code names:** as in specs 1689–1954, the spec names the structures it changes: the annotation map, the internal-key filter, the catalog. Its users are maintainers and plugin authors, and its requirements are only testable in those terms.
- **Decisions already made** (the design chat, 2026-12-13): A–C, and refusing unknown `waybill:` keys.
- **Clarified 2026-12-13:**
  - the audit is a source scan plus a check over every committed document, with no typed key constants;
  - internal keys are refused at deserialisation, so only catalogued component keys pass.
- **Correction to the input, from measurement:** the 91 uncatalogued keys include document-level keys the emitters build themselves, not only component keys.
