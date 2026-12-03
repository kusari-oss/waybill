# Research: one component per shipped library file, and linkage that resolves to it

**Inputs:**
- The SDK census, `census-linkage` run 47019031051. It reads the whole pinned tree with lstat and `readelf -dW`; the tarball's sha256 `efeb6b07…bc5a` matches the pin.
- Waybill's output for the same tree, `measure-full` run 47001054898, main `f7c7c35`.
- The committed corpus goldens at `f7c7c35e`.

The probes and their outputs are in `measurements/`: `linkage.py` (a copy of the fixture's census), `analyze.py` with `sdk-join.md`, and `corpus_predict.py` with `corpus-predict.md`. The SDK was never fetched or scanned locally.

## R1. Symlinks on the SDK (FR-001a): measured

- **Symlinks by case:** 302 in all:
  - 274 lead to an ELF file under the root, through chains of length 1 (173) or 2 (101);
  - 22 lead to a non-ELF file;
  - 6 lead to a directory;
  - 0 lead outside the root, dangle or loop.
- **Today's output:**
  - every one of the 274 ELF links is an occurrence of some component;
  - 265 file components exist only through link paths;
  - the non-ELF and directory links produce nothing, because the binary tier ignores them.
- **Duplicate file hashes:** 180 hashes are carried by more than one component, 302 extra components in all. By cause:
  - 265 are reached only through links, which this spec removes;
  - 37 are the same bytes at another regular path. These are genuinely separate files and are out of scope; the cause is recorded, as SC-002 requires.

**Decision:** fold a link into its target's component when the target is an in-root binary (FR-002). The outside-root, dangling and loop cases are kept as today (FR-003, FR-004). They don't occur on the SDK, so the synthetic fixture covers them.

## R2. Which route resolves a needed library (FR-001b, FR-006): measured, decided

- **Soname components:** 49 on the SDK.
  - 25 resolve for every needing binary: 8 through the standard library directories, and 17 only through the binary's `RUNPATH`/`RPATH`.
  - 12 resolve for some needing binaries only.
  - 12 resolve for none.
- **(binary, soname) pairs:** standard directories 1,067, `RUNPATH` 438, nowhere 6,695. The last are mostly system libraries (`libc`, `libstdc++`) that the tree doesn't ship.
- **`RUNPATH` usage:** 1,227 of the tree's 1,708 ELF files carry a `RUNPATH`, and 5 carry an `RPATH`.

**Decision:** `RUNPATH`/`RPATH`, with `$ORIGIN` expanded to the binary's directory and only under the root, is in scope.
- **Why:** it resolves 29% of the resolved pairs, and 17 of the 25 fully resolving components resolve only through it. Without it, most of User Story 2 would not happen on the tree that motivated it.
- **No new parsing:** `BinaryScan.runpath` already holds these entries (`elf::extract_runpath_entries`).
- **Order:** the standard directories are tried first, as today, then the binary's own entries.

**Partial resolution, decided:** resolution is per (needing binary, soname).
- A binary whose soname resolves gets the edge.
- A binary for which it does not resolve still contributes to today's soname component, which then lists only those binaries.
- So a component that resolves for some binaries shrinks rather than vanishing. That is correct: for the others, nothing in the tree shows which file they load.
- **Inference, not measured:** those binaries most likely rely on the environment's library path at run time.

## R3. Golden churn (FR-001c): measured, predicted

- **Public corpus:** one binary-tier file component across all goldens (`image-postgres16`). It has no shared hash and no soname components, so the prediction is that **no corpus golden changes**. SC-004 checks this with the regeneration dispatch.
- **In-repo goldens and binary tests:** the tasks phase lists those that build symlinks or soname components, and predicts each one before the code changes.
- **What this means:** the public corpus barely exercises this code. The synthetic fixtures and the SDK re-measurement are the evidence that matters.

## R4. Filename versions (FR-001d, FR-010): measured, decided

The 123 unversioned components whose file name carries an `x.y` version were compared with any versioned component whose name matches the library stem. The matching is heuristic: it strips `lib` and `.so…`.
- **Results:**
  - agree exactly: 18;
  - agree up to a prefix or suffix: 10 (`libLLVM.so.23.0git` vs `23.0.0git`, `libhipblas.so.3.5` vs `3.5.0`);
  - **disagree: 12.** For example `libMIOpen.so.1.0` vs MIOpen 3.5.2, `librccl.so.1.0` vs RCCL 2.29.7, `libfftw3.so.3.6.9` vs FFTW 3.3.9, `libhiprand.so.1.1` vs 3.3.0;
  - no other evidence: 83.
- **Reading:** where a release version is known, the filename disagrees in 12 of 40 cases. In each disagreement the file name carries the shared-library ABI version (the soname series), not the package's release. This is an inference from the pattern, consistent with how `SOVERSION` is set, and not verified per project.

**Decision:** no filename version is used as a component version (FR-010).
- **Why:** there is no class of files the plan can state precisely for which the name reliably gives the release version, and a wrong version is worse than none (Principle IX).
- **Follow-up:** the 83 libraries with no other evidence stay unversioned. Versioning them belongs to #1527 and #1541.

## R5. Where the link folding goes: code read

- `binary/discover.rs::discover_binaries` already walks every path and resolves each one's parent directory (`walk::ResolvedPaths`, #1056).
- It gains a `symlink_metadata` check. A link whose canonical target is a regular file under the canonical root is recorded as an alias of the target's reported path, and is not returned as a binary.
- Aliases of a target the walk does not return (test input, excluded) are dropped with it. Aliases of a claimed target keep today's handling (FR-008).
- The file-level component carries its aliases in the existing `extra_source_paths` field, which #1060 already emits as occurrences and as C18 `waybill:source-files`.

**Alternative rejected:** resolve file links inside `ResolvedPaths::relative`. That function is shared with the file-tier walker (#958), where a symlink is a separate file entry, and changing it would move file-tier documents outside this spec.

## R6. Where the soname resolution goes: code read

- The per-binary loop in `binary/mod.rs` calls `linkage_agg.add_with_claim_check` for each import that is not a host system path. Before that call, the soname is tried against an index of discovered binaries and their aliases: the standard directories first, then `scan.runpath` with `$ORIGIN`.
- **On a hit,** the (binary, target path) pair is recorded and no linkage observation is added.
- **After the loop,** each pair's target path maps to its file-level PURL:
  - that PURL is pushed onto the binary's `depends`, where `resolve_exact_purl_dep` makes it a runtime `DependsOn` edge;
  - for an owned binary (spec 1536), it also replaces the soname PURL in `OwnedBinary.links`;
  - a target with no file-level component (skipped during analysis) falls back to `linkage_agg.add`, so no information is lost.
- **Spec 1536's existing behaviour:** an owned binary already turns a same-package library into an internal link, matched by file name. That runs first and is unchanged, so an edge it draws is not duplicated (FR-009).

## R7. Determinism (FR-005)

- `aliases` is a `BTreeMap<PathBuf, BTreeSet<PathBuf>>`.
- Occurrences are in lexicographic order. `deduplicator::canonicalize_source_files_by_purl` (spec 148) sorts every component's paths through a `BTreeSet`, whatever order `extra_source_paths` has.
- The index is a `BTreeMap`, and the candidate order is fixed (standard directories in today's order, then `RUNPATH` entries in file order).
- The per-file loop runs in parallel chunks (#1613), but the pairs are applied after the loop, in sorted order.

The tests scan each fixture three times. The SDK re-measurement uses `measure-full`'s three runs.

## R8. Corpus invariant: decided against

- The public corpus has one binary-tier file component, so a corpus invariant ("no two components share a file hash because of links") would check almost nothing there.
- The synthetic fixtures assert it directly, and the SDK re-measurement asserts it at scale.
- Recorded so a later spec with an image-heavy corpus can add it.
