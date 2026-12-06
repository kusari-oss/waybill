# Baselines (FR-005)

Base commit `d3793c98cf0a8a4e000d57f82bf51c32909d5fda`, debug binary built there. Saved by `WAYBILL_UPDATE_OS_READERS_BASELINE=1 cargo nextest run -p waybill --test os_readers_on_trait` into `waybill-cli/tests/fixtures/os_readers_on_trait/`, before any production change. 14 tests run, 14 passed; then run again without the variable: 14 passed.

Every scan is `--offline --no-deep-hash`, with an empty `PATH`, a temporary `HOME`, a fixed timestamp, the placeholder version, and a named root. Each tree is scanned three times and the three results must be identical; the three formats must hold the same packages. A baseline is the three masked documents plus the WARN lines as a sorted set.

| Baseline | Tree | What it controls |
|---|---|---|
| `dpkg` | a dpkg database with two packages; a binary one owns; a binary nothing owns | the unowned binary is a package-less file component and the owned one is not |
| `apk` | the same for an apk installed file | the same |
| `alpm` | the same for a pacman local database; the second package has no `files` list | the same; one WARN from the reader |
| `brew` | two Homebrew formulae and a binary in the Cellar | Homebrew claims nothing: the binary is a package-less file component |
| `opkg` | the same shape as `dpkg` for opkg | as `dpkg` |
| `rpm` (digest) | a real sqlite rpm database from the fixture cache (`rpm/rocky-image`) and an unowned binary | more than 5 `pkg:rpm/rocky/` packages |
| `two-databases` | the `dpkg` tree plus an apk installed file | both readers' packages, both owned binaries; the apk namespace follows the same `os-release` `ID` |
| `maven-owned` / `maven-unowned` | two jars, one under a path a dpkg package owns / the same jars and no database | the owned jar carries `waybill:co-owned-by`; without the database it does not |
| `go-binary-owned` / `go-binary-unowned` | two Go binaries with build information in the unread pre-1.18 format, one owned by a dpkg package / neither owned | the owned one gets no diagnostic entry; unowned ones do |
| `go-binary-real` (digest) | a compiled Go binary from the fixture cache (`go/binaries/hello-linux-amd64`), owned by a dpkg package | `pkg:golang/` components are reported |
| `hard-link` | an owned binary and an owned jar, each with a hard link elsewhere | the links are owned by file identity |
| `database-in-tar` | a gzip tar holding a dpkg database, an owned binary, an owned jar and an unowned jar | the inner scan's readers see the inner claims |
| `ipk-claims` | an `.ipk` whose payload installs a jar that is on disk; an unowned jar | the installed jar carries `waybill:co-owned-by` |
| `wheel-owner` | an installed Python package whose `RECORD` lists a Go binary with unread build information; an unowned one | the wheel-owned binary gets no diagnostic entry |

Two baselines are digests (`*.sha256`: the SHA-256 of each masked document) because their documents hold real package and module names, which this repository's fixtures do not carry.

## Corrected while saving

The first version of the test file asserted that an owned jar and an owned Go binary are absent from the document. Both are present at the base commit (`claim-sets.md`). The controls were rewritten to what a claim really changes; no baseline was edited to fit an assertion.

Fixture binaries are given distinct bytes: identical ELF files are one file-tier component by content hash, which hid one of the two owned binaries in the first two-database tree.

## Found

- maven tags a claimed jar under `/usr/share/java/` as co-owned by `rpm` whatever claimed it (here: dpkg, and an `.ipk`). Not changed.
- `hard-link`: the jar and its hard link are one maven component, tagged `package-db` from the link's path.

## After the move

All 14 baselines byte-identical with the eight readers moved (commit `09795939`), and again with the read errors recorded (commit `c55e01b5`). No committed baseline file was changed by either commit.

## Reordered log lines

None seen. The one baseline with a line from a moved reader (`alpm`: `pacman: missing files manifest`) holds a single WARN, and baselines compare WARN lines as a sorted set, so a reorder among different readers' lines would not show here; no line was lost or added.

## Found during the move

- A registration with no walker callback is refused by the registry, and a registry that cannot be built made the whole scan return no cataloger output with one WARN and `complete`. The first attempt at a no-walk registration hit this: every baseline came back with the walk's readers silent. The no-walk registration now carries a callback that is never called, and a registry that cannot be built records every cataloger as `registration-failed` (a unit test builds one with a repeated identifier).
