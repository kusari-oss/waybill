# Local corpus diff (T019)

`scripts/corpus-diff-local.sh`, macOS arm64, 2026-12-23. HEAD is the working tree (this spec, uncommitted); the base is the merge base `7168698`.

**Result:** exit 1; the goldens of 10 targets differ in all three formats:

| Target | Change | Predicted? |
|---|---|---|
| go-opentelemetry, haskell-aeson, haskell-language-server, maven-guice, pants-example-golang | C105 gains `file-components-unattached: <n>` (C104 already `partial`) | yes |
| npm-express | C104 `complete` → `partial` here, with `file-components-unattached: 1`; on CI's golden it is already `partial` | yes, the code; C104 per host |
| rust-ripgrep | C104 `complete` → `partial`, `file-components-unattached: 7` | yes |
| **hpack-ogmios**, **hpack-ogmios-no-generated-cabal** | C105 gains `file-components-unattached: 6` | **no** |
| **pants-example-javascript** | C104 `complete` → `partial`, `file-components-unattached: 1` | **no** |

**Why three were missed:** the census counted file-tier components in the committed goldens, and these three targets' goldens are filtered to one ecosystem (`tests/corpus_harness_195/js_filter.rs`, #760, #1677): the hpack targets keep only `pkg:hackage/*` components and `pants-example-javascript` only `pkg:npm/*`. So their file-tier components are not in the golden, while the document-scope C105 is. The emitted document holds them: scanning the ogmios checkout directly with the head binary gives 6 file-tier components with no edge (`generate-schema-types.sh`, `exec-from-github.sh`, `cardano-node-ogmios.sh`, `wait-for-sync.sh`, `publish.sh`, `pack.sh`) and C105 `…; file-components-unattached: 6`, the count the golden shows. The change is the intended one; the census should have read the unfiltered documents for filtered targets.

**The runs' failing tests** (against the committed goldens, host effects aside): base `37 passed; 8 failed`, head `36 passed; 9 failed`. The head fails `corpus_pants_example_javascript` and `corpus_rust_ripgrep` (their goldens change) and passes `corpus_npm_express`, whose golden on this host now matches the committed one in C104. The other 7 failures are the same in both (the six NOT COVERED targets and moat).

**NOT COVERED** here: `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`. `nix-closure-slack-web` and `nix-closure-slacklinker` are predicted to gain the code (their committed goldens show 3 and 7 file-tier components with no edge); CI's regeneration decides them all.
