# Feature Specification: Let operators select which catalogers run

**Feature Branch**: `1703-cataloger-selection`
**Created**: 2026-12-07
**Status**: Draft
**Input**: #1484. Builds on #1483 (specs 1689 to 1701) and specs 1692, 1693, 1696.

## Context

**Where things stand.** After #1483, every part of a scan that finds components is a *cataloger*: a named unit behind one interface, in one of four lists:
- the 40 package readers;
- the binary tier;
- the Nix closure read;
- the file tier.

Each has a stable identifier. Each declares the ecosystems it inventories, what it reads from other catalogers, and whether it claims files.

**The gap.** Operators still cannot choose which catalogers run. The only controls are per-feature flags:
- `--no-binary-scan` (with modes `go`, `elf`, `symbols`, `all`);
- `--file-inventory`;
- `--nix-closure`;
- `--no-package-db`.

So nobody can say "only the OS package readers", "everything except Maven", or "what catalogers are there at all?".

**Who needs it:**
- **Scoping.** A scan that should describe one ecosystem in a polyglot tree.
- **Speed.** Skipping catalogers known to be irrelevant to a target.
- **Triage.** Isolating which cataloger produced a component.

**What earlier specs give this one:**
- Spec 1693 records a cataloger that ran without an input another cataloger was supposed to provide, as `input-unavailable` in `waybill:cataloger-failures` (C255).
- Spec 1696 does the same for path claims.

Deselecting a producer is the same situation with one difference: the operator chose it, so it is not a failure.

