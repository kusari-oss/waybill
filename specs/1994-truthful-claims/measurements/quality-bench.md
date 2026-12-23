# Quality corpus and bench (T028)

macOS arm64, 2026-12-23. Base: main `ce8275e` (debug). Head: this branch (debug). Prediction (`predictions.md`, research R7): none changes.

## Quality corpus

18 cached targets, scanned as the harness does (offline, CycloneDX, an empty `HOME`, `GOPATH` and `GOMODCACHE`; `quality-scan.sh` in the session scratchpad). Each document was compared whole after `jq -S`, with the serial number, timestamps and waybill version masked.

- **Result:** 18 of 18 identical. All scans exit 0 on both binaries.
- **None of the head's documents names a new value:** no `cataloger-input-partial`, `manifest-partial`, `scan-ambiguity` or any of the four C255 reasons.
- **Positive control:** the same comparison finds 19 differing lines between base and head in the probe's `brew-bad` document, so it can fail. The normalised documents are not empty (`cpp-mongo` 42,100 lines, `rust-ripgrep` 4,820).

## Bench

**The rpm fixture** (`rpm/rhel-image`, 11 packages) is the only one of the 14 bench fixtures that reaches changed code, through the rpm read. Its base and head documents are identical (0 differing lines; 11 rpm components). No bench fixture holds a `-wal` file, a Homebrew or pacman database, a Helm chart, an hpack manifest or an opkg database (`baselines.md`, T003). Timing was not measured here. *Inference:* the added work is one `stat` of the `-wal` path for each of the three rpm database reads in a scan, far below the CI bench runner noise (#2152).
