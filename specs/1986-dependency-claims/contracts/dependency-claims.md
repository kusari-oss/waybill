# Contract: what a document says about dependencies it did not read (spec 1986)

Everything here is observable by a second component: a document consumer, a reachability tool, the corpus harness or the parity extractors. Each item names the format-mapping row it changes.

## 1. A component's dependency claim (CycloneDX `compositions[]`, SPDX 3; FR-001–FR-003)

- **Not read:** a component whose own dependency list was not read (research R2) appears in the shared `{"aggregate": "unknown", "dependencies": [...]}` record and in no `complete` dependencies record.
- **SPDX 3:** such a component has one `dependsOn → NoAssertionElement` relationship with `completeness: noAssertion`, the existing unknown-leaf shape.
- **Everyone else is unchanged:** the other components of its ecosystem keep the claim milestone 866 gives them today. The `assemblies` aggregates are unchanged.
- **The root:** when any project in the document declared dependencies the scan did not emit (a lockless cargo or gem project, research R3), the root's `{"aggregate": "complete", "dependencies": [<target>]}` record is not emitted. When that project is the subject, its ref is in the shared `unknown` record.
- **SPDX 2.3:** carries no per-component claim. Its E1 annotation fires exactly when CycloneDX emits a `complete` record (spec 1654).

## 2. C105 `waybill:graph-completeness-reason`

- **`transitive-edges-unresolvable: <ecosystems>`** also names an ecosystem with a component whose dependency list was not read. The template is unchanged.
  - Reachability tools following `reading-a-mikebom-sbom.md`'s contract skip or flag that ecosystem, which is correct.
  - Unlike the design-tier cause, this cause does not make the rest of the ecosystem `unknown` in `compositions[]`.
- **`declarations-unread: <N> <reader>[, ...]`** also counts the `cargo`, `gem` and `swift` readers.
- **C104** is `partial` whenever either fires, as today.

## 3. C341 `waybill:unnamed-declarations`: three reasons

| `reason` | Written when | `file` | `declaration` |
|---|---|---|---|
| `cargo-lock-absent` | a `Cargo.toml` no `Cargo.lock` in the scan root governs declares a dependency | the `Cargo.toml` | `<name> = <value as written>`, one line, e.g. `serde = "1.0"` or `foo = { path = "../foo" }` |
| `gem-lock-absent` | a `Gemfile` with no sibling `Gemfile.lock` declares a `gem`; or a `*.gemspec` declares a runtime dependency and no `Gemfile.lock` resolves it: none beside it, and none in the scan that lists the gem by name (a monorepo's `PATH` specs) | the `Gemfile` or `*.gemspec` | the call as written, one line, e.g. `gem 'rails', '~> 7.1'` |
| `swift-resolved-absent` | a `Package.swift` with no sibling `Package.resolved` declares a `.package(...)` | the `Package.swift` | the string literal after `url:`, `path:` or `id:` (the package's URL, path or registry id), or the call's text when that argument is not a literal |

Rows are sorted and deduplicated, as today. `file` is scan-root-relative.

## 4. C151 `waybill:unresolved-reason`: an absent imported BOM (FR-005)

For a versionless dependency with no absent parent, but with an imported BOM that neither the tree nor deps.dev supplied:

```
no <version> in pom.xml; managed versions from the imported BOM <g>:<a>:<v> are unknown (the BOM is not in the scan root[, nor in the host's local repository]; <outcome>)
```

- **`<outcome>`** is one of `deps.dev was not asked`, `deps.dev does not know it` or `the deps.dev lookup failed`, as for a parent (spec 1985).
- **Several BOMs:** they are named in declaration order, `<g:a:v>, <g:a:v>`, with the outcome of the first.
- **An absent parent's text is unchanged** and takes precedence.

## 5. C345 `waybill:management-source`: an array (FR-006)

```json
"waybill:management-source": [
  {"source": "host-repository", "from": "org/x/parent/3.0.0/parent-3.0.0.pom", "decided": ["version"]},
  {"source": "host-repository", "from": "org/x/dep/1.0.0/dep-1.0.0.jar", "decided": ["hashes"]}
]
```

- **Ordering:** one element per distinct `(source, from)`, sorted by `source` then `from`. `decided` is ordered `version`, `scope`, `hashes`.
- **No host path:** `from` is never an absolute host path.
- **`hashes`:** recorded only when the JAR (and its sidecar) came from the host's repository.
- **CycloneDX `evidence.identity[]`:** carries the version's source, read from the element whose `decided` holds `version`.
- **Same in every format:** the value is identical in CycloneDX, SPDX 2.3 and SPDX 3 (parity row, SymmetricEqual).

## 6. What does not change

- **Components and edges:** no component is added or removed, and no edge changes. The exceptions are the Maven sidecar-and-JAR fix, which can only remove a hash that came from a different root than its JAR, and online deps.dev, as today.
- **Claims of components whose lists were read:** lockfiles that record each package's dependencies, compiled requirements files, in-tree modules, installed `dist-info`, and deps.dev's graph online.
