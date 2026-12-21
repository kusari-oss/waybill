# Clarify-time measurements (2026-12-21, main `21bf784`, `--offline`, an empty `HOME`)

## Lockfiles that list packages without each package's own dependencies

`lockfile-probe.sh "$WAYBILL" "$OUT"`, one exact dependency per tree. `flat-*` trees use a format with no per-package dependency list; `graph-*` trees use one that records it (controls: an empty list there is a recorded empty list).

```text
flat-cabal-freeze	pkg:hackage/waybill-fixture-dep@1.0.0	tier=source	source=["cabal.project.freeze"]	out=0	deps-record=complete	C104=complete
flat-chart-lock	pkg:helm/example.invalid/waybill-fixture-dep@1.0.0	tier=design	source=[""]	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: helm
flat-conan-lock	pkg:conan/waybill-fixture-dep@1.0.0?rrev=00000000000000000000000000000000	tier=source	source=["conan.lock","conanfile.txt"]	out=0	deps-record=complete	C104=complete
flat-go-sum	pkg:golang/example.invalid/waybill-fixture-dep@v1.0.0	tier=source	source=["go.sum"]	out=0	deps-record=unknown	C104=partial | go-transitive-coverage-degraded: 1 transitive edge(s) not populated
flat-gradle-lockfile	pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0	tier=source	source=["build.gradle","gradle.lockfile"]	out=0	deps-record=complete	C104=complete
flat-package-resolved	pkg:swift/github.com/waybill-fixture/waybill-fixture-dep@1.0.0	tier=source	source=["Package.resolved"]	out=0	deps-record=complete	C104=complete
flat-pipfile-lock	pkg:pypi/waybill-fixture-dep@1.0.0	tier=source	source=["Pipfile.lock"]	out=0	deps-record=complete	C104=complete
flat-pubspec-lock	pkg:pub/waybill_fixture_dep@1.0.0	tier=source	source=["pubspec.lock"]	out=0	deps-record=complete	C104=complete
graph-composer-lock	pkg:composer/waybill-fixture/dep@1.0.0?vcs_url=git+https://example.invalid/dep.git	tier=source	source=["composer.lock"]	out=0	deps-record=complete	C104=complete
graph-mix-lock	pkg:hex/waybill_fixture_dep@1.0.0	tier=source	source=["mix.lock"]	out=0	deps-record=complete	C104=complete
graph-nuget-lock	pkg:nuget/WaybillFixture.Dep@1.0.0	tier=source	source=["App.csproj"]	out=0	deps-record=complete	C104=complete
graph-podfile-lock	pkg:cocoapods/WaybillFixtureDep@1.0.0	tier=source	source=["Podfile.lock"]	out=0	deps-record=complete	C104=complete
graph-poetry-lock	pkg:pypi/waybill-fixture-dep@1.0.0	tier=source	source=["poetry.lock"]	out=0	deps-record=complete	C104=complete
graph-uv-lock	pkg:pypi/waybill-fixture-dep@1.0.0	tier=source	source=["uv.lock"]	out=0	deps-record=complete	C104=complete
graph-yarn-lock	pkg:npm/waybill-fixture-dep@1.0.0	tier=source	source=["yarn.lock"]	out=0	deps-record=complete	C104=complete
```

- **Claimed `complete` from a flat lockfile:** `cabal.project.freeze`, `conan.lock`, `gradle.lockfile`, `Package.resolved`, `Pipfile.lock`, `pubspec.lock`. The format cannot say what the package depends on, so the claim is unfounded whatever the package's real dependencies are.
- **Already `unknown`:** `go.sum` (`go-transitive-coverage-degraded`), `Chart.lock` (design tier).
- **NuGet with `packages.lock.json`:** the component cites only `App.csproj`. Whether the reader read the lock is to be measured at plan time.

## Probe fixes

The first run's composer row was missed by the report's PURL match (`waybill-fixture/dep`), and the swift lock's `example.invalid` URL was rejected by the reader (`does not match HTTPS or SSH URL patterns`). Both scripts now use `https://github.com/waybill-fixture/waybill-fixture-dep.git` and match `waybill-fixture/dep`. Rerun of `claims-probe.sh` after the fix: unchanged; swift without `Package.resolved` still emits nothing, with the reader's WARN `Package.swift found without sibling Package.resolved`.

```text
bazel	pkg:bazel/waybill_fixture_dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
cabal	pkg:hackage/waybill-fixture-dep	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: hackage
cocoapods	pkg:cocoapods/WaybillFixtureDep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: cocoapods
composer	pkg:composer/waybill-fixture/dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: composer
conan	pkg:conan/waybill-fixture-dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: conan
ctl-cargo-lock	pkg:cargo/waybill-fixture-dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
ctl-gem-lock	pkg:gem/waybill-fixture-dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
ctl-npm-lock	pkg:npm/waybill-fixture-dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
go	pkg:golang/example.invalid/waybill-fixture-dep@v1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: golang
gradle	pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: maven
helm	pkg:helm/example.invalid/waybill-fixture-dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: helm
maven	pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
npm	pkg:npm/waybill-fixture-dep	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: npm
nuget	pkg:nuget/WaybillFixture.Dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
pip-pyproject	pkg:pypi/waybill-fixture-dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
pip-requirements	pkg:pypi/waybill-fixture-dep@1.0.0	tier=source	out=0	deps-record=complete	C104=complete
pub	pkg:pub/waybill_fixture_dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: pub
rebar	pkg:hex/waybill_fixture_dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | transitive-edges-unresolvable: hex
sbt	pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0	tier=design	out=0	deps-record=unknown	C104=partial | orphaned-components-detected: 1 component(s) not reachable from root; transitive-edges-unresolvable: maven
```

## Reach of the flat lockfiles

Files citing the lockfile in a source-file value (pattern `(\"|/)<name>(\"|")`; control `uv.lock`):

| Lockfile | Public-corpus CycloneDX goldens (28) | Other committed JSON under `waybill-cli/tests` (1,461; all formats) |
|---|---|---|
| `uv.lock` (control) | python-flask | 6 |
| `gradle.lockfile` | 0 | 5 |
| `Pipfile.lock` | 0 | 0 |
| `pubspec.lock` | 0 | 3 |
| `conan.lock` | 0 | 0 |
| `cabal.project.freeze` | 0 | 0 |
| `Package.resolved` | 0 | 0 |

The right-hand column counts files that cite the name, not claims; which of them hold a `complete` claim is to be measured at plan time.
