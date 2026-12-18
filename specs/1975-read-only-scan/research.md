# Research: A scan does not write into the tree it scans

Measured 2026-12-17 on main `2b5f7874e` (debug build), Go 1.27.3, cargo 1.98.1, Nix and Helm from the host. Every probe is in `measurements/`. Each scanned tree is a tagged git repository, so writes under `.git` count too.

## R0. What a default scan writes today

`measurements/scan_probe.sh` scans each tree with main's binary and hashes every file before and after. The tools keep their real `RUSTUP_HOME`, `CARGO_HOME` and `GOMODCACHE`; with an empty `HOME`, rustup found no toolchain and Go saw an empty cache, which hid the cargo case in the probe's first run.

| Tree | Scan | Written |
|---|---|---|
| kubernetes `hack/tools/golangci-lint` (Go workspace) | online | `go.work.sum` |
| same | `--offline` | `go.work.sum` |
| same without `go.work` (single module) | online / `--offline` | nothing |
| same, one needed `go.sum` line removed | online | nothing; the preflight fails, classifier `skipped=unresolvable-packages` |
| same, one needed `go.sum` line removed | `--offline` | `go.sum` (the line is added back) |
| synthetic single module, `go.sum` missing lines | online / `--offline` | nothing (no module needs classifying, `preflight_invocations=0`) |
| untidy `go.mod` (import with no `require`) | `--offline` | nothing (same reason) |
| crate with a stale `Cargo.lock` (package version bumped after locking) | online | `Cargo.lock` |

