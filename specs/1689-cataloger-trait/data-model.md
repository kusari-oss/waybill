# Data model: spec 1689

All types are `pub(crate)`, in a new module `waybill-cli/src/scan_fs/catalog/`. None is serialised (#1485).

## `CatalogerId`
Alias of `walk_registry::ReaderId` (`&'static str` newtype). Unique among registered catalogers; `ReaderRegistryBuilder::build` rejects a duplicate.

## `CatalogContext<'a>`
Built once per scan by `read_all`'s caller; read-only.

| Field | Type | From `read_all` parameter |
|---|---|---|
| `root` | `&Path` | `rootfs` |
| `include_dev` | `bool` | `include_dev` |
| `include_legacy_rpmdb` | `bool` | `include_legacy_rpmdb` |
| `scan_mode` | `ScanMode` | `scan_mode` |
| `include_declared_deps` | `bool` | `include_declared_deps` |
| `scan_target_name` | `Option<&str>` | `scan_target_name` |
| `exclude_set` | `&ExclusionSet` | `exclude_set` |
| `no_binary_scan` | `Option<BinaryScanMode>` | `no_binary_scan` |

Dropped: `_deb_codename` (unused).

## `CatalogOutput`
What one cataloger found. Fields private; built with `default()`, `from_entries`, `with_components`, `with_claims`. Nothing outside the `catalog` module reads its fields: `read_all` goes through `CatalogOutputs` (below). (The plan named a consuming `into_parts()`; the implementation did not need it, because pinned entries, claims and the remainder are taken at three different places in `read_all`.)

| Kind | Type | Produced in this slice by | Lands in |
|---|---|---|---|
| entries | `Vec<PackageDbEntry>` | the 15 readers, the synthetic cataloger | `out`, at the reader's pinned position, or the unpinned place |
| components | `Vec<ResolvedComponent>` | the synthetic cataloger only | `DbScanResult.catalog_components` |
| relationships | `Vec<Relationship>` | the synthetic cataloger only | `DbScanResult.catalog_relationships` |
| claims | `PathClaims` | the synthetic cataloger only | `read_all`'s `claimed` sets → `DbScanResult.claimed_paths` / `claimed_inodes` |
| *(test builds)* | one extra field | — | FR-008a's control |

Not carried (follow-ups): document facts (#1834), diagnostics (#1483 slice 2).

## `PathClaims`
`paths: HashSet<PathBuf>`; on unix `inodes: HashSet<(u64, u64)>`. `Default` is empty.

## `CatalogError`
`thiserror`. A message and an optional boxed source, built only by `CatalogError::new`. Does not hold the cataloger: the dispatcher adds it. In this feature only test catalogers call `new` (FR-010c).

## `CatalogOutputs`
The dispatcher's result: `Vec<(CatalogerId, CatalogOutput)>` in dispatch order.
- `take_entries(id) -> Vec<PackageDbEntry>`: one cataloger's entries, for its pinned place; empty if it failed, was not registered, or was already taken.
- `take_claims() -> PathClaims`: every cataloger's claims, merged, for the existing claims merge point.
- `finish() -> Remainder { entries, components, relationships }`: the entries of catalogers nobody pinned, and every cataloger's components and relationships, in dispatch order.

Rules:
- A cataloger whose `registration` failed, or whose `finalize` returned an error, has no output (FR-010).
- An output is taken at most once.
- After `read_all` has taken the pinned ones and drained the rest, nothing remains (asserted in debug builds).

## `Cataloger` (trait)
`id`, `registration(ctx)`, `finalize(ctx, registration)`. See `contracts/cataloger.md`.

## `BUILTIN_CATALOGERS`
`&[&dyn Cataloger]`: the 15, in today's pilot finalize order. The one place a new reader of this kind is added (FR-015).

## Changed existing types
- `SharedPilotOutput`: 15 fields removed and `catalog: CatalogOutputs` added (38 → 24).
- New `build_pilot_registry`: the pilot's registration block as a function, so a test can build the production registry (FR-011). It rejects a cataloger list with a repeated identifier before registering anything.
- New `PINNED_CATALOGERS` and `read_all_with(ctx, catalogers)`.
- `DbScanResult`: gains `catalog_components`, `catalog_relationships` (empty for every built-in).
- `read_all`: one parameter.
