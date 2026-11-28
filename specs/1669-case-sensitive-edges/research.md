# Research: Dependency edges keep names that differ only in case

## R1. Where names collide

- **Decision**: the collision is in `normalize_dep_name` (`scan_fs/mod.rs:2572`), whose `_ => name.to_lowercase()` arm keys both `name_to_purl` (~line 961) and `scoped_name_to_purl` (~line 953), and the lookup (~line 1427). The maven `group:artifact` and cargo/npm/golang `name version` extra keys pass through the same function.
- **Rationale**: read in code; to be confirmed by T001 (fixture shows 2 edges on `main`).
- **Alternatives**: fixing in each reader — rejected; readers already emit all four components (#1686).

## R2. Case rule per ecosystem

**Source**: purl-spec `types/<type>-definition.json`, `name_definition.case_sensitive`, commit `224e05d47b2cf81fa17fd5d8d2d4806a172fed70`, copied to `measurements/purl-spec/`. purl-spec states PURL identity, not registry matching, so where it says case-sensitive but a registry may enforce case-insensitive uniqueness, a probe (T003) decides, and the result is recorded in `measurements/probes/`.

| type | purl-spec name | decision | status |
|---|---|---|---|
| hackage | true | Exact | Hackage `QuickCheck` 200, `quickcheck` 404 (probe); #943 already mints case-sensitively |
| maven | true | Exact | Central `guava` 200, `Guava` 404: paths are case-sensitive (probe) |
| golang | true (ns true) | Exact | the proxy keys `!sirupsen/logrus` and `sirupsen/logrus` as separate module paths (probe: both 200, listed separately) |
| npm | true | Exact | `JSONStream` and `jsonstream` are two packages with different `_id`s (probe) |
| cargo | true | Fold | crates.io returns crate `serde` for `Serde` (probe) |
| nuget | true | Fold | the flat container serves only the lowercase ID; `Newtonsoft.Json` 404 (probe) |
| rpm, swift, cocoapods | true | Fold | not probed in this milestone (no public registry gives a direct casing answer); unchanged from `main` |
| pypi | — | PEP 503 | unchanged (FR-005) |
| alpm, apk, brew, composer, deb, github, hex, pub | false | Fold | unchanged |
| bazel, conan, gem, generic, vcpkg | not stated | Fold | no recorded rule → unchanged |
| opkg, helm | no definition | Fold | no recorded rule → unchanged |

A row moves to Exact only when the probe shows two case-differing names can both exist; otherwise Fold. Every Exact row rests on the probe in `measurements/probes/probe.sh` (output `2026-11-28.tsv`).

## R3. Fold-only fallback (FR-006)

- **Decision**: for Exact ecosystems, keep a second index keyed by the folded name, filled with today's last-wins insertion order, and consult it only when the exact key misses. That reproduces today's result exactly for every name that has no exact match.
- **Lookup order**: scoped exact → scoped folded → flat exact → flat folded. A scoped match of any form beats every flat match, as today (resolve isolation, #910); folding never crosses from scoped to flat ahead of a scoped hit.
- **Rationale**: on `main` every lookup is folded, so "fold match when no exact match" is today's behaviour by construction; T001 measures it.
- **Both forms present**: a declaration in either exact case resolves exactly; a third casing (e.g. `QUICKCHECK`) misses exactly and falls back to the folded index, last-wins as today (recorded, not changed).
- **Alternatives**: no fallback — rejected, breaks FR-006 for manifests that differ in case from the registry name.

## R4. Scope of keys

Exact applies to the name part of every key form (`name`, `group:artifact`, `name version`); the version part is untouched (`to_lowercase` of a version is a no-op for most versions but `golang` `+incompatible` and maven qualifiers stay as written).
