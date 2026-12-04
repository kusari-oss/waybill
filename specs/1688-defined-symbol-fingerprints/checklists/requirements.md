# Specification Quality Checklist: The original 7 symbol fingerprints count only symbols a file defines

**Purpose**: Validate specification completeness and quality before proceeding to planning
**Created**: 2026-12-04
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

- **FR-006 resolved at clarify (2026-12-04):** the external corpus follows the same rule.
- **File-format terms** (`.dynsym`, Mach-O symbol table, PE exports) describe what the product reads, not how it is built, as in specs 1644 and 1685.
- **Facts checked against the code (2026-12-04):**
  - `scan.rs` builds `symbol_names` from every ELF `.dynsym` entry and every Mach-O global symbol, and from PE export names;
  - `defined_symbols` is ELF-only;
  - the bundled 7, the v1 external path and the v2 bridge all read `symbol_names`;
  - the version-string corroboration path adds `waybill:fingerprint-symbols-matched`;
  - no golden carries a fingerprint annotation or the `symbol-fingerprint` technique.
