# Probe on the head

## Gate

With the SPDX 3 validator required (`WAYBILL_REQUIRE_SPDX3_VALIDATOR=1 ./scripts/gate.sh … prepr -- ./scripts/pre-pr.sh`, CONTRIBUTING.md; `spdx3-validate` 0.0.5 in `.venv/spdx3-validate`) on the tree committed as `4f7ec201c`: `GATE_RESULT=pass`, `>>> all pre-PR checks passed.`, `Summary [ 206.245s] 11695 tests run: 11695 passed, 63 skipped`.

## Probe

`measurements/probe.sh target/debug/waybill <work>` on the uncommitted head, WARN lines removed. Against `base.txt`:

- The six trees that said `complete` with a part lost are `partial`, each naming its file in C255 (`unreadable-entry`).
- The trees that were already `partial` now name the lockfile, manifest or entry not read.
- `nuget-noinclude` lists its `<PackageReference>` with no `Include` in C341 (`name-not-a-purl`), counted by `declarations-unread: 1 nuget`.
- The control is `complete`.
- `npm-alias-broken` and `nuget-csproj-broken` record nothing: on the base they logged no WARN, because the reader accepts those inputs. They are not losses (the tests use inputs that are).

```
== npm-bun-broken (exit 0)
  subject: pkg:npm/waybill-fixture-app@1.0.0
  components: ['pkg:npm/is-number@7.0.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: npm; cataloger-input-partial: npm
  cataloger-failures=[{"cataloger":"npm","file":"bun.lock","reason":"unreadable-entry"}]
== npm-pnpm-broken (exit 0)
  subject: pkg:npm/waybill-fixture-app@1.0.0
  components: ['pkg:npm/is-number@7.0.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: npm; cataloger-input-partial: npm
  cataloger-failures=[{"cataloger":"npm","file":"pnpm-lock.yaml","reason":"unreadable-entry"}]
== npm-yarn-berry-broken (exit 0)
  subject: pkg:npm/waybill-fixture-app@1.0.0
  components: ['pkg:npm/is-number@7.0.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: npm; cataloger-input-partial: npm
  cataloger-failures=[{"cataloger":"npm","file":"yarn.lock","reason":"unreadable-entry"}]
== npm-alias-broken (exit 0)
  subject: pkg:npm/waybill-fixture-app@1.0.0
  components: ['pkg:npm/waybill-fixture-x']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: npm
== pip-uvlock-broken (exit 0)
  subject: pkg:pypi/waybill-fixture-app@0.1.0
  components: ['pkg:pypi/requests@2.32.3']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pypi; cataloger-input-partial: pip
  cataloger-failures=[{"cataloger":"pip","file":"uv.lock","reason":"unreadable-entry"}]
== pip-uvlock-entry-noname (exit 0)
  subject: pkg:pypi/waybill-fixture-app@0.1.0
  components: ['pkg:pypi/requests@2.32.3']
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-partial: pip
  cataloger-failures=[{"cataloger":"pip","file":"uv.lock","reason":"unreadable-entry"}]
== pip-dynamic-missing (exit 0)
  subject: pkg:pypi/waybill-fixture-app@0.1.0
  components: []
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-partial: pip
  cataloger-failures=[{"cataloger":"pip","file":"missing-requirements.txt","reason":"unreadable-entry"}]
== gradle-lock-badlines (exit 0)
  subject: pkg:generic/gradle-lock-badlines@0.0.0
  components: ['pkg:generic/gradle-lock-badlines', 'pkg:maven/com.example/waybill-fixture-a@1.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: maven; cataloger-input-partial: gradle
  cataloger-failures=[{"cataloger":"gradle","file":"gradle.lockfile","reason":"unreadable-entry"}]
== nuget-csproj-broken (exit 0)
  subject: pkg:generic/app@0.0.0
  components: ['pkg:nuget/Newtonsoft.Json@13.0.3']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: nuget
== nuget-pkglock-broken (exit 0)
  subject: pkg:generic/app@0.0.0
  components: ['pkg:nuget/Newtonsoft.Json@13.0.3']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: nuget; cataloger-input-partial: nuget
  cataloger-failures=[{"cataloger":"nuget","file":"packages.lock.json","reason":"unreadable-entry"}]
== nuget-noinclude (exit 0)
  subject: pkg:generic/app@0.0.0
  components: ['pkg:nuget/Newtonsoft.Json@13.0.3']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: nuget; declarations-unread: 1 nuget
  unnamed-declarations=[{"declaration":"<PackageReference Version=\"1.0.0\">","file":"app.csproj","reason":"name-not-a-purl"}]
== nuget-depsjson-broken (exit 0)
  subject: pkg:generic/nuget-depsjson-broken@0.0.0
  components: []
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-partial: nuget
  cataloger-failures=[{"cataloger":"nuget","file":"app.deps.json","reason":"unreadable-entry"}]
== composer-json-broken (exit 0)
  subject: pkg:generic/composer-json-broken@0.0.0
  components: []
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-partial: composer
  cataloger-failures=[{"cataloger":"composer","file":"composer.json","reason":"unreadable-entry"}]
== composer-lock-broken (exit 0)
  subject: pkg:composer/waybill-fixture/app
  components: ['pkg:composer/psr/log']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: composer; cataloger-input-partial: composer
  cataloger-failures=[{"cataloger":"composer","file":"composer.lock","reason":"unreadable-entry"}]
== composer-installed-broken (exit 0)
  subject: pkg:composer/waybill-fixture/app
  components: ['pkg:composer/psr/log']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: composer; cataloger-input-partial: composer
  cataloger-failures=[{"cataloger":"composer","file":"vendor/composer/installed.json","reason":"unreadable-entry"}]
== cocoapods-lock-broken (exit 0)
  subject: pkg:cocoapods/App
  components: ['pkg:cocoapods/Alamofire@5.8.0']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: cocoapods; cataloger-input-partial: cocoapods
  cataloger-failures=[{"cataloger":"cocoapods","file":"Podfile.lock","reason":"unreadable-entry"}]
== cocoapods-lock-badentry (exit 0)
  subject: pkg:cocoapods/cocoapods-lock-badentry
  components: ['pkg:cocoapods/Alamofire@5.8.0']
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-partial: cocoapods
  cataloger-failures=[{"cataloger":"cocoapods","file":"Podfile.lock","reason":"unreadable-entry"}]
== dart-pubspec-broken (exit 0)
  subject: pkg:generic/dart-pubspec-broken@0.0.0
  components: []
  graph-completeness=partial
  graph-completeness-reason=cataloger-input-partial: dart
  cataloger-failures=[{"cataloger":"dart","file":"pubspec.yaml","reason":"unreadable-entry"}]
== dart-lock-broken (exit 0)
  subject: pkg:pub/waybill_fixture_app@1.0.0
  components: ['pkg:pub/path']
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pub; cataloger-input-partial: dart
  cataloger-failures=[{"cataloger":"dart","file":"pubspec.lock","reason":"unreadable-entry"}]
== ctl-npm-ok (exit 0)
  subject: pkg:npm/waybill-fixture-app@1.0.0
  components: ['pkg:npm/is-number@7.0.0']
  graph-completeness=complete
```
