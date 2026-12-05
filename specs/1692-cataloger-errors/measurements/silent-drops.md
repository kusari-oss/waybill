# Whole-reader results dropped without the document saying so (T005)

Method: every log message in `waybill-cli/src/scan_fs/package_db/`, `scan_fs/catalog/` and `scan_fs/mod.rs` matching `falling back to empty | skipping … reader | emitting zero | failed; | read failed | not in the document`, each read in place and classified. File:line at `67ecc702`.

## Whole-reader drops: 9

| # | Where | What is dropped | Level | Reachable in a released binary? |
|---|---|---|---|---|
| 1 | `package_db/mod.rs:2026` | every npm entry, on one v1 `package-lock.json` | WARN | yes (measured, baseline (c)). **Fixed by this feature.** |
| 2 | `package_db/mod.rs:2199` | every helm entry, when `helm::read` returns an error | WARN | yes |
| 3 | `package_db/rpm.rs:252` | every rpm entry, when `rpmdb.sqlite` cannot be opened | WARN | yes |
| 4 | `package_db/mod.rs:1777` | every dpkg entry, when `dpkg::read` returns an error | DEBUG ("expected if no dpkg") | yes: an unreadable database and an absent one take the same arm |
| 5 | `package_db/mod.rs:1790` | apk, same shape | DEBUG | yes |
| 6 | `package_db/mod.rs:1811` | pacman, same shape | DEBUG | yes |
| 7 | `package_db/mod.rs:1825` | Homebrew, same shape | DEBUG | yes |
| 8 | `package_db/mod.rs:2742` | one reader, when its registration fails to build | WARN | no (baseline.md). **Recorded by this feature.** |
| 9 | `package_db/mod.rs:2974` | every shared-walker reader, when the registry fails to build | WARN | no: the only causes are a duplicate identifier or a bad constant pattern, both caught by unit tests |

Also recorded by this feature: `catalog/dispatch.rs:151` (an output discarded for an undeclared fact) and `:161` (a returned error); no built-in reaches either today.

Rows 2 to 7 are not fixed here. None of those readers is on the interface; each becomes a recoverable error when its reader moves (slices 2c and 3). Rows 4 to 7 also need the reader to tell "no database" from "a database that could not be read", which is a change to each reader. Row 9 should be recorded when the registry construction is next touched.

## Not whole-reader drops

- **Per-file skips** (one manifest or lockfile unread, the reader continues): `cargo.rs:1906`, `:1916` (one `Cargo.lock`), `pip/uv_lock.rs:257`, `:293`, `npm/bun_lock.rs:491`, `swift/mod.rs:187`, `kotlin_dsl/mod.rs:321`, `nuget/pe_clr.rs:81`, and the per-file `read failed` errors in dart, cocoapods, composer, erlang, scala, haskell, elixir. Some have a document row of their own (haskell's C200 and the unread-manifest reason code); most do not. Out of scope here: a per-file skip is not a cataloger error.
- **Per-entry skips** (one PURL could not be built): `pants/lockfile.rs:563`, `pants_jvm/lockfile.rs:369`, `pants_shell/component_emit.rs:93`, `kotlin_dsl/build_script.rs:256`.
- **Edges, not components**: `golang/legacy.rs:1935` (the transitive-edge resolver failed; edges empty) and `golang/graph_resolver.rs:807`. Graph completeness has reason codes for Go edge coverage.
- **Degraded mode, not a drop**: `helm.rs:445` (render failed; unrendered extraction is used).
- **Legacy standalone `read` functions** in erlang, scala, haskell, rpm_file and ipk_file ("registration() failed — falling back to empty output"): not on the scan path since the shared walker.

## Follow-ups filed (T035)

- npm, skip only the affected project: https://github.com/kusari-oss/waybill/issues/1848
- Outcome and the list above, on the tracking issue: https://github.com/kusari-oss/waybill/issues/1483#issuecomment-7432905761
