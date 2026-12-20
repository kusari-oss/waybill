# Before: main's readers (T001)

Binary: `cargo build -p waybill` at `543f447`, `waybill 0.22.1-dev`. Each fixture scanned with `measurements/scan.sh` (offline, fresh `HOME`, `--no-deep-hash`); `kts` with `EXTRA_ARGS=--include-declared-deps`. Group `org.waybill.fixture` is shown as `…`, and the scan root as `<ROOT>`.

## `edges`

```text
pkg:generic/edges@0.0.0  scope=-  lifecycle=  derivation=  tier=  files=  unresolved=
…/waybill-fixture-compileonly@3.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["svc"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-impl@1.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["svc"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-rootdep@1.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["<ROOT>"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-testdep@2.0.0  scope=excluded  lifecycle=test  derivation=  tier=design  files=["svc"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
edge edges@0.0.0 -> …/waybill-fixture-compileonly@3.0.0, …/waybill-fixture-impl@1.0.0, …/waybill-fixture-rootdep@1.0.0, …/waybill-fixture-testdep@2.0.0
```

## `edges-npm`

```text
…/waybill-fixture-compileonly@3.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["svc"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-impl@1.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["svc"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-rootdep@1.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["<ROOT>"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-testdep@2.0.0  scope=excluded  lifecycle=test  derivation=  tier=design  files=["svc"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
pkg:npm/waybill-fixture-npm  scope=-  lifecycle=  derivation=  tier=design  files=["package.json"]  unresolved=workspace member; no lockfile-resolved version
pkg:npm/waybill-fixture-web@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge pkg:npm/waybill-fixture-web@1.0.0 -> pkg:npm/waybill-fixture-npm
```

## `lock`

```text
pkg:generic/lock@0.0.0  scope=-  lifecycle=  derivation=  tier=  files=  unresolved=
…/waybill-fixture-lib@1.2.3  scope=-  lifecycle=  derivation=  tier=source  files=["jvmapp","jvmapp/gradle.lockfile"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
edge lock@0.0.0 -> …/waybill-fixture-lib@1.2.3
```

## `kts`

```text
pkg:generic/kts@0.0.0  scope=-  lifecycle=  derivation=  tier=  files=  unresolved=
…/waybill-fixture-literal@2.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["build.gradle.kts"]  unresolved=Kotlin DSL buildscript declaration; --include-declared-deps enables emission
edge kts@0.0.0 -> …/waybill-fixture-literal@2.0.0
```

## `groovy-control`

```text
pkg:generic/groovy-control@0.0.0  scope=-  lifecycle=  derivation=  tier=  files=  unresolved=
…/waybill-fixture-literal@2.0.0  scope=-  lifecycle=  derivation=  tier=design  files=["<ROOT>"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
edge groovy-control@0.0.0 -> …/waybill-fixture-literal@2.0.0
```

## `dedup`

```text
….ext/waybill-fixture-shared@2.0.0  scope=-  lifecycle=  derivation=maven-optional-element  tier=source  files=["<ROOT>","pom.xml"]  unresolved=declared in build.gradle; US2 cache reader had no matching seed
…/waybill-fixture-app@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-app@1.0.0 -> ….ext/waybill-fixture-shared@2.0.0
```

## Real trees and the bench (base binary)

Offline, a fresh `HOME`, all three formats; the quality-corpus targets with the harness's `--root-name`/`--root-version` (`xtask/src/quality/measure.rs`), the bench fixture in the bench's default mode (CycloneDX only, deep hashing). Components count every nested object with a `bom-ref` and a `name`; edges count every `dependsOn` entry.

| Tree | Commit | Components | Edges | Subject | Bytes |
|---|---|---|---|---|---|
| opfab/operatorfabric-core | `b5f9068` | 1751 | 3746 | `pkg:github/opfab/operatorfabric-core@b5f9068…` | 4,481,023 |
| apache/solr (`gradle-apache-solr`) | tag `28c1bc1` → commit `6c6c48a`; 36 `build.gradle`, 1 `build.gradle.kts` | 1206 | 1389 | `pkg:generic/gradle-solr@x` (operator override) | 3,697,604 |
| bitwarden/android (`gradle-bitwarden-android`) | `d817f6b`; 0 `build.gradle`, 11 `build.gradle.kts` | 345 | 151 | `pkg:generic/gradle-bitwarden@x` (operator override) | 670,513 |
| bench `gradle-multi-project-medium` | fixtures `891f6342` | 46 | 46 | `pkg:generic/waybill-fixture-gradle-root@0.0.0` | 142,285 (= `docs/perf/baseline.json`) |
