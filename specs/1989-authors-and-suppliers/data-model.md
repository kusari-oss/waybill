# Data model: authors and suppliers

Nothing new is stored. Three readers change what they produce, the own package's supplier loses the registry-table step, the creators gain a parsed contact, and one mapping row is added.

## An author (`scan_fs/package_db/authors.rs`, moved from spec 1988's cargo module)

| Field | Type | From |
|---|---|---|
| `name` | string, non-empty | the declared name; for a bare email, the email |
| `email` | optional string | `Name <email>`, or a separate email field paired with one name (pip, npm object) |

- **Carried as** the internal key `waybill:manifest-authors` (`KeyKind::Internal`): a JSON array of `{name, email?}`, in manifest order. An empty list adds nothing.
- **Parsing:**
  - `Name <email>` gives both;
  - `Name <email> (url)` (npm's string form) gives the same, without the URL;
  - a bare `a@x` gives `{name: "a@x", email: "a@x"}`;
  - anything else is a name;
  - `parse_list` splits comma-separated entries, but not on a comma inside double quotes.

## What each reader sets

| Reader | Component | Authors from | `maintainer` | Supplier |
|---|---|---|---|---|
| gem | installed gemspec | `s.authors` / `s.author`, one per element | none | `RubyGems` (table) |
| gem | own package (main module) | the same, from the project's gemspec | none | none |
| npm | installed `node_modules/<name>/package.json` | `author` (string or object) | none | `npmjs.com`, or `@scope` |
| npm | own package | `package.json` `author` | none | none, or `@scope` |
| pip | installed dist-info | `Author` + `Author-email` (R2 rules) | none | `PyPI` |
| pip | own package | `[project].authors`, `[tool.poetry].authors` | none | none |
| nuget | own package | MSBuild `Authors` (`,`/`;` list) | none | none |
| cargo | own package | `[package].authors` | none | none (unchanged) |
| cargo | crates.io dependency under `--cargo-host-cache` | spec 1988, unchanged | none | `crates.io` |

- **Not read:** npm `maintainers` and `contributors`; pip `Maintainer`/`Maintainer-email` and `[project].maintainers`; gem `email`; csproj `<Company>`.
- **Unchanged:** the distro readers (alpm, apk, dpkg, rpm, opkg, ipk) still set `maintainer`, which stays their supplier.

## The supplier of a main module

`scan_fs/mod.rs`: `entry.maintainer`, else `own_package_supplier(purl, source_type)` for an entry whose `waybill:component-role` is `main-module`, else `supplier_from_purl(purl, source_type)`.

| Step | `supplier_from_purl` | `own_package_supplier` |
|---|---|---|
| `may_claim_registry` refuses | none | none |
| namespace: golang host/owner, maven group, npm `@scope` | that | that |
| registry table (`crates.io`, `nuget.org`, `Maven Central`, `npmjs.com`, `PyPI`, `RubyGems`, …) | that | **none** |

## A creator (`binding/user_metadata/creator.rs`)

`Creator { kind, name }` is unchanged; `name` is the string as written. `Creator::contact()` returns:

| Written | `name` | `email` | `url` |
|---|---|---|---|
| `Person: Ada <ada@x.example>` / `Person: Ada (ada@x.example)` | `Ada` | `ada@x.example` | — |
| `Organization: Acme (ops@acme.example)` | `Acme` | `ops@acme.example` | — |
| `Organization: Acme (https://acme.example)` / `<https://…>` | `Acme` | — | `https://acme.example` |
| `Person: Ada (https://ada.example)` | `Ada (https://ada.example)` | — | — |
| `Tool: x` / anything else | as written | — | — |

## The writers

| Format | Component author | Person creator | Organization creator |
|---|---|---|---|
| CycloneDX 1.6 | `authors[]`: `{name, email?}` (unchanged) | `metadata.authors[]`: `{name, email?}` | `metadata.manufacturer` / annotation annotator: `{name, url?: [url], contact?: [{email}]}` |
| SPDX 2.3 | `originator`: `Person: name (email)`, the first author (unchanged) | `creators[]`: `Person: name (email)` | `creators[]`: `Organization: name (email)`, or `Organization: name` |
| SPDX 3 | `originatedBy` `Person`: `name`, plus `externalIdentifier` `email` (new) | agent element `name`, plus `externalIdentifier` `email` | `name`, plus `externalIdentifier` `email` and/or `urlScheme` |

- **SPDX 3 creator IRIs:** still computed from `Creator.name` as written, so they are unchanged for every input.
- **Annotators** (`--annotator`): written from `name` as today, so unchanged.

## Mapping rows

| Row | Change |
|---|---|
| A5 author (person) | sources gain gem, npm and pip installed metadata and own-package manifests; the extractor compares the first author's `name` and `<email>` |
| G5 operator-supplied creator (new) | `Person`/`Organization` creators, `kind:name` and `<email>`, all three formats; the URL is not compared (no SPDX 2.3 slot) |
