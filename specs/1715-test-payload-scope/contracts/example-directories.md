# Contract: samples and examples in an installed tree (FR-006)

**Applies when** `inputs.installed_tree.path_rules()` holds: an image, or a recognised installed tree (spec 1533 FR-015).

**Targets.** `Kind::BinaryFile` or `Kind::FileTier` components with no scope after step 2 of `contracts/naming-rule.md`, not truncated, not OS-owned. Installed-library records are never targets (research R7: fourteen of them list a sample's `CMakeLists.txt` as search evidence).

**Rule.** A target is a candidate when every root-relative source path has a parent directory segment `s` such that either:
- `s.to_ascii_lowercase()` ∈ `cmake::projects::EXAMPLE_DIRS` (`example`, `examples`, `sample`, `samples`, `benchmark`, `benchmarks`, `bench`, `doc`, `docs`, `documentation`); or
- `s.to_ascii_lowercase()` ends with `-samples` or `-examples`.

**All copies.** A candidate whose PURL is shared with a component that is not a candidate is not scoped (spec 1705's rule; `contracts/naming-rule.md`).

**Runtime evidence (FR-004).** A candidate is held, and recorded in C226 `kept-runtime`, when a component that stays runtime and is not a candidate reaches it under `contracts/naming-rule.md`'s relation, or depends on it.

**Result.** Every other candidate gets `LifecycleScope::Development` and C62 `installed-example-directory`.

**Not applied:**
- to a tree whose path rules do not hold (source trees: spec 1618 covers those);
- to a component any earlier rule scoped.
