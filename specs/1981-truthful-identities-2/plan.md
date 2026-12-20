# Implementation Plan: A component's identity is what its input resolves (truthful identities II)

**Branch**: `1981-truthful-identities-2` | **Date**: 2026-12-19 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `/specs/1981-truthful-identities-2/spec.md`

## Summary

Five readers state identities their input never resolved, or drop declarations silently, and the deduplicator merges Maven artifacts across groups (found at plan time, folded in). The fixes (research R1–R8):

- **Maven (R1, R2):**
  - A dependency's group and artifact go through the same resolver as its version, with the parent fallback.
  - What still holds `${` is not emitted and is counted.
  - Dedup and the design/source reconciler key on the purl namespace too, so different groups' artifacts no longer merge.
- **vcpkg (R3):** a `version>=` floor alone gives a versionless, design-tier component, with the floor as a requirement range.
- **conan (R4):**
  - `conan.lock` (format `0.5`) is read: locked versions, `rrev` as a purl qualifier, lock-only packages, both files cited.
  - Without a lock, recipe entries are design tier, and a range is a range.
  - Other lock formats are counted as unread.
- **Gradle (R5):** `ext` map literals and the `config("g:a:v")` and comma-list forms are read. Any other external-looking argument becomes a C341 record and is counted.
- **Completeness (R6):** a new C105 reason, `declarations-unread: <n> <ecosystem>…`, fed like `manifest-unread`, and classified in the CycloneDX compositions.
- **Python (R7):**
  - A named package from git is `pkg:pypi/<name>@<v>?vcs_url=…` in the Pants and uv lock readers too.
  - A `requirements.txt` requirement reconciles with its lock entry by normalised name: the same directory, or a direct requirement of exactly one Pants resolve. It cites both files.
  - The fixed "no uv.lock / poetry.lock fallback" reason is corrected.

## Technical Context

**Language/Version**: Rust stable, workspace pin (`rust-toolchain.toml`, 1.98.1). No `+toolchain` on the gate.
**Primary Dependencies**: existing only:
- `serde_json` (conan.lock);
- `regex` (Gradle, conan);
- `packageurl` through `Purl::from_parts` and `with_qualifier`;
- `tracing`.

**Zero new Cargo dependencies.**
**Storage**: N/A (in-process per scan).
**Testing**: `cargo nextest`. New suite `tests/truthful_identities_2.rs`, one fixture directory per story under `tests/fixtures/truthful_identities_2/`, plus unit tests beside each reader. Loop:
- per step: a build-time subset, plus `cargo clippy --workspace --all-targets`;
- per story: one full nextest run;
- `scripts/corpus-diff-local.sh` before the PR;
- the gate once, at the end.

