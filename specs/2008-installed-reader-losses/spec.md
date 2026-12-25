# Feature Specification: a reader that skips part of an input says so, for the installed, image and repository readers (#2156)

**Feature Branch**: `2008-installed-reader-losses`
**Created**: 2026-12-25
**Status**: Draft
**Input**: Batch 13 of the `agent-queue`, second half. #2156 for git-submodule, installed-lib, ipk, therock and yocto. Spec 2005 covered npm, pip, golang, gradle, nuget, composer, cocoapods and dart; spec 2007 the source and lock readers. Homebrew has recorded each file it skips since spec 1994 (#1864).

## Measured on the base (`main` at `5287370`)

`measurements/probe.py <waybill> <dir> <repo>`: 31 synthetic trees, scanned `--offline` with an empty `HOME`; output is in `measurements/base.txt`.
- 24 lose something, one tree per (reader, kind of loss).
- 3 skip something the maintainer's answer leaves a count: `gitsub-nogitlink`, `gitsub-norepo`, `il-unrecognised`.
- 4 are controls, one each for installed-lib, ipk, therock and yocto.

Each tree's own warning shows it reached the site it was built for, except the three yocto recipe-body trees: those sites log nothing above `debug`. The head's run shows whether they are reached (`after.md`).

**None of the 24 trees that lose something records it.** There are no C255 entries or C341 items in any tree. 20 of the 31 say `complete`. The other 11 are `partial` only for reasons their control shares: opkg's unresolved dependencies and yocto's orphaned recipe. git-submodule's C222 and installed-lib's C225 count some of the skips, but neither count makes a document `partial`.

**Census** (`measurements/warns.txt`): 49 `warn!` sites in the six readers, every one, not only those whose message says "skip". Reading them found 3 silent sites as well, in `yocto/recipe_body.rs` (`classify.md`, read, not run).

## Clarifications

### Session 2026-12-24 and 2026-12-25 (with the maintainer)

- Q: scope → A: spec 2007 took the source and lock readers; this spec takes the installed, image and repository readers.
- Q: git-submodule and installed-lib already count their skips in C222 and C225, which do not make a document `partial`. Are those skips recorded too? → A: **the losses only**:
  - an unreadable or malformed entry;
  - a name that cannot be a package URL;
  - a version that cannot be read;
  - an unsafe path or URL, as `form-not-read`.

  `owned-by-os-package`, `unrecognised-location`, `no-gitlink` and `git-unavailable` stay counts only. The counts are unchanged.
- Q: an `.ipk` whose archive does not parse is salvaged from its file name → A: it is C255 `unreadable-entry`, naming the `.ipk`, and the component is still emitted.
- Spec 2007's rules stand:
  - a file or entry not read is C255 `unreadable-entry`;
  - a name that cannot be a package URL is C341 `name-not-a-purl`;
  - a declaration in a form the reader does not read is C341 `form-not-read`;
  - content skipped at a limit is C255 `limit-reached`.

### Decided by default (agent), for review in the PR

- **D1, the classes:** spec 2007's F (a file), E (an entry), N (a name), U (a form), L (a limit) and X (not recorded), plus **C**: counted in C222 or C225 and not recorded, by the maintainer's answer.
- **D2, installed-lib's skip reasons:**
  - `unresolved-version`, `no-version` and `computed-version` are U. The file was read, but its version is a variable, a placeholder, a computed expression or absent. The declaration is the library's name.
  - `malformed` is F: the file is unreadable, not UTF-8, or resolves outside the scan root.
  - A file over installed-lib's 1 MiB cap is also counted `malformed`. It is L, `limit-reached`.
- **D3, git-submodule's other counts stay counts only:**
  - `no-repository-data`: a source tarball has no repository to read.
  - `git-refused`: git's ownership check, which is environment, as `git-unavailable` is.
  - `no-url`: the component is emitted, without a URL.
  - **For review:** `git-unavailable` also counts git failing on a repository it found (`mod.rs` 395), which is a read failure and not a missing tool. This spec follows the maintainer's answer literally and leaves it a count.
- **D4, an `.ipk` whose control archive is over the reader's 16 MiB cap** is L, `limit-reached`, whether or not its file name salvages it.
- **D5, a yocto recipe's body:**
  - A `.bb` whose body cannot be read is emitted from its file name today, as an `.ipk` is. It is F, by the same answer.
  - A `require` or `include` that exists but cannot be read is F, naming the included file.
  - One past the 8-deep include limit is L, naming the file not read.
  - An include found neither beside the recipe nor in its ancestors is X. BitBake finds it on `BBPATH`, usually in a layer outside the scan, so it is not this scan's input.
  - A cyclic include is X, because the file was already read.
