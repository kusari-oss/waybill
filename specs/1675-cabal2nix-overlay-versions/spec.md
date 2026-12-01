# Feature Specification: Haskell versions from repository overlay pins

**Feature Branch**: `1675-cabal2nix-overlay-versions`
**Created**: 2026-11-30
**Status**: Draft
**Input**: #1763. Refs #1457.

## Context

Without `--nix-closure`, a Nix-built Haskell project's dependency versions come from the stock package set at the nixpkgs revision `flake.lock` pins (m926 for declared dependencies, m985 for the transitive runtime closure). C169 `waybill:nixpkgs-resolved-via` records that revision.

A repository can replace a package in that set with its own expression. The common shape is a cabal2nix file reached from an overlay:

```
flake.nix                 haskellPackages.override { overrides = hfinal: hprev: {
                            commonmark = hfinal.callPackage ./nix/deps/commonmark.nix { }; }; }
nix/deps/commonmark.nix   mkDerivation { pname = "commonmark"; version = "0.3.2"; sha256 = ...; }
```

Overlays also pin a version inline, with no file: `hprev.callHackage "commonmark" "0.3.2" { }` or `hprev.callHackageDirect { pkg = "commonmark"; ver = "0.3.2"; sha256 = ...; } { }`. This spec calls all three an **overlay pin**: a binding under the scan root that replaces a package-set attribute with a literal name and version.

The build uses 0.3.2. The document reports the package set's version, 0.2.6.1, and C174 records `disagreements: 0` (#1763, reproduced on main at `325fcec2`). #1457 added a C172 disagreement only when the package-set version violates a requirement range the manifest declares, so an overlay with no bound, or a loose one, is silent. A wrong version stated with full confidence is the worst failure for a scanner: the version is the vulnerability-matching key.

`--nix-eval` doesn't help, because it evaluates nixpkgs, not the repository's overlay. `--nix-closure` does, since the closure's versions are what was built (#1046). This spec concerns the file-reading pass, wherever it runs, including inside `--nix-closure` scans (FR-009).

The open question is how far a static reader can trust such a file. This spec answers it by measurement first and chooses the behaviour from the record.

## Clarifications

### Session 2026-11-30

- Q: If no public corpus target lets an overlay version be compared with what `--nix-closure` built, which shape is emitted? → A: The overlay's version, marked low-confidence (read statically; that the override applies to the built package set is not verified), with the package-set version kept visible as superseded. A false positive that states its doubt is preferred to a silent wrong version.
- Q (2026-12-01, during implementation): Should a closure member be confirmed against an overlay pin, rather than keeping the pre-overlay set for the identity pass? → A: Yes. Otherwise a built member the overlay pins stays `pkg:generic` beside a declared twin of another identity (research R8).
- Q: Which overlay forms are read? → A: cabal2nix files reached by `callPackage`, and inline `callHackage "<name>" "<version>"` and `callHackageDirect { pkg; ver; sha256; }` with literal name and version. All three follow the same rules (literal only, referenced only, outcomes A/A′/B). Planning added `packagesFromDirectory`, the form the public corpus actually uses, and string-valued `packageSourceOverrides`, which nixpkgs implements as `callHackage` (research R1).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The overlay shapes and their accuracy are measured (Priority: P1)

A maintainer deciding #1763 gets a committed, reproducible record of three things on the public corpus:

- every overlay pin under the scan root, in each of the three forms;
- whether each is reachable from an overlay;
- how often each pin's version agrees with what was actually built.

**Why this priority**: the behaviour (US2) depends on it. If static reading disagrees with the build, the right change is a disagreement record, not a replacement version.

**Independent Test**: re-running the committed probe on the recorded inputs reproduces the recorded counts.

**Acceptance Scenarios**:

1. **Given** the public Haskell and closure corpus targets on main, **When** the probe runs, **Then** it lists every `.nix` file holding an `mkDerivation` with literal `pname` and `version`, and every inline `callHackage`/`callHackageDirect` binding. For each pin it records its form, whether a `callPackage` in the repository reaches it (files only), the overlay form that does (`overrides = hfinal: hprev:`, `extend`, `overrideScope`, `haskell.packages.<ghc>.override`, `packageOverrides`, or another named form), and whether the name also has an entry in the pinned package set.
2. **Given** a target that can also be scanned under `--nix-closure`, **When** the probe compares each overlaid package, **Then** it records the closure's version, the package-set version waybill emits today, and the overlay pin's literal version, with the count of agreements per source.
3. **Given** the pins found, **Then** the record counts those a static reader would misread: a non-literal name or version (interpolation, `lib.` calls), a `pname` or `pkg` that differs from the attribute it is bound to, several pins for one name, and files nothing references.
4. **Given** the record, **Then** it names one outcome, A, A′ or B (FR-004), and quotes the rows that decide it.

