# Wire contract: spec 1996

| Where | Change |
|---|---|
| components | no `pkg:npm/*` for a `.tgz` in a chart's `charts/`; a directory subchart's `pkg:helm/local/<name>@<version>`; each subchart's template images (unrendered mode) |
| every path field (occurrence location, `waybill:source-files`, project directory, `waybill:workspaces-detected`, C341 files) | a packaged subchart's files are `charts/<file>.tgz!/<dir>/<member>`; no temporary directory |
| C255 | `unreadable-entry` also names an unreadable template or directory subchart |

No new `waybill:*` field or value.
