# The opt-in subprocesses (T003)

Measured 2026-12-17 at main's source (branch at `948e5b5ca`), with the debug build of main `2b5f7874e`.

## Nix (`optin_probe.sh`; Determinate Nix 3.20.0, Nix 2.34.6)

| Flake | `--nix-closure` scan writes |
|---|---|
| no inputs, no `flake.lock` | nothing |
| one input (an absolute `path:` outside the tree), no `flake.lock` | `flake.lock` (created), plus `.git/index` and a new git object: Nix `git add`s the lock it creates |
| the same with a stale lock (a second input added after locking) | `flake.lock` (rewritten) and `.git/index` |

**Decision:** the calls that evaluate the project's flake get `--no-write-lock-file`; Nix then locks in memory. Measured after the change in T018.

## Gradle (`gradle_probe.sh`, `gradle:8.10.2-jdk17` in Docker, no Java on the dev host)

The scan's two commands, run by hand: `gradle projects --no-daemon --quiet`, and `gradle dependencies --configuration runtimeClasspath --no-daemon --quiet`. These are the arguments `gradle/subprocess.rs` builds; the wrapper falls back to `gradle` on `PATH`.

| Project | Created under the tree | With `--project-cache-dir <outside>` |
|---|---|---|
| Groovy DSL, one Java class | `.gradle/` | nothing |
| Kotlin DSL | `.gradle/` | nothing |
| with `buildSrc/` | `.gradle/`, `buildSrc/.gradle/`, `buildSrc/build/` | `buildSrc/build/` |

**Decision:**
- **Both commands** get `--project-cache-dir <scratch>`, which keeps `.gradle/` out of the tree for every project measured.
- **Build outputs:** `buildSrc` (and, by inference, any included build) still writes its build outputs. A cache directory cannot move them, so Gradle stays a recorded writer: C337 lists what it created.

## Others (`optin_probe.sh`, from the plan)

- `--helm-render` on a minimal chart: nothing.
- `--warm-go-cache=per-workspace`: `go.work.sum` in a workspace. Covered by the Go scratch (US1), since `go mod download` is a Go child.
- A plugin: arbitrary code (spec 1959), so it is a recorded writer.
