# Research: A crate's document holds what its artifact links

Measured at plan on 2026-12-18, main `786364723`, cargo 1.98.1, rustup 1.29.3. Probes are in `measurements/`; caliptra-sw figures are in `measurements/caliptra.md`.

## R0 — The defects reproduce on main

**#2020** (synthetic workspaces, `--offline`, recorded in `measurements/cases2020.md`):

| Case | Edges and scopes today |
|---|---|
| A: `fw` `[dependencies] cfgif`, `[dev-dependencies] hex` | `hex DEV_DEPENDENCY_OF fw`, `hex` `excluded`: correct |
| B: A plus `tool` `[dependencies] hex` | `fw DEPENDS_ON hex`; `fw`'s split document has `hex` unscoped |
| C: `fw` `[dev-dependencies] helper` (a member), `helper` `[dependencies] hex` | `fw DEPENDS_ON helper`; `helper` and `hex` unscoped in `fw`'s split document |
| D: `fw` with only `[dev-dependencies] hex` | `fw DEPENDS_ON hex`, `hex` unscoped |

**#2052:** two cargo lockfiles pinning `shared@1.0.0 → leaf@1.0.0` and `→ leaf@1.1.0` give `shared` both edges in CycloneDX and SPDX, and each project's split document holds both leaves. Two `package-lock.json` (v3) files give the same.

**caliptra-rom** (`measurements/caliptra.md`): its split document holds 318 cargo crates besides itself, classified by the first of cargo's edge sets that reaches them:

| | Crates |
|---|---|
| image | 28 |
| proc-macro | 10 |
| build | 28 |
| dev | 153 |
| other targets | 10 |
| other features or not from the ROM | 73 |
| only another lockfile | 16 |

All but 3 are `required`.

## R1 — One crate's resolution comes from `cargo tree -p`, not `cargo metadata`

**Decision:** a configuration is applied by running `cargo tree -p <crate> --locked --offline --prefix none --format '{p}'` with the configuration's `--target`/`--features`/`--no-default-features`/`--all-features`. It runs four times, with edge sets `normal,no-proc-macro`, `normal`, `normal,build` and `normal,build,dev`, in the crate's workspace directory. The four sets give, by difference:
- the image (runtime);
- proc-macro-only (build);
- build-only (build);
- dev-only (development).

Everything else the document reaches from the crate is outside the configuration.

**Rationale:**
- **Feature unification:** `cargo metadata` resolves every workspace member together. With the ROM's target and features (`--features caliptra-rom/riscv,caliptra-rom/cfi`) its normal `dep_kinds` reach 51 crates from the ROM, where `cargo tree -p caliptra-rom` reaches 39 (12 extra, 0 missing), because features other members enable unify.
- **`cargo metadata` takes no `-p`.** `cargo tree -p` is cargo's own per-package answer, and it is the ground truth the success criteria use.
- **Cost:** each invocation took 0.16–0.41 s on caliptra-sw.

**Alternatives considered:**
- `cargo metadata --filter-platform` (rejected: unified features, measured).
- `cargo build --unit-graph` (nightly-only).
- Re-implementing cargo's feature resolver from cached manifests (large, and it would be a second resolver to keep correct).

## R2 — A configuration never reaches the network: `RUSTUP_AUTO_INSTALL=0`

**Decision:** every configuration run sets `RUSTUP_AUTO_INSTALL=0` and passes cargo's `--offline --locked`, online or offline alike.
- **Missing pinned toolchain:** cargo's error is recorded as `toolchain-not-installed`.
- **Cold cache:** a dependency missing from the cache ("failed to download … --offline was specified") is recorded as `cache-incomplete`.

**Rationale:** #771's skip under `--offline` exists because rustup, not cargo, reaches the network. `measurements/rustup_probe.sh` (rustup 1.29.3, download server at a closed port):

| `rust-toolchain.toml` pins | default | `RUSTUP_AUTO_INSTALL=0` |
|---|---|---|
| an installed toolchain | runs | runs |
| a toolchain not installed | network, fails | fails at once, "not installed" |
| a target or component not installed | network, fails | runs, no network |

- **The spec's assumption was wrong.** It said "cargo's `--offline` never touches the network" (clarification 2). That is true of cargo and not of rustup, and the variable closes the gap.
- **Determinism:** a configuration that installs nothing and fetches nothing gives the same answer on every run of one host.

