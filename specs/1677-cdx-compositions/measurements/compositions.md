# Compositions against what the document knows (US1 record)

Probe: `compositions.py` (sha256 `45c55080be0e967c64023798cb50dabe964ed90076dad240f1ae5fbe762f8ab4`), run 2026-12-01T15:03:22+00:00 over the 28 committed targets listed in [inputs.md](inputs.md), each golden's sha256 recorded in `compositions.json`. Every value read from a golden is waybill output. Code survey: [survey.md](survey.md).

## Positive control (T004)

Three synthetic trees scanned with `281428cd`, `--offline`, all three formats:

| tree | probe reports | expected |
|---|---|---|
| `pyproject.toml`, two dependencies, no lockfile | pypi: 2 design-tier, emitted `assemblies: complete`, D1; E1 `["pypi"]`, predicted `unknown` and E1 `[]` | #1766 |
| `package.yaml`, two dependencies | hackage: 2 design-tier, in no composition (D3), predicted `unknown` | #1765 |
| `Cargo.toml` + `Cargo.lock` | cargo: emitted = predicted in both halves; E1 unchanged | control |

## Totals (from `compositions.json`)

| measure | value |
|---|---|
| documents | 28 |
| documents with D1 (`complete` over an unresolved design-tier declaration) | 1 (`npm-express`, npm) |
| documents with D2 (`complete` while `manifest-unread` / `project-discovery-scope` names it) | 0 |
| documents with D3 (a group in no composition) | 25 |
| documents with D5 (`complete` while only the analyzed-tier cause names it) | 1 (`image-postgres16`, golang BuildInfo; correct, kept) |
| non-root components in no composition's `assemblies` | 10,899 |
| groups whose `assemblies: complete` is withdrawn | 1 (`npm-express` npm) |
| groups **newly** `assemblies: complete` | 7 (none in `nix-closure-*` documents: 0) |
| groups **newly** `dependencies` complete | 5 |
| unfiltered documents whose E1 list changes | 8, of which 1 is a reorder only (`go-opentelemetry`, `["pypi","golang"]` → sorted) |
| covered-today groups whose emitted `dependencies` claim the probe's reachability model fails to reproduce | **0** (the model is checked against every covered group) |
| versionless non-design components | 5,448 (see below) |

D1 in the corpus is npm, not pypi. `npm-express` has 43 design-tier npm declarations and one source-tier demoted main module, and that main module is what puts npm on the list. No corpus target has #1766's pyproject shape; the control above is its evidence.

The 7 new `assemblies: complete` groups are github forge sources (`haskell-language-server`, `haskell-security-advisories`), bazel (`maven-guice`), and the Pants resolve namespaces (`pkg:generic/...?pants-namespace=`, four pants targets). Each comes from the default evidence rule for ecosystems outside the nine, kept at T006. 

## Decisions at the T006 checkpoint

The first run of the rule as planned predicted 21 new `assemblies: complete` groups, 14 of them in the five `nix-closure-*` documents, and 13 new `dependencies: complete` groups, 8 of them in closure documents. All five closure documents carry `closure-declarations-unconsulted` and `closure-contents-unread`, which milestones 1278 and 1378 already treat as "a dependency may exist that was not looked at" for the root claim. Reported to the user; decided:
1. The closure read-gap codes make **every** ecosystem in the document not `assemblies: complete` (research R3).
2. They also withhold every per-ecosystem `dependencies` claim, in CycloneDX and SPDX 3 (research R4, spec FR-006).
3. The default evidence rule for ecosystems outside the nine stays.

With these, closure documents gain coverage and no new `complete` claim.

## Versionless components that are not design-tier (spec FR-004's conditional case)

All 5,448 are versionless by nature, not unresolved declarations:
- closure fragments and sources: patches and source store paths, `pkg:generic/<name>-sha256.<hash>` (1,087 on `nix-closure-moat`);
- Pants resolve namespaces: `pkg:generic/python-default?pants-namespace=python`;
- one binary identified only by hash: `pkg:generic/gosu?file-sha256=…` (`image-postgres16`).

All 5,448 are `pkg:generic`, and 0 carries `waybill:unresolved-reason` (checked over every golden, not sampled). Eight more versionless components are hackage main modules, which are project components and outside the rule. Decision, per FR-004: **no separate case**; they are treated by their tier like any other component.

