# Corpus census with no named root (FR-002, SC-003)

Every corpus scan names its root (`corpus_harness_195/harness.rs:291`), so the goldens show the operator-override rule on all 28 targets and cannot show whether an inferring rule changed. This census is the control instead.

`bash specs/1695-root-when-reader-lost/measurements/census.sh`: each git corpus target in the local cache (`<cache>/<id>/<pin>/repo`) scanned from its own directory with `--offline`, no root name, host tools on `PATH`; the root and the record read from the CycloneDX document.

17 targets are in the cache. Not measured: the 5 Nix-closure targets and the image (told-subject rules), and the 5 prepared variants of the hpack targets (not cached as `repo`).

## At the base commit (`b3f0b0a0`)

| Target | Root | Root-selection record |
|---|---|---|
| go-cobra | `pkg:golang/github.com/spf13/cobra@v1.9.1` | `(none)` |
| go-opentelemetry | `pkg:golang/go.opentelemetry.io/otel@trace/v1.47.0-rc.1-139-g55899e389` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |
| haskell-aeson | `pkg:hackage/aeson@2.3.2.0` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |
| haskell-language-server | `pkg:hackage/haskell-language-server@2.15.0.0` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |
| haskell-security-advisories | `pkg:generic/repo@0.0.0` | `{"confidence":0.3,"heuristic":"synthetic-placeholder"}` |
| hpack-lootbox | `pkg:generic/repo@0.0.0` | `{"confidence":0.3,"heuristic":"synthetic-placeholder"}` |
| maven-guice | `pkg:maven/com.google.inject/guice-parent@7.0.0` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |
| nix-closure-moat | `pkg:hackage/moat@0.1` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |
| npm-express | `pkg:npm/express@5.1.0` | `(none)` |
| pants-clojure-polyglot | `pkg:generic/repo@0.0.0` | `(none)` |
| pants-example-django | `pkg:generic/repo@0.0.0` | `(none)` |
| pants-example-golang | `pkg:golang/github.com/pantsbuild/example-golang@048c22e` | `(none)` |
| pants-example-javascript | `pkg:npm/demo@0.0.1` | `(none)` |
| pants-example-jvm | `pkg:generic/repo@0.0.0` | `(none)` |
| pants-example-python | `pkg:generic/repo@0.0.0` | `(none)` |
| python-flask | `pkg:pypi/flask@3.1.2` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |
| rust-ripgrep | `pkg:cargo/ripgrep@14.1.1` | `{"confidence":0.95,"heuristic":"repo-root-main-module"}` |

By rule: repo-root 7; no record (one main module, or none) 8; placeholder with a record 2. No target reaches the ecosystem-priority or longest-common-prefix rule, and none has a lost reader.

## On the branch

Run again after the change (`eca7c929`-descended branch head at the time: the commit that adds the rule). The table is identical, line for line, to the one above: the same root and the same record on all 17 targets (SC-003).
