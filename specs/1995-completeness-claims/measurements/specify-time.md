# Specify time (2026-12-23)

Main `7168698` (debug build, macOS arm64). `probe.sh` builds each tree and scans it offline with an empty `HOME`; output verbatim below. Corpus and quality figures are from the committed goldens and from today's quality scan of 18 targets (spec 1994's `quality-head`, the same source as main).

```text
== cargo-plain exit=0
  root=pkg:cargo/waybill-fixture-tool@1.0.0
  C104=complete  C105=-
  root dependsOn: []
  root claimed complete: true
  file-tier=0 with no edge=0
== cargo-scripts exit=0
  root=pkg:cargo/waybill-fixture-tool@1.0.0
  C104=complete  C105=-
  root dependsOn: []
  root claimed complete: true
  file-tier=2 with no edge=2
== conan-alone exit=0
  root=pkg:generic/conan-alone@0a9ef1b1b7621234c1126a30898469713cc8ce4d
  C104=partial  C105=transitive-edges-unresolvable: conan
  root dependsOn: ["pkg:conan/waybill-fixture-conan@1.2.3"]
  root claimed complete: true
  file-tier=0 with no edge=0
  pkg:conan/waybill-fixture-conan@1.2.3 orphan-reason=
== conan-root exit=0
  root=pkg:pypi/waybill-fixture-app@1.0.0
  C104=partial  C105=multi-ecosystem-partial-root: conan; transitive-edges-unresolvable: conan, pypi
  root dependsOn: ["pkg:pypi/waybill-fixture-c@3.0.0"]
  root claimed complete: true
  file-tier=0 with no edge=0
  pkg:conan/waybill-fixture-conan@1.2.3 orphan-reason=
== fetch-alone exit=0
  root=pkg:generic/waybill-fixture-native@1.0.0
  C104=complete  C105=-
  root dependsOn: ["pkg:github/example-invalid/waybill-fixture-dep@v2.0.0"]
  root claimed complete: true
  file-tier=0 with no edge=0
  pkg:generic/waybill-fixture-native@1.0.0 orphan-reason=
== fetch-root exit=0
  root=pkg:pypi/waybill-fixture-app@1.0.0
  C104=partial  C105=transitive-edges-unresolvable: pypi
  root dependsOn: ["pkg:generic/waybill-fixture-native@1.0.0","pkg:github/example-invalid/waybill-fixture-dep@v2.0.0","pkg:pypi/waybill-fixture-c@3.0.0"]
  root claimed complete: true
  file-tier=0 with no edge=0
  pkg:generic/waybill-fixture-native@1.0.0 orphan-reason=
== gem-c115 exit=0
  root=pkg:generic/gem-c115@27ce2f5ada438a160c99376546b9ea020e863176
  C104=complete  C105=-
  root dependsOn: ["pkg:gem/my-gem@0.1.0","pkg:gem/rails@7.2.0.alpha1","pkg:gem/rspec@3.13.0"]
  root claimed complete: true
  C115 pkg:gem/rspec-expectations@3.13.0: diff-lcs
  C115 pkg:gem/rspec-mocks@3.13.0: diff-lcs
  file-tier=0 with no edge=0
== uv-c115 exit=0
  root=pkg:pypi/waybill-fixture-app@1.0.0
  C104=complete  C105=-
  root dependsOn: ["pkg:pypi/waybill-fixture-a@1.0.0"]
  root claimed complete: true
  C115 pkg:pypi/waybill-fixture-a@1.0.0: waybill-fixture-missing
  file-tier=0 with no edge=0
== vcpkg-alone exit=0
  root=pkg:generic/vcpkg-alone@0ff9f6733584cd12c2c92d084793f63beb523cc8
  C104=complete  C105=-
  root dependsOn: ["pkg:vcpkg/waybill-fixture-port"]
  root claimed complete: true
  file-tier=0 with no edge=0
  pkg:vcpkg/waybill-fixture-port orphan-reason=
== vcpkg-root exit=0
  root=pkg:pypi/waybill-fixture-app@1.0.0
  C104=partial  C105=multi-ecosystem-partial-root: vcpkg; transitive-edges-unresolvable: pypi
  root dependsOn: ["pkg:pypi/waybill-fixture-c@3.0.0"]
  root claimed complete: true
  file-tier=0 with no edge=0
  pkg:vcpkg/waybill-fixture-port orphan-reason=foreign-build-system
```
