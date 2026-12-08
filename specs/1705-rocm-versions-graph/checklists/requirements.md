# Specification Quality Checklist: ROCm's shipped components have versions, and the graph reaches them

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-08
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

- **Four issues combined at the user's request:** #1541, #1894, #1820, #1893. FR-006 splits the work if measurement shows it is too large: versions first, then graph and scope.
- **Domain terms kept:** file and format names (`therock_manifest.json`, C225, exported targets, pkg-config) are named because they are the things the requirements are about.
- **Settled at `/speckit.clarify`** (2026-12-08, four questions):
  - one component per project;
  - an added file → package edge;
  - the ROCm release is never a component's version;
  - a renamed library gets an upstream package component plus an edge.
- **Left to measurement rather than clarification markers:**
  - the join evidence (FR-004);
  - which sysdeps libraries can be identified (FR-003);
  - native fields (FR-005);
  - the split (FR-006).
- **Baselines quoted:** 223, 886/22, 445 and 1/296 come from the last fixture runs and #1541. 445 and 906 were re-verified on 2026-12-08 from run 47273478711's log; 886/22 and 435 come from #1894 and #1893 and are re-measured by FR-001.
