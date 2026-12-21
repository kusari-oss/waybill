# After: the head against the base (T029, 2026-12-21)

The base binary is main at `21bf784`; the head is the branch after US1–US4. Every scan is offline with an empty `HOME` unless noted. The base documents are in the scratch directory's `base/` (T001), the head ones in `head/`.

## Probes (SC-001, SC-004)

`claims-probe.sh` and `lockfile-probe.sh`, `diff` of their tables. Only these rows changed, each from `deps-record=complete`, `C104=complete` to `deps-record=unknown`, `C104=partial | transitive-edges-unresolvable: <ecosystem>`:

| Probe | Rows |
|---|---|
| `claims-probe.sh` | maven, pip-requirements, pip-pyproject, nuget, bazel |
| `lockfile-probe.sh` | flat-cabal-freeze, flat-conan-lock, flat-gradle-lockfile, flat-package-resolved, flat-pipfile-lock, flat-pubspec-lock |

Every other row is unchanged:
- the design-tier rows (gradle, sbt, npm, composer, pub, hex, conan, cocoapods, cabal, helm, go);
- the `ctl-*` locks;
- `flat-go-sum` and `flat-chart-lock` (already `unknown`);
- every `graph-*` lock (`composer.lock`, `mix.lock`, nuget `packages.lock.json`, `Podfile.lock`, `poetry.lock`, `uv.lock`, `yarn.lock`).

The lockless trees, which print no dependency row:

| Tree | C104, C105 | C341 | Root in a `complete` record |
|---|---|---|---|
| cargo | `partial`, `declarations-unread: 1 cargo` | `waybill-fixture-dep = "=1.0.0"`, `Cargo.toml`, `cargo-lock-absent` | no |
| gem | `partial`, `declarations-unread: 1 gem` | `gem 'waybill-fixture-dep', '1.0.0'`, `Gemfile`, `gem-lock-absent` | no |
| swift | `unknown` (no components), `declarations-unread: 1 swift` | `https://github.com/waybill-fixture/waybill-fixture-dep.git`, `Package.swift`, `swift-resolved-absent` | no |

## Online pair (SC-003; deps.dev reachable, same `HOME` rule)

| Tree | Offline | Online |
|---|---|---|
| `guava:31.0.1-jre` in a `pom.xml` | 0 edges, `unknown` | 6 edges (deps.dev's graph), `complete` |
| `requests==2.31.0` in a `requirements.txt` | 0 edges, `unknown` | 0 edges, `unknown` (deps.dev's graph enriches Maven only) |

## #2116 (SC-005)

`maven_resolution_rules/online-bom`, offline: `waybill-fixture-starter-a`'s C151 is `no <version> in pom.xml; managed versions from the imported BOM org.waybill.fixture:waybill-fixture-bom:2.0.0 are unknown (the BOM is not in the scan root; deps.dev was not asked)`. The base gave `no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback`.

## #2117 (SC-006)

The #2117 tree, with `HOME` holding only the host repository:

- **Without the flag:** no hashes, no C345, as the base.
- **With `--maven-host-repository`:** SHA-1 and SHA-256, as the base, and C345 `[{"decided":["hashes"],"from":"org/waybill/fixture/ext/waybill-fixture-hashed/1.0.0/waybill-fixture-hashed-1.0.0.jar","source":"host-repository"}]`.
- **In SPDX 2.3 and SPDX 3:** C345 is present once in each, and neither holds the host path.

## Quality corpus (the harness's flags)

| Target | Base | Head |
|---|---|---|
| `maven-guice` (`b0e1d0fab016`) | 57 components, 62 edges; 47 refs `complete`, 11 `unknown`; C105 `orphaned-components-detected: 2` | 57, 62; 17 `complete`, 41 `unknown`; C105 adds `transitive-edges-unresolvable: bazel, maven` |
| `python-flask` (`80be49be88b5`) | 108, 216; 109 `complete`, 0 `unknown`; `complete` | unchanged |

maven-guice, in detail:
- **The 30 moved claims** are all Maven leaves whose only source file is a `pom.xml`.
- **The 16 in-tree Maven modules,** `guice-bom`, `guice-jmx` and `guice-jndi` among them, stay `complete`.
- **Not in the specify-time prediction:** C105 also names `bazel`. maven-guice's two `WORKSPACE` archives (`pkg:bazel/google_bazel_common@unknown`, `pkg:bazel/rules_jvm_external@unknown`) are now unread, and they were already `unknown`, being unreached. The public-corpus golden is predicted to show the same line.
