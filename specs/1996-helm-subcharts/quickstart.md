# Quickstart: spec 1996

    specs/1996-helm-subcharts/measurements/probe.sh target/debug/waybill "$(mktemp -d)"

Expected on the head: no `pkg:npm/` in `packed` or `bad`; `packed` two scans identical, 0 temporary paths; `dir` and `packed` hold `pkg:helm/local/waybill-fixture-packed@0.2.0` and `pkg:docker/example.invalid/waybill-fixture-subimage@1.0`; `tpl`'s C255 names `templates/locked.yaml`; `plain` and `npm-tgz` as in `measurements/specify-time.md`.
