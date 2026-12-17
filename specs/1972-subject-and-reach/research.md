# Research: The subject of a document and what it reaches

Measured on main `a5235dbcf`, 2026-12-17. Code facts carry `file:line` at that commit.

## R1. Image scans never take a JAR as their subject

**Decision**: an image scan records no scan-target coordinate. Every JAR stays a component, and the image stays the subject (plan-session clarification).

**Measured**:
- every `--image` scan is `ScanTargetKind::ExplicitImage` (`cli/scan_cmd.rs:4010`);
- `select_root` returns the explicit-image placeholder at rung 2 (`generate/root_selector.rs:295`), before the coordinate rung;
- so in an image scan the four rules only remove the matched JARs (`scan_fs/package_db/maven.rs:3862`, `continue`).

No committed document is an image scan holding a main module: `explicit-scan-target`, which is recorded whenever an image outranks a main module, appears in no fixture.

**Alternative rejected**: making the JAR an image's subject, which would reverse #1170 for images holding an executable or fat JAR.

## R2. The directory-scan rules

**Decision**: in a directory scan only two rules remain, and only the first match leaves the components (FR-001, FR-003):
- the primary coordinate's artifactId equals the scan's target name (case-insensitive, as today);
- an unclaimed `<artifactId>-<version>.jar` whose parent is a directory named `target` that sits directly in the scan root.

The fat-JAR and `Main-Class` rules are removed. Neither applies in either mode once R1 holds.

**Needed**: `MavenCataloger::finalize` (`maven.rs:139`) does not pass `ctx.scan_mode` (`scan_fs/catalog/mod.rs:59`) to `finalize`. It must.

**Kept**: a JAR's vendored children (fat JAR) nest under the primary through `parent_purl`. Today a suppressed primary leaves its children pointing at a component that does not exist. With unchosen JARs kept, they nest under a real one.

## R3. One subject in every format (#1980)

**Decision**: a coordinate subject's reference in every format is its package URL, `pkg:maven/<g>/<a>@<v>`, as a main module's is.

| Format | Today | Change |
|---|---|---|
| CycloneDX `metadata.component` | `bom-ref` `<artifact>@<version>` (`cyclonedx/metadata.rs:1364`) | the coordinate's package URL |
| CycloneDX `dependencies` root | `<target_name>@0.0.0` (`graph_completeness/document.rs:143`, `target_ref_for`) | the coordinate's package URL |
| SPDX 2.3 `documentDescribes` | the placeholder (`spdx/document.rs:520`, `_ =>` arm) | a package for the coordinate: SPDXID from its package URL, name, version, package URL |
| SPDX 3 root element | the placeholder (`spdx/v3_document.rs:1099`, `pick_root_iri`) | a package element for the coordinate, IRI from its package URL |

SPDX's root reference (`m158_target_ref`) is already `pkg:maven/<g>/<a>@<v>` (`spdx/document.rs:678`, `v3_document.rs:621`), so the root edges need only the root package to exist under it.

**Measured**: 388 committed CycloneDX documents; exactly one has a `dependencies` reference no component carries: `declared_document_rows/maven-coordinate/o.cdx.json`, `waybill-fixture-root@0.0.0`. So FR-005 can be checked over every committed document (`tests/cdx_validity.rs`).

## R4. What a root reaches (#2014)

**Decision** (clarifications, specify and plan sessions):
1. **Every root reaches the scan's main modules.** The set is every component whose `waybill:component-role` is `main-module`, nested ones included. That is exactly the set a named root keeps (`root_selector.rs:1011`, `apply_main_module_drop_or_demote`), so naming the root cannot change it. One function computes it in `graph_completeness::for_document` and every consumer reads it from `DocumentGraph`:
   - override active: the retained main modules (today's `retained_main_module_purls`);
   - otherwise: every main module except the selected subject.
   Each consumer turns it into root edges with its own root reference, through the existing `anchor_retained_mainmod_edges` (`graph_completeness/mod.rs:1008`). It replaces:
   - `build_workspace_peer_edges` (`graph_completeness/mod.rs:804`), which gave a promoted root edges only to losers, and for Go only those sharing a workspace directory;
   - SPDX 2.3's own root → retained and root → losers pushes (`spdx/document.rs:615`, `:646`), which differ from the other formats.
2. **The flat attach is decided by the scan, not by the root's edges.** The root reaches every top-level component nothing else reaches when the scan is an image, or when the scan has no main module (counted on the components before the override's demotion). Otherwise it does not. Today's gate (`root_edges.rs:43`, `fallback_open`) closes on any relationship from the root, which is how a named root's retained-main-module edges, or a promoted root's own dependencies, switched it off. The new gate is computed once in `for_document` (`attaches_graph_tops`) and passed to `synthesized_root_targets` and `root_targets`.

