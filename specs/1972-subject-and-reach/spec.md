# Feature Specification: The subject of a document and what it reaches (#2022, #1980, #2014)

**Feature Branch**: `1972-subject-and-reach`
**Created**: 2026-12-17
**Status**: Draft
**Input**: #2022, #1980, #2014. Three defects in how a scan picks its subject and how far the subject reaches:
- a directory of many projects can take one project's JAR as its subject (#2022);
- that subject is a different component in each format (#1980);
- whether a component is reachable depends on whether the root was named (#2014).

They meet in root selection, the root's edges, the document graph's subject reference, and the Maven reader's scan-target rules.

## Clarifications

### Session 2026-12-17 (design, before this spec)

- Q: When may a JAR become the scan's subject? → A: An image scan keeps the four scan-target rules, because the image is one application. (The decision also named a scan of a single JAR, but `sbom scan --path` takes only a directory, measured: "--path must be an existing directory", so there is no such scan.) A directory scan takes a JAR as its subject only when its artifactId matches the scan's target name, or when it is the root's own build output (`<root>/target/<artifactId>-<version>.jar`). Otherwise the root is chosen as if there were no coordinate. *(The image half was revised at plan time; see the plan session.)*
- Q: What happens to a JAR that matches a rule but is not the subject? → A: It stays a component. Only the subject's own coordinate leaves the component list.
- Q: What is a coordinate subject in each format? → A: The same component in all three. CycloneDX's `dependencies`, SPDX 2.3's `documentDescribes` and SPDX 3's root name it, and every edge from the root starts at it.
- Q: How is the root's reach fixed? → A: No flat attach. No root attaches the top-level components it doesn't reach, whether or not it was named. Each such component is unreachable with an accurate orphan reason, including the two labels #2014 found wrong (the 12 flake inputs, the 4 indirectly-required Go modules). Naming the root must not change which components are reachable or how they are explained. *(Narrowed at plan time to scans with a project; see the plan session.)*

### Session 2026-12-17 (specify)

- Q: Besides its own dependencies and its anchors, which roots reach the scan's top-level main modules? → A: Every root: placeholder, named or promoted. The subject of a directory scan is every project in it, so naming the root changes nothing (#2014). A promoted root gains edges to its sibling projects' main modules.

### Session 2026-12-17 (plan)

- Q: The flat-attach decision assumed every root has main modules to reach. Measured: in 223 committed documents the scan has none (images, lone lockfiles, installed trees, Nix closures), and the flat attach is the only way their root reaches its 1,359 components. What does a root reach when there is no project? → A: In an image scan, or a directory scan with no top-level main module, the root keeps reaching every top-level component nothing else reaches, named or not. In a directory scan with main modules, the root reaches the main modules and nothing is flat-attached; everything else nothing reaches is an orphan with a reason.
- Research (no question): the main modules a root reaches (FR-008) are every component marked as a main module, nested ones included, because that is the set a named root keeps and anchors today; any other set would let the flag change reach.
- Research (no question): the 12 flake inputs are labelled `reachable-only-through-unemitted-package`. Each is referenced by its lock's root node or by another of its nodes, so every path to it runs through the flake itself, which the scan does not emit as a component. That is the reason's existing meaning (milestone 1280), there for closure members. `foreign-build-system` was rejected: a flake can build the repository's own projects. The 4 Go modules are labelled `unresolved-indirect-require`: a `go.mod` requires them `// indirect` and no edge reaches them.
- Research (no question): a reachable component carries no orphan reason. On caliptra-sw, `kr/pretty@v0.1.0` is reachable and still carries the Go reader's `unresolved-indirect-require`, because the classifier skips reachable components without clearing a reader's value.
- Q (implement, after the first regeneration): with the flat attach gone from scans with projects, packages an installed-package database lists (dpkg, rpm, apk, pacman, opkg, Homebrew) become unreachable whenever no project depends on them (one dpkg package in 3 committed documents). What does the root do with them? → A: The root reaches them, named or not: they are the scanned tree's contents, as an image's are.
- Q (implement): entries of a lockfile no project encloses (a stray `Gemfile.lock`, a `gradle.lockfile` with no build file, a Pants lock) are newly unexplained. Label? → A: `foreign-build-system`, widening its arm from manifest names to lockfile entries whose ecosystem has nothing reachable.
- Q (implement, after the census): any main module flips a directory scan to project mode, including ones shipped inside installed software (vendored Python packages in /usr/lib, CMake's module test projects in Strawberry Perl, git's contrib crates in a Homebrew Cellar). How do installed trees work? → A: Keep the rule. Installed-library records (pkg-config files, CMake package config and version files) are the tree's contents and always reached, as OS packages are; a binary no package owns stays an `unowned-binary` orphan in a scan with projects, as in the ROCm SDK.
- Q: The image decision assumed the JAR becomes an image's subject. Measured: every `--image` scan's subject is the image (#1170's rule runs before the coordinate is consulted), so the rules only remove the matched JARs. What does an image scan do with them? → A: Image scans record no scan-target coordinate. Every JAR stays a component, and the image stays the subject.

## Context

**Measured** (2026-12-17, main `a5235dbcf`; to be re-derived at plan time).

**#2022: a JAR as a directory's subject.**
- **The rules:** the Maven reader treats a JAR as the scan's own build output when any of four rules matches:
  - its artifactId equals the scan's target name;
  - an unclaimed fat JAR (two or more `pom.properties`);
  - an unclaimed JAR whose manifest has `Main-Class`;
  - `<artifactId>-<version>.jar` directly under a `target/` directory.
- **Two effects of a match:**
  - the first match's coordinate becomes the scan-target coordinate, which root selection prefers over the synthetic placeholder;
  - **every** match is removed from the component list, not only the first. Later matches only log a warning.
- **The census Homebrew Cellar** (census-1963 run 49967190560, after #2018): 8 JARs matched.
  - `commons-compress-1.28.0.jar` from the Gradle keg was first and became the subject (`maven-scan-target-coord`, 0.6). Maven Central's copy has `Main-Class: org.apache.commons.compress.archivers.Lister`; that Homebrew ships the same file is inference.
  - The other 7 were `gradle-daemon-main`, `gradle-gradle-cli-main`, `jansi`, `kryo`, `plexus-classworlds`, `org.eclipse.sisu.inject` and `maven-artifact`. `gradle-daemon-main`, `gradle-gradle-cli-main` and `jansi` have no `pkg:maven` component in the document, only a `.jar` file component. The other four have one, from another keg's copy.
- **Committed documents:** none has a Maven-coordinate root.
- **What the reader knows:** the scan mode (`Path` or `Image`) is in its catalog context, but the Maven reader's finalize step does not take it today.
- **Image scans** (plan, 2026-12-17): every `--image` scan is an explicit-image scan, whose subject is the image itself, chosen before the coordinate is consulted. So in an image scan the four rules never choose a subject; they only remove the matched JARs.

**#1980: one subject, three answers.** Spec 1723's committed `declared_document_rows/maven-coordinate` baseline (a tree holding only `target/waybill-fixture-app-1.0.0.jar`):
- **CycloneDX:** `metadata.component` is `pkg:maven/dev.waybill.fixture/waybill-fixture-app@1.0.0`, bom-ref `waybill-fixture-app@1.0.0`. Its only `dependencies` entry is `waybill-fixture-root@0.0.0`, which no component carries.
- **SPDX 2.3:** `documentDescribes` is the placeholder `waybill-fixture-root`, its only package.
- **SPDX 3:** the root is `pkg:generic/waybill-fixture-root@0.0.0`, its only package.
- **So** the JAR's coordinate appears in neither SPDX document.

**#2014: the root's reach depends on the flag.**
- **Mechanism:**
  - A root with no edges gets an edge to every top-level component nothing else reaches (the flat attach). A root with edges gets none.
  - A named root (`--root-name`, `--root-purl`) is given edges to the retained main modules before that check, which switches the flat attach off.
  - A promoted main-module root switches it off with its own dependencies. Spec 1537's rule that root anchors never change the check is not applied to these edges.
- **caliptra-sw** (`caliptra-1.x` at `8a529ebc`):

  | | no flag (placeholder) | `--root-purl` |
  |---|---|---|
  | root targets | 107 | 73 |
  | orphan reasons | 1 | 60 |

  - 22 file-tier components also lose reachability with `--root-purl` and carry no reason, so 81 lose it in all.
  - Two of the labels are wrong. `unreferenced-lock-node` is wrong for all 12 flake inputs: each is referenced by its lock's root node or another node, and the classifier ignores the reader's root-input marker. `stale-go-sum-entry` is wrong for 4 of 7 Go modules: `ci-tools/github-runner/go.mod` requires them `// indirect`, and the label comes from a sibling version another module requires.
- **Corpus goldens:** the harness names the root on every target, so all 28 have the named-root shape. Unreachable counts include go-opentelemetry 264, hpack-ogmios 174, nix-closure-moat 511 and nix-closure-slacklinker 512. Several targets have none (ripgrep, flask, the pants examples).
- **Committed CycloneDX documents by root heuristic:**
  - none recorded: 358 (330 with root edges, 28 without);
  - `synthetic-placeholder`: 21;
  - `repo-root-main-module`: 6;
  - `ecosystem-priority`: 2;
  - `longest-common-prefix`: 1.
- **The classifier:** it already has a `flat-attached-fallback` reason, and excludes file-tier components from orphan classification.
- **Scans with no project** (plan, 2026-12-17; `measurements/flat_attach_census.py`): of 388 committed CycloneDX documents, 223 have no main module (counting main modules a named root demoted), and their roots reach 1,359 components that nothing else targets, which only the flat attach or an anchor can supply. Examples: `image-postgres16` (150), `nix-closure-shellcheck` (502), the format goldens. No committed document is an image scan holding a main module.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A directory of many projects is not one of its JARs (Priority: P1)

A team scans a machine's package directory, such as a Homebrew Cellar, that holds many applications, some of them Java tools. The document's subject is the directory, not a library one of those tools ships. Every JAR in it is listed as a package.

**Why this priority**: today the Cellar's document says it describes commons-compress 1.28.0, and three JARs vanish from the inventory as packages.

**Independent Test**: scan a directory holding two applications' library folders, each with an executable JAR. The root is not either JAR's coordinate, and both JARs are `pkg:maven` components.

**Acceptance Scenarios**:

1. **Given** a directory with `appA/lib/waybill-fixture-cli-1.0.jar` (with `Main-Class`) and `appB/lib/waybill-fixture-tool-2.0.jar` (a fat JAR), **When** it is scanned with no target name, **Then** the root is not a Maven coordinate and both JARs are `pkg:maven` components.
2. **Given** a directory whose root holds `target/waybill-fixture-app-1.0.0.jar` named after its own coordinate, **When** it is scanned, **Then** that coordinate is the subject.
3. **Given** a directory scan whose target name equals a JAR's artifactId, **When** it is scanned, **Then** that JAR is the subject.
4. **Given** a container image holding one executable JAR, **When** the image is scanned, **Then** the image is the subject, as today, and the JAR is a `pkg:maven` component (today it is missing).
5. **Given** an image holding two JARs the rules would match, **When** it is scanned, **Then** both are components.

---

### User Story 2 - One subject in every format (Priority: P1)

A team scans the build output of a Java project and reads the result as CycloneDX, SPDX 2.3 and SPDX 3. All three name the same subject, and the dependency graph starts at it.

**Why this priority**: today CycloneDX names the JAR's coordinate while its dependency graph starts at a component the document doesn't contain, and neither SPDX document contains the coordinate at all.

**Independent Test**: scan a tree holding only `target/waybill-fixture-app-1.0.0.jar`. All three formats name `pkg:maven/dev.waybill.fixture/waybill-fixture-app@1.0.0` as the subject, and every edge from the root starts at it.

**Acceptance Scenarios**:

1. **Given** that tree, **When** it is scanned in all three formats, **Then** CycloneDX's `metadata.component` and the root's `dependencies` entry use the coordinate's reference, SPDX 2.3's `documentDescribes` names its package, and SPDX 3's root element is its package.
2. **Given** any document, **When** its CycloneDX `dependencies` are read, **Then** every `ref` and every `dependsOn` target is a `bom-ref` the document contains.

---

### User Story 3 - Naming the root changes nothing about reach (Priority: P1)

A team scans a repository holding several projects, once without a root flag and once with `--root-purl` (as the root-heuristic warning advises). Both documents reach the same components, and the unreachable ones carry the same reasons.

**Why this priority**: today following the tool's own advice turns 1 orphan into 60 on caliptra-sw, and the placeholder's flat attach hides why stale `go.sum` entries, test firmware and CI flake inputs are in the document.

**Independent Test**: scan a tree holding two projects and an unrelated `flake.lock`, with no flag and with `--root-name`. The reachable sets are identical, and every unreachable non-file component has the same reason in both.

**Acceptance Scenarios**:

1. **Given** a tree with a cargo crate (with a dependency), a Go module and a `flake.lock`, **When** it is scanned with no flag and with `--root-name`, **Then** both documents reach the same components and give the same orphan reasons.
2. **Given** an unnamed directory scan with main modules, **When** a top-level component nothing reaches is found, **Then** the root has no edge to it and it carries an orphan reason.
3. **Given** a directory scan with no main module (a lone lockfile), or an image scan, **When** it is scanned with no flag and with `--root-name`, **Then** in both the root reaches every top-level component nothing else reaches.
4. **Given** a supplement, top-level git submodules or requirements declared at the scan root, **When** the tree is scanned, **Then** the root still reaches them (spec 1537's anchors).

---

### User Story 4 - Orphan reasons say why (Priority: P2)

A team reads why a component is in the document but not reachable from its subject. The reason is true.

**Why this priority**: with no flat attach, many more components carry a reason, so two reasons that are known to be wrong would mislabel more of them.

**Independent Test**: a `flake.lock` whose inputs are referenced by its root node, and a Go module that a second module requires `// indirect`. Neither is labelled as the classifier labels them today.

**Acceptance Scenarios**:

1. **Given** a `flake.lock` whose root node references its inputs, **When** the inputs are unreachable from the document's subject, **Then** each is labelled `reachable-only-through-unemitted-package`, not `unreferenced-lock-node`.
2. **Given** a Go module that `go.mod` requires `// indirect`, at a version another module does not require, **When** it is unreachable, **Then** it is labelled `unresolved-indirect-require`, not `stale-go-sum-entry`.
3. **Given** a component the reader labelled as an orphan, **When** the document's subject reaches it, **Then** it carries no orphan reason.
4. **Given** a `flake.lock` node no other node references, **When** it is unreachable, **Then** it is labelled `unreferenced-lock-node`.

---

### Edge Cases

- **A nested project's `target/` JAR** (`<root>/sub/target/x-1.0.jar`) in a directory scan: not the subject; it stays a component.
- **A scan with no main module and no coordinate:** the root reaches every top-level component nothing else reaches (the flat attach is kept), named or not.
- **An image holding a main module** (for example a Go application): the image is the subject and keeps the flat attach, so its OS packages stay reachable. No committed document has this shape.
- **A named root that equals a main module:** no self-edge (as today).
- **File-tier components:** stay excluded from orphan classification, as today.
- **A single JAR given as `--path`:** refused today (`--path` must be a directory), so there is no single-JAR scan to treat.
- **Two JARs whose artifactId both match the target name:** the first is the subject; the second stays a component.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: In a directory scan, a JAR MUST become the subject only when its artifactId matches the scan's target name, or when it is `<root>/target/<artifactId>-<version>.jar` named after its own coordinate.
- **FR-002**: In an image scan, no JAR MUST become the subject and no scan-target coordinate is recorded: every JAR stays a component, and the image stays the subject.
- **FR-003**: A JAR that matches a rule but is not the subject MUST stay a component with its own coordinate. Only the subject's coordinate leaves the component list.
- **FR-004**: A coordinate subject MUST be the same component in all three formats: CycloneDX's `metadata.component` and its root `dependencies` entry, SPDX 2.3's `documentDescribes`, and SPDX 3's root element.
- **FR-005**: Every CycloneDX `dependencies` reference MUST be a `bom-ref` the document contains.
- **FR-006**: In a directory scan with at least one main module (as FR-008 counts them), no root MUST be given edges to top-level components it does not otherwise reach. Each component the root reached before only through such an edge MUST be explained as invariant I7 defines: an orphan reason, or one of the other explanations I7 accepts (the file tier, C151, C197 `by-construction`, an `unreferenced` closure role, C170, C218).
- **FR-006a**: In an image scan, or a directory scan with no main module, the root MUST reach every top-level component nothing else reaches, whether or not it was named.
- **FR-006b**: In any scan, the root MUST reach every top-level component nothing else reaches that an installed-package database lists (dpkg, apk, the rpm database, pacman, opkg, Homebrew) or that is an installed library's own record (pkg-config, CMake package config or version), whether or not it was named.
- **FR-007**: The set of reachable components, and every orphan reason, MUST be the same whether or not the root was named.
- **FR-008**: Every root (placeholder, named or promoted) MUST reach the scan's main modules, besides its own dependencies and its anchors. The main modules are every component marked as one, the set a named root keeps today.
- **FR-009**: Spec 1537's anchors (a supplement's subject's dependencies, top-level git submodules, requirements declared at the scan root) MUST still be reached from the root.
- **FR-010**: An unreachable flake input referenced by its lock's root node or by another node MUST be labelled `reachable-only-through-unemitted-package`; only one no node references is `unreferenced-lock-node`.
- **FR-011**: An unreachable Go module version that a `go.mod` requires `// indirect` MUST be labelled `unresolved-indirect-require`, not `stale-go-sum-entry`, whether or not another version is reachable.
- **FR-014**: An unreachable entry of a lockfile no project encloses, or of a Pants lock whose resolve nothing reaches, MUST be labelled `foreign-build-system` when its ecosystem has nothing reachable; an unreachable Pants lock entry whose resolve is reached MUST be labelled `unreferenced-lock-node`.
- **FR-013**: A component the document's subject reaches MUST NOT carry an orphan reason, including one a reader set.
- **FR-012**: Every document change MUST be predicted per component before regeneration, and verified by a masked diff with controls.

### Key Entities

- **Subject (root)**: what a document describes. It is one of: a main module, a scan-target coordinate, an operator's named root, or the synthetic placeholder for the scan's directory.
- **Scan-target coordinate**: the coordinate of a JAR taken as the scan's own build output.
- **Flat attach**: the root's edges to every top-level component nothing else reaches. Kept for images and for scans with no project; removed where the scan has projects. Today it depends on whether the root has edges of its own, which is why naming the root changes it.
- **Orphan reason**: why a component the subject cannot reach is in the document (C45).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In the census Homebrew Cellar, the subject is not a Maven coordinate, and the 3 JARs missing as packages today are `pkg:maven` components.
- **SC-002**: The scan-target baseline names one subject in all three formats, and its CycloneDX `dependencies` contain no reference without a component (before: one dangling reference; the coordinate in neither SPDX document).
- **SC-003**: On caliptra-sw, the documents with no flag and with `--root-purl` reach the same components and give the same orphan reasons (before: 107 and 73 root targets, 1 and 60 orphan reasons).
- **SC-004**: On caliptra-sw, none of the 12 flake inputs is labelled `unreferenced-lock-node`, and none of the 4 indirectly required Go modules is labelled `stale-go-sum-entry`.
- **SC-005**: No committed document or corpus golden changes except as predicted.
- **SC-006**: The 223 committed documents with no main module keep their root targets (including `image-postgres16` and `nix-closure-shellcheck`).

## Assumptions

- **The scan mode is the signal** that a scan is of one subject containing everything installed in it (an image) or of a directory, whose subject is the projects in it when it has any.
- **An orphan reason explains, it does not attach.** A component the subject cannot reach is reported as unreachable with its reason rather than tied to the subject by an edge.
- **The corpus names every root,** so most corpus goldens are predicted to change only through the corrected labels.

## Out of Scope

- #1851 and #1829: root candidates and names inside archives.
- Giving file-tier components an orphan reason. They are excluded by design today.
- Components already unreachable and unexplained before this spec: invariant I7's declared cells (`maven-guice`'s three) and 14 test-fixture documents' (listed by `measurements/predict.py`'s control). This spec adds none.
- Cargo target selection (#2020, #2021).

## Constraints

- Zero new Cargo dependencies.
- Synthetic `waybill-fixture-*` names in new fixtures.
- Documents change only as predicted, verified by a masked diff with controls.
- Corpus goldens only through `public-corpus.yml` `regen_goldens`, one dispatch, then a final read-only run with the PR.
- Iteration: build-time subset per step, the gate as the only full suite, the PR opened with the corpus dispatch ("Closes #2022, #1980, #2014").
- Mutations only on the decision points, after the PR opens:
  - each scan-target rule, by scan mode;
  - keeping unchosen JARs;
  - the subject's reference in each format;
  - the root's targets with and without a name;
  - each corrected orphan label.
