# Consumers of the five readers (FR-001)

Read from `main` at `9eddd9d5`. Paths are under `waybill-cli/src/scan_fs/`; line numbers are in `package_db/mod.rs` unless a file is named.

## Registration and run

| Reader | Registered | Run | Entries join the output |
|---|---|---|---|
| ipk_file | `:2744`, with `IpkReaderConfig::default()` | during the walk (`ipk_file.rs:85`, `:100` push) | `:2158` |
| rpm_file | `:2748`, with the distribution version and the configuration | during the walk (`rpm_file.rs:274` push) | `:2157` |
| pants_go | `:2785` | paths extracted in the pilot (`:3015`); `pants_go::read` called at `:1995` | `:1995` |
| golang | `:2824` | paths extracted in the pilot (`:3025`); `golang::read` called at `:2037` | `:2037` |
| yocto | `:2827` | paths extracted in the pilot; `yocto::recipe::read` called at `:1932` | `:1932` |

The pilot returns at `:1898`.

## What each takes

| Reader | Scan-wide values | From another reader |
|---|---|---|
| yocto | root, exclusions | nothing |
| pants_go | root (exclusions are accepted and unused) | nothing |
| golang | root, exclusions (`include_dev` is accepted and unused); the variables in `environment.md` | nothing |
| rpm_file | root (it reads the tree's `os-release` `ID` itself), the distribution version, the size cap, the distribution override | nothing |
| ipk_file | root, a default configuration | nothing |

No scan-wide switch other than these reaches any of the five.

## What runs between the pilot and each reader's current call

| Between `:1898` and | Readers run | Does the moving reader read what they write? |
|---|---|---|
| yocto `:1932` | none | n/a |
| pants_go `:1995` | yocto recipes; pip (entries taken); the Pants pex reader `pants::read_with_summary` (`:1952`); pants_shell (entries taken) | No: `pants_go::read` takes the root and reads `pants.toml` |
| golang `:2037` | the above; `pip::collect_record_owners` (`:1999`); npm (entries taken) | No: `golang::read` takes the root, the exclusions and its paths |

None of the three takes a value another reader produced, and none of the readers in between sets a process-wide value.

## Consumers of what they return

| Value | Read at |
|---|---|
| yocto entries | `:1932` |
| pants_go entries | `:1995` |
| pants_go BUILD paths | `:2552` → `DbScanResult.pants_go_build_files` → `scan_fs/mod.rs:651`, `:1734`–`:1739` (`pants_go::enrich`) |
| golang entries | `:2037` |
| golang signals | graph completeness and its reasons `:2051`–`:2056`; transitive coverage `:2067`; fallback count `:2075`; cache warming `:2082`; workspace mode `:2085`; toolchain roots `:2090`; production and test-only imports `:2405`–`:2406`; main modules `:2415`, `:2473`–`:2485` |
| rpm_file entries | `:2157` |
| ipk_file entries | `:2158` |

## Staying, by name

`pants_go::enrich` (a pass over the scan's result) and `yocto::manifest::read` (`:1862`, a reader that does not use the shared walk).

## Silent whole-reader drops in the five (FR-013)

Method: spec 1692's (`measurements/silent-drops.md`): each place a failure is logged and the reader's whole result is then empty.

| Reader | Where | What |
|---|---|---|
| pants_go | `pants_go/mod.rs:194`–`:202` | `pants.toml` cannot be read: one WARN, no toolchain-pin entry, nothing in the document |
| pants_go | `pants_go/mod.rs:206`–`:212` | `pants.toml` is not valid TOML: the same |

Count: 2. yocto, golang, rpm_file and ipk_file skip per file or per module, which is not a whole-reader drop. Not fixed here; listed for #1483.
