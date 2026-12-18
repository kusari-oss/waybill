# Feature Specification: A scan does not write into the tree it scans (#2035)

**Feature Branch**: `1975-read-only-scan`
**Created**: 2026-12-17
**Status**: Draft
**Input**: #2035. A default directory scan of a Go workspace writes `go.work.sum` into the scanned tree. #1303 (closed, not planned) reported the same class of defect for `go.mod`, `go.sum` and `Cargo.lock`. A scanner that changes its input can dirty a checkout or a CI workspace, and can change what a second scan of the same tree reports.

## Clarifications

### Session 2026-12-17 (specify)

- Q: Which subprocesses does the rule cover? → A: Every subprocess a default scan runs must not write into the scanned tree. The opt-in subprocesses (`--gradle-resolve`, `--helm-render`, `--nix-eval`/`--nix-closure`, `--warm-go-cache`, `--plugin`) are measured. Any that writes into the tree by its nature (a Gradle build) is documented, and the files it changed are recorded in the document; it is not prevented.
- Q: How is a write kept out of the tree? → A: Prevent it: each subprocess is run so that it cannot write into the tree, with its output unchanged. In addition, the test suite checks that scanned fixture trees are unchanged after each scan, so a future writer is caught.
- Q: What happens when a subprocess can only do its job by writing? → A: It is skipped. The scan takes that subprocess's existing no-evidence path and records why, as the `go mod why` classifier's skip classes do.

## Context

**Measured** on 2026-12-17 at main `2b5f7874e`, Go 1.27.3, cargo 1.98.1. The probe is `measurements/writers_probe.sh`.

