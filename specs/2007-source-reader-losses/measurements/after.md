# Spec 2007: the probe on the head

`probe.py target/debug/waybill <dir> <repo>` on the branch before the suite; full output in `head.txt`, base in `base.txt`.

| Tree | C104 base → head | Recorded on the head |
|---|---|---|
| `pex-lock-noname` | complete → partial | C255 pants unreadable-entry 3rdparty/python/default.lock |
| `pex-lock-badpurl` | complete → partial | C341 name-not-a-purl "waybill-fixture-a 1.0.0%ff" 3rdparty/python/default.lock |
| `pex-resolves-table` | complete → unknown | C341 form-not-read "waybill-fixture-r = { path = \"build-support/r.lock\" }" pants.toml |
| `pex-resolves-missing` | complete → partial | C255 pants unreadable-entry 3rdparty/python/ghost.lock |
| `pex-toml-broken` | complete → partial | C255 pants unreadable-entry pants.toml |
| `pex-lock-corrupt` | partial → partial | C255 pants unreadable-entry 3rdparty/python/default.lock |
| `jvm-lock-emptyver` | complete → partial | C255 pants_jvm unreadable-entry 3rdparty/jvm/default.lock |
| `jvm-lock-badpurl` | complete → unknown | C341 name-not-a-purl "dev.waybill.fixture:core:1.0.0%ff" 3rdparty/jvm/default.lock |
| `jvm-lock-baddep` | complete → partial | C255 pants_jvm unreadable-entry 3rdparty/jvm/default.lock |
| `jvm-lock-corrupt` | complete → partial | C255 pants_jvm unreadable-entry 3rdparty/jvm/default.lock |
| `jvm-meta-version` | complete → partial | C255 pants_jvm unsupported-lockfile-version 3rdparty/jvm/default.lock |
| `jvm-resolves-missing` | complete → partial | C255 pants_jvm unreadable-entry 3rdparty/jvm/ghost.lock |
| `go-pin-badpurl` | complete → partial | C341 name-not-a-purl "go 1.21%ff" pants.toml |
| `shell-build-unbalanced` | complete → partial | C255 pants_shell unreadable-entry scripts/BUILD |
| `shell-source-variable` | complete → partial | C341 form-not-read "name=\"a\", source=SRC" scripts/BUILD |
| `shell-missing-source` | complete → partial | C255 pants_shell unreadable-entry scripts/waybill-fixture-nonexistent.sh |
| `shell-pin-badpurl` | complete → partial | C341 name-not-a-purl "shellcheck v0.9.0%ff" pants.toml |
| `shell-glob-bad` | complete → partial | C255 pants_shell unreadable-entry scripts/BUILD |
| `bazel-module-bad` | complete → partial | C255 bazel unreadable-entry MODULE.bazel |
| `elixir-lock-bad` | partial → partial | C255 elixir unreadable-entry mix.lock |
| `elixir-lock-emptyname` | complete → partial | C341 name-not-a-purl "" mix.lock |
| `elixir-exs-giturl` | partial → partial | C341 name-not-a-purl "waybill_fixture_dep" mix.exs |
| `erlang-lock-bad` | partial → partial | C255 erlang unreadable-entry rebar.lock |
| `erlang-lock-badver` | partial → partial | C341 name-not-a-purl "waybill_fixture_dep" rebar.lock |
| `haskell-freeze-bad` | partial → partial | C255 haskell unreadable-entry cabal.project.freeze |
| `haskell-stacklock-bad` | partial → partial | C255 haskell unreadable-entry stack.yaml.lock |
| `haskell-two-cabal` | partial → partial | C255 haskell lockfile-not-read waybill-fixture-b.cabal |
| `haskell-git-extradep` | partial → partial | C341 form-not-read "https://example.invalid/waybill-fixture-gitdep.git" stack.yaml.lock |
| `haskell-coord-nodash` | partial → partial | C255 haskell unreadable-entry stack.yaml.lock |
| `kotlin-partial-gav` | partial → partial | C341 form-not-read "libs.waybill.fixture.other" build.gradle.kts; C341 form-not-read "org.waybill.fixture:waybill-fixture-lib" build.gradle.kts |
| `kotlin-bad` | complete → partial | C255 kotlin_dsl unreadable-entry build.gradle.kts |
| `scala-lock-bad` | partial → partial | C255 scala unreadable-entry build.sbt.lock |
| `scala-build-bad` | partial → partial | C255 scala unreadable-entry build.sbt |
| `scala-main-badpurl` | complete → partial | C255 scala unreadable-entry build.sbt |
| `swift-revision-bad` | complete → partial | C255 swift unreadable-entry Package.resolved |
| `swift-location-bad` | complete → unknown | C341 name-not-a-purl "https://example.invalid/waybill-fixture-dep" Package.resolved |
| `swift-resolved-bad` | complete → partial | C255 swift unreadable-entry Package.resolved |
| `swift-version-unknown` | complete → partial | C255 swift unsupported-lockfile-version Package.resolved |
| `vcpkg-overlay-bad` | complete → partial | C255 vcpkg unreadable-entry overlays/waybill-fixture-port/vcpkg.json |
| `helm-depth` | partial → partial | C255 helm limit-reached charts/waybill-fixture-c1/charts/waybill-fixture-c2/charts/waybill-fixture-c3/charts/waybill-fixture-c4/charts/waybill-fixture-c5/charts/waybill-fixture-c6/charts/waybill-fixture-c7/charts/waybill-fixture-c8/charts/waybill-fixture-c9/charts/waybill-fixture-c10/charts/waybill-fixture-c11/charts/waybill-fixture-c12/Chart.yaml |
| `maven-nested-notzip` | partial → partial | C255 maven unreadable-entry app/lib/waybill-fixture-outer-1.0.0.jar |
| `maven-nested-depth` | partial → partial | C255 maven limit-reached app/lib/waybill-fixture-outer-1.0.0.jar |
| `control-pex` | complete → complete | none |

42 of 42 trees that lose something record it, each under its own reader; on the base, 1 did, under pip. `control-pex` records nothing and stays `complete`.

## Gate

`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh` on the tree committed next:
- `Summary [ 204.542s] 11724 tests run: 11724 passed, 63 skipped`;
- three doctest suites `ok`, none failed;
- `>>> all pre-PR checks passed.`, `GATE_RESULT=pass`.
