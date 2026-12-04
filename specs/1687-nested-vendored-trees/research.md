# Research: Vendored trees nested inside another vendored tree (spec 1687)

**Date:** 2026-12-04. Code read at `main` `d2c19bbd`.

## R1. The measurement (FR-001)

**FR-001a: the SDK census.** `census-nested` run 47251519529 (ROCm 7.14 SDK fixture, `measure-full`'s pin; probe `census/nested_vendored.py` in the fixture repository) is the measurement. T001 commits the probe beside the spec, byte-identical, with its sha256 and the run's results.

**FR-001b: before and after, per file (T002).**
- **Before:** for each SDK file with a nested chain, `join_before.py` lists the bundled components today's document (`measure-full` run 47241934329, `branch.cdx.json`) gives it.
- **After, as predicted:** the chain's trees, through `BUNDLED_ALIASES` and the exclusions.

Only ELF files the binary scan reads count. The archive members in the census are context; the scan doesn't open archives (#1534).

**FR-001c: the corpus.**
- **What today's goldens show:** no public-corpus golden contains an `embedded-source-path` component or C228 (`grep` over all 28 `cdx.json`, 2026-12-04). A binary with a nested path necessarily has a top-level vendored path, which today already yields a bundled component. So no golden binary has any vendored path, nested or not.
- **Prediction:** **0 golden changes.**
- **One case that argument misses:** a binary whose only outer tree is excluded (`sysdeps`), with a kept tree nested inside it. Today that gives no bundled component; whether it gives a C228 depends on the C228 rule. T003's probe run over `image-postgres16` checks for any nested chain directly, so the prediction rests on the measurement, not only on the argument.
- **Confirming it (T003):** run the probe over the cached corpus trees, which hold 0 ELF files (spec 1685 census), and the `image-postgres16` root filesystem, through the spec 1685 `corpus_census.py` pattern (`docker export` into a volume, the probe in `debian:bookworm-slim`).

## R2. Reading every vendored directory (FR-002)

**Today** (`binary/embedded_paths.rs::extract`): the loop over a path's directories sets `bundled` at the first marker (or `_deps/<x>-src`) and `break`s.

**Decision:** collect every tree in the path, in order.
- At each index `i`: if `dirs[i]` is a marker (case-insensitive), `dirs[i+1]` is a tree; if `dirs[i-1] == "_deps"` and `dirs[i]` ends in `-src`, the stem is a tree.
- The loop no longer breaks. The package-name `matched` logic still stops at the first tree: a path under any vendored directory is bundled, not attributed, as spec 1534 decided.
- Each tree goes through `BUNDLED_EXCLUSIONS`, into `bundled_excluded`, or into `bundled`, independently of its position.

**Why this holds the existing behaviour:**
- **A path with one marker** yields exactly one tree, as today.
- **`f.bundled` is a set,** so the same tree in several chains is one name, and therefore one component.

**Edge:** a marker as the path's last directory, or followed directly by the file name, names nothing, since `dirs` excludes the file name. That's today's `get(i + 1)` → `None`.

## R3. `BUNDLED_ALIASES` (FR-003, Clarification Q1)

**Decision:** a `const BUNDLED_ALIASES: &[(&str, &str)] = &[("boringssl-with-bazel", "boringssl")]` in `embedded_paths.rs`.
- **Where it applies:** to a kept tree's name when its component is made, for every bundled tree, top-level or nested.
- **Comparison:** case-insensitive, since `extract` already lowercases tree names.
- **Its measurement:** the comment cites `census-nested` run 47251519529, where the `BoringSSL` string occurs in the same binaries. A test asserts every alias entry is sorted, unique, and maps to a different name.

**Data:** `EmbeddedPathFinding.bundled` stays the set of directory names, which C228 counts and the exclusions use. The alias maps the directory name to the component name at emission (`entry::bundled_tree_to_entry`).

**If two directory names alias to one name in the same binary** (none measured), they become one component. It keeps the directory names in its property, sorted.

## R4. Where the directory name is kept (FR-003, Principle V)

**Audit:**
- **CycloneDX 1.6, a partial native fit:** `evidence.identity[].methods[]` allows `technique`, `confidence` and `value`, where `value` is "the observed contents of the evidence".
- **SPDX 2.3 and SPDX 3:** no native slot. Both would carry it in the D1 `evidence.identity` annotation, whose parity row is `PresenceOnly`, so the value would never be compared across formats.
- **The cost of the native slot:** carrying `value` needs a field on `waybill_common::resolution::ResolutionEvidence` / `IdentityMethod`, which are constructed literally at 70 sites in 51 files.

**Decision:** a component property, new catalog row **C254 `waybill:bundled-tree-directory`**.
- **Value:** a string, the directory name, or for several, a sorted JSON array encoded as a string.
- **When:** emitted only when an alias renamed the tree.
- **Parity:** `SymmetricEqual` through the existing property and annotation channels, so the value *is* compared across formats.

**Alternatives rejected:**
- **CycloneDX `methods[].value`:** native in one format only, with no compared parity in the other two, and a shared-type change at 70 sites.
- **Keeping the directory name as the CycloneDX component `name`, with the purl as `boringssl`:** `name` is the component's name, not evidence.

## R5. Nested trees that also have versioned records (FR-004, Clarification Q2)

**Decision:** no new code. Each kept tree becomes a versionless `pkg:generic/<name>` nested under the binary, as top-level trees do. protobuf, abseil-cpp and re2 inside `rdcd` and `librdc_client.so.1.3` become such components. The follow-up issue on joining bundled trees to installed records is filed at close-out (T016).

## R6. Tests and mutations

**Unit tests (`embedded_paths.rs`, `s1687_*`):**
- two- and three-level chains;
- mixed markers;
- excluded under kept, and kept under excluded;
- `_deps/x-src` under `third_party`;
- header-only nested paths;
- a single level, unchanged;
- the same tree in two chains;
- a marker with no name after it.

**Integration tests (`tests/nested_vendored_trees.rs`):** synthetic ELFs whose `.rodata` holds the paths, with these assertions:
- the bundled components;
- the alias with C254;
- C228's counts;
- `assert_parity`.

**Mutations:**
- **M1:** restore the `break` after the first tree.
- **M2:** an empty alias table.
- **M3:** apply exclusions only to the first tree.
