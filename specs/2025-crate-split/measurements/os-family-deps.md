# What the OS package family needs (main 4ab99a5e1)

The family is dpkg, opkg, ipk, rpm, rpm_file, rpmdb_sqlite, apk, alpm, brew, brew_licence, Yocto and control_file: 17,638 lines. The census counts `crate::` and `super::` paths, so a few edges may be missed.

**What it uses from outside the family.** The number is references:
- `scan_fs::catalog` (166): `Ownership`, `Tag`, `CatalogContext`, `CatalogOutput`, `CatalogError`, `ClaimKind`, `Owned`, `Cataloger`, `CatalogerId`, `Owner`, `Reason`, `PathClaims`
- `scan_fs::walk_registry` (54): `ReaderRegistration`, `ReaderId`, `SharedWalkerContext`, `ReaderRegistryBuilder`, `SharedWalker`, the two `globset_from_patterns*` functions
- `catalog::losses` (14), `catalog::facts` (10), `walk` (10): `WalkConfig`, `safe_walk`
- `package_db` (13): `PackageDbEntry`, `insert_claim_with_canonical_cached`, `rpm_vendor_from_id`, and `SqliteFile`, a re-export
- smaller helpers: `exclude_path`, `dependency_hints`, `licence_files::attach`, `os_release`, `project_roots`, `declared_attach::relative`, `forge`

**Module level, everything reaches up.** Taken as whole modules, `catalog`, `package_db`, `scan_fs`, `os_release` and the rest each reach `generate` and `cli`: 214k lines in all.

**Item level, three items do.** Taken item by item, the items above reference nothing above them, except:
- `CatalogContext`, which names reader settings (`cargo::configured`, `golang`);
- `SharedWalker`, which calls `report::census`;
- `ReaderId`, 332 lines of plain data listing every reader.

**Who names the family from outside:**
- the `package_db` root (5) and `catalog`, `catalog::context` and `catalog::dispatch` (7): the reader registry;
- `file_hashes`, for rpm and apk (5);
- the binary predicates, for rpm (2);
- `generate` (3, one opkg property key);
- `catalog::facts` (2);
- `installed_lib`, for brew (1).
