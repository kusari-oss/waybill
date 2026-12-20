# Before: main's Maven reader (T001)

Binary: `cargo build -p waybill` at `ce6aa7f` (the same reader code as `743cc95`), `waybill 0.22.1-dev`. Each fixture scanned with `measurements/scan.sh` (offline, fresh `HOME`, `--no-deep-hash`). Group `org.waybill.fixture` is shown as `…`.

## `chain`

```text
…/waybill-fixture-core@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-core"]  unresolved=
…/waybill-fixture-core@unknown  scope=-  lifecycle=  derivation=  tier=design  files=["waybill-fixture-mid/waybill-fixture-leaf/pom.xml"]  unresolved=no <version> in pom.xml; no dependency-reduced-pom.xml or effective-pom fallback
…/waybill-fixture-leaf@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-mid/waybill-fixture-leaf"]  unresolved=
…/waybill-fixture-mid@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-mid"]  unresolved=
…/waybill-fixture-parent@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-leaf@7.6.0-SNAPSHOT -> …/waybill-fixture-core@7.6.0-SNAPSHOT
edge …/waybill-fixture-parent@7.6.0-SNAPSHOT -> …/waybill-fixture-core@7.6.0-SNAPSHOT, …/waybill-fixture-leaf@7.6.0-SNAPSHOT, …/waybill-fixture-mid@7.6.0-SNAPSHOT
```

## `chain-explicit`

```text
…/waybill-fixture-core@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-core","waybill-fixture-mid/waybill-fixture-leaf/pom.xml"]  unresolved=
…/waybill-fixture-leaf@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-mid/waybill-fixture-leaf"]  unresolved=
…/waybill-fixture-mid@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-mid"]  unresolved=
…/waybill-fixture-parent@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-leaf@7.6.0-SNAPSHOT -> …/waybill-fixture-core@7.6.0-SNAPSHOT
edge …/waybill-fixture-parent@7.6.0-SNAPSHOT -> …/waybill-fixture-core@7.6.0-SNAPSHOT, …/waybill-fixture-leaf@7.6.0-SNAPSHOT, …/waybill-fixture-mid@7.6.0-SNAPSHOT
```

## `chain-group-only`

```text
…/waybill-fixture-core@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-core","waybill-fixture-mid/waybill-fixture-leaf/pom.xml"]  unresolved=
…/waybill-fixture-leaf@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-mid/waybill-fixture-leaf"]  unresolved=
…/waybill-fixture-mid@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-mid"]  unresolved=
…/waybill-fixture-parent@7.6.0-SNAPSHOT  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-leaf@7.6.0-SNAPSHOT -> …/waybill-fixture-core@7.6.0-SNAPSHOT
edge …/waybill-fixture-parent@7.6.0-SNAPSHOT -> …/waybill-fixture-core@7.6.0-SNAPSHOT, …/waybill-fixture-leaf@7.6.0-SNAPSHOT, …/waybill-fixture-mid@7.6.0-SNAPSHOT
```

## `scope`

```text
….ext/waybill-fixture-shared@2.0.0  scope=excluded  lifecycle=test  derivation=  tier=source  files=["waybill-fixture-a/pom.xml","waybill-fixture-b/pom.xml"]  unresolved=
….ext/waybill-fixture-testlib@4.13.2  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
…/waybill-fixture-a@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-a"]  unresolved=
…/waybill-fixture-b@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-b"]  unresolved=
…/waybill-fixture-parent@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-a@1.0.0 -> ….ext/waybill-fixture-shared@2.0.0
edge …/waybill-fixture-b@1.0.0 -> ….ext/waybill-fixture-shared@2.0.0
edge …/waybill-fixture-parent@1.0.0 -> ….ext/waybill-fixture-testlib@4.13.2, …/waybill-fixture-a@1.0.0, …/waybill-fixture-b@1.0.0
```

## `scope-swapped`

```text
….ext/waybill-fixture-shared@2.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-a/pom.xml","waybill-fixture-b/pom.xml"]  unresolved=
….ext/waybill-fixture-testlib@4.13.2  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
…/waybill-fixture-a@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-a"]  unresolved=
…/waybill-fixture-b@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["waybill-fixture-b"]  unresolved=
…/waybill-fixture-parent@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-a@1.0.0 -> ….ext/waybill-fixture-shared@2.0.0
edge …/waybill-fixture-b@1.0.0 -> ….ext/waybill-fixture-shared@2.0.0
edge …/waybill-fixture-parent@1.0.0 -> ….ext/waybill-fixture-testlib@4.13.2, …/waybill-fixture-a@1.0.0, …/waybill-fixture-b@1.0.0
```

## `plugin`

```text
….ext/waybill-fixture-managed-plugin-dep@2.1.0  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
….ext/waybill-fixture-plugin-dep@3.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
….ext/waybill-fixture-profile-dep@4.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
….ext/waybill-fixture-runtime@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
…/waybill-fixture-app@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-app@1.0.0 -> ….ext/waybill-fixture-managed-plugin-dep@2.1.0, ….ext/waybill-fixture-plugin-dep@3.0.0, ….ext/waybill-fixture-profile-dep@4.0.0, ….ext/waybill-fixture-runtime@1.0.0
```

## `profile-mgmt`

```text
….ext/waybill-fixture-managed@9.9.9  scope=-  lifecycle=  derivation=  tier=source  files=["pom.xml"]  unresolved=
…/waybill-fixture-app@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-app@1.0.0 -> ….ext/waybill-fixture-managed@9.9.9
```

## `optional`

```text
….ext/waybill-fixture-opt@1.0.0  scope=excluded  lifecycle=optional  derivation=maven-optional-element  tier=source  files=["pom.xml"]  unresolved=
…/waybill-fixture-app@1.0.0  scope=-  lifecycle=  derivation=  tier=source  files=["."]  unresolved=
edge …/waybill-fixture-app@1.0.0 -> ….ext/waybill-fixture-opt@1.0.0
```

