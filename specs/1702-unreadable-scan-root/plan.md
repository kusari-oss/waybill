# Implementation Plan: Refuse a scan root the scanner cannot read

**Branch**: `1702-unreadable-scan-root` | **Date**: 2026-12-06 | **Spec**: [spec.md](spec.md)
**Input**: #1879. Base commit `7826bf3a`.

## Summary

The scan root is refused when the scan could see nothing in it: it cannot be listed, or its entries cannot be examined. This is checked with the operations the walkers themselves use (research R2).

One shared check, `scan_fs::root_access::ensure_readable_dir`, is called where `sbom scan --path` and `repo report --path` validate their roots today, and wherever else phase 1 finds the same gap. A refused scan exits 1 with an error naming the path, before any reader runs, and writes no document.

Readable roots are unchanged, and so is a partly unreadable tree (#1864).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: std only (`std::fs::read_dir`, `symlink_metadata`). **Zero new Cargo dependencies** (FR-009).
**Storage**: N/A.
**Testing**: a Unix-only integration test file with mode cases and controls; a baseline of the unreadable-subdirectory tree saved at the base commit; a unit test of the check; mutations.
**Target Platform**: Linux, macOS, Windows. On Windows the check reduces to whether the directory can be listed; the mode tests are Unix-only.
**Project Type**: CLI.
**Performance Goals**: one `read_dir` and at most one `symlink_metadata` per scan.
**Constraints**: every readable root's output byte-identical.
**Scale/Scope**: one new small module and two or three call sites.

## Constitution Check

| Principle | Status |
|---|---|
| I. Pure Rust | Pass. std only. |
| III. Fail closed | **The point of the change.** A scan that could see nothing refuses, rather than stating a complete graph. |
| IV. Type-driven correctness | Pass. The check returns a typed error naming what failed. |
| V. Specification compliance | Pass. No document row changes; a refused scan writes none. |
| VII. Test isolation | Pass. Temporary directories only; modes restored before cleanup. |
| VIII, IX. Completeness, accuracy | Improved: removes a false completeness claim. |
| X. Transparency | Improved: the operator is told why. |
| Pre-PR verification | The full gate, default features. |

No violations.

## Project Structure

```text
specs/1702-unreadable-scan-root/
├── spec.md, plan.md, research.md, quickstart.md, tasks.md
├── checklists/requirements.md
└── measurements/
    ├── modes.md        # FR-001, FR-002 (predicted, then observed)
    ├── commands.md     # FR-003 (each command's verdict)
    └── mutations.md
waybill-cli/src/scan_fs/root_access.rs      # ensure_readable_dir, RootAccessError, unit tests
waybill-cli/src/scan_fs/mod.rs              # module declaration
waybill-cli/src/cli/scan_cmd.rs             # call after the existing --path check (and others per phase 1)
waybill-cli/src/cli/report_cmd.rs           # call before canonicalize
waybill-cli/tests/unreadable_scan_root.rs   # #![cfg(unix)]: modes, controls, repo report
waybill-cli/tests/fixtures/unreadable_scan_root/  # the subdirectory baseline, saved at the base commit
CHANGELOG.md, CLAUDE.md
```

## Phases

1. **Measure at the base commit** (FR-001 to FR-003): each mode case and edge case, predicted then observed; each command's verdict; the unreadable-subdirectory baseline saved. Commit.
2. **The check** and its unit tests.
3. **The call sites**: `sbom scan --path` and `repo report --path`, plus each other gap phase 1 finds, or file it.
4. **Tests, mutations, docs, gate, PR, corpus.**

## Risks

- **Root running as root.** Root reads a mode-000 directory, so the mode tests would pass trivially. The tests skip, with a printed reason and a fixed marker, when the effective user can read a mode-000 directory. **Not yet known:** whether CI's runners run the tests as a normal user. T001 records the local user, and T015 confirms from the Linux lane's log that the mode tests ran there (no skip marker), so a green lane cannot mean the refusal went untested.
- **A root that is a symbolic link.** `read_dir` follows it, which is the desired behaviour (spec edge case).
- **`--image`.** The extraction directory is created by the scan; it is checked only if phase 1 finds a gap.
- **Wording.** Tests compare the error by its stable prefix and the path, not the OS error text, which differs between platforms.

## Complexity Tracking

None.
