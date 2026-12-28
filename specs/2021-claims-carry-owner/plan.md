# Plan: spec 2021

## Design

### `scan_fs/catalog/mod.rs`
- `Owner`:
  - `Package { ecosystem, name, arch }` for an OS package;
  - `Source(PathBuf)` for pip: the `METADATA` its entry was read from;
  - `Purl(String)` for gem, npm and Homebrew. The gem reader folds a gemspec's entry into a `Gemfile.lock` or cached `.gem` entry of the same PURL, so 6 of the 21 gems in `ruby:3.3-slim` keep no gemspec path to match by source.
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
- **gem** (each installed gemspec the reader discovered):
  - `Purl → Under(<home>/gems/<stem>)`;
  - one `Under` for each existing `<home>/extensions/*/*/<stem>`.
- **npm** (an entry whose `package.json` sits under `node_modules/[@scope/]`): `Purl → Under { dir: package dir, skip_dirs: ["node_modules"] }`.
- **brew:**
  - a formula: `Purl → Under(keg)`;
  - a cask: `Purl → Under(Caskroom/<token>/<version>)`.
- **Walk:** `Under` is walked by `scan_fs::walk::safe_walk`, rooted at the owned directory. No symlink out of it is followed (spec 2020). File symlinks inside it are listed, so spec 2019's D6 counts them as `not_regular`. No new walker exception (walker audit).

### Plumbing
`ClaimUnions.ownership` travels the same way as `os_claimed_paths`, which reaches `test_scope::Inputs` today:
- `DbScanResult.ownership`;
- `ScanStage.ownership` (`scan_fs/mod.rs:793`);
- a new `CommandState.ownership` with input key `Ownership`, which `pass:bsi-owned-files` reads.

### `owned_files.rs`
- `owner_lists`, `dpkg_list`, `alpm_lists`, `section`, `dist_info_of` and `record_files` are deleted from this file; `record_files` moves to pip.
- `components(root, existing, ownership)` keeps all of spec 2019's logic after `owner_lists`, unchanged: the classification, the skips, one component per file, and the order of owners by PURL.
- Each component finds its listing in this order:
  1. `Source` and `Purl` together: by a source path, compared rootfs-relative against the root as given or as resolved (macOS's `/var` is `/private/var`), and by the component's PURL;
  2. otherwise `Package`, by ecosystem and name, trying `(name, None)` then `(name, arch)` as `dpkg_list` does. The last listing of a name wins, as rpm's file-list map did.
- `Under` is expanded only here.
- **D8:** an owned executable that is already a component by path, with no `parent_purl`, is returned as `adopted`. The pass sets its `parent_purl` to the owner.

## Tests (`tests/bsi_owned_files.rs`, extended)
- **US1:**
  - a gem tree with an ELF in `extensions/`, a `#!` script in `exe/`, `.rb` and a README;
  - an npm tree with a nested dependency;
  - a brew keg with an ELF, plus the prefix symlink;
  - each scanned plain and under the profile.
- **US2:** the existing deb, apk, rpm, alpm, opkg and pip tests are unchanged, and must pass unchanged.
  - dpkg and apk each get a unit test that the claim set from the listing equals a frozen copy of the old producer's output, on a tree with the lines each form treats specially.
  - opkg and alpm keep their existing claim tests; alpm adds an ownership test.
  - rpm's claims are a direct port; its rpmdb fixtures carry no file lists (spec 2019).
- **US3:** a gem-owned ELF that the binary tier reports gives one component; a path that both a deb and a gem list goes to the first owner by PURL.
- **Mutations:** about 15, at the decision points. Examples:
  - the lookup order between `Source` and `Package`;
  - `skip_dirs`;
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
