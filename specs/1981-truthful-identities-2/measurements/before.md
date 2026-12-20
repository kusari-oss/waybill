# Before (T001)

Base binary: main `37f369e` (no code change on the branch at build time), `waybill 0.22.1-dev`, copied to scratch as `waybill-base`.

## maven

```text
pkg:maven/${project.groupId}/waybill-fixture-core@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["waybill-fixture-core","waybill-fixture-app/pom.xml"]  role=main-module  unresolved=  range=
pkg:maven/org.waybill.fixture/waybill-fixture-app@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["waybill-fixture-app"]  role=main-module  unresolved=  range=
pkg:maven/org.waybill.fixture/waybill-fixture-parent@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["."]  role=main-module  unresolved=  range=
waybill:graph-completeness=complete
```

## maven-dedup

```text
pkg:maven/org.waybill.fixture.alpha/waybill-fixture-common@2.0.0  version=2.0.0  tier=source  scope=-  files=["pom.xml"]  role=  unresolved=  range=
pkg:maven/org.waybill.fixture/waybill-fixture-app@1.0.0  version=1.0.0  tier=source  scope=-  files=["."]  role=main-module  unresolved=  range=
waybill:graph-completeness=complete
```

## maven-unknown

```text
pkg:maven/org.waybill.fixture/waybill-fixture-app@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["waybill-fixture-app"]  role=main-module  unresolved=  range=
pkg:maven/org.waybill.fixture/waybill-fixture-core@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["waybill-fixture-app/pom.xml"]  role=main-module  unresolved=  range=
pkg:maven/org.waybill.fixture/waybill-fixture-core@unknown  version=unknown  tier=design  scope=-  files=["waybill-fixture-db/pom.xml"]  role=  unresolved=no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback  range=
pkg:maven/org.waybill.fixture/waybill-fixture-db@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["waybill-fixture-db"]  role=main-module  unresolved=  range=
pkg:maven/org.waybill.fixture/waybill-fixture-parent@1.4.0-SNAPSHOT  version=1.4.0-SNAPSHOT  tier=source  scope=-  files=["."]  role=main-module  unresolved=  range=
waybill:graph-completeness=complete
```

## vcpkg

```text
pkg:vcpkg/waybill-fixture-png@1.6.43  version=1.6.43  tier=source  scope=-  files=["vcpkg.json"]  role=  unresolved=  range=
pkg:vcpkg/waybill-fixture-zlib@1.3  version=1.3  tier=source  scope=-  files=["vcpkg.json"]  role=  unresolved=  range=
waybill:graph-completeness=complete
```

## conan

```text
pkg:conan/waybill-fixture-direct@1.0.0  version=1.0.0  tier=source  scope=-  files=["conanfile.txt"]  role=  unresolved=  range=
pkg:conan/waybill-fixture-ranged@[>=1.2 <2]  version=[>=1.2 <2]  tier=source  scope=-  files=["conanfile.txt"]  role=  unresolved=  range=
pkg:conan/waybill-fixture-tool@0.4.0  version=0.4.0  tier=source  scope=excluded  files=["conanfile.txt"]  role=  unresolved=  range=
waybill:graph-completeness=complete
```

## gradle

```text
pkg:maven/org.waybill.fixture/waybill-fixture-literal@5.16.0  version=5.16.0  tier=design  scope=-  files=["svc"]  role=  unresolved=declared in build.gradle; US2 cache reader had no matching seed  range=
waybill:graph-completeness=partial
waybill:graph-completeness-reason=transitive-edges-unresolvable: maven
```

## pants

```text
pkg:generic/python-default?pants-namespace=python  version=-  tier=source  scope=-  files=["3rdparty/python-default.lock"]  role=  unresolved=  range=
pkg:generic/waybill-fixture-gitpkg@0.4.0  version=0.4.0  tier=source  scope=-  files=["3rdparty/python-default.lock"]  role=  unresolved=  range=
pkg:pypi/waybill-fixture-gitpkg?vcs_url=git+https://github.com/example/waybill-fixture-gitpkg.git%40master  version=-  tier=design  scope=-  files=["requirements.txt"]  role=  unresolved=VCS requirement: its ref is in vcs_url, not a release version  range=
pkg:pypi/waybill-fixture-ranged  version=-  tier=design  scope=-  files=["requirements.txt"]  role=  unresolved=no version specifier in requirements.txt; no uv.lock / poetry.lock fallback  range=
pkg:pypi/waybill-fixture-ranged@1.2.0  version=1.2.0  tier=source  scope=-  files=["3rdparty/python-default.lock"]  role=  unresolved=  range=
waybill:graph-completeness=partial
waybill:graph-completeness-reason=transitive-edges-unresolvable: pypi
```

## uvgit

```text
pkg:generic/waybill-fixture-gitpkg@0.4.0  version=0.4.0  tier=source  scope=-  files=["uv.lock"]  role=  unresolved=  range=
pkg:pypi/waybill-fixture-gitpkg?vcs_url=git+https://github.com/example/waybill-fixture-gitpkg.git%40master  version=-  tier=design  scope=-  files=["requirements.txt"]  role=  unresolved=VCS requirement: its ref is in vcs_url, not a release version  range=
pkg:pypi/waybill-fixture-ranged@1.2.0  version=1.2.0  tier=source  scope=-  files=["uv.lock"]  role=  unresolved=  range=
pkg:pypi/waybill-fixture-uvapp@0.1.0  version=0.1.0  tier=source  scope=-  files=[".","uv.lock"]  role=main-module  unresolved=  range=
waybill:graph-completeness=partial
waybill:graph-completeness-reason=transitive-edges-unresolvable: pypi
```

