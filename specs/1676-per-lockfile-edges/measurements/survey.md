# Reader survey (T002)

What each reader writes as an entry's `source_path`, and how its `depends` names are resolved. The sites are:
- every `source_path:` expression in non-test code under `waybill-cli/src/scan_fs/package_db/`, enumerated by script (no sampling), with each read in context;
- every `format!("path+file://…")` that builds one, which the first pass missed because those sites bind a local `source_path` first. They are the main modules. This second pass found cargo's (`cargo.rs:1011`), the shape in #1761.

## How names resolve today (`scan_fs/mod.rs`)

- A flat `(ecosystem, name)` index where the last insertion wins, plus a spec 1669 folded twin.
- A `"name version"` key is added for **cargo, npm and golang only** (`if ecosystem == "cargo" || ecosystem == "npm" || ecosystem == "golang"`): m087, #262, m233. A `depends` entry written in that form is resolved exactly, whatever the lockfile.
- Pants resolve-scoped entries (#910) resolve within their resolve first.

## `source_path` forms

| form | readers (file:line) | lock scope |
|---|---|---|
| **The lockfile itself** | `cargo.rs:638`, `npm/package_lock.rs:339`, `npm/yarn_lock.rs:1010`, `npm/pnpm_lock.rs:707`, `npm/bun_lock.rs:618,771`, `pip/uv_lock.rs:859`, `pip/poetry.rs:293`, `pip/pipfile.rs:74`, `gem.rs:690,752,798`, `composer.rs:754,841`, `dart.rs:515,613`, `cocoapods.rs:781,857`, `elixir.rs:1198,1343`, `golang/legacy.rs:713,767,1064`, `gradle/lockfile.rs:180`, `swift/lockfile.rs:229`, `pants/lockfile.rs:465,652`, `pants_jvm/lockfile.rs:463,538` | the file |
| **A manifest** (one per project) | `composer.rs:587` (`composer.json`), `dart.rs:423` (`pubspec.yaml`), `erlang.rs:1498,1703,1830`, `haskell.rs:2837,3074` (`.cabal`), `maven.rs` (pom), `npm/walk.rs:271` (`package.json`), `pip/requirements_txt.rs:589`, `kotlin_dsl/*`, `scala.rs` | the file: names resolve within it only if the same file also yields the target entry, otherwise they fall back |
| **A project directory** (`path+file://<dir>`): main modules | `cargo.rs:1011`, `npm/mod.rs:772`, `npm/walk.rs:591`, `gem.rs:1505,1776`, `maven.rs:4404`, `pip/mod.rs:1116,1308`, `nuget/mod.rs:777` | none of its own. A main module maps to the single lockfile of its ecosystem in that directory (research R3) |
| **An installed artifact or database** | `dpkg.rs:341`, `rpm.rs:729`, `apk.rs:352`, `opkg.rs:333`, `alpm`, `brew`, `go_binary.rs`, `rpm_file.rs`, `ipk_file.rs`, `installed_lib/resolve.rs`, `nuget/*` | the file: one database per scan normally, so the result matches today's |
| **A constant** | `helm.rs:174` (`"helm-template-rendered"`) | helm writes no `depends` (`helm.rs:1051`), so it is never consulted |

No non-test reader writes an empty `source_path` for entries that carry `depends`. The `"/lockfile-derived"` value at `npm/walk.rs:886` is test code.

## Consequence for the design (research R2, R3)

Taking an entry's lock scope as `(ecosystem, source_path)` changes a lookup **only** when the same file also holds the named entry. That is exactly "declared within the same lockfile". Every other lookup falls through to today's flat index unchanged:
- manifest-sourced names whose targets come from elsewhere;
- installed-database entries (one database);
- names written as `"name version"`.

A main module whose `source_path` is a `path+file://` directory takes the single lockfile of its ecosystem in that directory, or none.

## T007: readers whose `source_path` cannot serve as a lock scope

None needs a reader change. The main-module directory form is handled by R3's mapping. Per-artifact readers fall back by construction.

## Added at implementation: readers that deduplicated lock entries by PURL

T016 found that the npm reader dropped a second lockfile's entry for a shared PURL. The pattern exists across readers, so every `seen_purls`-style dedup site under `package_db/` was enumerated by script and read in context.

| file:line | what it dedups | change |
|---|---|---|
| `npm/mod.rs` (per-project loop) | lock entries across project roots | per-lockfile key |
| `cargo.rs:2274` | `Cargo.lock` entries across lockfiles | per-lockfile key |
| `composer.rs:338` | `composer.lock` packages | per-lockfile key |
| `dart.rs:283` | `pubspec.lock` entries | per-lockfile key |
| `cocoapods.rs:333` | `Podfile.lock` entries | per-lockfile key |
| `elixir.rs:330` | `mix.lock` entries | per-lockfile key |
| `gem.rs:1208` | `Gemfile.lock` entries | per-lockfile key |
| `erlang.rs:491` | `rebar.lock` entries | unchanged: they carry no dependency names, and erlang dependents are `.app.src` main modules with no lock scope |
| `golang/legacy.rs:673` | go entries | unchanged: golang names resolve by `"name version"` |
| main-module, design-tier, installed-artifact sites (`*:323,348,383,388,392,433,442,1270,…`) | one per PURL | unchanged: no lockfile, so the shared key is the PURL anyway |

The shared key is `lock_scope::reader_dedup_key(purl, source_path)`: `(PURL, lockfile)` for a lockfile entry, the PURL otherwise. The scan-level dedup, which runs after edges are emitted, merges same-PURL entries and unions their sources, as for any reader.
