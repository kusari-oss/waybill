# Data model

## CatalogOutput (changed)

| Addition | Meaning |
|---|---|
| `with_known_gap(gap: KnownGap, file: PathBuf)` | "I returned my output, and I could not read this file." Repeatable. |

## KnownGap (new)

A value whose only instances are constants, one per known-gap reason in use (`KnownGap::UNSUPPORTED_LOCKFILE_VERSION`); the field is private. A failure reason cannot be passed to `with_known_gap`, in any build, and a unit test holds each constant to `Reason::is_known_gap()`. (As planned this was a conversion `Reason::as_known_gap`; nothing called it outside tests, so the constant replaced it.) A failure with partial output is #1864.

## Dispatcher (changed)

For each record on a kept output: one `CatalogFailure { cataloger, input: None, reason, file: relative to the scan root }`. The output's entries, facts and claims are kept. The cataloger is not `lost` and not `degraded`.

## C255 `waybill:cataloger-failures` (definition amended, shape unchanged)

An entry that names a file can mean that only that file's project is missing from the cataloger's output. Entry shape, reasons and ordering are what they were.

## npm reader (changed)

| Before | After |
|---|---|
| `finalize(..) -> Result<Vec<PackageDbEntry>, NpmError>` | `finalize(..) -> NpmRead { entries, skipped_v1: Vec<PathBuf> }`; the test-only `read` and `build_and_run` return the entries |
| `NpmError::LockfileV1Unsupported` | removed |
| one warning, "skipping npm reader for this scan" | one warning per skipped lockfile, naming the project |

## Scan arguments (changed)

| Flag | Variable | Default | Effect |
|---|---|---|---|
| `--fail-on-lost-reader` | `WAYBILL_FAIL_ON_LOST_READER` (`1`, `true`) | off | exit 3 when the final list of lost readers holds a failure or a known gap |

## Exit statuses of `sbom scan`

| Status | Meaning | Change |
|---|---|---|
| 0 | documents written | unchanged |
| 1 | error, no document | unchanged |
| 2 | usage error | unchanged |
| 3 | documents written, a reader's results are missing, and the flag was given | new |
| 124 | `--timeout` reached | unchanged |

## Erlang main module (changed)

Carries internal `waybill:manifest-dir` = `path+file://<p>` when read from `<p>/src/<name>.app.src`. Never emitted.