**So:** there are three writers in default scans. `go.work.sum` (#2035) and `go.sum` come from the `go list all` preflight; under `--offline` the module-mode children run with `GOFLAGS=-mod=mod` (`mod_why.rs::apply_offline_env`), which lets Go update `go.sum`. `Cargo.lock` comes from `cargo metadata`. The latter two are #1303's `go.sum` and `Cargo.lock`. No `.git` file changed in any scan.

## R1. Keeping Go's writes out of the tree

**Decision:** every `go` child the scan starts runs against a scratch copy of the file Go would write beside, made per child and removed when it ends:
- **Workspace mode:** `GOWORK` points at a scratch copy of the `go.work` Go would use. Its `use` paths and local `replace` targets are made absolute. Any `go.work.sum` is copied in beside it, so sums already recorded stay available.
- **Module mode:** a `-modfile=<scratch>/go.mod` argument, with copies of `go.mod` and, when present, `go.sum`.

The `go.work` is found as Go finds it: `GOWORK` if set (`off` means module mode, a path names the file), otherwise the nearest `go.work` at or above the working directory. That search is not limited to the scan root, because Go's is not.

**Measured:**
- `measurements/writers_probe.sh`: with `GOWORK` pointing at a scratch copy, the kubernetes tree is byte-identical after `go list all`. `go.work.sum` is in the scratch directory, and the output is byte-identical to the in-tree run.
- `measurements/go_module_probe.sh`: with `GOFLAGS=-mod=mod`, in-tree `go list all` adds the missing `go.sum` lines. With `-modfile=<scratch>/go.mod` the tree is unchanged and the output is byte-identical, for `go list all`, `go mod why -m -vendor` and `go mod graph`.
- `measurements/go_scratch_probe.sh`:
  - `-modfile` works as a command-line argument for `go list`, `go mod why`, `go mod graph` and `go mod download`, with output identical and the tree unchanged;
  - a relative `replace` in `go.mod` still resolves (against the module directory, not the scratch copy);
  - a `go.work` with a relative `replace`, copied with absolute paths, gives the same output and keeps `go.work.sum` out of the tree.

**Why an argument, not `GOFLAGS`:** `GOFLAGS` is a space-separated list, so a scratch path containing a space would split. Offline module mode keeps its `GOFLAGS=-mod=mod`.

**Which children:** the `go list all` preflight and `go mod why` (`mod_why.rs::build_go_command`), `go mod graph` (`go_mod_graph.rs`), and `go mod download` (`warm_cache.rs`, opt-in; R4). `graph_resolver.rs`'s `go mod graph` call is in a test.

**Alternatives rejected:**
- `GOFLAGS=-mod=readonly`: the preflight then fails where today it succeeds, which changes the classifier's verdicts (FR-002).
- Copying the whole module or workspace: unnecessary, because Go reads sources from the real directories.
- `--no-go-mod-why` by default: it drops the classification.

**Found by the test-suite check (T011): `.git/index`.**
- **What happened:** on a freshly committed Go workspace, the classifier's `go` children rewrote `.git/index`. With VCS stamping on, Go runs `git status`, which refreshes a "racy" index, one whose files are as new as the index.
- **Measured** with a debug test that turned off one piece at a time, each variant run twice with the same result: the index changes with the classifier on, and not with `WAYBILL_NO_GO_MOD_WHY=1` or with `-buildvcs=false`.
- **Why R0 missed it:** R0's content probes hashed files, and racy-ness depends on timing, so they did not see it. The check compares length and modification time, and saw it.
- **Decision:** every `go` child also gets `-buildvcs=false`, appended to `GOFLAGS`. Go applies a `GOFLAGS` entry only to commands that accept it. The classifier's output stays byte-identical: the suite's baselines and classifier lines are unchanged.

## R2. Keeping cargo's writes out of the tree

**Decision:** `cargo metadata` runs with `--locked`. When it exits refusing to update the lock (exit 101; stderr "because --locked was passed"), the workspace takes the existing no-evidence path with a new reason, `NoEvidenceReason::LockfileStale`. That is recorded as C199 `waybill:cargo-activation-evidence` = `absent-lockfile-stale`. The scan runs `cargo metadata` only where a `Cargo.lock` exists (once per lockfile, online only), so a missing lock never reaches it.

**Measured** (`measurements/writers_probe.sh`, `scan_probe.sh`):
- **Stale lock:** `cargo metadata --offline` rewrites it, and a default online scan does too. With `--locked` it exits 101 and the tree is unchanged.
- **Up-to-date lock:** `--locked` succeeds and writes nothing.
- **No lock:** without `--locked`, one is created.

**Alternatives rejected:**
- Running against a scratch copy of the workspace: cargo needs every member's manifest and sources, so the whole workspace would have to be copied.
- Running and recording the write: rejected by clarification 2.

## R3. git

**Decision:** no change. The scan's `git` commands are `rev-parse HEAD`, `remote`, `remote get-url`, `describe --tags --exact-match HEAD`, `describe --tags --always` (no `--dirty`, which would refresh the index) and `ls-tree -r -z --full-tree HEAD` (spec 1530 chose `ls-tree` because it reads no index).

**Measured:** every tree in R0 is a git repository, and no file under `.git` changed in any scan (`scan_probe.sh`).

## R4. The opt-in subprocesses

`measurements/optin_probe.sh`:

| Flag | Tree | Written |
|---|---|---|
| `--nix-closure` | flake with no inputs and no `flake.lock` | nothing |
| `--helm-render` | minimal chart | nothing |
| `--warm-go-cache=per-workspace` | single module, a `go.sum` line missing | nothing |
| `--warm-go-cache=per-workspace --no-go-mod-why` | kubernetes Go workspace | `go.work.sum` |

**Decision:**
- **`go mod download`** (cache warming) is a Go child, so R1's scratch applies; it is prevented, not recorded. Its write is not needed for its job. Attributing the `go.work.sum` to `go mod download` rather than `go mod graph` is inference: `go mod graph` wrote nothing on this tree by hand.
- **Nix** (T003, `measurements/optin.md`): a flake with an input and no lock, or a stale lock, makes the `--nix-closure` scan write `flake.lock`. Nix also `git add`s a lock it creates, changing `.git/index`. The calls on the project flake get `--no-write-lock-file`, so Nix locks in memory and writes nothing.
- **Gradle** (T003, `measurements/gradle_probe.sh` in a `gradle:8.10.2-jdk17` container):
  - **What it writes:** `projects` and `dependencies` create `.gradle/` in the tree. `--project-cache-dir <scratch>` keeps that out for Groovy and Kotlin DSL projects.
  - **What it still writes:** a `buildSrc/` project still writes `buildSrc/build/`, its build output.
  - **So:** both commands run with `--project-cache-dir`, and Gradle stays a recorded writer (R5) for what remains.
- **A plugin** is arbitrary code run with the operator's permissions (spec 1959). It cannot be prevented, so it is documented and recorded (R5).

## R5. Recording what an opt-in writes

**Decision:** when the scan runs an opt-in that may write into the tree (a plugin; Gradle if R4 leaves it writing), the scan fingerprints the scan root before the first such subprocess and after the last one. Any difference is recorded as a document-scope fact, new row C337 `waybill:scan-root-writes`: `{"files": [{"path": "<root-relative>", "change": "created|changed|removed"}], "by": ["plugin:<id>", "gradle"]}`. It is absent when nothing changed, and never written when no such opt-in ran.

**Fingerprint:** root-relative path, file type, length and modification time in nanoseconds, per regular file, directory and symlink. Symlinks are not followed.

**Why a fingerprint, not hashes:** a write that keeps the length and the nanosecond modification time is not a realistic case. Hashing every file would cost a read of the whole tree.

**Why per opt-in run and not always:** clarification 2 chose prevention for the default scan; runtime detection is there only for what cannot be prevented.

## R6. The test-suite check

**Decision:** the check lives in the binary, in debug builds only, enabled by `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED=1` (a release build ignores it, as it ignores `WAYBILL_PLACEHOLDER_VERSION`). `.cargo/config.toml`'s `[env]` sets it for everything cargo runs, as spec 1962 did for `WAYBILL_IDENTITY_CACHE_DIR`.
- `sbom scan` fingerprints the scan root (R5's fingerprint) before any reader runs, and again after its outputs are written.
- The scan's own output paths (`--output`, `--dump-catalogers`) are excluded, and so are the files C337 records.
- Any other difference ends the scan with exit status 4 and an error naming each file.
- **Why in the binary:** the suite has 485 integration binaries, most of which start `waybill` through their own helper. A check in each helper would miss new ones; one check in the binary covers every test that scans.
- **Coverage gaps, measured at implement:** tests that clear or override the environment for the child (`env_clear`, an explicit `env_remove`). Their number is counted.
- **Cost:** measured at implement as the gate's suite time with and without the variable, median of 3 (SC-005).
- **Control:** a fake `go` on `PATH` that writes a file into its working directory makes a default scan with Go classification fail the check, naming the file.

## R7. Predictions

- **Committed documents:**
  - **Go:** the Go children's outputs are unchanged (R1), so the classifier's verdicts and every document stay as they are.
  - **cargo:** the test suites scan mostly with `--offline`, which skips `cargo metadata`. No committed online scan of a stale `Cargo.lock` is known; T002 checks this by search.
  - **C337:** only plugin tests run a plugin. Spec 1959's plugins write their document to stdout; one that writes into the tree would gain C337, and T002 lists them.
- **Corpus goldens:** the Go corpus targets are scanned with the harness's settings. Outputs are unchanged by R1, and a target whose scan wrote a file before will no longer do so. Predicted: no golden changes.
