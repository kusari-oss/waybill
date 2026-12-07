# Flags that turn catalogers on or off (FR-003)

Measured at `8c850bf8`. `sbom scan` has 118 flags. The ones below change which catalogers run or what one does; the rest are output, enrichment, signing, identity and target options.

## Predictions (written before checking)

| Flag | Prediction |
|---|---|
| `--no-binary-scan=go` | selection: `go_binary` not registered |
| `--no-binary-scan=all` | selection: `go_binary` and `binary` not registered |
| `--no-binary-scan=elf`, `=symbols` | feature inside `binary` (**failed: these modes do not exist**; see below) |
| `--no-package-db` | selection: the 40 package readers and `binary` do not run; `file` and `nix_closure` still do |
| `--file-inventory=off` | `file` is registered and emits nothing (a feature of the cataloger, so the cataloger "runs") |
| `--nix-closure` absent | `nix_closure` is registered and does nothing (inert) |
| `--tier` | a filter on the finished component set, not a selection |
| `--project-discovery` | a filter on the finished set |
| `--include-legacy-rpmdb` | no effect (spec 1697) |
| `--include-test-binaries`, `--fingerprints-*` | features inside `binary` |
| `--include-declared-deps`, `--include-vendored` | features inside readers |
| `--cmake-build-tree`, `--cmake-third-party-recursive` | features inside `cmake` |
| `--gradle-resolve` (and its four companions) | feature inside `gradle` |
| `--helm-render` | feature inside `helm` |
| `--no-go-mod-why`, `--no-go-proxy-fetch`, `--warm-go-cache*` | features inside `golang` |
| `--nix-eval`, `--no-nixpkgs-haskell*`, `--no-hackage-lookup` | passes after the readers, not catalogers |
| `--exclude-path` | the walker, for every cataloger |
| `--sbom-source` | chooses whether to scan at all (a registry SBOM instead), not a selection |

## Results

Every prediction held but one. **`--no-binary-scan` has two modes, `go` and `all`** (`BinaryScanMode`, `scan_cmd.rs:135`; `--help`); `elf` and `symbols` are refused by clap. The spec's input and #1484 assumed four. Both real modes are selections of catalogers, so there is no `--no-binary-scan` sub-feature to keep apart. Checked in the code, plus one scan:

- **`--file-inventory=off`**: `FileTierCataloger` is registered and returns at its first line (`file_tier/mod.rs:439`). Inert, not unregistered.
- **`--nix-closure` absent**: `ClosureCataloger` is registered and `admission(requested = false)` returns no read (`closure/mod.rs:903`). Inert.
- **`--no-package-db`**: the whole `if read_package_db` block is skipped (`scan_fs/mod.rs:682`), so neither the 40 readers nor `binary` run. On the multi-ecosystem tree (probe build, attribution log), only `file` emitted (one component). The document claims graph completeness **`complete`** with no package and no record of why. This was found in spec 1699 and is left unchanged here: it is not a selection, and recording it is a separate change.

**Selections of catalogers:** `--no-binary-scan=go`, `=all`, `--no-package-db`.
**Inert catalogers switched by a flag:** `file` (`--file-inventory`), `nix_closure` (`--nix-closure`).
**Everything else listed is a feature inside one cataloger, a pass, or a filter.**

## Consequences for the default set (spec FR-006a)

The default set is every cataloger minus:
- `go_binary` under `--no-binary-scan=go` or `all`, and `binary` under `all`;
- the 40 readers and `binary` under `--no-package-db`;
- `file` under `--file-inventory=off`;
- `nix_closure` without `--nix-closure`.

**Every cataloger that no flag keeps out is in the default set.** So in this part nothing can be *added* beyond it. `added` (clarification Q5) is computed and emitted only when non-empty, which in this part is never. It becomes meaningful with per-target defaults (the second part). `+term` is still useful after a `-` term (`-ecosystem:maven,+gradle`).

## Contradictions (research R7, final)

| Term | Flag | Result |
|---|---|---|
| `go_binary` by identifier (bare or `+`) | `--no-binary-scan=go` or `all` | refused |
| `binary` by identifier | `--no-binary-scan=all` or `--no-package-db` | refused |
| any of the 40 readers by identifier | `--no-package-db` | refused |
| `file` by identifier | `--file-inventory=off` | refused: a selection cannot choose a mode |
| `nix_closure` by identifier | `--nix-closure` absent | refused: a selection cannot supply the attribute and policy options |
| any `-` term | any | never a contradiction |
| a **tag** term | any | **expands over the catalogers no flag keeps out**. A tag is a filter, not a name, so it cannot contradict a flag. A tag whose expansion is empty under the flags is accepted if the listing shows it (it exists), and selects nothing from it. |