**The standing assumption** (the maintainer's, for the plugin work): no selection given means byte-identical output.

## Clarifications

### Session 2026-12-07

- Q: What shape does the selection option take? → A: One option, `--catalogers <terms>`, comma-separated. Bare terms replace the default set; `+term` / `-term` add to or remove from it; mixing bare and prefixed terms in one value is refused. Terms are identifiers or `key:value` tags (`ecosystem:npm`, `tier:binary`).
- Q: Where does the listing live? → A: A new noun: `waybill catalogers list`, with `--json` for the machine-readable form.
- Q: What happens when a selection contradicts an existing flag (e.g. `+binary` with `--no-binary-scan=all`, `+file` with `--file-inventory=off`)? → A: The scan is refused before anything runs (exit 1), naming the contradicting selection term and flag.
- Q: How do the document's completeness claims treat a deselection? → A: As a known gap: graph completeness `partial`, each ecosystem the deselected catalogers cover `incomplete`, with a reason code naming the operator's choice. Never `unknown`.
- Q: What does the document-scope record contain? → A: Two sorted identifier lists, `ran` and `deselected` (the default set minus what ran). A cataloger added beyond the default appears in `ran` with a marker. The `--catalogers` expression itself is not recorded.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - See what catalogers exist (Priority: P1)

An operator wants to know what waybill can look for before choosing. They run a listing command and see every cataloger: its identifier, its tags (ecosystem, tier, kind of evidence), what it depends on, and whether it runs by default. A machine-readable form lets scripts use the same list.

**Why this priority**: an operator cannot select what they cannot name. The listing also documents the tags the selection uses.

**Independent Test**: run the listing, in both forms, and compare the identifiers with the catalogers a scan registers. The two sets must be equal.

**Acceptance Scenarios**:

1. **Given** the built-in catalogers, **When** the listing runs, **Then** every cataloger appears once, with its identifier, phase, tags, inputs and whether it is in the default set.
2. **Given** the machine-readable form, **When** it is parsed, **Then** it holds the same information, and its identifiers are exactly the ones a scan can select.

---

### User Story 2 - Choose which catalogers run (Priority: P1)

An operator scans with a selection: only some catalogers, or the default set with some added or removed, named by identifier or by tag. The scan runs exactly those. The document says which ran, because the set differs from the default.

**Why this priority**: this is the feature.

**Independent Test**: scan a tree with components from several ecosystems:
- with no selection: identical to today;
- with a selection that removes one ecosystem's catalogers: those components are absent, and the record names the set;
- with a selection that keeps only one: only that ecosystem's components are present.

**Acceptance Scenarios**:

1. **Given** no selection, **When** a tree is scanned, **Then** the documents are byte-identical to today's, and the new record is absent.
2. **Given** a selection that removes catalogers by identifier or by tag, **When** a tree is scanned, **Then**:
   - those catalogers do not run, and the rest do;
   - the documents record the set that ran;
   - the completeness claims mark the ecosystems the removed catalogers cover as a known gap (FR-009a).
3. **Given** a selection that replaces the default set, **When** a tree is scanned, **Then** only the named catalogers run.
4. **Given** a selection naming an identifier or tag that does not exist, **When** the scan starts, **Then** it is refused before any cataloger runs, with an error naming what was not recognised and exit status 1.

---

### User Story 3 - Deselecting a dependency is honest, not alarming (Priority: P2)

An operator deselects a cataloger whose output another one reads, for example the Python reader whose file ownership the binary tier uses (to be confirmed by FR-002). The consumer still runs. The document says it ran without that input because the operator chose so: it does not report a failure, and it does not lower the scan's completeness verdict to "unknown".

**Why this priority**: without this, the first natural selection ("no Python") would either silently change what another cataloger reports, or make every such document look broken.

**Independent Test**: deselect each producer the measurement finds. Its consumers are recorded as having run without it, marked as the operator's choice, and the verdict is not lowered on that account.

**Acceptance Scenarios**:

1. **Given** a deselected producer, **When** a tree is scanned, **Then** each consumer of it runs, and the document records that it ran without that input by the operator's choice.
2. **Given** the same tree with the producer lost by failure (spec 1693's case), **When** it is scanned, **Then** the record and the verdict are as they are today. The two cases can be told apart.

---

### User Story 4 - The existing flags keep working (Priority: P3)

An operator's existing commands, using `--no-binary-scan`, keep doing what they did. In this part the flag keeps its own path. A selection that contradicts it is refused. Expressing its `all` and `go` modes as a selection changes what those documents say, so it is the second part's (FR-013).

**Independent Test**: each `--no-binary-scan` mode gives the documents it gives today.

**Acceptance Scenarios**:

1. **Given** each mode of `--no-binary-scan`, **When** a tree is scanned, **Then** the documents are byte-identical to today's.

### Edge Cases

- **A selection that leaves nothing** (`-` terms removing every cataloger). The scan runs, finds nothing, and the record says `ran` is empty. It is not an error, because the operator chose it. An empty value (`--catalogers ""`) or an empty term (`a,,b`) is refused as malformed.
- **The same cataloger added and removed.** The later term wins, and the record shows the result.
- **A tag that matches no cataloger.** Refused, like an unknown identifier: a tag the listing does not show is not a tag.
- **A selection combined with an existing flag that contradicts it** (selecting the binary tier with `--no-binary-scan=all`, or the file tier with `--file-inventory=off`). The scan is refused before anything runs, with exit status 1 and a message naming the term and the flag. It is never resolved silently. FR-003 lists every such pair. Only **adding** a cataloger a flag turns off contradicts it; **removing** one a flag turns on narrows what the flag asked for, and is recorded as a deselection (`-nix_closure` with `--nix-closure` runs no closure read and says so).
- **Selection inside an opened archive.** An archive member's scan uses the same selection as the scan.
- **The resolved-phase and scan-wide catalogers** (the file tier, the closure read). They are selectable like any other, and their existing flags (`--file-inventory`, `--nix-closure`) keep their meaning.
- **`repo report`.** It runs the package readers only and has no selection in this spec.

## Requirements *(mandatory)*

### Measured first

- **FR-001**: Before any change, for every cataloger, record what it emits on the existing fixture trees and the corpus targets: the ecosystems, the tier (`waybill:sbom-tier`), and the kind of evidence (manifest, lockfile, installed database, binary, archive, file). Tags are derived from this, not written by hand. A cataloger that emits nothing on any tree is listed with the reason.
- **FR-002**: Before any change, list every producer→consumer edge: declared inputs (spec 1693), path claims (spec 1696), and any fact a later step of the scan reads. For each, say what a consumer does without it today.
- **FR-003**: Before any change, list every existing flag that turns catalogers on or off, or changes what one does. For each, predict and then check whether it is a selection of catalogers or a feature inside one.
- **FR-004**: Before any change, audit CycloneDX and SPDX (2.3 and 3) for a native way to record which tools or catalogers produced a document, and to record an operator's exclusion. Cite the result (Principle V).

### Behaviour

- **FR-005**: Every cataloger MUST carry tags for at least its ecosystem, its tier and its kind of evidence, derived as FR-001 measured. The ecosystem tags are what the cataloger emits, which may be more than `covers()`: the binary tier, the file tier and the Nix closure read declare no `covers()` but emit many ecosystems. The tier vocabulary is the measured one, not a fixed list.
- **FR-006**: `sbom scan` MUST accept one selection option, `--catalogers <terms>`, comma-separated:
  - bare terms (`npm,pip`) replace the default set;
  - `+term` / `-term` add to or remove from it, applied in order;
  - a value mixing bare and prefixed terms is refused;
  - a term is an identifier or a `key:value` tag (`ecosystem:npm`, `tier:binary`).
- **FR-006a**: **The default set** is the catalogers this invocation would run with no `--catalogers`, given its other flags:
  - the Nix closure read only under `--nix-closure`;
  - the file tier only when `--file-inventory` is not `off`;
  - the binary tier and go_binary as `--no-binary-scan` leaves them;
  - every package reader unless `--no-package-db`.

  `+term` adds a cataloger outside that set (subject to FR-011's contradiction rule). `deselected` and `added` (FR-010) are measured against it.
- **FR-007**: A selection naming an identifier or tag that does not exist MUST be refused before any cataloger runs: exit status 1, an error naming each unrecognised term, no document.
- **FR-008**: `waybill catalogers list` MUST print every cataloger's identifier, phase, tags, declared inputs, and whether it is in the default set. Human-readable by default; `--json` for the machine-readable form.
- **FR-009**: A deselected producer's consumers MUST run, and MUST be recorded as having run without it by the operator's choice. That consumer record MUST NOT lower any verdict on its own account. Use spec 1693's record with a new reason, or a separate record, as the measurement and FR-004's audit decide. A real failure MUST still be recorded as today, and the two MUST be distinguishable.
- **FR-009a**: A deselection is a known gap (specs 1692, 1698):
  - graph completeness is `partial`, with a reason code naming the operator's choice and the deselected catalogers (those in the default set, FR-006a, that did not run);
  - each ecosystem a deselected cataloger covers that is **present in the document** is `incomplete` in the compositions and the SPDX equivalents. An absent ecosystem gets no new composition: the reason code and the record (FR-010) name what was not looked for;
  - nothing is lowered to `unknown` on a deselection's account;
  - with no selection, or a selection that equals the default set, nothing changes.
- **FR-010**: When the set that ran differs from the default, a document-scope record MUST appear in all three formats, with a `sbom-format-mapping` row and extractors, using a native construct where FR-004 finds one. It holds:
  - `ran`: the sorted identifiers of the catalogers that ran, a cataloger added beyond the default marked as such;
  - `deselected`: the sorted identifiers of the default set that did not run.

  The `--catalogers` expression itself is not recorded: equivalent expressions give the same record.
- **FR-011**: `--no-binary-scan` MUST keep its behaviour and its own code path in this part. Expressing its `all` and `go` modes as a selection is the second part (FR-013); its `elf` and `symbols` modes select inside the binary tier and stay flags. A selection that **adds** a cataloger an existing flag turns off MUST be refused before any cataloger runs, with exit status 1 and a message naming the selection term and the flag.
- **FR-012**: With no selection given, every document, warning set and exit status MUST be byte-identical to today's: the format goldens, the corpus goldens and the existing suites. The new record is absent.
- **FR-013**: If FR-001 to FR-004 show this is too much for one change, it MUST be split before any code. First: tags, the listing, and selection by identifier. Second: tag expressions, per-target defaults and folding the existing flags. The spec says what is left.
- **FR-014**: No new dependency is added.

## Success Criteria *(mandatory)*

- **SC-001**: The listing names every cataloger a scan can run, and nothing else, in both forms.
- **SC-002**: On a multi-ecosystem tree:
  - removing an ecosystem's catalogers removes exactly its components;
  - keeping only one keeps exactly its components;
  - the record names the set in all three formats.
- **SC-003**: An unknown identifier or tag is refused in 100% of tested cases, before any cataloger runs.
- **SC-004**: Deselecting each measured producer never lowers a verdict to "unknown", and a real failure of the same producer still does.
- **SC-004a**: Deselecting a cataloger makes graph completeness `partial` and each ecosystem it covers `incomplete`, with the operator's-choice reason code, in all three formats.
- **SC-005**: With no selection, every golden and corpus document is byte-identical.
- **SC-006**: Every `--no-binary-scan` mode gives byte-identical documents.
- **SC-007**: Every mutation of the selection, the refusal, the dependency record and the document record is caught by a test.

## Assumptions

- **Selection applies to `sbom scan`.** `repo report` and trace mode are out of scope.
- **The default set** is defined by FR-006a. Defaults expressed as tags, per scan target (#1484 item 3), belong to the second part.

## Out of Scope

- Out-of-tree or runtime-loaded catalogers (#453).
- Changing what any cataloger detects.
- Selection in `repo report` and in trace mode.
- #1483's remaining items (passes as hooks, shared-type cleanup).
- The second part (FR-013): per-target defaults expressed as tags, and expressing `--no-binary-scan`'s `all` and `go` modes as a selection.
