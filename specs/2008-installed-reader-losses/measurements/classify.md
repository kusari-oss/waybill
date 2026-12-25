# Site classification (read, not run)

Each of `warns.txt`'s 49 sites, plus the three silent `recipe_body.rs` sites, read in `main` at `5287370`. Classes are those of `spec.md` D1. The probe tree that reaches each recorded site is named. Line numbers are the base's.

## brew.rs: all X, recorded since spec 1994

389, 430, 440, 450, 526, 536 and 548 push the skipped file to `lost`, which `catalog` turns into C255 `unreadable-entry`. 597 is a doc comment.

## ipk_file.rs

- 88 X. `FilenameNonConforming` is constructed only in a test (1424).
- 95 F, or L when the reason is `ControlOversize`: salvaged from the file name (maintainer). Trees `ipk-salvaged`, `ipk-oversize`.
- 103 F, or L for `ControlOversize`: neither parsed nor salvaged. Tree `ipk-unsalvageable`.
- 202, 212 X: in `build_and_run`, `#[allow(dead_code)]`; the scan uses the shared walker.
- 482 X: a doc comment.
- 504, 516, 524 X: the legacy `read()`, `#[allow(dead_code)]`.
- 824 X: builds an error value, which reaches 95 or 103.

## git_submodule

- `gitmodules` 41 E: a section with no `path`. Tree `gitsub-nopath`.
- `gitmodules` 50 U: an unsafe path or URL; also counted `unsafe-path-or-url`. Tree `gitsub-unsafe`.
- `mod` 331 F: `.gitmodules` unreadable; counted nowhere. Tree `gitsub-unreadable`.
- `mod` 350 X: two `.gitmodules` disagree, and the first is used.
- `mod` 366 C: `no-repository-data`. Tree `gitsub-norepo`.
- `mod` 370, 417 C: `git-refused`.
- `mod` 390, 395, 417 C: `git-unavailable`. 395 is git failing on a repository it found (D3, for review).
- `mod` 425 C: `no-gitlink`. Tree `gitsub-nogitlink`.
- `mod` 436 N: no package URL for the gitlink; counted nowhere. Tree `gitsub-badpurl` (a URL whose last segment is `.git`).
- `mod` 440 C: `no-url`; the component is emitted.
- `mod` 444, 465, 469 X: credentials stripped, a tree not listed (`debug`), a checkout at another commit.

## installed_lib

- `resolve` 362: one site, by `SkipReason`:
  - `owned-by-os-package` and `unrecognised-location` are C (tree `il-unrecognised`);
  - `unresolved-version`, `no-version` and `computed-version` are U (trees `il-unresolved`, `il-noversion`, `il-computed`);
  - `malformed` is F (tree `il-malformed`), or L when the file is over `MAX_FILE_BYTES`, 1 MiB (tree `il-oversize`).
- `resolve` 378, 406 X, unreachable: `name` is non-empty (`classify_name`), the version is non-empty, and both are percent-encoded.
- `resolve` 1209 X: a `Requires` naming no module, which is a dependency, counted `unresolved-requires`.

## therock/mod.rs

- 174 F: the manifest does not read or parse. Tree `therock-bad`.
- 182 U: a submodule pin that is not a commit. Tree `therock-pin`.
- 190 N, silent: no package URL for a submodule. Tree `therock-badpurl`.
- 204 U: TheRock's commit is not a commit. Tree `therock-commit`.
- 207 X, unreachable: TheRock's URL is a constant and its commit is checked at 204.
- 236 X, unreachable: the release is non-empty and percent-encoded.

## yocto

- `layer_conf` 47 F: `conf/layer.conf` unreadable, so its recipes lose their layer. Tree `yocto-layerconf-bad`.
- `manifest` 91 F: an image manifest unreadable. Tree `yocto-manifest-bad`.
- `manifest` 112 E: a manifest line without three fields. Tree `yocto-manifest-line`.
- `recipe` 438 U: a recipe file name with `${`. Tree `yocto-recipe-var`.
- `recipe` 490 U: `PV` is git or AUTOINC with no usable `SRCREV`. Tree `yocto-recipe-git`.
- `recipe` 640 X: no `layer.conf` above the recipe, so there is nothing to read.
- `recipe_body` 136, silent F: the `.bb` does not read, and the recipe is emitted from its file name. Tree `yocto-body-bad`.
- `recipe_body` 250, 262, silent F: an include that exists but does not read (`let _ = parse_into`). Tree `yocto-include-bad`.
- `recipe_body` 155 L: past the 8-deep include limit (`debug`). Tree `yocto-include-depth`.
- `recipe_body` 164 X: a cyclic include, already read.
- `recipe_body` 270 X: an include on `BBPATH`, outside the scan (D5).
- `bbappend` 31, 141 X: doc comments. 159 X: an orphan `.bbappend`.
- `recipe` 15 X: a regex literal the census matched.
