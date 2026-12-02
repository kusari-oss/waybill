# Feature Specification: The project's GHC without the closure, from Nix evaluation and from the Stack snapshot

**Feature Branch**: `1678-compiler-without-closure`
**Created**: 2026-12-01
**Status**: Draft
**Input**: #1789, #1790. Related: #1707 (GHC compiler advisories), milestone 966 (the boot-library table), spec 1650 (closure tiers), spec 1663 (Stack snapshots), spec 1666 (lock precedence).

## Clarifications

### Session 2026-12-01

- Q: When the flake builds with a package set the repository's own overlay defines (a name nixpkgs does not have), how is it handled without `--nix-closure`? → A: no compiler is established; boot libraries stay versionless, and the document gives the reason `non-stock-package-set`. `--nix-eval`'s never-runs-repository-code contract is kept, and the release is not inferred from the set's name (FR-006).

## Context

GHC ships a set of libraries with the compiler: `base`, `process`, `bytestring`, `text`, and about 40 others. Their version is fixed by the compiler release, so neither nixpkgs nor a freeze file pins them. Milestone 966 committed a table of every release's boot-library versions. It is consulted only when the project compiler is known, and today only the Nix derivation closure (`--nix-closure`) establishes it (`opts.compilers`, `scan_fs/package_db/nix/haskell_packages/mod.rs:1117`).

Without the closure there are three defects, all reproduced on main at `d1c1380e` on 2026-12-01:

- **#1789, boot libraries are versionless.**
  - A Nix-built Haskell project's boot libraries are emitted versionless with C170 `compiler-supplied`, even under `--nix-eval`. That tier already evaluates the pinned nixpkgs' `haskellPackages` (`eval/invoke.rs:344`), whose `ghc.version` names the compiler.
  - The `haskell-security-advisories` golden has 27 such components. 24 are in the table for the compiler its pinned nixpkgs evaluates to (9.10.3).
- **#1789, the union boot set strips versions from non-boot packages.**
  - With no compiler known, the boot set is the union over every candidate series. It is read textually from `flake.nix`, or is all eight series when none is named (`candidate_series`, `mod.rs:2183`).
  - A package that is a boot library only of a release the project does not use therefore loses the version nixpkgs gives it. On that golden, 3 such packages lose their version: `haddock-library` 1.11.0, `file-io` 0.1.6, `directory-ospath-streaming` 0.2.2.
- **#1790, a Stack project's snapshot names the compiler, unused.**
  - A Stack project whose `stack.yaml.lock` pins `lts-24.35` (`compiler: ghc-9.10.3` in the snapshot) emits the snapshot as a component (spec 1663).
  - Its `base` and `process` are nevertheless versionless, with the reason "declared in stack.yaml / .cabal; no stack.yaml.lock fallback". That is false, because the lock is present.

Why it matters:
- A consumer cannot match a versionless component.
- osv-scanner 2.7.1 (offline database), run on the `haskell-security-advisories` golden, reports 8 Hackage findings as emitted. It reports 9 with the 24 boot libraries versioned from 9.10.3's table; the extra one is HSEC-2023-0007 on `base` (`readFloat`, every version affected).
- A consumer that treats a missing version as possibly affected cannot rule out HSEC-2024-0006, which affects only `base` 4.15.0.0 up to (not including) 4.15.1.0.

The compiler can be had cheaply:
- `nix eval` of `legacyPackages.<system>.haskellPackages.ghc.version` at that golden's pinned nixpkgs revision returned `9.10.3` in 0.49 to 0.73 s (3 runs, warm store; cold not measured).
- A Stack snapshot file is immutable, addressed by the sha256 the lock records, and names its compiler in `resolver.compiler`.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - The gap is measured before it is closed (Priority: P1)

Before any code changes, a maintainer gets a committed record of:
- every place the project compiler is consumed, and what each needs (a release, a series, or a store path);
- per public corpus Haskell golden:
  - the versionless `compiler-supplied` components;
  - how many are in the table for the compiler the project actually uses;
  - how many are classified `compiler-supplied` only because another series' boot set was unioned in;
  - the compiler each available source names (Nix evaluation, the flake text, the Stack snapshot);
