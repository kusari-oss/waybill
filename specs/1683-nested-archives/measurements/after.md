# After the change (spec 1683)

**Date:** 2026-12-03. Measured in CI only.

**waybill:**
- first pass: `335b6cc9`;
- second pass: `2b54386c`, after the fixes the first pass found (research R2, R8, R9).

## Devel wheel: `census-containers`

Run 47165362384, fixture `92d45af`. Wheel `rocm_sdk_devel-10.1.0-py3-none-linux_x86_64.whl`, sha256 `05ae5a21df8909c37e692dd74477ce58b083a740be8b3d857b43ab0808ef4a1a`.

| Criterion | Result |
|---|---|
| **SC-001** | Met. `rocm_sdk_devel/_devel.tar` is opened and `waybill:archives-not-opened` is absent. Components: 0 at `main`, 180 at `335b6cc9`. |
| **SC-002** | Met at `2b54386c`: 182 components inside the archive, 182 from the same tar extracted and scanned as a directory, equal (purl and paths, prefix stripped). At `335b6cc9` it was 179 against 182: three scripts the file tier finds were missing, because the file tier did not run over archives (fixed: R8, mutation M5). |
| **SC-005** | **Not met, by 0.47 s (4%).** The bound (R4, revised before this run): median extraction 3.48 s + median archive SHA-256 2.21 s + median directory scan 4.15 s + directory-scan spread 1.00 s = **10.84 s**. Measured median: **11.31 s**. Which phase holds the excess is not measured: the scan's own phases are not timed separately. |

**Raw timings (three runs each):**
- **Branch scan of the wheel**, scratch on the same disk as the baseline: 11.18, 11.31, 11.65 s.
- **`sha256sum` of the tar:** 2.214, 2.213, 2.208 s.
- **GNU tar extraction** of the tar: 3.43, 3.48, 3.58 s.
- **Branch scan of the extracted directory:** 3.86, 4.15, 4.85 s.

The first pass (run 47159475013) measured 12.1 s median. It kept the branch's scratch on the runner's root disk while the baseline was on `/mnt`, so it is not comparable with the bound.

## SDK: `measure-full`

Run 47165369118, branch `2b54386c` against `main`.

**SC-003: met.** All 3,117 components from `main` are present and unchanged (`only base: 0`). The branch adds four, which the plan did not predict (correction in R2). They are the bzip2 gdb test files under `tests/rocgdb/gdb/testsuite/gdb.arch/`:
- each is an archive component, test-scoped (C62 `test`);
- each is listed in C252 as `unsupported-compression`.

**Document-scope changes, all following from those four:**
- C252 is present;
- test-scope coverage `test-directory` 89 → 93;
- CPE coverage `unaddressable` 2965 → 2969;
- one `complete` assemblies record (2 refs) becomes `incomplete` (the FR-004 cap).

At `335b6cc9`, installed-library coverage's `embedded-paths.read` also rose by 4. That was a defect, fixed in `2b54386c` (R2, mutation M6). It is unchanged now.

**Time:** median 21.42 s on the branch against 21.39 s at `main`. The branch runs (21.10, 21.42, 22.18 s) fall within `main`'s (21.12, 21.39, 21.96 s).

## Corpus: `public-corpus.yml`, goldens regenerated

Run 47165375771, `scanned commit: 2b54386c752dd75034a137ca52e00d341d995cf0`. Result: `test result: ok. 38 passed; 0 failed`.

Of the 84 golden files, 9 differ from `main`, exactly the targets R2 predicted: `hpack-ogmios`, `hpack-ogmios-no-generated-cabal` and `image-postgres16`, three formats each. The other 75 are byte-identical.

**`image-postgres16`** is as predicted:
- `var/log/apt/eipp.log.xz` becomes an archive component with C197;
- C252 lists it as `unsupported-compression`;
- both `complete` assemblies records (142 and 3 refs) become `incomplete`;
- CPE coverage `unaddressable` goes from 1 to 2.

**`hpack-ogmios` (and its twin) differs in detail from the prediction.** `clients/TypeScript/docs/ogmios-typedoc-theme.tar.gz` was already in the document as an anonymous file-tier component (`pkg:generic/file-tier?content-sha256=28411ca2…`), which R2 did not account for. Now:
- it is the archive component `pkg:generic/ogmios-typedoc-theme.tar.gz?file-sha256=28411ca2…`, opened, so there is no C252;
- it moves from the file-tier composition group (`unknown`, 10 → 9 refs) to its own `generic` group (`incomplete`, 1 ref);
- `waybill:graph-completeness-reason` counts 174 unreachable components instead of 173, and names `generic` under `transitive-edges-unresolvable`, as it does for any unowned file-level binary;
- CPE coverage moves one file from `excluded_files` to `unaddressable`.

No member component appears: no reader or binary magic matches the theme's css, js, png and hbs files, as predicted.

The first pass (run 47159487257) failed invariant I8 on both ogmios targets: the archive's empty version was unexplained. That is fixed by C197 (R9).
