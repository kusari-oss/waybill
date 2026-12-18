# Feature Specification: A crate's document holds what its artifact links (#2020, #2052, #2021)

**Feature Branch**: `1976-artifact-contents`
**Created**: 2026-12-18
**Status**: Draft
**Input**: #2020, #2052, #2021. A cargo crate's `--split` document lists every crate its workspace's lockfiles reach, all as runtime, and claims `complete`. A RISC-V firmware ROM's SBOM is 319 crates, where cargo links 39 and the image contains 29.

## Clarifications

### Session 2026-12-18 (specify)

- Q: How does an operator say what a cargo crate is built as? → A: Per crate. A repeatable option names a crate with its target and features: one `cargo build` invocation's worth. It describes that crate in every document the scan writes; other crates keep today's resolution. One configuration per crate per scan; another feature variant of the same crate is another scan.
- Q: What happens when a configuration cannot be applied? → A: A configuration runs cargo's own resolution, offline, even under waybill's `--offline`, because the operator asked for it (#771 skips it otherwise). Cargo's `--offline` alone does not keep rustup off the network: a pinned toolchain or component not installed makes rustup download it. So the run also sets `RUSTUP_AUTO_INSTALL=0` (research R2, measured). If it still cannot run (no `cargo`, a cold registry or git cache, a cargo error), the document records the configuration as not applied, with the reason. Scopes stay as they would be without it, and the scan does not fail.
- Q: What scope do proc-macro crates get? → A: Build. A proc-macro crate, and anything reached only through it, is a build-time dependency: kept in the document and scoped as build, like a `[build-dependencies]` entry. That applies only where evidence says the crate is a proc-macro.

Decided from the issues, not asked:
- **Scoped, not dropped:** crates reached only through dev or build edges, and crates outside a configuration, stay in the document, scoped (#2020, #2021).
- **All lock readers:** #2052's fix covers every lock reader through one mechanism, not cargo alone. It was measured for cargo and npm.

## Context

**Measured** on 2026-12-18 at main `786364723`, cargo 1.98.1.

**The tree:**
- Public `chipsalliance/caliptra-sw`, branch `caliptra-1.x` at `8a529ebc85635c440c617d2bdcf4b31d4f5c8eb7`, cloned with submodules.
- Three cargo lockfiles: the root, `ci-tools/fpga-boss` and `ci-tools/test-matrix`. 70 crates.
- Its builder compiles each firmware image with `cargo build --locked --target riscv32imc-unknown-none-elf --features <image features>,riscv --no-default-features -p <crate>` (`builder/src/lib.rs:202–213`, `builder/src/firmware.rs`).
- The repository's `.cargo/config.toml` sets rustflags for that target but no `build.target`, so the target cannot be read from the tree. Only the operator can say it.

**Ground truth:** `RUSTUP_TOOLCHAIN=1.98.1 cargo tree --locked --offline -p <crate> --target riscv32imc-unknown-none-elf --no-default-features --features riscv,<f>`, with:
- `-e normal`;
- `-e normal,build`;
- `-e normal,no-proc-macro`.

The repository pins Rust 1.95 in `rust-toolchain.toml`; the variable overrides it without an install. Cargo's git checkouts were already cached.

**`--split` today:** 71 sub-documents, of 0 to 328 components (median 65). Every one says `graph-completeness: complete`.

| Crate (features) | In the image (normal, no proc-macro) | Proc-macros and what only they use | Build-only | Cargo components in its document | Not linked but `required` | Linked crates missing |
|---|---|---|---|---|---|---|
| `caliptra-rom` (`cfi`) | 29 | 10 | 28 | 319 | 249 | 0 |
| `caliptra-fmc` (`cfi`) | 28 | 10 | 2 | 319 | 276 | 0 |
| `caliptra-runtime` (`fips_self_test,cfi`) | 41 | 13 | 3 | 318 | 258 | 0 |

The ROM's 10 are:
- 5 proc-macro crates: `caliptra-cfi-derive`, `pastey`, `ufmt-macros`, `zerocopy-derive`, `zeroize_derive`;
- what only they use: `proc-macro2`, `quote`, `syn` 1 and 2, `unicode-ident`.

**Why: three causes.**
1. **#2020, dev and build edges.**
   - **One scope per scan:** the cargo reader gives each lockfile entry one lifecycle scope for the whole scan. An entry is runtime if it lies in the closure of the union of every member's `[dependencies]`.
   - **Milestone 200's shortcut:** a sourceless crate named by any member is runtime.
   - **Edge type follows the target:** an edge takes its type from its target's scope (`scan_fs/mod.rs`, the lifecycle-scope edge pass).
   - **No per-subject scope:** `split::project_for_root` follows every dependency edge from the subject and copies each component with its scan-wide scope.
   - **For caliptra-rom:** its manifest lists the emulator, the hardware model and the test harness, all workspace members, under `[dev-dependencies]`. #2020 counts 153 of the ROM document's crates as reached only through dev edges; that is its figure, not re-run.
2. **#2052, edges merged across lockfiles.**
   - **Mechanism:** spec 1676 resolves each lock entry's dependencies within its own lockfile, but the scan-level deduplication merges one package's entries from several lockfiles into one node, with the union of their edges.
   - **In caliptra-sw:**
     - 16 of the ROM document's components are pinned only by the two `ci-tools/` lockfiles.
     - 9 cargo nodes depend on two versions of one crate, which no single lockfile can pin.
   - **Synthetic trees:** a two-lockfile tree reproduces it for cargo and for npm (`package-lock.json` v3).
3. **#2021, target and features.**
   - **No selection:** nothing selects a target triple or features, so Windows, wasm and Android crates appear in a RISC-V ROM's document.
   - **`cargo metadata` today** (milestone 205) only classifies declared-optional dependencies. It runs with `--offline`, only when waybill itself is online (#771), and fails on a cold registry cache, as it did for both `ci-tools/` workspaces ("no matching package named `libusb1-sys`").

**Format limits.**
- **CycloneDX** scopes components, not edges (#1701). A dev edge to a component that something else uses at runtime cannot be told apart there.
- **SPDX** types each relationship: SPDX 2.3 has `DEV_DEPENDENCY_OF` and `BUILD_DEPENDENCY_OF`, SPDX 3 has relationship scopes.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - A crate's dev and build dependencies are scoped in its own document (Priority: P1)

A firmware team runs `--split` on a Rust workspace and hands one crate's document to a customer. Crates the crate uses only for its tests are development dependencies there. Crates used only to build it are build dependencies. Each edge in SPDX says which manifest section declared it.

**Why this priority**: this is most of the gap. The ROM document's 319 crates are mostly dev-reached, and every one of them reads as shipped.

**Independent Test**: #2020's three synthetic workspaces (A: dev-only everywhere; B: dev here, normal in a sibling; C: a dev-dependency on another member), and caliptra-rom's document, checked against `cargo tree -e normal` and `-e normal,build`.

**Acceptance Scenarios**:

1. **Given** `fw` with `[dev-dependencies] hex` and a sibling `tool` with `[dependencies] hex`, **When** the workspace is split, **Then** `fw`'s document scopes `hex` as development, and `tool`'s scopes it as runtime.
2. **Given** that workspace, **When** it is scanned as a whole, **Then** `hex` is runtime (`tool` ships it), and the SPDX edge `fw → hex` is a dev dependency.
3. **Given** `fw` with a dev-dependency on the member `helper`, which depends on `hex`, **When** the workspace is split, **Then** `helper` and `hex` are development in `fw`'s document.
4. **Given** a workspace in which no member has a `[dependencies]` table, **When** it is scanned, **Then** a `[dev-dependencies]` entry is still a dev dependency.
5. **Given** caliptra-rom, **When** the workspace is split, **Then** every crate cargo links is in its document, and every crate reached only through dev edges is development.

---

### User Story 2 - A project's document follows only its own lockfile (Priority: P1)

A repository holds several projects with their own lockfiles that pin one shared package at one version, each with different versions of that package's dependencies. Each project's document holds only what its own lockfile pins.

**Why this priority**: 16 crates in the ROM's document come from CI tools' lockfiles, and the leak is not cargo-specific.

**Independent Test**: the synthetic two-lockfile trees (cargo and npm) from #2052, and caliptra-rom's document.

**Acceptance Scenarios**:

1. **Given** two cargo projects whose lockfiles pin `shared@1.0.0 → leaf@1.0.0` and `shared@1.0.0 → leaf@1.1.0`, **When** they are split, **Then** each project's document holds only its own lockfile's `leaf`.
2. **Given** the same layout with npm lockfiles, **When** it is split, **Then** the same holds.
3. **Given** that tree scanned as a whole, **When** the document is written, **Then** `shared@1.0.0` may keep both edges, since each is true in one lockfile.
4. **Given** caliptra-rom, **When** the workspace is split, **Then** no component pinned only by another lockfile is in its document.

---

### User Story 3 - An operator says what a crate is built as (Priority: P2)

The firmware team says, per crate, how each image is built: the target triple and the features. The ROM's document then scopes as runtime exactly what the ROM image contains. Everything else the lockfile reaches stays in the document, scoped out.

**Why this priority**: platform and feature selection is the remainder once US1 and US2 are done. It needs operator input, because the tree does not record which target and features a build uses.

**Independent Test**: caliptra-rom, caliptra-fmc and caliptra-runtime, each with its builder's configuration, against `cargo tree -e normal,no-proc-macro` for the same configuration.

**Acceptance Scenarios**:

1. **Given** caliptra-rom configured as `riscv32imc-unknown-none-elf` with `--no-default-features --features riscv,cfi`, **When** the workspace is split, **Then** the ROM document's runtime crates are exactly cargo's 29.
2. **Given** that configuration, **When** the document is read, **Then** the 10 proc-macro crates and what only they use, and the 28 build-only crates, are build-scoped.
3. **Given** that configuration, **When** the document is read, **Then** crates the configuration excludes (other platforms, other features) are in it, scoped out, with a derivation naming the configuration.
4. **Given** configurations for the ROM and the FMC in one scan, **When** the workspace is split, **Then** each applies to its own crate, and the host tools' documents are as without configuration.
5. **Given** a configuration, **When** the scan runs under `--offline` with cargo's caches warm, **Then** the configuration is applied, without network access.

---

### User Story 4 - The document says what its scopes describe (Priority: P3)

A reader of the ROM's document can tell which configuration its scopes describe. They can also tell when an operator's configuration could not be applied, and why.

**Why this priority**: a document whose scopes assume a build configuration must say so, or it overstates what it knows.

**Independent Test**: a configured scan with cargo available; the same scan with `cargo` absent from `PATH`; the same with a cold cache.

**Acceptance Scenarios**:

1. **Given** a configuration that was applied, **When** the document is read, **Then** it records the crate, the target and the features.
2. **Given** a configuration that could not be applied, **When** the document is read, **Then** it records the configuration as not applied, with the reason. Every other part is identical to the same scan without the configuration, and the scan exits as it would without it.

### Edge Cases

- **No configuration:** platforms and features are over-included as today. US1 and US2 apply regardless, and proc-macros are build-scoped where evidence names them.
- **A crate both dev-reached and normal-reached** from one subject is runtime. Build-reached and dev-reached is build.
- **No evidence that a crate is a proc-macro:** cargo's resolution did not run and its manifest is not readable. The crate keeps the scope its edges give it.
- **A configuration naming a crate the scan does not find, or a feature cargo rejects:** recorded as not applied, with cargo's reason; the scan goes on.
- **One crate name in two workspaces** (a repository can hold several; caliptra-sw has four): a configuration applies to every crate of that name, and the record lists each one it applied to.
- **Target-specific member tables** (`[target.'cfg(..)'.dev-dependencies]`, `[target.'cfg(..)'.build-dependencies]`) declare dev and build edges like their plain tables.
- **Renamed dependencies** (`foo = { package = "bar" }`) are typed by their declaring section under the package's real name.
- **Dev-dependencies of registry crates:** cargo resolves dev-dependencies only for workspace members, so a registry crate's own dev-dependencies are never in a lockfile and never in a document.
- **CycloneDX:** a component's scope is per document. A whole-repository document cannot mark the edge `fw → hex` as dev while `hex` stays runtime; SPDX can.
- **The whole-repository document:** its subject reaches every member, so a member's dev-only dependency that another member uses normally stays runtime there. Only its edge is typed.
- **One pair declared with two kinds by members in two lockfiles** (normal in one, dev in the other) gives two edges for one pair. SPDX keeps `DEPENDS_ON`, which is right: one member ships it.
- **Image scans and binaries:** cargo-auditable data in binaries records no sections. Image scans are unchanged.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Every dependency edge from a cargo workspace member MUST be typed by the manifest section that declares it: normal, build or dev, including target-specific tables. The type is the same in every document that holds the edge.
- **FR-002**: Below a member, an edge MUST be typed build where cargo's resolution records it as a build dependency. Where no resolution ran, it keeps today's type.
- **FR-003**: In each document, a component's scope MUST follow from how that document's subject reaches it:
  - runtime if reached through runtime edges alone;
  - otherwise build if reached through a build edge or a proc-macro crate;
  - otherwise development.

  This replaces the scan-wide union and milestone 200's shortcut for scope decisions within a document. The whole-repository document's subject keeps reaching every member.
- **FR-004**: Crates reached only through dev or build edges, and crates outside a configuration, MUST stay in the document, scoped, not removed. Existing operator filters (`--tier`, the scope exclusions) keep working on those scopes.
- **FR-005**: A project's `--split` document, its reachability and its scope propagation MUST follow only the edges the project's own lockfile records, for every lock reader. Orphan reasons need nothing new: they are computed once per scan, and a projected component is reached by construction. The whole-repository document MAY keep the union of a merged node's edges.
- **FR-006**: An operator MUST be able to give, per crate and repeatably, a target triple, features, `--no-default-features` and `--all-features`. A configuration describes the crate's own build, so it applies wherever the crate is a document's starting point: its own `--split` document, and the whole document's walk from it. Where another crate depends on it, the dependent's build decides its features and target, and the crate's edges are followed unconfigured (research R5).
- **FR-007**: A configuration MUST be applied through cargo's own resolution for that crate, target and features, run offline, even when waybill runs with `--offline`. No network access is added.
- **FR-008**: Crates a configured crate's lockfile reaches, but its configured resolution excludes, MUST be scoped out, with a derivation naming the configuration.
- **FR-009**: The document MUST record each configuration given:
  - the crate or crates it applied to;
  - the target and features;
  - whether it was applied, and if not, why: cargo absent, cache incomplete, crate not found, or cargo's error.
- **FR-010**: A configuration that cannot be applied MUST leave every other part of the document as it would be without the configuration. The scan MUST NOT fail because of it.
- **FR-011**: A crate MUST be build-scoped as a proc-macro only where evidence says it is one: cargo's metadata, or an in-tree manifest (a workspace member or a path crate). Manifests in the host's registry cache are not read (research R4). Anything reached only through such crates MUST be build-scoped too.
- **FR-012**: Without a configuration, platform and feature selection MUST stay as today (everything the lockfile pins).
- **FR-013**: Documents MUST change only as predicted before regeneration, verified by a masked diff with controls.

### Key Entities

- **Declared edge kind:** normal, build or dev, from the member manifest section (or, below a member, from cargo's resolution) that declares the edge.
- **Build configuration:** a crate name with a target triple and feature selection, as given by the operator, plus whether it was applied and why not.
- **Lockfile context:** the lockfile an edge was resolved in. A projection follows the subject's own lockfile's edges.
- **Subject-relative scope:** a component's scope as reached from one document's subject: runtime, build, development, or scoped out by a configuration.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With its builder's configuration, caliptra-rom's document has exactly cargo's 29 image crates as runtime, its 10 proc-macro crates and its 28 build-only crates as build, 0 linked crates missing, and 0 crates pinned only by another lockfile (today: 319 runtime-or-unscoped).
- **SC-002**: The same holds for caliptra-fmc (28 runtime, 10 + 2 build) and caliptra-runtime (41 runtime, 13 + 3 build).
- **SC-003**: Without a configuration, a crate in caliptra-rom's document that the lockfile's graph reaches from the ROM only through dev edges is development, and one reached only through build edges or proc-macros is build. Measured at implement (`measurements/after.md`): 123 of the 153 crates cargo reaches only through dev edges for the ROM's build are development.
  - **Why not all 153 (corrected at implement):** the lockfile records the whole workspace's resolution with every member's features unified. So 11 crates cargo reaches only through dev edges have a normal path in the lockfile's graph, 9 of them through feature unification (`cargo metadata`'s unified reach, measured), and stay runtime.
  - **What removes them:** cargo's per-crate resolution, which is what a configuration applies.
- **SC-004**: #2020's cases A, B and C, the empty-`[dependencies]` case, and #2052's cargo and npm trees each give the scopes and edges their acceptance scenarios state.
- **SC-005**: A configured scan with `cargo` absent, and one with a cold cache, each record the configuration as not applied. Each document is otherwise identical to its scan without the configuration.
- **SC-006**: A configured scan under `--offline` with warm caches applies the configuration and makes no network request.
- **SC-007**: Every committed document and corpus golden is unchanged except as predicted, verified by a masked diff with controls.

## Assumptions

- **Ground truth** is cargo's own resolution (`cargo tree` / `cargo metadata`) for the same crate, target and features. The builder's command line (`builder/src/lib.rs`) defines caliptra's configurations.
- **What a lockfile records:** a lockfile records, for each package, every dependency cargo resolved, with no section or platform. Member manifests give sections for direct edges; cargo's resolution gives kinds and platforms below members. Where neither is available, edges keep today's type.
- **The cost of resolution:** cargo's resolution needs `cargo` on `PATH` and its registry and git caches warm. That is the common case on a developer's or a CI build's host, and not in a fresh container. Its cost is #771's; it is paid only when a configuration is given, or online, as today.
- **Variants:** one configuration per crate per scan. Another feature variant (the ROM with UART) is another scan.
- **Out of scope:** the whole-repository document's subject, licences and file ownership (#2053, #2050, #2023, #2015, #2016, #2051: the next batch); building or running anything a crate produces; Go, npm or other ecosystems' dev scoping beyond #2052's lockfile context.
- **Constraints:**
  - zero new Cargo dependencies;
  - synthetic `waybill-fixture-*` names in new fixtures, with caliptra-sw measured only from a local clone;
  - documents change only as predicted, verified by a masked diff with controls;
  - corpus goldens only through `public-corpus.yml` `regen_goldens`, then a final read-only run with the PR;
  - a scan still writes nothing into its tree (spec 1975).
- **Iteration:**
  - a build-time subset per step, the gate as the only full suite;
  - the PR opened with the corpus dispatch ("Closes #2020, #2052, #2021");
  - mutations on the decision points only after the PR opens: the per-section edge type, per-subject scope, per-lockfile edge following, the configuration's selection, the not-applied path, and proc-macro scoping.
