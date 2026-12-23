# Research: Helm subcharts (spec 1996)

Main `90c29ff`.

## R1. The npm component (#2154, #1870; D1)

- `scan_fs/mod.rs` `scan_path_with`: the artifact-file walk resolves every path with `resolve::path_resolver::resolve_path_with_context`; `resolve_npm_path` takes any `<name>-<version>.tgz` as an npm cache blob.
- `scan_fs/binary/discover.rs` 193 already skips `helm::is_subchart_archive` (a `.tgz` in `charts/` beside a `Chart.yaml`).
- **Decision:** the artifact walk skips a path `helm::is_subchart_archive` accepts, before resolving it. `npm-tgz` (no chart) is unchanged.

## R2. Scan-root names inside a packaged subchart (#1869; D2)

- `helm.rs` `read_chart_at` names files from `chart_dir`. For a packaged subchart, `process_subchart_tgz` unpacks into a temporary directory and passes it as `chart_dir`, so the chart component's `source_file`, its dependencies' and (after D4) its images' paths carry the temporary path. The later relativiser strips the scan root only, so the path is written as `var/folders/…/waybill-helm-subchart-<random>/…`, in four fields (occurrence location, C-source-files, the project-directory property, `waybill:workspaces-detected`).
- **Decision:** `read_chart_at` takes a second directory, `named`: where this chart's files are named in the document. The scanned chart's is `chart_dir`; a packaged subchart's is `<parent named>/charts/<file>.tgz!/<dir>`; a directory subchart's is its real path. Every path the reader records is built from `named`. The relativiser then writes `charts/<file>.tgz!/<dir>/Chart.yaml`.

## R3. Directory subcharts (#1871; D3)

- `read_chart_at` (c) recurses into `charts/*.tgz` only.
- **Decision:** a directory `charts/<name>/` holding a `Chart.yaml` is read with `read_chart_at(dir, depth + 1, "{origin}charts/<name>/", …)`; its dependencies keep `ChartDepSource::ChartYaml` (no `ChartsTarball` retag). A directory read failure is a C255 `unreadable-entry` naming `charts/<name>/Chart.yaml`, as a `.tgz` failure is.

## R4. Subchart images (D4)

- `extract_image_refs_unrendered(rootfs)` reads the scanned chart's `templates/` and `crds/` only. `--helm-render` renders subcharts itself.
- **Decision:** `read_chart_at` also collects each subchart's image references (`templates/`, `crds/`) with paths named from `named`; `read` appends them only in the unrendered mode.

## R5. An unreadable template (#2156; D5)

- `collect_image_refs_recursive` logs "helm template file unreadable; skipping".
- **Decision:** it pushes `HelmLoss::UnreadableEntry(<named path>)`, which `finalize` records as C255 `unreadable-entry` (spec 1994).

## R6. Predictions' population

- **Suite:** helm tests with packaged subcharts (`last_four_readers` `helm-chart-subcharts`, `helm_reader`), whose goldens mask the temporary directory as `<subchart>` (spec 1697) and hold the npm component; directory subcharts; tests asserting the unrendered images. Listed at T004.
- **Corpus, quality:** no Helm component in any golden or target (spec 1994's census). **Bench:** to list at T003.
