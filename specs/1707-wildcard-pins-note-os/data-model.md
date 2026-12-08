# Data model

## Exact pin (FR-001 to FR-003)

`pinned_version_from(text) -> Option<String>`, the one rule for every caller.

| Declaration | Today: `requirements.txt` | Today: `pyproject.toml` | After, both |
|---|---|---|---|
| `==2.0` | `2.0` | `2.0` | `2.0` |
| `== 2.0` | `2.0` | `2.0` | `2.0` |
| `==3.13.*` | `3.13.*` | none | none |
| `== 1.*` | `1.*` | none | none |
| `==1.0.*,!=1.0.3` | `1.0.*` | none | none |
| `===1.0` | none | none (filtered) | none |
| `>=2,<3` | none | none | none |

"None" means each reader's existing versionless form: an empty version in `requirements.txt` and `unresolved` in `pyproject.toml` (research R2).

## Note OS resolution (FR-004 to FR-007)

Inputs: the note's `os`, `distro` and `osVersion`, and the scan's `os-release` `ID` and `VERSION_ID`. Each value is trimmed, an empty value counts as absent, and the vendor is lowercased (plus rpm's `rpm_vendor_from_id`).

**Vendor (namespace):** `os`, then `distro`, then `ID`, then the per-type default.

**`distro` qualifier:**

| The vendor came from | `osVersion` | Scan `ID` equals vendor | Qualifier |
|---|---|---|---|
| `os` or `distro` | present | any | `<vendor>-<osVersion>` |
| `os` or `distro` | absent | yes | `<vendor>-<VERSION_ID>` (none if `VERSION_ID` absent) |
| `os` or `distro` | absent | no | none |
| `os-release` or default | any | n/a | as today: `<vendor>-<VERSION_ID>` when `VERSION_ID` is set |

The last row is deliberately unchanged: with no OS in the note, the scan's OS is the only one known (FR-006).

`alpm`/`pacman` and unknown types: unchanged (FR-007).
