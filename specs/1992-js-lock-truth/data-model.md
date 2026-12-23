# Data model: JavaScript lockfile truth

Internal types only; the wire changes are in [contracts/wire.md](contracts/wire.md).

## ProjectRole (`npm/workspace_members.rs`, new)

What a project directory with a `package.json` is, decided after pass 1 (R3).

| Variant | Meaning | Tier C behaviour |
|---|---|---|
| `Locked` | pass 1 read a lockfile or `node_modules/` for it | Tier C not run |
| `Member { root }` | no lockfile of its own; `root`'s lockfile or `workspaces` patterns declare it (R2) | resolves against `root`'s entries only; unresolved names go to C115 |
| `Standalone` | neither | its declarations become design-tier components |

**Rules:**
- A project is `Member` of at most one root: the nearest enclosing `Locked` project that declares it. When several declare it, the nearest wins, and that is unit-tested.
- The role depends only on the file tree, never on the read order (FR-002).

## WorkspaceDeclaration

For each `Locked` project R, the set of member directories R declares, relative to R:

| Source | Read from |
|---|---|
| `package-lock.json` | `packages` keys not under `node_modules/`, excluding `""` |
| `pnpm-lock.yaml` | `importers` keys, excluding `.` |
| `yarn.lock` (Berry) | `resolution: "<name>@workspace:<path>"`, excluding `.` |
| `package.json` `workspaces` | array or `{packages}`; `globset` with `literal_separator` (as in `yarn_member_pattern_set`) |

## DescriptorIndex (`yarn_lock.rs`)

`HashMap<String /* name@range */, String /* version */>` per `yarn.lock`, plus `HashMap<String /* name */, usize /* versions */>`.
- **v1:** each header part, unquoted.
- **Berry:** each comma-joined key part.
- **Use:** a dependency gets `name version` when `versions[name] >= 2` and the descriptor hits; otherwise the bare `name` (R6).

## ImporterVersions (`pnpm_lock.rs`)

`HashMap<String /* name */, String /* version */>` for one importer path. A peer suffix `(…)` is stripped, and `link:` and `file:` versions are skipped. It is used for the root main module's `depends`, and for each member's resolved dependencies (FR-010), under the same two-or-more-versions rule.

## NpmExact (`version_requirement.rs`)

`Grammar::Npm`, where `exact(Npm, raw) -> Option<String>` follows R1. The PURL version and the component `version` take its result, and `requirement_ranges` keeps `raw`.

## ReasonCode::DeclaredDependenciesUnresolved

`{ counts: Vec<(String /* ecosystem */, usize)> }`. For this spec it is only `("npm", n)`, with n the count of C115 names on `pkg:npm` components. The string is `declared-dependencies-unresolved: <n> npm`. CycloneDX compositions add its ecosystems to `named`.

## Project manifests claimed

The npm reader returns `Vec<PathBuf>` of each project's `package.json` (scan-root-relative). The file tier adds them with `with_claimed_paths`.
