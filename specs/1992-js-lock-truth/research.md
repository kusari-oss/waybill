# Research: JavaScript lockfile truth

Code locations are from main `a24256a45`, read at plan time. Any claim not yet measured is labelled **to measure** and has a task.

## R1. What counts as an exact npm version (US1, FR-001, A1)

**Decision:** add `Grammar::Npm` to `version_requirement.rs`.
- **The operators it strips:** one leading `=`, or one leading `v`, as `npm`'s semver `clean` does.
- **What is then exact:** only a full `MAJOR.MINOR.PATCH`, with an optional `-prerelease` and `+build`.
- **The version kept:** without the operator, with any prerelease and build metadata as written.

**Rationale:** npm reads a partial version as a range:
- `1.4` means `>=1.4.0 <1.5.0-0`, and `1` means `1.x`;
- so the existing rule that a version is anything not looking like a range is wrong for npm.

The grammar has to require the three parts, unlike Maven's, where `r09` is a version.

The rule's two sides, as unit cases:

| Exact | Not exact |
|---|---|
| `1.4.0`, `=1.4.0`, `v1.4.0`, `1.4.0-beta.1`, `1.4.0+build.5` | `1.4`, `1`, `^1.4.0`, `~1.4.0`, `>=1.4.0`, `1.4.x`, `*`, `latest`, `1.0.0 - 2.0.0`, `1.0.0 \|\| 2.0.0`, `file:../x`, `git+https://…`, `user/repo`, `npm:y@1.0.0`, `workspace:*`, `""` |

`npm:` aliases stay out of scope (the spec), and keep today's path in `walk.rs` 405–417.

**What the component carries:** it is design tier with C151, as now, and its requirement is recorded.

**Measured at T010:** pip's `==1.4.0` component (`exact-pip`) is *source* tier with no C151. So "as pip's `==` pin does" holds for the version only. The tier follows spec 1984's readers of the same `exact()` (composer: design tier, C151 kept, `composer.rs` ~860–906) and A1. The C151 text ("workspace member; no lockfile-resolved version") stays, since no lockfile resolved it.

**Alternatives considered:**
- reuse `Grammar::Helm` (strip `=`): it accepts `1.4` as exact, which is wrong for npm;
- a semver crate: a new dependency, which is excluded.

## R2. Which lockfile a lockfile-less project resolves through (US2, FR-003, A2)

**Decision:** a project P without a lockfile is a member of project R when R has a lockfile and either condition holds.
- **The lockfile names P's directory as a workspace:**
  - a `package-lock.json` `packages` key that is not under `node_modules/` (`packages/member` in the `workspace` tree);
  - a `pnpm-lock.yaml` importer key;
  - a yarn Berry `@workspace:<path>` resolution.
- **Or R's `package.json` `workspaces` patterns match P's path relative to R.** Both spellings count, the array and `{packages: […]}`, compiled as `yarn_member_pattern_set` already does (`literal_separator`). This is the only record a yarn v1 lock has.

Anything else is standalone, and contributes its own declarations as design-tier components. That includes a sibling of a lockfile project, as in `order-b`, and a nested directory that is not a member.

**Rationale:**
- Each package manager installs a member through the root's lockfile, and only a member.
- The lockfile's own record is what the package manager wrote, so it holds even where the patterns are stale.
- The pattern rule is what yarn v1 needs.
- pnpm needs no `pnpm-workspace.yaml` parsing, because its lock lists every importer. No reader parses that file today (`git grep pnpm-workspace` is empty in `src/`).

**Alternatives considered:**
- any ancestor lockfile: clarify Q1 option B, rejected;
- `pnpm-workspace.yaml` patterns: redundant with the importers, and a new parser.

## R3. Order independence (US2, FR-002)

**Decision:** read the projects in two passes.
- **Pass 1:** every project, through Tiers A and B, exactly as now.
- **Pass 2:** each project whose pass 1 produced nothing goes through Tier C.
  - A member resolves against its root's own entries, from the root's lockfile.
  - A standalone project emits design-tier components.

`build_cross_workspace_index` is built per root from that root's entries only. Its "first version wins" over all earlier entries (`walk.rs` 72–81) goes away. Within one root, a name at two versions is resolved per member by R6, not by the index.

**Added at T032 (R3c):** a member's name that its root's lock does not hold leaves the member's `depends`, so it is only C115's. The manifest put it there, and the resolver's scan-wide name fallback drew it to another project's lock entry while C115 named it unresolved. Found by strengthening the test that mutation R3a survived.

