# Feature Specification: Run a cataloger plugin (#453)

**Feature Branch**: `1959-run-cataloger-plugin`
**Created**: 2026-12-14
**Status**: Draft
**Input**: #453: waybill starts a program the operator names, and imports the cataloger document the program writes. Builds on:
- spec 1958 (#1836): importing a cataloger document from a file (`--import-catalogers`), its checks and its provenance;
- spec 1957 (#1485): the document format.

#1990, imports supplying relationships, path claims and facts, comes later.

## Context

**Spec 1958 lets any program contribute to a scan, but only in two steps.** The operator runs the program, then names the file it wrote. A plugin that waybill runs itself makes that one step. It also lets waybill run the program on the scan's own root, which for an image scan exists only inside waybill, after the image is extracted.

**The document and everything after it are spec 1958's.** A plugin writes the same document an imported file holds. waybill checks it the same way, it joins the scan the same way, and it carries the same provenance. What this spec adds is running the program: naming it, pinning it, giving it what it needs, bounding it, and stopping the scan when it fails.

**Measured at `ffe5d797`** (re-derived at plan time):
1. **Spec 1958 reads imported documents early in the scan command** (`scan_cmd.rs:3457`), before the dump directory is created and before an image is extracted (about `scan_cmd.rs:4041`). A plugin needs the scan root, which for `--image` exists only after extraction.
2. **waybill already runs external programs under a time budget** (`run_bounded_program`, `scan_fs/package_db/nix/eval/invoke.rs:66`, used by the Nix evaluation tier and the git submodule reader). The process:
   - inherits the environment, plus variables the caller adds;
   - is killed when its wall-clock budget runs out;
   - has its stdout and stderr drained on threads and returned as bytes;
   - gets a null stdin.
3. **The example plugin** (`examples/plugins/waybill-fixture-deps/`) takes the project directory as its one argument and writes the document to stdout. It is not executable, and starts with `#!/usr/bin/env python3`. On Windows a script cannot be started by its `#!` line.
4. **Spec 1958's size limit for a document is 64 MiB.** The largest document measured on 18 corpus trees was 243,134 bytes.

## Decisions already made (2026-12-14)

- **A plugin is a separate executable that waybill runs** (#453's proposal). It is not a loaded library: Rust has no stable ABI, and a crash would take waybill down. WASM is not part of this spec.
- **Its output is one cataloger document** (`waybill-cataloger-document/v1`) on stdout, treated exactly as an imported file: the same checks, the same joining, the same provenance (C325, C326, C256 `added`).
- **No discovery.** A plugin runs only when the operator names it on the command line. There is no `PATH` lookup and no plugin directory, and nothing in the scanned tree can name or supply a plugin.
- **Pinning is optional.** waybill always records the plugin file's SHA-256, in the SBOM and on stderr. `<path>@sha256:<hex>` also refuses a mismatch. No second flag is needed to run an unpinned plugin.
- **The plugin inherits waybill's whole environment,** as any program the operator runs would. It runs with the operator's permissions, so stripping variables would protect little.
- **A failing plugin ends the scan.** A non-zero exit, a timeout, or a document that fails the checks gives exit 1, naming the plugin and the reason, and nothing is written. The operator named the plugin, and a scan silently missing its output would mislead.
- **Plugins are trusted.** The checks catch mistakes. Every doc that mentions running a plugin states plainly, or links to the trust section, that:
  - the plugin system is not stabilized;
  - a plugin is arbitrary code that runs with the permissions of whoever runs waybill, and can do anything they can;
  - waybill accepts its output as written;
  - you should run only plugins you trust completely and have verified yourself.
- **`--offline` cannot be enforced on a plugin.** waybill passes it on as a request, and the docs say waybill cannot enforce it.
- **Out:** sandboxing, and moving any built-in cataloger to a plugin.
- **The example** from spec 1958 runs as a plugin, and a test runs it through waybill.

## Clarifications

### Session 2026-12-14

- Q: What does a plugin receive, and how is it named? → A: The plugin file is the program, the file named and pinned. waybill runs it with the scan root as its one argument, and writes a small versioned context document to its stdin: the root, the scan mode, and whether the scan is offline. A plugin may ignore stdin. A script runs by its `#!` line; on Windows it needs an executable wrapper, which is then the file pinned.
- Q: Where does the plugin's own digest go? → A: In C326. The item for a document that came from a plugin run gains `"plugin": {"sha256": <the plugin file's digest>}`; its `sha256` is the digest of what the plugin wrote to stdout. File imports' items and C325 are unchanged.
- Q: Should there be a kill switch, a setting that refuses every plugin? → A: Not in this spec. A plugin runs if and only if the command line names it; with no discovery, a switch would close no other path. It can be added later as a refusal without breaking anyone.
- Q: How is a plugin's time budget set? → A: One default for every plugin, measured at plan, and an option (`--plugin-timeout-secs <N>` or the plan's name for it) that changes it for every plugin in the scan, as the Gradle and Nix closure tiers' timeouts do.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Run a plugin as part of a scan (Priority: P1)

An operator has a program that reads something waybill cannot, and writes a cataloger document. They name it on the scan's command line. waybill runs it on the scan's root, and the SBOM holds both waybill's findings and the plugin's, with the plugin's contribution attributed to it.

**Why this priority:** it is the feature.

**Independent test:** scan a tree with a small plugin named, and find the plugin's components in all three formats, attributed to it.

**Acceptance scenarios:**
1. **Given** a tree and a plugin that writes a valid document for it, **when** the tree is scanned with the plugin named, **then** the SBOM holds the plugin's components in all three formats, each with C325. C326 lists the plugin's document, with the plugin file's digest under `plugin`.
2. **Given** an image scan with a plugin named, **when** it runs, **then** the plugin is run on the image's extracted root, and its paths resolve there.
3. **Given** any scan with a plugin, **when** it runs, **then** stderr carries one line for the plugin naming it, giving its digest, and saying it runs with the operator's permissions, unsandboxed.
4. **Given** a scan with `--offline` and a plugin, **when** it runs, **then** the context document on its stdin says the scan is offline.
5. **Given** a tree with an archive waybill opens, **when** it is scanned with a plugin, **then** the plugin runs once, for the scan's own root, and not for the archive's members.

---

### User Story 2 - A failing plugin ends the scan (Priority: P1)

A plugin cannot be run, fails, hangs, or writes a document with a mistake. The scan stops, says which plugin and why, and writes nothing.

**Why this priority:** the operator named the plugin. An SBOM silently missing its output would mislead.

**Independent test:** scan with a plugin built to fail in each way, and check the exit status, the message and that no output exists.

**Acceptance scenarios:**
1. **Given** a plugin path that does not exist, or is not executable, **when** a scan names it, **then** the scan exits 1, naming it.
2. **Given** a pin that does not match the file, **when** a scan names it, **then** the scan exits 1 before running the plugin, naming both digests.
3. **Given** a plugin that exits non-zero, **when** a scan runs it, **then** the scan exits 1, naming the plugin and its exit status.
4. **Given** a plugin that runs past its time budget, **when** a scan runs it, **then** the plugin is stopped and the scan exits 1, naming it and the budget.
5. **Given** a plugin whose output is over the size limit, or fails spec 1958's checks, **when** a scan runs it, **then** the scan exits 1, naming the plugin and what was wrong, as spec 1958 names it for a file.
6. **Given** any of these, **when** the scan ends, **then** no SBOM and no dump directory exist.

---

### User Story 3 - Pin a plugin to the file that was reviewed (Priority: P2)

An operator who reviewed a plugin wants waybill to run that exact file and refuse any other.

**Why this priority:** it ties a run to a review, at no cost to operators who do not pin.

**Independent test:** run a plugin pinned to its digest, then change one byte of it and run again.

**Acceptance scenarios:**
1. **Given** a plugin named with `@sha256:<its digest>`, **when** a scan runs, **then** it runs as an unpinned plugin would.
2. **Given** the same pin after the file changed, **when** a scan runs, **then** it is refused before the plugin runs.
3. **Given** an unpinned plugin, **when** a scan runs, **then** its digest is still recorded on stderr and in the SBOM.

---

### User Story 4 - The example runs as a plugin, and the docs say what that means (Priority: P2)

Someone writing a plugin starts from the example and the docs, and learns how to run a plugin and what the risk is.

**Why this priority:** the example is how people will start; the warning is what stops someone running a plugin they have not checked.

**Independent test:** run the example as a plugin through waybill and check the SBOM; check every doc that mentions the option for the warning.

**Acceptance scenarios:**
1. **Given** the example plugin and its project, **when** waybill runs it as a plugin, **then** the SBOM equals the one spec 1958's test gets from importing the example's committed output, apart from what the provenance says about how the document arrived.
2. **Given** any doc that mentions the option, **when** it is read, **then** it states the warning or links to it; the option's help points at it.
3. **Given** a doc that mentions the option without the warning, **when** the tests run, **then** a test fails.

---

### Edge Cases

- **The same plugin named twice, or a plugin and an imported file naming the same cataloger id:** refused by spec 1958's repeated-id rule.
- **A plugin that writes nothing:** its output is not a document; refused, naming the plugin.
- **A relative plugin path** is resolved against the working directory, never against the scan root.
- **A plugin that is a symbolic link:** the digest is of the file it points to, the file that runs.
- **A path that is a directory:** refused as not executable.
- **`--no-package-db` with a plugin:** refused before anything runs, as an import is (spec 1958).
- **`--split` and `--dump-catalogers`:** the plugin's document behaves as an imported one: projected into split documents, and dumped with its status.
- **What the plugin writes to stderr:** passed through to waybill's stderr as the plugin writes it (research R2); never mixed into the document.
- **A plugin that writes into the scanned tree before exiting:** it is trusted. Whatever it wrote is there when the scan reads the tree.
- **A plugin that exits but leaves a process holding its output:** if the output is still open when the budget runs out, the run is past its budget and the scan ends (FR-006). The scan never waits past the budget.

## Requirements *(mandatory)*

### Functional Requirements

**Naming and pinning**
- **FR-001**: `sbom scan` MUST accept one or more plugins through one option (its name decided at plan), repeatable and marked unstable in its help, for `--path` and `--image` scans.
- **FR-002**: A plugin MUST run only when the operator names it in that option. waybill MUST NOT look plugins up on `PATH`, in a plugin directory, or anywhere in the scanned tree. A relative path is resolved against the working directory.
- **FR-003**: waybill MUST compute the SHA-256 of the plugin file (the target of a link) on every run. With `@sha256:<hex>`, a mismatch MUST be refused before the plugin runs, naming both digests.

**Running**
- **FR-004**: Each plugin MUST run once per scan, on the scan's own root (for `--image`, the extracted root), after that root exists and before the scan's catalogers are finalized. Archive members' scans MUST run no plugins.
- **FR-005**: A plugin MUST inherit waybill's whole environment. waybill MUST run the plugin file itself as the program, with the scan root as its one argument, and MUST write a versioned context document to its stdin, then close it. The document holds the root, the scan mode and whether the scan is offline. A plugin that does not read stdin MUST still run (clarification 1).
- **FR-006**: A plugin MUST run under a time budget and be stopped when it runs past it. The budget has one default for every plugin, set at plan from measurement, and an option changes it for every plugin in the scan (clarification 4). A budget of zero or one that cannot be read MUST be refused before anything runs.
- **FR-007**: A plugin's stdout MUST be read as one cataloger document, under spec 1958's size limit, and checked, joined and attributed exactly as an imported file is (spec 1958 FR-003 to FR-017).
- **FR-008**: For a document that came from a plugin run, C326's item MUST carry `"plugin": {"sha256": <the plugin file's digest>}`, and its `sha256` MUST be the digest of the plugin's stdout (clarification 2). C326 items for imported files, and C325, MUST be unchanged, in all three formats.
- **FR-009**: Every scan with a plugin MUST write one line to stderr per plugin, naming it, giving its digest, and saying it runs with the operator's permissions, unsandboxed.

**Failure**
- **FR-010**: Each of the following MUST end the scan with exit 1, a message naming the plugin and the reason, and no SBOM or dump written:
  - the plugin is missing or not executable;
  - a pin mismatch;
  - a non-zero exit;
  - a timeout;
  - output over the limit;
  - a document that fails spec 1958's checks.
- **FR-011**: A plugin with `--no-package-db` MUST be refused before anything runs.

**Trust and docs**
- **FR-012**: Every doc that mentions the option MUST state the trust warning or link to it, and spec 1958's docs test MUST cover the option. The option's help MUST point at the warning. The docs MUST say that `--offline` is passed to a plugin as a request that waybill cannot enforce.

**Example and scope**
- **FR-013**: Spec 1958's example MUST run as a plugin, with a test that runs it through waybill and checks the SBOM. Where Python is absent, the test MUST say so in its output rather than pass silently, and on CI's Linux and macOS runners, which have Python, its absence MUST fail it.
- **FR-014**: No built-in cataloger moves to a plugin. Sandboxing is not provided.
- **FR-015**: Without the option, every SBOM MUST be byte-identical to before.

### Key Entities

- **Plugin**: a program the operator names, identified by its path and the SHA-256 of its file, optionally pinned.
- **Plugin run**: one execution of a plugin for one scan, on the scan's root, with the inherited environment, under a time budget. It yields one cataloger document or a failure.
- **Plugin context**: the small versioned document waybill writes to a plugin's stdin: the scan root, the scan mode, and whether the scan is offline. New fields can be added in later versions without changing how a plugin is run.
- **Plugin document**: the cataloger document a run wrote, handled as spec 1958's imported document, with provenance saying it came from a plugin.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Every component a plugin contributes appears in all three formats with its provenance, and the three formats agree on every new value.
- **SC-002**: Every failure mode in FR-010 exits 1, names the plugin and the reason, and leaves no output file: all of them, none missed.
- **SC-003**: The example, run as a plugin, gives the same components, keys, root and edges as importing its committed output.
- **SC-004**: Every committed SBOM baseline is byte-identical without the option.
- **SC-005**: Every doc mentioning the option carries or links the warning, checked by a test with a deliberately failing control.
- **SC-006**: Every mutation of the new logic is caught by a test.
- **SC-007**: No new Cargo dependency.

## Assumptions

- Plugins are trusted: they can do anything the user running waybill can. waybill validates their output to catch mistakes, not to defend against their authors.
- The operator controls the command line. Nothing waybill reads from the scanned tree can add a plugin.
- The time budget's default is 300 seconds, the Gradle tier's for the same kind of whole-tree program; the example plugin was measured at about 0.05 s (research R5).
- Python is available on CI's Linux and macOS runners, as spec 1958's example test already relies on.

## Out of scope

- Sandboxing waybill or its plugins.
- Plugin discovery, configuration files, or a plugin registry.
- A setting that refuses every plugin (clarification 3).
- Signature verification of a plugin (a digest pin only).
- Imported or plugin-supplied relationships, path claims and facts (#1990).
- Moving any built-in cataloger to a plugin.
