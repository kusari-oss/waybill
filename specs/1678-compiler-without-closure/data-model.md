# Data Model: The project's GHC without the closure

All state is in-process for one scan, except the Stack snapshot cache (R6).

## ProjectCompiler (new, `haskell_packages/project_compiler.rs`)

| Field | Type | Notes |
|---|---|---|
| `release` | `GhcRelease` (existing) | `X.Y.Z`. `bootstrap` is always `false` off the closure. |
| `source` | `CompilerSource` | Where it was established. |
| `system` | `String` | Selects platform rows: the eval system, or the host double for Stack (R7). |
| `evidence` | `Option<PathBuf>` | The `stack.yaml`, custom snapshot file or lock that named it, relative to the scan root. `None` for eval. |

Invariant: constructed only from a parsed `GhcRelease`, never from a series or a set name (FR-002, FR-006).

## CompilerSource (closed enum; C219 `source`)

`NixEval`, `StackSnapshot`, `StackCompilerKey`, `StackCompilerResolver`. `as_str()` gives `nix-eval`, `stack-snapshot`, `stack-compiler-key`, `stack-compiler-resolver`. There is no `Closure` variant: closure documents keep `ClosureCompilers` and its unchanged C219 (R2, R9).

## NoCompilerReason (closed enum; C219 `reason`)

| Value | Source | When |
|---|---|---|
| `not-requested` | eval | The nixpkgs-Haskell pass ran without `--nix-eval`. |
| `offline` | eval / stack | `--offline`; for Stack, also no cached snapshot. |
| `evaluation-failed` | eval | The tier degraded, or `ghc.version` failed to evaluate. |
| `package-set-unavailable` | eval | `--nix-eval` was requested and the pinned package set could not be obtained, so the pass stopped before evaluating. This is the tier's own C181 value (added at T041). |
| `package-set-not-named` | eval | The flake text names neither `haskellPackages` nor `haskell.packages.<name>`. |
| `package-set-not-literal` | eval | `haskell.packages.${…}`. |
| `several-package-sets` | eval | More than one literal set. |
| `non-stock-package-set` | eval | The pinned nixpkgs has no such set (FR-006); `sets` names it. |
| `release-unparseable` | eval / stack | The compiler string is not `X.Y.Z` (`9.10`, `9.13.20250101.1`). `ghcHEAD`'s `9.13.20250101` has three parts, so it parses as a release and is reported `absent-from-table` (implementation finding, T008). |
| `snapshot-unreachable` | stack | Non-https, HTTP error, timeout, or body over the cap. |
| `snapshot-sha256-mismatch` | stack | The digest or size differs from the lock's. |
| `snapshot-names-no-compiler` | stack | A verified snapshot with neither `resolver.compiler` nor `compiler`. |

A release established but **absent from the table** is not a reason: `compilers` says `absent-from-table` (the existing C219 meaning). Several established releases are not a reason either: C219 lists them in `projects` (contracts/c219-project-compiler.md).

## EvaluatedSet (change, `nix/eval/result.rs`)

`Evaluator::evaluate_versions` returns `{ versions: BTreeMap<String, Option<String>>, compiler: Option<SetCompiler> }`.

`SetCompiler` is one of:
- `Version(String)`;
- `Absent { set: String }` (FR-006);
- `Failed`.

`compiler` is `None` when no set was queried (`package-set-not-named`, `-not-literal`, `several-`). `EvaluationOutcome` carries it through to `enrich`.

## PackageSetRef (new, textual; `mod.rs`)

What `flake.nix` names, read beside `candidate_series`. One of `HaskellPackages`, `Named(String)`, `NotLiteral`, `Several(Vec<String>)`, `None`. A `Named` value passes `is_safe_attribute_name` before it reaches the expression.

## StackSnapshot (change, `haskell.rs`)

Gains `url: Option<String>` and `size: Option<u64>` from `completed`. Before, it held only `id`, `sha256`, `source`. `sha256` becomes `Option<ContentHash>` at the pass boundary (Principle IV); the reader keeps the raw string for the existing PURL version slot (spec 1663, unchanged).

## StackProject (new, `haskell/stack_compiler.rs`)

| Field | Notes |
|---|---|
| `stack_yaml` | The governing `stack.yaml` (R5; never `stack-*.yaml`). |
| `lock` | The `stack.yaml.lock` beside it. Without one there is no project (out of scope). |
| `compiler_key` | `compiler:` from `stack.yaml`. |
| `resolver` | `resolver:` or `snapshot:`: a compiler-only name, a local file, or a remote name. |
| `governed_dirs` | `lock_governed_dirs` (spec 1668). |
| `outcome` | `Result<ProjectCompiler, NoCompilerReason>` |

## State transitions per boot-library component (off-closure)

```
versionless (reader: C151 stack/cabal text)
  ├─ governed by a Stack project with Ok(compiler) & release in table & library in release
  │     → version = table; C218 = ghc-X.Y.Z; tier = source; C151/C170/C171 removed
  ├─ governed by a Stack project with Err(reason) or release absent from table
  │     → C170 compiler-supplied; C151 = "supplied by the GHC the Stack snapshot names; …"
  └─ not Stack-versioned → enrich (if flake.lock):
        ├─ eval Ok(compiler) in table & library in release → as the first branch
        ├─ library not in the release's set → classified like any package (FR-003)
        └─ otherwise → C170 compiler-supplied (+ C171 when candidates > 1), as today
```

Under `--nix-closure`: unchanged, `design` → `build` by `retier`.
