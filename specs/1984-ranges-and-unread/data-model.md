# Data model: ranges, placeholders and unread declarations (spec 1984)

No type in `waybill-common` changes. The changes are in `waybill-cli`:
- `scan_fs/package_db/version_requirement.rs` (new) and the eleven readers' design-tier paths (research R2);
- `conan.rs`;
- `identity_records.rs`;
- `generate/cyclonedx/compositions.rs`.

## Declared requirement (input, per reader)

The string a manifest gives for a dependency's version, as written: `^1.2`, `[1.0,2.0)`, `1.+`, `= 1.4.0`, or nothing.

`version_requirement::exact(grammar, raw)` classifies it (research R1):
- **Exact:** returns the version, with any exact operator removed (`[1.4.0]` → `1.4.0`, `== 1.4.0` → `1.4.0`, `1.4.0!!` → `1.4.0`, `1.0.0@dev` → `1.0.0`). A version of any shape is exact unless range syntax, a wildcard, a dynamic keyword or a branch says otherwise (`r09` is exact).
- **Not exact:** a range, a dynamic version (`1.+`, `latest.release`, `1.*`, `*`, `any`), a composer branch (`dev-main`, `1.x-dev`), or empty.

## Design-tier entry from a manifest (`PackageDbEntry`, changed)

| Field | Exact requirement | Not exact (range, dynamic, branch) | No version declared (R4) |
|---|---|---|---|
| `purl` | `pkg:<type>/…@<version>`, the operator removed (a plain version as today) | no version | no version (hex path/git stays `pkg:generic`, the git form keeps `vcs_url`) |
| `version` | the version | empty | empty |
| `requirement_ranges` | as the reader records it today (A3) | `[raw as written]` | empty |
| `sbom_tier` | as today | design (Maven and NuGet change from source, R3) | as today (design) |
| C151 `waybill:unresolved-reason` | as today | the reader's own; Maven and NuGet a new string (R3) | the reader's own, as today |

## conan declarations (changed)

| Input | Before | After |
|---|---|---|
| `conanfile.txt` `[test_requires]` entry | dropped | a component, test scope |
| `conanfile.py` `test_requires = [...]` | dropped | components, test scope |
| `conanfile.py` list element with a space (`"r/[>=1.0 <2]"`) | dropped | versionless, `requirement_ranges = ["[>=1.0 <2]"]`, as `conanfile.txt` gives it |

## Unread-declaration count (changed)

| C341 reason | Counted under (C105 `declarations-unread`) | `compositions[]` ecosystem |
|---|---|---|
| `gradle-variable-unresolved`, `gradle-notation-unread` | `gradle` (unchanged) | `maven` |
| `maven-placeholder-unresolved` | `maven` (unchanged) | `maven` |
| `conan-lock-unsupported` | `conan` (unchanged) | `conan` |
| `path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution` | `pip` (new; not counted before) | `pypi` |
