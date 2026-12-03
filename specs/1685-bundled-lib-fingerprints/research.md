# Research: Symbol fingerprints for common bundled C libraries (spec 1685)

**Date:** 2026-12-03. Code read at main `2e0a8c18`.

**How the decisions split:**
- **Values come from measurement:** which libraries get a fingerprint, each fingerprint's symbol set, and its required count all come from the FR-001 measurement (T002–T007). This document states the **rule** each one is decided by, not the value (CLAUDE.md, "measure before designing").
- **Mechanism is decided here:** the matching and identification mechanism does not depend on the measured values, and is decided below.

## R1. How the gap is measured (FR-001)

**Decision:** one probe, `measurements/fingerprints.py`, run as `python3 -I -B`. It reads ELF files only through `readelf` from binutils (`--dyn-syms -W` for symbols, `-d` for the soname), never through waybill code. Spec 1684's `ccob.py` follows the same rule: an instrument must not share code with what it measures.

**The probe's output (JSON), for every ELF file:**
- path, soname, symbol version names;
- for each of the 15 libraries:
  - how many of its pinned public API symbols the file **defines**;
  - how many it only **imports**;
- for each of the existing 7 fingerprints, whether it matches on imports alone (FR-012).

**Where it runs:**
- **The ROCm SDK:** in the fixture repository's CI only (`kusari-sandbox/waybill-fixture-therock-sdk`), as a new workflow `census-fingerprints.yml`. The SDK is never fetched or scanned locally.
- **An extra set of non-matches:** the same CI job also runs the probe over the runner's own `/usr/lib` and `/usr/bin`. That is a full distribution's worth of libraries and programs, many of which *call* these libraries. It is additional to what the spec requires, and gives precision far more files than the corpus alone. Copies there that *are* the library also check that the fingerprints recognise an unmodified distribution build.
- **Public corpus:** run locally.
  - Source trees: the cached corpus trees under `~/.cache/waybill/corpus/`.
  - The `image-postgres16` root filesystem: exported with `docker export`. `readelf` runs in a `debian` container, because macOS has no `readelf`.

**FR-001b (what waybill emits today):** a join of the probe's output with `measure-full`'s `base.cdx.json` from main, by path in `waybill:source-files`. For each candidate file it records:
- the component or components naming that path;
- their `evidence_kind`, purl and version, and whether an installed-library record (spec 1531) lists the file.

The join is `measurements/join_gap.py`. It compares two outputs and does not model a reader. It lists every file defining at least 3 of a library's pinned API. That number is only a listing floor for the report, not a design value; every file's full counts stay in `sdk.json`.

**FR-001d (golden predictions):**
- **Rule:** a new fingerprint changes a golden only if the matched file appears in that golden as a scanned binary, meaning a component names its path. Files owned by an OS package are never scanned as binaries, so they are excluded by this rule automatically.
- **How:** `measurements/predict_goldens.py` reads each golden and the probe's corpus output, and writes the predicted new or changed components before any code change.

**Alternatives rejected:**
- **A pure-Python ELF parser in the probe:** it would be a second reader to keep in step with waybill's, which is the drift risk the "never model the reader" rule exists for.
- **Measuring with waybill's own matcher:** that cannot find what waybill misses.

## R2. Where each library's public API comes from (FR-001a, FR-008)

**Decision:** each library's symbol list comes from one file in its upstream source, at a release tag. T002 pins the tag and fetches the file; the probe records the URL, the tag and the file's sha256.

**Parsing:** a script, `measurements/extract_api.py`, parses each file with a small rule for its form:
- version script: `name;` lines inside a `global:` block;
- `.sym` / `.syms` / `.def`: one name per line;
- header: declarations carrying the library's export macro.

| Library (slug) | Upstream file (candidate) | Form |
|---|---|---|
| `zstd` | `lib/zstd.h` | header (`ZSTDLIB_API`) |
| `expat` | `lib/libexpat.def.cmake` | export list |
| `liblzma` | `src/liblzma/liblzma_linux.map` | version script |
| `libelf` | `libelf/libelf.map` (elfutils) | version script |
| `libdw` | `libdw/libdw.map` (elfutils) | version script |
| `libdrm` | `core-symbols.txt` | export list |
| `numactl` | `versions.ldscript` | version script |
| `ncurses` | `package/ncursesw.map` (and the `tinfo` map) | version script |
| `gmp` | `gmp-h.in` | header: `#define mpz_x __gmpz_x` gives the exported names |
| `mpfr` | `src/mpfr.h` | header (`__MPFR_DECLSPEC`) |
| `libnl` | `libnl-3.sym` | version script |
| `libcap` | `libcap/include/sys/capability.h` | header |
| `libblkid` | `libblkid/src/libblkid.sym` (util-linux) | version script |
| `libmount` | `libmount/src/libmount.sym` (util-linux) | version script |
| `libva` | `va/libva.syms` | export list |

