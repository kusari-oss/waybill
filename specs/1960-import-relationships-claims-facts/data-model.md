# Data model: imports supply relationships, path claims and document facts

## Relationship type

`provides` joins the five dependency types (`depends_on`, `dev_depends_on`, `build_depends_on`, `test_depends_on`, `optional_depends_on`). It means "the source component provides or implements the target", for example a library providing an interface or an algorithm. It is not a dependency.

| Format | `provides` written as |
|---|---|
| CycloneDX | `dependencies[ref=<from>].provides[]` includes `<to>` |
| SPDX 2.3 | `relationshipType: OTHER`, `comment: "provides"` |
| SPDX 3 | `Relationship` with `relationshipType: other`, `comment: "provides"` |

| Pass | Follows `provides` |
|---|---|
| graph completeness, orphan classification, `--split` projection | yes (reachability) |
| scope propagation, transitive dev scope, lifecycle typing, test scope, dependency counting | no |

## Cataloger document v1: newly importable sections

| Section | Shape | Import rules |
|---|---|---|
| `relationships[]` | `{"from": <purl>, "to": <purl>, "type": <one of the six>}` | read as strings, checked in `check()`: both purls valid, the type one of `RelationshipKind`'s six; refusals name `relationships[i]` |
| `claims.other[]` | relative path | spec 1958's path rules; `claims.os` must be empty |
| `facts[]` | `{"id": <key>, "value": <any JSON>}` | key bare (emitted `<cataloger>:<key>`) or `<cataloger>:<name>`; `waybill:` and other prefixes refused; no key repeats after prefixing |

Unchanged: `records` and `components` are still refused, and `status` must be `ran`.

## Joining the scan

| Item | Where | Notes |
|---|---|---|
| relationships | after entry-derived edges, before the component passes | an end not among the components present then (package readers, binary tier, imports) drops the edge (WARN, C328); otherwise kept with provenance `cataloger:<id>`; duplicates kept once in the graph, listed under each supplying cataloger in C327 |
| claims | `ClaimKind::Imported`: the shared union and a third union, `imported`, before any reader of claims (imports run first) | each path with its canonical form and, on Unix, its inode when it exists; a missing path is accepted with a WARN. The binary tier, Maven, the Go-binary reader and the licence-file reader all skip such a file. OS and `.ipk` claims unchanged |
| facts | one document-scope row per key | not `DocumentFact`s; carried with the imported document |

## New catalog rows

| Row | Key | Scope | Value |
|---|---|---|---|
| (relationship) | `provides` | relationship | CycloneDX `provides`; SPDX `OTHER`/`other` + comment |
| C327 | `waybill:imported-relationships` | document | sorted `[{cataloger, from, to, type}]` of kept imported edges |
| C328 | `waybill:imported-relationships-dropped` | document | sorted `[{cataloger, from, to, type}]` of dropped imported edges |

Plugin facts have no catalog rows: their keys are the plugin's own.

## `--split`

A provided component goes to its provider's document. C327, C328 and plugin facts are copied whole into every split document.

## Ordering

| | Run (finalize) order | Entry order |
|---|---|---|
| imported catalogers | first | last (after every built-in) |
| built-in catalogers | as before | as before |

## State

None persists.
