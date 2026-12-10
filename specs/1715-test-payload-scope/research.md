# Research: test payload that installed tests name

All SDK figures are from the ROCm SDK (gfx1150 `7.14.0a20260612`, local copy), using spec 1714's after-run document (production code equal to `main` at `7c14accc`). A throwaway probe produced them. It called the binary reader's own `scan_binary` and took names only from `BinaryScan::string_region`, the region the reader reads. Its compiled-source segments came from spec 1534's `paths_in`/`source_kind`, with toolchain paths dropped. Its inputs came from `measurements/inputs.jq`: 3,012 binary paths, 654 test-scoped ELF files and 1,014 runtime ELF files. `measurements/predict_reach.py` applies the rule to the probe's output. The committed probe (FR-011, task) reproduces these figures before the predictions are written.

## R1. The match is a whole string or a path's last segment

**Decision.** A binary names a file when a NUL-delimited string in its string region either equals the file's name (W) or is a path with no whitespace whose last segment equals it (P). Words inside longer strings do not count: a command's first word (C) and any other token (T) are both rejected.

**Measured** (each strength separately, same directory rule):

| Strength | Reached on the SDK |
|---|---|
| W | 58 catch_tests, 270 rocrtst, 2 rocm-debug-agent, plus 3 in `bin/` (R2) |
| W + P | identical to W |
| W + P + C | identical, plus `bin/amdclang++` named by a runtime program |
| W + P + C + T | as C at one hop. Before R2's lists, tokens also reached `share/roctracer/test/copy` from 285 programs and `lib/llvm/bin/{count,not,opt}` |

The first run reported 0 for W. The probe kept the alphabetically smallest kind, and `C` sorts before `W`. A positive control showed `gpuReadWrite_kernels.hsaco:W` once ranks were explicit. Tokens add only common words (`copy`, `count`, `not`, `module`, `Context`).

**Alternatives.** Tokens anywhere: rejected, false matches on common words. A file-name heuristic (must contain `.` or `_`): rejected, because `rdcd` and `module` are real file names and the heuristic would decide by name (FR-012).

**Limit.** A linker that tail-merges strings can store `a.hsaco` only inside `xa.hsaco`. That name is then missed. This is accepted, because a miss leaves a file runtime (Principle III).

## R2. Which directories a name reaches

**Decision.** There are two arms, with two lists:
- **Same directory.** The named file is in a directory of one of the namer's source paths. This arm is closed when that directory's own name is an install-layout name.
- **Source segment.** A segment of the named file's directory equals a directory segment of the namer's compiled-source paths. Install-layout names and build-tree names never qualify.

`LAYOUT = {bin, sbin, lib, lib32, lib64, libexec, include, share, etc, var}`: the GNU Coding Standards installation directories' base names (`bindir`, `sbindir`, `libdir`, `libexecdir`, `includedir`, `datarootdir`, `sysconfdir`, `localstatedir`), plus the multilib `lib32`/`lib64`. `BUILD_TREE = {src, build, test, tests}`: the source segments FR-003 names.

**Measured** (W, one hop from the 654 test-scoped ELF files, no lists):

| Arm | Directory or segment | Files | Of them |
|---|---|---|---|
| same | `catch_tests` | 57 | wanted |
| same | `bin` | 9 | 3 runtime tools would change: `MIOpenDriver` (named by `miopen_gtest`), `hipblaslt-bench`, `hipsparselt-bench`. Every program installs into `bin/`, so sharing it is no evidence |
| same | `rocm-debug-agent` | 2 | already test-scoped (directory rule) |
| segment | `rocrtst` | 270 | wanted |
| segment | `lib` | 5 | `lib/librocprofiler-sdk.so`, `lib/libhsa-amd-aqlprofile64.so`, … named by rocprofiler-sdk's unit tests: runtime libraries |
| segment | `hip` | 1 | `share/hip/catch_tests/module`, already test-scoped |

With the lists, the rule reaches exactly 58 + 270 (+ 2 already scoped). Of the list entries, `bin` and `lib` fired on the SDK. `test` fired at token strength only (`share/roctracer/test/copy`, from 285 programs). The other entries changed nothing on the SDK, which has no `sbin`/`lib64`/`etc`. Each entry only ever withholds a match, so an entry can never scope a file.

**Why the same-directory arm uses only LAYOUT.** A `tests/` directory holds only tests, so a helper next to a test there is test payload. In installed trees spec 1533's directory rule already covers it; in other trees this arm is the evidence.

**Known gap.** A `bin/` nested under a test directory (`share/x/tests/unit-tests/bin/`) closes the same-directory arm. On the SDK that directory is already test-scoped by spec 1533.

**Alternatives.**
- Only measured entries: rejected, a `lib64` tree would repeat the `lib` defect.
- Installed prefixes from spec 1533's `installed_prefixes`: rejected, only images and recognised trees have them, while FR-001 is not gated.
- The full root-relative path (`bin` but not `share/x/bin`): rejected for the gap above, which spec 1533 already closes.

