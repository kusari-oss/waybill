# Variables and callers (FR-004)

At `main` `18f4e022`, outside comments.

## `WAYBILL_HELM_RENDER`

| Place | What |
|---|---|
| `cli/scan_cmd.rs` | set to `1` when `--helm-render` is passed |
| `scan_fs/package_db/mod.rs` (`read_all`) | read: `1` or `true` (any case) turns rendering on |

## `WAYBILL_HELM_RENDER_TIMEOUT_SECS`

| Place | What |
|---|---|
| `scan_fs/package_db/helm.rs::resolve_render_timeout` | read: seconds, clamped to 1 to 3600, default 60, a value that does not parse falls back to 60 |
| `helm.rs` unit tests | set and restored around the function's tests |

No flag sets it; it is an operator variable only.

## `WAYBILL_INCLUDE_LEGACY_RPMDB`

| Place | What |
|---|---|
| `main.rs` | the global flag `--include-legacy-rpmdb` reads it (`clap`'s `env`) |

The flag's value then passes through `main.rs` → `cli/sbom_cmd.rs` → `cli/scan_cmd.rs` (where it is discarded once with `let _`, and passed on) → `scan_fs::scan_path` → `CatalogContext.include_legacy_rpmdb` → `read_all` → `rpmdb_bdb::read`, which ignores it.

## Callers

- `scan_fs::scan_path`: 13 call sites: `cli/scan_cmd.rs` (2), `scan_fs/archive/merge.rs` (1), `scan_fs/mod.rs` (8, tests), `scan_fs/walk_registry/walker.rs` (2, tests).
- `helm::read`: one, in `read_all`. (The reader's unit tests call its inner functions.)
- `yocto::manifest::read`: one, in `read_all`.
- `pants::read_with_summary`: one, in `read_all`. `pants::read` is not called from outside the module.
