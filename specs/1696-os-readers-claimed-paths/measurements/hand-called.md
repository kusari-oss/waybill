# Readers `read_all` still calls directly (FR-001)

At `main` `d3793c98`, in `waybill-cli/src/scan_fs/package_db/mod.rs::read_all_with`, in call order.

| # | Call | Takes | Returns | Moved here? |
|---|---|---|---|---|
| 1 | `dpkg::read` | root, namespace (from `os-release` `ID`, default `debian`), distribution version | `Result<Vec<entry>>` | yes |
| 2 | `dpkg::collect_claimed_paths` | root | writes the OS claim set | yes |
| 3 | `apk::read` | root, namespace (default `alpine`), version | `Result<Vec<entry>>` | yes |
| 4 | `apk::collect_claimed_paths` | root | writes the OS claim set | yes |
| 5 | `alpm::read` | root, namespace (default `arch`), version | `Result<Vec<entry>, AlpmError>` | yes |
| 6 | `alpm::collect_claimed_paths` | root | writes the OS claim set | yes |
| 7 | `brew::read` | root | `Result<Vec<entry>, BrewError>`; no path returns `Err` | yes |
| 8 | `opkg::read` | root | entries and a `ScanContext` (the sysroot ambiguity) | yes |
| 9 | `opkg::collect_claimed_paths` | root | writes the OS claim set; its `Result` is discarded | yes |
| 10 | `ipk_file::collect_claimed_paths` | root | writes the shared claim set | yes (into the existing `IpkFileCataloger`) |
| 11 | `yocto::manifest::read` | root | entries | no (later slice) |
| | *the shared walk and the 29 catalogers* | | | |
| 12 | `pants::read_with_summary` | root | components and a summary part | no |
| 13 | `pip::collect_record_owners` | root | which installed wheel owns which file | yes (a fact of the pip cataloger) |
| 14 | `rpm::read` | root, `include_dev` (unused), version | `Vec<entry>`, no `Result` | yes |
| 15 | `rpm::collect_claimed_paths` | root | writes the OS claim set | yes |
| 16 | `go_binary::finalize` | candidate paths from the walk, root, the shared claim set, record owners | entries and the set of main modules | yes |
| 17 | `helm::read` | root, render mode, diagnostics | `Result<Vec<entry>>`; on `Err` a WARN and nothing in the document | no (later slice) |
| 18 | `rpmdb_bdb::read` | root, `include_legacy_rpmdb` | always an empty list (a stub) | no: nothing to move |
| 19 | `maven::finalize` (or `maven::read_with_claims` when the walk gave no paths) | paths from the walk, root, flags, the shared claim set, scan-target name, exclusions | entries and the scan-target coordinate | yes |

Moved: 8 readers (dpkg, apk, alpm, brew, opkg, rpm, go_binary, maven), which are 8 reader calls plus 6 claim-collection calls plus the record-owners call: 15 direct calls. Left: yocto manifest, pants, helm, the `rpmdb_bdb` stub.

## Found

- `--include-legacy-rpmdb` (and `WAYBILL_INCLUDE_LEGACY_RPMDB`) is documented as enabling the Berkeley DB rpm database reader. `rpmdb_bdb::read` ignores both arguments and returns nothing, so the flag has no effect. Not changed here.

## SC-003 count

| | Base (`d3793c98`) | Branch |
|---|---|---|
| Readers `read_all` calls directly | 12 (dpkg, apk, pacman, Homebrew, opkg, yocto manifest, pants, rpm, go_binary, helm, the `rpmdb_bdb` stub, maven) | 4 (yocto manifest, pants, helm, the stub) |
| Lines in `package_db/mod.rs` that call a moved reader (reads, claim collection, record owners, walker registration, path extraction) | 20 | 0 |
| Fields of `SharedPilotOutput` | 3 | 1 (`catalog`) |
| Readers on the cataloger interface | 29 | 37 |

The 20 base lines are copied into `tests/cataloger_reachability.rs` as the control for the search that now finds none.
