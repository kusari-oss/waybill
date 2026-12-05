# Contract: root selection when a reader was lost

## What a lost reader stands for

| C255 reason | Unseen project |
|---|---|
| a known gap (`unsupported-lockfile-version`) naming a file | at that file's directory |
| a known gap naming no file | anywhere in the scanned tree |
| any failure (`undeclared-fact`, `registration-failed`), with or without a file | anywhere in the scanned tree |
| `input-unavailable` | nothing: the reader's results are present |

## The rule

- A project (main module) is chosen by a rule that infers from what the scan found only if its own directory contains every unseen project. A directory contains itself and everything beneath it. Only the scan root contains "anywhere".
- A project whose directory the scan cannot derive contains nothing.
- Otherwise the root is what it is when several projects compete and none wins: the placeholder `pkg:generic/<directory>@0.0.0`, or the scan's Maven coordinate where that applies. The projects not chosen are listed as for those rules.
- Unchanged: an operator override, an explicitly named image, the evaluated Nix package, and a workspace root at the scan root.
- With no lost reader, every root, record and list is what it was.

## The document

`waybill:root-selection-heuristic` gains one field when the root was not inferred because of a lost reader:

```json
{"confidence":0.3,"heuristic":"synthetic-placeholder","lost-catalogers":["npm"]}
```

- `lost-catalogers`: sorted cataloger identifiers, the same ones C255 names. Absent otherwise.
- The three formats carry the same value and name the same root.
- Spec 1692 still applies: the root's dependency list is not claimed complete.
