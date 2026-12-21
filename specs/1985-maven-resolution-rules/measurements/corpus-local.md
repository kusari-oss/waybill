# Local corpus diff (T026, 2026-12-21)

`scripts/corpus-diff-local.sh 2bf84329e` on macOS: 3 min 51 s.

- **Goldens that differ:** `maven-guice` (`cdx.json`, `spdx-2.3.json`, `spdx-3.json`). No other target.
- **NOT COVERED** (CI checks them): `hpack-hs-opentelemetry`, `hpack-hs-opentelemetry-no-generated-cabal`, `hpack-hs-temporal-sdk`, `nix-closure-openai`, `nix-closure-slack-web`, `nix-closure-slacklinker`.

maven-guice, CycloneDX, base against head:

| | Base | Head |
|---|---|---|
| Components | 48 | 48, the same package URLs |
| `guice-demo@1.0-SNAPSHOT` → | `guice@7.0.0`, `guice-testlib@7.0.0` | `guice@5.1.0`, `guice-testlib@5.1.0` |
| `guice-struts2@7.0.1-SNAPSHOT` → | `guice-servlet@7.0.0` | `guice-servlet@7.0.1-SNAPSHOT` |
| Other edges | unchanged | unchanged |
| `waybill:graph-completeness-reason` | `orphaned-components-detected: 5 component(s) not reachable from root` | `… 2 …` |
| Component properties | — | none changed |

As predicted (T026): only the three edges and the reachability that follows. The two components still unreached are not Maven components.
