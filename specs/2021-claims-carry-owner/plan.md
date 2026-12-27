# Plan: spec 2021

## Design

### `scan_fs/catalog/mod.rs`
- `Owner`:
  - `Package { ecosystem, name, arch }` for an OS package;
  - `Source(PathBuf)` for a language package: the evidence file its entry was read from, such as a gemspec, `package.json`, `METADATA` or `INSTALL_RECEIPT.json`.
- `Owned`:
  - `Files(Vec<String>)`, rootfs-relative, as the database wrote them;
  - `Under { dir, skip_dirs }`, a directory the pass walks, so a scan without the profile walks nothing.
- `Ownership(Vec<(Owner, Owned)>)`.
- `CatalogOutput::with_ownership` takes the ownership. The dispatch concatenates each cataloger's ownership into `ClaimUnions.ownership`, next to the claim sets.
- An ownership is not a claim, so the `undeclared_claims` check is unchanged.

### OS producers (D1): one listing, claims derived from it
- Each reader builds its listing in the pass that claims today. It inserts the same paths as before, through the same filter and `insert_claim_with_canonical_cached`.
- **dpkg** (`dpkg.rs:175`):
  - The listing holds each `.list` stem's lines under spec 2019's filter: not empty, not `/.`.
  - The claims are the lines that start with `/`, as now.
  - The stem gives `name[:arch]`.
- **opkg** (`opkg.rs:147`):
  - The claims still come from `usr/lib/opkg/info` only.
  - The listing also reads `var/lib/opkg/info` for a name `usr/lib` lacks, as `owner_lists` does, so the profile's output is unchanged.
  - That claims miss `var/lib` is a pre-existing gap. It goes to the follow-up tracking issue, not this change (FR-002).
- **apk** (`apk.rs:81`): the owner is the stanza's `P:`. The claim loop also tracks `P:`.
- **alpm** (`alpm.rs:500`): the owner is `desc`'s `%NAME%`, read beside `files`, as `alpm_lists` does.
- **rpm** (`rpm.rs:182`): the visitor's `_entry.name`.

### pip (D2)
- The pip cataloger adds a `Source(<dist-info>/METADATA) → Files` listing.
- The listing is built by `record_files`, which moves from `owned_files.rs` to `pip/dist_info.rs` unchanged: CSV quoting, `..` folded, a row outside the root dropped.
- `RecordOwners` and its fact are untouched.

### gem, npm and brew (D3–D5): ownership only, as `Owned::Under`
- **gem** (`gem.rs` installed gemspec path):
  - `Source(gemspec) → Under(<home>/gems/<stem>)`;
  - one `Under` for each existing `<home>/extensions/*/*/<stem>`.
- **npm** (`npm/walk.rs` Tier B entry): `Source(package.json) → Under { dir: package dir, skip_dirs: ["node_modules"] }`.
- **brew:**
  - a formula: `Source(INSTALL_RECEIPT.json) → Under(keg)`;
  - a cask: `Source(cask json) → Under(Caskroom/<token>/<version>)`.
- **Walk:** `Under` is walked with `symlink_metadata`. It never follows a directory symlink, and it lists file symlinks so that spec 2019's D6 counts them as `not_regular`.

### Plumbing
`ClaimUnions.ownership` travels the same way as `os_claimed_paths`, which reaches `test_scope::Inputs` today:
- `DbScanResult.ownership`;
- `ScanStage.ownership` (`scan_fs/mod.rs:793`);
- a new `CommandState.ownership` with input key `Ownership`, which `pass:bsi-owned-files` reads.

### `owned_files.rs`
- `owner_lists`, `dpkg_list`, `alpm_lists`, `section`, `dist_info_of` and `record_files` are deleted from this file; `record_files` moves to pip.
- `components(root, existing, ownership)` keeps all of spec 2019's logic after `owner_lists`, unchanged: the classification, the skips, one component per file, and the order of owners by PURL.
- Each component finds its listing in this order:
  1. `Source`, when any of its `evidence.source_file_paths`, joined to the root, equals the owner's source;
  2. otherwise `Package`, by ecosystem and name, trying `(name, None)` then `(name, arch)` as `dpkg_list` does.
- `Under` is expanded only here.

## Tests (`tests/bsi_owned_files.rs`, extended)
- **US1:**
  - a gem tree with an ELF in `extensions/`, a `#!` script in `exe/`, `.rb` and a README;
  - an npm tree with a nested dependency;
  - a brew keg with an ELF, plus the prefix symlink;
  - each scanned plain and under the profile.
- **US2:** the existing deb, apk, rpm, alpm, opkg and pip tests are unchanged, and must pass unchanged. A unit test in each OS reader checks that the claim set from the listing equals a frozen copy of the old producer's output on a fixture tree.
- **US3:** a gem-owned ELF that the binary tier reports gives one component; a path that both a deb and a gem list goes to the first owner by PURL.
- **Mutations:** about 15, at the decision points. Examples:
  - the lookup order between `Source` and `Package`;
  - `skip_dirs`;
  - the walk refusing directory symlinks;
  - the gem stem;
  - the extensions glob;
  - the opkg `var/lib` fallback;
  - the dpkg filter on `/`.

## Prediction (to verify in `after.md`)
- **Default output:** byte-identical, both images, the corpus and the goldens.
- **Under the profile:** the deb children are unchanged (1,436 and 1,476). New children appear under gem and npm.
- **Bench:** a default scan's cost should not change. Extra work is the dpkg/apk/rpm/alpm path strings kept as a listing, about 13k strings for postgres16, and nothing walked.

## Constitution
- **IV (type-driven):** the owner is typed, never a guess from the path.
- **VII (test isolation):** fixtures are synthetic `waybill-fixture-*` trees.
- **VIII (completeness) and IX (accuracy):** executables are no longer dropped from BSI output, and default output is unchanged.
- **V (standards-native):** no new key.
- All pass.
