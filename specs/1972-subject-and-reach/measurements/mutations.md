# Mutations on the decision points (T037)

`mutations.py` breaks one decision point at a time, runs the tests named for it (`--lib --bins --test subject_and_reach`), and restores the file by plain copy. Run on the branch at `15bf155a8`, after the PR opened.

| Id | Decision point | Result |
|---|---|---|
| m01 | scan-target rules only in a directory scan | killed (1 of 2) |
| m02 | target-name rule | killed (2 of 2) |
| m03 | `<root>/target/` only (not a nested project's) | killed (3 of 4) |
| m04 | a second match stays a component | killed (2 of 2) |
| m05 | `target_ref_for` names a JAR subject by package URL | killed (2 of 25) |
| m06 | CycloneDX `metadata.component.bom-ref` is the package URL | killed (2 of 25) |
| m07 | SPDX 2.3 describes the coordinate's package | killed (1 of 1) |
| m08 | SPDX 3 root is the coordinate's package | killed (1 of 1) |
| m09 | an image keeps the flat attach | killed (1 of 1) |
| m10 | a scan with no main module keeps it | killed (2 of 2) |
| m11 | a named root reaches its retained main modules | killed (1 of 14) |
| m12 | an unnamed root reaches every main module | killed (1 of 1) |
| m13 | installed packages are reached with the gate closed | killed (1 of 1) |
| m14 | a reachable component loses a reader's reason | killed (1 of 1) |
| m15 | `// indirect` → `unresolved-indirect-require` | killed (2 of 2) |
| m16 | a lock-referenced flake node → `reachable-only-through-unemitted-package` | killed (2 of 2) |
| m17 | a Pants entry with a reached resolve → `unreferenced-lock-node` | killed (1 of 1) |
| m18 | a stray lockfile entry → `foreign-build-system` | killed (2 of 2) |
| m19 | the Go reader marks `// indirect` requirements | killed (1 of 1) |
| m20 | the flake reader marks referenced nodes | killed (2 of 2) |
| m21 | Erlang projects name OTP placeholders by package URL | killed (1 of 1) |
| m22 | Poetry-legacy projects depend on `[tool.poetry]` | killed (1 of 1) |

22 of 22 killed. The working tree was clean afterwards.