- the evaluation cost, N ≥ 3 runs, warm and cold store;
- Stack's rules: the snapshot's compiler, a `compiler:` override, a compiler-only resolver, and which `stack*.yaml` governs by default.

**Why this priority**: every changed golden must be explained in advance, and how often the sources disagree decides how much FR-007 matters.

**Independent Test**: re-running the committed probe on the recorded inputs reproduces the recorded counts.

**Acceptance Scenarios**:

1. **Given** main, **When** the code is surveyed, **Then** the record names, with file and line, every consumer of the project compiler and every place the boot set is decided.
2. **Given** every public corpus Haskell golden, **When** the probe runs, **Then** it reports the counts above per golden, with the date and the sha256 of every input.

### User Story 2 - A Nix-built project's boot libraries carry versions without the closure (Priority: P1)

An operator scans a Haskell project built from a pinned nixpkgs with `--nix-eval` and no `--nix-closure`.
- `base`, `process` and the other boot libraries the project declares carry the version the project's compiler ships.
- Packages that ship only with other releases carry the version nixpkgs gives them.
- The document says the compiler came from evaluation.

**Why this priority**: this is #1789, and the false positives and false negatives above follow from it.

**Independent Test**: a synthetic flake on `pkgs.haskellPackages` declaring `base, process, file-io`, scanned with `--nix-eval`, emits `base` and `process` at the evaluated release's table versions and `file-io` at nixpkgs' version, in all three formats.

**Acceptance Scenarios**:

1. **Given** a flake building with `pkgs.haskellPackages` at a pinned revision whose GHC is in the table, **When** scanned with `--nix-eval`, **Then** every declared boot library of that release is versioned from the table, and carries no C170 or "no version" reason.
2. **Given** the same project, **Then** a declared package that is a boot library only of another release takes the package set's version, exactly as a non-boot dependency does.
3. **Given** a flake naming one stock set, `haskell.packages.ghc<NNN>`, **When** scanned with `--nix-eval`, **Then** the compiler is that set's, not `haskellPackages`'.
4. **Given** `--nix-eval` is not passed, or the scan is offline, or the evaluation fails, **Then** the output is today's: boot libraries versionless with C170 `compiler-supplied`, plus a document-scope reason saying why no compiler was established.
5. **Given** `--nix-closure` produced a closure, **Then** the closure's compiler is used, and the output is byte-identical to today's.

### User Story 3 - A Stack project's boot libraries carry the snapshot compiler's versions (Priority: P2)

An operator scans a Stack project whose `stack.yaml.lock` pins a snapshot. Its boot libraries carry the versions of the compiler the snapshot names, and the document says the compiler came from the snapshot.

**Why this priority**: this is #1790. Stack projects without Nix are common. The corpus has two Stack-locked targets, four goldens with the `-no-generated-cabal` variants (measured, `measurements/probe-before.md`).

**Independent Test**: a synthetic Stack project pinned to `lts-24.35` emits `base` and `process` at 9.10.3's table versions, online. Offline, they stay versionless with an offline reason.

**Acceptance Scenarios**:

1. **Given** `stack.yaml` and a `stack.yaml.lock` pinning a snapshot by URL and sha256, **When** scanned online, **Then** the snapshot file is retrieved, checked against the lock's sha256, and its `resolver.compiler` is the project compiler.
2. **Given** a `compiler:` key in `stack.yaml`, **Then** that compiler is used, not the snapshot's.
3. **Given** a compiler-only resolver (`resolver: ghc-9.10.3`), **Then** that compiler is used, and nothing is retrieved.
4. **Given** the snapshot cannot be retrieved, does not match the lock's sha256, or the scan is offline, **Then** boot libraries stay versionless, with a reason that says which of these happened.
5. **Given** a Stack project with a lock, **Then** no component's reason says "no stack.yaml.lock fallback".

### Edge Cases

