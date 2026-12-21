# Specification Quality Checklist: A Maven dependency graph follows Maven's resolution rules, and a Maven document does not depend on the scanning host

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

- The measured starting point names one code location (`bfs_transitive_poms`) and one external API (deps.dev v3 `:requirements`). They are evidence and a measured option, as in this project's other specs, not design: the requirements state outcomes (what is under a dependency, which component an edge reaches, what a document records), and A2 names deps.dev because the choice of source is the decision clarify is asked to make.
- No [NEEDS CLARIFICATION] markers. The input routed its questions to `/speckit-clarify`, and each has an informed default (A1 to A8). A1 (the host's repository) and A2 (online parents) decide the scope of User Stories 3 and 4, so clarify should take them first. User Story 4 depended on A2.
- Clarify (5 questions) confirmed:
  - **A1:** the host's repository is opt-in; by default a path scan reads only the tree.
  - **A2:** an absent parent or BOM is resolved through deps.dev when not `--offline`, so User Story 4 stays.
  - **The record (FR-007, FR-008):** per component, naming `host-repository` with the POM's path relative to the repository root, or `deps.dev` with the parent's coordinate; never an absolute host path.
  - **A3:** a dependency's `test`, `provided`, `system` and optional dependencies are not followed.
  - **A5:** root-only retains every module `<modules>` reaches, modules of modules included.
- Every number in the measured starting point was run this session on main `2bf8432` (`measurements/maven2-probe.sh`, `realjar-probe.sh`, `parent-probe.sh`; output in `measurements/specify-time.md`), except #1776's "2 components against 119", which is the issue's own measurement on v0.18.0 and is cited as such.
- Not measured yet, and stated as design rather than fact: `system` scope and `runtime` propagation (Maven's scope table), deps.dev being unreachable, and a JAR whose POM is absent. Measured at plan time: the walk's artifactId-only edge keys do misdirect a transitive edge, and the managed version does not reach a transitive dependency (the specify-time row said it did; see the spec's plan session).
