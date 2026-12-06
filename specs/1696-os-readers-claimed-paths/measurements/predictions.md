# Predictions for the trees that reach a read error (FR-019)

Written at the base commit, before any production change. Each tree is built by `waybill-cli/tests/os_readers_on_trait.rs`. "Before" was run on the base-commit binary (`os-readers.md`): in every tree the document has no C255, `waybill:graph-completeness` is `complete`, and the reader's packages are absent.

C255 records are compared parsed, not as a string. Its order is by cataloger, then reason.

## P1. An unreadable dpkg status file, with a jar and a Go binary in the tree (root named)

| Field | After |
|---|---|
| C255 | `{cataloger: dpkg, reason: unreadable-input, file: var/lib/dpkg/status}`, `{cataloger: go_binary, reason: input-unavailable, input: dpkg}`, `{cataloger: maven, reason: input-unavailable, input: dpkg}` |
| `waybill:graph-completeness` | `unknown` |
| completeness reason | names `cataloger-failed: dpkg` and `cataloger-input-unavailable: go_binary, maven` |
| CycloneDX compositions | no `complete` claim for `deb`, `maven` or `golang` components; the root's dependency list is not `complete` |
| components | the jar's maven component (no `waybill:co-owned-by`) and the Go binary's diagnostic entry are both present, as before |
| root | the named root, unchanged |
| three formats | the same C255 value and the same packages |

## P2. The same status file and nothing else (root named)

C255 is the same three records: maven and go_binary run on every scan, so each is recorded as having run without dpkg's claims although the tree holds no jar and no Go binary. `unknown`.

## P3. P2 scanned with `--no-binary-scan=go`

go_binary is not registered: C255 holds the dpkg record and the maven record only.

## P4. An unreadable apk installed file (root named)

`{cataloger: apk, reason: unreadable-input, file: lib/apk/db/installed}`, and `input-unavailable` with `input: apk` for go_binary and maven. `unknown`.

## P5. A pacman directory that cannot be listed (root named; skipped when the test runs as root)

`{cataloger: alpm, reason: unreadable-input, file: var/lib/pacman/local}`, and the two `input-unavailable` records with `input: alpm`. `unknown`.

## P6. An unreadable opkg status file (root named)

`{cataloger: opkg, reason: unreadable-input, file: var/lib/opkg/status}`, and the two `input-unavailable` records with `input: opkg`. `unknown`.

## P7. An `rpmdb.sqlite` that is not a sqlite database (root named)

`{cataloger: rpm, reason: unreadable-input, file: var/lib/rpm/rpmdb.sqlite}`, and the two `input-unavailable` records with `input: rpm`. `unknown`.

## P8. A Berkeley DB `Packages` file and no `rpmdb.sqlite` (root named)

`{cataloger: rpm, reason: unsupported-database-format, file: var/lib/rpm/Packages}`: a known gap. The two `input-unavailable` records with `input: rpm` are still present, and spec 1693 makes a scan with one `unknown`. So: `waybill:graph-completeness: unknown`; the `rpm` ecosystem is `incomplete` (known gap), `maven` and `golang` are `unknown`.

## P9. An unreadable dpkg status file and one Go module in `app/` (root not named)

| Field | Before | After |
|---|---|---|
| root | `pkg:golang/example.invalid/waybill-fixture/app@…` (the only project) | the placeholder `pkg:generic/waybill-fixture-root@0.0.0` |
| `waybill:root-selection-heuristic` | absent | `synthetic-placeholder`, confidence 0.3, `lost-catalogers: ["dpkg"]` |
| the Go module | the root | an ordinary component |

Spec 1695: dpkg's record is a failure, so what was lost could be anywhere, and `app/` does not contain the scan root. `go_binary` and `maven` are not in `lost-catalogers`: their results are in the document.

## P10. Every healthy tree

No C255 and every baseline byte-identical (`baseline.md`).

## Result

P1 to P10 hold in every field predicted, in the three formats (`waybill-cli/tests/os_readers_on_trait.rs`, the tests under "User Story 3"; P5 ran, as a user who cannot list a mode-000 directory). The documents are saved as `*-after` baselines.

## Mismatches

None in a predicted field. Two things in the first test run were mistakes in the test, not in a prediction or the code:

- The test's expected C255 listed the reader's own record first. C255 is ordered by cataloger name, as the prediction says, so `opkg` and `rpm` sort after `go_binary` and `maven`. The expectation is sorted now.
- The absent-database tree first held an unowned binary, and a tree with one is `partial` at the base commit too (`transitive-edges-unresolvable: generic`, seen in the `dpkg` baseline). The tree now holds no binary and is `complete`.

## A file the predictions did not name

The first run of the full gate failed three tests: `cdx_regression_rpm` and the two `rpm_byte_identity` tests. The format golden for rpm (`tests/fixtures/golden/{cyclonedx,spdx-2.3,spdx-3}/rpm.*`) scans the fixture `rpm/bdb-only`: a Berkeley DB database and no sqlite one. That is P8's tree, and the golden had held a document with no package and `complete`.

The content is what P8 predicts, field for field: C255 with `{rpm, unsupported-database-format, var/lib/rpm/Packages}` and the two `input-unavailable` records, `waybill:graph-completeness: unknown`, the reason `cataloger-input-unsupported: rpm; cataloger-input-unavailable: go_binary, maven`, and an `unknown` composition for the root's dependency list. Nothing else in the three files differs. What was not predicted is that a committed golden was such a tree; the spec's SC-002 said the format goldens pass unchanged, and is corrected. The three files were regenerated (`WAYBILL_UPDATE_{CDX,SPDX,SPDX3}_GOLDENS=1`), 11 tests each.

## Not predicted, seen

- The rpm reader's own WARN (`rpmdb.sqlite could not be read…`, or the Berkeley DB one) appears twice where it appeared three times: the claims pass no longer runs after a failed read. The dispatcher's WARN is added.
