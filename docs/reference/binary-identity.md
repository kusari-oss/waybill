# Compiled-binary identity and provenance

Every binary Waybill scans carries a cross-platform identity in the
SBOM. This page is the reference for the per-format binary-identity
annotations, Go VCS provenance, Rust crate-closure provenance, and
the curated embedded-version-string detector. For where each
annotation lands per output format, see
[SBOM format mapping](sbom-format-mapping.md).

## Per-format binary identity

- **ELF (Linux):** `NT_GNU_BUILD_ID`, `DT_RPATH` / `DT_RUNPATH`,
  `.gnu_debuglink` → `waybill:elf-build-id` /
  `waybill:elf-runpath` / `waybill:elf-debuglink`. The build-id is
  the canonical Linux binary-identity field used by `eu-unstrip`,
  `coredumpctl`, `debuginfod`, and `*-dbgsym` packaging.
- **Mach-O (macOS / iOS):** `LC_UUID`, `LC_RPATH`, and minimum-OS
  version (`LC_BUILD_VERSION` or `LC_VERSION_MIN_*`) →
  `waybill:macho-uuid` / `waybill:macho-rpath` /
  `waybill:macho-min-os`. The UUID is what `dwarfdump`,
  `xcrun symbolicatecrash`, the macOS crash reporter, and every
  `*.dSYM` bundle key on for symbol matching. Fat / universal
  binaries report from the first slice.

  Plus codesign metadata from the `LC_CODE_SIGNATURE` SuperBlob's
  CodeDirectory: `waybill:macho-codesign-identifier` (e.g.
  `com.apple.ls`), `waybill:macho-codesign-flags` (decoded names
  from the flags bitfield — `hardened-runtime`,
  `library-validation`, `adhoc`, etc.), and
  `waybill:macho-codesign-team-id` (10-char Apple Team ID for
  developer-signed binaries). This is what `codesign -dvv` reads.
- **PE (Windows):** CodeView pdb-id (`<guid>:<age>` from
  `IMAGE_DIRECTORY_ENTRY_DEBUG`), machine type
  (`IMAGE_FILE_HEADER.Machine`), and subsystem
  (`IMAGE_OPTIONAL_HEADER.Subsystem`) → `waybill:pe-pdb-id` /
  `waybill:pe-machine` / `waybill:pe-subsystem`. The pdb-id is
  what Microsoft Symbol Server, Mozilla / Chromium symbol stores,
  WinDbg, and drmingw use to locate matching `.pdb` files.

All twelve annotations emit symmetrically across CDX, SPDX 2.3,
and SPDX 3, making cross-image binary dedup, debug-symbol
correlation, and signing-identity provenance a direct lookup
regardless of OS.

## Shared-library files and the libraries they need

