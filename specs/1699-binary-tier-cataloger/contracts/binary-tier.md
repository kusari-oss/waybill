# Contract: the binary tier as a cataloger

1. A scan finalizes the binary tier after every package reader, through the dispatcher. `scan_path` does not call `binary::read`.
2. The tier is given exactly what it is given today: the same two claim sets, `RECORD` owners, installed-library records, exclusions, scan mode, `--no-binary-scan` mode and `--include-test-binaries` setting. The three values derived from them are computed by the same functions.
3. Its entries are returned apart from the package readers' entries. No pass inside `read_all` sees them. `scan_path` joins them where it joins them today.
4. Its four other results reach the later steps as facts; each later step gets the value it gets today.
5. With every reader healthy, every document, warning set and exit status is byte-identical.
6. When a cataloger that claims files was lost, C255 records the binary tier with `input-unavailable` and that cataloger as the input, on every such scan on which the tier runs, including one with no binary. Under `--no-binary-scan=all` the tier is not registered and is not recorded. The completeness reason names the tier. No composition changes: the tier covers no ecosystem.
7. `read_all` with the default list does not run the binary tier; `repo report` is unchanged.
8. Under `--no-binary-scan=all` the tier is not registered (as go_binary is not under `go` and `all`), its entries and facts are empty, and it is not a loss.
9. What the tier detects does not change.
