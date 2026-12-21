# Before: main `2bf8432` (T001, 2026-12-21)

The base binary is main at `2bf8432`. Documents saved in the scratch directory's `base/` for T024. All offline with an empty `HOME` unless noted.

| Input | Result |
|---|---|
| `maven2-probe.sh` | 33 component rows; every row of the spec's measured table and both plan-time controls (`specify-time.md`) |
| `realjar-probe.sh` (junit 4.13.2 from Maven Central) | `pkg:generic/junit-4.13.2.jar` (`unowned-archive`), `junit@4.13.2`, `hamcrest-core@1.3`, `hamcrest-library@1.3` |
| spring-guides/gs-rest-service `complete/` (`331517b`), offline | 3 Maven components; both starters versionless |
| the same, online | 3 Maven components; both starters versionless (deps.dev cannot look up a versionless coordinate) |
| quality corpus `maven-guice` (`b0e1d0fab016`, the harness's flags) | 48 components, 62 edges; unreached Maven components `guice@5.1.0`, `guice-testlib@5.1.0`, `guice-servlet@7.0.1-SNAPSHOT` |
| `os_readers_on_trait` `maven-unowned`, `maven-owned` | the committed goldens are the base: `maven-unowned` holds `pkg:maven/invalid.example.waybill/waybill-fixture-free@1.0.0` and `pkg:generic/waybill-fixture-free.jar` |