Spec 1681 (#1805). On an installed tree, a shared library usually ships as a symlink chain: `libx.so -> libx.so.1 -> libx.so.1.2.3`.

- **One component per file.** A file symlink whose target is a binary under the scan root is not a component of its own.
  - The target's `pkg:generic/<file name>?file-sha256=…` component lists every link path that leads to it, beside its own path: CycloneDX `evidence.occurrences`, and C18 `waybill:source-files` in all three formats.
  - A link's path goes wherever its target's goes. That includes a collapsed CPython or OpenJDK runtime component. If the target produces no component, neither does the link.
  - **Unchanged:** a link to a file outside the root, or to a file a package database claims. A dangling or looping link produces nothing. Directory links keep #1056's handling.
- **A needed library that ships in the tree is an edge.**
  - **Resolution:** a library a binary imports by a bare name (an ELF `DT_NEEDED` soname, or a bare Mach-O load name) is looked up in the tree. The standard library directories are tried first, then the binary's own `RUNPATH`/`RPATH`, with `$ORIGIN` as the binary's directory and only under the root.
  - **When it resolves:** the binary gets a runtime dependency edge to that file's component (CycloneDX `dependsOn`, SPDX 2.3 `DEPENDS_ON`, SPDX 3 `dependsOn`), and no `pkg:generic/<soname>` component is made.
  - **Per binary:** resolution is per needing binary. A soname that resolves for one binary and not another stays a `dynamic-linkage` component that lists only the binaries it does not resolve for.
  - **Unchanged:** a load path containing `/` (`@rpath/…`, `/usr/lib/…`), and a soname that resolves to a claimed path.
- **Versions from file names are not used.** On a ROCm SDK, the file name disagreed with the release version in 12 of 40 comparable cases, because it carries the shared-library ABI version (`libMIOpen.so.1.0` for MIOpen 3.5.2).

The binary tier's INFO line `binary tier timing` reports `aliases_folded`, `sonames_resolved_standard`, `sonames_resolved_runpath` and `sonames_unresolved`.

## GPU device code

Spec 1682 (#1533). GPU SDKs ship code that runs on the GPU beside the host binaries. Waybill records it as device code, with the GPU it targets. It does no identity matching for it: this is a vendor's own build output, so the goal is an accurate inventory.

- **AMDGPU code objects** (ELF `e_machine` 224, usually `.hsaco`):
  - **Type:** the one the ELF header gives, as for any binary (A13; `ET_DYN` is `library`).
  - **No host linkage:** no `waybill:linkage-kind` (C12), and no linkage observations, so no soname components or edges come from it.
  - **Target:** C250 `waybill:device-code` names it.
    - **From the note:** the target ID as the compiler wrote it in the file's `NT_AMDGPU_METADATA` note (`amdhsa.target`), feature suffixes included. A new GPU needs no waybill change.
    - **Fallback, from the flags:** without a note, `EF_AMDGPU_MACH` (`e_flags & 0xff`) is looked up in LLVM's table, which also keeps the retired `gfx940` and `gfx941`. An unknown value is `unknown-mach-0x<hex>`, never guessed. For the HSA OS ABI, `:sramecc±` / `:xnack±` is added only when a feature is explicitly on or off.
    - **The table's future home:** the canonical identity dataset (#1667).
- **LLVM bitcode** (`BC\xC0\xDE`, raw or wrapped):
  - **What counts:** only a module whose triple names a GPU architecture (`amdgcn`, `r600`, `nvptx`, `nvptx64`, `spirv64`). The triple is read from the module's `MODULE_CODE_TRIPLE` record by a bounded bitstream reader.
  - **Host bitcode** (such as PostgreSQL's JIT bitcode) is not device code and stays absent.
  - **Representation:** a `file` component with C10 `llvm-bitcode` and C250 holding the triple.
- **Clang offload bundles** (`__CLANG_OFFLOAD_BUNDLE__`, or compressed `CCOB`):
  - **Representation:** a `file` component with C10 `clang-offload-bundle`.
  - **Uncompressed:** C250 lists every entry ID, the host entry included, and the device targets.
  - **Compressed:** C250 records the header (version, method, sizes).
    - **Read (spec 1684, #1808):** a zstd payload is decoded only as far as its entry table, at most 64 KiB, with a pure-Rust decoder and a 256 MiB window bound. A full payload can be gigabytes, and the entries are all a reader needs.
    - **Checks:** the entries and targets are recorded only when the frame's declared content size equals the header's, the table is complete, and every entry lies within that size.
    - **Otherwise:** the record keeps `"entries-read": false`, with the reason counted.
    - **Not checked:** the header's hash, because that needs a full decode.
  - **Several bundles in one file or section:** every one is read and folded into one record. Entries appear once each, targets are the union, and `bundles`, `compressed-bundles` and `unread-bundles` say what stood behind them (spec 1684 research R5).
- **Device code inside a host binary:** a host ELF whose `.hip_fatbin` section holds a bundle gains C251 `waybill:embedded-device-code` (section, size, and entries and targets, or the compressed header). The host is otherwise unchanged. Embedded images are not components.
- **Not done:**
  - **Versions:** none comes from a file name or a target.
  - **Ownership:** device code is not tied to the package that ships it (#1807).
  - **NVIDIA device code** (`EM_CUDA`): not read. None was found on the SDK measured.
- **Scope:** device code under a test directory of an installed tree is test-scoped by the existing rules (spec 1533).

The binary tier's INFO line `binary tier device code` counts:
- `device_code_objects`, `targets_from_note`, `targets_from_flags`, `device_bitcode`, `device_bundles`, `device_bundles_compressed`;
- `hosts_embedding`, `hosts_embedding_unreadable`;
- (line `binary tier compressed offload bundles`, spec 1684) `compressed_bundles_read`, `compressed_bundles_unread` by reason, `multi_bundle_sections`, `bundle_trailing_bytes`, `head_read_seconds`;
- `device_skipped_host_bitcode`, `device_skipped_unreadable`.

## Go VCS provenance

Waybill extracts `vcs.revision` (commit SHA), `vcs.time` (RFC 3339
build timestamp), and `vcs.modified` (dirty-tree flag) from every Go
binary's BuildInfo. Surfaced as `waybill:go-vcs-revision` /
`waybill:go-vcs-time` / `waybill:go-vcs-modified` on the main-module
entry. Same data `go version -m` shows, baked into the SBOM so
consumers don't have to shell out.

## Rust crate-closure provenance

Waybill extracts the full build-time crate dependency closure from
the `.dep-v0` linker section that
[`cargo auditable build`](https://github.com/rust-secure-code/cargo-auditable)
embeds. Each crate becomes a `pkg:cargo/<name>@<version>` component
with `evidence-kind = "cargo-auditable"` and `confidence = "high"`
(build-time truth — distinct from `embedded-version-string`'s
heuristic tier), `parent_purl` cross-linking back to the file-level
binary. The binary itself gains a
`waybill:detected-cargo-auditable = true` cross-link annotation
(the Rust analog of `waybill:detected-go = true`). Cargo wrappers
shipped with **Debian Trixie+, Fedora 40+, Alpine Edge, and the
official Rust container images** auto-enable the embedding, so most
Rust binaries built in those environments surface their full crate
closure without source access. Cross-format: ELF / Mach-O / PE.

## Embedded-version-string detection

Curated detection for **18 native libraries and runtimes** that are
commonly linked into or bundled with compiled binaries — the
heuristic-tier counterpart to source-tree manifest parsing. Waybill
walks the binary's read-only string region (ELF `.rodata` and
`.data.rel.ro`, Mach-O `__cstring` and `__const`, PE `.rdata` — never
the full image, to bound the false-positive surface) and recognises
each library's canonical version banner:

- **Crypto / TLS:** OpenSSL, BoringSSL, LibreSSL, GnuTLS
- **Compression / data:** zlib, SQLite, expat, bzip2, liblzma (xz)
- **Arithmetic:** GMP
- **Terminal:** ncurses
- **Networking:** curl
- **Regex:** PCRE, PCRE2
- **Compiler / runtime:** LLVM, OpenJDK (handles both modern JEP-322
  `21.0.1+12` and legacy Java-8 `8u362-b09`), PHP, Node.js

Which libraries these are is data (spec 1962): each is an entry in the
[identity corpus](identity-corpus.md), with its names, banner or anchor,
and evidence. `--corpus-source` adds or overrides libraries; the rules
below are the engine every entry is read by.

What may precede a banner depends on how much of it is fixed (spec
1643, #1568, #1641):

- **zlib, expat and ncurses** are fixed at both ends: the library's
  name starts the banner, and a fixed suffix (zlib's ` Copyright`) or a
  required NUL ends it. Any preceding byte except a letter, digit or
  `_` is accepted, because those sections mix strings with other
  constant data and a real banner can follow any byte. For zlib the
  test applies to the byte before its leading space.
- **The other twelve** must start a string: the byte before the banner
  is NUL. Their banners end at any byte that is not part of a version,
  so without the NUL rule a mention inside another program's text
  (`requires OpenSSL 1.1.1 or later`) would match.

**bzip2, GMP and liblzma** state their version with no name beside it
(spec 1644, #1641): bzip2 as `1.0.8, 13-Jul-2019`, GMP and liblzma as a
bare `6.3.0` or `5.8.1`. A bare version names nothing, so each is read
only when the same binary also holds the library's **anchor**:

| Library | Anchor | Version string |
|---|---|---|
| bzip2 | the text `bzip2/libbzip2` (from its internal-error message) | `X.Y.Z, DD-Mon-YYYY`; the version is `X.Y.Z` |
| GMP | the text `GNU MP:` (from its allocation-failure messages) | `X.Y.Z` |
| liblzma | a **defined** `lzma_version_string` or `lzma_version_number` symbol: in an ELF file's dynamic or static symbol table (`.dynsym` or `.symtab`), a Mach-O external that is not undefined, or a PE export | `X.Y.Z`, optionally followed by `alpha` or `beta` |

The rules for the version string:

- It must be a whole string. It ends in NUL, and it is preceded by NUL,
  by the start of the region, or by a byte that is not printable text,
  because a constant table can end right before it, as GMP's does.
  A version inside text (`requires 6.3.0 or later`) is never read.
- With exactly one such string, the library is versioned. With two or
  more, it gets no version; one is never chosen.
- GMP and liblzma share the `X.Y.Z` form. A string that both of them,
  anchored in the same binary, would accept versions neither.
- A program that only *imports* liblzma's symbols does not anchor it,
  from either symbol table.
- A statically linked liblzma is versioned when the program is not
  stripped: a static link leaves liblzma's symbols in `.symtab` (spec
  1647, #1664). If the same binary also holds GMP's anchor text, a
  version string both libraries accept versions neither, as above.
- A **stripped** static liblzma gets no version. It keeps its version
  string, but no symbol and no text that names the library. The xz
  stream header magic it carries is not used as an anchor: 7-Zip carries
  the same bytes, with its own xz code, beside a single bare `13.2.0`,
  its compiler's version.
- A fat Mach-O gets no liblzma version. The PE path is not covered by a
  test fixture.

The component names, `bzip2`, `gmp` and `liblzma`, are the names of the
libraries' upstream pkg-config files. So when a tree also ships
`gmp.pc` or `liblzma.pc` at the same version, both pieces of evidence
land on one component. The reason a binary got no version (no
candidate, ambiguous, or shared) is reported by the
`waybill::version_census` debug log, not in the document.

**LLVM and ncurses report the version their banner states** (spec 1645,
#1662). That includes LLVM's suffix (`LLVM version 23.0.0git` gives
`23.0.0git`, and `18.1.0rc1` stays `18.1.0rc1`) and ncurses' patch date
(`ncurses 6.6.20251230` gives `6.6.20251230`). The suffix is lowercase
letters and digits attached to `X.Y.Z` and ended by a NUL or a space.
For ncurses, the CPE follows NVD's form, whichever reader found the
component: the release goes in the version field and the patch date in
the update field (`cpe:2.3:a:invisible-island:ncurses:6.6:20251230:…`).

**When a pkg-config or CMake record names the same library
differently** (spec 1645, #1662), the two become one component when all
of these hold:

- the record's own library files include the file the banner was read
  from;
- the record's name is one of the library's names. For ncurses that is
  `ncurses`, `ncursesw`, `ncursest` or `ncursestw`, the names ncurses'
  own build gives it (its `INSTALL`: `--enable-widec` appends `w`,
  `--with-pthread` appends `t`). Every other library has only its own
  name, so a record for a library that bundles zlib is never merged
  into zlib;
- the versions agree: equal, or the banner's version followed by a `.`
  begins the record's (`2.7.5` agrees with `2.7.5.1`, not with
  `2.7.50`);
- exactly one record qualifies. When two do, neither is chosen.

The merged component takes the library's name, which is the name the
CPE table knows, and the record's version. It lists both readers'
files, and it keeps the record's source mechanism and tier. Edges that
named the record follow it. Each such file and its verdict
(`merge`, `version-disagrees`, `name-unrelated` or `ambiguous`) is
reported by the `waybill::version_census` debug log as `shared_file`.

**A merged component keeps the binary match visible** (spec 1646,
#1665). A banner or symbol match is identified by `binary-analysis`, the
CycloneDX 1.6 technique, in `evidence.identity[].methods[]`. When it
merges into a pkg-config or CMake component, which keeps that reader's
`manifest-analysis`, the merged component lists both methods; SPDX 2.3
and SPDX 3 add the same `methods` to their `evidence.identity`
annotation. The merged component's `waybill:evidence-kind` and
`waybill:confidence` stay the winning reader's. The
`waybill::version_census` debug log reports each such merge as
`binary_merge`.

**Which binary evidence is `binary-analysis`** (spec 1648, #1668). The
technique follows CycloneDX 1.6's definitions: `binary-analysis`
"examines a compiled binary", and `manifest-analysis` "examines a
package management system".

| Evidence kind | Technique | Why |
|---|---|---|
| `embedded-version-string`, `symbol-fingerprint` | `binary-analysis` | read from the binary's bytes or exported symbols |
| `dynamic-linkage` | `binary-analysis` | a library another binary imports, read from its import list, that does not resolve to a file in the tree (spec 1681) |
| `embedded-source-path` | `binary-analysis` | source paths compiled into the binary, attributed to a package |
| `cargo-auditable`, `elf-note-package`, Go BuildInfo | `manifest-analysis` | a manifest the build toolchain wrote into the binary |
| `jdk-runtime-collapsed`, `python-stdlib-collapsed` | `manifest-analysis` | identified by the files' install paths; whether `filename` fits better is open |

Every evidence kind a binary reader emits has one decision, and a test
fails if a new kind is added without one.

Each detection emits a `pkg:generic/<library>@<version>` component
with `waybill:evidence-kind = "embedded-version-string"` and
`waybill:confidence = "heuristic"`, so downstream CVE matchers
(Vex / OSV / NVD / Kusari Inspector) have pre-resolved coordinates
to query against — no need to know in advance which libraries a
binary statically links.

## Symbol sets

**What they identify** (spec 1965, #1999). A library a file contains is identified by the symbols the file defines. Each library has one or more symbol sets, one per library file, in the identity corpus's `symbols/` directory (format and matching rules: [identity corpus](identity-corpus.md#symbol-sets)). Projects often ship private copies of common C libraries, renamed: a project prefix on the file name and soname, and a private symbol version (`librocm_sysdeps_cap.so.2`). The public API names stay the same, so the sets identify them.

**The libraries** (24 at the pinned commit): OpenSSL, LibreSSL and BoringSSL (each fork's own sets: symbols every build of it defines and no other fork's does), curl, zlib, sqlite, pcre, pcre2, gnutls, and the 15 of spec 1685: zstd, expat, liblzma, libelf, libdw, libdrm, numactl, ncurses, gmp, mpfr, libnl, libcap, libblkid, libmount and libva.

**Where the sets come from:**
- The 21 carried over from waybill's own records (milestones 096/099 and spec 1685) keep their symbols and thresholds (`min_share` is the old required count over the set's size; a set's `curated` block names the record).
- The rest are derived from builds the corpus repository measured, recorded in each set's `builds`.
- Until spec 1965 these were three tables in waybill's code (7 built-in, 15 bundled) and an opt-in external corpus. All are data now; `--fingerprints-corpus` and the other old flags are deprecated and have no effect.

**Rules:**
- **Defined symbols only.** ELF `.dynsym` definitions and `.symtab` global and weak definitions (static code is found only there), Mach-O defined externals, PE exports. A program that imports a library's API is not identified as that library.
- **Every library a file reaches.** Sets of different libraries share no symbol, so each library a file reaches is its own component.
- **No version, but a range when the corpus has series.** A match gives `pkg:generic/<library>` with `waybill:evidence-kind = "symbol-fingerprint"`. A version comes only from the embedded-version-string scanner or an installed-library record. Since spec 1966, a library whose corpus entry has `versions` (OpenSSL's `libcrypto`) gives a versionless identification `waybill:version-range` (C335), a `vers:generic` range of the release series its symbols are consistent with, and the evidence. A component several files make up carries the span of their ranges.
- **What it states** (spec 1966): CycloneDX's purl identity entry concludes the component's purl, and its `binary-analysis` method's `value` states the evidence: `defines <n> of the <total> symbols in the <file> set of pkg:generic/<library>`. Symbol evidence alone is at confidence 0.8, below a banner's 0.85. SPDX carries the counts as `waybill:fingerprint-symbols-matched` (C283).

**When something else already identifies the library:**
- **A curated version string on the same file:** the match becomes `waybill:fingerprint-symbols-matched` on that versioned component. No second component (curl's banner and curl's symbols give one `pkg:generic/curl@<version>`).
- **An installed-library record (pkg-config, CMake package version) listing the file:**
  - When exactly one such record carries one of the library's names, the match joins the record's component, unless another library lists that name too (OpenSSL's and LibreSSL's `libssl`): then nothing is joined or renamed, and the match keeps its library's name.
  - When the record carries an unrelated name (a renamed `.pc` such as `rocm_sysdeps_blkid.pc`), lists only this file, and is the only record listing it, the component is renamed `pkg:generic/<library>@<record version>`. The declared name is kept in `waybill:record-declared-name` (C253).
  - Otherwise (several records, or a record covering several library files), nothing is merged or renamed.

**Logs:**
- the INFO line `binary tier symbol sets (spec 1965)` (`matched`, `corroborated`, `ranges`, `ranges_declined`, `per_library`);
- `bundled-library fingerprint reconciliation (spec 1685)` (`merged`, `renamed`, `name_unrelated`, `ambiguous`).
