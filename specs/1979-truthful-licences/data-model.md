# Data model: truthful licences (spec 1979)

## Licence meaning key (`waybill-common`, R1)

| Field | Meaning |
|---|---|
| leaf | a licence requirement, keyed by its `Display`: identifier with `+` and `WITH <exception>` |
| node | `AND` or `OR` over a set of children; children joined by the same operator are flattened into it |

- `same_meaning(a, b)`: both parse in strict mode, and their keys are equal.
- An expression that does not parse has no key, and is equal to nothing but itself as text.

## Licence decision per component (deps.dev, R2)

Inputs: `own` (the component's declared licences before the lookup) and `lookup` (deps.dev's expressions for this version).

| Condition | Declared afterwards | C343 entries added | C294 `waybill:license-source` |
|---|---|---|---|
| `own` empty | `lookup`, de-duplicated by meaning | none | `deps-dev` |
| `L` same meaning as an `own` entry | `own` | none | unchanged |
| some `own` parses, none equals `L` | `own` | `{source: "deps-dev", value: L}` | unchanged |
| no `own` parses, `L` parses | `L` | `{source: "package", value: <own text>}` for each own text | `deps-dev` |

Applying the same lookup twice changes nothing more. C343 is a set: sorted, de-duplicated, absent when empty.

## Go module licence file (R6)

| State | Licence |
|---|---|
| one plain-named file, classified `Stated(exprs)` (SPDX header, Debian copyright, exact known text) | `exprs`, declared |
| one plain-named file, classified `Text{reference, text}` | `LicenseRef-<hash>`, declared, its text in the internal `waybill:licence-sources` annotation |
| one plain-named file, `Unread` | none |
| zero or several plain-named files | none |

A plain name is one whose name without one extension, ignoring case, is `LICENSE`, `LICENCE` or `COPYING`. With a licence, the component also carries C263 `waybill:licence-files` (`[path]`, root-relative).

## vcpkg overlay port (R7)

| Field | Source |
|---|---|
| `name` | the port manifest's `name` |
| upstream version | the first present of `version`, `version-semver`, `version-date`, `version-string` |
| `port-version` | an integer; recorded as C344 only when non-zero |
| licence | `license`, through `declared_license::resolve`, declared |
| dependencies | the port manifest's `dependencies`; `host: true` gives build scope |

- **Overlay entries:** an entry is a port directory (it holds a `vcpkg.json`), or a directory of port directories. Paths resolve from the manifest's directory, within the scan root.
- **Sources:** the inline `vcpkg-configuration.overlay-ports`, and a `vcpkg-configuration.json` beside the manifest.

## Composer lock licence (R5)

| `license` | Declared |
|---|---|
| `"MIT"` | `MIT` |
| `["MIT"]` | `MIT` |
| `["MIT", "Apache-2.0"]` | `MIT OR Apache-2.0` |
| absent or `[]` | none |
| a non-SPDX value | as the `composer.json` path handles it (`declared_license`) |
