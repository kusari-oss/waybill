# Feature Specification: Fingerprint records: what a record should be able to say (#1832)

**Feature Branch**: `1963-fingerprint-record-model`
**Created**: 2026-12-15
**Status**: Draft
**Input**: #1832, an investigation. The deliverable is a design note with a measurement behind each case it claims to cover, plus decisions on #1832's five questions. Implementing the design is a separate spec.

## Context

**A fingerprint names a library inside a binary by the symbols it defines.** Today a fingerprint record says only one thing: these symbols, at least N of them defined in a file, mean this one library. The result is usually `pkg:generic/<library>` with no version.

**It cannot say what real binaries need:**
- **several candidates:** forks share symbol sets (OpenSSL, LibreSSL, BoringSSL), and private copies are renamed;
- **what tells the candidates apart:** version strings, file names or sonames, symbols present or absent, ELF symbol versions (`OPENSSL_3.0.0`), section contents, build IDs;
- **a version:** from the symbols each release added or removed;
- **rules per binary format,** and statically linked or stripped code.

**Measured at `5dee7bbc`** (re-derived at plan time):
- **Three record sets, three shapes:**
  - **Built-in:** 7 records (openssl, zlib, libcurl, sqlite, pcre, pcre2, gnutls), compiled into waybill, matching defined symbols since spec 1688.
  - **Bundled libraries:** 15 records with upstream provenance (spec 1685). Four share a slug with a curated library (expat, gmp, liblzma, ncurses), and a reconciliation step joins them to installed-library records.
  - **External corpus:** 7 version-1 records (`library`, `symbols`, `min_symbols`, `target_purl`, `version_hint`, `notes`) plus an index. Upgraded to milestone 110's version-2 shape when loaded, and read only under `--fingerprints-corpus`, with `--fingerprints-source`, `--fingerprints-source-no-default` and `--fingerprints-rev`.
- **Slug drift:** the built-in table names curl `libcurl`; the curated libraries and the CPE table name it `curl`.
- **Milestone 110's version-2 record model is half built.**
  - **It declares:**
    - indicators: `symbol-set`, `rodata-literal`, `exact-hash` (build ID, Mach-O UUID, PE PDB);
    - `version_range`, `purl_aliases`, `cpe_candidates`, `architectures`, `abi`;
    - `collision.look_alikes`: purls sharing indicator kinds;
    - provenance tiers;
    - `suppress_when_self_identity_matches`.
  - **The matcher reads only** `purl_aliases`, `cpe_candidates` and `version_range`. The rest is declared and marked unused ("Phase 6").
- **Spec 1962's identity entries already identify one library by symbols it defines:** liblzma's anchor of kind `symbols`.

## Decisions already made

