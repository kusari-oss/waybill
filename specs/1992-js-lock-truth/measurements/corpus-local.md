# T028: `scripts/corpus-diff-local.sh main`, 2026-12-22, macOS arm64

Head is the branch's working tree after US1–US3; base is main `a24256a45`.

**NOT COVERED** (CI checks them): hpack-hs-opentelemetry, hpack-hs-opentelemetry-no-generated-cabal, hpack-hs-temporal-sdk, nix-closure-openai, nix-closure-slack-web, nix-closure-slacklinker.

**Goldens that differ:** `hpack-ogmios` and `hpack-ogmios-no-generated-cabal`, all three formats. Every other covered target is identical.

## hpack-ogmios: not predicted

`predictions.md` predicted no corpus change here, because the committed golden holds no npm component. The harness's goldens are normalised (no orphan reasons, npm components only in compositions), so they hid the population. The prediction should have been made from a scan of the source, which follows.

The source checkout holds two yarn v1 workspaces: `clients/TypeScript` (88 names at two or more versions) and `server/dashboard` (11). Scanned directly with both binaries (`--offline`, fresh `HOME`):

| | base | head |
|---|---|---|
| C105 | `orphaned-components-detected: 174 …; transitive-edges-unresolvable: generic, hackage` | `orphaned-components-detected: 1 …; transitive-edges-unresolvable: generic, hackage` |
| `waybill:orphan-reason` | `dead-lockfile-entry` ×91, `hoisted-unused` ×82, `unowned-archive` ×1 | `unowned-archive` ×1 |
| edges | 2395 | 2393 |

**Edges:**
- **176 removed, 174 added.** Each of the 174 new edges replaces a removed edge from the same dependent to another version of the same name (R6's prediction rule).
- **Every new edge was checked against the lockfiles.** 171 match the dependent's lock entry: its declared range is a descriptor whose entry has that version. The other 3 are main modules (`cardano-ogmios`, `@cardano-ogmios/client`, `@cardano-ogmios/repl`) whose `package.json` declares `@types/node` `^14.14.32`, which the lock resolves to `14.18.63`. On main they pointed at `@types/node@26.0.0` (the `@types/node@*` entry).
- **The 2 unpaired removals** (`chalk@2.4.2 -> escape-string-regexp@4.0.0`, `globals@13.24.0 -> type-fest@0.8.1`) were second, wrong edges. The dependent's entry declares `^1.0.5` and `^0.20.2`, and its correct edge (`1.0.5`, `0.20.2`) is kept.

The golden diff is the same change seen through the harness's normalisation: 3 `package.json` file components are gone from the file-tier compositions (R5), and C105's orphan count drops from 174 to 1.

## npm-express: covered here, but not representative

The cached express checkout holds an untracked `package-lock.json` and `node_modules/` from an install on Sep 5. Express's `.gitignore` covers both, and CI's fresh clone has neither. Locally npm-express is identical, base against head: it is read from that lock, with 369 versioned components. The committed golden, scanned without the lock, has 43 versionless components, of which 8 are exact pins. The prediction stands for CI's regeneration: those 8 gain their versions.