These are the files expected from each project's layout. T002 confirms each one exists at the chosen tag.

**Deferral (FR-008):** a library whose list cannot be pinned is deferred, with the reason recorded in `measurements/api-sources.md`, for example when the file is absent at every recent tag or its form cannot be parsed without a C preprocessor.

**Alternative rejected:** using a distribution's built `.so` as the symbol source. That would tie the list to one build's configuration, and the spec requires the upstream source.

## R3. Only symbols the file defines (FR-012, Clarification Q1)

**Decision:** `BinaryScan` gains `defined_symbols: Vec<String>`, the `.dynsym` entries of an ELF file that are not undefined. It is empty for Mach-O and PE: the new fingerprints are matched on ELF only, which is the measured case. Mach-O and PE support can follow if a measured tree ever shows a bundled copy in either format.

Spec 1644's anchor loop (`scan.rs:341`) already makes this distinction for its own symbols. The new fingerprints are matched against `defined_symbols`. The existing 7 keep matching `symbol_names`, imports included.

**Why:** a program calling libdrm imports `drmIoctl` and friends. With imports counted, every one of them would be "identified" as libdrm. Spec 1681 counted 1,245 binary → library edges on the SDK.

**Alternative rejected:** filtering imports out of `symbol_names` for everything. That changes the existing 7 (Clarification Q1 said no).

## R4. Where the fingerprints live (FR-005, Clarification Q3)

**Finding:** the external corpus *replaces* the 7 built-in fingerprints when an operator opts in:
- `fingerprints::load_corpus` returns either the built-in set or the fetched corpus, never both (`fingerprints/mod.rs:205`);
- `bundled_records()` is documented as "SEMANTICALLY IDENTICAL to what the seeded `kusari-sandbox/waybill-fingerprints` repo ships".

**Consequence:** adding the new fingerprints to that table would make them disappear exactly when an operator passes `--fingerprints-corpus`. It would also break that table's stated contract with the external corpus.

**Decision:** the new fingerprints are a **second built-in table**, `BUNDLED_LIBRARIES`, in a new module `binary/bundled_fingerprints.rs`:
- It is matched on every scan, whether or not the external corpus is in use.
- It has its own count guard, a test asserting its length, with a comment explaining why each entry was added.
- Each entry records its provenance (R2).
- The existing 7-entry table and its guard stay as they are, because they still mirror the external corpus's seed.

**Spec change:** this keeps Clarification Q3's decision (built in, every default scan, external corpus unchanged). It changes only the mechanism the clarified FR-005 text named ("the 7-entry guard is raised"), and FR-005 is amended to match. To confirm with the user at `/speckit-analyze` or before implementation.

**Alternatives rejected:**
- **Adding to `FINGERPRINTS`:** the new entries vanish under `--fingerprints-corpus`.
- **Merging the built-in set into every external corpus:** this changes the opt-in path's behaviour and its `fingerprint-corpus-sha` meaning, which the spec says is unchanged.

## R5. Choosing each fingerprint's symbols and required count (FR-004)

