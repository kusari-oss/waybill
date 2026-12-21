# Probe output on main `2bf8432` (2026-12-21)

`maven2-probe.sh` with main's binary, `--offline`, an empty `HOME` unless the case says otherwise:

```
#2099 managed scope, transitive:
  t2099: pkg:generic/waybill-fixture-lib-1.0.0.jar?file-sha256=3ad5122516d13d69ad03d73f37c52f2fff4f314c45f417b4e79614d88ec55dd6  scope=-  lifecycle=-  tier=analyzed  src=-  c151=-  from=[]
  t2099: pkg:generic/waybill-fixture-transitive-1.0.0.jar?file-sha256=3ad5122516d13d69ad03d73f37c52f2fff4f314c45f417b4e79614d88ec55dd6  scope=-  lifecycle=-  tier=analyzed  src=-  c151=-  from=[]
  t2099: pkg:maven/org.waybill.fixture.ext/waybill-fixture-lib@1.0.0  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  t2099: pkg:maven/org.waybill.fixture.ext/waybill-fixture-transitive@1.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=['org.waybill.fixture.ext/waybill-fixture-lib@1.0.0']
  t2099: completeness=partial orphaned-components-detected: 2 component(s) not reachable from root; transitive-edges-unresolvable: generic
#2099 managed version, transitive:
  t2099v: pkg:maven/org.waybill.fixture.ext/waybill-fixture-lib@1.0.0  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  t2099v: completeness=complete 
#2099 managed version, transitive, with JARs:
  t2099vj: pkg:maven/org.waybill.fixture.ext/waybill-fixture-lib@1.0.0  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  t2099vj: pkg:maven/org.waybill.fixture.ext/waybill-fixture-transitive@1.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=[]
  t2099vj: pkg:maven/org.waybill.fixture.ext/waybill-fixture-transitive@2.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=['org.waybill.fixture.ext/waybill-fixture-lib@1.0.0']
  t2099vj: completeness=partial orphaned-components-detected: 4 component(s) not reachable from root; transitive-edges-unresolvable: generic
walk: a dependency's test, provided and optional dependencies:
  twalk: pkg:maven/org.waybill.fixture.ext/waybill-fixture-compiled@1.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=['org.waybill.fixture.ext/waybill-fixture-lib@1.0.0']
  twalk: pkg:maven/org.waybill.fixture.ext/waybill-fixture-optional@1.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=['org.waybill.fixture.ext/waybill-fixture-lib@1.0.0']
  twalk: pkg:maven/org.waybill.fixture.ext/waybill-fixture-provided@1.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=['org.waybill.fixture.ext/waybill-fixture-lib@1.0.0']
  twalk: pkg:maven/org.waybill.fixture.ext/waybill-fixture-tested@1.0.0  scope=-  lifecycle=-  tier=source  src=transitive  c151=-  from=['org.waybill.fixture.ext/waybill-fixture-lib@1.0.0']
  twalk: completeness=partial orphaned-components-detected: 1 component(s) not reachable from root; transitive-edges-unresolvable: generic
edges: one artifactId, two groups:
  tcollide: pkg:maven/org.waybill.fixture.a/util@1.0.0  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  tcollide: pkg:maven/org.waybill.fixture.b/util@2.0.0  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  tcollide: completeness=complete 
edges: a project outside the reactor declares another version of a module:
  tversion: pkg:maven/org.waybill.fixture/waybill-fixture-core@5.1.0  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=[]
  tversion: pkg:maven/org.waybill.fixture/waybill-fixture-core@7.0.0  scope=-  lifecycle=-  tier=source  src=-  c151=-  from=['org.waybill.fixture/waybill-fixture-demo@1.0.0', 'org.waybill.fixture/waybill-fixture-reactor@7.0.0']
  tversion: completeness=partial orphaned-components-detected: 1 component(s) not reachable from root
#2100 host repository:
  t2100-empty: pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed  scope=-  lifecycle=-  tier=design  src=workspace  c151=no <version> in pom.xml; managed versions beyond org.waybill.fixture:waybill-fixture-corp-  from=['org.waybill.fixture/waybill-fixture-svc@3.0.0']
  t2100-empty: completeness=partial transitive-edges-unresolvable: maven
  t2100-m2: pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed@5.5.5  scope=excluded  lifecycle=test  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-svc@3.0.0']
  t2100-m2: completeness=complete 
  t2100-m2repo: pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed@5.5.5  scope=excluded  lifecycle=test  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-svc@3.0.0']
  t2100-m2repo: completeness=complete 
  t2100-tree: pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed@1.1.1  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-svc@3.0.0']
  t2100-tree: completeness=complete 
  t2100-both: pkg:maven/org.waybill.fixture.ext/waybill-fixture-managed@1.1.1  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-svc@3.0.0']
  t2100-both: completeness=complete 
#1776 module scanned alone (parent at ../pom.xml), and the reactor from its root:
  t1776-module: pkg:maven/org.waybill.fixture.ext/waybill-fixture-x  scope=-  lifecycle=-  tier=design  src=workspace  c151=no <version> in pom.xml; managed versions beyond org.waybill.fixture:waybill-fixture-react  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  t1776-module: completeness=partial transitive-edges-unresolvable: maven
  t1776-root: pkg:maven/org.waybill.fixture.ext/waybill-fixture-x@1.4.19  scope=-  lifecycle=-  tier=source  src=workspace  c151=-  from=['org.waybill.fixture/waybill-fixture-app@1.0.0']
  t1776-root: pkg:maven/org.waybill.fixture/waybill-fixture-app@1.0.0  scope=-  lifecycle=-  tier=source  src=-  c151=-  from=['org.waybill.fixture/waybill-fixture-reactor@1.0.0']
  t1776-root: completeness=complete 
#1777 root-only:
  t1777-rootonly: pkg:maven/org.waybill.fixture/waybill-fixture-reactor@1.0.0  scope=-  lifecycle=-  tier=source  src=-  c151=-  from=[]
  t1777-rootonly: completeness=partial project-discovery-scope: 1 project(s) dropped from maven
#2028 two templates, one coordinate:
  t2028: pkg:maven/junit/junit@4.12  scope=excluded  lifecycle=test  tier=design  src=-  c151=declared in build.gradle; US2 cache reader had no matching seed  from=['helloworld/HelloWorld@1.0']
  t2028: pkg:maven/junit/junit@4.13.1  scope=excluded  lifecycle=test  tier=source  src=workspace  c151=-  from=[]
  t2028: pkg:maven/helloworld/HelloWorld@1.0  scope=-  lifecycle=-  tier=source  src=-  c151=-  from=[]
  t2028: completeness=partial orphaned-components-detected: 1 component(s) not reachable from root
```

