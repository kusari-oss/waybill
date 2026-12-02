# Implementation Plan: The project's GHC without the closure, from Nix evaluation and from the Stack snapshot

**Branch**: `1678-compiler-without-closure` | **Date**: 2026-12-01 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1678-compiler-without-closure/spec.md`. Refs #1789, #1790, #1707.

## Summary

Today a project compiler exists only as `ResolveOptions::compilers`, built from the derivation closure (`scan_cmd.rs:4820`). This plan adds a `ProjectCompiler` that has three sources (closure, Stack, Nix evaluation), a precedence, and a reason when no source applies. Under `--nix-closure` the closure stays the only source, so closure documents do not change byte-for-byte (FR-010).

**Nix (#1789).**
- The `--nix-eval` expression (`eval/invoke.rs:335`) also returns `ghc.version` for the package set the flake names: `haskellPackages`, or the one literal `haskell.packages.<name>`. It also tests whether that set exists at the pinned revision.
- `enrich` uses the result where it uses `opts.compilers` today (`mod.rs:1117`). The boot set narrows to that release, and boot libraries take the table version through `apply_compiler_version`. Their tier is set to `source`.
- Spec 1650's `retier` lifts only `design`, so these stay `source`. Closure-sourced boot libraries keep `design` and are lifted to `build` exactly as before.

**Stack (#1790).** A new pass, `haskell::stack_compiler`, runs before `enrich`. For each `stack.yaml` that a `stack.yaml.lock` sits beside, it takes the compiler from, in order:
1. the `compiler:` key;
2. a compiler-only `resolver:`/`snapshot:`;
3. a local custom-snapshot file's `compiler:`;
4. the locked remote snapshot's `resolver.compiler`. The file is retrieved over https, accepted only if its sha256 and size match the lock, and cached by sha256.

The compiler versions the boot libraries the lock governs. The pass also corrects the reader's C151 text (FR-009) and gives boot libraries left versionless C170 `compiler-supplied`.

**Provenance (FR-008).** C219 is extended rather than replaced:
- A non-closure document carries `source` and, when no compiler was established, `reason`.
- A closure document's C219 is unchanged; a missing `source` means closure.

## Technical Context

- **Language/version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
- **Primary dependencies**: existing only.
  - `reqwest` (blocking, `rustls-tls`) through the m926 retrieval pattern (`haskell_packages/fetch.rs`).
  - `serde_yaml` for `stack.yaml`, the lock and the snapshot; `sha2` and `data-encoding` for the digest.
  - `serde_json` for C219, and `tracing`.
  - `waybill_common::types::hash::ContentHash` for the snapshot sha256 (Principle IV).
  - **Zero new Cargo dependencies** (FR-012).
- **Storage**: a per-sha256 snapshot cache at `~/.cache/waybill/stack-snapshots/<sha256>.yaml`, overridable by `WAYBILL_STACK_SNAPSHOT_CACHE`, the same pattern as `WAYBILL_NIXPKGS_CACHE`. The content is immutable, so it has no TTL.
- **Testing**:
  - `cargo nextest` with synthetic `waybill-fixture-*` fixtures.
  - The eval path uses a stub `nix` (the spec 1034 tier's `Evaluator` trait for unit tests; a PATH stub for the integration tests).
  - The Stack path uses a `SnapshotSource` trait stub for retrieval, verification and cache rules, and a pre-seeded `WAYBILL_STACK_SNAPSHOT_CACHE` for the integration tests. A local HTTP server cannot be used, because retrieval is https-only (R6).
  - Parity through `common::parity::assert_parity`. Mutation runs on every compiler source (SC-005).
  - Corpus goldens are regenerated only through the `public-corpus.yml` dispatch.
- **Target platform**: Linux, macOS and Windows hosts. Retrieving the Stack snapshot is host-independent. The table's platform rows (`Win32`) use the eval system for Nix and the host's Nix-style system double for Stack (R7).
- **Project type**: CLI (`waybill sbom scan`).
- **Performance**:
  - The Nix path adds one attribute (two, with a named set) to an evaluation the tier already runs. That evaluation measured 0.49–0.73 s warm (spec Context; cold is measured in US1).
  - The Stack path makes one HTTPS GET per distinct locked snapshot per cache miss (lts-19.21 is 619,391 bytes) and none afterwards.
- **Constraints**:
  - `--offline` makes no request: a cache hit is used, and a miss gives the `offline` reason.
  - `--nix-eval` still never evaluates repository code (FR-005).
  - Closure goldens are byte-identical (FR-010).
- **Scale**: one compiler per Stack project and one per scan from evaluation. The 966 table covers 36 releases, 9.0.1–9.14.1.

## Constitution Check

| Principle | Check | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency. Retrieval reuses `reqwest`/`rustls`. | Pass |
| III. Fail closed (scan mode → X) | A release is never guessed: nothing is inferred from a set's name (FR-006), only a sha256-verified snapshot is read, and with no evaluation there is no release. Each case leaves today's versionless output plus a reason. | Pass |
| IV. Type-driven | The snapshot digest is `ContentHash` (SHA-256), and the release is the existing `GhcRelease`. `CompilerSource` and `NoCompilerReason` are closed enums with `as_str`, not strings. No `.unwrap()` in production. | Pass |
| V. Specification compliance | No new catalog row. C219's value gains two optional keys, and C218 and C170 are reused. Principle V audit: C219's audit (`specs/966-ghc-boot-versions/research.md` R6) covers the record, and nothing native says which compiler a build used or why none is known. Parity: C219 is document-scope `SymmetricEqual`. | Pass |
| VII. Test isolation | No privileges. Cache env vars go through `EnvGuard`. There is no live network in tests: a `SnapshotSource` stub, a stub `nix` and a seeded cache. | Pass |
| VIII. Completeness | This is the feature: boot libraries that were versionless gain the versions their compiler ships. | Pass |
| IX. Accuracy | The table's versions are stock-release ones. C219 says so (`table` is the stock data), and a non-stock set establishes nothing (FR-006). Packages that leave the boot set take the package set's version, the same rule as non-boot packages. | Pass |
| X. Transparency | Every non-establishment has a closed-enum reason in C219. Per-component C218, C170 and C151 say where a version came from or why it is absent. | Pass |
| XII. External data | A snapshot is retrieved only from the URL the scanned lock records, https only, sha256- and size-verified, and never executed. It is cached by digest and refused under `--offline`; a failure degrades with a reason. Provenance is recorded in C219 `source`. | Pass |
| Measure first (CLAUDE.md) | The lock's sha256 is the snapshot file's raw-bytes digest: measured 2026-12-01 on the `hpack-lootbox` corpus lock, digest and size matched (R4). The eval cost was measured warm (spec). US1's probe measures the rest before any behaviour changes (FR-001). | Pass |

No violations. **Post-design re-check:** unchanged. The design adds no row, no flag and no dependency. One flag's help text widens: `--nixpkgs-timeout-secs` now also bounds the snapshot retrieval (R6).

## Project Structure

### Documentation (this feature)

```text
specs/1678-compiler-without-closure/
├── spec.md, plan.md, research.md, data-model.md, quickstart.md
├── contracts/
│   ├── c219-project-compiler.md      # the extended C219 value, both shapes
│   ├── stack-snapshot-retrieval.md   # what is fetched, verified, cached, refused
│   └── reasons.md                    # C151 / C170 / C219 reason texts
├── checklists/requirements.md
└── measurements/                     # US1 (FR-001), before any behaviour change
    ├── consumers.md                  # every project-compiler consumer, file:line
    ├── probe.py                      # python3 -I -B; per-golden counts + sha256s
    ├── probe-before.md               # its output on main
    ├── eval-cost.md                  # N≥3, warm and cold
    ├── stack-rules.md                # compiler key, compiler-only resolver, custom snapshot, stack*.yaml
    └── after.md                      # written at implement time: predicted vs regenerated
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/nix/haskell_packages/
    project_compiler.rs     # NEW: ProjectCompiler, CompilerSource, NoCompilerReason, C219 non-closure value
    mod.rs                  # enrich: project compiler from opts.compilers OR the eval outcome; tier `source` off-closure
    closure_compilers.rs    # document_value unchanged; shares GhcRelease parsing