## Per-group predicted change

| document | group | n | tiers | emitted `assemblies` | reason codes naming it | case | predicted `assemblies` | predicted `dependencies` complete (emitted) |
|---|---|---|---|---|---|---|---|---|
| go-opentelemetry | file-tier | 1 | None 0 | none | — | D3 | unknown | False (False) |
| haskell-aeson | file-tier | 2 | None 0 | none | — | D3 | unknown | False (False) |
| haskell-aeson | hackage | 61 | design 61 | none | transitive-edges-unresolvable | D3 | unknown | False (False) |
| haskell-language-server | file-tier | 29 | None 0 | none | — | D3 | unknown | False (False) |
| haskell-language-server | generic | 2 | design 2 | none | transitive-edges-unresolvable | D3 | unknown | False (False) |
| haskell-language-server | github | 4 | source 4 | none | — | D3 | complete | True (False) |
| haskell-language-server | hackage | 360 | design 45, source 315 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| haskell-language-server | pypi | 4 | design 4 | none | transitive-edges-unresolvable | D3 | unknown | False (False) |
| haskell-security-advisories | github | 3 | source 3 | none | — | D3 | complete | False (False) |
| haskell-security-advisories | hackage | 248 | design 33, source 215 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| hpack-hs-opentelemetry (filtered) | hackage | 128 | design 87, source 41 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| hpack-hs-opentelemetry-no-generated-cabal (filtered) | hackage | 128 | design 87, source 41 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| hpack-hs-temporal-sdk (filtered) | hackage | 73 | design 73 | none | transitive-edges-unresolvable | D3 | unknown | False (False) |
| hpack-lootbox (filtered) | hackage | 73 | design 50, source 23 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| hpack-lootbox-no-generated-cabal (filtered) | hackage | 73 | design 50, source 23 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| hpack-ogmios (filtered) | hackage | 102 | design 102 | none | transitive-edges-unresolvable | D3 | unknown | False (False) |
| hpack-ogmios-no-generated-cabal (filtered) | hackage | 102 | design 102 | none | transitive-edges-unresolvable | D3 | unknown | False (False) |
| image-postgres16 | file-tier | 117 | None 0 | none | — | D3 | unknown | False (False) |
| image-postgres16 | generic | 1 | analyzed 1 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| maven-guice | bazel | 2 | source 2 | none | — | D3 | complete | False (False) |
| maven-guice | file-tier | 13 | None 0 | none | — | D3 | unknown | False (False) |
| nix-closure-moat | generic | 1451 | build 1451 | none | — | D3 | incomplete | False (False) |
| nix-closure-moat | github | 1 | source 1 | none | — | D3 | incomplete | False (False) |
| nix-closure-moat | hackage | 195 | build 162, design 1, source 32 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| nix-closure-openai | generic | 1086 | build 1086 | none | — | D3 | incomplete | False (False) |
| nix-closure-openai | github | 4 | source 4 | none | — | D3 | incomplete | False (False) |
| nix-closure-openai | hackage | 298 | build 146, source 152 | none | — | D3 | incomplete | False (False) |
| nix-closure-shellcheck | generic | 1712 | build 1712 | none | — | D3 | incomplete | False (False) |
| nix-closure-shellcheck | github | 1 | source 1 | none | — | D3 | incomplete | False (False) |
| nix-closure-shellcheck | hackage | 382 | build 382 | none | — | D3 | incomplete | False (False) |
| nix-closure-slack-web | file-tier | 3 | None 0 | none | — | D3 | unknown | False (False) |
| nix-closure-slack-web | generic | 926 | build 926 | none | — | D3 | incomplete | False (False) |
| nix-closure-slack-web | github | 6 | source 6 | none | — | D3 | incomplete | False (False) |
| nix-closure-slack-web | hackage | 334 | build 168, source 166 | none | — | D3 | incomplete | False (False) |
| nix-closure-slacklinker | cargo | 540 | analyzed 540 | none | transitive-edges-unresolvable | D3 | incomplete | False (False) |
| nix-closure-slacklinker | file-tier | 7 | None 0 | none | — | D3 | unknown | False (False) |
| nix-closure-slacklinker | generic | 1972 | build 1972 | none | — | D3 | incomplete | False (False) |
| nix-closure-slacklinker | github | 7 | source 7 | none | — | D3 | incomplete | False (False) |
| nix-closure-slacklinker | hackage | 428 | build 174, source 254 | none | — | D3 | incomplete | False (False) |
| npm-express | file-tier | 1 | None 0 | none | — | D3 | unknown | False (False) |
| npm-express | npm | 44 | design 43, source 1 | complete | transitive-edges-unresolvable | D1 | unknown | False (False) |
| pants-clojure-polyglot | generic | 4 | source 4 | none | — | D3 | complete | True (False) |
| pants-example-django | file-tier | 1 | None 0 | none | — | D3 | unknown | False (False) |
| pants-example-django | generic | 1 | source 1 | none | — | D3 | complete | True (False) |
| pants-example-golang | file-tier | 2 | None 0 | none | — | D3 | unknown | False (False) |
| pants-example-jvm | file-tier | 1 | None 0 | none | — | D3 | unknown | False (False) |
| pants-example-jvm | generic | 1 | source 1 | none | — | D3 | complete | True (False) |
| pants-example-python | file-tier | 1 | None 0 | none | — | D3 | unknown | False (False) |
| pants-example-python | generic | 1 | source 1 | none | — | D3 | complete | True (False) |
| rust-ripgrep | file-tier | 7 | None 0 | none | — | D3 | unknown | False (False) |

