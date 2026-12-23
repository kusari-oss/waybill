# Wire contract: JavaScript lockfile truth

What a second component reading a waybill document can observe change. Everything else is byte-identical, which is verified by the masked whole-document diff (SC-005).

## W1. An exact npm version declared without a lockfile (FR-001)

| Format | Before | After |
|---|---|---|
| PURL | `pkg:npm/waybill-fixture-exact` | `pkg:npm/waybill-fixture-exact@1.4.0` |
| CycloneDX | `version` absent | `"version": "1.4.0"` |
| SPDX 2.3 | `versionInfo` absent | `"versionInfo": "1.4.0"` |
| SPDX 3 | `software_packageVersion` absent | `"1.4.0"` |

It stays design tier; its declared requirement (`=1.4.0`, `v1.4.0`) is recorded as today. A range, tag or wildcard is unchanged.

## W2. Read order (FR-002, FR-003)

A lockfile-less project that is not a declared workspace member is in every order what `order-a` shows today:
- its declarations are design-tier components;
- C104 is `partial` with `transitive-edges-unresolvable: npm`.

A declared member is in every order what the `workspace` tree shows today.

## W3. C105 `declared-dependencies-unresolved` (FR-004)

A new member of C105's closed vocabulary:

```text
declared-dependencies-unresolved: <n> npm
```

- **When:** present when n > 0, where n is the number of names in C115 across `pkg:npm` components.
- **C104:** `partial`, or stays `unknown` when it already is or when the component set is empty, as for `declarations-unread`.
- **Order:** the code comes after `declarations-unread` and before `project-discovery-scope`.
- **CycloneDX:** npm's `compositions` aggregate is `incomplete`.
- **SPDX 2.3 and 3:** C104 and C105 carry the same value and string as CycloneDX, as all three already do for C104.

C115 and C159 are unchanged in shape.

## W4. A project's `package.json` (FR-009)

No file-tier component (`pkg:generic/file-tier?…`, named `package.json`) is emitted for a `package.json` that the npm reader took as a project. This removes one component, and its occurrences and relationships, in `order-b`, `workspace` and every scan with a lockfile-less npm member.

## W5. Edges for a name locked at two versions (FR-005–007, FR-010)

| Lock | Before | After |
|---|---|---|
| yarn v1, Berry: `a@1.0.0` depends on `shared` `1.0.0`, and the lock also holds `shared` 2.0.0 | `a -> shared@2.0.0` | `a -> shared@1.0.0` |
| pnpm: the importer gives the root `shared` 1.0.0 | root `-> shared@2.0.0` | root `-> shared@1.0.0` |
| pnpm workspace: the member's importer gives `shared` 1.0.0, the root's 2.0.0 (`member-pnpm`) | member `-> shared@2.0.0` | member `-> shared@1.0.0` |
| package-lock workspace: `packages/member/node_modules/shared` 1.0.0, top-level 2.0.0 (`member-npm`) | root `-> shared@1.0.0`, `-> shared@2.0.0` | root `-> shared@2.0.0` |

`dead-lockfile-entry` no longer marks an entry once an edge reaches it. Single-version names, and every other `package-lock.json` edge, are unchanged.

## Documentation

- `docs/reference/sbom-format-mapping.md`: C105's vocabulary gains W3.
- `docs/ecosystems.md`, under npm:
  - exact versions without a lockfile;
  - the member rule;
  - two-version resolution.
- `CHANGELOG.md`: W1–W5.
