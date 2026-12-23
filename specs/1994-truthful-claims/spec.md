# Feature Specification: A document's claims and a flag's effect say what the scan did (#1339, #1864, #1978, #1982, #1876, #1863)

**Feature Branch**: `1994-truthful-claims`
**Created**: 2026-12-23
**Status**: Draft
**Input**: User description: the document's completeness claims (CycloneDX compositions, C104/C105, C255), the readers that drop part of their input with only a warning (rpm, Homebrew, pacman, helm), the opkg reader's scan ambiguity, and the `--tier`, `--split` and `--include-legacy-rpmdb` flags.

Out of scope:
- reading what is lost today (a Berkeley DB rpm database, a WAL file's tables, a Homebrew Ruby-DSL cask): this spec records the loss, it does not recover it;
- #1850 (`--fail-on-lost-reader`, spec 1698) and #1865 (a whole Helm failure in C255, #1868): closed as fixed, 2026-12-23;
- the other ecosystems' C115 names (#2146).

## Measured starting point (main `ce8275e`, 2026-12-23)

Run on main before this spec was written. The probe is `measurements/probe.sh` over `measurements/trees/`, and its output is in `measurements/specify-time.md`. Each tree is scanned `--offline --no-deep-hash` with a fresh `HOME`, in all three formats. The trees are synthetic (`waybill-fixture-*`), except for two:
- `hpack-defaults` and `hpack-plain`, copies of `waybill-cli/tests/fixtures/haskell_hpack/{defaults,manifest_only}`;
- the rpm trees, built from the bench fixture `rpm/rhel-image` (11 packages).

Re-derive at plan time.

| Tree | What it holds | What the document says |
|---|---|---|
| `hpack-defaults` | a `package.yaml` using `defaults:`, a construct the reader does not model | C200 lists the manifest as partial (`unmodelled-construct: defaults`). **CycloneDX claims the root's dependencies `complete`.** C104 is `partial` only for `transitive-edges-unresolvable: hackage` |
| `hpack-plain` (control) | a fully modelled `package.yaml` | the same claim, rightly |
| `rpm-wal` | the 11-package `rpmdb.sqlite` with an `rpmdb.sqlite-wal` beside it (empty at specify time; non-empty from T002, beside an `rpm-wal-empty` tree that keeps the empty one) | **C104 `complete`**, and the WARN "tables created in the WAL may be invisible", logged 14 times in one scan |
| `rpm-plain` (control) | the same database, no `-wal` | C104 `complete`, 11 rpm components |
| `brew-bad` | two formulae, one `INSTALL_RECEIPT.json` not JSON | **1 brew component, C104 `complete`**. WARN: "failed to parse INSTALL_RECEIPT.json, skipping formula" |
| `alpm-bad` | two pacman packages, one `desc` not UTF-8 | **1 alpm component, C104 `complete`**. WARN: "failed to read desc file, skipping package" |
| `helm-lock-bad` | a chart whose `Chart.lock` is not valid YAML | versions are taken from `Chart.yaml`, and nothing is recorded. WARN: "failed to parse Chart.lock; falling back" |
| `helm-subchart-bad` | a chart whose `charts/waybill-fixture-sub-1.0.0.tgz` is not a tarball | the subchart's components are missing, and nothing is recorded. WARN: "failed to process subchart tarball; parent chart continues". The file is also reported as `pkg:npm/waybill-fixture-sub@1.0.0`, from its file name |
| `opkg-ambiguous` | an SDK environment script, `etc/init.d/`, an opkg status file | the sysroot signal fired (the package is `scope: excluded`), but **`waybill:scan-ambiguity` is in no format** |
| `opkg-rootfs` (control) | the same without the SDK script | the same document, scope apart |
| `tier`, three modes | a `requirements.txt` and a native executable | `--tier=all`: the executable, its 3 linked libraries, the root and 1 pypi. **`--tier=source-and-binary`: the root and 1 pypi, the same as `--tier=source-only`** |
| `split-one` | one project, `--split --output-dir out` | **`waybill.cdx.json` is written to the working directory, and `out/` is empty**; exit 0 |
| `split-two` (control) | two projects | `out/` holds two documents and `split-manifest.json`; nothing in the working directory |
| `rpm-bdb`, with `--include-legacy-rpmdb` | a `var/lib/rpm/Packages` that is no sqlite database | C255 `unsupported-database-format`, C104 `unknown`. The flag adds one WARN, "currently has no effect" |

**Corpus reach:** none. No corpus golden has a partial hpack manifest, scans with these flags, or holds a brew, alpm, opkg, helm or rpm component (`measurements/specify-time.md`). The quality targets and bench fixtures are measured at plan time.

What the measurements and the code say:
- **#1339:** the root's dependency claim is `complete` unless a component is marked as having unread declarations. A partly read hpack manifest is reported in C200 only, and marks nothing. (An unreadable manifest, by contrast, gives C105 `manifest-unread`.)
- **#1864:**
  - Each of the losses above is a warning, and the reader returns what it kept as if it were everything.
  - A reader can record a whole loss (C255, C104 `unknown`) or a known gap that keeps its output (C255, C104 `partial`). The only known gap today is an unsupported lockfile version, and there is no "output present but incomplete".
- **#1978:** the opkg reader records the ambiguity, and the scan keeps it, but no emitter writes it.
- **#1982:** the mode keeps the `source` tier alone. There is no `binary` tier: binaries are `analyzed`.
- **#1876:** when there is nothing to split, the scan falls back to its normal single-document path, which writes the default file name relative to the working directory. The tests that cover the fallback run with the repository as their working directory and leave `waybill.cdx.json` there.
- **#1863:** the flag is read once, to warn.

## Clarifications

### Session 2026-12-23 (goal mode)

Decided by the maintainer:
- Q: Does a partial loss count as a lost reader for `--fail-on-lost-reader` (#1864)? → A: Yes, as a known gap does: with the flag, a scan that records one exits 3 (spec 1698's status). Found at implement time and confirmed in review of PR #2155.
- Q: How does the document record a reader's partial loss (#1864)? → A: A C255 record per loss with a reason per kind, output kept, C104 `partial` with C105 `cataloger-input-partial: <reader>` (A2, FR-001–FR-003).
- Q: What happens to `--include-legacy-rpmdb` and its variable (#1863)? → A: The flag errors, naming the removal; a set `WAYBILL_INCLUDE_LEGACY_RPMDB` warns that it is ignored and the scan proceeds (A6, FR-007).
- Q: Which components does `--tier=source-and-binary` keep (#1982)? → A: `source` and every `analyzed` component (A4, FR-005).
- Q: The subchart reported as `pkg:npm/…` (`helm-subchart-bad`)? → A: Filed as #2154; not fixed here (A8).

Decided by default (agent), for review in the PR:
- A1: a partly read manifest marks its project's dependencies unread (the existing mark the compositions read) and adds C105 `manifest-partial: N haskell` (FR-004).
- A3: the scan ambiguity is emitted as a document fact with a catalog row (FR-008).

- A5: the `--split` fallback writes into `--output-dir` under the default file name, with no `split-manifest.json` (FR-006).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A reader that lost part of its input says so in the document (Priority: P1)

An operator scans an image whose rpm database is in WAL mode, or a host with one corrupt Homebrew receipt or pacman entry, or a chart whose `Chart.lock` or packaged subchart cannot be read. The scan reads what it can and logs a warning, but the document claims the inventory is complete.

**Why this priority**: A document is read without its log. A `complete` claim over a known loss is a false statement that a consumer has no way to detect.

**Independent Test**: the probe's `rpm-wal`, `brew-bad`, `alpm-bad`, `helm-lock-bad`, `helm-subchart-bad`, against `rpm-plain` and a clean chart.

**Acceptance Scenarios**:

1. **Given** a reader that kept part of its input and lost the rest, **When** scanned, **Then** what it read is in the document as today, the loss is recorded in C255 with the reader, the file and a reason naming the kind of loss, and C104 is not `complete` (A2).
2. **Given** an rpm database with a non-empty `-wal` file, **Then** the possible loss is recorded; **given** an empty one, nothing is recorded (A2).
3. **Given** the same inputs with nothing lost (`rpm-plain`, a clean chart), **Then** the document is as today.

---

### User Story 2 - A partly read manifest is not claimed complete (Priority: P1)

An operator scans a Haskell project whose `package.yaml` uses a construct the reader does not model (`defaults:`). The document lists the manifest as partly read, and in the same document claims the project's dependencies are completely known.

**Why this priority**: The two fields contradict each other, and standards-aware tooling reads the native one, which here is wrong.

**Independent Test**: `hpack-defaults` against `hpack-plain`.

**Acceptance Scenarios**:

1. **Given** a partly read manifest, **When** scanned, **Then** no CycloneDX composition claims the project's dependencies `complete`, and C105 names the partly read manifests (A1).
2. **Given** a fully read manifest (`hpack-plain`), **Then** the document is as today.

---

### User Story 3 - A flag does what it says (Priority: P2)

An operator asks for `--tier=source-and-binary` and gets no binaries. An operator gives `--split --output-dir out` on a one-project tree and finds the document in the working directory. An operator passes `--include-legacy-rpmdb`, which does nothing.

**Why this priority**: Each is a promise made by the CLI and broken without an error. They are narrower than US1 and US2, since each needs a specific flag.

**Independent Test**: the `tier`, `split-one` and `rpm-bdb` trees.

**Acceptance Scenarios**:

1. **Given** `--tier=source-and-binary`, **When** scanned, **Then** the binary components (`analyzed`) are kept with the `source` ones (A4).
2. **Given** `--split --output-dir out` with nothing to split, **Then** the one document is written into `out/`, and nothing is written to the working directory (A5).
3. **Given** `--include-legacy-rpmdb`, **Then** the scan stops with an error that says the flag was removed and that a Berkeley DB rpm database is not read; **given** only `WAYBILL_INCLUDE_LEGACY_RPMDB`, the scan warns that the variable is ignored and proceeds (A6).

---

### User Story 4 - A documented annotation is written (Priority: P3)

An operator scans an SDK sysroot that also looks like a root filesystem. The reader detects the ambiguity, and the documentation says the document records it, but no format carries it.

**Why this priority**: It needs an unusual tree, and the document's components are right. What is missing is a note on how they were scoped.

**Independent Test**: `opkg-ambiguous` against `opkg-rootfs`.

**Acceptance Scenarios**:

1. **Given** an ambiguous tree, **When** scanned, **Then** all three formats carry `waybill:scan-ambiguity` with the reason (A3).
2. **Given** an unambiguous tree, **Then** the document is as today.

---

### Edge Cases

- **A reader that lost everything** is a failure as today (C255, C104 `unknown`), not a partial loss.
- **Several partial losses in one reader:** each is recorded (reader, file, reason), sorted.
- **A partial loss inside an opened archive:** recorded with the archive-rebased path (`<archive>!/<file>`), as C255's other records are.
- **A failed `--helm-render` that falls back:** recorded as a partial loss of the rendered images (`render-failed`), whatever the cause: `helm` absent from `PATH`, a non-zero exit or a timeout. The fallback's images are kept.
- **`--tier=source-and-binary` with analyzed components that come from no binary** (crate and gem archives, ipk, Maven JARs): kept too, since all are shipped artifacts (A4).
- **`--split` with nothing to split and `--format` naming several formats:** each document goes into `--output-dir`.
- **`WAYBILL_INCLUDE_LEGACY_RPMDB` left set in a CI environment:** the scan warns that it is ignored and proceeds, so a stale variable breaks nothing (A6).

## Requirements *(mandatory)*

### Functional Requirements

**Partial losses (US1)**
- **FR-001**: A reader that returns part of its input and loses the rest MUST record each loss in C255, naming the reader, the file and the kind of loss. Its output MUST still be in the document.
- **FR-002**: A document that records a partial loss MUST NOT read C104 `complete`, C105 MUST name the readers with a partial loss, and the root's CycloneDX dependency claim MUST NOT be `complete`.
- **FR-003**: The losses recorded are:
  - rpm: the iteration budget, an iteration error, and a non-empty `-wal` file;
  - Homebrew: a skipped formula or cask;
  - pacman: a skipped package;
  - helm: an unreadable `Chart.lock`, an unreadable packaged subchart, and a failed render (A2).

**Partly read manifests (US2)**
- **FR-004**: A project whose manifest was only partly read MUST NOT have its dependencies claimed `complete` in any format, and C105 MUST name the partly read manifests (A1).

**Flags (US3)**
- **FR-005**: `--tier=source-and-binary` MUST keep components of the `source` and `analyzed` tiers (A4). Its help text MUST say so.
- **FR-006**: `--split` with nothing to split MUST write its documents into `--output-dir`, and MUST NOT write into the working directory (A5).
- **FR-007**: `--include-legacy-rpmdb` MUST be rejected with an error naming the removal, with a non-zero exit before any scan. A set `WAYBILL_INCLUDE_LEGACY_RPMDB` MUST give one warning that it is ignored, and the scan MUST proceed (A6). The documentation MUST no longer list either as an option.

**Scan ambiguity (US4)**
- **FR-008**: A scan ambiguity the opkg reader records MUST appear in all three formats as `waybill:scan-ambiguity`, a document-scope row with the reason as written, and the format-mapping catalog MUST have its row (A3). Native-construct audit (Principle V): no CycloneDX 1.6/1.7, SPDX 2.3 or SPDX 3.0.1 field records that a scan could not classify the layout of the tree it read, so the property is KEEP-NO-NATIVE (C347). FR-001–FR-004 add no field: their values extend existing rows (C255, C105), and the lowered claim itself is carried by the native constructs, CycloneDX `compositions` and the SPDX 3 completeness fields.

**Scope and predictions**
- **FR-009**: Every committed document, corpus golden, quality-corpus band and bench number that changes MUST be predicted before the change, from the base binary's output against the head's, and verified by a whole-document comparison in every format.
- **FR-010**: Tests that run the `--split` fallback MUST NOT leave files in the repository.

### Key Entities

- **A partial loss:** what a reader could not read of an input whose remainder it did read. It is recorded with the reader, the file and the kind of loss, and it lowers the completeness claim.
- **A partly read manifest:** a manifest the reader read using a construct it does not model, so its dependency set may be incomplete.
- **A scan ambiguity:** a reader's note that the tree matched two layouts, recorded with its reason.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: `rpm-wal` (with a non-empty `-wal` file), `brew-bad`, `alpm-bad`, `helm-lock-bad` and `helm-subchart-bad` each carry one C255 partial-loss record, and C104 is not `complete`. Each keeps today's components.
- **SC-002**: `hpack-defaults` has no `complete` claim for its root's dependencies, and C105 names the partly read manifest.
- **SC-003**: `--tier=source-and-binary` on the `tier` tree keeps the executable, its 3 libraries and the pypi component. `split-one` writes its document into `--output-dir` and nothing into the working directory. `--include-legacy-rpmdb` exits non-zero, with the removal named; the variable alone warns and the scan succeeds.
- **SC-004**: `opkg-ambiguous` carries `waybill:scan-ambiguity` in CycloneDX, SPDX 2.3 and SPDX 3.
- **SC-005**: The controls are unchanged as whole documents: `hpack-plain`, `rpm-plain`, `opkg-rootfs`, `split-two`, and `tier` with `--tier=all`. A suite run leaves no `waybill.cdx.json` in the repository.
- **SC-006**: Every changed committed document, corpus golden, quality band and bench number was predicted, and a whole-document diff in every format shows nothing else.

## Assumptions

Defaults for the input's questions, each for clarify to confirm or change.

- **A1 (a partly read manifest):** the project's component carries the existing "dependencies unread" mark, which the CycloneDX compositions already read, so its claim is not `complete`. C105 gains a code naming the partly read manifests (`manifest-partial: N haskell`), which also makes C104 `partial`. The alternative of narrowing the claim's documented meaning (the issue's option 3) is rejected: a consumer reads the field, not the catalog.
- **A2 (partial losses):** a cataloger returns its output with a list of partial losses, each recorded in C255 with a new reason per kind (`unreadable-entry`, `iteration-incomplete`, `wal-unread`, `render-failed`), lowering C104 to `partial` with C105 code `cataloger-input-partial: <reader>`. A WAL file is a loss only when it is non-empty, since an empty one holds nothing the reader missed.
- **A3 (scan ambiguity):** emitted as a document fact with a catalog row, rather than the documentation corrected.
- **A4 (`source-and-binary`):** `source` and every `analyzed` component, since all of them are shipped artifacts read from what is on disk.
- **A5 (the `--split` fallback):** the document is written into `--output-dir` under the format's default file name, and no `split-manifest.json` is written, since there is no split.
- **A6 (`--include-legacy-rpmdb`; decided in clarify):** removed. The flag stays in the parser only to give an error naming the removal, rather than a generic "unexpected argument"; the variable, which a CI environment may still set, warns and is ignored.
- **A7 (issues):** closes #1339, #1864, #1978, #1982, #1876 and #1863.
- **A8 (the subchart reported as npm, seen in `helm-subchart-bad`; decided in clarify):** not fixed here; filed as #2154.

## Out of Scope

- Reading a Berkeley DB rpm database, a WAL file's tables, or a Ruby-DSL cask.
- #1850 and #1865 (fixed).
- The C115 names of ecosystems other than npm (#2146).

## Constraints

- **Zero new Cargo dependencies.**
- **Fixtures:** synthetic `waybill-fixture-*` names in new fixtures.
- **What changes:** documents change only as predicted, verified by a whole-document masked diff, with controls, in every format.
- **Corpus goldens** change only through `public-corpus.yml` `regen_goldens` (dispatched with `-f branch`), followed by a final read-only run with the PR.
- **Dispatch `quality-corpus.yml` and `bench.yml`** on the branch before opening the PR, with a bench control run on main (#2152).
- **Iteration:**
  - **per step:** a build-time subset plus clippy;
  - **per user story:** one full test-suite run;
  - **before the PR:** the local corpus diff and every quality-corpus target, base against head;
  - **at the end:** the gate, once.
- **Mutations** after the PR opens, on the decision points only:
  - the partial-manifest mark and its claim;
  - each partial-loss record and its effect on C104;
  - the scan-ambiguity fact;
  - the tier predicate;
  - the fallback's output path;
  - the removed flag's error.
