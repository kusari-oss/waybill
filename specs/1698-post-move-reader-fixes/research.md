# Research: three fixes after the reader moves

Read at `5da4d0a5`. "Read" means read in the code; each is measured in phase 1 before any code.

## R1. npm: where the scan-wide skip comes from, and what to return instead

- `npm/mod.rs` loops over project roots. For each it reads `package-lock.json` and, on `lockfileVersion` 1, returns `NpmError::LockfileV1Unsupported`, the enum's only variant. The cataloger's `finalize` turns that into a recoverable `CatalogError` at the lockfile; the dispatcher discards the cataloger's output and records one C255 entry.
- After the check, a project goes through tiers: A (a lockfile: package-lock, else pnpm, else bun, else yarn), B (a `node_modules` walk when A gave nothing), C (the root `package.json` fallback when A and B gave nothing). Tier C looks at what earlier projects produced.

**Decision**: on version 1 the reader records the lockfile's path, skips the package-lock branch of tier A for that project, and continues. The cataloger returns `CatalogOutput::from_entries(entries).with_known_gap(gap, path)` once per skipped lockfile, where `gap` is the `KnownGap` of `Reason::UnsupportedLockfileVersion`. `NpmError` is removed.

**Rationale**: "as if the file were absent" (clarify 1) is exactly "skip that branch": the other lockfiles, the installed tree and the manifest fallback then apply as they do for a project that never had one.

**Alternatives**: return `Err` plus a side channel for entries (two ways to say one thing); a document fact listing skipped files (a new row; rejected at clarify).

**New on the interface**: `KnownGap` and `with_known_gap(gap, file)`. The dispatcher appends a `CatalogFailure { cataloger, reason, file }` per record and keeps the output. The cataloger is not added to the `lost` or `degraded` sets, because its facts and entries are present; a consumer's input from it is `Present`. The method takes a `KnownGap`, a value only a known-gap reason can produce (`Reason::as_known_gap`), so a failure reason cannot be passed: a failure with partial output is #1864's design, not this one.

**What already follows from a C255 known gap with a file** (to confirm by measurement, not change): reason code `cataloger-input-unsupported: npm`, npm `incomplete` in compositions and the SPDX equivalents, graph completeness `partial`, the root's dependency claim lowered, and spec 1695 placing the loss at the lockfile's directory.

## R2. What "no lockfile" gives today (FR-003)

Not known from reading with enough confidence to predict: it depends on tier B and tier C and on whether another project in the scan has a lockfile. Phase 1 scans each tree twice, with the version 1 lockfile present and removed, and the second is the prediction for the first.

## R3. Exit status

- `sbom scan` returns `Ok(())` from `scan_cmd::execute` and `sbom_cmd` returns `ExitCode::from(0)`. An error propagates through `anyhow` and the process exits 1. `clap` exits 2 on a usage error. The `--timeout` watchdog exits 124.
- Other subcommands use 1, 2 and 4 for their own meanings; they are not scans.

**Decision**: flag `--fail-on-lost-reader` on `sbom scan`, variable `WAYBILL_FAIL_ON_LOST_READER` (`1`/`true`, the spelling the other boolean variables use). Status **3**, the lowest value the scan command does not use, subject to FR-005's measurement. `scan_cmd::execute` returns the status; the decision is one function over the final `cataloger_failures`, an exhaustive match on `failures::Loss`: `Failure` and `KnownGap` give 3, `InputUnavailable` alone gives 0 (it never occurs alone; the match still states it).

**Where**: after every document is written, so the documents exist whatever the status. Under `--split` the same list feeds every document, so one decision covers them.

**Rationale for the name**: the docs call these "lost readers" since spec 1695; `--strict` says nothing about what is strict.

**Alternatives**: a global flag (it would be accepted by commands that cannot honour it); two statuses (rejected at clarify).

## R4. Erlang

- The reader emits one main module per `*.app.src` with `source_path` set to that file.
- `root_selector::own_directory` derives a project's directory from the first source path through `workspace_root::derive_workspace_root`, unless the component carries the internal annotation `waybill:manifest-dir` (a `path+file://` marker), which cargo main modules do. The annotation is filtered from every document.
- `derive_workspace_root` has two other callers: the detected-workspaces list (`scan_fs/mod.rs`) and declared-dependency attachment (`declared_attach.rs`). `--split` has its own rule (`split::subproject_dir`).

**Decision**: the Erlang reader sets `waybill:manifest-dir` on a main module whose `*.app.src` is in a directory named `src`, to that directory's parent. Otherwise no hint, and the derived directory stays the file's parent.

**Rationale**: it changes root inference only, which is what #1866 reports, and no document of a tree without a lost reader. Changing `derive_workspace_root` for Erlang would move the detected-workspaces list on every Erlang tree.

**Reported, not changed**: what the other three places give for an Erlang project (FR-001). If they are wrong they are filed.

## R5. Trees and baselines

Written by the tests, `waybill-fixture-*` names: npm v3 + v1 in both walk orders (directory names chosen so each sorts first once); lone v1; v1 beside a `yarn.lock`; v1 workspace root with a member; two v1 projects; the same trees with the v1 lockfile removed (the predictions); an Erlang project in a subdirectory with a loss beside `src/` (the loss is a lone version 1 `package-lock.json` with no `package.json`, in a subdirectory of the Erlang project outside `src/`, chosen so that it produces no npm component or main module before or after the npm change; phase 1 confirms that before the tree is used); an Erlang umbrella; a tree with none of these.

Committed trees that change are searched for in phase 1 (FR-006): spec 1692's and spec 1695's baselines hold a lone v1 lockfile.

## R6. Corpus

FR-004 searches the 28 corpus targets' cached checkouts and the 17 census targets for a version 1 `package-lock.json`. If one is found its goldens will change and the change is predicted before the code; if none, the 87 goldens are expected byte-identical.