**Rule (values from T006):**
1. **Candidate symbols:** the library's pinned API, restricted to names carrying its own prefix (`ZSTD_`, `XML_`, `lzma_`, `elf`/`elf32_`/`elf64_`, `dwarf_`/`dwfl_`, `drm`, `numa_`, `__gmp`, `mpfr_`, `nl_`, `cap_`, `blkid_`, `mnt_`, `va`; ncurses by its map).
2. **Stability:** keep the candidates defined by **every** copy the probe finds that is the library: SDK copies, the runner's distribution copy, and corpus copies. A symbol missing from some copy (an older or newer API) is dropped. **At least one such copy must exist**, or the library is deferred (FR-008): nothing would show the fingerprint recognises a real build.
3. **Size:** take up to 12, preferring the core entry points the library cannot be built without. The selection is listed with a reason per library in `measurements/selection.md`.
4. **Required count:** the smallest count at which **every** copy that is the library matches and **no** other file does (0 false matches across the SDK, the runner's libraries and the corpus). It must be at least 6, so a file defining a handful of names never matches. If no count satisfies both, the library is deferred with the counts recorded (FR-008).

**How a match is classified (FR-001c):** a match is true when the file is the library, judged from its soname and file name together with how much of the pinned API it defines. Every other match is false. Each judgement is listed in `measurements/precision.md` with its evidence, not just the totals.

## R6. Names, and the existing in-file corroboration

**Slugs:** each fingerprint's library name is its purl name. Where a curated version-string library exists, the name **is** that `CuratedLibrary::slug()` (`expat`, `gmp`, `liblzma`, `ncurses`). Then the existing in-file corroboration (`binary/mod.rs:1044`: a version-string entry for the same library on the same file absorbs the fingerprint as `waybill:fingerprint-symbols-matched`) applies with no new code.

**Record names (FR-003):** each fingerprint also lists the names an installed-library record may carry:
- for curated libraries, `CuratedLibrary::names()`;
- otherwise the pkg-config module names and CMake package names the upstream project installs (`libdrm`, `libelf`, `libdw`, `numa`, `libnl-3.0`, `libcap`, `blkid`, `mount`, `libva`, `libzstd`, `mpfr`).

T006 checks these against the records that spec 1531 actually emits on the SDK, recorded in the FR-001b join.

**Observation, not in scope:** the existing `libcurl` fingerprint and the curated `curl` slug differ, so a curated `curl` entry and a `libcurl` fingerprint match in the same file are not joined. This spec does not change the existing 7. It is recorded here and will be filed as an issue at close-out if any measured tree shows the pair.

## R7. No duplicate with an installed-library record (FR-003, US2)

**Decision:** spec 1645's `library_identity::reconcile` already pairs a curated match with the record whose library files include that file. It is extended to fingerprint entries from `BUNDLED_LIBRARIES`:
- **Merge:** exactly one record lists the file and carries one of the fingerprint's record names. The fingerprint entry takes the record's purl, name and version.
  - The deduplicator then merges the two, as it merges any equal purls.
  - Milestone 109's rule keeps the loser's annotations, so `waybill:fingerprint-symbols-matched` survives on the merged component. T016 asserts this, including which entry survives (the record's identity).
- **No qualifying record, or two or more (ambiguous):** the fingerprint entry stays `pkg:generic/<slug>` with no version, which is today's behaviour for an unmatched fingerprint. The verdict is in the existing census log line.

There is no version to disagree on, because a fingerprint has none, so the `version-disagrees` verdict cannot arise for these entries.

**Amended after T004 (Clarification, FR-013): renamed records.** On the SDK, the libblkid and libmount records carry project-prefixed names (`rocm_sysdeps_blkid`, `rocm_sysdeps_mount`), from renamed `.pc` files. Under the rule above, each would be `name-unrelated` and leave two components for one library.
- **New verdict `renamed`:** exactly one record lists the file, its matched library files (`extra_source_paths`, the binaries spec 1531 and spec 1681 matched to it) are that file alone, and its name is not in `record_names`.
- **Effect:** the record's purl and name become `pkg:generic/<library>@<record version>`, and the fingerprint entry takes the same purl, so the deduplicator merges them.
- **Transparency:** the record's declared name goes into C253 `waybill:record-declared-name`, a string. There is no native CycloneDX or SPDX field for a former or alternative component name (CycloneDX 1.6 `component` has `name` only, SPDX 2.3/3.0.1 packages likewise), so a row is needed (Principle V).
- **Guard:** a record matching several library files names a package of several libraries, so it is never renamed after one of them; it stays `name-unrelated`.

**Alternative rejected:** dropping the fingerprint entry and writing its annotation onto the record directly. That gives the same result through a second merge path, where the extension reuses the deduplicator's single one.

## R8. The wire (FR-010)

**Decision:** one new catalog row, C253 `waybill:record-declared-name`, used only by the `renamed` verdict (R7 amendment); nothing else new. A new fingerprint's component is exactly what the existing path emits:
- `pkg:generic/<slug>` with no version;
- `evidence_kind` `symbol-fingerprint`, confidence `heuristic`;
- `waybill:fingerprint-symbols-matched` (`matched/total`);
- `waybill:fingerprint-also-matched` (C242) when two fingerprints match on overlapping symbols.

Existing parity extractors cover all of these, and `contracts/fingerprints.md` restates them.

**Not on the wire:** provenance (R2) lives in the code's table. The wire has never carried a fingerprint's source, and #1667 takes it from the table.

## R9. Determinism and cost (FR-006, SC-005)

- **Determinism:** the table is a `const` slice in a fixed order; matches are emitted per library and keyed by slug in the existing `by_library` map; `also_matched` is sorted. Nothing depends on thread scheduling, because each file is matched by the worker that read it, and the existing collection is ordered by path.
- **Cost:** the matcher builds one `HashSet` of `defined_symbols` per file and checks up to 15 × 12 names. The existing `symbols_ms` timer in the binary-tier timing line covers it.
- **SC-005 bound:** `main`'s median plus its spread plus the branch's median `symbols_ms` difference, all from one `measure-full` run, the same form as spec 1684's bound.

## R10. Test fixtures (SC-007)

- **Builder:** `tests/common/installed_lib.rs` already builds ELF shared libraries with a chosen `.dynsym` (`elf_shared_lib_with_dynsym`, `elf_with_tables`) and a soname (`elf_with_dynamic`).
- **New helper:** one that combines a soname, defined and undefined `.dynsym` entries, and a `.gnu.version_d` with a private version name. The matcher reads names only, and the version table is a separate section; the fixture carries one so the test shows that a private version does not stop a match.
- **Fixture names:** symbol names are each fingerprint's real public symbols, because those are what the fingerprint matches. File names and sonames are synthetic (`libwaybill-fixture_<x>.so.N`).
