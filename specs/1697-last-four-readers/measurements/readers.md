# The four direct calls (FR-001)

At `main` `18f4e022`, in `waybill-cli/src/scan_fs/package_db/mod.rs::read_all_with`. Each row's behaviour was run on the base-commit debug binary unless it says "read".

| Call | Takes | Returns besides entries | Writes to the scan diagnostics | Walks the tree itself |
|---|---|---|---|---|
| `yocto::manifest::read(root)` | the root | nothing | nothing | no: `build/tmp/deploy/images/<machine>/*.manifest`, one level |
| `pants::read_with_summary(root)` | the root | one part of the resolve summary, or none | nothing | no tree walk (read): it reads `pants.toml` and the lockfile paths it discovers |
| `helm::read(root, render mode, &mut diagnostics)` | the root; whether to render (from `WAYBILL_HELM_RENDER`, read in `read_all`); the render timeout (from `WAYBILL_HELM_RENDER_TIMEOUT_SECS`, read in the reader) | nothing | `helm_extraction_mode` (emitted as `waybill:image-extraction-completeness`) | no: `Chart.yaml` at the root, `Chart.lock`, `charts/*.tgz`, `values.yaml`, `templates/` |
| `rpmdb_bdb::read(root, flag)` | ignores both (read) | nothing | nothing | no |

## Where output is dropped

| Reader | Case | Log | Whole reader? | Document today |
|---|---|---|---|---|
| Yocto manifest | one manifest file cannot be read | WARN `failed to read Yocto image manifest (skipping…)` (read) | no: that file | says nothing |
| Yocto manifest | a line that does not parse | per-line skip (read) | no | says nothing |
| pants | one lockfile cannot be read or parsed | WARN, `skipping` (read) | no: that lockfile | says nothing |
| pants | `pants.toml` cannot be parsed | declared names are empty, lockfiles still discovered (read) | no | says nothing |
| Helm | `Chart.yaml` at the root cannot be read or parsed | WARN `helm reader failed; continuing without helm components` | **yes** | no Helm component, no C255, `complete` (`helm-errors.md`) |
| Helm | `Chart.lock` does not parse | WARN, versions from `Chart.yaml` | no | chart present |
| Helm | a packaged subchart cannot be processed | WARN `…parent chart continues` | no: that subchart | chart present |
| Helm | a render fails | WARN, unrendered result | no | chart present, extraction `partial` |

The one whole-reader loss among the four is Helm's root `Chart.yaml`. The partial ones are listed for #1864 and not changed.

The pants and Yocto readers return no error to the caller on any path.

## Found

- **A packaged subchart's temporary directory is in the document.** A chart with `charts/<name>.tgz` unpacks it into a randomly named directory under the host's temp directory and records paths inside it as the subchart component's source file, occurrence location and file paths, and in `waybill:workspaces-detected`. Two scans of one chart therefore differ, and the document carries a host path. Seen in the `helm-chart-subcharts` baseline; the baselines mask that directory as `<subchart>`. Not changed here.
- **A packaged subchart is also reported as an npm package.** `charts/waybill-fixture-packed-0.2.0.tgz` gives `pkg:npm/waybill-fixture-packed@0.2.0` beside `pkg:helm/local/waybill-fixture-packed@0.2.0`, and still does when the tarball is not a valid archive. Seen in the same baseline and in three of the error trees. Not changed here.
- **A subchart that is a directory under `charts/` is not read**; only a packaged one is.
- A templated image reference gives a component `pkg:generic/__PLACEHOLDER_0_____PLACEHOLDER_1__`.
