# Quickstart: checking spec 1984 by hand

Build the base (main) and head binaries, then run the probes with each. Every row's "head" column is what this spec promises.

```sh
cargo build -p waybill --bin waybill
specs/1984-ranges-and-unread/measurements/ranges-probe.sh target/debug/waybill /tmp/ranges
specs/1984-ranges-and-unread/measurements/noversion-probe.sh target/debug/waybill /tmp/noversion
```

| Case | Base | Head |
|---|---|---|
| composer `^1.2` | `pkg:composer/waybill-fixture/lib@^1.2` | `pkg:composer/waybill-fixture/lib`, ranges `["^1.2"]`, C151 |
| Gradle `1.+` | `…/waybill-fixture-dyn@1.%2B` | `…/waybill-fixture-dyn`, ranges `["1.+"]` |
| Maven `[1.0,2.0)` | `…@[1.0,2.0)`, source tier, no C151 | versionless, design tier, C151 `version range in pom.xml; no version resolved` |
| NuGet `1.*` | `Waybill.Fixture.Float@1.*`, source tier | versionless, design tier, C151 |
| pub `any` | `waybill_fixture_any@any` | versionless, ranges `["any"]` |
| every `1.4.0`, Maven `r09` | `@1.4.0`, `@r09` | unchanged |
| Maven `[1.4.0]`, composer `=1.4.0`, Gradle `1.4.0!!` (`exactforms-probe.sh`) | `@[1.4.0]`, `@=1.4.0`, `@1.4.0!!` | `@1.4.0` |
| pub `sdk: flutter` | `pkg:pub/flutter@unspecified`, ranges `["unspecified"]` | `pkg:pub/flutter`, no ranges |
| cocoapods `pod 'X'` | `@unspecified`, ranges `[""]` | versionless, no ranges |
| hex `path:` | `pkg:generic/waybill_fixture_path@unspecified` | `pkg:generic/waybill_fixture_path` |
| conan `[test_requires]` | missing | `waybill-fixture-t@2.0.0`, test scope |
| conan `"r/[>=1.0 <2]"` in `conanfile.py` | missing | `pkg:conan/waybill-fixture-r`, ranges `["[>=1.0 <2]"]` |
| pip `./notaproject` + HTML URL | C104 `complete` | C104 `partial`, C105 `declarations-unread: 2 pip` |

Real tree: `git clone --depth 1 https://github.com/dart-lang/http` (measured at `3dff6d3`) and scan it. Base: 67 pub components with a range version and 8 with `unspecified`. Head: none.
