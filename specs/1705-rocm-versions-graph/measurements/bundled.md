# FR-004: bundled trees beside an installed record of the same name

Measured in run 47978455943 (`baseline.md` d): 19 pairs in the SDK, 1 in the devel wheel.

| pair (bundled tree in container) | record | the record lists the container | shared defined symbols | record's version string in the container |
|---|---|---|---|---|
| flatbuffers in `bin/flatc` | flatbuffers@25.9.23 | **yes** (exported target) | 24 of 24 | yes |
| fftw3 in `lib/libfftw3.so` | fftw3@3.3.9 | **yes** | 592 of 592 | yes |
| fftw3 in `lib/libfftw3f.so`, `libfftw3_threads.so`, `libfftw3f_threads.so` | fftw3@3.3.9 | no (`fftw3f` lists the single-precision ones) | 0 | 1 of 3 |
| perfetto in 4 `libpyrocpd` modules, `librocprof-sys.so`, `librocprofiler-sdk-tool.so` | `pkg:github/google/perfetto@v44.0` (a CMake fetch; lists no file) | no | 0 (the record has no file) | 5 of 6 (`v44.0`) |
| grpc in `librdc_client.so`, `bin/rdcd` | grpc@1.78.1 **and** grpc@52.0.0 | no | 0 | `52.0.0` yes, `1.78.1` no |
| protobuf, re2 in `librdc_client.so`, `bin/rdcd` | protobuf@31.1.0, re2@9.0.0 | no | 0 | no |

## Decision (T020)

**Joined only when the record lists the container file.** The "bundled tree" is then the package's own source: flatc is flatbuffers' compiler, built from flatbuffers' tree, and the record's exported target names it.
- **What the join does:** the nested versionless component is removed. The container's file component already depends on the record (FR-010), and the record lists the container in its occurrences.
- **What it records:** the evidence on the record (`waybill:embedded-path-binaries`, the existing C227, gains the container with `"bundled": true`).
- **Counts:** 2 pairs in the SDK, 1 in devel.

**Every other pair stays a versionless nested component and records the candidate and the reason it was not joined.** New row `waybill:bundled-candidate`, `{candidate: <record PURL>, reason}`, with one of three reasons:
- `container-not-listed`: the record does not list the file the tree is compiled into.
- `several-records`: grpc has two records with different versions.
- `record-lists-no-file`: perfetto's record is a source fetch that lists no file.

**Not used as evidence:**
- **Version strings.** `52.0.0` matches grpc's ABI version, not its release `1.78.1`; one string cannot say which record it belongs to.
- **Symbol counts across different files.** Every statically linked pair has 0 shared defined symbols, because the copies are hidden.
