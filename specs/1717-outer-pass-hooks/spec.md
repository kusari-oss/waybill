# Feature Specification: Cataloger pass hooks, part 2: the scan's outer function

**Feature Branch**: `1717-outer-pass-hooks`
**Created**: 2026-12-10
**Status**: Draft
**Input**: #1483 item 5, part 2; fixes #1889. Builds on spec 1704 (part 1: the `Pass` interface and the central reader function's eight passes), spec 1693 (inputs between catalogers) and spec 1703 (operator selection).

## Context

Spec 1704 gave cross-reader passes one interface (`scan_fs/catalog/passes.rs`). A pass declares its identifier, what it reads and writes, and `after`/`before` anchors. Admission is a stable topological sort that refuses cycles and reads no earlier pass provides. A pass that may fail is undone and recorded in C255 as `pass-failed`. Part 1 moved the eight passes of the central reader function. **The scan's outer function (`scan_fs::scan_path_with`) still calls each of its passes by name.**

**Measured at `e361764e`** (main after v0.21.0; its production code equals `38180b53`'s):

- **Size:** `scan_path_with` starts at `scan_fs/mod.rs:467` and is 1,581 lines.
- **Steps that edit shared state:** a search finds at least 20 steps that edit the entry list, the components or the relationships. They fall in two stages.
  - **Over entries, after the binary tier's entries join the list** (`db_entries.extend(binary_tier.entries)`):
    - installed-library resolution, which splices its entries ahead of the binary tier's by index;
    - `library_identity::reconcile` and `reconcile_fingerprints`;
    - `file_package_owners`;
    - `therock::join`, `join_bundled`, `owned::attach`, `vendored_owners`, `contain_listed` and `licence_files::attach`.
  - **Over components, after entries become components:**
    - `apply_go_cache_zip_filter` and `nix::attach_inputs_to_projects`;
    - `cmake_search_pair::pair`, `cmake::projects::mark_vendored`, `cmake_link_attach::apply_scope` and `cmake_search_pair::apply_scope`;
    - `apply_lifecycle_scope_to_edges` and `reconcile_design_source_tiers`;
    - `pants_go::enrich`;
    - `canonicalize_source_files_by_purl`, the CPE synthesis after it, and `tag_main_modules_with_workspace_root`.

  Five of these were added since spec 1704's inventory at `4223f04e`, by the ROCm specs 1705, 1713 and 1714. This is a candidate list, not the classification; FR-001 makes it.
- **Not passes:** the conversion from entries to components reads files (deep hashing, `copyright`, apk and rpm file lists) and emits edges. Those steps are conversion and reading.
- **Where the interface puts this function:** it names its place `Place::Components`, and the binary tier's joins `FixedPoint::BinaryJoin`, a point of that place. `Place::Entries` belongs to the central reader function. Representing two stages in one function is new.
- **#1889, reproduced on main:** on `waybill-cli/tests/fixtures/pants_go`, both scans carry 13 `waybill:pants-target` annotations:
  - the default scan;
  - `--catalogers=-pants_go`, whose document also records `{"cataloger":"pants_go","reason":"deselected"}` in C255.

  The cause: `pants_go::enrich` receives the BUILD files the `pants_go` cataloger found. When that list is empty, it walks the tree itself (`pants_common::discover_build_files`). The list is empty when `pants_go` was deselected, was lost, or did not run (`--no-package-db`), and also when the tree has no BUILD files. In that last case the walk finds nothing, on every scan.

## User Scenarios & Testing *(mandatory)*

The users are the people who maintain and extend waybill: today its maintainers, later the authors of out-of-tree catalogers (#453), who need to know where their output is edited. An operator who deselects a cataloger is also a user (US2).

### User Story 1 - The outer function's passes are declared, not called (Priority: P1)

A maintainer adding or changing a step that edits what several catalogers produced in the scan's outer function declares it as a pass: what it reads, what it writes, where it runs. They do not find a line in a 1,581-line function. The scan runs these passes in an order derived from the declarations, and the documents are the same as before.

**Why this priority**: it is the feature, and part 3 and later plugin work depend on it.

**Independent Test**: on every committed baseline tree, the format goldens and the corpus targets, scan at the base commit and on this branch; every document is byte-identical, except US2's trees. A search of the outer function at the base commit finds the passes by name (positive control), and on this branch finds none.

**Acceptance Scenarios**:

1. **Given** the outer function's passes on the interface, **When** any committed tree is scanned, **Then** the documents equal the base commit's byte for byte.
2. **Given** two adjacent passes whose order changes a document (measured, FR-004), **When** their declarations are swapped or their dependency removed, **Then** admission refuses the list or a test fails.
3. **Given** a pass declared to read what no earlier step provides, **When** the list is admitted, **Then** it is refused, as in part 1.

---

### User Story 2 - A deselected or lost cataloger's output is not re-created (Priority: P1)

An operator runs `--catalogers=-pants_go`. The document records `pants_go` as deselected and carries nothing `pants_go` would have produced. Today it still carries `pants_go`'s 13 annotations, because a pass recovers the missing input by walking the tree itself (#1889).

**Why this priority**: a document that says a cataloger was not run while carrying its output contradicts itself, which breaks spec 1703's promise.

**Independent Test**: `waybill-cli/tests/fixtures/pants_go` scanned three ways: default (13 annotations, unchanged), `--catalogers=-pants_go` (0), and with `pants_go` lost (0, recorded as FR-006 decides).

**Acceptance Scenarios**:

1. **Given** `pants_go` deselected, **When** the tree is scanned, **Then** no component carries `waybill:pants-target`, and C255 records the deselection.
2. **Given** `pants_go` lost (it fails, or its registration is refused), **When** the tree is scanned, **Then** no component carries `waybill:pants-target`, and C255 records the loss.
3. **Given** `pants_go` ran and found no BUILD files, **When** the tree is scanned, **Then** no pass walks the tree looking for BUILD files.
4. **Given** the default scan, **When** the tree is scanned, **Then** the 13 annotations are unchanged.

---

### Edge Cases

- **`--no-package-db`.** No package cataloger runs. Today `pants_go::enrich` still walks the tree. It must not; with no Go components there is nothing for it to annotate, so the document is predicted unchanged (measured, FR-008).
- **`--no-binary-scan=all`.** The binary tier is not registered. Passes reading its results (owned binaries, embedded findings, archives) receive nothing, as today; documents unchanged.
- **A tree whose BUILD files the fallback walk finds but the shared walk does not** (a depth or skip-set difference). Removing the fallback would then drop annotations. FR-007 measures this before the fallback is removed.
- **Opened archives.** The outer function also runs for each opened archive member. The passes run there too, in the same order.
- **Entry order.** Installed-library resolution splices its entries at the binary tier's starting index. Entry order is a measured dependency, not an accident.
- **A pass whose input producer ran but produced nothing.** That is not a deselection or a loss; the pass runs with empty input and does nothing.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Before any code moves, every step of `scan_path_with` MUST be inventoried at the base commit and classified, as spec 1704's `measurements/steps.md` did:
  - classes: pass, join, copy, entry order, conversion or reading, other;
  - each step with its line, what it reads and what it writes;
  - steps the candidate list above missed are marked new.
- **FR-002**: Every step FR-001 classes as a pass MUST run through the `Pass` interface. `scan_path_with` then calls no pass by name. `tests/cataloger_reachability.rs` checks this, with a control built from the base commit's calls.
- **FR-003**: The two stages (over entries after the binary tier's join; over components after conversion) MUST be represented so that no pass can be ordered across the binary tier's join or across the conversion. The interface names this function's place `Place::Components` and gives it `FixedPoint::BinaryJoin`. Whether the stages are one place with an ordering boundary or two places is decided at plan time. `Place::Entries` stays the central reader function's.
- **FR-004**: Before reads, writes and anchors are declared, the effect of order MUST be measured. Within each stage, swap each adjacent pair, scan the baseline trees, and record whether any document changes. A pair that changes a document MUST be ordered by declared data flow or an anchor; a pair that changes nothing MUST NOT be anchored without a stated reason.
- **FR-005**: A pass MUST declare which catalogers' outputs it reads, as a cataloger does (spec 1693). It receives each as present, not produced, or unavailable.
- **FR-006**: A pass MUST NOT re-create the output of a cataloger that was deselected or lost. When a declared producer is unavailable, the pass does not do the work that depends on it. **Default, to be confirmed in clarify:** the pass is skipped. C255 records it the way it records a cataloger reading a missing input (spec 1693 `input-unavailable`, spec 1703 `input-deselected`), naming the pass as `pass:<name>` and the producer as `input`.
- **FR-007**: `pants_go::enrich` MUST NOT walk the tree to find BUILD files. Before its fallback walk is removed, the fallback MUST be run beside the shared walk on every committed baseline tree and every corpus target, recording any BUILD file the fallback finds that the `pants_go` cataloger did not. If one is found, it is reported, and the spec is amended before implementation; the cataloger's walk is what should find it.
- **FR-008**: Every document MUST stay byte-identical against the base commit:
  - every committed baseline, the format goldens and the 84 corpus goldens;
  - the `--no-package-db` and `--no-binary-scan=all` scans of the trees that have baselines.

  The exception is US2's trees, whose changes are predicted in writing before the run: the annotations removed, and the C255 entry FR-006 decides.
- **FR-009**: A pass MAY be declared able to fail only if the inventory shows a way for it to fail; otherwise it is not.
- **FR-010**: Nothing in the scan command (`scan_cmd::execute`) changes. Its passes, `ClosureJoin` and `ResolvedPhase` are part 3.
- **FR-011**: Zero new Cargo dependencies.
- **FR-012**: The mapping document's C255 section MUST describe the entries a pass can add, if FR-006's decision adds any.

### Key Entities

- **Pass**: a step that edits what several catalogers produced, with declared reads, writes, anchors and (new here) cataloger inputs.
- **Stage**: the part of the outer function a pass runs in. Entries after the binary tier's join, or components after conversion.
- **Fixed point**: a position no pass crosses. `BinaryJoin`, and the conversion from entries to components.
- **Cataloger input of a pass**: a cataloger's output the pass reads: present, not produced, or unavailable (deselected or lost).
- **C255 entry**: `waybill:cataloger-failures`, which already names passes (`pass:<name>`, `pass-failed`) and inputs (`input-unavailable`, `input-deselected`).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `scan_path_with` calls 0 passes by name. The same search at the base commit finds every pass FR-001 lists (positive control).
- **SC-002**: Every committed baseline, format golden and corpus golden (84) is byte-identical to the base commit, except US2's trees, which change exactly as predicted.
- **SC-003**: On `tests/fixtures/pants_go`:
  - the default scan carries 13 `waybill:pants-target` annotations, as before;
  - with `pants_go` deselected or lost, it carries 0, from 13.
- **SC-004**: Across the committed baseline trees, the tree walk for BUILD files outside the shared walk runs 0 times, from the number of scans without BUILD files at the base commit (counted at the base commit first).
- **SC-005**: Every adjacent pair of passes is either measured order-independent or ordered by declaration, and the measurement is committed. Mutating a declared dependency fails a test.
- **SC-006**: Scan time on a large tree (the ROCm SDK) is within noise of the base commit, wall and user, over interleaved rounds whose order alternates each round. Removing the fallback walk can only reduce it; the size of any reduction is predicted before the run.

## Assumptions

- **The interface is spec 1704's.** Additions are limited to what this part needs: cataloger inputs for passes (FR-005) and a representation of the two stages (FR-003).
- **"About 13 passes" was an undercount.** The search found at least 20 candidate steps; FR-001's classification decides the final number.
- **Base commit:** `e361764e`. Its production code equals `38180b53`, where the description's figures were measured.
- **The steps that read files during conversion are not passes.** They are listed in the inventory and not moved here; if any should become a cataloger, that is a later slice.
- **Synthetic `waybill-fixture-*` trees only.** Test baselines are saved at the base commit before any code changes.
