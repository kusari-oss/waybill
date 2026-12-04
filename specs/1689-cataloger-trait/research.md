# Research: spec 1689 (Cataloger trait, slice 1)

Read from the code at `main` `5afd75d2` (v0.20.0) on 2026-12-04. Line numbers are `waybill-cli/src/scan_fs/package_db/mod.rs` unless another file is named. Items marked **to measure** are FR-001/FR-002 tasks, not yet done.

## R1. How a registry reader runs today

`run_shared_walker_pilot` (2694) does three things per reader:
1. `X::registration()` → `Result<ReaderRegistration, anyhow::Error>`, registered with a `ReaderRegistryBuilder`. A failure logs a WARN and the reader yields nothing.
2. One `SharedWalker` run over all registrations.
3. `X::extract_paths(reg)` (or `extract_marker`) reads the reader's state back out of its registration, and `X::finalize(paths, …)` returns its result into one field of `SharedPilotOutput` (38 fields).

`read_all` (1657) then appends each field to `out` at a fixed place.

**Decision:** the trait wraps exactly these three steps. `ReaderRegistration`, the walker and `SharedWalkerContext` are unchanged (FR-018).

## R2. The slice: 15 readers (to confirm, FR-001)

Read for each: its `finalize` signature and its callers outside its own module.

| Reader | `finalize` takes besides paths | Returns | Outside callers |
|---|---|---|---|
| erlang | `_include_dev`, `_exclude_set` (both ignored) | `Vec<PackageDbEntry>` | 3, all in the pilot |
| scala | `rootfs`, `_include_dev`, `_exclude_set` | same | 3 |
| kotlin_dsl | `include_dev`, `exclude_set` (ignored) | same | 3 |
| gem | `rootfs`, `include_dev`, `exclude_set` (both `rootfs` and `exclude_set` ignored) | same | 3 |
| nuget | `rootfs`, `exclude_set` (ignored) | same | 3 |
| pants_shell | `scan_root`, `_exclude_set` | same | 3 |
| cocoapods | `rootfs` | same | 3 |
| composer | `rootfs`, `exclude_set` | same | 3 |
| dart | `rootfs`, `include_dev` | same | 3 |
| nix (flake.lock) | nothing | same | 3 |
| elixir | `rootfs` | same | 3 |
| swift | nothing | same | 3 |
| vcpkg | `scan_root` | same | 3 |
| conan | `scan_root` | same | 3 |
| bazel | `scan_root` | same | 3 |

The three callers are `registration()`, `extract_*()` and `finalize()`, each once, in the pilot. Every input is a `read_all` parameter. None returns a `Result`.

**To measure (FR-001):** per reader, environment variables read on the `finalize` path (a text count finds none in 14; `nix/` has 15 `env::var` sites, expected to be in the eval and closure tiers, not the flake.lock reader), behaviour on unreadable input, and whether anything between the pilot and the splice touches its entries.

**Out of the slice, and why** (same table, read): haskell returns a summary; pip is followed by `collect_record_owners`; cargo returns `Result<CargoReadOutput, CargoError>`; gradle takes `&mut ScanDiagnostics`; npm returns `Result<_, NpmError>`; pants_jvm returns a resolve-summary part; git_submodule returns coverage and directories; installed_lib returns records; cmake takes the submodule reader's output.

## R3. Order is pinned in two places

**Registration order** (pilot): haskell, erlang, scala, ipk_file, [rpm_file], pip, cargo, kotlin_dsl, gradle, gem, maven, npm, nuget, pants_jvm, pants_shell, pants_go, cocoapods, composer, dart, nix, elixir, swift, vcpkg, conan, bazel, cmake, golang, yocto_layers, go_binary.

**Splice order** (`read_all`, the order entries are appended to `out`): … pip (1919), pants_jvm (1948), **pants_shell** (1959), npm (1992), … rpm, ipk, maven, gradle (2207), **kotlin_dsl**, **swift**, **nuget**, cargo, **gem**, **bazel**, cmake, **vcpkg**, **conan**, git_submodule, **cocoapods**, **composer**, **dart**, **nix**, **elixir**, **erlang**, **scala**, haskell (2356). Slice readers in bold: five runs, separated by readers outside the slice.

Splice order is observable: dedup keeps the first of equal-confidence duplicates. Registration order may be observable through the walker census (`report::census`). **To measure:** whether it is.

**Decision:** both orders are kept exactly, by *pinned positions*. A migrated reader's registration and its entries stay at the place they are today; the pilot and `read_all` fetch them from the dispatcher by identifier at that place. A cataloger with no pinned position (any new one, the synthetic one) is registered after the pinned ones and its results are appended at one new place: after the haskell splice and before the cross-reader passes.

**Why not one loop now:** the slice readers interleave with readers outside the slice, so one loop would reorder entries. The pinned positions disappear as their neighbours migrate; after slice 3 the splice is one loop over the list.

**Alternative rejected:** an ordering key on the trait (`fn order() -> u32`). It moves the pin from one visible place to 15 implementations and survives after it is needed.

## R4. The trait

```rust
pub(crate) trait Cataloger: Send + Sync {
    fn id(&self) -> CatalogerId;
    fn registration(&self, ctx: &CatalogContext<'_>) -> anyhow::Result<ReaderRegistration>;
    fn finalize(&self, ctx: &CatalogContext<'_>, registration: &ReaderRegistration)
        -> Result<CatalogOutput, CatalogError>;
}
```