### User Story 2 - A scan reports the overlay's version, or says it disagrees (Priority: P2)

A scanner user scanning a Nix-built Haskell project whose overlay replaces a package no longer gets the package set's version without comment. Which of the following happens depends on the outcome:

- **Outcome A:** the component carries the overlay pin's version and says where it came from.
- **Outcome A′** (no public ground truth): the same, and it also says the version was read statically and not verified against a build.
- **Outcome B:** the component keeps the package-set version and carries a C172 disagreement naming the overlay pin's file and its version.

**Why this priority**: this is the defect in #1763. It is conditional on US1 only for which of the three shapes is emitted. That something changes is not in question.

**Independent Test**: fixtures whose overlay replaces a `waybill-fixture-*` package at a version different from the stubbed package set, one per form (cabal2nix file, `callHackage`, `callHackageDirect`). Each scan emits the outcome's shape in all three formats and passes the parity check.

**Acceptance Scenarios**:

1. **Given** an overlay pin with a literal name and version for a package the set also carries at a different version, **When** the project is scanned without `--nix-closure`, **Then** the component's version and annotations follow FR-005 (A), FR-005 plus FR-005a (A′) or FR-006 (B), in CycloneDX, SPDX 2.3 and SPDX 3.
2. **Given** the same pin at the same version as the package set, **Then** nothing changes but the provenance FR-005 requires under outcome A or A′. No disagreement is recorded.
3. **Given** the same project scanned with `--nix-closure`, **Then** closure members and the merge that joins a declared component to its closure member are unchanged, and the declared component the file-reading pass produces takes the overlay pin, as in scenario 1 (FR-009).

### User Story 3 - An overlay waybill can't read is disclosed, never guessed (Priority: P3)

A scanner user whose overlay pin has a computed version learns that the reported version may not be the built one. The version is never inferred.

**Why this priority**: it bounds the change. It is what keeps outcomes A and A′ from turning a silent error into a confident wrong answer.

**Independent Test**: a fixture with an interpolated `version` keeps the package-set version and carries a reason naming the file.

**Acceptance Scenarios**:

1. **Given** an overlay pin whose version is not a string literal, **Then** the component keeps the package-set version and records that the overlay could not be read, naming the file.
2. **Given** a cabal2nix file that nothing in the repository references, **Then** the output is byte-identical to main.

### Edge Cases

- **Several pins bind one name** (e.g. per-compiler overlays): no single version is chosen. The component is treated as unreadable (FR-007) and the record names every file.
- **A pin's `pname` or `pkg` differs from the attribute it is bound to:** the attribute name is the package-set key and decides which component is affected. The record counts this case (US1-3).
- **A package the set does not carry at all, added only by the overlay:** with no package-set version to compare, the overlay version is the only one. Under outcome A or A′ it is used. Under outcome B the component keeps today's behaviour (`absent-from-package-set`) plus a C172 naming the file.
- **The overlaid package is a boot library:** boot libraries never take a package-set version (m926 FR-014c), and an overlay doesn't change that unless US1 shows boot-library overlays exist in the corpus. If they do, the record names them and the plan decides.
- **`--nix-eval` is on:** the evaluated version is still the package set's, since eval never sees the repository's overlay. An overlay pin takes precedence over it as it does over the parsed one, and the evaluated version is the one kept as superseded.
- **A `cabal.project.freeze` or `stack.yaml.lock` pins the same package:** the local pin keeps precedence over any Nix-derived version, as today (m926).
- **Overlays in a `.nix` file outside the repository** (a flake input): out of scope. Only files under the scan root are read.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The probe MUST read repository files, the pinned package set and, for ground truth, the closure. It MUST NOT read waybill output, except to record the version waybill emits today, which MUST be labelled as read from the golden documents.
- **FR-002**: The probe MUST be committed beside the spec, run as `python3 -I -B`, and record the run date and the sha256 of every input.
- **FR-003**: Every count in the spec, plan or record MUST come from the probe. If the corpus holds no target where an overlay version can be compared with a closure version, the record MUST say so, and that absence decides outcome **A′** (FR-004).
- **FR-004**: The decision MUST follow the record.
  - **A**: every overlay version that can be compared with a closure agrees with it, and the reachable-file question can be answered statically for the files found. The overlay version is used (FR-005).
  - **A′** (no comparable target): the overlay version is used as under A, and is also marked low-confidence (FR-005a).
  - **B**: any comparable overlay version disagrees with the closure, or reachability cannot be answered statically for the files found. The package-set version is kept and the disagreement is recorded (FR-006).
