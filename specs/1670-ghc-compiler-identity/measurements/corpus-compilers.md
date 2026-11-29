# Compiler components in the closure goldens (main @ 1bcabacb, 2026-11-28)

Command, per target `t`:

    jq -c '[..|objects|select(.name? and (.name|test("^ghc$")))|{name,version,purl,scope,cpe}]|unique|.[]' \
      waybill-cli/tests/fixtures/public_corpus/$t/cdx.json
    jq -r '.metadata.properties[]|select(.name=="waybill:ghc-boot-libraries").value' \
      waybill-cli/tests/fixtures/public_corpus/$t/cdx.json

| target | components named `ghc` | C219 compilers |
|---|---|---|
| nix-closure-moat | `pkg:hackage/ghc@9.10.3`, `pkg:generic/ghc@9.10.3` | ghc-9.10.3, ghc-binary-9.8.4 |
| nix-closure-openai | `pkg:hackage/ghc@9.6.6`, `pkg:generic/ghc@9.6.6` | ghc-9.6.6, ghc-binary-9.2.4 |
| nix-closure-shellcheck | `pkg:hackage/ghc@9.10.3`, `pkg:generic/ghc@9.10.3` (excluded) | ghc-9.10.3, ghc-binary-9.8.4 |
| nix-closure-slack-web | `pkg:hackage/ghc@9.10.3`, `pkg:generic/ghc@9.10.3` | ghc-9.10.3, ghc-binary-9.8.4 |
| nix-closure-slacklinker | `pkg:hackage/ghc@9.10.3`, `pkg:generic/ghc@9.10.3` (excluded) | ghc-9.10.3, ghc-binary-9.8.4 |

Every component has `cpe: null`. All compiler components carry
`waybill:sbom-tier=build`. The other `ghc-*` names (sources, patches, binary
tarballs) are excluded source members with no version.