Anchors (spec 1537) are unchanged: added after the gate, never changing it.

**Measured** (`measurements/flat_attach_census.py`, 388 committed CycloneDX documents):
- 223 have no main module, counting main modules a named root demoted. Their roots reach 1,359 components that nothing else targets, which only the flat attach or an anchor can supply. Under R4 they keep it.
- Corpus goldens: every target names its root. Those with main modules already reach exactly the retained set. Those without (`image-postgres16` 150 root targets, `nix-closure-shellcheck` 502, `pants-clojure-polyglot`, `pants-example-{django,jvm,python}`) keep the flat attach.

**Which documents change**: directory scans with main modules where today's gate was open, or where a promoted root lacked edges to its sibling main modules:
- an unnamed placeholder root over two or more main modules (`synthetic-placeholder`, 21 documents, 10 with other top-level components);
- a promoted root whose losers it did not reach (`repo-root-main-module` 6, `ecosystem-priority` 2, `longest-common-prefix` 1);
- a lone main module with no dependencies beside other top-level components (gate open today because the root has no edges);
- the scan-target baseline.

T002 predicts each per component before regeneration.

**Alternatives rejected**:
- no flat attach anywhere (the original decision): 223 documents' roots would reach nothing;
- applying the main-module rule to images as well: an image holding a Go application would orphan its OS packages;
- always attaching every graph-top: naming would change nothing, but no project's stale lock entries could ever be reported.

## R5. The two wrong labels and a reader's stale reason

### Flake inputs (FR-010)

**Measured** (caliptra-sw `8a529ebc`): four `flake.lock` files.

| Lock | Beside |
|---|---|
| `flake.lock` | the virtual cargo workspace |
| `ci-tools/fpga-boss/flake.lock` | a cargo crate |
| `ci-tools/github-runner/flake.lock` | a Go module |
| `ci-tools/host-runner/flake.lock` | nothing |

The reader attaches a flake's inputs only to a project whose `source_type` ends in `main-module` (`nix/mod.rs:337`). Cargo and Go main modules are marked by role only, so no input has an owner and all 12 are unreachable. The classifier labels anything sourced from a `flake.lock` `unreferenced-lock-node` (`orphan_reason.rs:723`) without checking references.

**Decision**: an unreachable flake input that is referenced, by its lock's root node (`nix::ROOT_INPUT_KEY`, still on the component at classification) or by another component from the same `flake.lock`, is labelled `reachable-only-through-unemitted-package`. Only one no node references is `unreferenced-lock-node`.

`reachable-only-through-unemitted-package` (milestone 1280) means "the component is depended upon, and every path to it runs through a package this scan did not emit". For a flake input, that package is the flake itself, the lock's root node, which the reader does not emit (`nix/lockfile.rs:243`). Its documentation (C45, `docs/reference/sbom-format-mapping.md`) gains flake inputs.

**Rejected**:
- `foreign-build-system`: false where the flake builds the repository's own projects (`haskell-security-advisories`), the exclusion its vocabulary contract names;
- a new value: the existing one says exactly this.

**Not done here** (follow-up issue, T036): owning a flake by a role-only main module, which would make the inputs of `fpga-boss` and `github-runner` reachable. That changes reachability, not labels, in every ecosystem whose main modules carry no `*-main-module` source type.

### Go modules required `// indirect` (FR-011)

