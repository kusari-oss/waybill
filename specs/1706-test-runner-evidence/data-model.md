# Data model

## Runner evidence (per binary file, internal)

```
{ framework: googletest | benchmark | catch2 | doctest | boost-test | cmocka | unity | glib-test | <measured others>,
  kind: test | benchmark,
  how: [imported-runner | defined-runner | symtab-runner | framework-main-string | compiled-in-tree],
  file: program | library }
```

Carried from the binary tier to the test-scope pass as an internal annotation on the file entry. Never emitted.

## Scope decision

- **Program, adopted evidence, not OS-owned, not already scoped:** test scope; C62 `test-runner` or `benchmark-runner`.
- **Framework library:** only under the adopted US3 signal; C62 named in `rule.md`.
- **Anything else with evidence:** unchanged, and counted in C226 with its reason.

## C226 additions

- `scoped`: the new rule keys.
- `runner-evidence`: `{ "<framework>": { "scoped": N, "not-scoped": { "<reason>": N } } }`, present only when some file had evidence.
