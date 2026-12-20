# Specification Quality Checklist: A Gradle declaration is a dependency of the project that declares it (Gradle projects and merged annotations)

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-20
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

- The measured starting point and the assumptions name code locations (`static_parser.rs`, `deduplicator.rs`). They are evidence and precedent, as in this project's other specs, not design. The requirements state outcomes: which components exist, their edges, scopes, paths and annotations.
- No [NEEDS CLARIFICATION] markers. The input routed its questions to `/speckit-clarify`, and each has an informed default (A1 to A8). A1 (what stands for a Gradle project) shapes the most output.
- Two precedents behind the defaults were measured this session: a Maven reactor root depends on its modules (spec 1982's `chain` fixture), and conan components under a CMake subject get the orphan reason `foreign-build-system` (the bench trace for #2096).
- Clarify (5 questions) confirmed:
  - **A1:** a component per project and subproject; `pkg:maven/<group>/<name>@<version>` when the build gives them, else a versionless `pkg:generic/<name>`.
  - **A3:** under another build system's subject, the Gradle root project gets the orphan reason `foreign-build-system`; no edge.
  - **A8:** the deduplicator ranks optional just below runtime for `pkg:maven` only.
  - **A4:** `compileOnly` is optional, with C122 `gradle-compile-only`.
  - **A5:** a declaration cites its build file; the project cites its directory (`.` for the root).