## R3. FR-004 uses the same naming relation

**Decision.** "Named by a runtime program" means the same relation as FR-001, with R1's strength and R2's arms. "Depended on by one" means a `DependsOn`-family edge from a component that stays runtime.

**Measured.** `lib/rdc/librdc_rocr.so` (runtime) names `gpuReadWrite_kernels.hsaco` as a whole string. It loads its own copies: it also carries `/rdc/hsaco/`, and `lib/rdc/hsaco/<gfx>/` holds 24 of the 51 files of that name. Its compiled sources (`…/rdc/rdc_libs/rdc_modules/rdc_rocr/…`) share the segment `rdc` with `lib/rdc/hsaco/<gfx>/` and none with `share/rocrtst/<gfx>/`.
- **Name anywhere:** 27 of rocrtst's kernels would be held runtime by a program that never loads them.
- **The shared relation:** 0 files are held on the SDK.

**Alternative.** Any runtime name anywhere: rejected on this measurement.

## R4. `rdctst` does not link the gtest pair (US2)

**Measured** with the reader (`scan_binary` on the three files):

| File | `DT_NEEDED` | `RUNPATH` | Names (W/P/C/T) |
|---|---|---|---|
| `share/rdc/rdctst_tests/rdctst` | `libc.so.6`, `libgcc_s.so.1`, `libstdc++.so.6` | `$ORIGIN/../lib`, `$ORIGIN/../lib/rocm_sysdeps/lib`, `$ORIGIN/../lib/llvm/lib`, a build path | `count`, `not`, `rdcd`, `rdci` |
| `libgtest.so.1.14.0` | (soname `libgtest.so.1.14.0`) | `$ORIGIN`, … | |
| `libgtest_main.so.1.14.0` | (soname `libgtest_main.so.1.14.0`) | `$ORIGIN`, … | |

`rdctst` neither links nor names either library, so the document's lack of an edge is correct. Across the SDK, 0 runtime ELF libraries have only test-scoped dependents, and 440 have no dependent but the root. The corpus has no test-scoped binary (R10).

**Decision.** No rule for US2. FR-009's own conditions are not met: there is no missing edge to add, and `rdctst` does not name the libraries. A general "only tests link it" rule would scope nothing measured. The pair stays runtime with spec 1714's `unrecorded-vendoring-project`, and the finding is recorded (spec amended: US2, FR-009, SC-003).

**Alternative.** Build the general rule and test it on a synthetic tree: rejected, a rule with no measured instance (no speculative work).

## R5. Names are computed in the binary tier, against the tree's own file names

**Decision.** The string region exists only while the binary tier holds `BinaryScan`, so names are read there.
- **Filter:** each string is checked against the base names of every regular file the discovery walk (`discover_binaries`) visits.
- **Carry:** two internal annotations, filtered by `is_internal_emission_key`, carry the result to the test-scope pass. They are written only when the binary names at least one file:
  - `waybill:names-files`: sorted names, each with its strength;
  - `waybill:compiled-source-dirs`: sorted directory segments of the compiled, non-toolchain source paths, which `embedded_paths` already extracts.
- **Cost:** one more linear pass over each string region, as spec 1706's `Evidence::of` already does.

**Alternatives.**
- Keep every string per binary: rejected, regions reach 16 MB each.
- Reopen files in the test-scope pass: rejected, double I/O and a second reader of the same bytes.
- Use the shared walker's index: rejected, the binary tier walks the tree itself (spec 1699), and its walk is the one whose files become components.

## R6. The pass runs inside `test_scope::apply`

**Decision.** Order inside `apply`, after the existing per-component rules:
1. The named-by-test closure: namers are Test-scoped binaries, with FR-004.
2. FR-006: directory names, Development.
3. The named-by-example closure: namers are FR-006's components, with FR-004.

So a test rule always wins over a directory, and a directory over a Development namer.
- **Closure:** each step iterates to a fixed point. The scoped set only grows and the runtime-namer set only shrinks, so it terminates; a cycle with a runtime member stays runtime.
- **Signature:** `apply` gains `&[Relationship]` for FR-004's dependents.
- **Placement:** it runs after propagation (unchanged), so the new scopes seed nothing.

**Measured for step 3.** The 68 samples name tree files only as tokens (`copy`, `count`, `not`), never W or P. So 0 SDK instances, kept because the spec's edge case requires it and it is the same function called again.

## R7. FR-006 covers file components only

