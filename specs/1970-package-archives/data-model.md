# Data model: spec 1970

## Package archive (in process only)

A `.gem` or `.crate` file the shared walker reaches (research R2), read without extraction.

| Field | From |
|---|---|
| path | the walker (canonical) |
| format | `Gem` (plain tar) or `Crate` (gzip tar), by file name |
| name, version | `.gem`: `metadata.gz` YAML, `name` and `version` (tagged `Gem::Version` mapping, or string). `.crate`: `<top>/Cargo.toml`, `[package] name` and `version` |
| declared licences | `.gem`: `licenses` list, joined as the gem reader joins (`Conjunction`). `.crate`: `license` expression. Both through spec 1010's `declared_license` |
| digests | SHA-256 and SHA-512 of the whole file (`binary::digest_file`) |

**Outcome:** `Read(entry)` or `Unread(reason)`. Reasons: `no-metadata`, `over-size-limit`, `undecodable`, `unparsable`, `no-name-or-version`, `unreadable`. They go to a DEBUG line only.
- `Read`: one entry is pushed, and the path and inode are claimed.
- `Unread`: nothing is pushed or claimed; discovery finds, hashes and opens the archive as today.

## The entry (`PackageDbEntry`)

| Field | Value |
|---|---|
| purl | `pkg:gem/<name>@<version>` (`gem::build_gem_purl`) or `pkg:cargo/<name>@<version>` (`cargo::build_cargo_purl`) |
| name, version | from the metadata |
| source_path | the archive |
| licenses | declared licences, or empty |
| hashes | SHA-256, SHA-512 |
| sbom_tier | `analyzed` |
| evidence_kind | `gem-file` / `crate-file` (new; `is_archive_file` false, research R8) |
| depends | empty (decision 3) |
| everything else | unset: no source type, maintainer, scope or role |

## Merge (`deduplicator`)

The installed or locked copy, read earlier, wins (research R6). The package archive adds:
- its source path and occurrence;
- its hashes (a union);
- its licences, only when the winner has none and the loser's evidence kind is `gem-file` or `crate-file` (research R7).

## Orphan reason

An unreachable component keeping `gem-file` or `crate-file` gets `unowned-archive` (`test-data-binary` under test data), in the `analyzed` branch beside archive `file` components.
