# Quickstart: checking spec 1985 by hand

Build the base (main) and head binaries, then run the probes with each. The head column is what this spec promises.

```sh
cargo build -p waybill --bin waybill
specs/1985-maven-resolution-rules/measurements/maven2-probe.sh target/debug/waybill /tmp/m2
specs/1985-maven-resolution-rules/measurements/realjar-probe.sh target/debug/waybill /tmp/realjar
```

| Case (probe tree) | Base | Head |
|---|---|---|
| `lib`'s `compiled`, `tested`, `provided`, `optional` (`twalk`) | all four under `lib`, runtime | `compiled` only |
| junit 4.13.2 (`realjar-probe.sh`) | `hamcrest-library@1.3` runtime; `pkg:generic/junit-4.13.2.jar` `unowned-archive` | `hamcrest-core` only; one junit component citing the JAR |
| managed scope (`t2099`) | `transitive@1.0.0` runtime | test |
| managed version (`t2099vj`), and management removed (`t2099vn`) | `lib` → `@2.0.0` both times | `@2.0.0`, then `@1.0.0` |
| `lib` declared `test` (`twalkt`) | `compiled` test | unchanged |
| demo outside the reactor (`tversion`) | `demo` → `core@7.0.0`; `core@5.1.0` unreached | `demo` → `core@5.1.0` |
| two templates (`t2028`) | `junit@4.13.1` unreached | both `junit` reached |
| parent only in the host's repository (`t2100-m2`, `t2100-m2repo`) | `@5.5.5`, test, nothing recorded | as `t2100-empty`: versionless, C151 (byte-identical without the opt-in) |
| the same with `--maven-host-repository` | — | `@5.5.5`, test, C345 `host-repository` with the repository-relative path |
| the tree's parent and the host's (`t2100-both`) | `@1.1.1` | `@1.1.1` |
| root-only reactor (`t1777-rootonly`) | module and `x` dropped, `project-discovery-scope: 1` | module and `x` kept, no drop |
| one artifactId in two groups (`tcollide`) | both edges | unchanged |

Online (needs network; or point `WAYBILL_DEPS_DEV_URL` at a stub serving `measurements/` answers):

```sh
git clone --depth 1 https://github.com/spring-guides/gs-rest-service   # measured at 331517b
target/debug/waybill sbom scan --path gs-rest-service/complete --output boot.cdx.json
```

- **Base:** 3 Maven components, starters versionless.
- **Head:** `spring-boot-starter-webmvc@4.0.10` and `-test@4.0.10`, each with C345 `{"source":"deps.dev","from":"org.springframework.boot:spring-boot-starter-parent:4.0.10"}` and a CycloneDX `evidence.identity[]` version entry, plus the graph deps.dev's `:dependencies` adds.
- **With `--offline`:** as base.