From spec 1962 (#1995, merged `5dee7bbc`). Not reopened here:
1. **Home (#1832 question 5).** Fingerprint records live in the identity corpus, the public repository `kusari-sandbox/waybill-fingerprints`, with the same machinery as `libraries/`:
   - a pinned snapshot embedded in each release;
   - `waybill corpus update` / `status`, explicit only;
   - `--corpus-rev` to reproduce a scan;
   - `--corpus-source <DIR>` for local and private sources, layered in order, adding or overriding, every override recorded;
   - the commit and any local source recorded in every document (C332, C333).
2. **Where a library's symbol records go.** Spec 1962's clarification 5: "#1832's symbol records join the same file", so a library's fingerprint goes in its `libraries/<slug>.json` entry. This spec says how; it does not reopen whether. It must, however, show how a symbol set shared by several libraries is expressed when each library has its own file (FR-004).
3. **Encoding (#1832 question 4).** JSON, one file per entry, decoded at one boundary into a typed model. A compiled index waits until the dataset grows by orders of magnitude.
4. **Exchange format (#1832 question 3).** Keep waybill's own format. The 2026-12-04 survey found no public fingerprint-to-identity specification; an optional one-way YARA-X export is a later choice.
5. **The engine stays code; records are data.** A record chooses from fixed sets (evidence kinds, discriminator kinds) and carries no code.

## Clarifications

### Session 2026-12-15

- Q: How does a document state an identification that stays ambiguous (for example a symbol set OpenSSL, LibreSSL and BoringSSL all fit)? → A: One component; nothing is concluded. It keeps its file-level identity, and each remaining candidate is listed as a possible identity with its confidence: native in CycloneDX (`evidence.identity[]`, `concludedValue`), a `waybill:` row in SPDX. Once narrowed to one, the component takes that library's identity. No component per candidate, and no candidate presented as the identity.
- Q: Where do the 29 current records go, and what happens to `--fingerprints-*`? → A: All 29 (7 built-in, 15 bundled, 7 external) move into the identity corpus as data in the implementation spec, joining their libraries' entries. `--fingerprints-corpus`, `--fingerprints-source`, `--fingerprints-source-no-default` and `--fingerprints-rev` become deprecated aliases of their `--corpus-*` equivalents, with a warning, for one release, then are removed.
- Q: Build on milestone 110's version-2 record code, or replace it? → A: Replace it. The target is spec 1962's library entry. Each version-2 field carries over only through its FR-005 disposition. The version-2 loader, record type and multi-source fetch are retired in the implementation spec, and matcher logic worth keeping (for example exact-hash indicators) is ported.
- Q: Does version inference from symbol ranges enter the model? → A: Only for a library whose versions the measurements show symbol ranges tell apart, and then as a range (for example `>=3.0, <3.2`) with its evidence. A library they cannot separate gets no version, as today.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Decide the record model on evidence (Priority: P1)

A maintainer about to implement fingerprint records reads one design note. For each case a record must handle, it says whether the proposed model covers it, shows the measurement that supports the claim, and says where the measurement came from. They can implement without re-deriving any of it.

**Why this priority**: It is #1832's whole purpose. Without measurements behind it, the model would be designed from guesses and rediscovered wrong in implementation (the milestone 839 lesson).

**Independent Test**: Read the note's case table. Every row names a measurement file under `measurements/`, and re-running that file's probe on the recorded input reproduces its numbers.

**Acceptance Scenarios**:

1. **Given** the case "forks share a symbol set", **When** the maintainer reads its row, **Then** it states how many symbols of each existing record OpenSSL 3.x, LibreSSL and BoringSSL each define, in builds named in the row, and which discriminator separates them.
2. **Given** a claim in the note, **When** it rests on a prediction rather than an observation, **Then** it is labelled as a prediction.
3. **Given** milestone 110's version-2 fields, **When** the maintainer reads the disposition table, **Then** every field is kept, changed or dropped, with a reason.

---

### User Story 2 - Decide how an uncertain identification appears in a document (Priority: P1)

A person reading an SBOM sees a component a fingerprint identified. When the evidence narrowed it to one library, they see that library and how sure the identification is. When it could not, they can tell which libraries remained, without a guess presented as a fact.

**Why this priority**: The output is what consumers depend on. A wrong choice here changes every document and every scanner that reads them.

**Independent Test**: The note gives, for one narrowed and one ambiguous example, the exact CycloneDX 1.6/1.7, SPDX 2.3 and SPDX 3.0.1 shape. Each shape uses a native field where one exists and a `waybill:` row only where none does, with the Principle V audit.

**Acceptance Scenarios**:

1. **Given** an identification narrowed to one library, **When** it is written, **Then** the note's shape shows the library, the evidence used, and a confidence.
2. **Given** an identification that stays ambiguous, **When** it is written, **Then** the note's shape is one component that keeps its file-level identity and lists each remaining candidate as a possible identity with its confidence (clarification 1). It does not pick one, add a component per candidate, or drop the candidates.

---

### User Story 3 - Know how today's records move to the new model (Priority: P2)

A maintainer planning the implementation sees where each of today's records goes:
- the 7 built-in records, the 15 bundled records and the external corpus's 7;
- what happens to `--fingerprints-*`;
- how the `libcurl`/`curl` slug is settled;
- what becomes of milestone 110's version-2 code.

**Why this priority**: Needed for the implementation spec, but it follows the model's decision.

**Independent Test**: The note's migration table lists every current record with its destination and any change to its identity. No current record is left unaccounted for.

**Acceptance Scenarios**:

1. **Given** the 29 current records, **When** the migration table is read, **Then** each has a destination in the identity corpus (clarification 2) and states whether its emitted identity would change.
2. **Given** each `--fingerprints-*` flag, **When** the migration table is read, **Then** it names the `--corpus-*` flag it becomes an alias of for one release, or says why it has none.
3. **Given** the `libcurl`/`curl` slug, **When** the note is read, **Then** one slug is chosen with its effect on existing documents.

---

### User Story 4 - Re-run any measurement later (Priority: P3)

Someone revisiting the design after a dataset or a format changes re-runs a measurement and gets the same numbers on the same input, or sees what moved.

**Why this priority**: Measurements of external builds drift. Probes kept beside the note make the finding reproducible (the CLAUDE.md rule).

**Independent Test**: Each probe under `measurements/` names its inputs by version and digest, and runs without manual steps beyond fetching those inputs.

**Acceptance Scenarios**:

1. **Given** a committed probe and its pinned inputs, **When** it is re-run, **Then** it reproduces the recorded numbers.

---

### Edge Cases

- **A shared symbol set spanning several library files:** how a set that OpenSSL and LibreSSL both satisfy is expressed when each library has its own entry file (Decision 2). The note says whether the engine derives the candidate set by matching every entry, or whether some cross-entry declaration is needed.
- **A renamed private copy** (TheRock's `librocm_sysdeps_*`): file names mislead, and symbols may be identical to upstream.
- **Stripped or statically linked code:** dynamic symbols may be gone, leaving only `.symtab`, strings, or nothing.
- **A discriminator that is present but not decisive** (two forks with the same soname): the note distinguishes "present" from "decisive".
- **A version claim from symbols** that holds for one distribution's build but not another's.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The investigation MUST produce one design note, committed with this spec, that decides the fingerprint record model and answers #1832's questions 1 and 2. It MUST record questions 3–5 as decided by spec 1962 (Decisions 1, 3, 4), with any refinement the measurements force.
- **FR-002**: For each case in scope (forks sharing a symbol set; renamed private copies; vendored builds; versions from symbol ranges; rules per binary format; statically linked and stripped code), the note MUST:
  - state whether the proposed model covers it;
  - cite at least one measurement on real binaries;
  - name the inputs by version and digest.
- **FR-003**: Every number in the note MUST trace to a committed observation under `measurements/`. Derived arithmetic and predictions MUST be labelled as such and kept out of tables presented as data.
- **FR-004**: The note MUST say how a symbol set satisfied by several libraries is expressed under one entry file per library (Decision 2). If the measurements show that cannot work, it MUST say so, with the evidence, and propose the smallest change.
- **FR-005**: The note MUST give a disposition (keep, change, drop) and a reason for every field of milestone 110's version-2 model: the indicators, `version_range`, `purl_aliases`, `cpe_candidates`, `architectures`, `abi`, `collision.look_alikes`, provenance tiers and `suppress_when_self_identity_matches`. The model replaces the version-2 record (clarification 3), so a "keep" or "change" says where in the library entry the field goes. The note also lists which version-2 code is retired and which matcher logic is ported.
- **FR-006**: The note MUST evaluate each discriminator on real trees and report two things: how often it is present, and how often it is decisive. The discriminators are version strings, file names and sonames, symbols present or absent, ELF symbol versions, section contents, and build IDs. It MUST also state whether waybill reads ELF symbol versions today.
- **FR-007**: The note MUST state whether symbols added or removed across releases tell versions apart, measured on at least two libraries across several releases.
  - **Where the measurements show they do** (clarification 4), version inference enters the model for that library, as a range (for example `>=3.0, <3.2`) carried with its evidence.
  - **Where they don't,** the library gets no version from symbols, as today. The note lists which measured libraries fall on each side.
- **FR-008**: The note MUST give the output shape for a narrowed and for an ambiguous identification in CycloneDX 1.6 and 1.7, SPDX 2.3 and SPDX 3.0.1. Each shape uses native fields first, with the Principle V audit for any `waybill:` row.
  - **Narrowed:** the component takes the library's identity, with the evidence used and a confidence.
  - **Ambiguous (clarification 1):** one component, keeping its file-level identity, with each remaining candidate listed as a possible identity and its confidence: `evidence.identity[]` with `concludedValue` in CycloneDX, a `waybill:` row in SPDX if the audit finds no native field.
- **FR-009**: The note MUST include a migration table covering every current record, the `--fingerprints-*` flags, the `libcurl`/`curl` slug, and milestone 110's version-2 code. For each item it states the destination and whether emitted identities would change.
  - **Records (clarification 2):** all 29 move into the identity corpus as data, each joining its library's entry; none stays in waybill's code.
  - **Flags (clarification 2):** each `--fingerprints-*` flag maps to its `--corpus-*` equivalent, as a deprecated alias with a warning for one release, then removed. Where a flag has no equivalent, the note says so: `--fingerprints-corpus` only opted in to data the embedded snapshot will carry, and `--fingerprints-source-no-default` drops the default source, which `--corpus-source` does not offer.
- **FR-010**: Measurements of TheRock MUST run only through the fixture repository's workflows; nothing from TheRock is fetched or scanned locally.
- **FR-011**: How consumers read the chosen ambiguous shape (clarification 1) MAY be measured, but results naming other tools MUST stay out of public artifacts. The note records only what the shape needs, with a neutral reason.
- **FR-012**: The investigation MUST NOT change any document waybill emits. A probe that needs code in waybill keeps it behind a test-only or debug-only path, as spec 1643's census did.
- **FR-013**: No new Cargo dependency.
- **FR-014**: On completion, an implementation issue MUST be filed whose scope is taken from the note, so implementation is a separate spec (#1832's "done when").

### Key Entities

- **Library entry** (spec 1962): one library's identity facts (names, banner or anchor, evidence). This feature decides how its symbol evidence is added.
- **Evidence kind:** a fixed kind of thing a binary carries that points at a library: a banner, an anchor, a symbol set. Entries choose kinds; the engine implements them.
- **Discriminator:** evidence that narrows a candidate set without naming a library on its own: a soname, an ELF symbol version, a symbol's absence.
- **Candidate set:** the libraries a binary's evidence is consistent with, before or after narrowing.
- **Measurement:** an observation on named, pinned inputs, with the probe that produced it.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: All six cases in scope have a row in the note's case table naming a committed measurement. No case is covered by assertion alone.
- **SC-002**: All 9 fields or groups of milestone 110's version-2 model listed in FR-005 have a disposition and a reason.
- **SC-003**: All 29 current records (7 built-in, 15 bundled, 7 external) appear in the migration table with a destination.
- **SC-004**: Each of #1832's five questions has a recorded decision, with questions 3–5 citing spec 1962.
- **SC-005**: Re-running any committed probe on its recorded inputs reproduces its recorded numbers.
- **SC-006**: Documents emitted before and after the investigation's changes are identical; if no waybill source changes, the check is trivial.
- **SC-007**: An implementation issue exists, linked from #1832, whose scope the note determines.

## Out of scope

- Implementing the model, the matcher, new CLI flags, or any change to emitted documents.
- Migrating any record. The note plans the migration; the implementation spec does it.
- Authenticated remote sources (spec 1962 clarification 2).

## Assumptions

- Inputs for local measurements: Homebrew's `openssl@3`, `gnutls`, `sqlite` and `pcre2` (Mach-O), upstream symbol lists for the version question, and whatever else the macOS host has. LibreSSL is not installed locally (measured at plan time), so it is measured on CI runners (Homebrew on macOS, Alpine on Linux).
- Inputs for remote measurements: a GitHub runner's `/usr` (ELF), a Windows runner's `System32` and the DLLs Git for Windows ships (PE), and the TheRock SDK fixture's census workflows (BoringSSL nested in gRPC, `librocm_sysdeps_*`).
- "Decisive" means the discriminator alone selects exactly one candidate among those the symbol set allows, on the measured inputs, and that candidate is the binary's known identity (research R8). A build ID names no library without a table of known IDs, so it is reported as present only (research R8).
- The note lives beside this spec. The reference docs change only in the implementation spec.

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in any fixture.
- TheRock only through the fixture repository's workflows.
- No tool comparisons in public artifacts.
- Probes committed under this spec's `measurements/`.
- Iteration: mostly measurement and writing. Run the gate only if code changes, and dispatch the corpus run only if documents could change (they should not).