- **D6, what each record names:**
  - an unsafe submodule: its section, `submodule "<name>"`, in its `.gitmodules`;
  - a TheRock pin: `<submodule> <pin>`;
  - TheRock's own commit: `the_rock_commit <commit>`;
  - a yocto recipe: its file name;
  - a gitlink with no package URL: its path, in the `.gitmodules` that declares it;
  - a TheRock submodule with no package URL: its `submodule_path`;
  - an installed-lib file: the library's name, the file's stem.
- **D7, sites not recorded (X):**
  - **Homebrew's eight sites:** recorded since spec 1994.
  - **ipk:** the legacy `read()` (504, 516, 524; `#[allow(dead_code)]`), `FilenameNonConforming` (88; never constructed outside a test), and `build_and_run` (202, 212; also dead code).
  - **Unreachable:** installed-lib's package URLs (378, 406; name and version are encoded and non-empty), TheRock's own package URL (207) and release root (236), and a gitlink with no `.gitmodules` entry (436).
  - **Not a loss:**
    - installed-lib's unresolved `Requires` (1209), a dependency rather than an input;
    - git-submodule's conflicting URLs (350), stripped credentials (444) and a moved checkout (469);
    - an unlisted tree's files (465), an annotation;
    - an orphan `.bbappend` (`bbappend.rs` 159);
    - a recipe with no `layer.conf` above it (`recipe.rs` 640).

| Reader | F | E | N | U | L | C | X |
|---|---|---|---|---|---|---|---|
| git-submodule | `.gitmodules` (`mod` 331) | a section with no `path` (`gitmodules` 41) | a gitlink (`mod` 436) | an unsafe path or URL (`gitmodules` 50) | | 366, 370, 390, 395, 417, 425, 440 | 350, 444, 465, 469 |
| installed-lib | a `malformed` file (`resolve` 362) | | | an unread version (`resolve` 362) | a file over 1 MiB (`resolve` 362) | `owned-by-os-package`, `unrecognised-location` (`resolve` 362) | 378, 406, 1209 |
| ipk | an archive salvaged from its name (95) or not (103) | | | | a control over 16 MiB (95, 103) | | 88, 202, 212, 504, 516, 524 |
| therock | a manifest (174) | | a submodule (190) | a pin (182); TheRock's commit (204) | | | 207, 236 |
| yocto | an image manifest (`manifest` 91); `layer.conf` (`layer_conf` 47); a recipe body or include (`recipe_body` 136, 250, 262) | a manifest line (`manifest` 112) | | a recipe name with `${` (`recipe` 438); `PV` git without `SRCREV` (`recipe` 490) | the include depth (`recipe_body` 155) | | `recipe` 640, `recipe_body` 164, 270, `bbappend` 159 |
| brew | | | | | | | all eight (spec 1994) |

## Requirements

- **FR-001**: Each F and E site MUST add a C255 `unreadable-entry` entry naming the file, for its reader.
- **FR-002**: Each N site MUST add a C341 `name-not-a-purl` item, and each U site a C341 `form-not-read` item. Each item carries the declaration, its file and its reader, and `declarations-unread` counts it.
- **FR-003**: Each L site MUST add a C255 `limit-reached` entry naming the file not read.
- **FR-004**: A document with such a record MUST NOT be `complete`.
- **FR-005**: C222 and C225 MUST count exactly what they count today. A C or X site MUST NOT add a record.
- **FR-006**: A salvaged `.ipk`, and a yocto recipe emitted from its file name, MUST still be emitted.
- **FR-007**: No other document MAY change, except as predicted before the suite and the corpus run.

## Success Criteria

- **SC-001**: Each probe tree that loses something records it under its own reader and is not `complete` (`measurements/after.md`). The C trees and the controls are unchanged.
- **SC-002**: Every committed document, corpus golden and quality target changes only as predicted.
- **SC-003**: Each class's recording, for each reader, fails a test when removed. A site no test can reach is named in the PR.

## Out of scope

- Homebrew (spec 1994). Its package-URL failure (`brew.rs` 450) stays `unreadable-entry`, as spec 1994 recorded it, not `name-not-a-purl`.
- What the C222 and C225 counts count.
- The shared walker's depth cap: a file below it is never seen, so no reader knows it skipped one.
