# Reads a scan makes outside its root (plan time, main `07be8bf`, 2026-12-21)

**How:** a grep of `waybill-cli/src` (tests excluded) for reads of `HOME`, `USERPROFILE`, `XDG_*`, and each package manager's cache variable. Each hit was then read and classified. The rows marked *measured* were probed on main with an empty `HOME` against a warm one, on synthetic `waybill-fixture-*` trees. The other rows are code reading, labelled as such.

## A. A package manager's cache, read by a default `sbom scan`

The document changes with the host.

| Reader | Location | What it changes | Status |
|---|---|---|---|
| Gradle cache tier (`gradle/cache_reader.rs::discover_cache`) | `$GRADLE_USER_HOME`, else `$HOME/.gradle/caches/modules-2/files-2.1` | components, edges, tiers, C104 (*measured*, `specify-time.md`) | **closed by this spec** (#2120) |
| Maven (`maven.rs::MavenRepoCache`) | `$M2_REPO`, `$MAVEN_HOME/repository`, `$HOME/.m2/repository` | read only with `--maven-host-repository` | closed by spec 1985 (#2100) |
| Go (`golang/graph_resolver.rs`, `warm_cache.rs`) | `$GOMODCACHE`, `$GOPATH/pkg/mod`, `$HOME/go/pkg/mod` | C104 and three claims (*measured*) | #2129 |
| cargo git checkouts (`cargo/git_checkout.rs`) | `$CARGO_HOME/git/checkouts`, `$HOME/.cargo/git/checkouts` | a git dependency's licence (*measured*) | #2130 |
| cargo registry sources (`cargo.rs::registry_cache_authors`) | `$HOME/.cargo/registry/src/*/<crate>-<version>/Cargo.toml` | a crates.io dependency's `supplier`: `crates.io` with an empty `HOME`, the cached manifest's `authors` with a warm one (*measured*) | **new; issue drafted (T026), to file on Mike's approval** |

## B. Waybill's own cache of a network answer, read offline too

Code reading, not measured. Each is keyed by content or revision and holds what an online scan would fetch. An offline scan with the cache warm can still differ from one with it cold.

| Reader | Location | Override |
|---|---|---|
| Stack snapshot (`haskell/stack_compiler.rs::cache_read`), checked against the lock's sha256 and size; read before the offline check | `$HOME/.cache/waybill/stack-snapshots` | `WAYBILL_STACK_SNAPSHOT_CACHE` |
| nixpkgs Haskell files (`nix/haskell_packages/cache.rs`) | `$HOME/.cache/waybill/nixpkgs` | `WAYBILL_NIXPKGS_CACHE` |
| Binary identity (`scan_fs/binary/identity/cache.rs`) | `$XDG_CACHE_HOME` or `$HOME/.cache/...` | `WAYBILL_IDENTITY_CACHE_DIR` |
| deps.dev and ClearlyDefined disk caches (`enrich/*_disk_cache.rs`) | `$XDG_CACHE_HOME` or `$HOME/.cache/...` | used by the online enrichers; whether an offline scan reads them was not checked |

Out of this spec's scope. Whether class B breaks "one document per commit on every host" is a separate question, for Mike to decide.

## C. Not an `sbom scan` read

- **The m663 cache-probe resolver** (`resolve/resolvers/cache_probe/`): `sbom generate` only. It matches paths a traced build opened, and reads no file.
- **`cli/auto_dirs.rs`:** `waybill trace`'s artifact directories.
- **Reads that are the scan's target:** `podman_source.rs` (the container store), and the nix closure tier's store (`NIX_STORE_DIR`).