**Decision.** FR-006 applies to `Kind::BinaryFile` and `Kind::FileTier`. Every source path must lie under such a directory, and the installed tree's path rules must hold, as for spec 1533's `TestDirectory`. Names: `cmake::projects::EXAMPLE_DIRS` (spec 1618's ten, case-insensitive), plus names ending `-samples` or `-examples`.

**Measured on the SDK.** File components under such names: 41 in `libexec/hipblaslt-samples`, 27 in `share/rocprofiler-systems/examples`, and no others. Fourteen installed-library records also list a sample's `CMakeLists.txt` among their source files: `hip`, `rocprofiler-sdk`, `rocdecode`, `hipblaslt`, … It is spec 1531's search evidence. Scoping by directory would have made `hip` Development, so records are excluded, as spec 1533 excludes them from `TestDirectory`. FR-004 on the samples: 0 dependents outside the samples, and 0 runtime programs name one. **Found false at T023:** the check grepped the runtime probe for two name patterns only. The runtime `lib/librocprof-sys.so` carries the whole string `roctx` and shares the segment `rocprofiler-systems`, so it holds `share/rocprofiler-systems/examples/roctx` (`measurements/sdk-after.md`).

**Measured on the corpus.** Two file components lie under such names, `haskell-language-server`'s `bench/MultiLayerModules.sh` and `npm-express`'s `benchmarks/run`. Both are in source trees with no installed-library record and no OS claims, which are not recognised installed trees, so they are unchanged.

## R8. Copies and PURLs

**Decision.** As spec 1533's rule does, a component is reached only when every one of its source paths is reached. And, as spec 1705's rule for nested scope does, only when every other component sharing its PURL is reached too. The deduplicator keys on name, version, container and content hash (`deduplicator.rs:192`). Uncontained copies with one name and one content are therefore one component, but copies contained in different packages stay separate with one PURL, which SPDX holds as one package.

**Measured.**
- **No partial reaches:** 0 components are reached on some paths only.
- **No split PURLs:** the reached files are 306 PURLs and the samples 68; none shares a PURL with a copy that stays runtime, so SPDX's one package per PURL cannot disagree with CycloneDX.
- **No inherited scope:** no newly scoped component contains nested components, so spec 1705's `inherit_nested_scope` changes nothing more.
- **No orphan-reason change:** orphan reasons (C45) do not read scope (`orphan_reason.rs`).

## R9. Wire

**Decision** (`contracts/wire.md`):
- **C62 values:** `named-by-test` (Test), `named-by-example` (Development, R6 step 3), `installed-example-directory` (Development).
- **C226 `scoped`:** gains each new value only when it is non-zero, so FR-010's byte identity holds.
- **New C226 keys**, each present only when non-empty:
  - `not-named`: FR-007's root-relative paths, sorted;
  - `kept-runtime`: FR-004's `{path, by}` pairs, where `by` is the runtime namer or dependent, root-relative or a PURL.
- **SPDX 3 purpose:** `scoped_by_this_feature` gains `named-by-test`, so its components carry `software_primaryPurpose: test` as spec 1533's do. Development ones do not.

## R10. Corpus

**Measured.**
- **No test-scoped binaries:** across the 28 corpus goldens, no `waybill:lifecycle-scope-derivation` carries any of the six existing test-rule values, and no document has C226. As a positive control, the same grep finds `transitive` 117 times in 6 targets.
- **Binaries:** one target holds binary components (`image-postgres16`, 2).
- **FR-002:** 0 multi-file names in the corpus. On the SDK, 10 names a test names match more than one file: the rocrtst kernels, 27 each, and `gpuReadWrite_kernels.hsaco`, 51 (27 rocrtst, 24 RDC).

**Prediction.** 0 corpus targets change.

## R11. Size and time (predictions)

- **Size:** about 120 bytes per newly scoped component in CycloneDX (scope plus two properties), × 372, about +45 KB (+0.2% of 20.0 MB). SPDX 2.3 (16.2 MB) and SPDX 3 (23.1 MB) change by the same order.
- **New C226 keys:** about 2 KB (30 paths).
- **Time:** within noise; the name pass is linear in the string regions the reader already holds.
- **Measured at T023:** sizes +0.45%, +1.35% and +1.53%. The size prediction failed because it priced the CycloneDX properties only; SPDX carries one annotation envelope per derivation field per component (`measurements/sdk-after.md`).

Measured base: CycloneDX 20,049,898 B, SPDX 2.3 16,169,900 B, SPDX 3 23,145,545 B.

## R12. The committed probe

**Decision.** `waybill-cli/src/scan_fs/binary/probe_1715.rs` (`#[ignore]`, as `probe_1714.rs`) calls the production name function and the production segment extraction. For each program listed in `S1715_PROGRAMS`, it prints the names (with strength) and segments. `predict_reach.py` turns that into per-file predictions, which are written before the measuring run.

## R13. The spec's context figures were raw bytes

The spec's catch_tests figures (58 named, 1 through a helper, 2 by nothing) came from a raw byte search. In the string region:
- 58 are reached, `kernel_composite_test.code` among them through `testhipModuleLoadUnloadFunc_exe`.
- 3 are not.

The third, `uuidList`, appears only in `DeviceTest`'s code as an instruction immediate (`strings` prints `uuidListH`), not in `.rodata`. Under FR-011 it stays runtime and is listed. SC-001 is amended to 58 and 3.
