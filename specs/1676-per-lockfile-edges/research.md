# Research: dependency edges resolve within the declaring lockfile

Spec: [spec.md](spec.md). The extent is measured in US1, not here. This file records the design decisions and the code they rest on.

## R1 — Where edges resolve today

`scan_fs/mod.rs`, in the edge-emission loop over `db_entries` (before dedup). Each entry's `depends` names are resolved in order:

1. **Exact PURL:** `resolve_exact_purl_dep`.
2. **#910 resolve scope:** `scoped_name_to_purl`, keyed `(ecosystem, scope, name)`, then its spec 1669 folded twin. Present only when the entry carries a Pants resolve annotation.
3. **Flat:** `name_to_purl`, keyed `(ecosystem, name)`, then its folded twin. Built from every entry in insertion order, so the **last** entry inserted wins for a name two lockfiles share. This is #1761.
4. **Cross-ecosystem fallback** (m218), for `generic` main modules behind its flag.

Each edge records the declaring entry's `source_path` as its provenance.

## R2 — The scope is the entry's lockfile

**Decision**: add a third index between steps 2 and 3, keyed `(ecosystem, lock scope, name)`, with a spec 1669 folded twin, built from `db_entries` in the same loop as the other two. The lock scope is the entry's `source_path` when it names a lockfile.

The lookup order becomes:

1. exact PURL;
2. resolve-scoped (exact, folded);
3. **lock-scoped (exact, folded)**;
4. flat (exact, folded);
5. cross-ecosystem.

**Rationale**:
- It is #910's mechanism with a different scope, so the precedence (FR-006), the case rule (spec 1669) and the fallback (FR-003) all come from code that already works.
- An entry already records its lockfile as `source_path` in the lock readers checked: `cargo.rs:638`, `npm/package_lock.rs:339`, `npm/pnpm_lock.rs:707`, `npm/bun_lock.rs:618`, and the `yarn_lock.rs` parser takes a `source_path`. No reader needs new evidence (spec assumption).
- Resolve scope stays first: a Pants resolve is a stronger statement than a file.

**Alternatives**:
- Make each reader emit exact PURLs in `depends`. Rejected: that touches every reader, and m087, #262 and m233 show what that costs, one ecosystem at a time.
- Key the flat index by `(ecosystem, name, version)`. Rejected: a bare dependency name carries no version (#910's own finding).

## R3 — Main modules map to the lockfile that governs them

A main module's `source_path` is its project directory (`npm/mod.rs:772`: `path+file://<project_root>`), not a lockfile. #1761's cargo shape is an edge **from** the main module.

**Decision**: a main module whose `source_path` is a directory takes as its lock scope the lockfile of its own ecosystem in that directory, when exactly one such lockfile contributed entries. With none, or several (say `yarn.lock` beside `package-lock.json`), it has no lock scope and resolves as today.

**Rationale**: that is the lockfile the package manager would read for that project. Ambiguity falls back rather than guessing (Principle IX).

**To confirm in US1**: what each reader's main module uses as `source_path`, whether a file or a directory, and in what URI form. The survey records it per reader.

## R4 — Merged components (US3)

Edges are pushed **per entry, before dedup**. So once each entry resolves within its own lockfile, a `(name, version)` present in two lockfiles already emits each lockfile's edges, and relationships are deduplicated by `(from, to)` downstream.

`waybill:source-files` is unioned at dedup (m148). #1761 reports `web/yarn.lock` missing from the merged component's source files, so either the union does not run for this merge, or one entry's `source_path` is not a file path.

**Decision**: US3 is satisfied by R2 for edges. For source files, the plan carries a task to reproduce #1761's npm shape on main, find which of the two causes it is, and fix it there. That fix is not to be guessed now.

## R5 — The survey and the probe (US1)

**Survey**: every reader that emits `PackageDbEntry.depends` as bare names. Found by grepping for `depends:` construction under `scan_fs/package_db/`, not from a list. For each, record:
- its ecosystem;
- its `source_path` form, for lock entries and for main modules;
- whether names already resolve per lockfile (a version-carrying key, as m087 cargo, #262 npm or m233 go) or scan-wide.

**Probe**: `measurements/lock_scope.py`, standard library only, run as `python3 -I -B`. For each public corpus target:
- it finds every lockfile per ecosystem (by name pattern), parses its entries and their dependency names;
- it reports the names pinned at different versions by two or more lockfiles;
- for each dependent, it reports the version its own lockfile resolves.

It then reads the committed golden (labelled as waybill output) to count the edges that point elsewhere today, and the components labelled `dead-lockfile-entry` or attached to the root that would gain an incoming edge.

**Formats the probe parses**:
- `Cargo.lock` (TOML-like: `[[package]]` blocks with `dependencies = [...]`);
- `package-lock.json` (`packages` map);
- `yarn.lock` v1 and Berry;
- `pnpm-lock.yaml`.

Other formats only if the survey finds them in the corpus. The probe's parsing is independent of waybill's readers.

### R4, found at implementation (T016)

Reproduced on #1761's npm shape with the unchanged binary. `waybill-fixture-shared@1.0.1` is a component sourced from `web/yarn.lock`, but `waybill-fixture-mid@1.0.0` lists only `docs/package-lock.json`. So the yarn reader ran, and its `mid` entry was lost before edges were built.

**Cause:** the npm reader deduplicates entries **by PURL across project roots** (`npm/mod.rs`, `seen_purls`) and keeps the first. The second lockfile's entry for a shared package was dropped whole: its dependency names and its lockfile never reached edge resolution or the source-file union. Neither the scan-level dedup nor m148 was at fault; they never saw the entry.

**Fix:** the reader keys that dedup by `(PURL, lockfile)` for lockfile entries, and keeps PURL-only for everything else, so an installed `node_modules` package found in two roots stays one (`image_mode_deduplicates_purls_across_project_roots` unchanged). The scan-level dedup, which runs after edges are emitted, merges the two entries and unions their sources, as it does for every other reader.

The same cause was then found in the cargo reader (`cargo.rs:2274`), and by enumeration in composer, dart, cocoapods, elixir and gem (`measurements/survey.md`, "Added at implementation"). All take the shared `lock_scope::reader_dedup_key`. `s1676_cargo_shared_component_keeps_both_lockfiles` is #1761's second shape for cargo, and mutation M4b (cargo back to the PURL-only key) fails it.