**The reproduction (#2035).**
- **Setup:** kubernetes `hack/tools/golangci-lint/` at `0a80eebe`: its go.mod, go.sum and go.work, matching the tree's blob hashes. `go.work` ends `use .`. Default scan, with Go on `PATH`.
- **Result:** the existing 12 files stay byte-identical, and `go.work.sum` appears with one line, `github.com/pelletier/go-toml v1.9.5 h1:…`. `go.sum` holds only `go-toml/v2`.
- **The writer:** `go list all`, run by hand on a fresh copy, writes an identical `go.work.sum`. `go mod graph` and `go mod why -m -vendor …` write nothing on that tree.
  - The scan's `go list all` is the build-inclusion classifier's preflight: `run_preflight` runs `run_bounded(&["list","all"])` (`golang/mod_why.rs:1009`), and the log shows `preflight_invocations=1`.
  - `--no-go-mod-why` leaves the tree unchanged. `--offline` does not prevent the write.

**Prevention, probed.**
- **Go:** with `GOWORK` pointing at a scratch copy of `go.work`, whose `use` paths are made absolute, the tree stays byte-identical. `go.work.sum` is written beside the scratch copy, and `go list all`'s output is byte-identical to the in-tree run.
- **Cargo:**
  - **Stale lock:** `cargo metadata --format-version 1 --offline` rewrites a stale `Cargo.lock` (the package's version bumped after locking). With `--locked` it refuses (exit 101, "cannot update the lock file … because --locked was passed"), and the tree is unchanged.
  - **Up-to-date lock:** `--locked` succeeds and writes nothing.
  - **No lock:** without a `Cargo.lock`, `cargo metadata --offline` creates one. The scan runs it only where a `Cargo.lock` exists (once per lockfile, online scans only; `cargo.rs` milestone 205), so for the scan the case that matters is the stale lock.

**Subprocesses a scan starts** (from `Command::new` in `waybill-cli/src`; the "writes" column updated at plan with research R0–R4):

| Subprocess | When | Writes into the tree? |
|---|---|---|
| `go list all` (classifier preflight) | default, `go` on `PATH` | yes: `go.work.sum` in a workspace; `go.sum` in a single module under `--offline` when a needed line is missing (both measured end to end, research R0) |
| `go mod why -m -vendor` | default, `go` on `PATH` | not measured to write (research R1) |
| `go mod graph` (`golang/go_mod_graph.rs:122`) | default, `go` on `PATH` | not measured to write (research R1) |
| `cargo metadata --offline` (`cargo.rs:300`) | default online, a `Cargo.lock` present | yes, when the lock is stale (measured end to end) |
| `git` (identifier auto-detection, `git describe` version ladder) | default | no: no `.git` file changed in any measured scan (research R3) |
| `go mod download` (`--warm-go-cache`) | opt-in | yes: `go.work.sum` in a workspace (research R4) |
| `./gradlew dependencies` (`--gradle-resolve`) | opt-in | expected: Gradle's `.gradle/` and `build/` (inference; measured at implement in a container) |
| `helm template` (`--helm-render`) | opt-in | no, on a minimal chart (research R4) |
| `nix` (`--nix-eval`, `--nix-closure`) | opt-in | no, on a flake with no inputs; a flake with an input is measured at implement |
| a plugin (`--plugin`) | opt-in | the plugin's own behaviour |

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A Go workspace scan leaves the tree unchanged (Priority: P1)

A team scans a Go workspace checkout, in CI or locally. Afterwards the checkout has no new or changed file: `git status` is clean, and a second scan reads the same tree the first one did.

**Why this priority**: a scanner that writes into its input violates the most basic expectation of a read-only tool. #2035 reproduces it on a pinned kubernetes directory with a default scan.

**Independent Test**: scan the kubernetes `hack/tools/golangci-lint/` files with Go on `PATH`; list and hash every file before and after.

**Acceptance Scenarios**:

1. **Given** a Go workspace whose `go.work` needs a checksum no `go.sum` holds, **When** it is scanned with defaults and Go on `PATH`, **Then** no file under the scan root is created or changed.
2. **Given** the same tree, **When** it is scanned, **Then** the build-inclusion classifier's verdicts and every document are what they are on main for the same tree: only where the extra file landed differs.
3. **Given** a single Go module (no `go.work`) with or without `go.sum` lines missing, **When** it is scanned, **Then** no file under the scan root is created or changed.

---

### User Story 2 - A stale Cargo.lock is not rewritten (Priority: P1)

A team scans a Rust workspace whose `Cargo.lock` is out of date with its manifests. The scan does not update the lock; the document says that feature activation could not be resolved, and why.

**Why this priority**: `Cargo.lock` is a committed file; rewriting it changes the project under the team's feet, and #1303 reported it.

**Independent Test**: a crate whose package version was bumped after locking; scan online; compare `Cargo.lock` before and after and read the document's record.

**Acceptance Scenarios**:

1. **Given** a stale `Cargo.lock`, **When** the tree is scanned online, **Then** `Cargo.lock` is byte-identical afterwards, the declared-optional dependencies take the existing no-evidence classification, and the document records why `cargo metadata` gave no evidence.
2. **Given** an up-to-date `Cargo.lock`, **When** the tree is scanned online, **Then** the feature activation is what it is on main, and the tree is unchanged.

---

### User Story 3 - The test suite catches a scan that writes (Priority: P2)

A developer adds a reader that runs a new subprocess, and it writes into the tree. A test fails and names the file, before the change merges.

**Why this priority**: #1303 was closed without a guard, and the same defect came back as #2035. The prevention in US1 and US2 only covers the writers known today.

**Independent Test**: make one scan write a file into its fixture tree deliberately (a control) and confirm the suite fails, naming the file.

**Acceptance Scenarios**:

1. **Given** the integration tests that scan a fixture tree, **When** they run, **Then** each fixture tree is checked to be unchanged after the scan.
2. **Given** a scan that writes a file into its tree, **When** the suite runs, **Then** the check fails and names the file and the test.

---

### User Story 4 - An opt-in subprocess's writes are known (Priority: P3)

An operator turns on `--gradle-resolve` (or another opt-in that runs a tool in the tree). The documentation says which files that tool may write, and the document records which files under the scan root it created or changed.

**Why this priority**: the opt-ins are chosen by the operator and some must write to work (a Gradle build), so they are documented and recorded, not prevented (clarification 1).

**Independent Test**: for each opt-in subprocess, scan a fixture with it on and compare the tree before and after; check the documentation and the document's record.

**Acceptance Scenarios**:

1. **Given** an opt-in subprocess that writes into the tree, **When** a scan runs it, **Then** the document lists the files under the scan root it created or changed.
2. **Given** an opt-in subprocess that measures as not writing, **When** a scan runs it, **Then** the tree is unchanged and the documentation says so.

### Edge Cases

- **A `go.work` above the scan root:** the Go tool finds `go.work` by searching upward. A scan must not write beside a `go.work` above the root either; the scratch copy covers the workspace the subprocess would use, wherever it was found.
- **The operator set `GOWORK`:** `GOWORK=off` keeps workspace mode off, as milestone 161 respects today. An explicit `GOWORK=<path>` names the operator's own file, and the write must not land beside it either.
- **A read-only tree:** a subprocess that cannot write must give the same verdicts as on a writable tree.
- **A subprocess killed by its timeout:** any scratch copy the scan made is removed; nothing is left in the tree.
- **An image scan:** the rootfs is an extracted scratch copy already. The rule still holds there; nothing in the image's own files may change between two reads in one scan.
- **Symlinks:** a symlinked manifest or `go.work` is read through the link; a write must not land at the link's target either.
- **Concurrent scans of one tree:** two scans of the same tree at once must not race on a scratch file inside it, since none is created there.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: A default scan MUST NOT create, change or remove any file under the scan root, nor beside a manifest or workspace file it reads from above the root.
- **FR-002**: The Go subprocesses a default scan runs (`go list all`, `go mod why`, `go mod graph`) MUST NOT write into the tree. Their output MUST be what the same command gives in the tree, so the classifier's verdicts and the module graph are unchanged.
- **FR-003**: `cargo metadata` MUST NOT create or rewrite a `Cargo.lock`. When it cannot give metadata without writing (a stale lock), the scan MUST skip it, take the existing no-evidence feature-activation path, and record the reason in the document.
- **FR-004**: Each subprocess skipped under FR-003 or FR-002 MUST be recorded with a reason that says the subprocess would have written into the tree, through that subprocess's existing skip or no-evidence record where one exists.
- **FR-005**: The `git` commands a scan runs MUST be shown, by measurement, not to write into the tree. If one does, it falls under FR-002's rule.
- **FR-006**: Each opt-in subprocess MUST be measured for what it writes into the tree. One that writes MUST be prevented from doing so where its tool allows it without changing what the subprocess reports, as for the default subprocesses. One that cannot be prevented (it writes by its nature, as a plugin may) MUST be documented (its flag's help text and the user guide), and a scan that runs it MUST record in the document the files under the scan root it created, changed or removed. One that does not write MUST be documented as not writing.
- **FR-007**: The integration tests that scan a fixture tree MUST check that the tree is unchanged after the scan, and fail naming the test and the file when it is not. A control MUST show the check fails on a deliberate write.
- **FR-008**: Any scratch copy a scan makes for a subprocess MUST live outside the scanned tree and be removed when the scan ends, including when a subprocess times out or fails.
- **FR-009**: Documents MUST be unchanged by this feature except for the records FR-003, FR-004 and FR-006 add, as predicted before regeneration.

### Key Entities

- **Subprocess run:** one external command a scan starts, with its working directory, the files it reads, and the files it may write.
- **Scratch workspace:** a copy, outside the tree, of the workspace file a subprocess would write beside (for Go, `go.work` with its `use` paths made absolute), removed at the end of the scan.
- **Skip record:** a subprocess not run, or run without evidence, with the reason (it would have written into the tree).
- **Tree fingerprint:** the list of files under a scanned fixture root with their hashes, taken before and after a scan in the test suite.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the #2035 reproduction, scanned with defaults and Go on `PATH`, 0 files under the scan root are created or changed (today: 1 created).
- **SC-002**: On that tree, the classifier's verdicts and the three documents are identical to main's, apart from records this feature adds.
- **SC-003**: On a stale `Cargo.lock`, 0 files change, and the document records why feature activation has no evidence. On an up-to-date lock, the feature activation is identical to main's.
- **SC-004**: Every committed document and corpus golden is unchanged except as predicted, verified by a masked diff with controls.
- **SC-005**: The test-suite check covers every integration test that scans a fixture tree, including those that clear their child's environment, which set the check's switch themselves. Its cost is measured at implement as the ratio of suite time with and without the check (median of 3 runs each), and a deliberate write in one scan makes exactly that test fail.
- **SC-006**: Each opt-in subprocess has a measured answer (writes, or does not), recorded beside the spec and in the user documentation.

## Assumptions

- **Where Go writes:** `go.work.sum` is written beside the `go.work` the Go command uses. Measured for `go list all` with `GOWORK` pointing at a scratch copy. Whether `go mod why`, `go mod graph` and a single module's `go.sum` behave the same way is measured at plan.
- **What the scratch copy holds:** a scratch `go.work` with absolute `use` paths describes the same workspace as the original, so commands give the same output. Measured for `go list all` on one tree; checked against the classifier's verdicts at plan.
- **Cargo:** `--locked` refuses exactly when cargo would write the lock (measured for a stale lock and an up-to-date one). A lock that is stale only in ways cargo ignores is not expected to differ.
- **Caches outside the tree** (`$GOMODCACHE`, `~/.cargo`, `~/.gradle`, the Nix store) are out of scope; they belong to the tools.
- **What the subprocesses report** (verdicts, graphs, feature sets) is out of scope, apart from staying unchanged.
- **Constraints:** zero new Cargo dependencies; synthetic `waybill-fixture-*` / `example.com/waybill-fixture-*` names in new fixtures; documents change only as predicted, verified by a masked diff with controls; corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR.
- **Iteration:** a build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2035"), and mutations on the decision points only after the PR opens (each subprocess's prevention, the skip-and-record path, the test-suite check).
