# Where licences meet on one component (T010, analyze C1)

Every production write to a component's `licenses` or `concluded_licenses` (`grep` for `licenses.push`, `licenses.extend`, `concluded_licenses.push`, `.licenses =`, `concluded_licenses =` under `waybill-cli/src` and `waybill-common/src`, tests excluded), and whether two sources' licences combine there.

| Site | What it does | Two sources combined? | Change |
|---|---|---|---|
| `enrich/depsdev_source.rs` `apply_version_info` | deps.dev's licences against the package's own | yes (#2044) | the own-data rule (T009) |
| `enrich/clearly_defined_source.rs` `apply_definition` | ClearlyDefined's curated licence onto `concluded_licenses` | yes, with concluded licences already there | de-duplicated by `same_meaning` (T010) |
| `resolve/deduplicator.rs:298` | a merged winner with no licence takes the loser's (spec 1970) | no: fills only when the winner has none | none |
| `cli/scan_cmd.rs:6898` | the Nix closure join fills a component with none | no: fills only when empty | none |
| `supplement/conflict.rs:214` | a `--supplement-cdx` component replaces the scanner's licences (old ones in C306) | no: replaces | none |
| `scan_fs/mod.rs:2053` | `--conclude-licenses` copies declared to concluded | no: copies | none |

Readers assemble their own licences before any of these runs, from one source each. The licence-file attach of spec 1713 sets, never appends. So the enrichment merges are the only places where two sources meet on one component.

## Found, not changed

- **composer, a declaration shadows an installed package** (`composer.rs`, Pass A then Pass B, `seen_purls`). With no `composer.lock`, a `composer.json` requirement whose constraint is an exact version (`"1.0.0"`) becomes a design-tier entry with the same package URL as the `vendor/composer/installed.json` package. The first one read is kept, so the installed package, and since this spec its licence, is dropped. Main's binary keeps the same design-tier entry for the same tree. It's a choice between readers' evidence, not a licence merge, and no issue in this batch names it.