**Measured** (#2014): `golang.org/x/crypto@v0.38.0`, `x/net`, `x/sys` and `x/text` are `require … // indirect` in `ci-tools/github-runner/go.mod`. No edge reaches them in either document; another version, which `test/dpe_verification` requires, is reachable. The classifier's Go arm calls any unreachable Go module with a reachable sibling `stale-go-sum-entry` (`orphan_reason.rs:624`).

The main module deliberately has no edge to an indirect requirement (milestone 059, `golang/legacy.rs:958`): it would claim a direct dependency that is not one. That stays.

**Decision**: the Go reader marks each `go.sum` component whose path and version a workspace's `go.mod` requires `// indirect` with an internal annotation, `waybill:go-indirect-require`. The classifier labels an unreachable marked component `unresolved-indirect-require`, whatever its siblings. That is the reason's milestone 061 meaning: an indirect requirement with no incoming edge (`golang/legacy.rs:2316`). The C45 documentation is amended to say so.

### A reachable component with a reason (FR-013)

**Measured**: on caliptra-sw with no flag, `kr/pretty@v0.1.0` is a direct root target and still carries `unresolved-indirect-require`. The Go reader stamps it at read time (`golang/legacy.rs:2718`), and the classifier skips reachable components without clearing it (`orphan_reason.rs:479`).

**Decision**: the classifier removes `waybill:orphan-reason` from every reachable component.

## R6. Tests that encode today's behaviour

They change with the decisions, each listed in tasks:
- **Maven:**
  - `tests/scan_maven_executable_jar.rs` (executable and target-directory rules, external fixture `maven/executable_jar`);
  - `maven.rs` unit tests (`:6777`–`:7066`), which call `finalize` directly;
  - `declared_document_rows.rs::s1723_a_scan_target_jar_is_the_document_root`, and its baseline.
- **Flat attach:**
  - `root_edges.rs` tests (gate semantics);
  - `graph_completeness/mod.rs` `s1537_root_edges_tests`;
  - `cyclonedx/dependencies.rs` `primary_fallback_*`;
  - `spdx/document.rs` `synth_root_*`;
  - `tests/declared_requirements.rs` (`c1`, `c4`, `c9` keep the flat attach: no main module);
  - `tests/package_archives.rs::s1970_us1_an_unreferenced_cached_gem_beside_a_project`.
- **Labels:** `orphan_reason.rs` `m1218_d_*`, `m1218_us2_*`, `t005`, `t008`, `t015`.

## R7. Measurement targets

- **caliptra-sw** (`caliptra-1.x` at `8a529ebc`, local checkout from spec 1971): no flag and `--root-purl`, at main and at the branch. Predicted:
  - the same reachable set and the same reasons with and without the flag;
  - no unreachable non-file component without a reason;
  - the 12 flake inputs `reachable-only-through-unemitted-package`;
  - the 4 Go modules `unresolved-indirect-require`;
  - `kr/pretty` with no reason.
- **The census Cellar** (`census-1963` workflow, fixture repository CI). Predicted:
  - no Maven-coordinate subject;
  - `gradle-daemon-main`, `gradle-gradle-cli-main` and `jansi` present as `pkg:maven` components.
- **An image holding an executable JAR**: built in a test (no committed or CI case exists). Predicted: the image is the subject and the JAR is a component.
- **Corpus** (28 targets, `public-corpus.yml` `regen_goldens`). Predicted:
  - `haskell-security-advisories`' three flake inputs relabelled;
  - any reachable component that carries a reason loses it;
  - nothing else.

## R8. Edges the flat attach had stood in for (found by the regeneration)

Removing the flat attach from scans with projects exposed components that were reachable only through it although their own source states the dependency, which the orphan vocabulary forbids labelling ("unreachable only because waybill did not write an edge"). Each was fixed at its reader:

- **Erlang** (`post_move_reader_fixes/erlang-*`): a project's `.app.src` `applications` atoms with no `rebar.lock` entry are emitted as `pkg:generic/<atom>@unspecified` placeholders, but the project's `depends` named the bare atom, looked up in its own ecosystem (`hex`) and never met. The project now names them by package URL, which the edge resolver matches first. `kernel`/`stdlib` gain an edge; `waybill:unresolved-declared-dep` and its count drop them.
- **Poetry-legacy** (`transitive_parity/pip_poetry`, the external fixture): the main module's `depends` was empty by milestone 670's deferral, so all 69 `poetry.lock` entries were reachable only through the flat attach of the promoted root. It now depends on `[tool.poetry]`'s `dependencies` (the interpreter excepted), `dev-dependencies` and groups' `dependencies`: 36 edges, all 69 entries reached.

## R9. The census (T034)

Fixture repository `census-1963`, branch run 50069174072 and main run 50069242387 (both at their SHAs). Images, Alpine and Debian trees and the Windows trees are unchanged. The Homebrew Cellar's subject is `pkg:generic/Cellar@0.0.0` (main: commons-compress 1.28.0) with 7 more `pkg:maven` components. Three installed trees contain incidental main modules (vendored packages, CMake's module test projects, git's contrib crates), so they became scans with projects: decided to keep the rule and treat installed-library records as contents (plan session, last question). `measurements/census.md` has the numbers.
