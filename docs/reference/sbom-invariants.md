### I9

**Catches**: a component the pinned revision's compiler supplies carrying
`optional` or `excluded`. Milestone 1276 (#1340).

The claim is a conformance one rather than a preference. CycloneDX 1.6
defines `optional` as "not capable of being called due to them **not
being installed** or otherwise accessible by any means", and instructs
that a component which IS installed but is prohibited from being called
"must be scoped as `required`"; `excluded` as "not reachable within a
call graph at runtime". A GHC boot library is installed in every build —
the compiler ships it, whatever the flags say — and is in the artifact's
call graph, so both values are false of it by the schema's own text. A
consumer filtering on scope to learn what is in the artifact would
wrongly drop it.

**Boundary with I3**: these two partition. I3 asserts that a component
reachable only through non-runtime edges carries a non-runtime marker
*unless the compiler supplies it*; this row asserts that one the compiler
supplies carries no such marker at all. Every component satisfies exactly
one of the two preconditions. Both identify the class from the same
signal — C170 `waybill:haskell-version-unresolved-reason` =
`compiler-supplied` — and they must continue to, or the pair becomes
locally satisfiable while jointly incoherent.

**When it fires**: find how the scope was assigned. If it was propagated
transitively, the propagation's compiler-supplied immunity has stopped
working — that is the population milestone 1276 fixed, measured at 10
components across two targets, all of them `transitive`. If it was
assigned directly by a reader, the withdrawal #1283 added has not reached
it: milestone 1276 deliberately built no suppression path for that origin
while its population was zero, and the 1283 corpus run found one
(slack-web's test suite declares `template-haskell`).
`resolve::scope_propagation::withdraw_compiler_supplied_scope` now removes a
reader's non-runtime scope from a package the pinned compiler supplies,
before the propagation runs, and returns the edges into it to `DependsOn` so
SPDX 2.3 agrees with CycloneDX. It reads the same boot set as the
propagation, so a component this row still reports is one that set does not
contain, or one whose PURL is not `pkg:hackage`.

**What it does not catch**: a component that is runtime-present for some
other reason — an OS package in a rootfs scan, a language stdlib
collapsed by the file tier. Measured at the time this row was added,
those classes carry no lifecycle scope at all (142 and 175 components,
every one scope-free), so they are not in this row's population. If a
future feature gives them scopes, the same reasoning applies and this
note is where to start.

# SBOM Invariant Catalog

**Version**: v1 | **Canonical home**: this file (`docs/reference/sbom-invariants.md`).

An **invariant** is a property expected of *any* SBOM waybill emits. This
file is the human-readable source of truth for the set; the machine side
is `REGISTRY` in
`waybill-cli/tests/corpus_harness_195/invariants/mod.rs`. A hermetic
`cargo test` gate asserts that neither side holds a row the other lacks,
mirroring `every_catalog_row_has_an_extractor` for the format-mapping
catalog (`waybill-cli/src/parity/extractors/mod.rs:922`).

The distinction this catalog rests on:

| Term | Means | Lives in |
|---|---|---|
| **invariant** | a property of *any* emitted SBOM | this catalog + `invariants/`, and `layer0_document_integrity` |
| **expectation** | a claim about *one specific* corpus target | `corpus_harness_195/expectations.rs` |

A check that mentions a particular target's package, version or verdict
is an expectation. A check that would be equally true of a document from
any target is an invariant and belongs here.

For the per-annotation wire shapes these invariants read, see
[`sbom-format-mapping.md`](sbom-format-mapping.md).

## Numbering rules

1. **Append-only.** A new invariant takes `max(n) + 1`. Numbers are never reassigned when rows are added, removed or reordered.
2. **Retire, don't edit.** Refining a statement's wording keeps the number. Changing *what the row means* retires it and allocates a new one. The test of "changed meaning" is whether an existing declaration against it would now be accepting a different defect.
3. **Never reuse.** A retired number stays in this table, marked `Retired`, with a pointer to its successor if it has one. It may never be reallocated.
4. **Retired rows have no checker.** The registry must not contain an entry for a retired number.

## The catalog

| ID | Statement | Precondition | Kinds | Status |
|---|---|---|---|---|
| I1 | No dependency edge targets a file-tier component | document contains at least one file-tier component | `file-tier-dependency-edge` | Active |
| I2 | `(name, version, type)` identifies at most one component | at least two components | `duplicate-library-identity`, `duplicate-file-identity`, `duplicate-application-identity`, `duplicate-other-identity` | Active |
| I3 | A component reachable from the subject only through non-runtime edges carries a non-runtime marker, unless the compiler supplies it | the document declares at least one non-runtime dependency edge | `unmarked-non-runtime-reachable` | Active |
| I4 | CycloneDX and SPDX 2.3 agree on the subject's direct dependency set | both documents emitted, each with a resolvable subject | `root-direct-only-in-cdx`, `root-direct-only-in-spdx` | Active |
| I5 | A `complete` graph-completeness verdict implies nothing was excluded from the judgement | document-scope completeness verdict is `complete` | `complete-with-unreachable` | Active |
| I6 | A package does not appear under several different unknown-version spellings | at least one component carries an unknown-version sentinel | `mixed-unknown-version-spelling` | Active |
| I7 | A component not reachable from the subject by any dependency edge or containment carries a marker explaining why | subject resolvable and at least one non-subject component | `unreachable-and-unexplained` | Active |
| I8 | A component with no version carries an annotation explaining why it has none | at least one component has an absent or empty version | `versionless-and-unexplained` | Active |
| I9 | A component the compiler supplies carries no non-runtime scope | at least one component is marked compiler-supplied | `compiler-supplied-non-runtime` | Active |
| I10 | A closure member's non-runtime marker agrees with the evidence that decided it, or the member says it was exempted | at least one component carries a closure role | `closure-tooling-without-non-runtime-marker`, `closure-statically-linked-but-marked`, `closure-runtime-member-but-marked` | Active |
| I11 | A component the closure resolved is not `design`, and the root does not depend only on `design` components | at least one component is a closure member (carries C214) | `closure-resolved-but-design`, `root-direct-dependencies-all-design` | Active |
| I12 | A bootstrap compiler's boot library carries a non-runtime marker in every format | at least one component's C218 compiler is a bootstrap release (`ghc-binary-*`) | `bootstrap-boot-library-read-as-runtime` | Active |
| I13 | A package only a bootstrap compiler built carries a non-runtime marker in every format | at least one Haskell component depends on a bootstrap boot library and on no project-compiler boot library | `bootstrap-only-build-read-as-runtime` | Active |
| I14 | When the project compiler's output ships, its whole boot-library set is in the document, and what was added for it reads as installed in every format | C219 names an in-table project compiler that is a closure member | `whole-boot-set-incomplete`, `compiler-output-present-misplaced` | Active |
| I15 | Every component is in a composition, and no ecosystem's `assemblies` is `complete` while the document's completeness reason says members may be missing | the CycloneDX document has `compositions` and a component besides the root | `component-in-no-composition`, `assemblies-complete-over-unresolved` | Active |
| I16 | Every library of a bootstrap compiler's set (milestone 966's table, the closure's system) is a component of the closure document | the document is a closure document whose C219 names a `ghc-binary-*` compiler, other than the project's, that the table holds | `bootstrap-boot-set-incomplete` | Active |
| I17 | Every component whose package URL carries `file-sha256` has exactly one SHA-256 hash, equal to it, and exactly one SHA-512 hash, the same in every format; a BSI placement carries that SHA-512 | at least one component's package URL carries `file-sha256` | `file-hash-missing`, `file-hash-repeated`, `file-sha512-missing`, `file-placement-disagrees` | Active |

### I17

**Catches**: a component whose package URL carries `file-sha256=<hex>` (a file-level binary, static library or archive) with:
- no SHA-256 hash, a SHA-256 hash other than `<hex>`, or more than one, in CycloneDX `hashes[]`, SPDX 2.3 `checksums[]` or SPDX 3 `verifiedUsing[]` (`file-hash-missing`, `file-hash-repeated`; spec 1711, #1904);
- not exactly one SHA-512 hash in any format, or SHA-512 hashes that differ between formats (`file-sha512-missing`; spec 1712, #1905). BSI TR-03183-2 §5.2.2 requires SHA-512 of each deployable file;
- a BSI placement (`--profile bsi-tr-03183`: a CycloneDX `distribution` reference, or the SPDX 3 `software_File` its package `hasDistributionArtifact`) carrying a SHA-512 other than the component's (`file-placement-disagrees`; spec 1712, #1906). The corpus scans without the profile, so this kind can fire only on a document scanned with it.

File-tier components have no package URL and are outside this row; `waybill-cli/tests/bsi_sha512_deployable_hash.rs` asserts their SHA-512 directly.

**Identified** from each document alone: the package URL is CycloneDX `purl` (components walked recursively, `metadata.component` included), SPDX 2.3's `purl` external reference, or SPDX 3's `software_packageUrl`; the algorithm is `SHA-256`, `SHA256` or `sha256` respectively. The checker never reads a file.

**Why it matters.** A file-level component's identity is its digest, and the hash field is where consumers, integrity checks and CISA's elements 12 and 13 read it. Measured before the spec (`specs/1711-binary-hashes-version-files/measurements/base.md`): 1,868 of 2,692 such components on the ROCm SDK carried it only inside the package URL, and `image-postgres16` had one. The coverage document's check for those elements printed the first hash it found, so it passed.

**Boundary with the CISA recipes:** `docs/cisa-2026-coverage.md` Appendix A reports the share of components with a hash and enforces nothing. This row is the check.

**When it fires:** check that `binary::entry`'s builders for file-level components still set `hashes` from `FileDigests::hashes()` (both digests, from the one read that gave the package URL's), and that `scan_fs/mod.rs` still copies `entry.hashes` onto the resolved component. For `file-placement-disagrees`, check `generate::bsi::deployable` and the two placement writers (CycloneDX builder, SPDX 3 document).

### I16

**Catches**: in a `--nix-closure` document, a library of a bootstrap compiler's set (a `ghc-binary-*` that built the project's compiler) that no component holds. Spec 1679 (#1759).

**Identified** independently of the producer: the bootstrap compilers are C219's `compilers` keys with the `ghc-binary-` prefix, marked `in-table`, other than C219's `project`, on a document whose C219 has no `source` (a closure document). The set comes from the two committed tables, read as files through I14's `table_set` for C219's `system`. A library is present when any component holds its purl, whatever its C218 label, because one version is one component (spec 1655 R1).

**Why it matters.** The bootstrap compiler builds the project GHC, hadrian and about twenty Hackage packages, and its `Cabal` runs their `configure` (`specs/1679-bootstrap-boot-set/research.md`, R3 and R4, from committed probes). Measured before the spec, 56 of its libraries were not components on the five closure goldens, `Cabal@3.10.3.0` / `Cabal@3.6.3.0` among them on four. So a scanner reading build-only components could not match HSEC-2026-0006 (Cabal >=2.2, <3.18.1.0) against it.

**Boundary with I12 and I14:** I12 asserts that every component labelled with a bootstrap compiler reads as build-only in all three formats, so this row does not repeat it. I14 asserts the project compiler's set is complete when its output ships. This row asserts the bootstrap compiler's set is complete, unconditionally, since none of it ships.

**When it fires:** check that `resolve::boot_library_edges::add_bootstrap_sets` still runs, in `apply_with`, after `add_whole_set` (closure-only, `cli/scan_cmd.rs`), and that `ClosureCompilers.seen` still marks the bootstrap release `bootstrap`.

### I15

**Catches**: a non-root component listed in no CycloneDX `compositions[]` record's `assemblies`; and an ecosystem whose components sit in an `aggregate: complete` record's `assemblies` while `waybill:graph-completeness-reason` says that ecosystem may be missing members. Spec 1677 (#1765, #1766).

**Identified** from the CycloneDX document alone: the root is `metadata.component`; components are walked recursively; a component's ecosystem is its PURL type. The reason string says members may be missing when it names the ecosystem under `manifest-unread` or `project-discovery-scope`; under `transitive-edges-unresolvable`, but only if a design-tier component of that ecosystem has no same-package `source`/`deployed`/`build` twin; or when `closure-declarations-unconsulted` or `closure-contents-unread` is present, which names every ecosystem. An analyzed-tier naming (a Go binary's BuildInfo) is about edges, not inventory, and is not a violation.

**Why it matters.** `compositions` is the native CycloneDX statement of how complete an inventory is, and standards-aware consumers read it instead of `waybill:*` annotations (Principle V). Measured before the spec (`specs/1677-cdx-compositions/measurements/compositions.md`): 25 of 28 corpus documents had components in no composition (10,899 in all, every Hackage component among them), and `npm-express` marked npm `complete` over 43 unresolved declarations in the same document whose reason said `transitive-edges-unresolvable: npm`.

**Boundary with I5:** I5 is about the document-level graph verdict and reachability; this row is about the per-ecosystem inventory claim.

**When it fires:** check that `generate::cyclonedx::compositions::coverage` still covers every group present, that `inventory_signal` still classifies the reason code involved (it is an exhaustive `match`), and that `scan_fs::inventory_evidence` still excludes main modules.

### I14

**Catches**: in a `--nix-closure` document whose project compiler's own closure member ships (no non-runtime marker), a library of that compiler's set that is not a component; and a component carrying C203 `compiler-output-present` that reads as not installed in any format, carries another compiler's C218 label, or sits in a document whose compiler does not ship. Spec 1674 (#1709).

**Identified** independently of the producer: the project compiler from C219 `project`, its member as the closure-role component at `pkg:generic/<name>@<version>`, and the set from the two committed tables read as files (`ghc_boot_dependencies.tsv` rows, versions from `ghc_boot_libraries.tsv` for C219's `system`). The producer joins the member by store path and reads the tables through the binary.

**Why it matters.** Measured on nix-closure-moat, -openai and -slack-web (`specs/1674-whole-boot-set/measurements/whole-set.md`): the project GHC's output is in the runtime closure, so all of its libraries are installed, and 8, 6 and 7 of them were not components. CycloneDX 1.6 scopes an installed component `required` ("Components that are installed but … prohibited from being called must be scoped as 'required'"), so a non-runtime marker on one is false. C203 `compiler-output-present` says the low-confidence half: no shipped file outside the compiler's output was shown to link it.

**Per format** (`compiler-output-present-misplaced`; the example names why): CycloneDX no `scope` `excluded`/`optional` and no non-runtime C42; SPDX 2.3 no `BUILD_*`, `DEV_*`, `TEST_*` or `OPTIONAL_*` relationship at it; SPDX 3 no `usesTool` and no non-runtime `scope` on a relationship to it.

**Boundary with I9 and I12:** I9 asserts no compiler-supplied component carries a non-runtime CycloneDX scope, and I12 that a bootstrap compiler's libraries do; this row asserts the project compiler's set is complete when it ships, and that the libraries it added read as runtime in all three formats.

**When it fires:** check that `ClosureCompilers::from_closure` still fills `project_members` from the derivation producing the project compiler's store path, and that `resolve::boot_library_edges::add_whole_set` still runs after the scope passes in `cli/scan_cmd.rs`.

### I13

**Catches**: in a `--nix-closure` document, a Haskell package that only the bootstrap compiler built, which reads as runtime in any format. Spec 1672 (#1751).

**Identified** from the CycloneDX dependency graph and C218: a component without C218 whose dependencies reach some `ghc-binary-*` boot library and no project-compiler one. Every Haskell library depends on its compiler's `base`, so that compiler alone built it. A package that both compilers built reaches both compilers' boot libraries (milestone 966), so it is not a subject.

**Why it matters.** Measured before the fix: `os-string@2.0.10` was required in every format on nix-closure-moat and -shellcheck. GHC 9.10.3 ships its own `os-string` 2.0.7, and the bootstrap build of `hashable` was the only consumer of 2.0.10. It read as runtime because static linking lifted confirmed packages' declared edges onto both builds of `hashable`.

**Per format** (one kind; the example names the formats that failed): CycloneDX `scope` `excluded` or `optional`; SPDX 2.3 no `DEPENDS_ON` into it; SPDX 3 no `dependsOn` into it with no scope or `scope: runtime`.

**Boundary with I12:** I12's subjects are the bootstrap compiler's boot libraries; this row's are the packages that link only those libraries.

**When it fires:** check that `closure::static_link::DeclaredEdges::from_document` still lands a declared relation only on the target build its source's compiler compiled (`closure_compilers::compiler_of`).

### I12

**Catches**: in a `--nix-closure` document, a boot library of the bootstrap compiler (C218 `waybill:boot-library-compiler` naming a `ghc-binary-*` release) that reads as runtime in any format. Spec 1671 (#1708).

**Why it matters.** A closure that builds GHC holds the compiler that built it. That compiler's libraries are linked into nothing the project ships, yet before spec 1671 all 74 of them across the five closure goldens had no CycloneDX scope, which the schema says means `required`.

**Per format** (one kind; the example names the formats that failed): CycloneDX `scope: "excluded"` (or a non-runtime C42); SPDX 2.3 a `BUILD_TOOL_OF` from the library and no `DEPENDS_ON` into it; SPDX 3 a `usesTool` with `scope: build` to it and no unscoped `dependsOn` into it.

**Boundary with I9:** I9 asserts the project compiler's boot libraries carry no non-runtime scope and leaves `ghc-binary-*` libraries out; this row covers exactly those. Both read the C218 label prefix, never the C203 value the producer writes.

**When it fires:** check that `resolve::bootstrap_boot_scope::apply` still runs after `boot_library_edges::apply` and before `scan_fs::type_artifact_absent_edges` in `cli/scan_cmd.rs`, and that `ClosureCompilers.seen` still marks `ghc-binary-*` releases `bootstrap`.

### I11

**Catches**: in a `--nix-closure` document, a component labelled `design` although the closure resolved it, and a root whose direct dependencies are all `design`. Spec 1650 (#1681).

**Why it matters.** `design` reads as "declared, not resolved". At `main` `18691d8`, the evaluated package and the closure compiler's boot libraries kept the manifest reader's `design` in four of the five corpus closure documents. With `--root-name` the evaluated package is the root's only direct dependency, so a consumer that drops `design` components, and what hangs below them, kept **0** components of 1,135 / 1,362 / 1,235 / 2,441.

**The two clauses:**
- **(a) `closure-resolved-but-design`:** a `design` component carrying C203 `exempt-evaluated-package` (the closure evaluated it) or C218 `waybill:boot-library-compiler` (a compiler the closure holds supplies it). Both annotations are written only by the closure tier.
- **(b) `root-direct-dependencies-all-design`:** the root has direct dependencies and every one is `design`. A repository package the closure does not evaluate (moat's `readme`) may be `design`; it is the *all* that this clause rejects.

**Boundary with I9 and I10:** those rows assert *scope*, and read C203 and C218 to decide which scope a member may carry. I11 asserts *tier*, and reads the same two annotations as evidence of resolution. They share inputs, not claims.

**Not applicable** to a document with no closure member, meaning no component carrying C214 `waybill:closure-contents`. In a manifest-only scan, `design` is correct by definition, because nothing resolved the versions.

**When it fires:**
- **For (a),** check that `resolve::closure_resolved_tier::retier` still runs after `closure_role_scope::assign_role_scope` (which records C203) and before emission, and that it still reads C203's typed source (`ArtifactPresence::ExemptEvaluatedPackage`) and C218.
- **For (b)** without (a), a root dependency is `design` with no closure evidence. Find out whether the closure stopped evaluating the project's package, or the root selector started choosing an unevaluated repository package as the only direct dependency.

### I10

**Catches**: a closure member nix referenced only through a tooling field,
or through no dependency field at all, carrying no marker that says it does
not ship. Milestone 1277 (#1342).

The claim is a conformance one, and it is the mirror of I9's. CycloneDX 1.6
states that "if scope is not specified, `required` scope SHOULD be assumed
by the consumer of the BOM", and defines `required` as "The component is
required for runtime". A derivation reached only through
`nativeBuildInputs`, `depsBuildBuild`, `depsBuildHost` or
`nativeCheckInputs` builds the artifact and is not in it, so `required` —
which is what an absent scope means — is false of it. I9: a component that
**is** in the artifact scoped as absent. This: a component that is **not**
in the artifact reading as present.

**The population** is the components carrying C182
`waybill:closure-role` with a value of `build-tooling` or `unreferenced`.
`artifact-input` and `both` are deliberately excluded: `ARTIFACT_FIELDS` is
`buildInputs`, `propagatedBuildInputs` and `depsHostHost`, and nixpkgs'
Haskell builder passes test dependencies through `buildInputs`, so the role
does not establish runtime presence either way. Measured, `hspec` is
`artifact-input` and does not ship. The row reports n/a where no such role
exists, which is every target that does not run `--nix-closure` — 16 of 17
on the corpus.

**The exemption, and why it is read from C203.** A package the pinned
revision's compiler supplies is installed in every build, so milestone 1277
asserts nothing about it even in a tooling role, and I9 asserts the same
thing from the other side. This row honours that by accepting a C203
`waybill:scope-classification-source` of `exempt-compiler-supplied`.

It does **not** reuse I9's own signal, and the reason is worth recording:
I9 identifies compiler-supplied components by C170
`waybill:haskell-version-unresolved-reason == "compiler-supplied"`, which
milestone 1275 sets on the *synthetic* components it emits for declared
edges to boot libraries the closure does not contain. A closure member that
happens to be a boot library carries no such property — measured, the exempt
member in milestone 1277's fixture carries only `waybill:closure-identity`
and `waybill:closure-role`. An invariant reusing C170 would therefore not
recognise the exemption and would report correct output as a defect.

That discovery is why the exemption is recorded in the document at all.
Milestone 1277's FR-005a was amended during implementation: with an
exemption collapsed into absence, a component the rule deliberately left
alone and a component the rule failed to reach are the same document, and
neither a reader nor this row can tell them apart. Milestone 1276 learned
the same thing at document scope, which is why C202 has three states.

**Boundary with I3 and I9.** The three partition. I3: reachable only
through non-runtime edges → carries a non-runtime marker, unless
compiler-supplied. I9: compiler-supplied → carries no such marker. I10:
non-shipping closure role → carries one, unless compiler-supplied. The
exemption is the seam where all three meet, which is why each states it.
I3's own entry records getting a boundary wrong once, when a loose one put
two instances of a single defect class under the wrong number.

**Milestone 1423 (#1423): the evidence, not the role.** With the runtime
closure available, a member's mark comes from that closure plus static
linking rather than from its role, so the role alone no longer says what
the mark must be: openssh's `dns-root-data` is `build-tooling` and ships,
and curl's libxml2 is `artifact-input` and does not. C203 says how each
member was decided, and the row reads it:

- **Population**: every component carrying C182, in any role.
- `exempt-compiler-supplied`, `exempt-evaluated-package`: pass.
- `runtime-closure`: marked or not, according to whether the closure holds
  the member. A member the closure holds must be **unmarked**; a mark is
  `closure-runtime-member-but-marked` (#1465, below).
- `reachability-walk`: pass, marked or not. The walk approximates the runtime
  closure and is not evidence that a member ships, so a reader's scope on a
  member it reached contradicts nothing.
- `statically-linked`: must be **unmarked**; a mark is
  `closure-statically-linked-but-marked` (the converse check).
- `closure-role`, `closure-role+lifecycle-propagation`, or no C203 at all:
  the milestone-1277 rule above, unchanged, so a pre-1423 document still
  passes. An unrecognised C203 value falls here too, as the stricter
  reading.

The row reports n/a only where no component carries a closure role at all.

**#1465: runtime evidence wins.** A member the runtime closure holds, or that
is statically linked into what ships, carries no not-in-artifact mark in any
format, whatever lifecycle scope a reader gave it. Before #1465 the closure
left such a member unmarked and a reader's scope marked it anyway:
slack-web's test suite declares QuickCheck and th-compat, the Haskell reader
scoped both `development`, and aeson propagates both into the runtime
closure, so CycloneDX called them `excluded`. This row passed them, because
`runtime-closure` passed marked or not.

*How the document tells "the closure holds it" apart.* Not from CycloneDX:
`scope: excluded` is one field written by two marks, the closure's verdict
and a reader's lifecycle scope, so QuickCheck (inside the closure) and
`hspec` (outside it) were the same component there — C203
`runtime-closure`, C42 `development`, `scope: excluded`. SPDX 2.3 keeps them
apart. `BUILD_TOOL_OF` is emitted from the closure's verdict alone, and the
lifecycle scope rides the dependency-edge types instead: `hspec` has a
`BUILD_TOOL_OF` edge, QuickCheck and th-compat had none. So a `runtime-closure`
member with no `BUILD_TOOL_OF` in SPDX 2.3 is one the closure holds, and a
mark on it (C42 or the native `scope`, the same test as every other arm) is
`closure-runtime-member-but-marked`. Measured on the committed slack-web
golden before the fix: exactly those two, and no other member of the five
Nix targets. A member SPDX 2.3 does not hold is not judged, and the arm
relies on SPDX 2.3's full relationship vocabulary — the default, and what the
corpus emits; `--spdx2-relationship-compat basic` drops `BUILD_TOOL_OF`.

### I1

**Catches**: a file being described as something another component
*depends on*. A file is contained in a component, not required by it;
`dependsOn` is the wrong edge type and a consumer walking the graph for
a vulnerability-relevant dependency set will pick up maintainer scripts
and shell snippets.

**When it fires**: find the offending component's tier annotation
(`waybill:component-tier` = `file`) and the pass that attached the edge.
The usual source is orphan-anchoring (milestone 194 US1), which anchors
unreachable components to the subject with a plain `dependsOn` rather
than a containment relationship. Retyping it is a parity-model change
across all three formats — see #1206.

### I2

**Catches**: the same package emitted twice under one identity, which
double-counts it in any consumer that aggregates by name and version,
and makes a "how many dependencies" answer wrong.

**When it fires**: the kind tells you which population duplicated, and
that determines the cause. `duplicate-file-identity` is usually two
readers claiming the same path; `duplicate-library-identity` is usually
a reconciler miss, where two manifest sources produced different PURLs
for one package and the milestone-191 pass did not merge them.

The kinds split on component type deliberately. A duplicated file and a
duplicated library are different defects with different fixes, and one
kind covering both would let a declaration accepting the first silently
absorb the second — which is the whole point of pinning a kind
(FR-012). `duplicate-other-identity` exists so a component type the
corpus has never emitted cannot make a checker produce a kind this row
does not list; today the corpus emits only `library`, `file` and
`application`.

### I3

**Catches**: a development, test, build or optional dependency that
reads as a runtime one. A consumer filtering to runtime components gets
a component that is not in the shipped artifact, which inflates the
attack surface it believes it has.

**When it fires**: walk back from the component to the subject and find
the edge whose scope was not propagated. Scope propagation is milestone
052's `apply_lifecycle_scope_to_edges` plus milestones 179-184 per
ecosystem; a gap is usually one ecosystem's classifier not having been
extended.

**What counts as the marker (#1283).** Two different readings, kept apart
on purpose. Which *edges* are non-runtime — and so which components are in
the population — is read from C42 `waybill:lifecycle-scope` alone. Whether a
component in the population *carries* a marker reads C42 or the native
CycloneDX `scope` (`excluded` or `optional`), the same test I10 applies. The
not-in-artifact marker of milestones 1277 and 1423 is the native field alone,
set without C42 so that `--include-dev` cannot hide it. Reading C42 only,
this row reported 48 components on the three IFD targets and 15 on
`nix-closure-moat` that every format already marked: source tarballs,
`.cabal` revisions and patches of test libraries, reached from them through
build-graph edges. moat's declaration had absorbed its 15 without anyone
seeing, because a declaration's count is never compared. Widening the
population as well would change which components the row covers, so that
half stays as it was.

**Boundary with I7**: this invariant is about components that *are*
reachable, by a path that is entirely non-runtime. I7 is about
components not reachable at all. Every component is one or the other, so
a defect satisfies exactly one of the two preconditions — which was not
true of the first draft of these rows, and is why the gem and Go
instances of one defect class landed under the wrong number during the
investigation (FR-019).

### I4

**Catches**: the two formats disagreeing about what the thing being
described directly depends on. Whichever one a consumer reads, they are
getting a different answer to the same question, and only one can be
right.

**When it fires**: compare the two direct sets by PURL. **Before
concluding there is a defect, confirm the SPDX side was read
correctly**: SPDX 2.3 expresses non-runtime dependencies with *inverse*
relationship types — `DEV_DEPENDENCY_OF`, `OPTIONAL_DEPENDENCY_OF`,
`TEST_DEPENDENCY_OF`, `BUILD_DEPENDENCY_OF`, `PROVIDED_DEPENDENCY_OF` —
which place the subject in `relatedSpdxElement`, not `spdxElementId`.
Treating only `DEPENDS_ON` as an edge fabricates a mismatch on every
target that has any scoped dependency; `maven-guice` alone carries 35
such relationships against 28 `DEPENDS_ON`.

### I5

**Catches**: a completeness verdict that contradicts the document it
describes. `complete` is the strongest claim waybill makes about a
graph; if the same document also contains components unreachable from
the subject, the verdict is overclaiming and a consumer who trusts it
will not go looking for the gap.

**When it fires**: the verdict is computed by milestone 158's
graph-completeness pass. Either the pass is not counting a population it
should, or a later pass added components after the verdict was fixed.
Check the ordering before changing the threshold.

### I6

**Catches**: one package appearing under two spellings of "we could not
resolve a version" — absent, empty, `unknown`, `v0.0.0-unknown` — so it
is counted twice and neither entry is matchable against an advisory
feed.

**When it fires**: pick one spelling per ecosystem and make the readers
agree. Note what is *not* a sentinel: `v0.0.0-20260928230214-8a89bd…`
is a legitimate Go pseudo-version, and `0.0.0.0` is a legitimate .NET
version. A substring match on `0.0.0` flags roughly forty innocent
components across the corpus — the check compares against an exact
sentinel set for that reason.

### I7

**Catches**: a component in the document that nothing explains. It is
neither reachable from the subject nor annotated with a reason, so a
consumer cannot tell whether it is a real part of the artifact or a
reader artefact.

**When it fires**: either the component should have an edge and a
resolver missed it, or it genuinely has no edge and needs a
`waybill:orphan-reason`. Milestone 167 defined the reason vocabulary and
milestone 194 anchored several populations; a new unexplained population
is usually a reader that was added after those passes.

**The vocabulary spans every ecosystem since feature 1218.** Until then
`generate/orphan_reason.rs` skipped anything that was not Go or npm, so an
unreachable maven, pypi, bazel, github or generic component could not be
explained even in principle — there was no code to assign. Feature 1218
removed both guards and added `build-toolchain`, `foreign-build-system` and
`unreferenced-lock-node` to C45 (#1214).

**Containment counts as reachability, and nested components are checked,
since spec 1541** (#1593). A component nested in another (CycloneDX
`components[].components[]`, SPDX `CONTAINS`) is reached through its
container, and the check walks nested components as well as top-level
ones. Before, it read only the top level: on a ROCm SDK, 644 libraries
nested in binaries were counted unreachable by the completeness pass and
were invisible to this check, so the two disagreed by exactly that many.

**The answer is the same in every scan since spec 1542** (#1600). Reachability, and with it every orphan marker, is a function of the component set and its relationships, not of their order. A permutation test over 120 component orders pins this. The deduplicator's output is in a total order, and the public corpus's `repeat` input rescans every target and fails on any difference after masking.

**The classifier sees the document's graph since spec 1541.** It used to
root the graph at a placeholder without the operator's `--root-*` override.
With no edge from that root, the root fallback attached every graph-top, so
it counted nearly everything reachable and coded nothing (0 codes against
846 unreachable components on ROCm TheRock's source tree). It now prepares
its graph through `graph_completeness::for_document`, as the three emitters
do. Spec 1541 also adds `test-data-binary` and `unowned-binary` for
components from binary analysis.
Spec 1663 adds `edgeless-lock-pin`: a `stack.yaml.lock` package entry no
declared package reaches. A Stack lock records no dependency edges, so the
pin is almost always a transitive dependency nothing in the scan can name.

**One population deliberately still fails I7**, and its declaration is the
record of it rather than an oversight. It is waybill's own defect, so a
marker on it would assert a property of the scanned repository that is
really a property of waybill, and would close the cell reporting it:

- `maven-guice` (3) — the maven dual-key insert emits both the declared and
  the workspace-resolved coordinate and wires only the resolved one, so an
  older coordinate sits unreferenced beside the version the build uses.
  **#1235.**

A second, `python-flask`'s thirteen `examples/celery/requirements.txt`
components (#1234), was closed by spec 1537: a requirements file's packages
are attached to the project that declares it, and a compiled file's
`# via` lines become the edges between its pins.

So a fresh I7 failure is worth triaging in two directions before reaching
for vocabulary: *is this a class nothing can describe yet*, or *is this an
edge a reader should have written*? Feature 1218's measurements
(`specs/1218-explain-every-orphan/measurements/i7-populations.md`) found the
split was 18 to 16 on a population that had been read as entirely the
first.

**Boundary with I3**: see I3 above. I7's population is the unreachable
one; I3's is reachable-but-only-non-runtime.

### I8

**Catches**: a component whose `version` is absent or empty with nothing
saying why. Two very different situations produce an empty version field
— the component has no version to have (a file, a synthetic resolve
anchor), or waybill looked for one and failed — and the field alone
cannot distinguish them. The first is complete information; the second
is a gap a consumer should act on.

**When it fires**: identify which of the two populations it is. If the
component is inherently versionless, it needs a marker that says so. The
general one is `waybill:version-absence` = `by-construction` (C197,
milestone 1156), meaning there was never a version to find; the narrower
ones are `waybill:component-tier` = `file`, `waybill:closure-role` for a
Nix store path, and for the Haskell reader
`waybill:haskell-version-unresolved-reason`. If resolution was attempted
and failed, the annotation is `waybill:unresolved-reason` (C151,
milestone 236), which exists precisely for that. C197 and C151 are
mutually exclusive on one component: they are the two halves of the
question this invariant asks.

Acceptance of C197 is keyed to the **pinned value**, not to the key's
presence. A value this build does not recognise is not an explanation, so
a later enum member cannot silence a cell on a checker that cannot read
it.

Note that `waybill:component-kind` = `lockfile-resolve` is still **not**
accepted as an explanation, even though it is co-present on exactly the
components C197 now explains. `component-kind` (milestone 1064) names
what KIND of thing a component is and reserves enum extension, so
binding "has no version" to its presence would make every future kind
inherit a promise its name does not make — and a consumer reading only
`component-kind` would still be unable to tell an anchor from a failed
resolution.

The four Pants cells milestone 1156 closed are held by a named-target
positive control rather than by a declaration, because `Pass` and
`NotApplicable` both pass the lane and only the first is what the fix
achieved. A cell going `NotApplicable` is invisible to
`unfalsifiable_invariants` whenever the invariant stays falsifiable on
some other target, which I8 does via `image-postgres16`. The general fix
for that — a committed registry of cells whose `Pass` is load-bearing —
is deferred to its own spec; until it lands, these four are the only
cells protected, and by a test that names them.

**Boundary with I6**: I6's population is components carrying an
unknown-version *sentinel* (`unknown`, `v0.0.0-unknown`, `NOASSERTION`),
and it asks whether one package appears under several spellings of
unknown. I8's population is the narrower absent-or-empty case and it
asks whether the absence is accounted for at all. A sentinel is a
statement on the wire — a poor one, but a statement; an empty field says
nothing. A document can pass either and fail the other.
