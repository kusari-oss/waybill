# Where cargo's and npm's results go (T002)

Read from `waybill-cli/src/scan_fs/package_db/mod.rs` at `67ecc702`.

| Step | cargo | npm |
|---|---|---|
| Registration (`build_pilot_registry`) | `:2772`, after pip and before kotlin_dsl | `:2789`, after maven and before nuget |
| Registration fails | `register` closure logs and returns `None` (`:2738`); the reader is absent from the registry | same |
| Called (`run_shared_walker_pilot`) | `:3006`, `cargo::extract_paths` then `cargo::finalize(paths, rootfs, include_dev, exclude_set)`; `None` when the registration is absent | `:3032`, `npm::finalize(paths, rootfs, include_dev, scan_mode, exclude_set)`; `None` likewise |
| Returned through | `SharedPilotOutput.cargo: Option<Result<CargoReadOutput, CargoError>>` (`:2649`) | `SharedPilotOutput.npm: Option<Result<Vec<PackageDbEntry>, NpmError>>` (`:2658`) |
| Spliced into `out` (`read_all_with`) | `:2278`: `None` → empty output; `Err` → `?` (the scan stops); entries appended; `divergences` appended to `diagnostics.divergence_records` (`:2284`) | `:2021`: `None` → empty; `Ok` → entries appended; `Err(LockfileV1Unsupported { path })` → one WARN, nothing appended |
| Position in `out` | after the Go and rpm-file readers, before gem | after pip, before the Go reader |

`SharedPilotOutput` has 20 fields (`:2642`–`:2697`).

## The divergence records

`diagnostics.divergence_records` (`package_db/mod.rs:544`) is written only by the cargo splice. Read by `scan_fs/mod.rs:640` (cloned into the scan's own list, which `scan_fs/mod.rs:552` also fills from the per-ecosystem dedup), carried on `ScanResult.divergence_records` (`scan_fs/mod.rs:245`, `:1851`), merged parent-only by `archive/merge.rs:259`, and rendered by `scan_cmd.rs:6124` into `waybill:purl-collisions-detected`.

## The fatal path

`CargoError` → `PackageDbError::Cargo` (`#[from]`, transparent, `:314`) → `ScanError` → anyhow with the context "scan failed for <path>". A test pins that the message appears once in the chain (`scan_fs/mod.rs:3206`, #748). `PackageDbError::Npm` exists and is constructed nowhere in `read_all`.

## Order of events on a failing cargo scan

The error is produced inside the pilot (`:3013`) but returned at `:2281`, after the OS-package readers, pip, npm, the Go reader (which may run subprocesses) and others have run. Once the dispatcher returns a fatal error, the scan stops when the pilot returns, earlier than today. Readers that would have logged between those points no longer do on a failing scan. The error text and exit status are what the baseline compares.
