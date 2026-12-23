# Data model: truthful claims and flags (spec 1994)

No new stored data. These are the shapes the readers return and the document carries.

## A partial loss (R1)

- **`PartialLoss`:** a closed newtype over the cataloger `Reason`. It has four values, and nothing else can be built:
  - `unreadable-entry`: one entry of an input that was otherwise read (a Homebrew receipt or cask, a pacman `desc`, a `Chart.lock`, a packaged subchart);
  - `iteration-incomplete`: an rpm database read stopped early (its time budget, or an error part-way);
  - `wal-unread`: a non-empty `rpmdb.sqlite-wal` the reader does not apply;
  - `render-failed`: `--helm-render` was asked for and failed, so the chart's images come from the unrendered read.
- **Carried by:** `CatalogOutput::with_partial_loss(loss, file)`, repeatable; the output is kept.
- **Recorded as:** a C255 record `{cataloger, reason, file}`, with the file scan-root-relative and archive-rebased, sorted and de-duplicated with the other records.
- **Effect:**
  - C105 `cataloger-input-partial: <catalogers>`;
  - C104 `complete` → `partial`;
  - the ecosystems' compositions degraded;
  - the root's claim `incomplete`.

## A partly read manifest (R2)

- **Reader record:** unchanged, C200 `manifests-partial` `{file, unmodelled-construct}`.
- **New:** the project component carries `DependenciesUnread::Declarations` (internal, never emitted), and a document count `hpack_partial`.
- **Effect:**
  - C105 `manifest-partial: <n> haskell manifest(s) partly read`;
  - C104 `complete` → `partial`;
  - no `complete` claim for the root or the project.

## A scan ambiguity (R3)

- **Document fact:** `waybill:scan-ambiguity` (C347), its value the reader's reason as written.
- **Scope:** the scanned tree only (`ParentOnly`).
- **Absent** when no ambiguity was found.

## Flags (R4–R6)

- **`--tier=source-and-binary`:** keeps `SbomTier::Source` and `SbomTier::Analyzed`.
- **`--split` fallback:** each format's document at `<output-dir>/<default file name>`.
- **`--include-legacy-rpmdb`:** a hidden argument whose presence is an error. `WAYBILL_INCLUDE_LEGACY_RPMDB` is read directly; when it is set, the scan warns once and proceeds.
