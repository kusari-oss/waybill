# Data model

## Shipped soname index (R1)

`BTreeMap<soname, BTreeMap<sha256, BTreeSet<path>>>`, built from every shipped ELF file's own `DT_SONAME`, after copies are folded (R4).

| `DT_NEEDED` entry not found by the standard directories or RUNPATH | Result |
|---|---|
| no shipped file declares it | stand-in, as today (`not-shipped`; no new annotation) |
| exactly one distinct SHA-256 declares it | runtime edge to that file's component; `Route::Soname`; no stand-in for it from this binary |
| two or more distinct SHA-256s | stand-in, annotated `waybill:soname-resolution` = `{"reason":"ambiguous","candidates":[paths]}` |

A stand-in disappears only when no binary in the scan still needs it unresolved.

## Static library (R2, R3)

A file component for each file whose first bytes are `!<arch>\n` or `!<thin>\n`:

| Field | Value |
|---|---|
| purl | `pkg:generic/<file name>?file-sha256=<hex>`, as for an unowned ELF file |
| hashes | SHA-256 |
| `binary_role` | `StaticLibrary` |
| CycloneDX `type` | `library` |
| SPDX 2.3 `primaryPackagePurpose` | `LIBRARY` |
| SPDX 3 `software_primaryPurpose` | `library` |
| C10 (`waybill:binary-class`, a file format) | `ar` (new value; C10 already lists `elf`, `macho`, `pe`, `llvm-bitcode`, `clang-offload-bundle`, `archive`) |
| contents | not read (#1534) |
| file → package edge | when a record lists its path (spec 1705's pass, unchanged) |
| orphan reason | `unowned-binary`, as other binaries, when no edge |

## Copy group (R4)

Binary file components with the same directory and SHA-256 become one component:

| Field | Value |
|---|---|
| primary path | the lexically smallest |
| other paths | `extra_source_paths`, as symlink aliases (spec 1681) |
| name | spec 1681's rule applied to the primary path |

## Counts (R5)

Fields added to the binary tier's INFO summary: `soname_resolved`, `soname_ambiguous`, `static_libraries`, `copies_folded`.
