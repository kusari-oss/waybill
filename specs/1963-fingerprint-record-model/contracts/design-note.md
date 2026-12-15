# Contract: `design.md`, the deliverable (spec 1963)

The note answers #1832. It is complete when each section below exists and meets its rule. The checks are SC-001 to SC-004.

1. **Decisions.**
   - #1832's five questions, each answered in a sentence.
   - Questions 3–5 cite spec 1962 (Decisions 1, 3, 4).
   - Questions 1–2 cite the sections below.
2. **The model.**
   - The library entry's new fields (data-model H1, as confirmed or corrected), each with its rule.
   - The closed kind sets, for evidence and for discriminators.
   - How a candidate set is formed and narrowed, including FR-004's case: a symbol set several entries satisfy.
3. **Cases** (FR-002): the six case rows, each citing a measurement.
4. **Discriminators** (FR-006): present and decisive, per root. One row says what waybill reads today.
5. **Versions** (FR-007): the version rows. The note lists the libraries that get ranges and those that do not.
6. **Output** (FR-008):
   - **Formats:** CycloneDX 1.6 and 1.7, SPDX 2.3 and SPDX 3.0.1.
   - **Examples:** one narrowed and one ambiguous, each as a JSON fragment.
   - **Audit:** native fields first, with the Principle V audit for each `waybill:` row.
7. **Version-2 dispositions** (FR-005): nine rows, plus the code retired and the matcher logic ported.
8. **Migration** (FR-009):
   - **Records:** all 29, each with a destination and any identity change.
   - **Flags:** each `--fingerprints-*` flag, mapped to its alias or with the reason it has none.
   - **The `libcurl`/`curl` slug:** one slug chosen.
   - **Version-2 code.**
9. **What the note does not settle**, and the implementation issue it hands over (FR-014).

**Rules for the whole note:**
- **Sources:** every number cites a file under `measurements/`. A prediction says so (FR-003).
- **No tool names** from comparisons (FR-011).
