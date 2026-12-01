# Data model: whole boot-library set

All of this lives in the probe and the record. No new runtime state.

## CompilerSet
- `target`: closure corpus target name
- `compiler`: `ghc-<v>` or `ghc-binary-<v>` (from C219)
- `role`: `project` | `bootstrap`
- `libraries`: list of `(name, version, depends)` from the R1 tables. Empty, with a `no-table-row` note, when the release is absent.

## LibraryRow
- `purl`: `pkg:hackage/<name>@<version>`
- `group`: `component` | `spec-1655` | `neither`
- `compilers`: the compilers that ship this exact version (after deduplication)
- `in_runtime_closure`: `true` | `false` | `not-measured` (the compiler output path; R3 question 1)
- `linked_into`: the shipped ELFs whose symbols carry the unit id, or `not-measured` (R3 question 2)
- `advisories_by_name`, `advisories_by_purl`: OSV IDs, possibly empty

## Run
- `date`, plus the sha256 of each input (both tables, every golden, every capture), and the OSV page count per batch
- `positive_control`: the `base` and `process` version queried and the IDs returned. The run is void if this is empty.

## Outcome
- `A` | `B` | `C` | `undecided`, plus the deciding `LibraryRow`s quoted

Validation: every `neither` row has non-`not-measured` runtime fields, or the outcome is `undecided`.
