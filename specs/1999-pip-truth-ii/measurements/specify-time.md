# Specify time (2026-12-23)

Main `a1e1f7d` (debug, macOS arm64). `probe.sh` output verbatim.

```text
== vcs (exit 0)
  pkg:generic/vcs@0.0.0 scope=- 
  pkg:github/example/waybill-fixture-gitpkg@v1.0 scope=- source-files=["requirements.txt"] requirement-ranges=["git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0"] sbom-tier=source unresolved-reason=distribution name not in the requirement
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: github
  edge vcs@0.0.0 -> pkg:github/example/waybill-fixture-gitpkg@v1.0
== vcs-two (exit 0)
  pkg:generic/vcs-two@0.0.0 scope=- 
  pkg:github/example/waybill-fixture-gitpkg@v1.0 scope=- source-files=["requirements-dev.txt","requirements.txt"] requirement-ranges=["git+https://github.com/example/waybill-fixture-gitpkg.git@v1.0"] sbom-tier=source unresolved-reason=distribution name not in the requirement
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: github
  edge vcs-two@0.0.0 -> pkg:github/example/waybill-fixture-gitpkg@v1.0
== editable/root (exit 0)
  pkg:generic/root@0.0.0 scope=- 
  pkg:pypi/waybill-fixture-exact@1.4.0 scope=- source-files=["requirements.txt"] requirement-ranges=["waybill-fixture-exact==1.4.0"] sbom-tier=source
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: pypi; declarations-unread: 1 pip
  unnamed-declarations=[{"declaration":"../outside-b","file":"requirements.txt","reason":"path-outside-scan-root"}]
  edge root@0.0.0 -> pkg:pypi/waybill-fixture-exact@1.4.0
== editable-in (exit 0)
  pkg:pypi/waybill-fixture-app@0.1.0 scope=- sbom-tier=source source-files=["."]
  pkg:pypi/waybill-fixture-sub@0.1.0 scope=- source-files=["sub"] sbom-tier=source
  graph-completeness=complete
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-sub@0.1.0
== cmake (exit 0)
  pkg:generic/openssl@1.1.0 scope=- source-files=["CMakeLists.txt"] sbom-tier=source
  pkg:generic/waybill_fixture_app scope=- sbom-tier=source source-files=["CMakeLists.txt"]
  graph-completeness=complete
  edge pkg:generic/waybill_fixture_app -> pkg:generic/openssl@1.1.0
== cmake-alone (exit 0)
  pkg:generic/openssl scope=- source-files=["CMakeLists.txt"] requirement-ranges=[">=1.1.0"] sbom-tier=design unresolved-reason=find_package() states a requirement; the version found at build time is not in source
  pkg:generic/waybill_fixture_app scope=- sbom-tier=source source-files=["CMakeLists.txt"]
  graph-completeness=partial
  graph-completeness-reason=transitive-edges-unresolvable: generic
  edge pkg:generic/waybill_fixture_app -> pkg:generic/openssl
== pip-recon (exit 0)
  pkg:pypi/waybill-fixture-app@0.1.0 scope=- sbom-tier=source source-files=[".","uv.lock"]
  pkg:pypi/waybill-fixture-pad@1.2.0 scope=- source-files=["requirements.txt","uv.lock"] sbom-tier=source
  graph-completeness=complete
  edge pkg:pypi/waybill-fixture-app@0.1.0 -> pkg:pypi/waybill-fixture-pad@1.2.0
```
