# Data model

## TheRock manifest (input)

`{the_rock_commit, github_job, github_run_id, rocm_package_version, rocm_version, submodules: [{submodule_name, submodule_path, submodule_url, pin_sha, patches}], flags}`.

## Submodule component

- **PURL:** the git-submodule reader's forge PURL for `submodule_url` at `pin_sha` (e.g. `pkg:github/rocm/rocm-libraries@<sha>`).
- **Annotations:** the path (`submodule_path`), the patches (`patches`, with their count), and the derivation `therock-manifest`.
- **Merged into a record** when the binaries attributed to the submodule all belong to that one record (research R3). The record keeps its PURL and version and gains the source: repository and pin, recorded through the native field research R4 picks.
- **Spanning several records** (a monorepo): it stays its own component, and each record whose binaries lie under its path gains its repository and pin as its source.

## TheRock component

`pkg:github/rocm/therock@<the_rock_commit>`, carrying the release (`rocm_package_version`) as a property. It is not necessarily the document's root.

## Attribution of a binary

A binary whose embedded source paths lie under a submodule's path is attributed to that submodule's component, through spec 1534's existing attribution (C225 `attributed`).

## File → package edge

`DependsOn(file component → package)` for each package that attributes the file, when they all state one version; otherwise no edge, counted in C225 `file-package-edges.ambiguous`. Every existing edge stays.

## Bundled join or candidate

- **Joined:** the bundled tree takes the record's version and records the evidence.
- **Candidate:** the tree stays versionless and records `{candidate: <record PURL>, reason: <why not joined>}`.

## Inherited scope

A nested component with no scope of its own takes its nearest scoped container's scope and lifecycle scope, with C62 derivation `inherited`.

## Release

`rocm_package_version` goes in a property of the TheRock component (`waybill:therock-release`), never in a version field (Clarification 3).
