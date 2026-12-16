# The cost of reading `.symtab` (T013, research R5, FR-010)

## Local arm

- **Root:** `/usr/local/go` copied out of `golang@sha256:95db116434e3f21a2a15600ffc7169bf380c6bfd021b154d106fcb346721c277` (`golang:1.23.4-bookworm`, arm64; `docker create` + `docker cp`).
  - 260 MB, and no package database, so the binary tier reads every ELF file.
  - An independent header count (Python, section types) found 61 64-bit ELF files, 56 with a `.symtab` (5 unreadable test headers). waybill's `symtab_files`, 68, also counts 32-bit ELF files.
  - Not `postgres:16`: its binaries are claimed by dpkg, so the binary tier never reads them, and Debian strips them (analysis U1).
- **Build:** `target/release/waybill` at this branch.
- **Run:** `python3 -I -B specs/1965-fingerprint-symbol-engine/measurements/symtab_cost.py target/release/waybill <root> 5`, arms alternated, archives not opened (`--archive-max-bytes 0`), one timing line per run checked.
- **Arms:** `off` = `WAYBILL_PROBE_1965_SYMTAB=off`; `always` = reading the table whenever present.

```
arm	run	wall_ms	worker_parse_ms	prepare_wall_ms	symbols_ms	symtab_files
off	1	2357	4	90	0	0
off	2	1274	4	89	0	0
off	3	1250	4	90	0	0
off	4	1257	4	89	0	0
off	5	1249	4	89	0	0
always	1	1259	21	92	0	68
always	2	1281	20	91	0	68
always	3	1230	21	91	0	68
always	4	1284	19	94	0	68
always	5	1310	25	106	0	68

arm	stat	wall_ms	worker_parse_ms	prepare_wall_ms	symbols_ms	symtab_files
off	min	1249	4	89	0	0
off	median	1257	4	89	0	0
off	max	2357	4	90	0	0
always	min	1230	19	91	0	68
always	median	1281	21	92	0	68
always	max	1310	25	106	0	68
```

- **Positive control:** `symtab_files` is 68 in every `always` run and 0 in every `off` run, so the arm did read the tables.
- **Cost:**
  - CPU: `worker_parse_ms` (summed over workers, where `scan.rs` reads the table) median 4 → 21 ms, about 0.25 ms per file with a `.symtab`;
  - parallel stage: `prepare_wall_ms` median 89 → 92 ms;
  - whole scan: median 1,257 → 1,281 ms, inside the run-to-run spread (`off` 1,249–1,274 ms without its first, cold run; `always` 1,230–1,310 ms).
- **`symbols_ms` is 0 in both arms:** Go binaries on Linux skip secondary evidence, matching included, and this tree has no other binaries. The matcher's own cost is measured after T015 (below).

**Decision (T013):** read `.symtab` whenever present, with no gate. It costs no more than the run-to-run spread. The SDK arm (T043) checks it at scale.

**After T036:** the `off` arm's switch is removed from waybill, so `symtab_cost.py` reproduces only against a build of the commits that carried it (`86b5111dc` to `33d9253e7`).