**The scanner's own environment** (found by macOS CI at implement): compile flags and a default target in waybill's environment are not the project's build. With `RUSTFLAGS=-C split-debuginfo=unpacked` (set by the macOS CI jobs), rustc refused the RISC-V target, and the configuration came back `cargo-failed`; reproduced locally. The runs therefore remove `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS`, `CARGO_BUILD_TARGET` and every `CARGO_TARGET_<triple>_RUSTFLAGS`. The project's own `.cargo/config.toml` still applies: caliptra-sw's sets RISC-V target features.

**Alternatives considered:**
- Letting rustup install the pinned toolchain online (rejected: a scan would install software, and documents would depend on download success).
- Overriding the pin with `RUSTUP_TOOLCHAIN=<default>` (rejected: it resolves with a toolchain the project does not use, silently).

## R3 — Matching cargo's lines to components

**Decision:** a `cargo tree` line `name vX.Y.Z[ (proc-macro)][ (<source>)][ (*)]` is matched to the document's `pkg:cargo` component by name and version. If two components share both, the source decides: no suffix means a registry crate, `(<path>)` a path crate, `(<url>?rev=…#…)` a git crate, matched against the package URL's `vcs_url` qualifier (spec 1971).

**Notes:**
- **Versions are compared decoded.** A `+build` version is percent-encoded in the package URL (`openssl-src@300.6.0%2B3.6.2`); the first run of `measurements/classify.py` missed three crates for that reason.
- **Collisions:** caliptra-sw's three lockfiles pin no `name@version` twice.
- **No match:** a cargo line that matches no component is counted in the configuration's record as `unmatched`, not invented as a component.

## R4 — Edge kinds without a configuration

**Today** (code map, main `786364723`):
- **The member list mixes kinds.** A `Cargo.lock` member's `dependencies` list mixes normal, dev and build dependencies, and the reader unions every manifest's sections into one `WorkspaceSections` (`cargo.rs:2218–2223`): nothing is kept per member.
- **No edge carries a kind.** Every edge is emitted `DependsOn` (`scan_fs/mod.rs:1412–1420`) and typed later from its target's scope by `apply_lifecycle_scope_to_edges` (`scan_fs/mod.rs:2200–2296`), which runs as `pass:lifecycle-scope-edges` (`component_passes.rs:226`).
- **That pass runs before `pass:deduplicate`.** It collects target scopes into a `HashMap` over per-lockfile duplicates, so the last duplicate's scope wins.

**Decision.**
- **The reader keeps each member's sections** (normal, build, dev, including `[target.<cfg>.*]` tables and `package = …` renames).
- **Member entries record their dependencies' kinds** in an internal annotation, `waybill:cargo-dependency-kinds` (dep string → `build` | `dev`; normal is the default and is not listed).
- **Emission types the edge:** the edge loop in `scan_fs/mod.rs` creates `BuildDependsOn`/`DevDependsOn` from that annotation, and `pass:lifecycle-scope-edges` leaves typed edges alone, as it already does.
- **A dependency in two sections** takes the stronger kind, normal > build > dev.
- **Below members:**
  - an edge is `BuildDependsOn` where m205's `cargo metadata` (already run on online scans) records only `dep_kinds` `build` for that pair;
  - a crate is a proc-macro where `packages[].targets[].kind` contains `proc-macro`, or where an in-tree manifest (a member or a path crate) says `[lib] proc-macro = true`. The crate is marked with an internal annotation, `waybill:cargo-proc-macro`.
  - m205's parser reads neither field today (`activated_packages_from_metadata`, `cargo.rs:357–395`).