- **The release is absent from the table** (a GHC newer than the table): boot libraries stay versionless, and the document says the compiler was identified but has no table data. This is C219's existing `absent-from-table` distinction.
- **Several package sets named** (a flake building for several compilers, as `haskell-language-server`'s does): no single project compiler is established. The boot set narrows to the union of the named releases' sets, and nothing is versioned from the table.
- **A non-stock package set** (a `haskell.packages.<name>` that the pinned nixpkgs does not define, typically an overlay in the repository, perhaps building GHC from patched sources): no compiler is established without the closure, and the document says why (FR-006).
- **Nix and Stack both present and naming different compilers**: see FR-007.
- **`Win32` and other platform-specific rows**: versioned only when the scan's system matches the table row. For evaluation that is the eval tier's system; for Stack it is the scanning host's.
- **Several `stack*.yaml` files**: only `stack.yaml` governs by default, as Stack itself does (`stack-ghc-9.6.yaml` and the like are alternatives the operator selects).
- **A project where only some packages are Stack-governed**: only components the Stack lock governs take the snapshot's compiler.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001 (measure first)**: The survey and probe of User Story 1 are committed beside the spec, before behaviour changes. The probe runs as `python3 -I -B` and records its date and input sha256s.
- **FR-002 (one project compiler, three sources)**: The project compiler is a GHC release (`X.Y.Z`), established from at most one source per component, in this precedence:
  1. the closure, when present (unchanged);
  2. the Stack lock, for packages it governs;
  3. Nix evaluation under `--nix-eval`.

  Nothing else establishes it. In particular, a series read from the flake's text is never promoted to a release.
- **FR-003 (narrow the boot set)**: With a project compiler established, the boot set is that release's set from the table, as under the closure today. Packages that leave the boot set are classified like any other dependency and take the version their source gives.
- **FR-004 (version boot libraries)**: A boot library of the established release is versioned from the table and carries C218 naming the release. It carries no C170, C171 or C151 "no version" reason.
  - Its tier is `source`, the tier of a version taken from the project's pinned package set or lock. It is **not** `build`: spec 1650's lift to `build` rests on a compiler the closure holds, and none is held.
- **FR-005 (Nix evaluation)**: Under `--nix-eval`, the compiler is read from the same evaluation the tier already performs, at the pinned revision and the eval tier's system:
  - `haskellPackages.ghc.version`, when the flake uses `haskellPackages` and names no other set;
  - `haskell.packages.<name>.ghc.version`, when the flake names exactly one stock set.

  `--nix-eval`'s contract, that it evaluates nixpkgs and never runs repository-authored expressions (`scan_cmd.rs:678`), is unchanged.
- **FR-006 (non-stock package sets)**: When the flake builds with a package set the pinned nixpkgs does not define (typically one the repository's own overlay defines), no project compiler is established without the closure.
  - Boot libraries stay versionless with C170 `compiler-supplied`, and the document-scope reason (FR-008) says `non-stock-package-set`, naming the set.
  - The release is not inferred from the set's name: a fork can be built from a release other than the one its name suggests.
  - `--nix-eval` does not evaluate the repository's flake to find out; `--nix-closure`, which does, still establishes it.
- **FR-007 (Stack)**: For packages a `stack.yaml.lock` governs, the compiler comes from, in order:
  1. a `compiler:` key in `stack.yaml`;
  2. a compiler-only resolver;
  3. a local custom snapshot file's own `compiler:` key, when `stack.yaml`'s resolver names such a file (the semantics are confirmed against Stack's documentation in User Story 1; if Stack's documentation says otherwise, this step is dropped);
  4. the locked snapshot's `resolver.compiler`, retrieved from the URL the lock records and accepted only if its sha256 matches the lock.

  Retrieved snapshots are cached by that sha256. Offline with no cached copy, the compiler is not established and the reason says the scan was offline.

  When Nix evaluation names a different release for the same project, the Stack compiler applies to the packages the lock governs, as the lock's versions already take precedence (spec 1666), and the document records the disagreement: both compilers count as established, and the document lists each with its source.
- **FR-008 (provenance)**: The document says, document-scope, which compiler was established and from which source: `nix-eval`, `stack-snapshot`, `stack-compiler-key` or `stack-compiler-resolver`. It also says that the table gives that release's stock boot versions.
  - This extends C219 rather than adding a row (Principle V; C219's existing native-field audit covers it). C219 on a closure document is unchanged and carries no source: an absent source means the closure, as in every C219 written before this spec (FR-010).
  - A document whose project compiler was not established says why, as a closed-enum reason: not requested, offline, evaluation failed, the package set not named, not literal, several sets named, a non-stock set, an unparseable release, a snapshot unreachable, a snapshot sha256 mismatch, a snapshot naming no compiler.
  - A release that was established but is absent from the table is **not** a reason: the document names the release and marks it `absent-from-table`, the meaning C219 already has for the closure.
- **FR-009 (Stack reason text)**: A component in a Stack project with a lock never carries a reason saying there is no `stack.yaml.lock`. Unresolved boot libraries carry C170 `compiler-supplied`, or the reason FR-007 or FR-008 names.
- **FR-010 (no change under the closure)**: Every `--nix-closure` golden is byte-identical.
- **FR-011 (parity)**: Every new or changed value is carried in all three formats and passes `waybill sbom parity-check`.
- **FR-012**: Zero new Cargo dependencies.

### Key Entities

- **Project compiler**: a GHC release plus the source that established it (closure, Stack snapshot, Nix evaluation), or a reason none was established.
- **Boot set**: the libraries a release ships, from the milestone 966 table. Without a project compiler, it is the union over candidate series, as today.
- **Stack snapshot**: an immutable file at the URL `stack.yaml.lock` records, addressed by the sha256 it records, naming its compiler.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In a recorded local scan of the `haskell-security-advisories` corpus checkout with `--nix-eval`, kept in `measurements/after.md` (corpus goldens are generated `--offline`, which refuses evaluation, so no golden can show this), the 24 boot libraries in 9.10.3's table are versioned, and `haddock-library`, `file-io` and `directory-ospath-streaming` carry nixpkgs' versions. Today that is 0 of 27.
- **SC-002**: osv-scanner 2.7.1, offline, reports HSEC-2023-0007 on that scan's `base`, and the same run on main's output of the same scan does not. No HSEC advisory whose range excludes the emitted version is reported for any boot library.
- **SC-003**: The synthetic Stack fixture pinned to `lts-24.35` emits `base@4.20.2.0` and `process@1.6.26.1` online. Offline, it emits both versionless with an offline reason, and no component's reason mentions a missing lock.
- **SC-004**: Every `--nix-closure` golden is byte-identical. Every other changed golden component is predicted by User Story 1's record before regeneration, with 0 mismatches.
- **SC-005**: Removing any one compiler source (evaluation, snapshot, `compiler:` override, compiler-only resolver) fails at least one test.
- **SC-006**: Every new or changed value passes `waybill sbom parity-check` and CycloneDX schema validation.

## Assumptions

- The table's versions are the stock release's. A compiler built from patched sources can ship different versions; the provenance (FR-008) says so rather than claiming more.
- `flake.nix` is still only read as text, never evaluated. The text read is extended from `candidate_series`' series names to the package-set reference: one literal `haskell.packages.<name>`, several, a non-literal `${…}` name, or `haskellPackages` (research R3). FR-005 adds one more evaluated attribute, against nixpkgs only.
- Stack snapshots are fetched from the URL the lock records, like the nixpkgs files milestone 926 fetches today. No new network service is introduced, and `--offline` is respected.
- Stack-snapshot package versions for **non-boot** dependencies (a Stack project's dependencies that the lock does not list) are out of scope. The snapshot file would answer them too, but that changes every Stack project's components, and is filed separately if (1) shows it is worth it.

## Out of scope

- Any change under `--nix-closure`.
- GHC compiler advisories in OSV's `GHC` ecosystem (#1707).
- cabal-only projects (`with-compiler:` in `cabal.project`). No corpus target uses it; measure in (1), and file if found.