- **`CatalogerId` is the existing `ReaderId`** (`walk_registry/mod.rs:42`), by a type alias. One identifier space; uniqueness is already enforced by `ReaderRegistryBuilder::build` (`ReaderRegistryError`), which FR-011's test exercises.
- **`finalize` receives its own registration,** because that is where the walker left its state (`Arc<dyn Any>`). Each implementation calls its existing `extract_*` and its existing `finalize` body.
- **`registration` takes the context** though no slice reader needs it: `ipk_file` and `rpm_file` already take `rootfs` and a config, so slice 3 needs it and adding a parameter later would touch every implementation.
- **Trait objects** (`&'static dyn Cataloger` in a `const` list). Rejected: an enum of readers (every new reader edits it, against FR-015); generics (no heterogeneous list).
- **Each reader's free `finalize`, `registration` and `extract_*` lose `pub(crate)`** and become private to their module. The compiler then enforces FR-014; the reachability test (FR-014) is the control that the visibility is not widened again.

## R5. `CatalogOutput` and FR-008a

```rust
#[derive(Default)]
pub(crate) struct CatalogOutput { /* private fields */ }
impl CatalogOutput {
    pub(crate) fn from_entries(entries: Vec<PackageDbEntry>) -> Self;
    pub(crate) fn with_components(self, c: Vec<ResolvedComponent>, r: Vec<Relationship>) -> Self;
    pub(crate) fn with_claims(self, claims: PathClaims) -> Self;
}
```

- **Fields are private to the `catalog` module.** A cataloger can only name the kinds it produces, so a new field cannot break one. This is FR-008a by construction.
- **The FR-008a test:** the struct has one extra field under `#[cfg(test)]`. Every test build is then "a build with one more kind", and it compiles with no reader edited.
- **`PathClaims`** holds what the OS readers write through `&mut` today: `paths: HashSet<PathBuf>` and, on unix, `inodes: HashSet<(u64, u64)>`.
- **Where carried kinds go in this slice** (FR-008b):
  - claims are merged into `read_all`'s `claimed` sets at the existing merge point (2100), so `maven::finalize` and `go_binary::finalize` see them as they see `ipk_file`'s;
  - components and relationships are returned on two new `DbScanResult` fields. `scan_path` does not consume them yet: no built-in cataloger produces them, and consuming them is a pass after `read_all` (FR-018). `scan_path` asserts they are empty in debug builds, so the first producer cannot be silently dropped. Consumption is a follow-up (slice 3).
- **OS claims vs other claims:** `read_all` keeps two pairs of sets (`os_claimed_*`, `claimed_*`). The output carries one. Which pair a cataloger's claims join is slice 3's question (the OS readers); here they join `claimed`.

## R6. `CatalogContext`

```rust
pub(crate) struct CatalogContext<'a> {
    pub root: &'a Path,
    pub include_dev: bool,
    pub include_legacy_rpmdb: bool,
    pub scan_mode: ScanMode,
    pub include_declared_deps: bool,
    pub scan_target_name: Option<&'a str>,
    pub exclude_set: &'a ExclusionSet,
    pub no_binary_scan: Option<BinaryScanMode>,
}
```

- `read_all`'s 9 parameters minus `_deb_codename`, which is unused. `read_all(ctx: &CatalogContext<'_>)`.
- **Callers of `read_all`:** `scan_fs/mod.rs` (1), `report/mod.rs` (1) and 6 in `package_db/mod.rs` (tests, **to confirm**).
- **FR-005:** no slice reader is expected to read an environment variable, so no knob moves here (FR-001 confirms). Values `read_all` derives from the environment for other readers (`include_vendored`, the rpm and ipk configs) stay where they are.
- Borrowed, not owned: the exclusion set and root already outlive `read_all`.

## R7. Errors

- No slice reader fails today (all return `Vec`). Their implementations return `Ok` always (FR-010a); unreadable files are logged and skipped inside the reader as now.
- `CatalogError` is a `thiserror` type holding a message and an optional source. The dispatcher, which knows the cataloger, logs `tracing::warn!(cataloger = %id, error = %e, …)` and stores nothing for it (FR-010).
- **A panic in `finalize`** is not caught here. Walker callbacks' panics are already contained by the walker; `finalize` panics propagate today and still do.
- **`registration` failure:** unchanged text and level for existing readers (the pilot's `register` closure and its message stay).

## R8. Stamping (FR-012a)

The dispatcher returns `CatalogOutputs`: results in dispatch order, each a `(CatalogerId, CatalogOutput)`. `take(id)` serves a pinned position; `drain_unpinned()` serves the one new place. The identifier is not copied onto entries.

## R9. Baselines (FR-002, to measure)

- Format goldens: the 34 files, regenerated with the three `WAYBILL_UPDATE_*_GOLDENS` variables, must show `git status` clean.
- Corpus goldens: `public-corpus.yml` dispatch on the branch, `regen_goldens=true`; compare all 87 with `cmp`.
- Scan time: `cargo run -p xtask -- bench` (milestone 669; median of 5, 25% noise budget), at the base commit and at the branch head, same machine, same session.

## R10. What does not change

No new dependency; no flag; no log line; the walker; every reader outside the slice (called as today, arguments read from the context); every pass after `read_all`. `SharedPilotOutput` loses 15 fields (38 → 23).
