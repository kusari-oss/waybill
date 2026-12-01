# Inputs (T001)

Recorded 2026-12-01. The 15 public Haskell corpus targets in `waybill-cli/tests/corpus_harness_195/manifest.rs` (10 non-closure, 5 closure) cover **12 distinct repositories**. Each `-no-generated-cabal` twin shares its sibling's repository and pin.

| target(s) | repository | pin | nixpkgs rev (`flake.lock`) | clone |
|---|---|---|---|---|
| nix-closure-moat | MercuryTechnologies/moat | `d06905558ba6` | `a799d3e3886d` | corpus cache |
| nix-closure-shellcheck | kusari-sandbox/waybill-fixture-nix-shellcheck | `dc4e4509686d` | `a799d3e3886d` | fetched |
| nix-closure-slack-web | MercuryTechnologies/slack-web | `7b46273d3723` | `5ae3b07d8d65` | fetched |
| nix-closure-openai | MercuryTechnologies/openai | `8a357137b9d3` | `2c15aa59df00` | fetched |
| nix-closure-slacklinker | MercuryTechnologies/slacklinker | `72af26a71622` | `5b2c2d84341b` | fetched |
| haskell-aeson | haskell/aeson | `682162c66d26` | none (no `flake.lock`) | corpus cache |
| haskell-security-advisories | haskell/security-advisories | `4dc0b9b921bd` | `567a49d1913c` | corpus cache |
| haskell-language-server | haskell/haskell-language-server | `1b4b3c6bdd2b` | `cbb5cf358f50` | corpus cache |
| hpack-hs-opentelemetry (+ no-generated-cabal) | iand675/hs-opentelemetry | `25f5b2d65744` | `d233902339c0` | fetched |
| hpack-lootbox (+ no-generated-cabal) | serokell/lootbox | `2cd7b1e0fde3` | none | corpus cache |
| hpack-hs-temporal-sdk | mercury/hs-temporal-sdk | `d24313e37a00` | `2bfc08095515` | fetched |
| hpack-ogmios (+ no-generated-cabal) | CardanoSolutions/ogmios | `435189aea2d9` | none | corpus cache |

The clone column says where each repository came from:

- **corpus cache:** `~/.cache/waybill/corpus/<source-id>/<pin>/repo`.
- **fetched:** `git init` + `git fetch --depth 1 <url> <pin>` + `git checkout FETCH_HEAD`, into a fresh scratch directory. `git rev-parse HEAD` equalled the pin for all twelve.

Every nixpkgs revision has `hackage-packages.nix` in `~/.cache/waybill/nixpkgs/<rev>/`; the sha256 of each is in `overlay-pins.json`.
