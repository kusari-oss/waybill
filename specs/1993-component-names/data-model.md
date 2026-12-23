# Data model: component names (spec 1993)

No new stored data. These are the shapes the readers build and the document carries.

## A templated image reference (helm, R1)

- **Where:** a string in a chart template that holds one or more `{{ … }}` expressions.
- **Becomes:** a C341 record `{file, declaration, reason}`: `file` the template's path relative to the scan root, `declaration` the reference as written, `reason` `helm-image-templated`. No component.
- **Counts:** `UnnamedReason::HelmImageTemplated.unread_reader()` = `helm`, so C105 gains `declarations-unread: N helm` and C104 is `partial` (or stays `unknown`).
- **Two references of the same text in one template file** are one record (C341's records are sorted and de-duplicated, `identity_records.rs` 119-146, 207-209); in two files, two.

## A chart dependency (helm, R2)

- `name: String` (required), `version: Option<String>`, `repository`, `alias`, `condition` (optional), read one entry at a time.
- **Version absent:** `pkg:helm/<namespace>/<name>` with an empty version, no requirement range; a `Chart.lock` entry of the same name and repository still gives its version.
- **Entry unreadable** (no `name`, not a mapping): a C341 record with reason `helm-dependency-unreadable`, `declaration` the entry as YAML, `file` the `Chart.yaml`.
- **Source:** `Chart.yaml`, or `Chart.lock` when the lock gave the version.

## A gem (gem, R3)

- **Spec line:** `name (version[-platform])`, split at the first `-` (Bundler's rule).
- **One component per (name, version) in one lockfile:** `pkg:gem/<name>@<version>`, no qualifier.
- **`waybill:gem-platforms`:** the platforms the lockfile resolved for it, in lockfile order, as written there; `ruby` for a line without a platform. Written only when at least one is not `ruby`.
- **`depends`:** the union of the variants' child names.

## A pypi name (pip, R4)

- **PEP 503 name:** lowercase; each run of `-`, `_` and `.` is one `-`. It is the package URL's name, the coverage key and the merge key.
- **Display name:** the declared spelling, as today.
- **Unresolved reason:** `declared in pyproject.toml; not in <lockfile>` when a lockfile beside the manifest does not lock the name; today's string when there is none.

## An archive's main module (R5)

- **Member name:** the outermost archive's file name without its archive extensions. For a source tarball or zip (not a `.gem`), when the reader has no version, the stem splits at the last `-` followed by a digit (`waybill-fixture-a-1.0.0` → `waybill-fixture-a` 1.0.0; `x-1.0-rc1` → `x` 1.0-rc1; no such `-` → no version).
- **Used when** a reader would name a module after the member scan's root directory; any other directory keeps its own name.
