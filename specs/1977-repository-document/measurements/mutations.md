# Mutations on the decision points (T042)

`mutations.py` breaks one decision point at a time, runs the unit tests and `repository_document` it names, and restores the file. It was run after the PR opened.

**First run: 22 of 24 killed.**

| Area | Mutations | Result |
|---|---|---|
| The subject in the placeholder's place, and only there | m01–m03, m05, m06 | killed |
| The repository-top check | m04 | **survived** |
| The clean verdict: content, ignore rules, submodule commit, mode, symlink | m07–m11 | killed |
| The licence: one file only, body hash, nothing after the body, the preamble | m12–m15 | killed |
| The checkout: `HEAD` at the pinned commit, `.cargo-ok` | m16, m17 | killed |
| Directory scans only, for the host's cache | m18 | **survived** |
| Submodule containment: every path owned | m19 | **survived** |
| Submodule containment: the pass in the list | m20 | killed |
| The document rule: OOXML main part, ODF stored `mimetype`, ODF prefix, the detection hook | m21–m24 | killed |

**Survivors:**
- **m04** (`read_checkout` accepting any repository top, not only the scan root) is equivalent in practice. `read_checkout` first requires a `.git` at the scan root, and a scan root with a working `.git` is its own top, so the check is defence in depth. No test added.
- **m18** (the host-cache lookup on every scan, not only `--path`) had no test scanning an image with git crates. Added `us5_an_image_scan_takes_nothing_from_the_hosts_cache`: a synthetic image with a git crate, and a cargo home holding the pinned checkout. **Killed** on re-run.
- **m19** (containing a file when any one of its paths is listed, instead of every path) had no test with a file both inside a submodule and outside it. Added `us3_a_file_also_outside_every_submodule_is_not_contained`. **Killed** on re-run.

**Before the run:** the "innermost submodule wins" filter in `contain.rs` was removed as dead code, and not mutated. A parent submodule's tree lists a nested submodule as one gitlink entry, never its files, so no path is in two submodules' lists. `us3_a_submodule_not_checked_out_changes_nothing_and_nesting_goes_innermost` still passes.
