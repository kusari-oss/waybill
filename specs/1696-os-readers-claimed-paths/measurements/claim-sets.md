# The claim sets: writers and readers (FR-003)

At `main` `d3793c98`. Two sets, each with a twin keyed by (device, inode) on Unix.

## Inside `read_all`

| Step | OS set | Shared set |
|---|---|---|
| dpkg, apk, pacman, opkg `collect_claimed_paths` (before the walk) | written | |
| `ipk_file::collect_claimed_paths` (before the walk) | | written |
| the shared walk and the 29 catalogers | not read | not read |
| `rpm::collect_claimed_paths` | written | |
| fold: the OS set is added to the shared set | read | written |
| the catalogers' claims are added (`take_claims`) | | written |
| `go_binary::finalize` | | read |
| `maven::finalize` | | read |

No reader both writes and reads a set. Nothing reads either set, or the entry list, between the first OS reader and the walk: the walk takes neither.

No built-in cataloger returns claims today; only test catalogers use `CatalogOutput::with_claims`.

## What maven and go_binary do with a claimed path

The spec's first draft said an owned jar or Go binary "is not reported a second time". Measured, that is not what happens:

- **maven**: a jar on a claimed path is still read and its coordinate still reported. It is tagged `waybill:co-owned-by`, and is exempt from the rules that treat an unclaimed jar as the scan's own build output (fat jar, executable jar). The tag's value is guessed from the path, not taken from the claim: a jar under `/usr/share/java/` is tagged `rpm` even when a dpkg package owns it (seen in the `maven-owned` baseline), anything else `package-db`.
- **go_binary**: a claimed Go binary is still read and its modules reported. Only the diagnostic entry for a binary whose build information cannot be read is withheld, when the path is claimed or a wheel's `RECORD` owns it.

What a claim removes from the document is the binary tier's package-less file component (`pkg:generic/<name>?file-sha256=…`): an owned file is a `file`-tier component under its hash instead. That is done by the later passes below, not by maven or go_binary.

The spec's User Story 2 is reworded to say this. The wrong `rpm` tag is listed as a finding and not changed.

## After `read_all`

The four sets leave on `DbScanResult` and are read by:

| Reader | Set | For |
|---|---|---|
| `scan_fs/mod.rs` (the binary tier call) | shared | which binaries the binary tier skips |
| `scan_fs/mod.rs`, `binary/`, `file_tier/dedupe.rs` | OS | installed-library records, linkage, file-tier ownership; several branches test whether the OS set is empty |
| `scan_fs/test_scope.rs` | OS | test-scope classification of installed files |
| `scan_fs/archive/merge.rs` | OS | an opened archive's OS claims are added to the parent's, with paths rewritten |

Nothing after dispatch needs to know which cataloger made a claim.
