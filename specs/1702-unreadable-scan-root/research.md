# Research: refusing an unreadable scan root

Read at `7826bf3a`. "Read" means read in the code; phase 1 measures each point before any change.

## R1. Where roots are taken, and what each checks

| Command / option | Check today | Read |
|---|---|---|
| `sbom scan --path` | `path.is_dir()`, else "--path must be an existing directory: {path}" (`scan_cmd.rs` 3936) | `is_dir` reads the directory's metadata, which a mode-000 directory allows. **The gap.** |
| `repo report --path` | `canonicalize(&args.path)`, else "cannot read --path {path}: {e}" (`report_cmd.rs` 53) | `canonicalize` succeeds on a mode-000 directory. **Likely the same gap.** |
| `sbom scan --image` | the image is extracted to a directory the scan creates | Readable by construction. Measured, expected no gap |
| `--helm-chart` | exists, and is a directory or a `.tgz` (`scan_cmd.rs` ~185–203) | A chart directory at mode 000: to measure |
| `--cmake-build-tree` | `existing_dir` (clap value parser, `scan_cmd.rs` ~12434) | An extra input directory, not the scan root: to measure |
| archive descent members | directories the scan creates and fills | Readable by construction. Measured, expected no gap |

## R2. What counts as unreadable

**Decision**: a root is unreadable when the scan can see nothing in it. Either it cannot be listed (`read_dir` fails), or it can be listed but its first entry cannot be examined (`symlink_metadata` of that entry fails).

**Rationale**: that is exactly what every walker meets. `safe_walk` skips a directory whose `read_dir` fails. A listable directory that cannot be entered (Unix: read without execute) lists names but cannot stat or open them, so each entry is dropped.

The test uses the operations the walkers use, not mode bits, so it means the same on Windows, where it reduces to "can it be listed".

An **empty** listable directory is not unreadable. There is nothing to examine, the scan of it is true, and it gives an empty document as today.

**Predictions for phase 1** (FR-001, checked before any change):

| Mode | `read_dir` | first entry's `symlink_metadata` | Scan today | Refused after? |
|---|---|---|---|---|
| 000 | fails | — | empty, `complete` (measured in spec 1700) | yes |
| 444 | succeeds | fails (no execute) | empty | yes |
| 111 | fails | — | empty | yes |
| 555 | succeeds | succeeds | normal | no (control) |

**Alternatives considered:**
- **Mode bits.** Rejected: not portable, and wrong for ACLs and other users' groups.
- **Recording the loss in the document instead of refusing.** Rejected: there is nothing to record a scan of, and a document about a tree never read is the defect. The existing missing-directory check already refuses (Principle III).

## R3. One check, shared

**Decision**: one function, `scan_fs::root_access::ensure_readable_dir(path) -> Result<(), RootAccessError>`. The error names the path and the operation that failed (listing, or examining entries). Each command calls it where it checks its root today, and wraps the error in that command's own wording:
- `sbom scan`: "--path must be a readable directory: {path} ({reason})", in the style of the existing message;
- `repo report`: its existing "cannot read --path {path}: {reason}".

Exit status 1 and no document, as any `anyhow` error in `execute` gives today.

**Walker audit:** the function is not named `walk*` and does not walk. `scripts/check-walker-audit.sh` is run regardless.

## R4. Tests

- A Unix-only integration file (`#![cfg(unix)]`) sets the modes, scans, and checks the exit status, the error text and that no output file exists.
- A readable control (mode 555 and the default) checks the document is written.
- An unreadable-subdirectory tree checks its result is unchanged: a baseline saved at the base commit.
- An empty directory checks it is still scanned.
- `repo report` gets the same cases.
- Tests that set mode 000 restore the mode before the temporary directory is removed.
