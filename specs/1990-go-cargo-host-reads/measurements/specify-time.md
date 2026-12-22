# Specify-time measurements (main `fd362827d`, 2026-12-22)

## `go-host-probe.sh`

`bash go-host-probe.sh <main's waybill> <out>`, run twice into different output directories: byte-identical output (`cmp`). Requires `go` on PATH (here `go1.27.5 darwin/arm64`); no network (a `file://` module proxy). 10 rows:

```text
cold	C104=partial (go-transitive-coverage-degraded: 3 transitive edge(s) not populated)	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-indirect[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-unused[claim=unknown src=go-sum-fallback incl=unknown -> -]
cold-no-go	C104=partial (go-transitive-coverage-degraded: 3 transitive edge(s) not populated)	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-indirect[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-unused[claim=unknown src=go-sum-fallback incl=unknown -> -]
warm-home	C104=complete	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=complete src=module-cache incl=- -> waybill-fixture-indirect] waybill-fixture-indirect[claim=complete src=module-cache incl=- -> -] waybill-fixture-unused[claim=complete src=module-cache incl=not-needed -> -]
warm-gomodcache	C104=complete	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=complete src=module-cache incl=- -> waybill-fixture-indirect] waybill-fixture-indirect[claim=complete src=module-cache incl=- -> -] waybill-fixture-unused[claim=complete src=module-cache incl=not-needed -> -]
warm-gopath	C104=partial (go-transitive-coverage-degraded: 3 transitive edge(s) not populated)	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=unknown src=go-sum-fallback incl=- -> -] waybill-fixture-indirect[claim=unknown src=go-sum-fallback incl=- -> -] waybill-fixture-unused[claim=unknown src=go-sum-fallback incl=not-needed -> -]
warm-home-no-go	C104=complete	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=complete src=module-cache incl=- -> waybill-fixture-indirect] waybill-fixture-indirect[claim=complete src=module-cache incl=- -> -] waybill-fixture-unused[claim=complete src=module-cache incl=- -> -]
online-cold	C104=partial (go-transitive-coverage-degraded: 3 transitive edge(s) not populated)	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-indirect[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-unused[claim=unknown src=go-sum-fallback incl=unknown -> -]
online-warm-home	C104=complete	waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=complete src=go-mod-graph incl=- -> waybill-fixture-indirect] waybill-fixture-indirect[claim=complete src=go-mod-graph incl=- -> -] waybill-fixture-unused[claim=complete src=go-mod-graph incl=not-needed -> -]
image-cold	C104=partial (go-transitive-coverage-degraded: 3 transitive edge(s) not populated)	waybill-fixture-app:1[claim=complete src=- incl=- -> waybill-fixture-app] waybill-fixture-app[claim=unknown src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-indirect[claim=unknown src=go-sum-fallback incl=unknown -> -] waybill-fixture-unused[claim=unknown src=go-sum-fallback incl=unknown -> -]
image-warm-home	C104=complete	waybill-fixture-app:1[claim=complete src=- incl=- -> waybill-fixture-app] waybill-fixture-app[claim=complete src=- incl=- -> stdlib,waybill-fixture-dep,waybill-fixture-indirect,waybill-fixture-unused] waybill-fixture-dep[claim=complete src=module-cache incl=- -> waybill-fixture-indirect] waybill-fixture-indirect[claim=complete src=module-cache incl=- -> -] waybill-fixture-unused[claim=complete src=module-cache incl=not-needed -> -]
```

## Real trees: the cached corpus clones, `--offline`, empty `HOME` against this machine's (`~/go/pkg/mod`, 28 GB)

```text
go-cobra empty: {'comps': 7, 'edges': 5, 'c104': 'partial', 'srcs': {'go-sum-fallback': 6}, 'incl': {'unknown': 6}, 'claims': {'complete': 1, 'unknown': 8, 'incomplete_first_party_only': 0}}
go-cobra host:  {'comps': 7, 'edges': 7, 'c104': 'complete', 'srcs': {'module-cache': 6}, 'incl': {'not-needed': 1}, 'claims': {'complete': 9, 'incomplete_first_party_only': 0}}
go-opentelemetry empty: {'comps': 333, 'edges': 277, 'c104': 'partial', 'srcs': {'go-sum-fallback': 302}, 'incl': {'unknown': 297}, 'claims': {'unknown': 334, 'complete': 1, 'incomplete_first_party_only': 0}}
go-opentelemetry host:  {'comps': 333, 'edges': 1555, 'c104': 'partial', 'srcs': {'module-cache': 298, 'go-sum-fallback': 4}, 'incl': {'not-needed': 38}, 'claims': {'unknown': 334, 'complete': 1, 'incomplete_first_party_only': 0}}
```

(`claims` counts the CycloneDX composition records' `dependencies` by aggregate; `srcs` and `incl` count components by `waybill:go-transitive-source` and `waybill:build-inclusion`.)

## The committed public-corpus goldens

| Target | `go-transitive-source` | `build-inclusion` | C104 | edges |
|---|---|---|---|---|
| `go-cobra` | `go-sum-fallback` ×6 | `unknown` ×6 | `partial` | 6 |
| `go-opentelemetry` | `go-sum-fallback` ×302 | `unknown` ×297 | `partial` | 281 |
| `pants-example-golang` | `go-sum-fallback` ×2 | `unknown` ×2 | `partial` | 4 |

All match the empty-cache profile. That CI's runner holds no Go module cache is inference from these; the runner was not inspected. (Edge counts differ slightly from this Mac's empty-`HOME` run, 5 and 277: the goldens are Linux.)

## cargo online (#2134): the committed `optional_dep/cargo` fixture

`--no-deps-dev --no-clearly-defined --enrich-no-cache`, `CARGO_HOME` unset, CycloneDX:

| Crate | empty `HOME` | this machine's `HOME` | `--offline`, this machine's `HOME` |
|---|---|---|---|
| `proc-macro2` | required | `excluded`, lifecycle `build` | required |
| `quote` | required | `excluded`, lifecycle `build` | required |
| `serde_derive` | required | `excluded`, lifecycle `build` | required |
| `syn` | required | `excluded`, lifecycle `build` | required |
| `unicode-ident` | required | `excluded`, lifecycle `build` | required |
| `once_cell` | `excluded`, `optional` | the same | the same |
| `serde`, `serde_core` | required | required | required |

C104 `complete` in all three.