| document | E1 emitted (SPDX 2.3 = SPDX 3) | E1 predicted |
|---|---|---|
| go-opentelemetry | ['pypi', 'golang'] | ['golang', 'pypi'] |
| haskell-language-server | [] | ['github'] |
| haskell-security-advisories | [] | ['github'] |
| hpack-hs-opentelemetry | [] | not predictable (filtered golden) |
| hpack-hs-opentelemetry-no-generated-cabal | [] | not predictable (filtered golden) |
| hpack-hs-temporal-sdk | ['cargo'] | not predictable (filtered golden) |
| hpack-lootbox | [] | not predictable (filtered golden) |
| hpack-lootbox-no-generated-cabal | [] | not predictable (filtered golden) |
| hpack-ogmios | ['npm'] | not predictable (filtered golden) |
| hpack-ogmios-no-generated-cabal | ['npm'] | not predictable (filtered golden) |
| maven-guice | ['maven'] | ['bazel', 'maven'] |
| npm-express | ['npm'] | [] |
| pants-clojure-polyglot | ['pypi', 'maven'] | ['generic', 'maven', 'pypi'] |
| pants-example-django | ['pypi'] | ['generic', 'pypi'] |
| pants-example-javascript | ['npm'] | not predictable (filtered golden) |
| pants-example-jvm | ['maven'] | ['generic', 'maven'] |
| pants-example-python | ['pypi'] | ['generic', 'pypi'] |

## Regenerated goldens against the prediction (T019)

`public-corpus.yml` run 46680589284, dispatched on `1677-cdx-compositions` at `7119e4ae`, `regen_goldens=true`; artifact `corpus-goldens-regen`. Every file in the artifact was enumerated: 84 goldens (28 targets × 3 formats) and the three `recall-truth.json`, which are byte-identical to the committed ones.

Each golden was compared with the committed one after removing, on both sides, CycloneDX `compositions`, the SPDX E1 annotation, SPDX 3 relationship `completeness`, and SPDX 3 `dependsOn → NoAssertionElement` relationships. The new CycloneDX compositions and SPDX 2.3 E1 lists were then compared with this record's per-group prediction.

| measure | result |
|---|---|
| goldens byte-identical | 17 |
| goldens changed | 67 |
| changed goldens differing outside the four fields | **0** |
| groups whose `assemblies` or `dependencies` differ from the prediction | **0** |
| documents whose E1 list differs from the prediction (unfiltered) | **0** |

SPDX 3 grows by the `NoAssertionElement` leaves milestone 1069 gives every `unknown` dependency claim, now that every ecosystem is covered (FR-010):

| document | leaves before → after | size before → after |
|---|---|---|

The largest relative growth is `haskell-aeson` (+7.3%); the closure documents grow 1.5–3.6%. After installing the goldens, the hermetic invariant matrix passes with I15 on every unfiltered golden and no declaration.
