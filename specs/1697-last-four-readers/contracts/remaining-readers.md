# Contract: the last readers behind the interface

Internal interface, no stability promise. Extends `specs/1689-cataloger-trait/contracts/cataloger.md`.

## `read_all`

1. `read_all` calls no reader by name. It runs the dispatcher over the cataloger list, takes entries by identifier, and copies facts into its result.
2. Entry order is the order of those takes, which is the order readers' entries joined the result before each moved.

## pants

3. The pants cataloger returns its summary part as `pants::RESOLVE_PART`, and no part when the repository has no Pex lockfile.
4. It is listed before every other producer of that fact. `read_all` merges the parts in the order the dispatcher returns them.

## Helm

5. With no `Chart.yaml` at the scan root the Helm cataloger returns `Ok` with nothing and no fact.
6. With a chart it returns entries and `helm::EXTRACTION_MODE` (`rendered` or `unrendered`).
7. A chart that cannot be read returns `CatalogError::recoverable(Reason::UnreadableInput, …)`, with `.at(<path>)` when the error names a file.
8. A failed render (no `helm`, a timeout, a non-zero exit, an I/O error) is not an error of the cataloger: one WARN, the unrendered result, `unrendered`.
9. The cataloger reads its options from `ctx.helm`. No file of the reader names an environment variable.

## `--include-legacy-rpmdb`

10. The flag and `WAYBILL_INCLUDE_LEGACY_RPMDB` are accepted on every command that accepted them.
11. `--help` states that the flag currently has no effect and that a Berkeley DB rpm database is recorded as a known gap.
12. A scan given either logs one WARN saying so. Its documents and exit status are those of the same scan without it. A command that does not scan logs nothing for it.