**Rationale:**
- Member manifests give the direct edges' sections.
- `cargo metadata`'s unified features do not matter for edge kinds: the lockfile is workspace-unified too.
- Registry crates' manifests in `$CARGO_HOME/registry/src` are not read: documents would then depend on the host's cache (#2023's concern). `cargo metadata` already does, and only where m205 runs today.
- **Internal annotations, not new fields:** `PackageDbEntry` and `Relationship` have many construction sites. The precedent is npm's `waybill:peer-edge-targets` (C101), consumed at emission. Both new keys are `KeyKind::Internal` (spec 1955) and never reach a document.

**Alternatives considered:** typing every lock edge from cached registry manifests (rejected: host-dependent).

## R5 — Scope is derived per document from where its walk starts

**Today:**
- **The reader's closure walks members' entries without kinds.** The reader's runtime set is the closure of the union of members' `[dependencies]`, walked over untyped lockfile edges (`cargo_bfs_closure`, `cargo.rs:1884–1928`). Members' lockfile entries list their dev dependencies too, so a member that another member depends on normally brings its dev dependencies into the runtime set.
  - **Unverified:** the code map inferred this; T002 checks it against the committed documents and caliptra-sw.
- **Milestone 200's shortcut** makes every member runtime.
- **No classification without `[dependencies]`:** if no member has a `[dependencies]` table, nothing is classified (`if !prod_set.is_empty()`).
- **`--split` recomputes only graph completeness and root selection**; scopes, C62, `build_inclusion` and edge types are copied from the whole scan (`split.rs:555–647`, `emit_groups`).

**Decision:** one function, `cargo_scope::derive`, computes `pkg:cargo` scopes from a set of starting points (roots), over typed edges, with the lockfile context of R6 and the applied configurations of R1:
- **Phase A:** what is reached from a root through normal edges alone is Runtime. An edge into a proc-macro crate counts as a build edge.
- **Phase B:** for each non-runtime kind, strongest first (Build > Development, spec 1269's order), what the kind's edges reach and Phase A did not takes that kind. What only proc-macro edges reach is Build with C62 `proc-macro`.
- **A configured crate that is itself a root** is expanded by its cargo sets (R1) instead of its edges: image Runtime, proc-macro and build Build, dev Development.

It is called in two places:
1. **The whole document:** a new component pass, `pass:cargo-scopes`, immediately before `pass:lifecycle-scope-edges`. Its roots are every cargo workspace member, since the whole document's subject reaches every member through `root_main_modules`. It replaces the reader's Runtime/Build/Development on every `pkg:cargo` component it reaches. It leaves a reader's `Optional` (milestone 179) in place where the derived scope is Runtime, and leaves components it does not reach as the reader set them.
2. **Each `--split` document:** in `project_for_root`, with the subject as the only root. It rewrites the projected `pkg:cargo` components' scope, their C62 `proc-macro`, and C60/C61 for the configuration.

**A configuration describes the crate's own build.**
- It applies where the crate is a root: its own `--split` document, and the whole document's walk from it.
- Where another crate depends on it, that crate's build decides its features and target, so the crate's edges are followed unconfigured. The spec's FR-006 says "every document the scan writes"; T001 rewords it.

**Rationale:**
- One rule for both documents keeps them from drifting.
- The whole document's derived scopes equal today's reader scopes except the three #2020 defects: the dev-dependency leak through members' entries, milestone 200's shortcut for non-members, and the empty-`[dependencies]` case. Proc-macros are the fourth change. T002 predicts and T024 checks.

**Alternatives considered:**
- Patching scopes only in `project_for_root` (rejected: the whole document keeps the closure leak).
- Rewriting the reader's `prod_set` closure to be kind-aware (rejected: a second copy of the walk the split needs anyway).

## R6 — Edges already carry the lockfile they came from

**Today:** every edge emitted from an entry's dependency names records the declaring entry's `source_path` as `provenance.source` (`scan_fs/mod.rs:1412–1420`, data type `package-database-depends`). For a lock entry that is its lockfile. Nothing reads it after emission. `pass:deduplicate` merges same-PURL components and leaves relationships alone, so a merged node carries both lockfiles' edges.

**Decision:** the walks that start from a subject carry a lockfile context:
- `project_for_root`'s BFS;
- R5's derivation (both of its uses).

The rules:
- **Entering** a node through an edge whose `provenance.source` is a lockfile (`lock_scope::is_lockfile`) sets the context to that lockfile.
- **Leaving** a node is allowed when the edge has no lockfile, or the same lockfile as the context.
- **Reaching a main module** resets the context. Its own lockfile is `LockScopes::of` for its source path.
- **The start** is the root's own lockfile, or none: no context means everything is followed, as today.

**The whole-repository document** keeps the union for its emitted edges, its reachability and its orphan reasons (FR-005's MAY): every lockfile's own project is reached there anyway.

**Rationale:**
- It is exact for every lock reader at once (cargo and npm measured) and adds no field.
- A pass that adds an edge without a lockfile provenance makes it followable from any context, which is today's behaviour.

## R7 — How "outside the configuration" and proc-macros are written

**Decision.**
- **Outside the configuration:** a cargo component the configured walk does not reach, but the same walk without the configuration does, is marked `BuildInclusion::NotNeeded` with C61 `waybill:build-inclusion-derivation = cargo-configuration` (a new value on an open enum).
  - That emits CycloneDX `scope: excluded`, plus C60 in all three formats, as Go's `go-mod-why` verdict does.
  - Its lifecycle scope is left as derived without the configuration.
  - `apply_lifecycle_scope_to_edges` pass 2, which types edges into `NotNeeded` targets as `TestDependsOn` for Go, is limited to the `go-mod-why` derivation. A crate the configuration leaves out is not a test dependency.
- **Proc-macros:** a proc-macro, and what only proc-macros reach, takes Build with C62 `waybill:lifecycle-scope-derivation = proc-macro` (a new value; C62 is an open enum).
- **Other derived cargo scopes** carry no C62, as cargo's reader-assigned scopes never did. That keeps the whole document byte-identical where nothing else changed.

**Rationale:**
- C60/C61's meaning is "the build does not include this", which is what a configuration proves.
- A new lifecycle-scope variant would need a value in every format's enum, and SPDX 3's `LifecycleScopeType` has none for it (C60's native audit).

**Parity:**
- **B2's CycloneDX extractor** takes an edge's kind from its target's scope (`parity/extractors/cdx.rs:383–386`). A declared dev edge to a runtime target (#2020 case B) cannot be expressed in CycloneDX (#1701), so B2 compares the edges both formats can state.
- **Emitter deduplication:** SPDX 2.3 drops a typed `*_OF` when the same pair also has `DEPENDS_ON` (`relationships.rs:565+`), and SPDX 3 groups the same way. A pair has one edge from one member, so this does not hide a declared kind (R4: one edge per pair, strongest kind).
- T013 adjusts the B2 extractor with a control.

## R8 — The record of configurations

**Decision:** a new document-scope row, C338 `waybill:cargo-build-configurations`, a `DocumentFact`. Its value is an array, one object per configuration given, in command-line order:
- **What was given:** the package, target, features (sorted), `no-default-features` and `all-features`.
- **The outcome:** `results`, one per matching crate, with the crate's package URL, `status` (`applied` | `not-applied`), and for `not-applied` a closed `reason`:
  - `cargo-not-found`
  - `toolchain-not-installed`
  - `cache-incomplete`
  - `package-not-found`
  - `timed-out`
  - `cargo-failed`
- **Matching:** a configuration matching no crate has `results: []` and `reason: package-not-found` at top level.
- **Logging:** cargo's own stderr is logged at WARN, never written into the document, since it holds host paths.

It is present only when a configuration was given.

**Rationale:** FR-009, and Principle X: a reader can tell which configuration the scopes describe.

## R9 — The option

**Decision:** `sbom scan --cargo-build-args '<ARGS>'`, repeatable, no environment variable. `<ARGS>` is cargo's own build arguments for one package, split on whitespace:
- `-p`/`--package <name>`: exactly once;
- `--target <triple>`: at most once, never `all`;
- `-F`/`--features <list>`: repeatable, comma-separated, `=` forms accepted;
- `--no-default-features` and `--all-features`.

Anything else is refused by the parser before the scan starts (exit 2), naming the argument.

**Rationale:**
- An operator copies the arguments from their build command: the caliptra builder's command is `cargo build … --target riscv32imc-unknown-none-elf --features cfi,riscv --no-default-features -p caliptra-rom`.
- A crate built for two targets is two artifacts, hence two scans (clarification 1).

**Alternatives considered:**
- per-key flags (`--cargo-target crate=…`, `--cargo-features crate=…`), rejected: four repeatable flags to correlate;
- a configuration file, rejected for now: nothing else in the scan is configured that way.

## R10 — Predicting the document changes

**Decision.** T002 writes `measurements/predict.py`. It reads each committed fixture's member manifests and each committed document, and lists the predicted changes:
- (a) SPDX edges from a member whose declared section differs from the edge type today;
- (b) proc-macro targets where an in-tree manifest says so;
- (c) every `--split` sub-document's cargo scopes;
- (d) edges and components that follow from #2052 in split documents.

`measurements/check.py` (spec 1973's, with controls) masks exactly those and fails on anything else.

**Corpus:** the corpus scans run `--offline` (no `cargo metadata`), so only (a) and in-tree proc-macros can change there. ripgrep is the one cargo corpus target.
