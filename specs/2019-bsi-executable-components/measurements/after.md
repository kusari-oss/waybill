# After: spec 2019, measured

`base-postgres16.txt` is `probe.py` on main's tree, the pinned `image-postgres16` rootfs. `head-postgres16.txt` is the head's scan of the same tree, plain and profiled (`--path --no-deep-hash`, one run each). The checks the scripts run go in the PR body.

## SC-002 on the rootfs

- **The probe:** 3,178 executable files, plus 2 hard links it counted separately.
- **The head's profiled scan:** 2,629 nested file components holding 3,180 paths. 551 are further paths of a component (D5: a hard link, or the same bytes elsewhere). 3,678 files are not executable; 3,260 listed paths are not in the image (documentation the slim image leaves out); 240 are symlinks. Every new component is nested in a `deb` package, with the properties `executable` / `no archive` / `unstructured`.
- **File-tier orphans:** without the profile, this `--no-deep-hash` scan reports 1,159 file-tier components, most of them package-owned files. With it, 117 remain: 1,042 owned files moved into their packages (D5).
- **Components:** 2,020 without the profile, 3,607 with it.
- **Validity:** the profiled SPDX 3 validates (`scripts/spdx3-validate-offline`). The tests validate CycloneDX on the synthetic tree.
- **Time:** one run each on this Mac, 30 s plain and 49 s with the profile. A single run, not a measurement of the cost.

## The tests

`tests/bsi_owned_files.rs`, 9 tests:
- **dpkg:** an ELF, a `#!` script and a `.pm` are components; a configuration file, a symlink and a missing path are not. SPDX 2.3 `CONTAINS`, valid CycloneDX, no orphan reason.
- **No profile:** nothing is added.
- **D5:** the file-tier orphan becomes the nested component; a hard link and a copy are further paths of one component; a pip-owned binary stays one component.
- **D1:** a source tree and a virtualenv get nothing.
- **Owners:** apk, alpm, opkg and pip each give their files, and a multiarch dpkg list is read.

**rpm is not exercised end to end.** None of the cached rpm databases (Rocky, RHEL, openSUSE, Amazon) carries file lists; they are fixture-shaped, so they claim no files and no tree they make is recognised as installed. The rpm lister is `rpm::read_file_lists`, which the reader's own tests cover.

## Found while building (not predicted)

- **D1, a virtualenv:** a tree of language packages alone is not an installed tree by waybill's test (an OS database with files, or an installed-library record). So pip files count only inside an OS tree. The spec now says so.
- **The installed-tree test needs file lists:** a dpkg status file with no `.list` claims nothing, and the tree is not recognised. Real images always have them; the pip test's tree has one.
- **The pip owner index is the Cataloger's** (found by the full gate, `cataloger_reachability::none_of_the_eight_is_called_around_the_interface`). The pass first called `pip::collect_record_owners` directly. It now reads the component's own `RECORD` (paths relative to `site-packages`; a quoted path, a script outside `site-packages`, and a row leaving the root are unit-tested).
- **Found by the dry-run review: path traversal.** A listed path was joined onto the root with only its leading `/` stripped. A crafted `.list` or `files` entry with `..`, or an intermediate directory that is an absolute symlink in an image, could make the pass read and report a file outside the scan root.
  - Every file is now canonicalized and must resolve under the canonical root, and a `..` path is refused before any `stat`.
  - The test `a_listed_path_outside_the_root_is_never_read` covers both routes; its control is that the package's own files are still components. Mutation X2 (the containment check off) is killed.
  - The `..` check alone is equivalent in output, since canonicalization also refuses such a path. It is kept so an outside path is never even inspected, and has no mutation.
- **A surviving mutation** (`make verify-local`, D2: the check that skips a file whose bytes an earlier component already has). No test reached it: the pip-owned binary is caught first, by its path. A new test covers the case D2 guards: an unowned copy of an owned ELF, which the binary tier makes a file-level component, so the owned file must not become a second component with the same content-keyed PURL. 14 of 14 killed.
- **A pass anchored to a fixed point** needs a stated reason (`command_passes::tests::s1719_the_anchors`, FR-010). The pass is placed by its position in the list instead.
