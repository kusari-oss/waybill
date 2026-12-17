# Implementation Plan: Package archives are packages (#2008)

**Branch**: `1970-package-archives` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1970-package-archives/spec.md`

## Summary

Two new catalogers, `gem_file` and `crate_file`, read each `.gem` and `.crate` the scan reaches:
- **Gem:** name, version and declared licences from its `metadata.gz`.
- **Crate:** the same from its `<name>-<version>/Cargo.toml`.

Each read archive becomes one `pkg:gem` or `pkg:cargo` component, carrying the archive's SHA-256 (the registry checksum, measured) and SHA-512. The archive is claimed, so binary discovery neither reports it as a `file` component nor opens it. An archive whose metadata cannot be read is not claimed and is opened as today.

An installed or locked copy of the same package wins the merge and keeps its fields. The archive adds its path, hashes, and its licences where the copy has none.

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only:
- `tar` and `flate2`, reading members from the stream;
- `serde_yaml` 0.9.34 for gem metadata, measured on six real gems;
- `toml`, `serde_json`, `tracing`;
- spec 1010's `declared_license`, and `binary::digest_file`.

**Zero new Cargo dependencies.**

**Storage**: none. Everything is in process per scan.
**Testing**: `cargo nextest`, a build-time subset per step, the gate as the only full suite. A new suite, `tests/package_archives.rs`, uses synthetic `waybill-fixture-*` gems and crates in the real layouts.
**Target Platform**: all of waybill's. The claim must match on Windows (research R3).
**Project Type**: CLI and its output documents.
**Performance Goals**: no measurable change, to be measured (research R12, task T025):
- reading costs one member per package archive, capped at 1 MiB decompressed, with no extraction, where today the archive is extracted and scanned;
- the wider walk adds directories discovery already walks (about 8% more files on the corpus target with the most of them).

Measured (T025): with every dot-directory widened, 5% slower on a tree with 20,000 files in one, so the dot-directory reach is Ruby's gem homes only; then no measurable change on either tree.

**Constraints**:
- committed documents change only in C256's `ran` (87 documents, research R10);
- corpus goldens unchanged;
- `repo report` output changes only in the newly walked directories, as predicted (R12);
- the census changes only as predicted (research R9).

**Scale/Scope**:
- two catalogers in one module, two evidence kinds;
- one merge rule (licences) and one orphan-reason condition;
- the discovery skip list as a constant.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| IV. Type-Driven Correctness | Pass. Evidence kinds are vocabulary variants (spec 1954), purls go through `Purl::new`, licences through `SpdxExpression`. The YAML and TOML are parsed into values and read by key, never by line. |
| V. Specification Compliance | Pass. Hashes, licences and occurrences are native fields in all three formats. The new values are C4 values, already a parity row. |
| VIII. Completeness | Pass. Nothing previously in the document is lost without a replacement. The declared licences today found on versionless archive twins move to the right component (research R7). The archive path stays as a source of the package. Unreadable archives are opened as before. |
| IX. Accuracy | Pass. This is the point: no versionless main module and no false root from a cached archive, and no packages from a crate's own development lockfile. |
| X. Transparency | Pass. A lone archive's component says `gem-file` or `crate-file`. A merged one lists the archive among its sources. A deselected cataloger is recorded in C255 and C256 as any. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1970-package-archives/
├── spec.md, plan.md, research.md (R1–R11), data-model.md, quickstart.md
├── contracts/output.md
├── measurements/  measurements.md, crate_manifests.py (+ .txt), gem_metadata.sh, yaml_probe.rs
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/package_archive/mod.rs     # shared: registration, reach (descend_into), claims, digests, entry
waybill-cli/src/scan_fs/package_db/package_archive/gem.rs     # GemFileCataloger; metadata.gz → name, version, licences
waybill-cli/src/scan_fs/package_db/package_archive/crate_.rs  # CrateFileCataloger; <top>/Cargo.toml → name, version, licence
waybill-cli/src/scan_fs/package_db/mod.rs                     # module declaration
waybill-cli/src/scan_fs/walk_registry/mod.rs                  # ReaderId::GEM_FILE, CRATE_FILE
waybill-cli/src/scan_fs/catalog/builtin.rs                    # list both before rpm_file; claim-producer test
waybill-cli/src/scan_fs/binary/discover.rs                    # DISCOVERY_SKIPPED_DIRS constant, used by its walk
waybill-cli/src/scan_fs/package_db/gem.rs, cargo.rs           # build_gem_purl / build_cargo_purl pub(crate)
waybill-common/src/types/vocab.rs                             # EvidenceKind::GemFile, CrateFile (is_archive_file false, is_binary false)
waybill-cli/src/resolve/deduplicator.rs                       # licences from a package-archive loser when the winner has none
waybill-cli/src/generate/orphan_reason.rs                     # unowned-archive for gem-file / crate-file
waybill-cli/src/scan_fs/catalog/tag_consistency.rs            # a tree with a .gem and a .crate
waybill-cli/tests/package_archives.rs                         # new suite
waybill-cli/tests/cataloger_reachability.rs                   # the reader list
waybill-cli/tests/fixtures/**                                 # 87 C256 documents: two ids in `ran`
docs/reference/sbom-format-mapping.md                         # C4 Values: gem-file, crate-file
docs/ecosystems.md, docs/architecture/scanning.md             # cached package archives
CHANGELOG.md, CLAUDE.md
```

