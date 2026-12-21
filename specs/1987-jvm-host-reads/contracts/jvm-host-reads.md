# Contract: JVM host reads

What a second component can observe: the CLI, and the documents in all three formats.

## CLI

```text
waybill sbom scan --gradle-host-cache
```

- **Default off.** With it, the Gradle reader reads `$GRADLE_USER_HOME/caches/modules-2/files-2.1`, else `$HOME/.gradle/caches/modules-2/files-2.1`.
- **No environment equivalent:** as the other Gradle flags, it reaches the reader through the catalog context (spec 1690); the scan command writes `WAYBILL_GRADLE_HOST_CACHE` on every run, so a hand-set value has no effect.
- **Independent of:** `--gradle-resolve` and `--maven-host-repository`.
- **Help text,** in the form of `--maven-host-repository`'s: off by default, a scan reads only its own tree, and what the cache decided is recorded in `waybill:management-source`.

## Invariants

1. **One document per commit (FR-001, FR-002).** Without `--gradle-host-cache` and `--maven-host-repository`, the Maven and Gradle readers read nothing outside the scan root. Two scans of one tree with different `HOME`s or `GRADLE_USER_HOME`s give equal documents, after masking serial numbers and timestamps.
2. **The opt-in only adds (FR-005).** The document with `--gradle-host-cache` holds every component (by package URL) and every edge of the document without it.
3. **Every host contribution is recorded (FR-003, FR-004).** A component whose dependency list came from the host has a C345 element with `decided` containing `dependencies`, whose `from` is relative (no leading `/`, no drive letter, no `..`).
4. **A read list is an edge list (FR-006–FR-008).** A declared Maven dependency whose POM the scan read has that POM's dependencies as edges. Its dependencies are `complete` only when every one of those edges reaches a component.

## C345, new values

```json
[{"source": "gradle-cache", "from": "org.waybill.fixture.ext/waybill-fixture-dep/1.0.0/0000000000000000000000000000000000000000/waybill-fixture-dep-1.0.0.pom", "decided": ["dependencies"]}]
```

```json
[{"source": "host-repository", "from": "org/waybill/fixture/ext/waybill-fixture-dep/1.0.0/waybill-fixture-dep-1.0.0.pom", "decided": ["dependencies"]}]
```

- **CycloneDX:** a component `properties[]` entry.
- **SPDX 2.3 and 3:** an annotation in the `MikebomAnnotationCommentV1` envelope.

The three formats carry the same array (the C345 parity extractor, `SymmetricEqual`).

## Other properties

- **`waybill:source-type` `transitive`:** now also on Gradle cache-added coordinates.
- **`waybill:gradle-subproject-tier`:**
  - a direct declaration keeps `static` under the opt-in;
  - cache-added coordinates are `cache`;
  - C146's document-scope tier is `cache` for a project the cache augmented.
