# After (T007, T010, T011)

## Baselines against the base

**`pins`** (`requirements.txt`): exactly `a`, `d` and `e` changed, as predicted. Each lost its version (`@3.13.*`, `@1.*`, `@1.0.*`) in all three formats. They now look like the existing ranged entry `r`:
- `waybill:sbom-tier` is `design`, not `source`;
- the existing `waybill:unresolved-reason` is present;
- CPE candidates built from a wildcard version (`cpe:2.3:a:waybill-fixture-a:waybill-fixture-a:3.13.\*:…`) are gone, so the document's CPE-coverage counts moved from 2 to 5 for `addressable_without_cpe`.

The three follow-on fields were not predicted one by one. They are the existing versionless form, which data-model.md names as the target. `b`, `c`, `m` and `r` are unchanged.

**`pins_pyproject`:** unchanged, as predicted. #1767's filter is gone, and the shared rule gives the same answer.

**Note trees:** every changed package URL is a contract row (`contracts/document.md`), and every other row is unchanged:

| Tree | Note | Before | After |
|---|---|---|---|
| `notes_bare` | `os`+`osVersion` | `pkg:deb/debian/…?arch=amd64` | `pkg:deb/ubuntu/…?arch=amd64&distro=ubuntu-24.04` |
| `notes_bare` | `os` only | `pkg:deb/debian/…` | `pkg:deb/ubuntu/…` |
| `notes_bare` | `os` and `distro`, disagreeing | `pkg:deb/debian/…` | `pkg:deb/ubuntu/…` |
| `notes_bare` | rpm `"os":"rhel","osVersion":"9"` | `pkg:rpm/rpm/…` | `pkg:rpm/redhat/…&distro=redhat-9` |
| `notes_bare` | apk `"os":"wolfi"` | `pkg:apk/alpine/…` | `pkg:apk/wolfi/…` |
| `notes_same_os` | `distro` only (`debian`) | `…&distro=debian-24.04` | no qualifier |
| `notes_other_os` | `os` only (`ubuntu`) | `pkg:deb/debian/…&distro=debian-12` | `pkg:deb/ubuntu/…` |

Unchanged: `distro`-only and "neither" in `notes_bare`, "neither" in both `os-release` trees, `os`-only in the matching Ubuntu tree, alpm, and the unknown type.

The only other change in these documents is the rpm CPE's vendor, which follows the namespace (`cpe:2.3:a:rpm:…` → `cpe:2.3:a:redhat:…`).

**`control`:** byte-identical.

## T011

- **Committed documents:** 243 CycloneDX documents (the 237 of T004 plus this spec's 6). They hold **0** components with a version containing `*` or starting with `=`; this spec's `pins` had 3 at the base. They hold 14 note components, all from this spec's three note trees (9, 3, 2).
- **`binary_kind_technique`, `python_owned_binaries`** (`distro`-only notes, no `os-release`, research R4): 30 tests pass, unchanged.
- **Existing unit test changed:** `note_package_rpm_prefers_note_distro_over_os_release` expected `&distro=rocky-9` for a note naming Rocky in a tree whose `os-release` names Fedora 9. That pairing is what Q2 removed. Its namespace assertion (`pkg:rpm/rocky/…`) is unchanged.
