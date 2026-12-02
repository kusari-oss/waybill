<!--
Produced by:
  python3 -I -B specs/1678-compiler-without-closure/measurements/probe.py \
    --repo <waybill at d1c1380e> --snapshot-cache <dir> --nix-eval \
    haskell-aeson=<checkout> haskell-language-server=<checkout> … (15 targets)
Each checkout is the corpus target's repository at the SHA pinned in
waybill-cli/tests/corpus_harness_195/manifest.rs; the `-no-generated-cabal`
variants were read from the same checkout (their Stack and flake files are
identical). The `nix-closure-*` targets are controls and need no checkout.
Ran twice on 2026-12-01; the two outputs were byte-identical.

Notes added by hand (the probe does not print these):
- hpack-hs-opentelemetry: 85 versionless; 15 + 66 are predicted. The other
  4 (amazonka, amazonka-core, honeycomb, uri-bytestring) are declared by
  instrumentation/amazonka and vendors/honeycomb, which cabal.project lists
  and stack.yaml's `packages:` does not. The lock does not govern them
  (spec 1668's lock_governed_dirs), so they keep today's C151. FR-009 is
  about packages in the Stack project, which these are not.
- haskell-aeson's `with-compiler: ghc` names no release. Research R12 finds
  no versioned `with-compiler:` in the corpus, so nothing is filed.
- hpack-hs-opentelemetry's flake mentions `haskellPackages` only for tooling
  (fourmolu, proto-lens-protoc; lines 95, 124, 147), yet the textual rule
  (research R3) reads it as the project's set. Evaluation gives 9.10.3,
  which agrees with its Stack snapshot here. The general risk is recorded in
  research R3 (addendum).
-->
# probe-before (spec 1678, US1)

- run: 2026-12-01
- table observed: 2026-11-12; releases: 36; union of library names: 49
- evaluation: on, system x86_64-linux

## haskell-aeson

- Hackage components: 61; versionless: 55; by C170: {"(none)": 55}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: no
- `with-compiler:` in cabal.project*: 1 (cabal.project:1: with-compiler: ghc)

## haskell-language-server

- Hackage components: 360; versionless: 39; by C170: {"absent-from-package-set": 1, "compiler-supplied": 32, "nixpkgs-version-violates-requirement": 6}
- versionless `compiler-supplied` (32): Cabal, Cabal-syntax, Win32, array, base, binary, bytestring, containers, deepseq, directory, exceptions, file-io, filepath, ghc-bignum, ghc-boot, ghc-boot-th, ghc-internal, ghc-prim, haddock-library, hpc, integer-gmp, mtl, os-string, parsec, pretty, process, stm, template-haskell, text, time, transformers, unix
- C219 in golden: no; C174 in golden: yes
- flake text: series ['9.14.x', '9.12.x', '9.10.x', '9.8.x', '9.6.x']; package-set reference several ['ghc910', 'ghc912', 'ghc914', 'ghc96', 'ghc98']; `haskellPackages` on lines [70, 76, 77, 82, 104]
- pinned nixpkgs: NixOS/nixpkgs@cbb5cf358f50aa6acc9efd6113b7bcfbc352cd73
- evaluated compiler: not queried (no single set)
- Stack `stack.yaml`: snapshot lts-23.28, compiler key -, custom snapshot compiler -, lock -, locked snapshot - (-), its compiler - → established: none
- Stack `.github/workflows/stack.yaml`: snapshot None, compiler key -, custom snapshot compiler -, lock -, locked snapshot - (-), its compiler - → established: none
- Stack `test/wrapper/testdata/stack-with-dist-newstyle/stack.yaml`: snapshot ghc-9.6.5, compiler key -, custom snapshot compiler -, lock -, locked snapshot - (-), its compiler - → established: ghc-9.6.5 via stack-compiler-resolver (stack.yaml)
- `with-compiler:` in cabal.project*: 0

## haskell-security-advisories

- Hackage components: 248; versionless: 27; by C170: {"compiler-supplied": 27}
- versionless `compiler-supplied` (27): Cabal-syntax, array, base, binary, bytestring, containers, deepseq, directory, directory-ospath-streaming, exceptions, file-io, filepath, ghc-bignum, ghc-prim, haddock-library, integer-gmp, mtl, os-string, parsec, pretty, process, stm, template-haskell, text, time, transformers, unix
- C219 in golden: no; C174 in golden: yes
- flake text: series -; package-set reference haskellPackages; `haskellPackages` on lines [18, 19, 20, 21, 25, 38, 50]
- pinned nixpkgs: NixOS/nixpkgs@567a49d1913ce81ac6e9582e3553dd90a955875f
- evaluated compiler: 9.10.3
- `with-compiler:` in cabal.project*: 0
- against ghc-9.10.3: in the table row 24 of 27; union-only (another series' boot library): directory-ospath-streaming, file-io, haddock-library

## hpack-hs-opentelemetry

- Hackage components: 128; versionless: 85; by C170: {"offline": 85}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: yes
- flake text: series ['9.12.x', '9.10.x', '9.8.x', '9.6.x', '9.4.x']; package-set reference haskellPackages; `haskellPackages` on lines [95, 124, 147]
- pinned nixpkgs: NixOS/nixpkgs@d233902339c02a9c334e7e593de68855ad26c4cb
- evaluated compiler: 9.10.3
- Stack `stack.yaml`: snapshot lts-24.35, compiler key -, custom snapshot compiler -, lock stack.yaml.lock, locked snapshot ['lts', '24', '35.yaml'] (cache), its compiler ghc-9.10.3 → established: ghc-9.10.3 via stack-snapshot (stack.yaml.lock)
- `with-compiler:` in cabal.project*: 0
- against ghc-9.10.3: in the table row 0 of 0; union-only (another series' boot library): -

## hpack-hs-opentelemetry-no-generated-cabal

- Hackage components: 128; versionless: 85; by C170: {"offline": 85}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: yes
- flake text: series ['9.12.x', '9.10.x', '9.8.x', '9.6.x', '9.4.x']; package-set reference haskellPackages; `haskellPackages` on lines [95, 124, 147]
- pinned nixpkgs: NixOS/nixpkgs@d233902339c02a9c334e7e593de68855ad26c4cb
- evaluated compiler: 9.10.3
- Stack `stack.yaml`: snapshot lts-24.35, compiler key -, custom snapshot compiler -, lock stack.yaml.lock, locked snapshot ['lts', '24', '35.yaml'] (cache), its compiler ghc-9.10.3 → established: ghc-9.10.3 via stack-snapshot (stack.yaml.lock)
- `with-compiler:` in cabal.project*: 0
- against ghc-9.10.3: in the table row 0 of 0; union-only (another series' boot library): -

## hpack-hs-temporal-sdk

- Hackage components: 73; versionless: 66; by C170: {"offline": 66}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: yes
- flake text: series ['9.10.x']; package-set reference not-literal; `haskellPackages` on lines [72]
- pinned nixpkgs: NixOS/nixpkgs@2bfc080955153be0be56724be6fa5477b4eefabb
- evaluated compiler: not queried (no single set)
- `with-compiler:` in cabal.project*: 0

## hpack-lootbox

- Hackage components: 73; versionless: 50; by C170: {"(none)": 50}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: no
- Stack `stack.yaml`: snapshot snapshot.yaml, compiler key -, custom snapshot compiler -, lock stack.yaml.lock, locked snapshot ['lts', '19', '21.yaml'] (cache), its compiler ghc-9.0.2 → established: ghc-9.0.2 via stack-snapshot (stack.yaml.lock)
- `with-compiler:` in cabal.project*: 0
- against ghc-9.0.2: in the table row 0 of 0; union-only (another series' boot library): -

## hpack-lootbox-no-generated-cabal

- Hackage components: 73; versionless: 50; by C170: {"(none)": 50}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: no
- Stack `stack.yaml`: snapshot snapshot.yaml, compiler key -, custom snapshot compiler -, lock stack.yaml.lock, locked snapshot ['lts', '19', '21.yaml'] (cache), its compiler ghc-9.0.2 → established: ghc-9.0.2 via stack-snapshot (stack.yaml.lock)
- `with-compiler:` in cabal.project*: 0
- against ghc-9.0.2: in the table row 0 of 0; union-only (another series' boot library): -

## hpack-ogmios

- Hackage components: 102; versionless: 95; by C170: {"(none)": 95}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: no
- `with-compiler:` in cabal.project*: 0

## hpack-ogmios-no-generated-cabal

- Hackage components: 102; versionless: 95; by C170: {"(none)": 95}
- versionless `compiler-supplied` (0): -
- C219 in golden: no; C174 in golden: no
- `with-compiler:` in cabal.project*: 0

## nix-closure-moat

- Hackage components: 195; versionless: 0; by C170: {}
- versionless `compiler-supplied` (0): -
- C219 in golden: yes; C174 in golden: yes
- `with-compiler:` in cabal.project*: 0

## nix-closure-openai

- Hackage components: 298; versionless: 0; by C170: {}
- versionless `compiler-supplied` (0): -
- C219 in golden: yes; C174 in golden: yes
- `with-compiler:` in cabal.project*: 0

## nix-closure-shellcheck

- Hackage components: 382; versionless: 0; by C170: {}
- versionless `compiler-supplied` (0): -
- C219 in golden: yes; C174 in golden: no
- `with-compiler:` in cabal.project*: 0

## nix-closure-slack-web

- Hackage components: 334; versionless: 0; by C170: {}
- versionless `compiler-supplied` (0): -
- C219 in golden: yes; C174 in golden: yes
- `with-compiler:` in cabal.project*: 0

## nix-closure-slacklinker

- Hackage components: 428; versionless: 0; by C170: {}
- versionless `compiler-supplied` (0): -
- C219 in golden: yes; C174 in golden: yes
- `with-compiler:` in cabal.project*: 0

## Predicted golden changes (offline corpus scan)

Compared against the regenerated goldens in T043. The Nix-evaluation path does not run offline, so it is not predicted here; T044 measures it.

- haskell-aeson: unchanged
- haskell-language-server: C219 added {"compilers":{},"project":null,"reason":"not-requested","schema":1,"source":null,"system":null,"table":"2026-11-12"}
- haskell-security-advisories: C219 added {"compilers":{},"project":null,"reason":"not-requested","schema":1,"source":null,"system":null,"table":"2026-11-12"}
- hpack-hs-opentelemetry: pkg:hackage/QuickCheck C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/aeson C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/async C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/attoparsec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/base -> @4.20.2.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/bytestring -> @0.12.2.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/case-insensitive C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/clock C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/co-log-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/conduit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/containers -> @0.7, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/criterion C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/crypton-connection C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/crypton-x509 C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/crypton-x509-store C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/deepseq -> @1.5.0.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/directory -> @1.3.8.5, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/either C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/exceptions -> @0.10.9, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/fast-logger C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/filepath -> @1.5.4.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/gogol-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/grapesy C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hashable C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hspec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hspec-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hspec-discover C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hspec-hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/http-client C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/http-client-tls C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/http-conduit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/http-types C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/hw-kafka-client C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/iproute C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/katip C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/libyaml C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/microlens C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/monad-logger C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/mtl -> @2.3.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/mysql C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/network C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/network-bsd C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/persistent C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/persistent-mysql C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/persistent-postgresql C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/persistent-qq C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/postgresql-libpq C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/postgresql-simple C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/pretty-hex C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/primitive C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/process -> @1.6.26.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/random C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/resource-pool C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/resourcet C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/scientific C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/stm -> @2.5.3.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/tagged C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/tasty C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/tasty-bench C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/tasty-hunit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/template-haskell -> @2.22.0.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/text -> @2.1.3, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/time -> @1.12.2, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/tls C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/transformers -> @0.6.1.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/unagi-chan C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/unix -> @2.8.7.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry: pkg:hackage/unliftio C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/unliftio-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/unordered-containers C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/vault C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/vector C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/vector-builder C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/wai C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/wai-extra C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/warp C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/yaml C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/yesod-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/yesod-persistent C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: pkg:hackage/zlib C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry: C219 added {"compilers":{"ghc-9.10.3":"in-table"},"evidence":"stack.yaml.lock","project":"ghc-9.10.3","schema":1,"source":"stack-snapshot","system":"x86_64-linux","table":"2026-11-12"}
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/QuickCheck C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/aeson C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/async C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/attoparsec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/base -> @4.20.2.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/bytestring -> @0.12.2.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/case-insensitive C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/clock C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/co-log-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/conduit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/containers -> @0.7, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/criterion C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/crypton-connection C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/crypton-x509 C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/crypton-x509-store C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/deepseq -> @1.5.0.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/directory -> @1.3.8.5, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/either C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/exceptions -> @0.10.9, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/fast-logger C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/filepath -> @1.5.4.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/gogol-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/grapesy C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hashable C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hspec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hspec-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hspec-discover C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hspec-hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/http-client C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/http-client-tls C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/http-conduit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/http-types C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/hw-kafka-client C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/iproute C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/katip C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/libyaml C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/microlens C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/monad-logger C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/mtl -> @2.3.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/mysql C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/network C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/network-bsd C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/persistent C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/persistent-mysql C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/persistent-postgresql C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/persistent-qq C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/postgresql-libpq C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/postgresql-simple C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/pretty-hex C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/primitive C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/process -> @1.6.26.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/random C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/resource-pool C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/resourcet C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/scientific C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/stm -> @2.5.3.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/tagged C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/tasty C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/tasty-bench C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/tasty-hunit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/template-haskell -> @2.22.0.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/text -> @2.1.3, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/time -> @1.12.2, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/tls C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/transformers -> @0.6.1.1, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/unagi-chan C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/unix -> @2.8.7.0, C218 ghc-9.10.3, tier source, no C151/C170
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/unliftio C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/unliftio-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/unordered-containers C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/vault C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/vector C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/vector-builder C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/wai C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/wai-extra C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/warp C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/yaml C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/yesod-core C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/yesod-persistent C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: pkg:hackage/zlib C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-hs-opentelemetry-no-generated-cabal: C219 added {"compilers":{"ghc-9.10.3":"in-table"},"evidence":"stack.yaml.lock","project":"ghc-9.10.3","schema":1,"source":"stack-snapshot","system":"x86_64-linux","table":"2026-11-12"}
- hpack-hs-temporal-sdk: C219 added {"compilers":{},"project":null,"reason":"not-requested","schema":1,"source":null,"system":null,"table":"2026-11-12"}
- hpack-lootbox: pkg:hackage/aeson C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/aeson-better-errors C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/ansi-terminal C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/array -> @0.5.4.0, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/async C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/base-noprelude C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/base16-bytestring C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/bytestring -> @0.10.12.1, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/caps C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/containers -> @0.6.4.1, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/cryptonite C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/data-default C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/dependent-map C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/dependent-sum C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/dlist C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/exceptions -> @0.10.4, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/fmt C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/hslogger C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/hspec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/lens C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/lifted-async C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/memory C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/microlens C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/microlens-th C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/monad-control C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/mtl -> @2.2.2, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/network C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/optparse-applicative C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/random C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/reflection C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/safe-exceptions C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/singletons C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/singletons-base C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/stm -> @2.5.0.0, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/tagged C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/tasty C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/tasty-discover C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/tasty-hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/tasty-hspec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/tasty-hunit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/text -> @1.2.5.0, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/text-icu C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/time -> @1.9.3, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox: pkg:hackage/universum C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/unordered-containers C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/validation C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/vinyl C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/yaml C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: pkg:hackage/zeromq4-haskell C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox: C219 added {"compilers":{"ghc-9.0.2":"in-table"},"evidence":"stack.yaml.lock","project":"ghc-9.0.2","schema":1,"source":"stack-snapshot","system":"x86_64-linux","table":"2026-11-12"}
- hpack-lootbox-no-generated-cabal: pkg:hackage/aeson C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/aeson-better-errors C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/ansi-terminal C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/array -> @0.5.4.0, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/async C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/base-noprelude C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/base16-bytestring C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/bytestring -> @0.10.12.1, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/caps C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/containers -> @0.6.4.1, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/cryptonite C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/data-default C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/dependent-map C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/dependent-sum C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/dlist C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/exceptions -> @0.10.4, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/fmt C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/hslogger C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/hspec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/lens C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/lifted-async C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/memory C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/microlens C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/microlens-th C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/monad-control C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/mtl -> @2.2.2, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/network C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/optparse-applicative C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/random C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/reflection C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/safe-exceptions C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/singletons C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/singletons-base C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/stm -> @2.5.0.0, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/tagged C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/tasty C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/tasty-discover C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/tasty-hedgehog C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/tasty-hspec C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/tasty-hunit C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/text -> @1.2.5.0, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/text-icu C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/time -> @1.9.3, C218 ghc-9.0.2, tier source, no C151/C170
- hpack-lootbox-no-generated-cabal: pkg:hackage/universum C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/unordered-containers C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/validation C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/vinyl C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/yaml C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: pkg:hackage/zeromq4-haskell C151 -> 'declared in .cabal / package.yaml; the Stack snapshot sets its version, and snapshot package lists are not read'
- hpack-lootbox-no-generated-cabal: C219 added {"compilers":{"ghc-9.0.2":"in-table"},"evidence":"stack.yaml.lock","project":"ghc-9.0.2","schema":1,"source":"stack-snapshot","system":"x86_64-linux","table":"2026-11-12"}
- hpack-ogmios: unchanged
- hpack-ogmios-no-generated-cabal: unchanged
- nix-closure-moat: unchanged (FR-010)
- nix-closure-openai: unchanged (FR-010)
- nix-closure-shellcheck: unchanged (FR-010)
- nix-closure-slack-web: unchanged (FR-010)
- nix-closure-slacklinker: unchanged (FR-010)

## Inputs

- `de1b9260ea0821dea1c9ad6240637bce6509349196d84d3fa199ed06ab7b8754` boot-library table
- `f5f2840bbcb0272cd617ef48b491a6a335b408d195c1a9d9608dafbe3704ab6d` golden haskell-aeson
- `4eb92b9813a8fe9e394fc6b4f0ea065195cbda48f2ce2960f6b59d8ee40bea1c` golden haskell-language-server
- `18f4d09a5598f87ebd3cf1e4603371ffc2e88e91f68c398414e833ca2f28b7bf` flake.nix
- `ec59b84c519bb82ac7d6efb0dfa70405259efc1b2879b8b0587bd30b0e6f1104` flake.lock
- `26e0112ca5c486d7d6089659e12e65f14b0fa4e5133583bfc66892eb15d1c59b` ./stack.yaml
- `780c54495783391ffc21b3c052873b36a91ccef0d1e8871e531f044f775e0ed8` .github/workflows/stack.yaml
- `93cf5c72b4b3a9d65d49e883e4ba62305aee7a3a84f4ce764b04b6ebddffa8b5` test/wrapper/testdata/stack-with-dist-newstyle/stack.yaml
- `e6628d395430a9a1878db20035e830fba1df824581f928c7609b77f89181ead1` golden haskell-security-advisories
- `d07f7bc6a0ce70439fb034f67e7228798e41d405b9da6ea8effb788f7e9708ff` flake.nix
- `078c69835b0319e46226f592804e1a455a11ac8a2596cc1bd8c583dedf15a2cb` flake.lock
- `3ce568e493047f5767a2f427386b4d273fe68881f8556f8264a2fc3050c5fd1d` golden hpack-hs-opentelemetry
- `f6abd3d4fa1788184d32d9297c6f09a13e85574f7c37e0c5f81e2a0fd36a2d6c` flake.nix
- `c737bd39d059369d70cd2f7db9ffd7fa7716a30301e253963d84defa072bdf89` flake.lock
- `2ed677c6132e5477248945804c9466435744e293f0a692070b8413d43541401b` ./stack.yaml
- `04b3496d501cb9439f739fa8eaa20002aa904b3ea7ad376877fdf062d8c35fc6` ./stack.yaml.lock
- `6406d8039dd538f18fc0d242f01c7066ee386d81ba3c8751b914ac1ae193ec5d` snapshot ['lts', '24', '35.yaml']
- `555c067f253ef146c858895961de80db45520c44e0e3e396d0a53d1b697700f2` golden hpack-hs-opentelemetry-no-generated-cabal
- `f6abd3d4fa1788184d32d9297c6f09a13e85574f7c37e0c5f81e2a0fd36a2d6c` flake.nix
- `c737bd39d059369d70cd2f7db9ffd7fa7716a30301e253963d84defa072bdf89` flake.lock
- `2ed677c6132e5477248945804c9466435744e293f0a692070b8413d43541401b` ./stack.yaml
- `04b3496d501cb9439f739fa8eaa20002aa904b3ea7ad376877fdf062d8c35fc6` ./stack.yaml.lock
- `6406d8039dd538f18fc0d242f01c7066ee386d81ba3c8751b914ac1ae193ec5d` snapshot ['lts', '24', '35.yaml']
- `159cc58350994c9b0756a90b6dcfaa2296173f5fafb499096e1886ff90cb0b7e` golden hpack-hs-temporal-sdk
- `4a6a1644a29371fb1bdd9f1103e66f83beed14772ca7659419221bb54994ad44` flake.nix
- `6aa824292091f584514b2a1966411c215381fd72417e096a678063075b2ceec5` flake.lock
- `1ff8841be68a911b708fada6c06c58ced51e203da098626d0e69bbdaced4b606` golden hpack-lootbox
- `bc9b25316cd3a4ebd8c1a0715f5ae7fd3a7612f32aba1fe6187618d64a41789f` ./stack.yaml
- `a7ff09e7b03abf0a718c9fc59b14a6c720ec8a33ff31b6332f25c442f1f1cd7f` ./stack.yaml.lock
- `17179d1316dd0edb4634d42adc6c4fd07f5cbf7733d9afe9ba21988e9ef5433a` ./snapshot.yaml
- `fe8926aaa3f05bb1a0a82551d2e221f267726fe73ac369d74f7b909d45b92fba` snapshot ['lts', '19', '21.yaml']
- `f4856e5f9c6d027aa803f0fb398800569416d037027a2a3788ddc4af561bc006` golden hpack-lootbox-no-generated-cabal
- `bc9b25316cd3a4ebd8c1a0715f5ae7fd3a7612f32aba1fe6187618d64a41789f` ./stack.yaml
- `a7ff09e7b03abf0a718c9fc59b14a6c720ec8a33ff31b6332f25c442f1f1cd7f` ./stack.yaml.lock
- `17179d1316dd0edb4634d42adc6c4fd07f5cbf7733d9afe9ba21988e9ef5433a` ./snapshot.yaml
- `fe8926aaa3f05bb1a0a82551d2e221f267726fe73ac369d74f7b909d45b92fba` snapshot ['lts', '19', '21.yaml']
- `b00ff039f161539ab28bddc99ced44840735dda84a1c10f72940970fde362fbb` golden hpack-ogmios
- `b2f8944ec6965fd00882e7ee10a7b5a2071c16add5fecd74862933e6c8c18492` golden hpack-ogmios-no-generated-cabal
- `7af723d3801253637ab4b985f100e85215c64afa2688595f360a04130a224a33` golden nix-closure-moat
- `16b13dfc0fb9b47dc0cafd36178bfe336577528975e1bbf1887eb67e26db32e7` golden nix-closure-openai
- `3334c7240980bb4c745488695cf27335b11ef5614b91894dec05401066f39bed` golden nix-closure-shellcheck
- `c87e47af0aae55c4c2d2ab8697191d07d9f16510d9cf8493a2f06a0dd88bc043` golden nix-closure-slack-web
- `e5fac86ec54892fd9069efffbec8d6cf168480d3f94535953abca1e4789d059f` golden nix-closure-slacklinker
