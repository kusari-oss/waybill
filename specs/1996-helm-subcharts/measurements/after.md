# The probe on the head (T014)

`probe.sh` with the head binary (debug, macOS arm64, 2026-12-23) against main's documents (T002). Rows that changed:

| Tree | Main | Head |
|---|---|---|
| `packed` | `pkg:npm/waybill-fixture-packed@0.2.0`; 4 temporary paths; two scans differ; no subimage | no npm component; 0 temporary paths; **two scans identical**; `pkg:docker/example.invalid/waybill-fixture-subimage@1.0` citing `charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/templates/pod.yaml`; the subchart component cites `charts/waybill-fixture-packed-0.2.0.tgz!/waybill-fixture-packed/Chart.yaml` |
| `bad` | `pkg:npm/waybill-fixture-packed@0.2.0` | no npm component; the C255 record stays |
| `dir` | no subchart component, no subimage | `pkg:helm/local/waybill-fixture-packed@0.2.0` and the subimage, citing `charts/waybill-fixture-packed/…` |
| `tpl` | C255 none | C255 `[{"cataloger":"helm","file":"templates/locked.yaml","reason":"unreadable-entry"}]` |

**Unchanged (SC-005):** `plain` and `npm-tgz` (an npm tarball outside any chart keeps `pkg:npm/waybill-fixture-lib@3.1.0`): identical, whole document, in all three formats (serial numbers, timestamps and content-addressed SPDX identifiers masked).

After the file-tier fix (`predictions.md`), the probe's rows are unchanged and `packed` holds no file-tier component.
