# The binary tier's inputs and outputs (FR-001, FR-003)

Read from `scan_fs/mod.rs::scan_path` and `scan_fs/binary/mod.rs::read` at the base commit, and checked by the scans noted.

## Inputs

| Argument of `binary::read` | Where `scan_path` gets it | Channel after this change |
|---|---|---|
| the scan root | its own argument | context (`root`) |
| claimed paths, claimed file identities | `read_all`'s result: the union of every cataloger's claims | claims (`ctx.claims`) |
| `RECORD` owners | `read_all`'s result: the fact `pip::RECORD_OWNERS` | declared input (go_binary already reads it this way) |
| exclusions | its own argument | context |
| `--no-binary-scan` mode | its own argument | context (`no_binary_scan`) |
| test inputs: whether to skip, and the installed prefixes | computed: skip unless the scan is an image, or OS claims are non-empty, or `WAYBILL_INCLUDE_TEST_BINARIES` is set; prefixes from the installed-library records and the OS claims | scan mode from the context; OS claims from the new `ctx.os_claims`; the setting from the new `ctx.include_test_binaries`; records as a declared input (`installed_lib::RECORDS`) |
| embedded-path names | computed from the installed-library records and the OS claims | the same two |

Also computed there and used later by `test_scope`: whether the tree is an installed system (an image; or OS claims non-empty; or an installed record exists).

## Do the inputs change between the dispatcher and the call? (the check that could stop this work)

No.

- **Claims.** `read_all` starts with empty sets and extends them from `catalog.take_claims()` only (the OS union into the OS set, then both unions into the shared set). The other `insert` calls in that file are in a helper the OS readers use while producing their claims. So the two sets `binary::read` is given are exactly the dispatcher's two unions, and OS ⊆ all.
- **`RECORD` owners and installed-library records.** Each is resolved from its fact once and placed in the result; no line between edits either.
- **Producers are before the tier.** Every cataloger that claims, and both fact producers, are in the list of 40; the tier is appended after them.

## Do the joining steps edit other readers' entries?

Yes, which is why they stay in the outer function.

- `installed_lib::resolve::resolve` produces entries that are spliced in before the binary entries, and reads the binary entries and the embedded-path findings.
- `library_identity::reconcile` and `reconcile_fingerprints` take the whole entry list mutably and merge across readers.
- `binary::owned::attach` places owned binaries under the pip reader's entries.

## Does the tier run without the package readers?

No. The call is inside the block that runs when package readers are enabled. Scan `no-package-db` (a tree with three ELF files and a dpkg database, `--no-package-db`): the document holds no binary-tier component.

## Outputs

| Output | Type | Read by | Carried as |
|---|---|---|---|
| entries | `Vec<PackageDbEntry>` | joined to the readers' entries; the three joining steps | the cataloger's entries, returned apart |
| owned binaries | `Vec<OwnedBinary>` (paths, strings, sets) | `binary::owned::attach`, which gives C230 | internal fact |
| archive findings | `ArchiveFindings` (candidates, not-opened list, counters, the archives' file components) | the archive descent; the components are appended after the joins | internal fact |
| embedded-path findings | a map from binary to finding | C228; installed-library resolution | internal fact |
| skipped test inputs | `Vec<PathBuf>` | one INFO line; the row `waybill:binary-scan-skipped-test-inputs` | internal fact, with "installed system" for `test_scope` |

Each type is owned data with no reference or interior pointer, so each can be a fact (checked by compiling the declarations in T017; a failure there would be reported).

## Environment variables read inside `scan_fs/binary/`

`WAYBILL_FINGERPRINTS_CORPUS`, `_CORPUS_SHA`, `_SOURCES`, `_NO_DEFAULT`, `_REV`, `_CACHE_DIR`; `WAYBILL_OFFLINE`; `WAYBILL_INCLUDE_VENDORED`; `WAYBILL_WALKER_DEBUG`. Existing; not moved here. `WAYBILL_INCLUDE_TEST_BINARIES` is read by `scan_path`, not by the tier; that read moves to where the context is built.

## One thing reading found that the spec did not expect

Under `--no-binary-scan=go` and `=all` the go_binary cataloger is **not registered**, and a cataloger that is not registered is not recorded as having run without an input: tree `lost-claimer-no-binary-scan-all` records maven only. The binary tier follows that: under `=all` it is not registered, does nothing, and is not recorded. The spec said it would be recorded whatever the mode; it is corrected.