- **FR-005** (A, A′): for each package bound to an overlay pin with a literal name and version, the component MUST:
  - take that version;
  - record its source in C169 (`source: repository-overlay`, the pin's form, and its file's path relative to the scan root);
  - take its native source hash from the pin's `sha256` only when that hash is a Hackage tarball's: a cabal2nix file with no `src` or a Hackage `src`, or `callHackageDirect`. Otherwise it carries no hash, never the package set's (`callHackage` carries none). A git-sourced file (`fetchgit`, `fetchFromGitHub` with literal URL and revision) gets the `vcs_url` qualifier and `vcs` reference the closure tier gives the same source (research R3);
  - keep the package-set version it replaced visible, as superseded, whenever the two differ.
- **FR-005a** (A′): the component MUST also say, in all three formats, that the version was read statically and that the override's application to the built package set was not verified. The identity itself is not in doubt, so this is a provenance statement, not a lowered identity confidence.
- **FR-006** (B): for each such package whose overlay version differs from the emitted version, the component MUST carry a C172 disagreement naming the overlay pin's file and its version, whatever any requirement range says. C174 `disagreements` MUST count it.
- **FR-007**: A pin whose name or version is not a string literal, or a name bound to several pins, MUST never produce a version. The component MUST keep the package-set version and record why the overlay could not be read, naming the file(s).
- **FR-008**: Selection MUST follow the repository's own references: a cabal2nix file counts only if a `callPackage` or `packagesFromDirectory` (its `directory` a literal relative path, or a filter over exactly one such path) (or another form US1 names) inside an overlay binding in a `.nix` file under the scan root reaches it, and an inline pin counts only inside an overlay binding (an `overrides`, `extend`, `overrideScope` or equivalent attribute set). A file nothing references, a `callPackage` outside any overlay (such as a flake building the project itself), and a `callHackage` outside any overlay MUST have no effect.
- **FR-009** (revised 2026-12-01): No Nix evaluation. With `--nix-closure`, built versions stay authoritative: no closure member's version changes. The file-reading pass that also runs inside closure scans applies overlay pins like any other scan (research R5). The closure-identity pass sees the pinned set too, so a GHC-built member whose exact `(name, version)` a pin holds is confirmed against the pin (C201 `confirmed-repository-overlay`) by the same exact-version and GHC rules, and takes the identity the pin gives, `vcs_url` included for a git source. A declared component and its built member then share one PURL and are one component (research R8).
- **FR-010**: Main modules, components from other ecosystems, and components with a local lock or freeze pin MUST be unchanged. Spec 1666's C172 wording rules apply to any C172 this spec adds.
- **FR-011**: Every new or changed annotation MUST appear in all three formats with a parity-catalog extractor, and any new row or field MUST be documented in `docs/reference/sbom-format-mapping.md`.
- **FR-012**: The pin selection MUST be mutation-tested: accepting unreferenced files, accepting inline pins outside an overlay, and accepting non-literal versions must each fail a test.
- **FR-013**: Zero new Cargo dependencies.

### Key Entities

- **Overlay pin**: a binding under the scan root that replaces a package-set attribute with a literal name and version. Five forms: a cabal2nix file (`mkDerivation` with `pname`, `version`, usually `sha256`) reached by `callPackage` or by `packagesFromDirectory`; an inline `callHackage "<name>" "<version>"`; an inline `callHackageDirect { pkg; ver; sha256; }`; a string-valued `packageSourceOverrides` entry.
- **Overlay reference**: the `callPackage` or `packagesFromDirectory` inside an overlay binding under the scan root that binds a package-set attribute to a cabal2nix file.
- **Outcome record**: `measurements/` in this spec directory, holding the probe, its inputs' sha256s, the per-file table, the agreement counts and the named outcome.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Re-running the committed probe on the recorded inputs reproduces every count in the record.
- **SC-002**: On the #1763 fixture shape and its two inline equivalents, no component reports the package-set version without either the overlay version (A, A′) or a disagreement naming the overlay (B). Today 1 of 1 does.
- **SC-003**: No component's version is taken from a non-literal or ambiguous overlay pin, checked by fixture.
- **SC-004**: Corpus goldens change only on targets the record lists as carrying a referenced overlay pin. They are regenerated through the `public-corpus.yml` dispatch, and every changed line is explained by the record. Targets without one are byte-identical.
- **SC-005**: The three-format parity check passes on every fixture this spec adds.

## Assumptions

- The public Haskell corpus targets (10 non-closure, 5 closure) and their pins are those on main at the time of measurement.
- Ground truth for a version is what `--nix-closure` reports as built. Where that capture needs Linux, it runs on a branch-only CI job, as earlier closure specs did.
- cabal2nix output places `pname`, `version` and `sha256` as literal attributes of the `mkDerivation` argument. The probe checks that against the files it finds, not against this assumption.
- `callHackage` resolves its version through the all-cabal-hashes snapshot nixpkgs pins, so it carries no source hash of its own; `callHackageDirect`'s `sha256` is the Hackage tarball's.
- Fixtures use synthetic `waybill-fixture-*` names.
- One gate, one PR.
