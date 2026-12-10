# Contract: a test framework's library shipped for the tests beside it (FR-001 to FR-010)

## Where

A step inside `test_scope::apply`, after spec 1715's step 2 (`named-by-test`) and before step 3 (installed examples). `inherit_nested_scope` runs after `apply`, unchanged.

## Candidates

A component is a candidate when every condition below holds:
- **A library carrying runner evidence:** a binary file component (`Kind::BinaryFile`) carrying `binary::test_runner::EVIDENCE_KEY`, whose `binary_role` is not `Application`, as spec 1706 counts a library.
- **Unscoped:** `lifecycle_scope` is `None`.
- **Eligible:** `naming::Index::is_target`, meaning every path is root-relative, the component is not truncated and it is not OS-owned (spec 1533 FR-013).
- **Unowned:** `parent_purl` is `None`. Spec 1714 contains a binary in each record that attributes it and each component that lists it (C227), and spec 1536 in each pip `RECORD` that owns it.
- **Beside a test:** for every root-relative path `p`, the directory `parent(p)` holds a test-scoped program: a binary file component with `binary_role == Application` and `lifecycle_scope == Test`.

`libgtest_main`, which supplies `main`, is a candidate on the same terms (FR-003).

## Runtime evidence

`naming::Index::hold_fixpoint(components, candidates)` is spec 1715's function, unchanged. A candidate is held when a component that:
- is outside the candidates, and
- has no non-runtime scope,

names it under spec 1715's relation, or depends on it through `DependsOn` or `OptionalDependsOn`. A held candidate is then evidence against the rest. Components sharing a PURL are kept or held together.

## Result

Every candidate that is not held gets `LifecycleScope::Test` and C62 `test-framework-library`. A held candidate stays runtime and is added to C226's `kept-runtime` (spec 1715) with its evidence.

## Diagnostics (FR-009)

One DEBUG event per library component that carries runner evidence and has no scope, under target `waybill::test_scope::framework_library`:

```text
path=<root-relative first path> framework=<name,…> beside_test=<true|false>
owner=<parent PURL|os|none> held_by=<path or PURL|-> decision=<scoped|held|not-beside|owned|os-owned|not-eligible>
```

## Never

- **Never from a name:** a file's name, or the name of its directory, never decides (FR-010). "Beside" means a program's test scope.
- **Never a program:** programs are spec 1706's.
- **Never a removal:** no existing scope is removed or replaced.
