# Contract: a file a test names is test payload (FR-001 to FR-005, FR-007)

## Binary tier: what a binary names

For every binary the tier scans (ELF, Mach-O, PE; not device code, static libraries or archives), from `BinaryScan::string_region`:

```text
names(region, tree_names) -> BTreeMap<String, Strength>
  for each NUL-delimited chunk that is UTF-8:
    W  if chunk ∈ tree_names
    P  if chunk has no whitespace, contains '/', and its last segment ∈ tree_names
  a name found both ways keeps W
```

- `tree_names`: the base names of every regular file `discover_binaries`' walk visits, minus claimed files, collected in that walk.
- A binary names itself: such a name is dropped.

When `names` is non-empty, the binary's file-level component carries two internal annotations. Both are in `is_internal_emission_key`, so neither is ever emitted:
- **`waybill:names-files`:** a JSON object `{name: "W"|"P"}`, with sorted keys.
- **`waybill:compiled-source-dirs`:** a JSON array of the directory segments of the binary's compiled, non-toolchain source paths (spec 1534's extraction, same region), sorted and de-duplicated. It is an empty array when there are none.

## Test-scope pass: who is named

**Index.** Every component the pass may scope (`Kind::BinaryFile` or `Kind::FileTier`, no scope yet, not truncated, not OS-owned) is indexed by the base name of each root-relative source path.

**`reaches(namer, target_path)`** holds when some name of `namer` equals `target_path`'s base name, and either:
- **same directory:** `parent(target_path)` equals `parent(p)` for some source path `p` of `namer`, and its last segment ∉ `LAYOUT`; or
- **source segment:** a segment of `parent(target_path)` is in `namer`'s compiled-source dirs, and that segment ∉ `LAYOUT ∪ BUILD_TREE`.

```text
LAYOUT     = {bin, sbin, lib, lib32, lib64, libexec, include, share, etc, var}
BUILD_TREE = {src, build, test, tests}
```

A component is **reached** when both hold:
- **All paths:** every one of its source paths is reached by some namer (spec 1533's all-paths rule).
- **All copies:** every other component sharing its PURL is reached too. Copies contained in different packages stay separate components with one PURL (the deduplicator keys on the container), and SPDX holds them as one package. This is spec 1705's rule for nested scope. On the SDK no reached PURL has another copy (research R8).

## Runtime evidence (FR-004)

A target is **held** when either:
- a component that stays runtime reaches it under the same relation (R3); or
- a relationship of the `DependsOn` family runs to it from a component that stays runtime.

A held target is never scoped. When FR-001 would otherwise have reached it, it is recorded in C226 `kept-runtime` with the evidence.

## Closure (FR-005)

```text
closure(namers0, scope, rule):
  blocked = {}
  loop
    S = every target reachable from namers0 through names, never entering a
        blocked target; a target in S that carries names is a namer too
        (the all-paths and all-copies rules apply to entry into S)
    R = components that stay runtime: no non-runtime scope, and not in S
    H = targets in S that a member of R reaches, or depends on
    if H is empty: stop
    blocked += H          (recorded in kept-runtime with the evidence)
  scope every member of S with (scope, rule)
```

**Why runtime evidence comes only from outside `S`.** A helper cycle (A names B, B names A) must not hold itself. Checking evidence round by round would see B as runtime when A is first reached, and stop with nothing scoped (found while writing the test trees, T003).

**Termination.** `blocked` only grows and `S` only shrinks, so the loop ends. A cycle with a member that stays runtime outside `S` is held whole: that member holds the file it names, which then holds the next.

When two namers of different scopes reach one target in a single closure, it takes Test.

## Order inside `test_scope::apply`

1. Existing per-component rules (unchanged).
2. `closure(namers = components with scope Test, Test, NamedByTest)`.
3. FR-006 (`contracts/example-directories.md`).
4. `closure(namers = components FR-006 scoped, Development, NamedByExample)`.

## Not named (FR-007)

These are the components that stay runtime and whose every source path's directory holds a component step 2 or 4 scoped. Their root-relative first source paths, sorted, go into C226 `not-named`.

## Diagnostics (SC-005)

One DEBUG event per decision, target `waybill::test_scope::naming`:
- `scoped`: `{path, by, arm, rule}`;
- `held`: `{path, by, evidence}`, where `evidence` is `name` or `dependent`;
- `not-named`: `{path}`.

Paths are root-relative. `arm` is `same-directory` or `source-segment:<segment>`. These events are how a run is checked against `predict_reach.py`, file by file.

## Never

- **Not from debug sections, scripts or raw bytes:** names come only from the string region (FR-011).
- **Never a removal:** no scope is removed or replaced. The pass only gives a scope to a component that has none.
- **Never a record:** installed-library records are never targets.
