# Research: shipped binaries, present, linked and listed once

All facts are measured on `main` at `a6ea799f` (code) and on the ROCm SDK SBOM at `3d943fbc` plus the extracted SDK (`measurements/` in T00x will re-measure them in CI).

## R1. Where stand-ins come from (#1915)

**Measured:** `binary/linkage.rs::resolve_in_tree` (spec 1681) tries two routes:
1. `<root>/<dir>/<soname>` for each of `STANDARD_LIBRARY_DIRS`;
2. each RUNPATH/RPATH entry, with `$ORIGIN` expanded, kept only if absolute and under the root.

When neither finds the library, the `LinkageAggregator` emits one `pkg:generic/<soname>` per unique soname (`waybill:evidence-kind = dynamic-linkage`). No code reads `DT_SONAME` today (grep: 0 hits outside tests).

**Decision:** add a third route, used only after the two above fail:
- **Index:** at scan start, read each shipped ELF file's own `DT_SONAME` with the `object` crate (its dynamic section; no new dependency), keyed by soname, holding the set of distinct contents (SHA-256) and their paths.
- **Resolve:** a needed soname with exactly **one distinct content** resolves to that file (clarified Q2: identical copies count as one).
- **Otherwise:** none means not shipped, as today. Several different contents are ambiguous, which is recorded (R5).

The route's name is `Route::Soname`. It never follows a RUNPATH outside the root (FR-003, unchanged).

**Alternatives considered:** matching by file name (`<dir>/<soname>` anywhere in the tree). Rejected: a name is not the file's own declaration, and spec 1681 already does the standard-directory form.

## R2. Why archives are absent (#1916)

**Measured:**
- `binary/mod.rs` drops every remaining `.o`/`.a` as a "build intermediate" ("v4 Fix 3: compilation intermediates, not runtime components").
- Real `ar` files are rejected earlier: `scan.rs`'s shape prefilter admits `!<arch>\n`, but `File::parse` and `is_supported_binary` reject it.
- `archive/detect.rs` recognises `ar` only to exclude it (#1534).
- A record's listed archive appears only in that record's `waybill:source-files`. Only 16 components list a `.a` path.

**Decision:**
- **Reverse v4 Fix 3 for `ar` archives only.** A file whose first 8 bytes are `!<arch>\n` (or `!<thin>\n`) becomes a file component: SHA-256, path, a new `BinaryRole::StaticLibrary`, and C10 `waybill:binary-class` = `ar` (C10's values are file formats). It is recognised by content, never by name.
- **No reading inside.** It is not parsed or opened (#1534).
- **`.o` stays dropped.** Object files are intermediates; this spec is about shipped libraries.

**Package files are `ar` too (found at T003):** Debian (`.deb`) and opkg (`.ipk`) packages are `ar` archives whose members include `debian-binary` (`package_db/ipk_file.rs`; the test fixtures `tests/ipk_m190_parity.rs` and `tests/os_readers_on_trait.rs` build them). An `ar` file is a static library only when **no member is named `debian-binary`**, read from the `ar` member headers (60-byte headers, no member read). Package files keep today's handling. The 822 SDK archives contain no `debian-binary` member (to be confirmed in T016).

**Where:** the binary tier's discovery, so the shared exclusions (claimed paths, skip directories, test inputs, Helm subcharts) apply unchanged.

**Measured scale:**
- **ROCm SDK:** 822 archives.
- **Every cached corpus target:** **0 archives** (`measurements/probe/count_ar.py` over `~/.cache/waybill/corpus/*/*`, with the SDK's `lib/rocm_sysdeps` as a positive control: 3). So no corpus golden is predicted to change from archives.

**Alternatives considered:** reusing `BinaryRole::Archive` (spec 1683). Rejected: that role means a tar, zip or 7z container, with its own orphan reason (`unowned-archive`) and its "not opened" record (C252). A static archive is a **library**: CycloneDX `library`, SPDX 2.3 `LIBRARY`, SPDX 3 `library`.

## R3. Listed archives get their package edge (#1916, clarified Q1)

**Measured:** spec 1705's `installed_lib::resolve::add_file_package_edges` adds a file → package edge when every record that lists a file component's path states one version. Records already list archives (`amd_smi` lists `lib/libamd_smi_static.a`).

**Decision:** nothing new. Once archives are file components, the existing pass gives a listed archive its edge, exactly as for ELF files. This is to be verified by test, not assumed.

## R4. Identical copies (#1917)

**Measured:**
- `binary/discover.rs::Discovered.aliases` maps a symlink's target to its link paths; spec 1681 folds them into one component.
- Copies are separate inodes, so they are not aliases.
- All 36 SDK copy groups are within one directory (spec measurement).

**Decision:** after hashing, group binary file components by `(directory, SHA-256)`. Each group becomes one component; the others' paths join `extra_source_paths`, as symlink aliases do.
- **Primary path:** lexically smallest, so the result is deterministic.
- **Name:** spec 1681's rule for a symlink chain (the target's name), applied to the primary path.
- **Different directories:** groups across directories stay separate (FR-006).

**Order:** the fold runs **before** R1's soname index is consulted, so a copy chain is one candidate (clarified Q2).

## R5. Recording counts and reasons (FR-009)

**Native-fields audit:** neither CycloneDX nor SPDX has a field for "why a dependency is unresolved", or for document-level linkage counts.

**Decision:**
- **Per stand-in:** a stand-in whose soname is **ambiguous** carries a new annotation `waybill:soname-resolution` = `ambiguous`, with the candidate paths. A not-shipped stand-in carries **no** new annotation, because that is today's meaning, and adding one would change every golden with an external library (FR-008).
- **Counts:** resolved by soname, ambiguous, archives added, copies folded. They go in the binary tier's existing INFO summary line, not the document. They describe the scan, not its content, as spec 1684's counters do.

**Alternatives considered:** a document-scope count row. Rejected: no consumer reads it, and it would add a parity row for a diagnostic.

## R6. Size cost of listed archives (clarified Q1)

**Prediction (to be measured in CI):** the SDK CycloneDX document grows by 822 components. At roughly 1.2 to 2 KB each in the existing file-component form, that is about 1.0 to 1.6 MB on 16.5 MB (6 to 10%). SPDX 3 grows by more, because each package carries its relationships. This prediction is recorded before the run and checked in the after-run.

## R7. Agent context

CLAUDE.md is written by hand at close-out.
