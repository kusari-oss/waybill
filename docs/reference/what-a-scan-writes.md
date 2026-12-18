# What a scan writes

A default `waybill sbom scan` creates, changes or removes no file under the tree it scans (spec 1975, #2035). That includes files under `.git`, and files beside a `go.work` the scan uses from above the scan root. Its only writes are its outputs (`--output`, `--output-dir`, `--dump-catalogers`), wherever you put them.

The tools waybill starts keep their own caches outside the tree, and those are unaffected: `$GOMODCACHE`, `~/.cargo`, `~/.rustup`, the Nix store, `~/.gradle`.

## The subprocesses, and how each is kept out of the tree

| Subprocess | When it runs | What it would write | How it is kept out |
|---|---|---|---|
| `go list all` (the build-inclusion classifier's preflight), `go mod why` | by default, with `go` on `PATH` | `go.work.sum` in a workspace; `go.sum` in a module under `--offline`; a "racy" `.git/index`, through Go's VCS stamping | A scratch copy of the `go.work` (named by `GOWORK`) or of `go.mod` and `go.sum` (named by `-modfile`), outside the tree. `-buildvcs=false`. The output is unchanged. |
| `go mod graph` | by default, with `go` on `PATH` | as above | as above |
| `go mod download` | `--warm-go-cache=per-workspace` | `go.work.sum` in a workspace | as above |
| `cargo metadata --offline` | by default when online, once per `Cargo.lock` | a rewritten `Cargo.lock`, when it is out of date with its manifests | `--locked`: cargo refuses instead. The scan records `waybill:cargo-activation-evidence` = `absent-lockfile-stale`, and the declared-optional dependencies classify as they do with no evidence. |
| `git rev-parse`, `remote`, `describe`, `ls-tree` | by default | nothing (measured) | none needed |
| `nix` on the project's flake | `--nix-closure`, `--nix-eval` | `flake.lock` when the flake has an input and no lock, or a stale one; Nix also `git add`s a lock it creates | `--no-write-lock-file`: Nix locks in memory |
| `helm template` | `--helm-render` | nothing (measured) | none needed |
| `./gradlew projects`, `dependencies` | `--gradle-resolve` | `.gradle/`; for a project with `buildSrc/`, `buildSrc/build/` | `--project-cache-dir` keeps `.gradle/` out. Build outputs are recorded (below). |
| a plugin | `--plugin` (read [Trust](cataloger-documents.md#trust) first) | anything: it is arbitrary code | recorded (below) |

When a scratch copy cannot be made, for example because the temporary directory is not writable, the subprocess is not run, and the document says so:
- the classifier records `waybill:go-mod-why-reason` = `scratch-unavailable`;
- cache warming records a `scratch-unavailable` failure in `waybill:go-cache-warming-failed`;
- Gradle records `scratch-unavailable` in `waybill:gradle-fallback-reason`;
- `go mod graph` falls through the resolver ladder.

A subprocess is never run in the tree as a fallback.

## What cannot be kept out is recorded

A plugin, and Gradle's build outputs, can write under the scan root. When the scan runs one, it compares the scan root before the first such writer and after the last subprocess. Whatever changed is recorded in `waybill:scan-root-writes` (C337), in all three formats, with the writers that ran:

```json
{"files": [{"path": "buildSrc/build", "change": "created"}], "by": ["gradle"]}
```

The record is absent when nothing changed.

## How it is tested

In a debug build, `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED`, set to a non-empty value, makes `sbom scan` take a fingerprint of the scan root before anything runs, and another just before the outputs are written. The fingerprint holds each file's kind, length and modification time. If anything changed that C337 does not record, the scan exits 4 and names each file. `.cargo/config.toml` sets the variable for everything cargo runs, so every scan in the test suite checks it. To turn the check off for a run, set the variable to an empty value; cargo does not override a variable that is already set. Release builds never read the variable.
