# The OS-package readers: inputs, returns, and where output is dropped (FR-002, FR-018)

Each row below was run on the base-commit binary (`d3793c98`) with `RUST_LOG=debug`, one tree per row, the scan given a root name. "Document" is the CycloneDX output; the other formats were not inspected for these rows.

## Absent database

A tree with none of the databases: no line from any OS-package reader at any level, no C255, `waybill:graph-completeness: complete`. Every reader returns nothing for an absent database:

| Reader | How absence is detected | Returns |
|---|---|---|
| dpkg | `var/lib/dpkg/status` is not a file | `Ok(empty)` (plus `status.d/`, also empty) |
| apk | `lib/apk/db/installed` is not a file | `Ok(empty)` |
| pacman | `var/lib/pacman/local` is not a directory | `Ok(empty)` |
| Homebrew | none of the three `Cellar` directories | `Ok(empty)` |
| opkg | status file absent and no `info/` directory | empty |
| rpm | no `rpmdb.sqlite` at either candidate path and no `Packages` | empty |

FR-018 needs no correction: no reader returns an error for an absent database.

## Whole-reader drops

| # | Reader | Tree that reaches it | Log at the base commit | Document at the base commit |
|---|---|---|---|---|
| 1 | dpkg | `var/lib/dpkg/status` exists and is not UTF-8 text | DEBUG `dpkg db read failed (expected if no dpkg)` | no dpkg package, no C255, `complete` |
| 2 | apk | `lib/apk/db/installed` exists and is not UTF-8 text | DEBUG `apk db read failed (expected if no apk)` | the same |
| 3 | pacman | `var/lib/pacman/local` is a directory that cannot be listed (mode 000, not root) | DEBUG `pacman db read failed (expected if no pacman)` | the same |
| 4 | opkg | `var/lib/opkg/status` exists and is not UTF-8 text | WARN `failed to read opkg status file (skipping; FR-012)` | the same |
| 5 | rpm | `var/lib/rpm/rpmdb.sqlite` exists and is not a sqlite database | WARN `rpmdb.sqlite could not be read — emitting zero rpm components`, three times | the same |
| 6 | rpm | `var/lib/rpm/Packages` (Berkeley DB) exists and no `rpmdb.sqlite` | WARN `detected legacy rpmdb (Berkeley DB) — BDB is not supported…`, three times | the same |

The "expected if no …" wording of rows 1 to 3 is wrong: an absent database never reaches those lines (table above).

Rows 5 and 6 log three times because the database is walked three times in one scan: by `rpm::read`, by `rpm::collect_claimed_paths`, and once more after `read_all` (the deep-hash file lists).

Row 6 is input waybill explicitly does not support, which is a known gap in spec 1692's terms, not a failure. It gets its own reason (`unsupported-database-format`), so the document can say the inventory is incomplete and where, instead of unknown.

Homebrew has no whole-reader drop: `brew::read` never returns `Err`. A receipt that is not JSON drops that one formula with a WARN.

## Partial losses (found, not changed)

These lose part of a reader's output with a WARN and nothing in the document. They are not whole-reader drops and are out of this slice's scope:

- rpm: `rpmdb.sqlite iteration exceeded budget — returning partial result`.
- rpm: `rpmdb.sqlite iteration error — returning partial result`.
- rpm: a database in WAL mode may be missing tables written to the `-wal` file.
- Homebrew: one unparseable receipt drops one formula.
- pacman: one unreadable `desc` drops one package; a missing `files` list drops that package's claims.
- dpkg: an unreadable `.list` file drops that package's claims.

## Inputs and returns

| Reader | Inputs besides the root | Returns besides entries |
|---|---|---|
| dpkg | namespace, distribution version | claims (from `info/*.list`) |
| apk | namespace, distribution version | claims (from the installed file's `F:`/`R:` lines) |
| pacman | namespace, distribution version | claims (from each package's `files`) |
| Homebrew | none | nothing; it claims no file |
| opkg | none from the caller (it reads a distribution tag from `os-release` itself) | claims (from `info/*.list`); the sysroot-or-rootfs ambiguity |
| rpm | distribution version (the vendor comes from `os-release` `ID`, read by the reader) | claims (from each header's file list) |
