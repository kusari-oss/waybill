# Contract: files a pinned submodule tracks

## Listing (git_submodule reader)

A gitlink is listed when its directory is the top of a checkout (`rev-parse --show-toplevel` equals it). The reader then runs, in that directory, through the hardened runner:

```
git ls-tree -r -z --name-only --full-tree <pinned commit>
```

- **Success:** each path, prefixed with the submodule's root-relative directory, joins the submodule's set. Gitlinks inside it appear as paths and belong to the nested submodule's own set.
- **Failure** (the pin's objects are not there, or any git error): no set for that submodule, and a DEBUG line. C222 is unchanged: its wire value lists every reason, so a new reason would change every C222.

The sets go into the internal document fact `TRACKED_DOC`.

## Containment (`pass:submodule-files`)

The pass runs after `pass:resolved-phase` and before `pass:ci-scope`.

**Candidates:** components with `parent_purl == None` that are a binary file (`?file-sha256=` purl), an archive (`BinaryRole::Archive`), or a file-tier component.

**The rule:** a candidate whose every source path (root-relative) is in some submodule's set is contained in each submodule whose set holds one of its paths. The first such submodule becomes `parent_purl`; each further one gets a copy (spec 1714's `contain_listed`). A nested submodule's files are in its set alone, because its parent's tree lists it as one gitlink entry, so the innermost submodule owns them without a rule of its own. Package components are never candidates.

**INFO line:** `submodule files contained` with `contained`, `copies` and `submodules_listed` (the submodules whose pinned tree was listed).

## Output

Native containment: CycloneDX nesting under the submodule's component, and SPDX 2.3 `CONTAINS` and SPDX 3 `contains` relationships. Reachability follows containment, so a contained binary carries no `unowned-binary`.
