# Implementation Plan: A scan does not write into the tree it scans (#2035)

**Branch**: `1975-read-only-scan` | **Date**: 2026-12-17 | **Spec**: [spec.md](spec.md)
**Input**: Feature specification from `specs/1975-read-only-scan/spec.md`

## Summary

A default scan writes into the tree it scans in three measured cases (research R0):
- `go.work.sum`, in a Go workspace (#2035);
- `go.sum`, in a single module under `--offline`;
- `Cargo.lock`, when the lock is stale.

The fix keeps each tool's write out of the tree:
- **Go:** every `go` child runs against a scratch copy of the file Go would write beside: a `go.work` named by `GOWORK`, or `go.mod`/`go.sum` named by `-modfile` (R1).
- **cargo:** `cargo metadata` runs with `--locked`, and a stale lock is recorded as C199 `absent-lockfile-stale` instead of rewritten (R2).

The opt-ins are measured. Cache warming is a Go child and is covered by the same fix. A plugin, and Gradle if it cannot be kept out, have their writes recorded in a new document row, C337 (R4, R5). A debug-build check, enabled for everything cargo runs, fails any test whose scan changes its scan root (R6).

## Technical Context

**Language/Version**: Rust stable, pinned by `rust-toolchain.toml` (1.98.1). No nightly; `waybill-ebpf` untouched. No `+toolchain` on the gate (#1189).
**Primary Dependencies**: existing only: `tempfile` (scratch directories, already a dependency of `waybill-cli`), `tracing`, `serde_json`. **Zero new Cargo dependencies.**
**Storage**: scratch directories under the system temp directory, one per subprocess run, removed when it ends.
**Testing**: cargo-nextest (the gate); a new integration suite; the debug check across the whole suite.
**Target Platform**: Linux, macOS, Windows (the gate's three lanes).
**Project Type**: CLI (`waybill sbom scan`).
**Performance Goals**:
- **Scratch copies:** at most two small files per `go` child; expected to be negligible against the child's own run time (measured on the Go suites).
- **The debug check's cost:** measured as a ratio of the gate's suite time (SC-005).
- **The C337 fingerprint:** a stat walk of the scan root, only when a plugin (or Gradle, if it writes) runs.

**Constraints**:
- the Go children's outputs are byte-identical to today's (FR-002);
- documents change only as predicted (FR-009);
- corpus goldens only through `regen_goldens`.

**Scale/Scope**:
- 4 Go child call sites (`mod_why.rs` preflight and why, `go_mod_graph.rs`, `warm_cache.rs`) and 1 cargo call site;
- the plugin runner (`catalog/plugin.rs`) and possibly Gradle (`gradle/subprocess.rs`).

## Constitution Check

| Principle | Result |
|---|---|
| I. Pure Rust | Pass. No dependency. |
| III. Fail Closed | Pass. A stale `Cargo.lock` gives no evidence and says so (C199), as a failed `cargo metadata` does today. The debug check fails a test loudly rather than letting a write pass. |
| IV. Type-Driven Correctness | Pass. The scratch copy is a value whose drop removes it; the stale-lock reason is a `NoEvidenceReason` variant, not a string. |
| V. Specification Compliance | Pass. C199 gains a value in its documented enumeration. C337 is a new document-scope row with extractors in all three formats. |
| VII. Test Isolation | Pass. Synthetic `example.com/waybill-fixture-*` modules and crates. The fake-`go` control runs no real toolchain. |
| IX. Accuracy | Pass. The classifier's verdicts are unchanged (measured byte-identical `go` output). A second scan of a tree now reads the same tree the first did. |
| X. Transparency | Pass, improved. A stale lock is named (C199). An opt-in's writes are listed (C337) instead of silently landing. |

Re-checked after Phase 1: no change.

## Design

### Go children (`scan_fs/package_db/golang/`, new `scratch.rs`)

- **`GoScratch::prepare(cwd) -> io::Result<GoScratch>`:**
  - **Locate the workspace:** find the `go.work` Go would use (`GOWORK`: `off` means module mode, a path names the file; else the nearest `go.work` at or above `cwd`).
  - **Workspace mode:** write the scratch `go.work` with `use` paths and local `replace` targets made absolute, plus a copy of `go.work.sum` when present. The child gets `GOWORK=<scratch>/go.work`.
  - **Module mode:** copy `<module>/go.mod`, and `go.sum` when present. The child gets a `-modfile=<scratch>/go.mod` argument, inserted after the subcommand.
  - **Lifetime:** every scratch lives under one per-scan directory, `<temp>/waybill-scratch-<pid>-<nonce>/`, created on first use.
    - **Per child:** each child's subdirectory is removed when the child finishes.
    - **Per scan:** `scan_cmd::execute` holds a guard that removes the whole per-scan directory when the scan ends.
    - **Why both:** a child `run_bounded` stopped waiting for still runs in its thread. If the scratch were the thread's alone, the process could exit with it still in place (statics and detached threads run no destructors). The guard removes it, and a late write by such a child lands in a removed directory and fails harmlessly.
- **The `go.work` rewrite is textual**, so `go`, `toolchain`, `godebug` and comments survive.
  - **Rewritten tokens:** in `use` directives (single-line or block) and on the right of `replace … =>`. A token is rewritten when it is a local path: `.`, `..`, `./…`, `../…`, as Go reads them; quoted paths are kept quoted.
  - **Unit tests:** blocks, quotes, comments, a module-path `replace` left alone.
- **Call sites:**
  - `mod_why.rs::build_go_command` covers the preflight and every `go mod why` chunk;
  - `go_mod_graph.rs` covers `go mod graph`;
  - `warm_cache.rs` covers `go mod download`.

  Each holds its `GoScratch` until the child exits.
- **Preparation failure:** if the scratch cannot be made (e.g. the temp directory is not writable), the child is not run. A child never runs in the tree as a fallback. Each caller records it in its own way:
  - **The classifier:** a new `SkipReason::ScratchUnavailable` (`scratch-unavailable`), recorded where `waybill:go-mod-why-reason` records the other skip reasons.
  - **`go mod graph`:** falls through the resolver ladder, as it does when `go` is absent.
  - **Cache warming:** records it as a failure class.

### cargo (`scan_fs/package_db/cargo.rs`)

- **`--locked`:** `resolve_activated_deps_via_cargo_metadata` passes `--locked`.
- **Refusal:** an exit whose stderr says `--locked` prevented a lock update becomes `NoEvidenceReason::LockfileStale` (`absent-lockfile-stale`), not `CargoMetadataFailed`, with one WARN naming the workspace.
- **Unit tests:** a stale lock, a fresh lock, and the refusal parser.

### Opt-ins

- **Nix:** measured with a `path:` input at T005. If the project-flake calls write `flake.lock`, they get `--no-write-lock-file`.
- **Gradle:** measured in a container at T005, with and without `--project-cache-dir <scratch>`. If that flag keeps the tree unchanged, the subprocess runs with it; otherwise Gradle is a recorded writer.
- **Plugins:** always a recorded writer.

### C337 `waybill:scan-root-writes` (`scan_fs/root_writes.rs`, new)

- **When:** if the scan will run a recorded writer (any `--plugin`, or `--gradle-resolve` when Gradle is a writer), `scan_cmd::execute` fingerprints the scan root before the plugins run, and again after the scan's last subprocess.
- **The record:** the difference (created, changed, removed) becomes a `DocumentFact`, root-relative and sorted, with `by` naming the recorded writers that ran. It is emitted in all three formats, absent when empty.
- **The fingerprint:** `ScanRootFingerprint`, a `BTreeMap<relative path, (kind, len, mtime_ns)>` from a stat walk that does not follow symlinks.

### The debug check (`cli/scan_cmd.rs`)

- **Enabling it:** in debug builds only, with `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED` set, `sbom scan` fingerprints the root at the start and after the outputs are written.
- **What it compares:** the scan's own output paths and C337's files are excluded. Any other difference prints `error: the scan changed files under the scan root: …` and exits 4 (`EXIT_SCAN_ROOT_CHANGED`).
- **Where it is on:** `.cargo/config.toml` `[env]` sets the variable to `1` for everything cargo runs.
- **Release builds:** the variable is never read (`#[cfg(debug_assertions)]`).

### Documentation

- `docs/reference/sbom-format-mapping.md`: C199's new value, C196 `waybill:go-mod-why-reason`'s new `scratch-unavailable`, and the C337 row.
- **A user-guide section, "What a scan writes":** a default scan writes nothing into the tree; how each subprocess is kept out; which opt-ins write and are recorded.
- **Flag help** for `--plugin` (and `--gradle-resolve` if it writes).
- **CHANGELOG, and CLAUDE.md "Recent Changes"** (by hand; `update-agent-context.sh` is not run, per the user's instructions).

## Project Structure

### Documentation (this feature)

```text
specs/1975-read-only-scan/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── scan-writes.md
├── measurements/
│   ├── writers_probe.sh       (specify: go list all, GOWORK, cargo metadata)
│   ├── go_module_probe.sh     (R1: module mode, -modfile)
│   ├── go_scratch_probe.sh    (R1: -modfile as an argument, replace, go.work copy)
│   ├── scan_probe.sh          (R0: end-to-end scans, before and after)
│   ├── optin_probe.sh         (R4: Nix, Helm, cache warming)
│   ├── check.py               (T002, spec 1973's)
│   └── goldens.md             (T002 prediction, T0xx result)
└── tasks.md
```

### Source Code (repository root)

```text
waybill-cli/src/
├── scan_fs/package_db/golang/scratch.rs        GoScratch (new)
├── scan_fs/package_db/golang/mod_why.rs         build_go_command uses it
├── scan_fs/package_db/golang/go_mod_graph.rs    go mod graph uses it
├── scan_fs/package_db/golang/warm_cache.rs      go mod download uses it
├── scan_fs/package_db/cargo.rs                  --locked, LockfileStale
├── scan_fs/root_writes.rs                       fingerprint, C337 (new)
├── cli/scan_cmd.rs                              C337 wiring, debug check
.cargo/config.toml                               WAYBILL_CHECK_SCAN_ROOT_UNCHANGED
waybill-cli/tests/read_only_scan.rs             new suite
```

**Structure Decision**: two new modules (`golang/scratch.rs`, `scan_fs/root_writes.rs`) and one new integration suite, `read_only_scan.rs`. Its baselines are saved at the base commit under `tests/fixtures/read_only_scan/` (`WAYBILL_UPDATE_READ_ONLY_SCAN`). The suite runs with `go` and `cargo` when present, and prints a skip marker otherwise, as other toolchain suites do.

## Complexity Tracking

None.
