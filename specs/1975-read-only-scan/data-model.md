# Data model: A scan does not write into the tree it scans

## GoScratch (`golang/scratch.rs`)

One scratch copy, for one `go` child.

| Field | Meaning |
|---|---|
| `dir` | a subdirectory of the per-scan scratch directory (`<temp>/waybill-scratch-<pid>-<nonce>/`); removed when the child finishes. The whole per-scan directory is removed by a guard in `scan_cmd::execute` when the scan ends, so a child still running after its timeout leaves nothing behind |
| `mode: Workspace { go_work } \| Module { mod_file }` | which file the child is pointed at |

- **Workspace:** `<dir>/go.work`, the `go.work` Go would use, with its local `use` paths and `replace` targets made absolute, plus `<dir>/go.work.sum` when the original had one. The child gets `GOWORK=<dir>/go.work`.
- **Module:** `<dir>/go.mod` (and `<dir>/go.sum` when present). The child gets `-modfile=<dir>/go.mod`, an argument after the subcommand.
- **Which go.work:** `GOWORK=off` → module mode; `GOWORK=<path>` → that file; otherwise the nearest `go.work` at or above the child's working directory (Go's own search, not limited to the scan root).
- **Invariant:** a `go` child is never started without a `GoScratch`. If one cannot be prepared, the child is skipped. The classifier records a new `SkipReason::ScratchUnavailable` (`scratch-unavailable`, in `waybill:go-mod-why-reason`); `go mod graph` falls through the resolver ladder; cache warming records a failure class.

## NoEvidenceReason::LockfileStale (`cargo.rs`)

A new variant of the existing enum (C199 `waybill:cargo-activation-evidence`):

| Variant | C199 value | When |
|---|---|---|
| `NoManifest` | `absent-no-manifest` | unchanged |
| `Offline` | `absent-offline` | unchanged |
| `CargoMetadataFailed` | `absent-cargo-metadata-failed` | unchanged |
| `LockfileStale` | `absent-lockfile-stale` | new: `cargo metadata --locked` refused because `Cargo.lock` needs updating |

## ScanRootFingerprint (`scan_fs/root_writes.rs`)

`BTreeMap<String, Entry>`, keyed by root-relative path with `/` separators.

| Field | Meaning |
|---|---|
| `kind` | file, directory, symlink |
| `len` | size in bytes (files) |
| `mtime_ns` | modification time, nanoseconds since the epoch |

- **The walk:** a stat walk of the scan root that does not follow symlinks. An unreadable entry is listed with the error kind instead of failing.
- **`diff(before, after) -> Vec<RootChange { path, change: Created | Changed | Removed }>`:** sorted by path.

## ScanRootWrites (C337 `waybill:scan-root-writes`, document scope)

```json
{"files": [{"path": "build/x", "change": "created"}], "by": ["plugin:acme", "gradle"]}
```

- **When:** only when a recorded writer ran (a plugin; Gradle if research R4 leaves it writing) and the diff is non-empty.
- **`by`:** the recorded writers that ran, sorted (`plugin:<cataloger id>`, `gradle`).
- **Values:** root-relative paths, so no host path appears.
- **Merging:** within a scan only; archive members are never scanned with plugins.

## The debug check

| Item | Value |
|---|---|
| variable | `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED` (any value; read only in debug builds) |
| set by | `.cargo/config.toml` `[env]` |
| compared | the fingerprint at the start of `sbom scan` and after its outputs are written |
| excluded | the scan's own output paths (`--output`, `--dump-catalogers` directory) and C337's files |
| on difference | `error: the scan changed files under the scan root: <path> (<change>), …`, exit status 4 (`EXIT_SCAN_ROOT_CHANGED`) |
