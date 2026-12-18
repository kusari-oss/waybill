# Contract: what a scan writes

## Guarantee

A default `waybill sbom scan` creates, changes or removes no file under the scan root, and none beside a `go.work` it uses above the root. Its outputs (`--output`, `--dump-catalogers`) are the only files it writes, wherever the operator puts them.

Caches outside the tree belong to the tools and are unaffected: `$GOMODCACHE`, `~/.cargo`, `~/.rustup`, the Nix store, `~/.gradle`.

## Subprocesses

| Subprocess | Run | How it is kept out of the tree |
|---|---|---|
| `go list all` (classifier preflight), `go mod why` | default, `go` on `PATH` | scratch `GOWORK` or `-modfile` |
| `go mod graph` | default, `go` on `PATH` | scratch `GOWORK` or `-modfile` |
| `go mod download` | `--warm-go-cache=per-workspace` | scratch `GOWORK` or `-modfile` |
| `cargo metadata --offline --locked` | default online, a `Cargo.lock` present | `--locked`; a stale lock is reported, not rewritten |
| `git rev-parse`, `remote`, `describe`, `ls-tree` | default | read-only (measured) |
| `nix` (project flake) | `--nix-eval`, `--nix-closure` | `--no-write-lock-file` (it wrote and `git add`ed `flake.lock`) |
| `helm template` | `--helm-render` | read-only (measured) |
| `./gradlew projects`, `dependencies` | `--gradle-resolve` | `--project-cache-dir <scratch>` keeps `.gradle/` out; build outputs it still writes (`buildSrc/build/`) are recorded |
| a plugin | `--plugin` | recorded (arbitrary code; spec 1959) |

## Document changes

- **C199** `waybill:cargo-activation-evidence` gains the value `absent-lockfile-stale`. It means `cargo metadata --locked` refused because `Cargo.lock` is out of date, so declared-optional dependencies classify as they do with no evidence.
- **C337** `waybill:scan-root-writes` (new, document scope, all three formats) lists the files under the scan root that a recorded writer created, changed or removed, and the writers that ran. It is absent when none ran or nothing changed.

Everything else is unchanged; in particular, the Go build-inclusion classifier's verdicts (C60–C62) are byte-identical.

## Debug builds only

With `WAYBILL_CHECK_SCAN_ROOT_UNCHANGED` set, `sbom scan` exits 4 and names each file when its scan root changed, apart from its outputs and C337's files. `.cargo/config.toml` sets it for everything cargo runs. Release builds never read it.