`realjar-probe.sh`:

```
pkg:generic/junit-4.13.2.jar [file] orphan=unowned-archive
pkg:maven/junit/junit@4.13.2 [library] orphan=-
pkg:maven/org.hamcrest/hamcrest-core@1.3 [library] orphan=-
pkg:maven/org.hamcrest/hamcrest-library@1.3 [library] orphan=-
```

`parent-probe.sh` (deps.dev and Maven Central, 2026-12-21):

```
deps.dev requirements org.springframework.boot:spring-boot-starter-parent:3.2.2: HTTP 200 432395B 0.268522s
Maven Central pom org.springframework.boot:spring-boot-starter-parent:3.2.2: HTTP 200 12834B 0.062234s
deps.dev requirements org.springframework.boot:spring-boot-dependencies:3.2.2: HTTP 200 469704B 0.192218s
Maven Central pom org.springframework.boot:spring-boot-dependencies:3.2.2: HTTP 200 110774B 0.064831s
deps.dev requirements unknown parent (run 1): HTTP 404 0.098526s
deps.dev requirements unknown parent (run 2): HTTP 404 0.095947s
deps.dev requirements unknown parent (run 3): HTTP 404 0.090799s
deps.dev requirements starter-parent (run 1): HTTP 200 0.136833s
deps.dev requirements starter-parent (run 2): HTTP 200 0.142219s
deps.dev requirements starter-parent (run 3): HTTP 200 0.239788s
```

starter-parent `:requirements`: keys `parent`, `dependencies`, `dependencyManagement`, `properties`, `repositories`, `profiles`; 1,496 `dependencyManagement` entries (1,456 `origin: management`, 40 `import`; `resolvedScope` empty for 1,454, `import` 40, `provided` 2); `org.springframework.boot:spring-boot-starter-web` `resolvedVersion` `3.2.2`. Unknown parent body: `requirements not found`.
