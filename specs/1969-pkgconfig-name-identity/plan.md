# Implementation Plan: pkg-config `Name:` as identity evidence (#2005)

**Branch**: `1969-pkgconfig-name-identity` | **Date**: 2026-12-16 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1969-pkgconfig-name-identity/spec.md`

## Summary

The pkg-config reader reads each module's `Name:` line. When it names an identity-corpus library other than the one the file name resolves to, or the file name is shared (`libcrypto`, `libssl`), the record is identified as the `Name:` library.

- **Identity:** the record becomes `pkg:generic/<slug>@<version>`, merging with that library's other components. LibreSSL's `openssl.pc` stops carrying OpenSSL's CPE, and OpenSSL's and LibreSSL's `libcrypto`/`libssl` records get their library's CPE.
- **Record:** a new row, C336, records which `Name:` lines decided it, natively in CycloneDX.

## Technical Context

**Language/Version**: Rust stable, workspace toolchain pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `serde`/`serde_json`, `tracing`; the identity catalog (`scan_fs/binary/identity`). **Zero new Cargo dependencies.**
**Storage**: none. No identity corpus data changes (clarification Q3).
**Testing**: `cargo nextest`, a build-time subset per step, the gate as the only full suite; a new suite with LibreSSL's and OpenSSL's real `Name:` lines and a `GLib` control.
**Target Platform**: all of waybill's.
**Project Type**: CLI and its output documents.
**Performance Goals**: no measurable change. One more field parsed per `.pc`, one catalog lookup per record.
**Constraints**:
- no committed document changes (research R5);
- census changes only as predicted (R3);
- corpus goldens unchanged.

**Scale/Scope**: one parser field, one decision in `resolve`, one catalog row (C336) with three extractors, a CycloneDX evidence value and a dedup union.

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| IV. Type-Driven Correctness | Pass. The decided library is a corpus slug from the catalog; purls go through `Purl::new`. |
| V. Specification Compliance | Pass, with the audit cited (research R4). CycloneDX carries the evidence natively, in the identity method's `value`. SPDX 2.3 and 3 have no identity-evidence field, so C336 is the documented parity bridge. |
| VIII. Completeness | Pass. No record is dropped; merged records keep their files, as `waybill:source-files` and containment. |
| IX. Accuracy | Pass. This is the point: no CPE of a library the evidence contradicts. A `Name:` naming nothing, or two libraries, changes nothing. |
| X. Transparency | Pass. C336 states which `Name:` line decided each identification. |

Re-checked after design: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1969-pkgconfig-name-identity/
├── spec.md, plan.md, research.md (R1–R5), data-model.md, quickstart.md
├── contracts/output.md
├── measurements/name_lines.py, name_lines_homebrew.txt
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/installed_lib/pkgconfig.rs   # parse Name:
waybill-cli/src/scan_fs/package_db/installed_lib/mod.rs         # Record.module_name
waybill-cli/src/scan_fs/package_db/installed_lib/resolve.rs     # the rule; purl and entry name from the decided library; C336 on the entry
waybill-cli/src/scan_fs/joined_entry_passes.rs                  # pass the identity catalog to resolve (declare the resource)
waybill-cli/src/resolve/deduplicator.rs                         # union C336 on merge
waybill-cli/src/generate/cyclonedx/evidence.rs, builder.rs      # C336 as the manifest-analysis method's value; property skipped
waybill-common/src/types/annotation_keys.rs                     # C336 a component key
waybill-cli/src/parity/extractors/{cdx,spdx2,spdx3,mod}.rs      # C336 extractors
docs/reference/sbom-format-mapping.md                           # row C336 (parity bridge, with its justification)
waybill-cli/tests/pkgconfig_name_identity.rs                    # new suite
CHANGELOG.md, CLAUDE.md
```

**Structure Decision**: the decision lives in `resolve`, which already names every record and holds the module-keyed indexes. `lname` stays the module name for those indexes; a separate identity name drives the purl and the entry name (research R1).

## Design

1. **Parse** (`pkgconfig.rs`): `Name` joins the `match ident` arms; `PkgConfig.name: Option<String>` (expanded, trimmed; empty → `None`). `mod.rs` copies it to `Record.module_name`.
2. **Decide** (`resolve.rs`): `resolve(…, catalog)`. For a pkg-config record, the rule fires when both hold:
   - `named = named_library(module_name)` is `Some(L)`; and
   - `library_of(stem)` is not `Some(L)`, which covers both a different library and a shared stem.

   Then the identity name is `L`, else `lname`.

   The catalog has `only_library_named(name)`, exact case (spec 1967), and `shares_name(name)`. `Name:` is mixed case (`LibreSSL`), so a new `IdentityCatalog::only_library_named_ignoring_case(name)` compares lowercase forms; corpus slugs and names are measured lowercase, and the method lowercases both sides anyway. `library_of(stem)` uses it too, and "the stem is shared" is `shares_name(lname)`.
3. **Name** (`resolve.rs`): `Live` gains `identity: String`. The purl is `pkg:generic/<identity>@<version>`. The entry's `name` is `identity`; `lname` keeps its module-matching uses. When the rule fired, the entry gets C336 `[{"file", "name"}]`, with the file root-relative.
4. **Merge** (`deduplicator.rs`): C336 is unioned across a group, sorted and deduplicated, beside C325's union.
5. **Emit**:
   - CycloneDX: `evidence.rs` sets the `manifest-analysis` method's `value` from C336 (`Name: <name> (<file>)`, joined with `; `), and the builder skips the C336 property.
   - SPDX: annotations, through the existing per-key emission.
6. **Row**: C336 in `COMPONENT_KEYS`, the catalog (component scope, SymmetricEqual), and three extractors; `c336_cdx` reads it from the method value.
7. **Order of work**:
   1. the tests with the real `Name:` lines and the `GLib` and `sqlite3` controls, failing first;
   2. parse;
   3. decide and name;
   4. merge and emit;
   5. the row;
   6. committed documents (none predicted to change);
   7. census with predictions;
   8. corpus read-only.

## Complexity Tracking

None: no constitution violation to justify.
