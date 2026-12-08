# Baseline at `3d943fbc` (T003, T004)

## Predictions (written before the first run)

Package URLs emitted at the base, per tree. "No version" is the reader's existing versionless form.

**`pins`** (`requirements.txt`):

| Declaration | Predicted |
|---|---|
| `waybill-fixture-a==3.13.*` | `@3.13.*` (the defect) |
| `waybill-fixture-d == 1.*` | `@1.*` (the defect) |
| `waybill-fixture-e==1.0.*,!=1.0.3` | `@1.0.*` (the defect) |
| `waybill-fixture-b===1.0` | no version |
| `waybill-fixture-c==2.0` | `@2.0` |
| `waybill-fixture-r>=2,<3` | no version |
| `waybill-fixture-m==1.0 ; platform_release == "5.*"` | `@1.0` (the marker is dropped before the pin is read) |

**`pins_pyproject`:** `a`, `d`, `e`, `b` and `r` are `@unresolved` (#1767's filter); `c` is `@2.0`; `m` is `@1.0` (uncertain: depends on whether the constraint keeps the marker). Plus the main module `waybill-fixture-root@0.1.0`.

**`notes_bare`** (no `os-release`): `os` is not read, so every deb note is `pkg:deb/debian/…?arch=amd64` with no `distro` qualifier (no `VERSION_ID`), whatever its `os`. rpm is `pkg:rpm/rpm/…`, apk `pkg:apk/alpine/…`, alpm `pkg:alpm/arch/…`, the unknown type `pkg:generic/waybill-fixture-unknown-type@1.0-1`.

**`notes_same_os`** (`ID=ubuntu`, `VERSION_ID=24.04`):
- `os`-only: `pkg:deb/ubuntu/…&distro=ubuntu-24.04` (from `os-release`, not the note);
- `distro`-only (`debian`): `pkg:deb/debian/…&distro=debian-24.04` (the mismatched pairing);
- neither: `pkg:deb/ubuntu/…&distro=ubuntu-24.04`.

**`notes_other_os`** (`ID=debian`, `VERSION_ID=12`):
- `os`-only (`ubuntu`): `pkg:deb/debian/…&distro=debian-12` (the defect: the note says Ubuntu);
- neither: `pkg:deb/debian/…&distro=debian-12`.

**`control`:** `pkg:pypi/waybill-fixture-c@2.0` and a file component for the plain ELF. No note.

**T004 (committed documents):** 0 components with a version containing `*` or starting with `=`, and 0 with `waybill:evidence-kind = elf-note-package`. The same query on this spec's `pins` and `notes_bare` baselines finds 3 and 9.

## Measured (`WAYBILL_UPDATE_WILDCARD_PINS_NOTE_OS=1` at the base binary's source; 6 tests, 30 files)

**Every prediction held**, including `m`'s `@1.0` in `pyproject.toml`, which was marked uncertain.

- **`pins`:** `a@3.13.*`, `d@1.*`, `e@1.0.*`; `b` and `r` have no version; `c@2.0`, `m@1.0`.
- **`notes_bare`:**
  - all five deb notes are `pkg:deb/debian/…?arch=amd64`, `os` included;
  - `pkg:rpm/rpm/…`, `pkg:apk/alpine/…`, `pkg:alpm/arch/…`;
  - the unknown type is `pkg:generic/waybill-fixture-unknown-type@1.0-1`.
- **`notes_same_os`:** `os`-only `…/ubuntu/…&distro=ubuntu-24.04`; `distro`-only `…/debian/…&distro=debian-24.04`; neither `…/ubuntu/…&distro=ubuntu-24.04`.
- **`notes_other_os`:** `os`-only (`ubuntu`) `pkg:deb/debian/…&distro=debian-12`; neither the same.
- **Exit status and warnings:** every tree exits 0. Every tree without a `pyproject.toml` main module has the existing SPDX document-name warning (2 lines, unrelated to this spec).

**T004:**

| Documents | Wildcard versions | Note components |
|---|---|---|
| 237 committed CycloneDX documents, excluding this spec's | **0** | **0** |
| Positive control: this spec's `pins` | 3 | 0 |
| Positive control: this spec's `notes_bare`, `notes_same_os`, `notes_other_os` | 0 | 9, 3, 2 |

Both predictions held: the query fires on documents with the defects, and no committed document has either one.
