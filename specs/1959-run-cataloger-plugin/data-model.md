# Data model: run a cataloger plugin

## Plugin (from the command line)

| Field | Meaning |
|---|---|
| `named` | the text after `--plugin`, minus any pin; used in every message |
| `pin` | `Some(<64 lowercase hex>)` when the value ended in `@sha256:<hex>`, else `None` |

Parsed before anything runs. A value with an `@sha256:` suffix that is not 64 hex digits is refused.

## Resolved plugin (before the run)

| Field | Meaning |
|---|---|
| `program` | the canonical path of `named`, resolved against the working directory, links followed. This is what runs |
| `sha256` | SHA-256 of the file at `program` |

Refused when `named` does not exist or is a directory, or when `sha256` differs from `pin`.

## Plugin context (stdin, v1)

One line of JSON, then end of file:

| Field | Value |
|---|---|
| `schema` | `"waybill-plugin-context/v1"` |
| `root` | the scan root as text (also `argv[1]`, exactly) |
| `scan_mode` | `"path"` or `"image"` |
| `offline` | `true` when the scan runs with `--offline`; a request waybill cannot enforce |

A later version may add fields. A plugin may ignore stdin altogether.

## Plugin run

| Input | Value |
|---|---|
| program | `program` |
| arguments | the scan root |
| environment, working directory | waybill's |
| stdin | the context, then closed |
| stderr | waybill's own (passed through) |
| budget | `--plugin-timeout-secs` (default 300) |

Outcome: the stdout bytes (at most 64 MiB), or a failure. A failure is a spawn error, a non-zero exit status, the budget passed, or output over the limit.

## Plugin document

Spec 1958's `ImportedDocument`, with:
- **`sha256`:** the digest of the plugin's stdout;
- **`file`:** the plugin as named, for messages;
- **`plugin`:** `Some(<the plugin file's sha256>)`. It is `None` for a document read from a file.

## C326 item

| Source | Item |
|---|---|
| imported file (spec 1958) | `{"cataloger": <id>, "sha256": <file digest>}`, unchanged |
| plugin run | `{"cataloger": <id>, "plugin": {"sha256": <plugin file digest>}, "sha256": <stdout digest>}` |

C325 is unchanged: a component names its document by cataloger id and document digest, and C326 leads from there to the plugin.

## State

None persists. Each run is one process, for one scan.
