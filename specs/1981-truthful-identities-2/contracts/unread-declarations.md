# Contract: declarations seen but not read

## C341 `waybill:unnamed-declarations` (existing field, new reason values)

Each record is `{ "file": <path relative to the scan root>, "declaration": <the declaration text as written>, "reason": <reason> }`. New values for `reason`:

- `maven-placeholder-unresolved`: e.g. `{"file": "app/pom.xml", "declaration": "${outside.group}:waybill-fixture-x", "reason": "maven-placeholder-unresolved"}`
- `gradle-notation-unread`: e.g. `{"file": "svc/build.gradle", "declaration": "'com.example:x:' + rootProject.v", "reason": "gradle-notation-unread"}`
- `conan-lock-unsupported`: e.g. `{"file": "conan.lock", "declaration": "conan.lock version 0.4", "reason": "conan-lock-unsupported"}`

The existing values are unchanged: `path-not-a-project`, `path-outside-scan-root`, `url-not-a-distribution` and `gradle-variable-unresolved`.

## C105 graph-completeness reason: `declarations-unread`

```text
declarations-unread: <n> <ecosystem>[, <n> <ecosystem>]
```

- **Counts:**
  - `<ecosystem>` is `gradle`, `maven` or `conan`.
  - `<n>` counts the C341 records whose reason belongs to that ecosystem: `gradle-notation-unread` and `gradle-variable-unresolved` for gradle, `maven-placeholder-unresolved` for maven, `conan-lock-unsupported` for conan. pip's reasons are not counted (research R6).
- **Placement:**
  - Ecosystems are sorted.
  - The code is appended by `apply_unread_declarations`, after `compute_graph_completeness`'s own codes and before `project-discovery-scope` (chained in `for_document`), and joined to the others with `; `. (Changed at implement time from a parameter of `compute_graph_completeness`: one new argument on four callers instead of every test call site.)
- **Effect on C104:** with any count, `partial`; with an empty component set, `unknown`.
- **CycloneDX compositions:** the ecosystems named are incomplete inventory (`inventory_signal`, `degraded_ecosystems`).

## Log

At `warn`, for each unread declaration, `file:line` and the declaration text. A Gradle scan with any unread declaration also logs one line naming `--gradle-resolve`.
