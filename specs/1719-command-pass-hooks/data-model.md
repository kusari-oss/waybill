# Spec 1719 data model

## `PassError` (changed, `catalog/passes.rs`)

| Field | Type | Meaning |
|---|---|---|
| `kind` | `PassErrorKind` | `Recoverable`: `run_passes` restores the pass's writes, logs one WARN, records `pass-failed` (C255) and continues; the pass must declare `may_fail`. `Fatal`: `run_passes` returns the error at once; no later pass runs, nothing is restored, logged or recorded. |
| `message` | `String` | For the terminal. A fatal error's message is what `main` prints after `Error: `. |

Constructors `PassError::recoverable(message)` and `PassError::fatal(message)`; no other way to build one. `thiserror::Error` with `#[error("{message}")]` and no `source`, so the rendered chain has one line (#748).

**Rule:** a pass that returns a recoverable error without declaring `may_fail` is a programming error (a debug assertion, recorded as `pass-failed` in release builds), unchanged from spec 1704. A pass may return a fatal error without declaring anything.

## `run_passes` (changed)

`fn run_passes<S>(order, state, failures) -> Result<(), PassError>`. Its callers:

| Caller | Place | On `Err` |
|---|---|---|
| `package_db::read_all_with` | `Entries` | `PackageDbError::Pass` (new, transparent) |
| `scan_fs::scan_path_with` (joined entries, components) | `JoinedEntries`, `Components` | `?` through `ScanError::PackageDb` |
| `cli::scan_cmd::execute` | `Command` | `?` into `anyhow`: the scan ends with the message, status 1, no document |

At `Command`, `run_passes` records into a fresh local list, not the state's `Failures`. `execute` appends it to the failure list `finish()` returns, before computing the exit status. Borrowing the list both as a state resource and as `run_passes`' argument is impossible.

## `CommandState` (new, `cli/command_passes.rs`)

`PLACE = Place::Command`, `INPUTS = []`, `Saved = ()`.

**START** (moved or copied in before `run_passes`):

| Resource | Holds | Source |
|---|---|---|
| `Components`, `Relationships` | the lists | `execute`'s locals, moved |
| `NixClosure` | the closure read's result (`Option<Result<ClassifiedClosure, _>>`) | `ScanResult::nix_closure` |
| `ClosureContents` | the closure contents pass's result | the closure join |
| `ClosureCompilers` | `ClosureCompilers::from_closure` | before the join |
| `ClosurePackageSetAvailable` | whether the evaluated package set was read | the closure join |
| `ClosureIfd` | the IFD policy for the security declarations | `--nix-closure` configuration |
| `ClosureConfig` | `--nix-closure`, `--nix-closure-require-root-contents`, `--no-nixpkgs-security`, offline | `ScanArgs`, copied |
| `BootLibraries` | the nixpkgs-haskell boot libraries ∪ the Stack boot names | derived before the list (R1) |
| `CpeMap` | the parsed `--cpe-map` table, or none | parsed at the top of `execute` |
| `RootConfig` | `--root-name`, `--root-version`, `--root-purl-type`, `--no-root-purl`, `--root-purl`, `--root-cpe` | `ScanArgs`, copied |
| `ScanTarget` | the scan target's coordinate, name and kind | `execute`'s locals |
| `Root` | the scan root as given | `execute` |
| `AnchorSeedCandidates`, `SubmoduleAnchors` | the root-anchor seeds and which are submodules | the root-anchor install (before the join) |
| `ResolvedContext` | the exclusion set, file-tier options, deselected set, flags | `execute`, moved |
| `BinaryTestInputsSkipped` | what the resolved phase counts as accounted for | `ScanResult` |
| `Failures` | the cataloger failure list (C255) | `execute`, moved |
| `TestScopeInputs` | `test_scope::Inputs` | `ScanResult` |
| `TierConfig`, `ExcludeScope` | `--tier`, `--exclude-scope` | `ScanArgs`, copied |

**Written by passes** (none in START): `SubjectCpes`, `Selection`, `Seeds`, `EcosystemsWithRoot`, `AddedSeeds`, `AnchorSeeds`, `PropagationSummary`, `RoleScopeSummary`, `ClosureScopeMethod`, `SecuritySummary`, `FileInventoryStats`, `TestScopeCoverage`, `RootOverride`.

**Reused** `Resource` variants: `Components`, `Relationships`, `Root`, `BinaryTestInputsSkipped`. **New:** the other 30.

## `COMMAND_PASSES` (new)

`[Point(ClosureJoin), 17 passes, Point(ResolvedPhase), 7 passes]`. The 24 passes and their reads and writes: research R1. Their outcomes: three may return a fatal error (`root-contents-verdict`, `root-cpes`, `resolved-phase`); none is `may_fail`.

## Summaries (computed from `CommandState` after `run_passes`)

C202, the closure scope method's counts and INFO line, the closure summary and its INFO line, the exit status, the collisions summary, C184's emitted counts, and the source-provenance INFO line (research R8). None is a pass, and none is read by a pass.