waybill-cli/src/scan_fs/package_db/nix/eval/
    invoke.rs               # versions_expr gains the compiler query; package-set names validated by is_safe_attribute_name
    mod.rs, result.rs       # Evaluator::evaluate_versions returns versions + set compilers
waybill-cli/src/scan_fs/package_db/haskell.rs
                            # FR-009 reason text when a lock governs; StackSnapshot keeps url/size; pub(crate) view of locks
waybill-cli/src/scan_fs/package_db/haskell/stack_compiler.rs
                            # NEW: the Stack source, retrieval + cache, versioning the governed boot libraries
waybill-cli/src/cli/scan_cmd.rs
                            # order: closure_compilers → stack_compiler → enrich; C219 for non-closure documents
waybill-cli/src/cli/args (scan)  # --nixpkgs-timeout-secs help text
waybill-cli/tests/haskell_compiler_without_closure.rs
                            # NEW: US2/US3 fixtures, all three formats, parity
waybill-cli/tests/corpus_harness_195/cache.rs
                            # hydrate locked Stack snapshots into the corpus-owned cache (verify sha256)
docs/reference/sbom-format-mapping.md   # C219 (source, reason), C218 (tier off-closure), C170, C151 strings
CHANGELOG.md                            # [Unreleased]
```

**Structure decision.**
- `ProjectCompiler` sits beside `ClosureCompilers` and the boot table, because every consumer of a release is in `haskell_packages`.
- The Stack source sits with the Haskell reader, because it reads that reader's lock and `stack.yaml` structures. It runs as a scan pass from `scan_cmd`, not inside the reader, because the reader makes no network calls.

## Phases

- **Phase 0, research**: `research.md` R1–R10. Every NEEDS CLARIFICATION is resolved; none remain.
- **Phase 1, design**: `data-model.md`, `contracts/`, `quickstart.md`, and the agent context update.
- **Phase 2, tasks** (`/speckit-tasks`, not run here). The expected order:
  1. US1 measurement, committed and gated by FR-001.
  2. The foundational `ProjectCompiler`.
  3. US2 (eval).
  4. US3 (Stack).
  5. Corpus hydration and the golden dispatch, with every change checked against `probe-before.md`.
  6. The catalog docs.

## Complexity Tracking

No constitution violations to justify.
