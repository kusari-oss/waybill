# Implementation Plan: Cargo crates not from crates.io are not crates.io packages (#2013)

**Branch**: `1971-cargo-source-identity` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1971-cargo-source-identity/spec.md`

## Summary

A crate's recorded source decides its identity and which registry facts it may carry.

- **Lockfile reader:**
  - classifies each `source` once (`LockSource`, research R1);
  - gives git crates `vcs_url` (`git+<url>@<commit>`, built with the closure tier's `VcsSource` and `Purl::from_parts`, R2);
  - gives alternate-registry crates `repository_url` (R3);
  - resolves dependency strings that name a source to the exact URL of that source's package (R8).
- **cargo-auditable binary path:** maps upstream's `crates.io` to the bare URL and every other value to `?source=<value>` (R7).
- **One predicate,** `from_crates_io(purl, source_type)`, gates every crates.io fact (R5):
  - the `distribution` and `website` references;
  - supplier `crates.io`;
  - deps.dev licences, references and graph;
  - ClearlyDefined;
  - registry-cache authors.
- **A crate it rejects** is never sent to deps.dev, and when deps.dev ran online it carries C191 `not-queried:source-not-indexed` (R6).
- **A git crate's `vcs` reference** is derived from its URL's `vcs_url` (R4).

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `packageurl`, through `waybill_common::types::purl` (new accessor `Purl::qualifier`);
- the closure tier's `VcsSource`;
- `identifiers::sanitize`;
- `toml`, `serde_json`, `tracing`.

Dev: the existing wiremock deps.dev mock, and the synthetic `.dep-v0` ELF writer.

**Zero new Cargo dependencies.**
**Storage**: none; in process per scan.
**Testing**: `cargo nextest`, a build-time subset per step, the gate as the only full suite. New suite `tests/cargo_source_identity.rs` with synthetic `waybill-fixture-*` lockfiles and binaries.
**Target Platform**: all of waybill's.
**Project Type**: CLI and its output documents.
**Performance Goals**: fewer deps.dev requests, none more. caliptra-sw is predicted to fall from 730 to 642 (R11). The rest is in-memory classification, unmeasurable against a scan.
**Constraints**:
- **Committed documents:** change only as R10 predicts (24 CycloneDX documents, their SPDX siblings, and the cargo format goldens).
- **Corpus goldens:** only `rust-ripgrep` and `nix-closure-slacklinker` change, through `regen_goldens`.
- **crates.io crates:** unchanged except a binary's copy merging with a lockfile's.

**Scale/Scope**:
- one new module (`cargo/source.rs`);
- one predicate gating five decision sites, plus the reader's own `LockSource` check (registry-cache authors);
- one binary-path mapping;
- one `Purl` accessor;
- one C191 value;
- C272's absence rule.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| IV. Type-Driven Correctness | Pass. Sources become an enum classified once. URLs go through `Purl::from_parts` (the reference encoder, #1046). C191's new value joins its `Outcome` enum. |
| V. Specification Compliance | Pass. The identity uses purl-spec's recommended `vcs_url` and `repository_url` (Annex B). The `vcs` reference uses row A10's native homes. Supplier and references are native fields. The only `waybill:` changes are one value of C191 and C272's absence rule, both existing rows. URLs stay valid (round-trip through `Purl::new`). |
| VIII. Completeness | Pass. No component is dropped. Two crates sharing a coordinate become two components (one was lost before). The losses are facts that were never about this crate. ripgrep's 10 correct crates.io pages go, decided in clarification because published workspace crates cannot be told apart offline. |
| IX. Accuracy | Pass. This is the point. "PURL resolution against deps.dev … MUST be validated before inclusion": a git or workspace crate cannot be validated against a name lookup, so it is not looked up. |
| X. Transparency | Pass. C191 says why a crate was not looked up. The URL says where a crate came from. |
| XII. External Data Source Enrichment | Pass. Fewer external lookups. None added. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1971-cargo-source-identity/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/cargo-identity.md
├── checklists/requirements.md
├── measurements/          # before-measurements, the OSV probe, the auditable tree script
└── tasks.md               # /speckit-tasks
```

### Source Code

```text
waybill-common/src/types/purl.rs                # Purl::qualifier
waybill-cli/src/scan_fs/package_db/cargo.rs     # becomes cargo/ with source.rs, or source.rs beside it (R1, R2, R3, R8)
waybill-cli/src/scan_fs/binary/entry.rs         # cargo-auditable mapping, C272 (R7)
waybill-cli/src/scan_fs/mod.rs                  # external_refs_from_purl, supplier_from_purl: source_type, the predicate, the vcs reference (R4, R5)
waybill-cli/src/scan_fs/package_db/nix/closure/contents.rs  # passes source_type to both helpers
waybill-cli/src/enrich/depsdev_source.rs        # the gate, C191 (R5, R6)
waybill-cli/src/enrich/deps_dev_outcome.rs      # Outcome::SourceNotIndexed
waybill-cli/src/enrich/deps_dev_graph.rs        # the gate
waybill-cli/src/enrich/clearly_defined_coord.rs # the gate
waybill-cli/tests/cargo_source_identity.rs      # new suite
docs/reference/sbom-format-mapping.md           # C191 value, C272 rule
docs/ecosystems.md, CHANGELOG.md, CLAUDE.md     # what changed
```

**Structure Decision**: one source module, kept beside the cargo reader so the reader and the predicate share one classification. Callers outside the reader see only `from_crates_io` and the URL.

## Order of work

1. **US1 (git):**
   - `Purl::qualifier`, `LockSource`, the `vcs_url`, the predicate and its six gates, the `vcs` reference;
   - edges by source and the two-source fixture;
   - C191.
2. **US2 (workspace and path):** the predicate already covers them. Tests, then the committed documents' regeneration with the check script (R10).
3. **US3 (binary):** the mapping and C272, and the duplicate test with a synthetic `.dep-v0` binary beside its lockfile.
4. **US4 (alternate registries):** `repository_url` and its fixtures.
5. **Measurements on the branch:**
   - caliptra-sw against R11;
   - the auditable tree;
   - the corpus through `regen_goldens` (one dispatch), then the read-only run with the PR.
6. **After the PR opens,** mutations on the decision points listed in the spec.

## Complexity Tracking

None.
