# Specify-time measurements (2026-12-21)

Binary: main `07be8bf` (`waybill 0.22.1-dev`; main's head `32aabe9` changes only bench docs). `--offline`, `--no-deep-hash`, CycloneDX JSON. Synthetic `waybill-fixture-*` trees, built by the probes in this directory:

```sh
specs/1987-jvm-host-reads/measurements/gradle-cache-probe.sh <waybill> <out-dir>
specs/1987-jvm-host-reads/measurements/edges-probe.sh <waybill> <out-dir>
```

## Output

```text
## gradle-cache-probe.sh
empty	components=[pkg:generic/waybill-fixture-app pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0]	cache-freshness=[]	C104=partial | transitive-edges-unresolvable: maven
warm	components=[pkg:maven/org.waybill.fixture.ext/waybill-fixture-dep@1.0.0 pkg:maven/org.waybill.fixture.ext/waybill-fixture-leaf@1.0.0]	cache-freshness=[fresh]	C104=complete

## edges-probe.sh
tree-with-jar	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[waybill-fixture-child@1.0.0]	dep-claim=complete
tree-pom-no-jar	components=[waybill-fixture-child@1.0.0 waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
host-no-flag	components=[waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
host-flag	components=[waybill-fixture-dep@1.0.0]	dep-edges=[]	dep-claim=unknown
```

## The Gradle pair, whole documents (`gradle-cache-probe.sh`)

| | empty `HOME` | `HOME` with the Gradle cache |
|---|---|---|
| root | `pkg:generic/t@0.0.0` → `waybill-fixture-app` | `pkg:generic/t@0.0.0` → `waybill-fixture-dep@1.0.0` |
| `waybill-fixture-app` (the Gradle project) | present, tier `source`, → `dep` | absent |
| `waybill-fixture-dep@1.0.0` | tier `design`, `gradle-subproject-tier=static`, no edges | tier `source`, `gradle-subproject-tier=cache`, `cache-freshness=fresh`, → `leaf` |
| `waybill-fixture-leaf@1.0.0` | absent | tier `source`, `source-files=["build.gradle"]`, `cache-freshness=fresh`; `build.gradle` does not declare it |
| C104 | `partial`, `transitive-edges-unresolvable: maven` | `complete` |

Nothing in the warm document names the host or the cached POMs.

## Where the readers look outside the scan root (code read, main `07be8bf`)

- **Gradle:** `gradle/cache_reader.rs::discover_cache`: `WAYBILL_TEST_GRADLE_CACHE` (tests), else `$GRADLE_USER_HOME/caches/modules-2/files-2.1`, else `$HOME/.gradle/caches/modules-2/files-2.1`. No flag gates it, and it does not depend on the scan mode or root. `gradle/ladder.rs::resolve` tries it after the subprocess tier (`--gradle-resolve`) on every scan.
- **Maven:** `maven.rs::MavenRepoCache` reads `$M2_REPO`, `$MAVEN_HOME/repository` and `$HOME/.m2/repository` only when `--maven-host-repository` is given (spec 1985, #2100). The tree's repositories (`root/.m2/repository`, `home/*/.m2/repository`, `usr/share/maven-repo`) are consulted first; the host's are a fallback.
- **Not a scan read:** the m663 cache-probe resolver (`resolve/resolvers/cache_probe/`) runs in `sbom generate`'s resolution pipeline only. It matches paths a traced build opened against the host's cache locations, and reads no file.
- **Other readers, tracked separately:** Go's module cache (#2129), cargo's git checkout cache (#2130). Haskell's stack compiler and the nix caches are not yet checked.
