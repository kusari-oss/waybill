# Specify-time measurements (2026-12-21, main `21bf784`)

Binary: main `21bf784` (`waybill 0.22.1-dev`). `--offline`, an empty `HOME`.

## `claims-probe.sh`: one exact dependency per tree

```
bazel             pkg:bazel/waybill_fixture_dep@1.0.0                          tier=source  out=0  deps-record=complete  C104=complete
cabal             pkg:hackage/waybill-fixture-dep                              tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: hackage
cocoapods         pkg:cocoapods/WaybillFixtureDep@1.0.0                        tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: cocoapods
conan             pkg:conan/waybill-fixture-dep@1.0.0                          tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: conan
ctl-cargo-lock    pkg:cargo/waybill-fixture-dep@1.0.0                          tier=source  out=0  deps-record=complete  C104=complete
ctl-gem-lock      pkg:gem/waybill-fixture-dep@1.0.0                            tier=source  out=0  deps-record=complete  C104=complete
ctl-npm-lock      pkg:npm/waybill-fixture-dep@1.0.0                            tier=source  out=0  deps-record=complete  C104=complete
go                pkg:golang/example.invalid/waybill-fixture-dep@v1.0.0        tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: golang
gradle            pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0  tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: maven
helm              pkg:helm/example.invalid/waybill-fixture-dep@1.0.0           tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: helm
maven             pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0  tier=source  out=0  deps-record=complete  C104=complete
npm               pkg:npm/waybill-fixture-dep                                  tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: npm
nuget             pkg:nuget/WaybillFixture.Dep@1.0.0                           tier=source  out=0  deps-record=complete  C104=complete
pip-pyproject     pkg:pypi/waybill-fixture-dep@1.0.0                           tier=source  out=0  deps-record=complete  C104=complete
pip-requirements  pkg:pypi/waybill-fixture-dep@1.0.0                           tier=source  out=0  deps-record=complete  C104=complete
pub               pkg:pub/waybill_fixture_dep@1.0.0                            tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: pub
rebar             pkg:hex/waybill_fixture_dep@1.0.0                            tier=design  out=0  deps-record=unknown   C104=partial | transitive-edges-unresolvable: hex
sbt               pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0  tier=design  out=0  deps-record=unknown   C104=partial | orphaned-components-detected: 1 component(s) not reachable from root; transitive-edges-unresolvable: maven
```

Rows missing above: `cargo`, `gem` (no lockfile) and `swift` (no `Package.resolved`) emit no dependency, and their documents say `graph-completeness: complete`. cargo and gem log nothing about it; swift logs `WARN … Package.swift found without sibling Package.resolved … No Swift components emitted`. `composer` emits `pkg:composer/waybill-fixture/dep@1.0.0`, design tier, `partial` (the probe's name filter skips it).

## Online (deps.dev reachable), the same binary

- `pom.xml` declaring `com.google.guava:guava:31.0.1-jre`: offline 1 component, guava `complete` with no edges; online 7 components, guava with 6 edges from deps.dev's graph, `complete`.
- `requirements.txt` holding `requests==2.31.0`: offline and online, 1 component, no edges, `complete`.
- deps.dev `:dependencies` for `guava@31.0.1-jre` lists six direct dependencies: `jsr305`, `error_prone_annotations`, `failureaccess`, `listenablefuture`, `j2objc-annotations`, `checker-qual`.

## `corpus-reach.sh` over the public-corpus goldens

Leaves (no out-edges) in a `complete` dependencies record, as `ecosystem/tier/source-file basenames=count`:

```
go-opentelemetry             pypi/source/requirements.txt=1
haskell-language-server      github/source/flake.lock=3
haskell-security-advisories  github/source/flake.lock=2
image-postgres16             deb/deployed/status=29
maven-guice                  maven/source/bom=1, maven/source/jmx=1, maven/source/jndi=1, maven/source/pom.xml=30
pants-clojure-polyglot       maven/source/java17.lock.jsonc=4, maven/source/java17.lock.jsonc+java21.lock.jsonc=5, maven/source/java21.lock.jsonc=4, pypi/source/pants-2.30.lock=2, pypi/source/pants-2.30.lock+pants-2.31.lock=17, pypi/source/pants-2.31.lock=1
pants-example-django         pypi/source/python-default.lock=18, pypi/source/python-default.lock+requirements.txt=3
pants-example-javascript     npm/source/package-lock.json=142
pants-example-jvm            maven/source/default.lock=9
pants-example-python         pypi/source/python-default.lock=6, pypi/source/python-default.lock+requirements.txt=3
python-flask                 pypi/source/requirements.txt=10, pypi/source/uv.lock=49
rust-ripgrep                 cargo/source/Cargo.lock=23
```

- **maven-guice:** the 30 `pom.xml` leaves are declarations whose POM the scan never read. `bom`, `jmx` and `jndi` are in-tree modules.
- **go-opentelemetry:** `pkg:pypi/codespell@2.4.3`, from a one-line `requirements.txt` with no `# via`.
- **python-flask:** `examples/celery/requirements.txt` is compiled: 21 pins, 11 of them with `# via` edges.

Committed fixtures outside the corpus: 44 of 406 CycloneDX documents have a `pkg:maven`, `pkg:pypi`, `pkg:nuget` or `pkg:bazel` leaf in a `complete` record.