**Target Platform**: the scanner on Linux, macOS and Windows.
**Project Type**: CLI (the `waybill-cli` crate, with types in `waybill-common`).
**Performance Goals**: no measurable change. The conan lock and Gradle map reads are single file reads in directories already walked.
**Constraints**:
- a scan reads nothing outside its root and writes nothing into it;
- documents change only as predicted (R8), verified by a masked diff with controls (spec 1978's `check.py`);
- corpus goldens only through `public-corpus.yml` `regen_goldens`.

**Scale/Scope**:
- six readers: Maven, vcpkg, conan, Gradle static, Pants lock, uv lock (plus the requirements reason);
- two resolve passes (dedup, reconcile);
- one new reason code and three new C341 reason values.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Applies? | Status |
|---|---|---|
| I. Pure Rust, statically linked | No new dependency or C | Pass |
| II/III. Trace mode | Not touched | N/A |
| IV. Type-driven, no production `.unwrap()` | New code builds purls through `Purl` (newtype); errors propagate; no `unwrap` outside tests | Pass (enforced by clippy `unwrap_used`) |
| V. Specification compliance | conan `rrev`/`user`/`channel` per purl-spec's conan definition (read 2026-12-19); PyPI `vcs_url` qualifier as spec 1978 | Pass |
| VI. Three-crate architecture | Changes stay in `waybill-cli` (readers, resolve, generate) and `waybill-common` (reason vocabulary if typed there) | Pass |
| VII. Test isolation | New tests offline, no privileges | Pass |
| VIII. Completeness | Unread declarations become visible and lower completeness (FR-014) | Pass, strengthened |
| IX. Accuracy | Placeholders, ranges and floors leave purls; namespaces no longer merge | Pass, strengthened |
| X. Transparency | C341 records + C105 reason, spec-native document fields already in the catalog | Pass |
| XI/XII. Enrichment | The deps.dev key builder refuses `${` in a name or namespace (R1) | Pass |
| Strict boundaries | None touched | Pass |

Post-design re-check: unchanged.

## Project Structure

### Documentation (this feature)

```text
specs/1981-truthful-identities-2/
├── spec.md, plan.md, research.md (R1–R8, M1–M8), data-model.md, quickstart.md
├── contracts/identities.md, contracts/unread-declarations.md
├── measurements/fixtures/ (maven, maven-dedup, maven-unknown, vcpkg, conan, gradle, pants, uvgit), measurements/scan.sh
└── checklists/requirements.md
```

### Source Code (repository root)

```text
waybill-cli/src/scan_fs/package_db/
├── maven.rs                 # R1: resolve group/artifact; unify resolvers; guard pom.properties; C341 + count
├── vcpkg.rs                 # R3: floor → versionless design + range
├── conan.rs                 # R4: conan.lock (0.5), rrev/user/channel, recipe+lock merge, design without lock
├── gradle/variables.rs      # R5: ext map literals, map.key lookups
├── gradle/static_parser.rs  # R5: config("…"), comma lists, map refs, unread notations → C341
├── identity_records.rs      # R6: new UnnamedReason values
├── pants/lockfile.rs        # R7: git → pkg:pypi?vcs_url
├── pip/uv_lock.rs           # R7: git → pkg:pypi?vcs_url, normalised name
└── pip/requirements_txt.rs  # R7: the corrected reason text
waybill-cli/src/resolve/
├── deduplicator.rs          # R2: namespace in the key
└── reconciler.rs            # R2, R7: namespace; pypi normalised name; resolve membership; cite both files
waybill-cli/src/generate/
├── graph_completeness/{mod.rs,reason_codes.rs}  # R6: DeclarationsUnread
├── cyclonedx/{builder.rs,compositions.rs}       # R6: channel + classification
└── spdx/{document.rs,v3_document.rs}            # R6: channel
waybill-cli/src/enrich/request_key.rs            # R1: refuse `${` in name/namespace
waybill-cli/tests/truthful_identities_2.rs       # NEW
waybill-cli/tests/fixtures/truthful_identities_2/  # NEW
docs/reference/{sbom-format-mapping.md,reading-a-mikebom-sbom.md}, CHANGELOG.md, docs/development/spec-notes.md
```

**Structure Decision**: each fix stays in the reader that owns the input, and the cross-reader merges stay in `resolve/`. Completeness gets one new code through the `manifest-unread` channel, not a new mechanism.

## Iteration and verification

- **Per user story:** red tests first, from the story's fixture, then the change, then the story's full nextest run.
- **Before the PR:**
  - `scripts/corpus-diff-local.sh`, every difference matched to R8;
  - `quality-corpus.yml` dispatched on the branch (the `python-pytorch` and `pants-backend-ai` bands);
  - the real trees in the quickstart, before and after.
- **The PR:** opens with the `public-corpus.yml` `regen_goldens` dispatch, then a final read-only corpus run. No commit after it.

Mutations after the PR opens, decision points only:
- Maven's group/artifact resolution and its parent fallback; the `${` guard;
- the dedup and reconciler namespace;
- vcpkg's floor versus pin;
- conan's lock precedence, `rrev`, the range rule and the design tier without a lock;
- Gradle's map lookup and the unread rule;
- the reason count;
- pypi reconciliation by resolve membership, and the single-resolve rule;
- the git purl type in both lock readers.

## Complexity Tracking

No constitution violations.
