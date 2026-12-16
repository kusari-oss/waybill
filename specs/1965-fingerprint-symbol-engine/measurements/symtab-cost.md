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

## SDK arm (T043)

- **Run:** fixture repository `measure-full`, run 49729348133: TheRock SDK (`therock-dist-linux-gfx1150-7.14.0a20260612.tar.gz`, full extract), base `2f1e01b7` against branch `d3d044ca`, one warm-up each, then three rounds alternated (`base, branch`, `branch, base`, `base, branch`), `--offline --no-deep-hash`, three formats.
- **Positive control:** `symtab_files=1650` (of 1,914 candidates) in every branch run; the base's timing line has no such field.

```
run          wall_s  discover_ms prepare_wall_ms worker_parse_ms symbols_ms serial_ms
base-run0     55.8      8973        21311            6785          128       1735
base-run1     55.0      9384        19716            6659          130       1787
base-run2     56.2      9078        20752            6796          130       1800
branch-run0   55.8      9331        20202            8050          680       2426
branch-run1   56.2      8940        21118            8183          728       2550
branch-run2   57.0      9489        21294            8170          747       2578
```

(`wall_s` from `timing.json`, rounds in run order; the ms fields from each run's `binary tier timing` line.)

- **CPU in the parallel stage:** `worker_parse_ms` (summed over workers) median 6,785 → 8,170 ms (+1.4 s, about 0.8 ms per file with a `.symtab`). `prepare_wall_ms` ranges overlap (19,716–21,311 against 20,202–21,294).
- **Serial stage:** `symbols_ms` median 130 → 728 ms and `serial_ms` 1,787 → 2,550 ms, ranges disjoint. This is the matcher, not the reading: one set of a file's definitions per file, now with its `.symtab` ones, checked against 31 sets (the base checked 22 smaller ones).
- **Whole scan:** median 55.8 → 56.2 s (+0.4 s, 0.7%); the branch median is inside the base's own range (55.0–56.2 s).

**Decision (T043):** T013's holds, no gate. The whole scan's change is inside the base's run-to-run spread; the measurable cost is about 0.7 s of serial matching on a 56 s scan.