**Structure Decision**: one module, `package_db/package_archive/`, holds both catalogers. They share:
- the registration, with its patterns and reach;
- the claim;
- the digests and the entry builder.

Each format file holds only its metadata reader. The binary tier is untouched apart from the shared skip constant (research R1, R2).

## Design

1. **Reach** (`package_archive/mod.rs`):
   - `registration(id, pattern)` with `**/*.gem` or `**/*.crate`, and `descend_into` = `widened_dirs()`: the walker-skipped names discovery visits (R2).
   - `discover.rs` gets `pub(crate) const DISCOVERY_SKIPPED_DIRS: [&str; 6]`, used by its walk, and the test compares `widened_dirs()` with `should_skip_default_descent` minus that constant over a list of names.
   - The `on_file` callback skips symbolic links and records each path in the registration's state.
2. **Read** (per format), at `finalize`, for each recorded path:
   - `gem.rs::read(path) -> Result<Metadata, Unread>`: stream the plain tar to `metadata.gz`, gunzip with `take(1 MiB + 1)`, `serde_yaml::from_str::<Value>`, untag, and read `name`, `version` (tagged mapping or string) and `licenses`.
   - `crate_.rs::read(path)`: stream the gzip tar to the first `<top>/Cargo.toml` one deep, `take(1 MiB + 1)`, `toml::from_str`, and read `package.name`, `package.version` and `package.license`.
3. **Entry and claim** (`mod.rs`): on `Read`:
   - `binary::digest_file(path)` (an error makes it unread);
   - the entry per `data-model.md`;
   - the claim: the path, plus its inode on Unix.

   Return `CatalogOutput::from_entries(entries).with_claims(claims)`. On `Unread`, a DEBUG line with the reason, and nothing else.
4. **Catalogers:**
   - `GemFileCataloger` (`gem_file`): tags `Ecosystem("gem")`, `Tier("analyzed")`, `Evidence("archive")`; covers `["gem"]`; claims `Other`.
   - `CrateFileCataloger` (`crate_file`): the same with `cargo`.
   - Both are listed in `BUILTIN_CATALOGERS` just before `rpm_file`.
5. **Vocabulary:** `EvidenceKind::GemFile => "gem-file"`, `CrateFile => "crate-file"`; `is_archive_file` false, `is_binary` false. C4's `**Values:**` clause gains both.
6. **Merge:** in `deduplicate`'s loser loop, before the loser's fields move: `if best.licenses.is_empty() && matches!(other.evidence_kind, Some(GemFile | CrateFile)) { best.licenses = other.licenses.clone() }`.
7. **Orphan reason:** in the `analyzed` branch, `binary_role == Some(Archive)` becomes "`binary_role == Some(Archive)`, or evidence kind `gem-file`/`crate-file`".
8. **Order of work:**
   1. Measure and predict:
      - the 87 C256 documents;
      - the census per gem, by downloading the 29 gem versions, checking each SHA-256 against the census's `file-sha256`, and reading its metadata;
      - the crate tree.
   2. Tests, failing first:
      - US1 and US2;
      - the unreadable fallbacks;
      - reach, including `vendor/cache` and `.gem/` read, and `.git/` and `.cargo/` not;
      - claims on a non-canonical root;
      - merge order and licences;
      - the orphan reason.
   3. Reach and readers.
   4. Catalogers and claims.
   5. Vocabulary, merge and orphan reason.
   6. Committed documents (C256 only).
   7. Docs.
   8. Gate.
   9. PR with the census, SDK and corpus dispatches.

## Complexity Tracking

None: no constitution violation to justify.
