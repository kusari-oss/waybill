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

**Correction (T031): not as predicted.** The comparison above read chosen fields: edges, `metadata.properties` and component properties. A whole-document sorted diff of the regenerated goldens (run 50752177958, identical to the local head's) finds one more difference, in every format that has it:

- **CycloneDX `compositions[]`:** 46 Maven components move from the `unknown` dependencies record (57 → 11) into a `complete` record, which had listed no dependencies.
- **SPDX 3:** 33 `dependsOn → NoAssertionElement` relationships (`completeness: noAssertion`, "unknown leaf") are gone: 57 Relationship elements → 24, with the three edges otherwise the only change.
- **SPDX 2.3:** the three edges and the orphan count only; it has no such claim.

**Cause:** milestone 866's rule (`compositions.rs::coverage`) claims an ecosystem's dependencies complete when every member is reached and no reason code degrades it. The three unreached Maven components were all that kept maven-guice's Maven claim `unknown`, and `transitive-edges-unresolvable` fires only for design- or analyzed-tier components, while a `pom.xml` declaration with a version is source tier. The rule already applies on main to every Maven tree with no orphan (`before.md`: `tcollide`, `t2100-m2`).

**The claim is false for external dependencies.** `guava@31.0.1-jre`, whose POM the scan never read, is now in the `complete` record with no edges; guava 31 depends on `failureaccess`, `listenablefuture`, `jsr305` and others. `aopalliance@1.0`, `asm@9.5` and `jakarta.inject-api@2.0.1` are claimed the same way. Main's `unknown` was the true statement. Raised with Mike, as it is a spec change, and its fix touches every Maven tree.

The two components still unreached are not Maven components.
