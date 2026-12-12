# Data model: Cataloger pass hooks, part 3b-2

## `PreJoinState` (extended, `cli/pre_join_passes.rs`)

**New fields:**

| Field | Resource | Filled by |
|---|---|---|
| `nix_closure_status: Option<CatalogerStatus>` | — (read through `PassState::status`) | `execute`, from `ScanResult` (START) |
| `hackage: HackageConfig { lookup_disabled: bool }` | HackageConfig (new, START) | `--no-hackage-lookup` |
| `appended_identities: HashSet<(String, String)>` | AppendedIdentities (new) | `closure-merge` |
| `closure_package_set_available: bool` | ClosurePackageSetAvailable (reused) | `closure-identity` |
| `closure_ecosystem_identity: Option<ConfirmationRecord>` | ClosureEcosystemIdentity (new) | `closure-ecosystem-identity` |
| `closure_contents: Option<ClosureContentsSummary>` | ClosureContents (reused) | `closure-contents` |

The Hackage timeout is `nixpkgs.timeout_secs`, as today (`HttpHackage::new(args.nixpkgs_timeout_secs)`).

**Reused fields with new writers:** `scan_target_kind` (ScanTarget, by `closure-merge`); `nixpkgs_haskell_summary` (by `closure-twin-merge`, C174's adjustment).

**`PassState`:** `INPUTS = &[ReaderId::NIX_CLOSURE]`; `status(NIX_CLOSURE)` returns `nix_closure_status`.

**New `Resource` variants (3):** `HackageConfig`, `AppendedIdentities`, `ClosureEcosystemIdentity`.

## `Network` (changed)

```rust
enum Runner {
    Async(for<'a> fn(&'a mut PreJoinState) -> PassFuture<'a>),
    Blocking(fn(&mut PreJoinState) -> Result<(), PassError>),
}
struct Network { id, reads, writes, switches: &'static [Switch], run: Runner }
```

`is_async()` is `matches!(run, Runner::Async(_))`. `run` calls a `Blocking` runner and returns spec 1720's fatal misuse error for an `Async` one. `run_async` returns an `Async` runner's future, and for `Blocking` the default (a ready future of `run`).

## The list

Spec 1720's 24 passes (with the four `before: [ClosureJoin]` anchors removed), then R1's 8, then `Point(ClosureJoin)`.

## Dispatcher and scan result

- `CatalogOutputs::set_status(id, status)` (`pub(super)`). `finalize_unwalked` calls it with `CatalogerStatus::Deselected` for each cataloger it filters as deselected.
- `ScanResult.nix_closure_status: Option<CatalogerStatus>`, set by `scan_path_with` from the scan-wide outputs' statuses. The archive merge keeps the parent's.

## Validation rules

- **The list:** admitted in its order and ending with `Point(ClosureJoin)`. Only `closure-compilers` declares an input. The async passes are the six network passes that await; `closure-identity` is a network pass but not async.
- **Each join pass returns at once** unless the closure resolved; `closure-merge` also handles a degraded one.
- **Order:** each join pass listed before its data predecessor is refused (`Unprovided` or `Cycle`) or moved back after it.
- **`execute`:** takes back the six values R3 lists, derives the boot-library set, and runs part 3a's list.
