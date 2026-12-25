# Where each reader lost the second project (read, not run)

Read on `main` at `8337db7`, partly by a delegated code read, and checked at each line named here. The probe (`base.txt`) shows each effect.

- **npm** (`npm/mod.rs` 651–675): a second main module with the same package URL is folded into the first, `extra_annotations` key by key with the first's winning, `sbom_tier` if unset, and `depends` unioned. `source_path` is never copied. `walk::dedup_npm_main_modules_by_purl` (`npm/walk.rs` 747) would drop a later one too.
- **gem** (`gem.rs` 1457–1479, 1732): every Gemfile's application entry is pushed, then `dedup_gem_main_modules_by_purl` keeps the first and drops the rest.
- **cargo** (`cargo.rs` 2662): a second `Cargo.toml` finds the first's entry and takes branch (a), written to augment a lock entry. It copies no path and records no C341 declaration, which branch (b) does. `dedup_main_modules_by_purl` (1319) would drop a later one.
- **go** (`golang/legacy.rs` 2614): the main module is inserted only when its package URL is new. The `Occupied` arm did nothing, though `merge_shared_module_entry` (2008), used by the module entries above it, unions path and `depends`.
- **pip** (`pip/mod.rs` 541, `keep_manifest_dir_first`) and **maven** (`maven.rs` 5240) keep both paths already.
- **The deduplicator** (`resolve/deduplicator.rs` 382) unions `source_file_paths`, so a loss there would not happen; the readers above lose the path before it.
