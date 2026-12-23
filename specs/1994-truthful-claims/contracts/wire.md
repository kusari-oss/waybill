# Wire contract: what a document says (spec 1994)

The CycloneDX form is given; SPDX 2.3 and SPDX 3 carry the same values through the existing annotation mapping.

| Row | Change |
|---|---|
| **C255** `waybill:cataloger-failures` | four new `reason` values: `unreadable-entry`, `iteration-incomplete`, `wal-unread` and `render-failed`. Each is a partial loss: the cataloger's other results are in the document |
| **C105** `waybill:graph-completeness-reason` | two new codes: `cataloger-input-partial: <catalogers>` (a partial loss) and `manifest-partial: <n> <ecosystem> manifest(s) partly read` (a partly read manifest). Either lowers C104 `complete` to `partial` |
| **CycloneDX `compositions`** | the root's `{"aggregate":"complete","dependencies":[<root>]}` claim is not written when a partial loss or a partly read manifest is recorded; the ecosystem of a partial loss is degraded |
| **new row C347** `waybill:scan-ambiguity` | document-scope property/annotation: string, the reason a reader found the tree ambiguous (today the opkg reader: an SDK environment script beside a root filesystem's `etc/init.d`). Absent when there is none |

## Behaviour changes outside the document

| Flag | Before | After |
|---|---|---|
| `--tier=source-and-binary` | `source` components only | `source` and `analyzed` components |
| `--split --output-dir <d>`, nothing to split | `waybill.cdx.json` written to the working directory | written to `<d>/waybill.cdx.json` (and the other formats' default names) |
| `--include-legacy-rpmdb` | accepted, one warning, no effect | an error naming the removal, before any scan |
| `WAYBILL_INCLUDE_LEGACY_RPMDB` | the same as the flag | one warning that it is ignored; the scan proceeds |
