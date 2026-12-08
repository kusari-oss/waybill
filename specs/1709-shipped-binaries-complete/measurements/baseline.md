# Baselines at the base (T004)

## Predictions (written before the first run)

All at `a6ea799f`, before any production change.

| Tree | Predicted at the base |
|---|---|
| `soname` | The tool and the library are file components. A stand-in `pkg:generic/libwaybill-fixture.so.1` exists, because the RUNPATH `$ORIGIN/../lib` is not `lib/sub/`; the tool's edge goes to it. There is also a `libc.so.6` stand-in. |
| `soname_ambiguous` | Two library file components, and a stand-in for the soname. |
| `soname_external` | A stand-in for `libwaybill-fixture-absent.so.3`. |
| `soname_runpath_ok` | An edge from the tool to the library's file component; no stand-in for it. |
| `soname_build_runpath` | A stand-in (the `/home/runner` RUNPATH is outside the root, so not followed). |
| `soname_copies` | Three library components (the copies are not folded), and a stand-in. |
| `archives` | **No archive component**: `.a` files are dropped. The listed archive appears only in the `WaybillFixtureP@4.5.6` record's source files. |
| `archive_in_tar` | The `.tar` is an `archive`-class file component (spec 1683) and is opened; the inner `.a` is dropped. |
| `package_ar` | No static-library component. The `.ipk` is handled by the ipk reader (its control tarball is not real, so probably skipped with a warning); the `.a`-named copy is dropped by extension. Uncertain. |
| `copies_one_dir` | Three components. |
| `copies_two_dirs` | Two components. |
| `copy_and_symlink` | Two components: the symlink folds into its target (spec 1681), and the copy is separate. |
| `control` | An edge from the app to the library, and a `libc.so.6` stand-in. |

## Measured (13 baselines saved at the base)

| Tree | | Note |
|---|---|---|
| `soname` | held, except one thing | The stand-in exists, but the tool has **no edge at all**, not even to the stand-in (`dependsOn: []`). The SDK matches: 0 edges to stand-ins. The prediction said the edge pointed at the stand-in. |
| `soname_ambiguous` | held | Two library components (different hashes) and a stand-in. |
| `soname_external`, `soname_build_runpath` | held | |
| `soname_runpath_ok` | held | An edge to the file; no stand-in. |
| `soname_copies` | held | Three components and a stand-in. |
| `archives` | held | No archive component; the record `waybillfixturep` lists the archive. |
| `archive_in_tar` | held | The `.tar` is an `archive` component; nothing for the inner `.a`. |
| `package_ar` | held | The `.ipk` is a file component (the ipk reader's handling); the `.a`-named copy is dropped; 3 warnings. |
| `copies_one_dir` | held | Three components. |
| `copies_two_dirs` | **failed** | **One** component listing both paths, not two. Identical bytes with the same file name give the same package URL (`pkg:generic/<name>?file-sha256=…`), so they are already merged today. |
| `copy_and_symlink` | held | Two components. |
| `control` | held | |

**Consequences:**
- **FR-006 changes.** It said copies in different directories "MUST stay separate", which would undo today's same-name merge. Corrected: same-name copies anywhere are already one component (unchanged); this spec folds differently named copies **within one directory**; differently named copies in different directories stay separate.
- **The SDK's "0 groups span directories"** is partly because same-name cross-directory copies are already merged, so they never appear as shared hashes. That is noted in the spec.
- **US1's effect** is an edge where today there is **none**, not a moved edge. Whether a stand-in is linked from its binaries is unchanged by this spec.
