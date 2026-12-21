# Local corpus diff (T031, 2026-12-21)

`scripts/corpus-diff-local.sh 21bf78423`: the public corpus in regeneration mode at the branch's working tree and at main `21bf784`, on this machine.

- **Goldens that differ:** `go-opentelemetry` and `maven-guice`, all three formats each. These are the two predicted targets.
- **Not covered here** (CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.
- **Failing tests:** neither `base.log` nor `head.log` lists a `FAIL`, so no invariant declaration goes stale and no new cell fails.

Whole-document comparison of each differing golden, base against head (`check.compare_masked`, nothing masked): no difference outside the claims and C105.

| Target | Claims | C105 |
|---|---|---|
| go-opentelemetry | `pkg:pypi/codespell@2.4.3`: CycloneDX `complete` → `unknown`; SPDX 3 gains its `NoAssertionElement` leaf | `transitive-edges-unresolvable: pypi` added |
| maven-guice | 30 Maven components, every one a leaf from a `pom.xml` declaration, `complete` → `unknown`, each with its SPDX 3 leaf; the 16 in-tree modules stay `complete` | `transitive-edges-unresolvable: bazel, maven` added |

- **The prediction (SC-002):** maven-guice's 30 `pom.xml` leaves and go-opentelemetry's `codespell`. It holds.
- **The `bazel` naming:** T029 added it to the prediction. maven-guice's two `WORKSPACE` archives were already `unknown`, being unreached; only C105 names them now.