**Rationale:** the defect is that Tier C's decision reads `entries`, which holds whatever was read before. With pass 2 reading only facts complete after pass 1, the decision is the same in every order.

**Risk:** the order of `entries` changes for scans that mix both kinds of project. The masked whole-document diff and the full suite decide whether that is visible (**to measure**, T005, T026). Dedup in `scan_fs` sorts later, but that is not assumed.

## R4. The completeness claim when a declaration resolves to nothing (FR-004, clarify Q2)

**Decision:** a new C105 code, `declared-dependencies-unresolved: <n> npm`.
- **Count:** the names in C115 (`waybill:unresolved-declared-dep`) across `pkg:npm` components. The value is a bare string or a JSON-encoded array.
- **Effect on C104:** it lowers C104 to `partial`, or keeps it `unknown`. This is the same rule as `apply_unread_declarations` (`graph_completeness/mod.rs` 615–635), applied in the same place (`document.rs` ~137).
- **Effect on the CycloneDX compositions:** it names its ecosystem, so npm's composition is `incomplete`.

**Rationale:**
- It reads what each component says about itself, as spec 1653's boot-library code does, so no new fact is threaded from the scan.
- The existing codes don't fit:
  - `edge-resolution-degraded` is edges-only in compositions (`compositions.rs` ~203) and carries no ecosystem, but here a component is missing, not an edge;
  - `declarations-unread` means the reader could not read a declaration, but these were read.

**Scope:** npm only, the spec's scope. C115 is also written by the generic resolver (`scan_fs/mod.rs` ~1541–1559) for every ecosystem. Other ecosystems' C115 stays as today, and that gap is a follow-up issue. The plan does not widen it.

**To measure (T003):**
- which committed documents and corpus goldens hold a `pkg:npm` component with C115 and C104 `complete` on main. That is the predicted flip set;
- where `order-b`'s C159 = 1 is counted (the npm peer accumulator or the generic resolver), since C159 must stay consistent with C115.

## R5. A project's `package.json` as a file component (#1875, FR-009, A4)

**Decision:** claim every `package.json` that the npm reader took as a project, through `DedupeIndex::with_claimed_paths` (`dedupe.rs` 133–141). The npm reader returns its project manifests alongside its entries.

**Rationale:**
- `LoneManifest` (`content_shape.rs` 143–156) emits a `package.json` with no sibling lockfile unless a component claims it.
- A design-tier component's occurrence claims it today (`order-a`); a member's main module, whose source is the directory, does not (`order-b`, `workspace`).
- A claim changes no component. Adding an occurrence to the main module would change every npm document's evidence.

**Alternative considered:** give the main module a `package.json` occurrence. That is wider, and it changes documents with a lockfile too.

## R6. Two versions of one name (US3, FR-005–007, A3)

**Decision:**
- **yarn v1:** index each entry's header descriptors. The header splits on `, `; each part is unquoted and is a `name@range`, mapping to that entry's `version`. For a dependency line `name range`, look up `name@unquote(range)`.
- **Berry:** keys are `name@npm:range` (measured in `two-berry`), and a dependency is `name: "npm:range"`, so the lookup is `name@value`.
- **pnpm root:** the importer for the project's path (`.` for the root) gives `dependencies.<name>.version`. A peer suffix `(…)` is stripped, and `link:` and `file:` versions are skipped here: a `link:` to a sibling is resolved by R9.
- **The yarn root** (the main module, `walk.rs` ~600) looks its `package.json` ranges up in the same descriptor index.

A dependency is written `name version`, the key `scan_fs/mod.rs` ~938 already gives every npm entry, only when the lock holds the name at two or more versions and the lookup found one of them. Otherwise it stays the bare name (FR-007).

**Rationale:**
- It is the package manager's own resolution: each descriptor is listed under the entry it resolved to.
- Writing the key only for ambiguous names follows #262 (npm) and m087 (cargo), and keeps every single-version edge byte-identical.
- A miss can't lose an edge, because the fallback is today's lookup.

**Alternatives considered:**
- always write `name version`: it changes `depends` strings everywhere, and risks a miss where a version is normalised;
- record a resolution-ambiguity reason at each fallback: clarify left A3 at its default.

**Changed at T028 (quality run):** a project's own dependencies, root or member, are pinned to the version the lock installs whenever one of the lock's entries has that version, not only for names at two or more versions. A `package-lock.json` root always was (`walk.rs` ~600). pnpm-vue-core showed why:
- its download template (`packages-private/sfc-playground/src/download/template`) is no importer, so under R2 it is standalone;
- its design-tier `vite` then took the bare name `vite` from the importer `packages-private/sfc-playground`, whose lock version (8.2.0) is the only one;
- the member's edge pointed at the versionless component.

