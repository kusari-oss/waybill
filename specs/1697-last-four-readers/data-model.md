# Data model

## Reader identifiers (new)

`yocto_manifest`, `pants`, `helm`.

## HelmOptions (new, on the context)

| Field | Source | Default |
|---|---|---|
| `render` | `WAYBILL_HELM_RENDER` is `1` or `true` (set by `--helm-render`) | off |
| `timeout` | `WAYBILL_HELM_RENDER_TIMEOUT_SECS`, clamped to 1 to 3600 | 60 s; also on a value that does not parse |

## CatalogContext (changed)

| Field | Change |
|---|---|
| `helm: &HelmOptions` | added |
| `include_legacy_rpmdb` | removed |

## Facts

| Fact | Producer | Kind | Rule | Read by |
|---|---|---|---|---|
| `pants::RESOLVE_PART` (existing) | pants (new producer, listed first), pants_jvm, others | document fact | KeepAll, in list order | `read_all`, merged into the resolve summary |
| `helm::EXTRACTION_MODE` (new) | helm | internal | KeepFirst | `read_all` → `diagnostics.helm_extraction_mode` |

## Declarations of the moved readers

| Cataloger | covers | claims | reads claims | inputs | walk |
|---|---|---|---|---|---|
| yocto_manifest | opkg | none | no | none | none |
| pants | pypi | none | no | none | none (its own discovery, R2) |
| helm | helm, docker, oci | none | no | none | none |

## Failure record (C255, existing shape)

| Case | cataloger | reason | file |
|---|---|---|---|
| a chart that cannot be read | `helm` | `unreadable-input` | the path the error names, when under the scan root; for an error inside an extracted subchart, the subchart tarball's path |
| a failed render | (no record) | | |

## Removed

- `package_db/rpmdb_bdb.rs` (the stub).
- The legacy-rpmdb value's path from the flag to `read_all`.
