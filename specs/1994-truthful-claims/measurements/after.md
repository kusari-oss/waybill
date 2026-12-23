# The probe on the head (T026)

`probe.sh` with the head binary (branch `1994-truthful-claims`, debug, macOS arm64, 2026-12-23) against main's documents from T002. Each document was compared whole after `jq -S`, with serial numbers, timestamps, creation info and content-addressed SPDX identifiers masked. 15 cases, 45 documents.

## Unchanged (SC-005)

All 18 documents of the controls are identical in every format: `hpack-plain`, `opkg-rootfs`, `rpm-plain`, `rpm-wal-empty`, `tier --tier=all`, `tier --tier=source-only`.

## Changed, each by the contract (`contracts/wire.md`)

| Case | C104 / C105 | C255 | Other |
|---|---|---|---|
| `alpm-bad` | `complete` → `partial`, `cataloger-input-partial: alpm` | `unreadable-entry`, `var/lib/pacman/local/waybill-fixture-bad-1.0-1/desc` | 1 alpm component kept |
| `brew-bad` | `complete` → `partial`, `cataloger-input-partial: brew` | `unreadable-entry`, `opt/homebrew/Cellar/waybill-fixture-bad/1.0/INSTALL_RECEIPT.json` | 1 brew component kept |
| `helm-lock-bad` | gains `cataloger-input-partial: helm` | `unreadable-entry`, `Chart.lock` | components unchanged |
| `helm-subchart-bad` | gains `cataloger-input-partial: helm` | `unreadable-entry`, `charts/waybill-fixture-sub-1.0.0.tgz` | the `pkg:npm` subchart (#2154) unchanged |
| `rpm-wal` (non-empty `-wal`) | `complete` → `partial`, `cataloger-input-partial: rpm` | `wal-unread`, `var/lib/rpm/rpmdb.sqlite-wal` | 11 rpm components kept |
| `hpack-defaults` | gains `manifest-partial: 1 haskell manifest(s) partly read` | none | the `complete` record naming the project is gone |
| `opkg-ambiguous` | unchanged | none | `waybill:scan-ambiguity` in all three formats (C347) |
| `tier --tier=source-and-binary` | adds `generic` to `transitive-edges-unresolvable` | none | `generic=5 pypi=1`, from `generic=1 pypi=1`: the executable and its 3 libraries are kept (SC-003). Apart from serial number and timestamp it is identical to `--tier=all`, since the tree holds only `source` and `analyzed` components |
| `split-one` | — | — | `waybill.cdx.json` is in `--output-dir`; the working directory is empty |
| `rpm-bdb --include-legacy-rpmdb` | — | — | exit 2 with the removal error, no document (FR-007) |

**The compositions of a partial loss** are those of a known gap. The ecosystem's `assemblies` record is `incomplete`, and the root's is `incomplete`. The components that were read have their own dependency lists `unknown`, for example the 11 rpm packages of `rpm-wal`, which read `complete` on main: their edges may name a package that was lost. In SPDX 3 those components' relationships go from `complete` to `incomplete`.

**E1 in SPDX:** in `helm-chart-render` (the suite's golden) and wherever the root's record was the only `complete` one, the SPDX `compositions` annotation is removed, because it is written only while CycloneDX has a `complete` record.
