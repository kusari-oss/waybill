# Spec 2021: claims carry their owner (owned, not claimed)

**Feature branch**: `2021-claims-carry-owner`
**Created**: 2026-12-27
**Status**: Draft
**Issue**: #2208 (gem, npm and Homebrew owned files under the BSI profile); refs the backlog architecture review (move 1b), #1926, #1903

## The problem, measured

A package reader that knows which files a package owns tells the rest of the scan only that the files are *claimed*: a flat set of paths and inodes, which the binary tier skips. The owner is dropped at the moment of the claim. Every claim producer has it in hand:

| Producer | Owner known when it claims |
|---|---|
| dpkg, opkg | the `info/<pkg>[:arch].list` stem |
| apk | the stanza's `P:` |
| alpm | the `local/<name>-<ver>-<rel>/` directory |
| rpm | the package entry the file list belongs to |

So anything that needs the owner reads the package databases a second time. Spec 2019's BSI pass re-parses dpkg/opkg `.list`, apk, rpm, alpm `files` and pip `RECORD`. Maven's co-ownership note guesses "rpm" or "package-db" from the path, because it cannot ask.

Readers that own files but claim none (gem, npm `node_modules`, Homebrew) have no owned-file list at all, so under the BSI profile their executable files are not components (#2208).

Main `1dc3da805`, `waybill sbom scan --image <ref> --no-deep-hash --format cyclonedx-json`:

| Image | Plain | Under `--profile bsi-tr-03183` | Executables nested under OS packages | Under language packages |
|---|---|---|---|---|
| `ruby:3.3-slim` | 1,122 (deb 82, gem 132) | 1,841 | 75 deb, 1,436 files | gem 0 |
| `node:22-slim` | 1,107 (deb 88, npm 175) | 1,820 | 81 deb, 1,476 files | npm 0 |

The deb, gem and npm PURL sets are identical with and without the profile. There is no `pkg:golang` and no `/nix/store` in any of the four, so #2212's host leak is gone (`measurements/base.md`).

## Clarifications

### Session 2026-12-27 (maintainer)

- Q: How does the owner travel? → A: **Owned, not claimed.**
  - Readers report ownership (owner → the files it owns) separately from claims.
  - A claim keeps its one meaning: the binary tier skips that file.
  - The OS readers derive their claims from their own ownership listing.
  - gem, npm `node_modules` and Homebrew report ownership only. Their files stay unclaimed, so default output is unchanged.
  - Spec 2019's listers move onto the ownership listing, and #2208 folds in.

### Decided by default (agent), for review in the PR

- **D1, OS ownership:** dpkg, opkg, apk, alpm and rpm list exactly the files they claim today, owned by the package whose list names them. Their claims are those files, so the claim sets are unchanged, path for path and inode for inode.
- **D2, pip:** pip already keeps an owner index from `RECORD`, and it stays as it is. The BSI pass reads its owners from the ownership listing, which carries pip's `RECORD` files alongside the OS lists, so the pass no longer re-parses `RECORD` itself.
- **D3, gem:** an installed gem owns the regular files under two directories, both beside the gem home of the gemspec it was read from:
  - `gems/<stem>/`;
  - `extensions/<platform>/<api>/<stem>/`.

  Here `<stem>` is the gemspec's file name without `.gemspec`, which keeps a platform gem's suffix (`<name>-<version>-x86_64-linux`). A default gem with no `gems/` directory owns nothing listed.

  The gem's component is found by its PURL. The reader folds a gemspec's entry into a `Gemfile.lock` or cached `.gem` entry of the same PURL, so a path match would miss it: 6 of the 21 gems in `ruby:3.3-slim` with files.
- **D4, npm:** an installed npm package owns the regular files under its package directory, the directory holding the `package.json` it was read from. The package's nested `node_modules/` belongs to the packages inside it, so it is excluded. Packages known only from a lockfile own no listed files, nor does a package installed outside `node_modules` (`/opt/yarn-v1.22.22` in `node:22-slim`). npm and Homebrew are found by PURL too, so two installs of one version add to one component.
- **D5, Homebrew:**
  - A formula owns the regular files under its keg, `Cellar/<name>/<version>/`.
  - A cask owns the regular files under `Caskroom/<token>/<version>/`.
  - The prefix's symlinks into kegs are symlinks, so spec 2019's D6 skips them.
- **D6, what ownership is not:** ownership never suppresses anything. A gem-, npm- or brew-owned binary is still read by the binary tier exactly as on main, and still found by the file tier.

  Under the profile, spec 2019's rule D5 (one component per file) decides between them:
  - a file that is already a component is not added again;
  - a file-tier component for an owned file becomes the nested one.
- **D8, a binary already reported:** the binary tier reads a gem-, npm- or brew-owned binary, because they claim nothing, and reports it as a component with no owner. Under the profile, that component is contained in the file's owner instead of being skipped as already a component. Spec 2019's pip-owned binary already has its owner and is unchanged. The scan log counts these as `adopted`.
- **D7, other claims:** claims that are not installed-package ownership stay claims only, with no owner listing:
  - `.ipk` archive members;
  - Maven's JAR claims;
  - the `.gem` and `.crate` files of package archives;
  - imported documents.

## User scenarios

### US1: The BSI profile nests gem, npm and Homebrew executables (P1)

A supplier scans a Ruby or Node image under the profile. Each executable file an installed gem or npm package delivers is a component nested in that package, as deb's are since spec 2019.

**Acceptance:**
1. An installed tree with a gem owning an ELF extension, a `#!` script in `exe/`, a `.rb` file and a README → the first three are nested in the gem's component, with SHA-256, SHA-512 and the BSI filename. The README is not.
2. An npm package owning a `.js` file and a `#!` bin script, with a nested `node_modules/<dep>` → the package's own files are nested in it. `<dep>`'s files are never its parent's; they are `<dep>`'s where `<dep>` is read.
3. A Homebrew keg owning a Mach-O or ELF binary → nested in the formula. The prefix symlink to it is not a component of its own, only another path of the one (spec 1681).
4. The same scans without the profile → byte-identical to main.

### US2: One listing, the same claims (P1)

1. On dpkg, opkg, apk, alpm and rpm trees, the claim sets (paths and inodes) equal main's.
2. Spec 2019's BSI output for those trees and for pip is byte-identical to main's.

### US3: No duplicate, nothing newly hidden (P2)

1. A gem-owned ELF that the binary tier reports on main is still reported, as one component, now contained in the gem (D8).
2. A file both a deb and a gem list gives one component, under the first owner by PURL (spec 2019 D5).

## Requirements

- **FR-001** (clarification): Each reader that knows a package's files MUST report them as that package's ownership, separately from its claims.
- **FR-002** (D1): The OS readers' claims MUST be derived from their ownership listing and MUST equal main's claim sets.
- **FR-003** (D2): The BSI pass MUST take its owners from the ownership listing, with no package-database parsing of its own.
- **FR-004** (D3–D5): gem, npm `node_modules` and Homebrew MUST report ownership and MUST NOT claim.
- **FR-005** (#2208): Under the profile, on installed-tree and image scans, every executable file those owners list MUST be a component contained in its owner, by spec 2019's rules D3 to D7.
- **FR-006** (D6): Without the profile, output MUST be byte-identical to main.
- **Standards-native audit (Principle V):** no new `waybill:` key. Containment, hashes, filename and the three BSI properties are existing native fields or the profile's own (specs 1712, 2017, 2019).

## Success criteria

- **SC-001**: On `ruby:3.3-slim` and `node:22-slim` under the profile, the gem and npm components each carry nested executable components. `after.md` gives the counts, and names each exclusion by spec 2019's D5 and D6. The deb children, 1,436 in ruby and 1,476 in node, are unchanged.
- **SC-002**: Without the profile, both images' outputs equal main's, and no committed golden changes. The public corpus scans without the profile.
- **SC-003**: On the synthetic dpkg, opkg, apk, alpm and rpm trees, the claim sets and the profile's output equal main's.

## Out of scope

- **RubyGems wrappers in the prefix `bin/`** (for example `/usr/local/bin/rake`). The gemspec's `executables` names them, but the gem home does not hold them; a follow-up.
- **An npm package installed outside `node_modules`** (`/opt/yarn-v1.22.22`), and npm packages known only from a lockfile; a follow-up.
- **opkg's claims read `usr/lib/opkg/info` only**, so a tree whose lists are all under `var/lib/opkg/info` claims nothing and is not recognised as installed (pre-existing; a follow-up).
- **Maven co-ownership** reading the real owner instead of guessing from the path. That changes default output, so it goes in a follow-up issue.
- **A dependency edge from a package to its files**: containment only, as in spec 2019.