Lock entries' own dependencies keep the two-or-more rule.

**Workspace members (FR-010, added at analyze):** a member's resolved dependency is written the same way, from its root's lock: the pnpm importer for its path, the `package-lock.json` walk-up from `packages/<member>` (as the root's walk-up from `""` does today), or the yarn DescriptorIndex for its declared range. Measured on main at analyze time (`measurements/specify-time.md`):
- `member-pnpm`: the member `-> shared@2.0.0`, though its importer says 1.0.0;
- `member-npm`: the member is right, but the root `-> shared@1.0.0` and `-> shared@2.0.0`, though it declares only 2.0.0. **Cause, found at T016 (`baselines.md` experiments a–d, plus one more):**
- A member that the root's `package-lock.json` lists under `packages/<member>` has its main module merged into that lock entry (`npm/mod.rs`, the m066 augment-in-place). The merged entry keeps the lockfile as its `source_path`.
- #256's nameless-manifest pass (`apply_nameless_secondary_umbrella`) finds main modules by a `path+file://` source path only, so it took the member's `package.json` for a nameless orphan and merged its declarations into the nearest enclosing main module: the root.
- So the root drew the member's edges (`member-npm`), and carried the member's unresolved names in its own C115, doubling C159 on main (`declared-dependencies-unresolved` counted 2 for 1 name).

**Fix:** the main-module loop records every project whose main module it emitted or merged, and #256's pass treats those as handled.

`dead-lockfile-entry` on `shared@1.0.0` in `two-yarn1` follows from reachability. It goes away once the edge reaches the entry (**to measure** by the probe).

## R7. Measurement plan

- **The probe** (`measurements/js-probe.sh`), base against head, all three formats, with a masked whole-document diff. The controls are `exact-pip`, `workspace`, `two-npm` and `two-pnpm-swap`.
- **Read order:** `order-a` against `order-b`, and the `workspace` tree with its member renamed so it sorts before the root's siblings. The documents must be equal after masking directory names.
- **Real two-version locks (T004):**
  - **What:** the yarn v1, Berry and pnpm lockfiles in the corpus and quality targets (`pnpm-vue-core`, `yarn-guac-visualizer`, and others the census finds), plus the npm targets as controls.
  - **Count:** the names locked at two or more versions, and the edges that change from base to head.
  - **How:** predicted from the base binary's documents. Each locked name's descriptor and version is compared with the edge the base document draws.
- **Committed documents:** a census of goldens and fixtures holding an npm project without a lockfile, a two-version yarn or pnpm lock, or an npm C115, with predictions written before the change.
- **Suite census:** one full `cargo nextest run --workspace` on main (T001). Each user story re-runs it.

## R9. A member's declaration of a sibling (FR-011, decided at implement time)

**Decision:** in pass 2, a member's declared name that is the `package.json` name of another project of the same root (a sibling member or the root) is resolved: it goes to the member's links as a bare name, which `name_to_purl` resolves to that project's main module. It is not recorded in C115.

**Rationale:** each package manager links it (pnpm `link:`, Berry `workspace:`, package-lock `link: true`, yarn v1 `workspaces`), and the sibling is in the document. Measured on main (T004): pnpm-vue-core's members carry 33 such names in C115 and no edge. Under R4 as first planned, they would have made C105 claim 33 unresolved npm declarations.

**Alternative considered:** reading each lock's link records. That is four formats; the sibling's name is the one fact they all share.

## R10. Parity row D1 counts the CycloneDX subject (found at the US2 story run)

**Decision:** `parity/extractors/cdx.rs` `d1_cdx` walks `walk_cdx_components_and_main_module`, as `d2_cdx` has since milestone 133.

**Rationale:**
- The SPDX D1 extractors count the subject's Package, which CycloneDX keeps in `metadata.component`.
- With R5, a `--project-discovery` scan whose npm project is dropped has no CycloneDX component except the subject. D1 then read "cdx absent, spdx 1": five `project_discovery_haskell` tests failed, all on this one row.
- The asymmetry is milestone 133's, which fixed D2 alone. R5 only exposed it.

## R8. Follow-ups, not in scope

- **C115 for other ecosystems:** it is written but doesn't lower C104 (R4).
- **`npm:`-aliased declarations** in a lockfile-less `package.json`.
- **Bun's text lock:** it has no two-version case to read.
