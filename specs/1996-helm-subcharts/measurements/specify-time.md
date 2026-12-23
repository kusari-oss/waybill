# Specify time (2026-12-23)

Main `90c29ff` (debug build, macOS arm64). `probe.sh` output verbatim; each tree is scanned twice.

```text
== bad
  pkg:docker/example.invalid/waybill-fixture-image@1.0
  pkg:generic/bad@0.0.0
  pkg:helm/example.invalid/waybill-fixture-packed@0.2.0
  pkg:helm/local/waybill-fixture-chart@1.2.3
  pkg:npm/waybill-fixture-packed@0.2.0
  C104=partial  C255=[{"cataloger":"helm","file":"charts/waybill-fixture-packed-0.2.0.tgz","reason":"unreadable-entry"}]
  host temp paths: 0  two scans identical: yes
== dir
  pkg:docker/example.invalid/waybill-fixture-image@1.0
  pkg:generic/dir@0.0.0
  pkg:helm/example.invalid/waybill-fixture-packed@0.2.0
  pkg:helm/local/waybill-fixture-chart@1.2.3
  C104=partial  C255=-
  host temp paths: 0  two scans identical: yes
== npm-tgz
  pkg:generic/npm-tgz@0.0.0
  pkg:npm/waybill-fixture-lib@3.1.0
  C104=partial  C255=-
  host temp paths: 0  two scans identical: yes
== packed
  pkg:docker/example.invalid/waybill-fixture-image@1.0
  pkg:generic/packed@0.0.0
  pkg:helm/example.invalid/waybill-fixture-packed@0.2.0
  pkg:helm/local/waybill-fixture-chart@1.2.3
  pkg:helm/local/waybill-fixture-packed@0.2.0
  pkg:npm/waybill-fixture-packed@0.2.0
  C104=partial  C255=-
  host temp paths: 4  two scans identical: no
== plain
  pkg:docker/example.invalid/waybill-fixture-image@1.0
  pkg:generic/plain@0.0.0
  pkg:helm/example.invalid/waybill-fixture-packed@0.2.0
  pkg:helm/local/waybill-fixture-chart@1.2.3
  C104=partial  C255=-
  host temp paths: 0  two scans identical: yes
== tpl
  pkg:docker/example.invalid/waybill-fixture-image@1.0
  pkg:generic/tpl@0.0.0
  pkg:helm/example.invalid/waybill-fixture-packed@0.2.0
  pkg:helm/local/waybill-fixture-chart@1.2.3
  C104=partial  C255=-
  host temp paths: 0  two scans identical: yes
```
